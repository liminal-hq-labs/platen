// The render worker's model side: each selection's adjusted pictures, their generations and what is shown.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Per-selection live preview (WP-PLT-16, PLT-59 to PLT-67, PLT-235 to PLT-241). The model keeps, for each selection, a generation
//! counter, the key of what it asked the worker for and of what is installed, Auto's measurement and the pictures.
//! After every `update` the model is *reconciled* with the worker: a selection whose geometry, turn, adjustments, the
//! document defaults or the colour mode differ from what its picture was made from gets one new request (latest wins, the
//! running one is cancelled). So every route that changes a selection (a slider message, Undo, Duplicate, detection, a typed
//! value, a drag released) reaches the worker the same way, and a manual value changes nothing but its own selection's picture.
//!
//! - **Glass.** Each selection's `render_in_place` tile is a [`RegionOverlay`](lintel_widgets::image_view::RegionOverlay)
//!   over the dimmed preview, the active one last (`preview::adjusted`).
//! - **Items.** The Items view's picture is `render` with the selection's geometry, requested only while that view is shown.
//! - **During a drag** nothing is rendered: the tile is drawn with the values it has, moved with the marquee. Auto is measured
//!   at the place reached when the drag has rested for 150 ms (a timer in the worker), and on release.
//! - **Stale results** (an older generation, an older preview) are dropped in `update`.

pub mod cache;
pub mod draft;
pub mod edit;
pub mod measure;
pub mod request;
pub mod worker;

use std::collections::{HashMap, HashSet};
use std::sync::atomic::Ordering;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use lintel_core::exec::{AbortOnDrop, Pool, TaskGroup};
use lintel_core::geometry::Point;
use lintel_core::task::Task;
use lintel_scene::image::Image;
use lintel_scene::live::LiveImage;
use lintel_widgets::marquee::MarqueeRect;
use platen_core::{
	AdjustDefaults, ColourMode, Measured, Rect, Rotation, Selection, SelectionAdjust,
};

use crate::app::Platen;
use crate::msg::{Msg, View};
use crate::preview::{Phase, selections, transform};

pub use edit::{AdjustField, AdjustMsg, AdjustTarget};
pub use measure::{MeasuredAt, SETTLE_MS};
use request::{Counters, HistRequest, Measure, Request};
use worker::Half;

/// How many threads render previews at once: one, today's behaviour and memory (PLT-411). A second is a one-line change once
/// the 8 MB of scratch each takes is measured against the 48 MB budget (owner decision 49).
pub const RENDER_THREADS: usize = 1;

/// Where the histogram waits in the render pool's queue: behind every picture (those take 0 to 2).
const HISTOGRAM_PRIORITY: u8 = 250;

/// Which of a selection's pictures a tile is.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TileKind {
	/// The selection where it lies on the glass.
	Glass,
	/// The selection straightened and turned, for the Items view.
	Item,
}

/// How far a picture has got.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Stage {
	/// The half-scale picture a big selection shows first.
	Draft,
	/// The picture at the preview's own resolution.
	Full,
}

/// The pixels of one picture, as the worker made them.
pub struct TileData {
	/// Left column of the box in the raster it was made from.
	pub x: u32,
	/// Top row.
	pub y: u32,
	/// Width in pixels.
	pub width: u32,
	/// Height in pixels.
	pub height: u32,
	/// How many times smaller than the preview raster the pixels are (2 for a draft).
	pub scale: u32,
	/// RGBA8, straight alpha.
	pub rgba: Vec<u8>,
	/// The mean of the luma over the opaque pixels, for the model query and the tests.
	pub mean_luma: f32,
	/// A hash of the pixels, so two pictures can be compared without sending them.
	pub checksum: u64,
}

impl TileData {
	/// A picture with its statistics.
	pub fn new(x: u32, y: u32, width: u32, height: u32, scale: u32, rgba: Vec<u8>) -> TileData {
		let mut sum = 0_u64;
		let mut count = 0_u64;
		let mut hash = 0xcbf2_9ce4_8422_2325_u64;
		for pixel in rgba.as_chunks::<4>().0 {
			if pixel[3] != 0 {
				sum += (u64::from(pixel[0]) * 54
					+ u64::from(pixel[1]) * 183
					+ u64::from(pixel[2]) * 19)
					>> 8;
				count += 1;
			}
			let word = u32::from_le_bytes([pixel[0], pixel[1], pixel[2], pixel[3]]);
			hash = (hash ^ u64::from(word)).wrapping_mul(0x0100_0000_01b3);
		}
		TileData {
			x,
			y,
			width,
			height,
			scale,
			rgba,
			mean_luma: if count == 0 {
				0.0
			} else {
				sum as f32 / count as f32
			},
			checksum: hash,
		}
	}
}

