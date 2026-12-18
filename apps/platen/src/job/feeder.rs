// The feeder job: pages until the feeder is empty, duplex, blank pages, the page list and the jam.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! WP-PLT-17 (`docs/ui.md`, "Scan, preview and cancel" step 6; PLT-280 to PLT-289). A feeder job is the flatbed job with an
//! unknown number of pages, so it has a worker of its own ([`run`]) and a model of its own ([`FeederState`]).
//!
//! - **Each page** is gathered into a raster, tested for blankness when asked to, and made into its picture by the same
//!   `platen_imaging::adjust::render` as every flatbed item, with the document defaults (a feeder has no selections, so
//!   there is no other scope). The picture is then written (one file a page) or added to the [`MultiPageWriter`], which
//!   encodes it at once and keeps only the encoded bytes on disk, so memory stays at one page whatever the stack.
//! - **All in one file** holds the pages until the person chooses Save (PLT-283), because the strip's order, turns and
//!   removals are the file's: [`Work::Save`] carries the final [`PagePlan`] and the worker writes the file once. Cancel
//!   and a jam keep the pages for the same choice; Discard throws them away and writes nothing.
//! - **One file a page** writes each file as it arrives, like a flatbed job; files already written are never taken back.
//! - **A jam** ends the backend's job with `FeederJam`. The model keeps the worker waiting, opens the jam dialog and, on
//!   Continue, starts the backend's job again: the pages carry on counting from where they were.
//!
//! The worker never decides anything about the strip: the UI thread owns the order and sends the plan.

use std::io;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::Receiver;

use lintel_scene::image::Image;
use platen_backend::{BackendCommand, BackendEvent, JobKind, ScanJob};
use platen_core::{PageParams, Raster, ScanError, ScanRequest, resolve};
use platen_imaging::adjust::{Cancel, Geometry, RenderError, measure_whole, render};
use platen_imaging::is_blank;
use platen_output::{
	FileSpill, MemSpill, MultiPageWriter, NameAllocator, OutputError, PageId, PagePlan, Rotation,
	SaveTarget, Saved, Spill, create_destination, map_io, save_raster,
};

use super::pipeline::{Spec, Summary, Thumb, Work, thumbnail_to};
use super::plan::{AdjustPlan, Plan, PlanInput};
use super::{Stage, pipeline::JobMsg};
use crate::app::Platen;
use crate::i18n::{keys, t, ui};
use crate::msg::Msg;

/// Whether the all-in-one file is written as soon as the scan ends, with the pages in the order scanned, instead of waiting
/// for Save (PLT-283). The one line that swaps the default.
pub const SAVE_AT_END: bool = false;

/// The long side of a page's picture in the strip, in pixels.
pub const PAGE_THUMB: u32 = 192;

/// Makes the place the encoded pages wait in, in the destination folder.
pub type SpillMaker = Arc<dyn Fn(&Path) -> io::Result<Box<dyn Spill>> + Send + Sync>;

/// A spill in an unnamed file next to the destination: not `/tmp`, which may be memory (PLT-132).
pub fn file_spill() -> SpillMaker {
	Arc::new(|dir| Ok(Box::new(FileSpill::in_dir(dir)?) as Box<dyn Spill>))
}

/// A spill in memory, for tests that write to a disk in memory.
pub fn memory_spill() -> SpillMaker {
	Arc::new(|_| Ok(Box::new(MemSpill::new()) as Box<dyn Spill>))
}

/// What the worker needs beyond a flatbed job's [`Spec`].
pub struct Options {
	/// Leave out pages that hold nothing.
	pub skip_blank: bool,
	/// One file for every page (PDF or TIFF), or one file a page.
	pub one_file: bool,
	/// Both sides of each sheet: pages alternate front and back.
	pub duplex: bool,
	/// Where the all-in-one file's pages wait.
	pub spill: SpillMaker,
}

/// Which side of a sheet a page is.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Side {
	/// The front.
	Front,
	/// The back.
	Back,
}

