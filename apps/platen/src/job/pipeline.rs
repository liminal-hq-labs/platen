// The pipeline worker: pages in, finished files out.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The worker of a scan job (WP-PLT-12, PLT-62, PLT-180, PLT-430). The backend's rows reach it as [`Work`] through the
//! row router, never through the UI thread; the
//! worker gathers each page into a raster and, for every output of that pass, measures if the plan says so, calls
//! `platen_imaging::adjust::render` (the only function that makes a picture), then names, encodes and writes the file
//! through the injected file system. Every finished file is reported at once as [`JobMsg::Saved`], so a cancel or an
//! error later never takes a finished file back. The worker holds no adjustment code of its own.

use std::path::PathBuf;
use std::sync::Arc;

use lintel_core::exec::{CancelToken, Receiver};
use platen_core::{PageParams, Raster, resolve, rows_to_rgba8};
use platen_imaging::adjust::{Cancel, Geometry, RenderError, measure, render};
use platen_imaging::geometry::Edge;
use platen_output::{
	Metadata, NameAllocator, NameContext, NamePlan, OutputError, OutputFormat, SaveTarget, Saved,
	save_raster,
};

use super::plan::{AdjustPlan, Plan};
use crate::settings::output::{SharedFs, THUMBNAIL};

/// What the router (rows) and the UI thread (the ends) tell the worker.
#[derive(Debug)]
pub enum Work {
	/// A page began.
	Page(PageParams),
	/// The next whole rows of the page, in order.
	Rows(Vec<u8>),
	/// The page ended: make its outputs.
	PageDone,
	/// The scan ended normally: report and stop.
	Finish,
	/// The scan was cancelled or failed: stop, keeping what is written.
	Abort,
	/// A feeder job: write the pages of this plan as one file, in its order, and end.
	Save(platen_output::PagePlan),
	/// A feeder job: throw the pages away, writing nothing, and end.
	Discard,
}

/// A small picture of a finished file, for the results strip.
#[derive(Clone, Debug)]
pub struct Thumb {
	/// Width in pixels.
	pub width: u32,
	/// Height in pixels.
	pub height: u32,
	/// Straight RGBA8.
	pub rgba: Arc<Vec<u8>>,
}

/// How a job ended, from the worker's side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
	/// Files written.
	pub saved: u32,
	/// Why it stopped early, when a file could not be written or made.
	pub failure: Option<OutputError>,
	/// Whether it stopped because the person cancelled.
	pub cancelled: bool,
	/// The counter the next scan starts from.
	pub next_counter: u32,
	/// Whether the pages were thrown away at the person's word (a feeder job).
	pub discarded: bool,
	/// How many blank pages were left out (a feeder job).
	pub blanks: u32,
}

/// What the worker tells the UI thread.
#[derive(Clone, Debug)]
pub enum JobMsg {
	/// The scanner sent `rows` more rows of the page; the rows themselves went to the worker, not through `update` (PLT-430).
	Progress {
		/// How many rows.
		rows: u32,
	},
	/// Output `index` (from zero) is being made.
	Working(u32),
	/// A file was written.
	Saved {
		/// Its position in the job, from zero.
		index: u32,
		/// What was written.
		saved: Saved,
		/// A small picture of it.
		thumb: Thumb,
	},
	/// The worker is finished; the last message.
	Done(Summary),
	/// A feeder job added a page to the file (the strip lists it).
	Page(super::feeder::PageNote),
	/// A feeder job left out a blank page; the number is how many so far.
	Blank(u32),
	/// A feeder job's scan is over (or was stopped) and its pages wait for Save or Discard.
	Held {
		/// Whether the scan was cancelled rather than ended.
		cancelled: bool,
	},
}

/// Where the worker's messages go.
pub type Emit<'a> = &'a dyn Fn(JobMsg);

/// Everything the worker needs, fixed when Scan is pressed.
pub struct Spec {
	/// What to make.
	pub plan: Arc<Plan>,
	/// The disk.
	pub fs: SharedFs,
	/// The folder.
	pub dir: PathBuf,
	/// Make the folder when it is missing (the default folder on first save, or after "Create it").
	pub create_missing: bool,
	/// The format and its options.
	pub format: OutputFormat,
	/// The naming settings.
	pub names: NamePlan,
	/// The facts a name can use.
	pub context: NameContext,
	/// The file extension, without the dot.
	pub extension: String,
	/// What every file carries besides its pixels.
	pub metadata: Metadata,
	/// Cancelled to stop the job: looked at between outputs and inside a render. It asks for a stop and the worker still
	/// reports what it finished, unlike aborting the task, which drops its messages.
	pub cancel: CancelToken,
	/// What a feeder job adds: `Some` makes this a feeder job.
	pub feeder: Option<super::feeder::Options>,
}

enum Stop {
	Cancelled,
	Failed(OutputError),
}