impl std::fmt::Debug for TileData {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.debug_struct("TileData")
			.field("box", &(self.x, self.y, self.width, self.height))
			.field("scale", &self.scale)
			.field("checksum", &self.checksum)
			.finish_non_exhaustive()
	}
}

/// Counts of 256 levels for red, green and blue.
pub type Counts = [[u32; 256]; 3];

/// The levels strip's data: counts of a selection's own pixels, and the same pixels through its adjustments.
#[derive(Clone, Debug)]
pub struct Histogram {
	/// The selection they are of, or `None` for the whole preview.
	pub id: Option<u64>,
	/// The pixels as scanned.
	pub before: Arc<Counts>,
	/// The pixels as adjusted (none in the Default scope).
	pub after: Option<Arc<Counts>>,
}

/// What the worker says.
#[derive(Clone, Debug)]
pub enum RenderEvent {
	/// Counts of a selection's pixels (the levels strip).
	Histogram {
		/// The selection, or `None` for the whole preview.
		id: Option<u64>,
		/// The preview they are of.
		epoch: u64,
		/// The request they answer.
		key: u64,
		/// As scanned.
		before: Arc<Counts>,
		/// As adjusted.
		after: Option<Arc<Counts>>,
	},
	/// Auto measured a selection's own pixels.
	Measured {
		/// The selection.
		id: u64,
		/// The preview it was measured on.
		epoch: u64,
		/// The rectangle and tilt measured.
		geometry: (Rect, f64),
		/// The measurement.
		values: Measured,
	},
	/// A picture is made.
	Tile {
		/// The selection.
		id: u64,
		/// The preview it was made from.
		epoch: u64,
		/// The request it answers; one older than the selection's newest is dropped.
		generation: u64,
		/// Which picture.
		kind: TileKind,
		/// Draft or full.
		stage: Stage,
		/// The pixels.
		tile: Arc<TileData>,
	},
	/// The selection holds no pixels in the preview: there is no picture to make.
	Empty {
		/// The selection.
		id: u64,
		/// The preview.
		epoch: u64,
		/// The request.
		generation: u64,
	},
	/// A drag of this selection has rested (its settle timer ran out).
	Settle {
		/// The selection.
		id: u64,
		/// Which arming of the timer.
		ticket: u64,
	},
}

/// What a picture was made from: if any part differs, the picture is out of date.
#[derive(Clone, Debug, PartialEq)]
struct Key {
	geometry: (Rect, f64),
	rotation: Rotation,
	adjust: SelectionAdjust,
	context: u64,
}

/// What a histogram was counted from.
#[derive(Clone, Debug, PartialEq)]
struct HistKey {
	id: Option<u64>,
	epoch: u64,
	picture: Option<Key>,
	measured: bool,
}

/// One picture of a selection, as shown.
pub struct TileImage {
	/// What the viewer draws.
	pub image: Image,
	/// The in-place image of the active selection, written a band at a time.
	live: Option<LiveImage>,
	/// The rectangle and tilt this was made for.
	pub geometry: (Rect, f64),
	/// Where its box lies on the glass in millimetres: the middle and the size.
	pub centre: (f64, f64),
	/// The size of the box in millimetres.
	pub size: (f64, f64),
	/// Draft or full.
	pub stage: Stage,
	/// The request it answers.
	pub generation: u64,
	/// The size in pixels.
	pub pixels: (u32, u32),
	/// The mean luma of its opaque pixels.
	pub mean_luma: f32,
	/// A hash of its pixels.
	pub checksum: u64,
	bytes: usize,
}

#[derive(Default)]
struct Slot {
	/// What the newest request for this picture was made from.
	requested: Option<Key>,
	/// What the shown picture was made from.
	installed: Option<Key>,
	tile: Option<TileImage>,
}