/// A page the worker added to the file, for the strip.
#[derive(Clone, Debug)]
pub struct PageNote {
	/// The writer's handle for the page.
	pub id: PageId,
	/// Its side, when both sides are scanned.
	pub side: Option<Side>,
	/// Pixels across.
	pub width: u32,
	/// Pixels down.
	pub height: u32,
	/// A small picture.
	pub thumb: Thumb,
}

enum Stop {
	Cancelled,
	Failed(OutputError),
}

/// Everything the worker has made so far.
struct Run<'a> {
	spec: &'a Spec,
	opts: &'a Options,
	allocator: NameAllocator,
	writer: Option<MultiPageWriter>,
	first_thumb: Option<Thumb>,
	/// Pages that came out of the scanner, blank or not: the front and back of a sheet alternate on this count.
	arrived: u32,
	/// Pages kept: in the writer, or written as files.
	kept: u32,
	/// Files written, one a page.
	saved: u32,
	blanks: u32,
	stopped: Option<Stop>,
}

/// Runs the worker until the job is over. See the module notes for the messages it answers.
pub fn run(spec: Spec, rx: Receiver<Work>, emit: super::pipeline::Emit) {
	let Some(opts) = spec.feeder.as_ref() else {
		return;
	};
	let allocator = NameAllocator::new(
		spec.names.clone(),
		spec.context.clone(),
		// A job that runs until empty does not know its count: the suffix is always added to one file a page (PLT-132).
		if opts.one_file { 1 } else { 2 },
		&spec.extension,
	);
	let mut job = Run {
		spec: &spec,
		opts,
		allocator,
		writer: None,
		first_thumb: None,
		arrived: 0,
		kept: 0,
		saved: 0,
		blanks: 0,
		stopped: None,
	};
	let mut params: Option<PageParams> = None;
	let mut data: Vec<u8> = Vec::new();
	let mut held = false;
	let mut aborted = false;
	let mut outcome: Option<Outcome> = None;
	while let Ok(work) = rx.recv() {
		match work {
			Work::Page(p) => {
				params = Some(p);
				data.clear();
			}
			Work::Rows(rows) => {
				if job.stopped.is_none() {
					data.extend_from_slice(&rows);
				}
			}
			Work::PageDone => {
				if job.stopped.is_none()
					&& let Some(p) = params.take()
				{
					let rows = data.len() / p.bytes_per_row().max(1);
					let taken = std::mem::take(&mut data);
					match Raster::from_data(p, rows as u32, taken) {
						Some(raster) => {
							if let Err(stop) = job.page(&raster, &emit) {
								job.stopped = Some(stop);
							}
						}
						None => {
							job.stopped = Some(Stop::Failed(OutputError::Io {
								path: spec.dir.clone(),
								detail: "the scanner's page could not be read".to_owned(),
							}));
						}
					}
				}
				job.arrived += 1;
			}
			Work::Finish | Work::Abort => {
				aborted |= matches!(work, Work::Abort);
				let waiting = opts.one_file
					&& job
						.stopped
						.as_ref()
						.is_none_or(|s| matches!(s, Stop::Cancelled))
					&& job.writer.as_ref().is_some_and(|w| w.page_count() > 0);
				if waiting && !held {
					held = true;
					emit(JobMsg::Held {
						cancelled: aborted || spec.cancel.load(Ordering::SeqCst),
					});
				} else if !held {
					break;
				}
			}
			Work::Save(plan) => {
				outcome = Some(job.write(&plan));
				break;
			}
			Work::Discard => {
				if let Some(writer) = job.writer.take() {
					writer.cancel();
				}
				outcome = Some(Outcome::Discarded);
				break;
			}
		}
	}
	let cancelled = outcome.is_none()
		&& (matches!(job.stopped, Some(Stop::Cancelled)) || spec.cancel.load(Ordering::SeqCst));
	let mut summary = Summary {
		saved: job.saved,
		failure: match &job.stopped {
			Some(Stop::Failed(e)) => Some(e.clone()),
			_ => None,
		},
		cancelled,
		next_counter: 0,
		discarded: false,
		blanks: job.blanks,
	};
	match outcome {
		Some(Outcome::Written(file)) => {
			summary.saved += 1;
			emit(JobMsg::Saved {
				index: 0,
				thumb: job.first_thumb.clone().unwrap_or_else(blank_thumb),
				saved: file,
			});
		}
		Some(Outcome::Empty) => {}
		Some(Outcome::Discarded) => summary.discarded = true,
		Some(Outcome::Failed(e)) => summary.failure = Some(e),
		None => {
			if let Some(writer) = job.writer.take() {
				writer.cancel();
			}
		}
	}
	summary.next_counter = job.allocator.next_counter();
	emit(JobMsg::Done(summary));
}