/// Runs the worker until `Finish` or `Abort` (or every sender is dropped, or `task` is aborted, as when the window closes).
pub fn run(spec: Spec, rx: &Receiver<Work>, emit: Emit<'_>, task: &CancelToken) {
	if spec.feeder.is_some() {
		return super::feeder::run(spec, rx, emit, task);
	}
	let mut allocator = NameAllocator::new(
		spec.names.clone(),
		spec.context.clone(),
		spec.plan.files(),
		&spec.extension,
	);
	let mut params: Option<PageParams> = None;
	let mut data: Vec<u8> = Vec::new();
	let mut page = 0usize;
	let mut saved = 0u32;
	let mut stopped: Option<Stop> = None;
	while let Some(work) = rx.recv_blocking() {
		if task.is_cancelled() {
			break;
		}
		match work {
			Work::Page(p) => {
				params = Some(p);
				data.clear();
			}
			Work::Rows(rows) => {
				if stopped.is_none() {
					data.extend_from_slice(&rows);
				}
			}
			Work::PageDone => {
				if stopped.is_none()
					&& let Some(p) = params.take()
				{
					let rows = data.len() / p.bytes_per_row().max(1);
					let taken = std::mem::take(&mut data);
					match Raster::from_data(p, rows as u32, taken) {
						Some(raster) => {
							if let Err(stop) =
								process_pass(&spec, &raster, page, &mut allocator, emit, &mut saved)
							{
								stopped = Some(stop);
							}
						}
						None => {
							stopped = Some(Stop::Failed(OutputError::Io {
								path: spec.dir.clone(),
								detail: "the scanner's page could not be read".to_owned(),
							}));
						}
					}
				}
				page += 1;
			}
			Work::Finish | Work::Abort | Work::Save(_) | Work::Discard => break,
		}
	}
	let cancelled = matches!(stopped, Some(Stop::Cancelled)) || spec.cancel.is_cancelled();
	emit(JobMsg::Done(Summary {
		saved,
		failure: match stopped {
			Some(Stop::Failed(e)) => Some(e),
			_ => None,
		},
		cancelled,
		next_counter: allocator.next_counter(),
		discarded: false,
		blanks: 0,
	}));
}

fn process_pass(
	spec: &Spec,
	raster: &Raster,
	pass: usize,
	allocator: &mut NameAllocator,
	emit: Emit<'_>,
	saved: &mut u32,
) -> Result<(), Stop> {
	let plan = &spec.plan;
	let origin = plan.passes[pass].origin;
	for (index, output) in plan
		.outputs
		.iter()
		.enumerate()
		.filter(|(_, o)| o.pass == pass)
	{
		if spec.cancel.is_cancelled() {
			return Err(Stop::Cancelled);
		}
		emit(JobMsg::Working(index as u32));
		let resolved = match &output.adjust {
			AdjustPlan::Resolved(values) => *values,
			AdjustPlan::MeasureAtScan {
				defaults,
				adjust,
				mode,
			} => {
				let measured = measure(raster, &output.selection, origin);
				resolve(defaults, adjust, Some(&measured), mode)
			}
		};
		let picture = render(
			raster,
			&Geometry::Selection {
				selection: &output.selection,
				origin_mm: origin,
				edge: Edge::WHITE,
			},
			&resolved,
			&Cancel::Flag(spec.cancel.flag()),
		)
		.map_err(|e| match e {
			RenderError::Cancelled => Stop::Cancelled,
			RenderError::Empty => Stop::Failed(OutputError::Io {
				path: spec.dir.clone(),
				detail: "the selection holds no pixels".to_owned(),
			}),
		})?;
		let target = SaveTarget {
			fs: spec.fs.as_ref(),
			dir: &spec.dir,
			create_missing: spec.create_missing,
		};
		let file = save_raster(
			&target,
			allocator,
			index as u32 + 1,
			&picture,
			&spec.format,
			&spec.metadata,
		)
		.map_err(Stop::Failed)?;
		*saved += 1;
		emit(JobMsg::Saved {
			index: index as u32,
			saved: file,
			thumb: thumbnail(&picture),
		});
	}
	Ok(())
}

/// A picture no larger than [`THUMBNAIL`] on its long side, sampled from `raster`.
pub fn thumbnail(raster: &Raster) -> Thumb {
	thumbnail_to(raster, THUMBNAIL)
}

/// A picture no larger than `limit` on its long side, sampled from `raster`.
pub fn thumbnail_to(raster: &Raster, limit: u32) -> Thumb {
	let p = raster.params();
	let (w, h) = (raster.width().max(1), raster.height().max(1));
	let scale = (f64::from(limit) / f64::from(w.max(h))).min(1.0);
	let (tw, th) = (
		((f64::from(w) * scale).round() as u32).max(1),
		((f64::from(h) * scale).round() as u32).max(1),
	);
	let mut out = Vec::with_capacity(tw as usize * th as usize * 4);
	for ty in 0..th {
		let sy = ((u64::from(ty) * u64::from(h)) / u64::from(th)) as u32;
		let row = rows_to_rgba8(
			&PageParams {
				height: Some(1),
				..p
			},
			raster.row(sy.min(raster.height().saturating_sub(1))),
		);
		for tx in 0..tw {
			let sx = ((u64::from(tx) * u64::from(w)) / u64::from(tw)) as usize;
			out.extend_from_slice(&row[sx * 4..sx * 4 + 4]);
		}
	}
	Thumb {
		width: tw,
		height: th,
		rgba: Arc::new(out),
	}
}