#[derive(Default)]
struct Entry {
	/// The newest request's number.
	generation: u64,
	glass: Slot,
	item: Slot,
	measured: Option<MeasuredAt>,
	/// Counts the arming of the settle timer.
	ticket: u64,
	/// The drag rectangle the timer was last armed for.
	live_seen: Option<MarqueeRect>,
	/// When it was last in view or active (for the cache).
	shown: u64,
	/// 0 active, 1 in view, 2 the rest.
	rank: u8,
	/// Its glass picture was let go for room and is made again when it is wanted.
	evicted: bool,
	/// Its newest render job; dropping it (the selection is gone, or the preview is new) stops the job.
	job: Option<AbortOnDrop>,
	/// Its settle timer while a drag is under way; dropping it disarms the timer.
	settle: Option<AbortOnDrop>,
}

/// A request that was made, for the latency test.
#[derive(Copy, Clone, Debug)]
pub struct Submitted {
	/// The selection.
	pub id: u64,
	/// The request number.
	pub generation: u64,
	/// When the model handed it to the worker.
	pub at: Instant,
}

/// A picture that was installed, for the latency test.
#[derive(Copy, Clone, Debug)]
pub struct Installed {
	/// The frame stamp this made the model reach.
	pub stamp: u64,
	/// The selection.
	pub id: u64,
	/// The request it answers.
	pub generation: u64,
	/// Which picture.
	pub kind: TileKind,
	/// Draft or full.
	pub stage: Stage,
	/// When the model took it.
	pub at: Instant,
}

/// The most requests and installs kept for the tests.
const LOG_CAP: usize = 4096;

/// The render worker, its pictures and what is shown.
pub struct RenderState {
	/// The render pool: one thread owned by Platen, so a scan or a detection can never starve the preview (PLT-411).
	pool: Pool,
	/// Every job and timer of the current preview; a new preview drops it.
	group: TaskGroup,
	counters: Arc<Counters>,
	/// The half-scale copy of the current preview's raster, filled by the first job that needs it.
	half: Half,
	raster_key: Option<usize>,
	epoch: u64,
	entries: HashMap<u64, Entry>,
	context: Option<(AdjustDefaults, ColourMode)>,
	context_version: u64,
	seq: u64,
	tick: u64,
	dropped: u64,
	/// "Show adjustments" (on by default); off draws no tile.
	pub(crate) show: bool,
	/// "Before" is held: the selection being edited (every selection, in the Default scope) draws no tile while it is.
	pub(crate) before: bool,
	/// The Adjustments section has been opened for the first finished preview.
	pub(crate) opened_once: bool,
	/// The adjustments Copy took (Paste lays them on a selection).
	pub(crate) clipboard: Option<SelectionAdjust>,
	/// What the newest histogram request was made for, and its number.
	hist_wanted: Option<(HistKey, u64)>,
	hist: Option<(HistKey, Histogram)>,
	hist_seq: u64,
	submitted: Vec<Submitted>,
	installed: Vec<Installed>,
}

impl Default for RenderState {
	fn default() -> Self {
		RenderState {
			pool: Pool::new("platen-render", RENDER_THREADS),
			group: TaskGroup::new(),
			counters: Arc::new(Counters::default()),
			half: Arc::new(OnceLock::new()),
			raster_key: None,
			epoch: 0,
			entries: HashMap::new(),
			context: None,
			context_version: 0,
			seq: 0,
			tick: 0,
			dropped: 0,
			show: true,
			before: false,
			opened_once: false,
			clipboard: None,
			hist_wanted: None,
			hist: None,
			hist_seq: 0,
			submitted: Vec::new(),
			installed: Vec::new(),
		}
	}
}

/// Pushes onto a log kept to [`LOG_CAP`] entries.
fn log<T>(list: &mut Vec<T>, item: T) {
	if list.len() >= LOG_CAP {
		list.remove(0);
	}
	list.push(item);
}

impl RenderState {
	/// What Auto measured for selection `id`, with the rectangle it was measured from.
	pub fn measured(&self, id: u64) -> Option<&MeasuredAt> {
		self.entries.get(&id)?.measured.as_ref()
	}