enum Outcome {
	Written(Saved),
	Empty,
	Discarded,
	Failed(OutputError),
}

impl Run<'_> {
	/// Makes one scanned page into its picture, and adds or writes it.
	fn page(&mut self, raster: &Raster, emit: &super::pipeline::Emit) -> Result<(), Stop> {
		let spec = self.spec;
		if self.opts.skip_blank && is_blank(raster) {
			self.blanks += 1;
			emit(JobMsg::Blank(self.blanks));
			return Ok(());
		}
		let resolved = match &spec.plan.outputs[0].adjust {
			AdjustPlan::Resolved(values) => *values,
			AdjustPlan::MeasureAtScan {
				defaults,
				adjust,
				mode,
			} => resolve(defaults, adjust, Some(&measure_whole(raster)), mode),
		};
		let picture = render(
			raster,
			&Geometry::Whole,
			&resolved,
			// A page the scanner has handed over is kept when the person cancels: only the pages still in the feeder stop.
			&Cancel::Never,
		)
		.map_err(|e| match e {
			RenderError::Cancelled => Stop::Cancelled,
			RenderError::Empty => Stop::Failed(OutputError::Io {
				path: spec.dir.clone(),
				detail: "the page holds no pixels".to_owned(),
			}),
		})?;
		let thumb = thumbnail_to(&picture, PAGE_THUMB);
		if self.first_thumb.is_none() {
			self.first_thumb = Some(thumb.clone());
		}
		let side = self
			.opts
			.duplex
			.then_some(if self.arrived.is_multiple_of(2) {
				Side::Front
			} else {
				Side::Back
			});
		if self.opts.one_file {
			if self.writer.is_none() {
				self.writer = Some(self.new_writer().map_err(Stop::Failed)?);
			}
			let writer = self.writer.as_mut().expect("the writer was just made");
			let id = writer.add_page(&picture).map_err(Stop::Failed)?;
			self.kept += 1;
			emit(JobMsg::Page(PageNote {
				id,
				side,
				width: picture.width(),
				height: picture.height(),
				thumb,
			}));
		} else {
			emit(JobMsg::Working(self.kept));
			let target = SaveTarget {
				fs: spec.fs.as_ref(),
				dir: &spec.dir,
				create_missing: spec.create_missing,
			};
			let file = save_raster(
				&target,
				&mut self.allocator,
				self.kept + 1,
				&picture,
				&spec.format,
				&spec.metadata,
			)
			.map_err(Stop::Failed)?;
			self.kept += 1;
			self.saved += 1;
			emit(JobMsg::Saved {
				index: self.kept - 1,
				saved: file,
				thumb,
			});
		}
		Ok(())
	}

	fn new_writer(&self) -> Result<MultiPageWriter, OutputError> {
		let spec = self.spec;
		if !spec.fs.exists(&spec.dir) && spec.create_missing {
			create_destination(spec.fs.as_ref(), &spec.dir)?;
		}
		let spill = (self.opts.spill)(&spec.dir).map_err(|e| map_io(&spec.dir, &e))?;
		MultiPageWriter::new(spec.format, spec.metadata.clone(), spill)
	}

	/// Writes the file: the pages of `plan`, in its order and with its turns.
	fn write(&mut self, plan: &PagePlan) -> Outcome {
		let Some(writer) = self.writer.take() else {
			return Outcome::Empty;
		};
		if plan.is_empty() {
			writer.cancel();
			return Outcome::Empty;
		}
		let target = SaveTarget {
			fs: self.spec.fs.as_ref(),
			dir: &self.spec.dir,
			create_missing: self.spec.create_missing,
		};
		match writer.finish(plan, &target, &mut self.allocator, 1) {
			Ok(file) => Outcome::Written(file),
			Err(e) => Outcome::Failed(e),
		}
	}
}