	/// The frame stamp: how many times what is drawn has changed.
	pub fn stamp(&self) -> u64 {
		self.seq
	}

	/// The current preview's number; a new preview makes a new one.
	pub fn epoch(&self) -> u64 {
		self.epoch
	}

	/// The picture of `kind` that selection `id` shows now.
	pub fn tile(&self, id: u64, kind: TileKind) -> Option<&TileImage> {
		let entry = self.entries.get(&id)?;
		match kind {
			TileKind::Glass => entry.glass.tile.as_ref(),
			TileKind::Item => entry.item.tile.as_ref(),
		}
	}

	/// The newest request number for `id`.
	pub fn generation(&self, id: u64) -> u64 {
		self.entries.get(&id).map_or(0, |entry| entry.generation)
	}

	/// What the worker has done: requests started, finished, cancelled and measurements taken.
	pub fn counters(&self) -> (u64, u64, u64, u64) {
		self.counters.snapshot()
	}

	/// Results dropped because they were stale.
	pub fn dropped(&self) -> u64 {
		self.dropped
	}

	/// Whether every picture asked for is shown and the worker has nothing waiting.
	pub fn idle(&self) -> bool {
		self.counters.running.load(Ordering::SeqCst) == 0
			&& self.entries.values().all(|e| {
				e.glass.requested == e.glass.installed && e.item.requested == e.item.installed
			})
	}

	/// The requests made, oldest first.
	pub fn submitted(&self) -> &[Submitted] {
		&self.submitted
	}

	/// The pictures installed, oldest first.
	pub fn installs(&self) -> &[Installed] {
		&self.installed
	}

	/// Whether the tiles are drawn at all ("Show adjustments" on; "Before" held takes away the edited selection's only).
	pub fn drawn(&self) -> bool {
		self.show
	}

	/// Whether "Before" is held.
	pub fn before_held(&self) -> bool {
		self.before
	}

	/// "Show adjustments" is on.
	pub fn shown(&self) -> bool {
		self.show
	}

	/// The counts for the levels strip, when they are of what the strip is showing: `id` (none: the whole preview).
	pub fn histogram(&self, id: Option<u64>) -> Option<&Histogram> {
		self.hist
			.as_ref()
			.filter(|(_, h)| h.id == id)
			.map(|(_, h)| h)
	}

	/// Histograms the worker has made.
	pub fn histograms_made(&self) -> u64 {
		self.counters.histograms.load(Ordering::Relaxed)
	}

	/// Whether a histogram is asked for and not yet in.
	pub fn histogram_pending(&self) -> bool {
		self.counters.hist_running.load(Ordering::SeqCst) != 0
			|| self
				.hist_wanted
				.as_ref()
				.is_some_and(|(key, _)| self.hist.as_ref().is_none_or(|(have, _)| have != key))
	}

	/// The bytes all tiles hold.
	pub fn bytes(&self) -> usize {
		self.entries
			.values()
			.map(|e| {
				e.glass.tile.as_ref().map_or(0, |t| t.bytes)
					+ e.item.tile.as_ref().map_or(0, |t| t.bytes)
			})
			.sum()
	}

	/// A new preview raster, or none: every picture belonged to the old one.
	fn reset(&mut self, key: Option<usize>) {
		self.raster_key = key;
		self.epoch += 1;
		if !self.entries.is_empty() {
			self.seq += 1;
		}
		self.entries.clear();
		self.hist = None;
		self.hist_wanted = None;
		// Everything asked for the old raster stops at its next check (the old group drops, and so do the jobs' guards).
		self.group = TaskGroup::new();
		self.half = Arc::new(OnceLock::new());
	}

	/// The levels strip's counts: behind every picture in the queue, and replaced by a newer ask.
	fn histogram_job(&self, request: HistRequest, raster: Arc<platen_core::Raster>) -> Task<Msg> {
		let counters = Arc::clone(&self.counters);
		Task::blocking_stream(move |out, token| {
			worker::histogram_job(&request, &raster, &counters, out, token);
		})
		.on(&self.pool)
		.keyed("histogram")
		.in_group(&self.group)
		.priority(HISTOGRAM_PRIORITY)
		.label("histogram")
	}