/// A one-pixel stand-in for the thumbnail of a file whose pages are all gone.
fn blank_thumb() -> Thumb {
	Thumb {
		width: 1,
		height: 1,
		rgba: Arc::new(vec![255, 255, 255, 255]),
	}
}

// ----- The model's side ---------------------------------------------------------------------------------------------

/// One page in the strip.
#[derive(Clone, Debug)]
pub struct PageItem {
	/// The writer's handle for the page; the strip's tile id.
	pub id: PageId,
	/// Which side, when both are scanned.
	pub side: Option<Side>,
	/// Pixels across the page as scanned.
	pub width: u32,
	/// Pixels down the page as scanned.
	pub height: u32,
	/// The turn the file gives the page, on top of how it was scanned.
	pub turn: Rotation,
	/// Whether the page goes into the file (the tick).
	pub included: bool,
	thumb: Thumb,
	image: Option<Image>,
}

impl PageItem {
	fn new(note: PageNote) -> PageItem {
		let image = Image::from_rgba8(note.thumb.width, note.thumb.height, &note.thumb.rgba);
		PageItem {
			id: note.id,
			side: note.side,
			width: note.width,
			height: note.height,
			turn: Rotation::None,
			included: true,
			thumb: note.thumb,
			image,
		}
	}

	/// The picture for the tile, turned the way the file will turn the page.
	pub fn image(&self) -> Option<&Image> {
		self.image.as_ref()
	}

	/// The page's size in the file, in pixels: a quarter turn swaps the sides.
	pub fn size(&self) -> (u32, u32) {
		match self.turn {
			Rotation::Cw90 | Rotation::Cw270 => (self.height, self.width),
			_ => (self.width, self.height),
		}
	}

	fn turn_by_quarter(&mut self) {
		self.turn = self.turn.then(Rotation::Cw90);
		let (w, h) = (self.thumb.width as usize, self.thumb.height as usize);
		// A clockwise quarter: the pixel at (x, y) goes to (h - 1 - y, x) in a picture h wide and w tall.
		let mut out = vec![0u8; self.thumb.rgba.len()];
		for y in 0..h {
			for x in 0..w {
				let from = (y * w + x) * 4;
				let to = (x * h + (h - 1 - y)) * 4;
				out[to..to + 4].copy_from_slice(&self.thumb.rgba[from..from + 4]);
			}
		}
		self.thumb = Thumb {
			width: h as u32,
			height: w as u32,
			rgba: Arc::new(out),
		};
		self.image = Image::from_rgba8(self.thumb.width, self.thumb.height, &self.thumb.rgba);
	}
}

/// The part of a job that only a feeder has.
#[derive(Clone, Debug)]
pub struct FeederState {
	/// The pages in the strip, in the order of the file.
	pub pages: Vec<PageItem>,
	/// One file for every page.
	pub one_file: bool,
	/// Both sides of each sheet.
	pub duplex: bool,
	/// What to ask the backend for again after a jam.
	pub(crate) passes: Vec<ScanRequest>,
	/// Pages the scanner has begun, across every try after a jam.
	pub started: u32,
	/// Pages the scanner has finished, blank ones too.
	pub done: u32,
	/// Pages left out because they were blank.
	pub blanks: u32,
	/// Pages kept so far when the feeder jammed, while it waits for an answer.
	pub jam: Option<u32>,
	/// The jam dialog should be opened.
	pub(crate) ask: bool,
	/// The feeder was empty before the first page.
	pub empty: bool,
	/// The worker waits for Save or Discard.
	pub held: bool,
	/// The page the strip highlights.
	pub selected: lintel_widgets::tile_grid::Selection,
}

impl FeederState {
	/// The pages that will be written, in order, with their turns.
	pub fn plan(&self) -> PagePlan {
		let mut plan = PagePlan::default();
		for page in self.pages.iter().filter(|p| p.included) {
			plan.push(page.id, page.turn);
		}
		plan
	}

	/// How many pages the file will have.
	pub fn included(&self) -> usize {
		self.pages.iter().filter(|p| p.included).count()
	}
}

/// What the page strip sends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PagesMsg {
	/// A page was selected in the strip.
	Select(lintel_widgets::tile_grid::Selection),
	/// A page's tick was flipped.
	Tick(u64, bool),
	/// A page's Rotate button.
	Rotate(u64),
	/// A page's Remove button, or Delete on it.
	Remove(u64),
	/// A page was dragged: its id and the place it should have.
	Move(u64, usize),
	/// Save: write the file.
	Save,
	/// Discard: throw the pages away.
	Discard,
}

/// The answers of the jam dialog.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum JamAnswer {
	/// The jam is cleared: scan on.
	Continue,
	/// Write what was scanned and stop.
	Save,
	/// Throw what was scanned away and stop.
	Discard,
	/// The dialog was closed (Escape): stop scanning and keep the pages, as Cancel does.
	Dismissed,
}

impl Platen {
	/// The feeder part of the job, while there is one.
	pub fn feeder(&self) -> Option<&FeederState> {
		self.job.feeder.as_ref()
	}

	/// Whether scanned pages are waiting for Save or Discard.
	pub fn pages_waiting(&self) -> bool {
		self.job.stage == Stage::Reviewing
	}

	/// The plan for a feeder job: no selections (a feeder has none), so the form's area and the default adjustments.
	pub(crate) fn make_feeder_plan(&self) -> Option<Plan> {
		let base = self.form.scan_request()?;
		let area = self.form.glass();
		let unmeasured = |_: u64| None;
		Some(super::plan::plan(&PlanInput {
			items: Vec::new(),
			// "Automatic" and "Whole sheet" are the whole sheet the feeder takes; a paper size or a typed area is itself.
			fallback: match self.form.size {
				crate::settings::SizeChoice::Automatic
				| crate::settings::SizeChoice::WholeGlass => area.rect(),
				_ => self.form.settings.area,
			},
			area,
			base,
			defaults: self.form.settings.adjust_defaults,
			measured: &unmeasured,
		}))
	}

	/// What the worker is given for a feeder job.
	pub(crate) fn feeder_options(&self) -> Options {
		Options {
			skip_blank: self.form.skip_blank,
			one_file: self.form.one_file && self.form.format.holds_pages(),
			duplex: self.form.duplex(),
			spill: Arc::clone(&self.spill),
		}
	}