	/// The render job for `request` on the render pool: latest wins per selection, stopped with the selection or the preview.
	/// `rank` is its place in the queue: the active selection 0, the visible ones 1, the rest 2.
	fn job(&mut self, request: Request, raster: Arc<platen_core::Raster>, rank: u8) -> Task<Msg> {
		let id = request.id;
		let counters = Arc::clone(&self.counters);
		let half = Arc::clone(&self.half);
		let (task, handle) = Task::blocking_stream(move |out, token| {
			worker::render_job(&request, &raster, &half, &counters, out, token);
		})
		.on(&self.pool)
		.keyed(("render", id))
		.in_group(&self.group)
		.priority(rank)
		.label("render")
		.with_handle();
		if let Some(entry) = self.entries.get_mut(&id) {
			entry.job = Some(handle.abort_on_drop());
		}
		task
	}
}

/// Whether the selection has enough preview pixels to be drawn as a draft first; see [`draft`].
fn wants_draft(selection: &Selection, pixels_per_mm: f64) -> bool {
	selection.rect.w * selection.rect.h * pixels_per_mm * pixels_per_mm > draft::DRAFT_ABOVE_PIXELS
}

impl Platen {
	/// Asks the render pool for a picture of every selection whose model and picture disagree. Called at the end of every
	/// `update`; it does nothing when nothing changed. Returns the jobs and timers to start: one keyed job per selection, so a
	/// newer one replaces the older (PLT-410).
	pub(crate) fn render_reconcile(&mut self) -> Task<Msg> {
		let raster = if self.preview.phase() == Phase::Done {
			self.preview.detect_state().raster().cloned()
		} else {
			None
		};
		let key = raster.as_ref().map(|r| Arc::as_ptr(r) as usize);
		if key != self.render.raster_key {
			self.render.reset(key);
		}
		let Some(raster) = raster else {
			return Task::none();
		};
		let mut tasks: Vec<Task<Msg>> = Vec::new();
		let mut jobs: Vec<(Request, u8)> = Vec::new();
		let pixels_per_mm = f64::from(raster.params().dpi) / 25.4;
		let mode = self.form.settings.mode.clone();
		let defaults = self.form.settings.adjust_defaults;
		if self.render.context.as_ref() != Some(&(defaults, mode.clone())) {
			self.render.context = Some((defaults, mode.clone()));
			self.render.context_version += 1;
		}
		let context = self.render.context_version;
		let items_view = self.view == View::Items;
		let visible = self.visible_mm();
		let active = self.preview.selections().active_id();
		let live: HashMap<u64, MarqueeRect> = self
			.preview
			.live()
			.iter()
			.map(|(id, rect)| (id.0, *rect))
			.collect();
		let list: Vec<(u64, Selection)> = self
			.preview
			.selections()
			.items()
			.iter()
			.map(|item| (item.id, item.sel))
			.collect();
		let present: HashSet<u64> = list.iter().map(|(id, _)| *id).collect();
		let render = &mut self.render;
		render.tick += 1;
		let now = Instant::now();

		let gone: Vec<u64> = render
			.entries
			.keys()
			.copied()
			.filter(|id| !present.contains(id))
			.collect();
		for id in gone {
			render.entries.remove(&id);
			render.seq += 1;
		}

		let mut free = cache::CAP_BYTES.saturating_sub(render.bytes());
		for (id, sel) in &list {
			let rank = if active == Some(*id) {
				0
			} else if visible.is_none_or(|v| overlaps(&v, &sel.bounding_box())) {
				1
			} else {
				2
			};
			let entry = render.entries.entry(*id).or_default();
			entry.rank = rank;
			if rank < 2 {
				entry.shown = render.tick;
			}
			// A picture let go for room is made again when its selection is active, or in view and the cache has room.
			if entry.evicted {
				let b = sel.bounding_box();
				let wanted = (b.w * b.h * pixels_per_mm * pixels_per_mm * 4.0) as usize;
				if rank == 0 || (rank == 1 && wanted <= free) {
					entry.evicted = false;
					free = free.saturating_sub(wanted);
				}
			}
			// Mid-drag: the picture is drawn with the values it has, moved with the marquee; a rest of 150 ms measures where
			// the drag has got to (`render_event`, Settle).
			if let Some(rect) = live.get(id) {
				if entry.live_seen != Some(*rect) {
					entry.live_seen = Some(*rect);
					entry.ticket += 1;
					let ticket = entry.ticket;
					let timer = Task::after(
						Duration::from_millis(SETTLE_MS),
						Msg::Render(RenderEvent::Settle { id: *id, ticket }),
					)
					.keyed(("settle", *id))
					.in_group(&render.group)
					.label("settle")
					.with_handle();
					entry.settle = Some(timer.1.abort_on_drop());
					tasks.push(timer.0);
				}
				continue;
			}
			if entry.live_seen.take().is_some() {
				entry.settle = None;
			}
			// The Items view's picture is only kept while that view is shown.
			if !items_view && entry.item.tile.is_some() {
				entry.item = Slot::default();
			}
			let geometry = (sel.rect, sel.angle_deg);
			let glass_key = Key {
				geometry,
				rotation: Rotation::NONE,
				adjust: sel.adjust,
				context,
			};
			let item_key = Key {
				rotation: sel.rotation,
				..glass_key.clone()
			};
			let want_glass = !entry.evicted;
			let want_item = items_view;
			let glass_new = want_glass && entry.glass.requested.as_ref() != Some(&glass_key);
			let item_new = want_item && entry.item.requested.as_ref() != Some(&item_key);
			if !glass_new && !item_new {
				continue;
			}
			let glass =
				want_glass && (glass_new || entry.glass.installed.as_ref() != Some(&glass_key));
			let item = want_item && (item_new || entry.item.installed.as_ref() != Some(&item_key));
			// What this request does not cover is cancelled with the one it replaces: back to what is shown.
			entry.glass.requested = if glass {
				Some(glass_key)
			} else {
				entry.glass.installed.clone()
			};
			entry.item.requested = if item {
				Some(item_key)
			} else {
				entry.item.installed.clone()
			};
			let measure = if !measure::needs_measuring(sel, &defaults, &mode) {
				Measure::Skip
			} else if let Some(m) = entry.measured.filter(|m| m.is_of(geometry)) {
				Measure::Known(m.values)
			} else if let Some(values) = self.preview.detect_state().measured(*id, sel) {
				entry.measured = Some(MeasuredAt {
					rect: sel.rect,
					angle: sel.angle_deg,
					values,
				});
				Measure::Known(values)
			} else {
				Measure::Take
			};
			entry.generation += 1;
			let request = Request {
				id: *id,
				generation: entry.generation,
				epoch: render.epoch,
				selection: *sel,
				defaults,
				mode: mode.clone(),
				measure,
				glass,
				draft: glass && wants_draft(sel, pixels_per_mm),
				item,
			};
			log(
				&mut render.submitted,
				Submitted {
					id: *id,
					generation: request.generation,
					at: now,
				},
			);
			jobs.push((request, rank));
		}
		// The levels strip's counts: of the active selection once its picture is in, else of the whole preview. The worker
		// takes them only when no picture is waiting, so a drag never waits for them.
		let epoch = render.epoch;
		let target = active.and_then(|id| {
			let entry = render.entries.get(&id)?;
			let key = entry.glass.installed.clone()?;
			(entry.glass.requested.as_ref() == Some(&key)).then(|| {
				let sel = list.iter().find(|(i, _)| *i == id).map(|(_, s)| *s)?;
				let measured = entry.measured.filter(|m| m.is_of(key.geometry));
				Some((
					HistKey {
						id: Some(id),
						epoch,
						picture: Some(key),
						measured: measured.is_some(),
					},
					Some(sel),
					measured.map(|m| m.values),
				))
			})?
		});
		let target = match (active, target) {
			(Some(_), target) => target,
			(None, _) => Some((
				HistKey {
					id: None,
					epoch,
					picture: None,
					measured: false,
				},
				None,
				None,
			)),
		};
		if let Some((key, sel, measured)) = target
			&& render.hist_wanted.as_ref().map(|(k, _)| k) != Some(&key)
		{
			render.hist_seq += 1;
			render.hist_wanted = Some((key.clone(), render.hist_seq));
			let request = HistRequest {
				id: key.id,
				epoch,
				key: render.hist_seq,
				selection: sel.unwrap_or_else(|| Selection::new(Rect::new(0.0, 0.0, 1.0, 1.0))),
				defaults,
				mode: mode.clone(),
				measured,
				after: key.id.is_some(),
			};
			tasks.push(render.histogram_job(request, Arc::clone(&raster)));
		}
		for (request, rank) in jobs {
			let job = self.render.job(request, Arc::clone(&raster), rank);
			tasks.push(job);
		}
		Task::batch(tasks)
	}

	/// The part of the glass the viewer shows, in millimetres.
	fn visible_mm(&self) -> Option<Rect> {
		let geometry = transform::geometry(self);
		let view = self.preview.view().resolve(&geometry);
		let size = transform::viewport(self);
		let (a, b) = (
			view.to_content(Point::new(0.0, 0.0)),
			view.to_content(Point::new(size.width, size.height)),
		);
		let (x0, x1) = (a.x.min(b.x), a.x.max(b.x));
		let (y0, y1) = (a.y.min(b.y), a.y.max(b.y));
		(x1 > x0 && y1 > y0).then(|| Rect::new(x0, y0, x1 - x0, y1 - y0))
	}

	/// What the worker said.
	pub(crate) fn render_event(&mut self, event: RenderEvent) -> Task<Msg> {
		match event {
			RenderEvent::Histogram {
				id,
				epoch,
				key,
				before,
				after,
			} => {
				if epoch == self.render.epoch
					&& let Some((wanted, seq)) = self.render.hist_wanted.clone()
					&& seq == key
				{
					self.render.hist = Some((wanted, Histogram { id, before, after }));
				}
			}
			RenderEvent::Measured {
				id,
				epoch,
				geometry,
				values,
			} => {
				if epoch == self.render.epoch
					&& let Some(entry) = self.render.entries.get_mut(&id)
				{
					entry.measured = Some(MeasuredAt {
						rect: geometry.0,
						angle: geometry.1,
						values,
					});
				}
			}
			RenderEvent::Tile {
				id,
				epoch,
				generation,
				kind,
				stage,
				tile,
			} => self.install_tile(id, epoch, generation, kind, stage, &tile),
			RenderEvent::Empty {
				id,
				epoch,
				generation,
			} => {
				if epoch == self.render.epoch
					&& let Some(entry) = self.render.entries.get_mut(&id)
					&& entry.generation == generation
				{
					entry.glass.installed = entry.glass.requested.clone();
					entry.item.installed = entry.item.requested.clone();
				}
			}
			RenderEvent::Settle { id, ticket } => return self.settle(id, ticket),
		}
		Task::none()
	}