	/// What the backend said during a feeder job. Takes the events of the scan; gives back the others.
	pub(crate) fn feeder_backend_event(&mut self, event: BackendEvent) -> Option<BackendEvent> {
		match event {
			BackendEvent::PageStarted {
				job: JobKind::Scan,
				params,
				..
			} => {
				if let Some(f) = self.job.feeder.as_mut() {
					f.started += 1;
				}
				self.job.rows_done = 0;
				self.job.rows_total = u64::from(params.height.unwrap_or(0));
				self.to_worker(Work::Page(params));
				None
			}
			BackendEvent::Rows {
				data, row_count, ..
			} => {
				self.job.rows_done += u64::from(row_count);
				self.to_worker(Work::Rows(data));
				None
			}
			BackendEvent::PageDone { .. } => {
				if let Some(f) = self.job.feeder.as_mut() {
					f.done += 1;
				}
				self.to_worker(Work::PageDone);
				None
			}
			BackendEvent::JobDone { .. } => {
				self.end_feed();
				None
			}
			BackendEvent::Cancelled => {
				self.to_worker(Work::Abort);
				None
			}
			BackendEvent::Failed(ScanError::FeederJam) if self.job.stage == Stage::Scanning => {
				// The job waits for the person: the worker keeps its pages and nothing is told to stop.
				let kept = self.kept_pages();
				if let Some(f) = self.job.feeder.as_mut() {
					f.jam = Some(kept);
					f.ask = true;
				}
				self.job.stage = Stage::Jammed;
				None
			}
			BackendEvent::Failed(ScanError::FeederEmpty) if self.job.stage == Stage::Scanning => {
				// Empty before the first page: say so. Empty after pages (a job picked up after a jam) is the normal end.
				let seen = self.job.feeder.as_ref().is_some_and(|f| f.done > 0);
				if seen {
					self.end_feed();
				} else {
					if let Some(f) = self.job.feeder.as_mut() {
						f.empty = true;
					}
					self.to_worker(Work::Abort);
				}
				None
			}
			BackendEvent::Failed(error) if self.job.stage != Stage::Saving => {
				self.job.error = Some(error.to_string());
				self.to_worker(Work::Abort);
				None
			}
			other => Some(other),
		}
	}

	/// The feeder ran out: the scan is over, and the worker saves or holds the pages.
	fn end_feed(&mut self) {
		if self.job.stage == Stage::Scanning {
			self.job.stage = Stage::Saving;
		}
		self.to_worker(Work::Finish);
	}

	/// How many pages are kept so far, in the strip or as files.
	fn kept_pages(&self) -> u32 {
		// What the scanner finished, less what the worker has said it left out: the worker may be a page behind, but the
		// count is of pages the scanner has delivered, so it does not wait on it.
		self.job
			.feeder
			.as_ref()
			.map_or(0, |f| f.done.saturating_sub(f.blanks))
	}

	/// What the worker said that only a feeder job says. Gives back what it does not take.
	pub(crate) fn feeder_message(
		&mut self,
		message: JobMsg,
	) -> Result<lintel_core::task::Task<Msg>, JobMsg> {
		use lintel_core::task::Task;
		use lintel_widgets::toast::{Toast, ToastTone};
		match message {
			JobMsg::Page(note) => {
				if let Some(f) = self.job.feeder.as_mut() {
					f.pages.push(PageItem::new(note));
				}
				Ok(Task::none())
			}
			JobMsg::Blank(count) => {
				if let Some(f) = self.job.feeder.as_mut() {
					f.blanks = count;
				}
				Ok(Task::none())
			}
			JobMsg::Held { cancelled } => {
				let count = self.job.feeder.as_ref().map_or(0, FeederState::included);
				if let Some(f) = self.job.feeder.as_mut() {
					f.held = true;
				}
				self.job.stage = Stage::Reviewing;
				if SAVE_AT_END && !cancelled && self.job.error.is_none() {
					return Ok(self.save_pages());
				}
				let text = if let Some(_error) = &self.job.error {
					ui(keys::PLATEN_JOB_ERROR)
				} else if count == 1 {
					ui(keys::PLATEN_JOB_FEEDER_HELD_ONE)
				} else {
					t(keys::PLATEN_JOB_FEEDER_HELD).arg("count", count).ui()
				};
				let tone = if self.job.error.is_some() {
					ToastTone::Error
				} else {
					ToastTone::Info
				};
				if let Some(old) = self.job.toast.take() {
					self.toasts.dismiss(old);
				}
				let (id, announce) = self.toasts.push(Toast::new(tone, text));
				self.job.toast = Some(id);
				Ok(announce)
			}
			other => Err(other),
		}
	}