	/// A drag of `id` has rested: measures at the place it has reached and renders there.
	fn settle(&mut self, id: u64, ticket: u64) -> Task<Msg> {
		let Some(rect) = self
			.preview
			.live()
			.iter()
			.find(|(marquee, _)| marquee.0 == id)
			.map(|(_, rect)| *rect)
		else {
			return Task::none();
		};
		let Some(raster) = self.preview.detect_state().raster().cloned() else {
			return Task::none();
		};
		let Some(item) = self.preview.selections().get(id) else {
			return Task::none();
		};
		let (area, angle) = selections::to_selection_geometry(rect);
		let mut sel = item.sel;
		sel.rect = area;
		sel.angle_deg = angle;
		let mode = self.form.settings.mode.clone();
		let defaults = self.form.settings.adjust_defaults;
		let render = &mut self.render;
		let context = render.context_version;
		let Some(entry) = render.entries.get_mut(&id) else {
			return Task::none();
		};
		if entry.ticket != ticket {
			return Task::none();
		}
		let key = Key {
			geometry: (sel.rect, sel.angle_deg),
			rotation: Rotation::NONE,
			adjust: sel.adjust,
			context,
		};
		entry.glass.requested = Some(key);
		entry.item.requested = entry.item.installed.clone();
		entry.generation += 1;
		let ppm = f64::from(raster.params().dpi) / 25.4;
		let measure = if measure::needs_measuring(&sel, &defaults, &mode) {
			Measure::Take
		} else {
			Measure::Skip
		};
		let request = Request {
			id,
			generation: entry.generation,
			epoch: render.epoch,
			selection: sel,
			defaults,
			mode,
			measure,
			glass: true,
			draft: wants_draft(&sel, ppm),
			item: false,
		};
		log(
			&mut render.submitted,
			Submitted {
				id,
				generation: request.generation,
				at: Instant::now(),
			},
		);
		let rank = entry.rank;
		render.job(request, raster, rank)
	}

	/// Takes a picture the worker made, unless it is stale.
	fn install_tile(
		&mut self,
		id: u64,
		epoch: u64,
		generation: u64,
		kind: TileKind,
		stage: Stage,
		tile: &TileData,
	) {
		let Some(size) = self
			.preview
			.detect_state()
			.raster()
			.map(|raster| (raster.width(), raster.height()))
		else {
			return;
		};
		// The viewer stretches the preview over the whole glass, so a tile is placed with the picture's own pixels per
		// millimetre (a hair different from the dpi when the width does not divide evenly).
		let (glass_w, glass_h) = self.glass_mm();
		let (ppm_x, ppm_y) = (f64::from(size.0) / glass_w, f64::from(size.1) / glass_h);
		let is_active = self.preview.selections().active_id() == Some(id);
		let render = &mut self.render;
		let current = epoch == render.epoch
			&& render
				.entries
				.get(&id)
				.is_some_and(|entry| entry.generation == generation);
		if !current {
			render.dropped += 1;
			return;
		}
		let entry = render.entries.get_mut(&id).expect("checked above");
		let slot = match kind {
			TileKind::Glass => &mut entry.glass,
			TileKind::Item => &mut entry.item,
		};
		let Some(key) = slot.requested.clone() else {
			return;
		};
		let keep_live = kind == TileKind::Glass && is_active;
		let mut live = slot.tile.take().and_then(|t| t.live);
		let image = if keep_live {
			let mut image = live
				.take()
				.filter(|l| (l.width(), l.height()) == (tile.width, tile.height))
				.unwrap_or_else(|| LiveImage::new(tile.width, tile.height, [0; 4]));
			image.write_rows(0, &tile.rgba);
			let snapshot = image.image();
			live = Some(image);
			Some(snapshot)
		} else {
			live = None;
			Image::from_rgba8(tile.width, tile.height, &tile.rgba)
		};
		let Some(image) = image else {
			return;
		};
		let scale = f64::from(tile.scale);
		let (w_mm, h_mm) = (
			f64::from(tile.width) * scale / ppm_x,
			f64::from(tile.height) * scale / ppm_y,
		);
		let centre = (
			(f64::from(tile.x) * scale) / ppm_x + w_mm / 2.0,
			(f64::from(tile.y) * scale) / ppm_y + h_mm / 2.0,
		);
		let bytes =
			tile.width as usize * tile.height as usize * 4 * if live.is_some() { 2 } else { 1 };
		slot.tile = Some(TileImage {
			image,
			live,
			geometry: key.geometry,
			centre,
			size: (w_mm, h_mm),
			stage,
			generation,
			pixels: (tile.width, tile.height),
			mean_luma: tile.mean_luma,
			checksum: tile.checksum,
			bytes,
		});
		if stage == Stage::Full {
			slot.installed = Some(key);
		}
		render.seq += 1;
		let stamp = render.seq;
		log(
			&mut render.installed,
			Installed {
				stamp,
				id,
				generation,
				kind,
				stage,
				at: Instant::now(),
			},
		);
		self.evict_tiles();
	}

	/// Lets go of the pictures shown longest ago when the tiles hold more than the cache allows (never the active selection's).
	fn evict_tiles(&mut self) {
		let render = &mut self.render;
		let held: Vec<cache::Held> = render
			.entries
			.iter()
			.map(|(id, e)| cache::Held {
				id: *id,
				bytes: e.glass.tile.as_ref().map_or(0, |t| t.bytes)
					+ e.item.tile.as_ref().map_or(0, |t| t.bytes),
				shown: e.shown,
				keep: e.rank == 0,
			})
			.collect();
		for id in cache::evict(&held, cache::CAP_BYTES) {
			if let Some(entry) = render.entries.get_mut(&id) {
				entry.glass = Slot::default();
				entry.item = Slot::default();
				entry.evicted = true;
				render.seq += 1;
			}
		}
	}
}

/// Whether two rectangles share any area.
fn overlaps(a: &Rect, b: &Rect) -> bool {
	a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}