	/// The page strip's messages.
	pub(crate) fn pages_update(&mut self, message: PagesMsg) -> lintel_core::task::Task<Msg> {
		use lintel_core::task::Task;
		let Some(f) = self.job.feeder.as_mut() else {
			return Task::none();
		};
		match message {
			PagesMsg::Select(selection) => {
				f.selected = selection;
				Task::none()
			}
			PagesMsg::Tick(id, on) => {
				if let Some(page) = f.pages.iter_mut().find(|p| u64::from(p.id.0) == id) {
					page.included = on;
				}
				Task::none()
			}
			PagesMsg::Rotate(id) => {
				if let Some(page) = f.pages.iter_mut().find(|p| u64::from(p.id.0) == id) {
					page.turn_by_quarter();
				}
				Task::none()
			}
			PagesMsg::Remove(id) => {
				f.pages.retain(|p| u64::from(p.id.0) != id);
				f.selected.retain(|selected| selected != id);
				Task::none()
			}
			PagesMsg::Move(id, to) => {
				if let Some(from) = f.pages.iter().position(|p| u64::from(p.id.0) == id) {
					let page = f.pages.remove(from);
					f.pages.insert(to.min(f.pages.len()), page);
				}
				Task::none()
			}
			PagesMsg::Save => self.save_pages(),
			PagesMsg::Discard => {
				if self.job.stage == Stage::Reviewing {
					self.job.stage = Stage::Saving;
					self.to_worker(Work::Discard);
				}
				Task::none()
			}
		}
	}

	/// Save: the worker writes the file in the strip's order.
	fn save_pages(&mut self) -> lintel_core::task::Task<Msg> {
		if !matches!(self.job.stage, Stage::Reviewing | Stage::Jammed) {
			return lintel_core::task::Task::none();
		}
		let plan = self
			.job
			.feeder
			.as_ref()
			.map(FeederState::plan)
			.unwrap_or_default();
		self.job.stage = Stage::Saving;
		self.to_worker(Work::Save(plan));
		lintel_core::task::Task::none()
	}

	/// The jam dialog's answer, or the driven scenario's.
	pub(crate) fn jam_answer(&mut self, answer: JamAnswer) -> lintel_core::task::Task<Msg> {
		use lintel_core::task::Task;
		if self.job.stage != Stage::Jammed {
			return Task::none();
		}
		let one_file = self.job.feeder.as_ref().is_some_and(|f| f.one_file);
		if let Some(f) = self.job.feeder.as_mut() {
			f.jam = None;
			f.ask = false;
		}
		match answer {
			JamAnswer::Continue => {
				self.job.stage = Stage::Scanning;
				let passes = self
					.job
					.feeder
					.as_ref()
					.map(|f| f.passes.clone())
					.unwrap_or_default();
				self.send(vec![BackendCommand::Scan(ScanJob { passes })]);
				Task::none()
			}
			JamAnswer::Save if one_file => self.save_pages(),
			JamAnswer::Discard if one_file => {
				self.job.stage = Stage::Saving;
				self.to_worker(Work::Discard);
				Task::none()
			}
			// One file a page has written its files already and never takes one back: both end the job.
			JamAnswer::Save | JamAnswer::Discard => {
				self.job.stage = Stage::Saving;
				self.to_worker(Work::Finish);
				Task::none()
			}
			JamAnswer::Dismissed => {
				self.job.stage = Stage::Cancelling;
				self.to_worker(Work::Abort);
				Task::none()
			}
		}
	}

	/// Opens the jam dialog when the model asked for it and the window has a shell to open it with. Without one (a headless
	/// session) the question waits in the model and [`Platen::jam_answer`] answers it.
	pub(crate) fn jam_dialog(&mut self) -> lintel_core::task::Task<Msg> {
		let Some(f) = self.job.feeder.as_mut() else {
			return lintel_core::task::Task::none();
		};
		if !std::mem::take(&mut f.ask) {
			return lintel_core::task::Task::none();
		}
		let pages = f.jam.unwrap_or(0);
		crate::dialogs::jam::open(self, pages)
	}
}
