// Item detection in the app: after a preview, on request and when the sensitivity changes.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Detection (`docs/ui.md`, "Detect items"; WP-PLT-13 finds the items, this module puts them on the glass). The preview's
//! device pixels are kept as an `Arc<Raster>`; a worker thread runs `platen_imaging::detect` on it and measures each find
//! from its own pixels, and the result comes back as one message. The UI thread then merges it into the selections:
//!
//! - **Hand-made selections stay.** A selection is a *proposal* only while its rectangle and tilt are exactly what detection
//!   put there. Moving, resizing or turning one by hand makes it the person's, and a re-detect leaves it alone.
//! - **The same item keeps its adjustments.** A new find whose rectangle covers a proposal it replaces (intersection over
//!   union of at least [`SAME_ITEM`]) inherits that proposal's manual adjustments, Auto switch, tick and output turn. What Auto
//!   measured is always measured again, from the new rectangle.
//! - **Straighten.** With it on, a proposal keeps the tilt found and the scan job rotates the output upright. With it off the
//!   proposal is the item's upright bounding box, so the output is the item as it lies. Both geometries are measured up front,
//!   so the switch swaps them with no second pass.
//! - **Undo.** The merge is one step of the history (`crate::history`); Undo (the toast's button, Ctrl+Z) brings the selections back.

use std::collections::HashMap;
use std::sync::Arc;

use lintel_core::task::Task;
use lintel_widgets::toast::{Toast, ToastTone};
use platen_core::{AdjustDefaults, Measured, Raster, Rect, Selection};
use platen_imaging::adjust::measure;
use platen_imaging::detect::{DetectedItem, Sensitivity, detect, detect_document, tilted_iou};

use super::selections::Selections;
use super::{Offer, Phase};
use crate::app::Platen;
use crate::i18n::{keys, t, ui};
use crate::msg::{Kind, Msg, Pick};
use crate::settings::SizeChoice;

/// How much a new find must overlap a proposal it replaces to count as the same item (intersection over union).
pub const SAME_ITEM: f64 = 0.8;

/// A message about detection.
#[derive(Clone, Debug)]
pub enum DetectMsg {
	/// Detect items (the button, Ctrl+D, a changed sensitivity).
	Run,
	/// The worker finished.
	Done(Box<Outcome>),
}

/// What the worker found.
#[derive(Clone, Debug)]
pub struct Outcome {
	/// Which request this answers; an older one is dropped.
	pub generation: u64,
	/// The items, in reading order.
	pub found: Vec<Found>,
}

/// One item with its measurements in both geometries.
#[derive(Clone, Copy, Debug)]
pub struct Found {
	/// As detection returned it: the rectangle, the tilt and how sure it is.
	pub item: DetectedItem,
	/// The item's upright bounding box on the glass (what Straighten off proposes).
	pub upright: Rect,
	/// What Auto measures inside the tilted rectangle.
	pub tilted: Measured,
	/// What Auto measures inside the upright box.
	pub upright_measured: Measured,
}

/// A selection detection proposed: where the item was found, and which geometry the selection holds now.
#[derive(Clone, Copy, Debug)]
pub struct Proposal {
	/// The find.
	pub found: Found,
	/// Whether the selection holds the upright box (Straighten off) rather than the tilted rectangle.
	pub upright: bool,
}

impl Proposal {
	/// The rectangle and tilt the selection holds while it is still this proposal.
	pub fn geometry(&self) -> (Rect, f64) {
		self.geometry_for(self.upright)
	}

	fn geometry_for(&self, upright: bool) -> (Rect, f64) {
		if upright {
			(self.found.upright, 0.0)
		} else {
			(self.found.item.rect, self.found.item.angle_deg)
		}
	}

	fn measured_for(&self, upright: bool) -> Measured {
		if upright {
			self.found.upright_measured
		} else {
			self.found.tilted
		}
	}
}

/// What Auto measured for a selection, and the rectangle it measured (so a moved selection is not given a stale value).
#[derive(Clone, Copy, Debug)]
pub struct MeasuredAt {
	rect: Rect,
	angle: f64,
	/// The measurement.
	pub values: Measured,
}

/// Detection's part of the preview state.
#[derive(Clone, Debug, Default)]
pub struct DetectState {
	/// The preview's pixels, shared with the worker.
	raster: Option<Arc<Raster>>,
	/// Counts requests and previews; an answer for any other number is dropped.
	generation: u64,
	/// A worker is running.
	running: bool,
	/// A preview has just finished and Size may ask for detection.
	wanted: bool,
	/// The selections detection proposed, by id (kept for ids that Undo and Redo can bring back).
	proposals: HashMap<u64, Proposal>,
	/// What Auto measured, by selection id.
	measured: HashMap<u64, MeasuredAt>,
}

impl DetectState {
	/// A preview is starting: the pixels, and any answer still on its way, are out of date.
	pub(super) fn new_preview(&mut self) {
		self.generation += 1;
		self.raster = None;
		self.running = false;
		self.wanted = false;
		self.measured.clear();
	}

	/// A preview finished with these pixels.
	pub(super) fn preview_done(&mut self, raster: Option<Raster>) {
		self.raster = raster.map(Arc::new);
		self.wanted = self.raster.is_some();
	}

	/// Whether a worker is running.
	pub fn running(&self) -> bool {
		self.running
	}

	/// Whether there are pixels to detect on.
	pub fn ready(&self) -> bool {
		self.raster.is_some()
	}

	/// The preview's device pixels.
	pub fn raster(&self) -> Option<&Arc<Raster>> {
		self.raster.as_ref()
	}

	/// The proposal behind selection `id`, while the selection still holds its geometry.
	pub fn proposal(&self, id: u64, sel: &Selection) -> Option<&Proposal> {
		self.proposals
			.get(&id)
			.filter(|p| p.geometry() == (sel.rect, sel.angle_deg))
	}

	/// What Auto measured for selection `id`, when it was measured for the rectangle the selection holds now.
	pub fn measured(&self, id: u64, sel: &Selection) -> Option<Measured> {
		self.measured
			.get(&id)
			.filter(|m| m.rect == sel.rect && m.angle == sel.angle_deg)
			.map(|m| m.values)
	}
}

/// The upright bounding box of an item, kept on the glass.
fn upright_box(item: &DetectedItem, glass: (f64, f64)) -> Rect {
	let mut sel = Selection::new(item.rect);
	sel.angle_deg = item.angle_deg;
	let b = sel.bounding_box();
	let (x0, y0) = (b.x.max(0.0), b.y.max(0.0));
	let (x1, y1) = (b.right().min(glass.0), b.bottom().min(glass.1));
	Rect::new(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0))
}

/// The worker's job: detect, then measure each find from its own pixels in both geometries. Runs off the UI thread.
pub fn find(
	raster: &Raster,
	sensitivity: Sensitivity,
	kind: Kind,
	glass: (f64, f64),
) -> Vec<Found> {
	let items: Vec<DetectedItem> = match kind {
		Kind::Photo => detect(raster, sensitivity),
		Kind::Document => detect_document(raster, sensitivity).into_iter().collect(),
	};
	items
		.into_iter()
		.map(|item| {
			let upright = upright_box(&item, glass);
			let tilted = measure(raster, &item.selection(), (0.0, 0.0));
			let upright_measured = if item.angle_deg == 0.0 {
				tilted
			} else {
				measure(raster, &Selection::new(upright), (0.0, 0.0))
			};
			Found {
				item,
				upright,
				tilted,
				upright_measured,
			}
		})
		.collect()
}

/// What a merge did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Merged {
	/// The ids of the new proposals, in reading order.
	pub added: Vec<u64>,
	/// How many proposals were replaced.
	pub replaced: usize,
	/// Finds dropped because a hand-made selection already covers the item.
	pub covered: usize,
}

/// Merges `found` into `selections` (see the module notes). The active selection stays when it survives, follows a proposal
/// that took over from it, and is otherwise the first new proposal.
pub fn merge(
	selections: &mut Selections,
	state: &mut DetectState,
	found: &[Found],
	straighten: bool,
	defaults: &AdjustDefaults,
) -> Merged {
	let replaced: Vec<(u64, Selection)> = selections
		.items()
		.iter()
		.filter(|item| state.proposal(item.id, &item.sel).is_some())
		.map(|item| (item.id, item.sel))
		.collect();
	let kept: Vec<Selection> = selections
		.items()
		.iter()
		.filter(|item| replaced.iter().all(|(id, _)| *id != item.id))
		.map(|item| item.sel)
		.collect();
	let was_active = selections.active_id();
	let mut taken: Vec<u64> = Vec::new();
	let mut plans: Vec<(Selection, Found, Option<u64>)> = Vec::new();
	let mut covered = 0;
	for item in found {
		let proposal = Proposal {
			found: *item,
			upright: !straighten,
		};
		let (rect, angle) = proposal.geometry();
		if kept
			.iter()
			.any(|sel| tilted_iou((&rect, angle), (&sel.rect, sel.angle_deg)) >= SAME_ITEM)
		{
			covered += 1;
			continue;
		}
		let same = replaced
			.iter()
			.filter(|(id, _)| !taken.contains(id))
			.map(|(id, sel)| {
				(
					*id,
					sel,
					tilted_iou((&rect, angle), (&sel.rect, sel.angle_deg)),
				)
			})
			.filter(|(_, _, iou)| *iou >= SAME_ITEM)
			.max_by(|a, b| a.2.total_cmp(&b.2));
		let mut sel = Selection::with_defaults(rect, defaults);
		sel.angle_deg = angle;
		let mut from = None;
		if let Some((id, old, _)) = same {
			taken.push(id);
			from = Some(id);
			sel.adjust.manual = old.adjust.manual;
			sel.adjust.auto.enabled = old.adjust.auto.enabled;
			sel.included = old.included;
			sel.rotation = old.rotation;
		}
		plans.push((sel, *item, from));
	}
	let drop: Vec<u64> = replaced.iter().map(|(id, _)| *id).collect();
	selections.remove(&drop);
	let mut added = Vec::new();
	let mut active = was_active.filter(|id| selections.get(*id).is_some());
	for (sel, item, from) in plans {
		let Some(id) = selections.add_selection(sel) else {
			break;
		};
		let proposal = Proposal {
			found: item,
			upright: !straighten,
		};
		state.proposals.insert(id, proposal);
		state.measured.insert(
			id,
			MeasuredAt {
				rect: sel.rect,
				angle: sel.angle_deg,
				values: proposal.measured_for(proposal.upright),
			},
		);
		if from.is_some() && from == was_active {
			active = Some(id);
		}
		added.push(id);
	}
	selections.activate(None);
	selections.activate(active.or_else(|| added.first().copied()));
	Merged {
		added,
		replaced: drop.len(),
		covered,
	}
}

impl Platen {
	/// The sensitivity chosen in the tool strip.
	pub fn sensitivity(&self) -> Sensitivity {
		match self.picks[Pick::Sensitivity as usize] {
			0 => Sensitivity::Low,
			2 => Sensitivity::High,
			_ => Sensitivity::Normal,
		}
	}

	/// Whether Detect items can run now: a finished preview, no scan, no detection already under way.
	pub fn can_detect(&self) -> bool {
		self.preview.phase() == Phase::Done
			&& self.preview.detect.ready()
			&& !self.preview.detect.running
			&& !self.job.busy()
	}

	/// Right after a backend event: a finished preview with Size "Automatic" starts detection.
	pub(crate) fn detect_after_preview(&mut self) -> Task<Msg> {
		if !std::mem::take(&mut self.preview.detect.wanted) {
			return Task::none();
		}
		if self.form.size != SizeChoice::Automatic {
			return Task::none();
		}
		self.start_detect()
	}

	/// Starts the worker on the preview's pixels. A request that is already running is superseded.
	pub(crate) fn start_detect(&mut self) -> Task<Msg> {
		if self.preview.phase() != Phase::Done || self.job.busy() {
			return Task::none();
		}
		let Some(raster) = self.preview.detect.raster.clone() else {
			return Task::none();
		};
		self.preview.detect.generation += 1;
		self.preview.detect.running = true;
		let generation = self.preview.detect.generation;
		let (sensitivity, kind, glass) = (self.sensitivity(), self.form.kind, self.glass_mm());
		if self.detect_held {
			return Task::none();
		}
		// Latest wins: a run still going is dropped, and its answer never arrives (PLT-401). `find` cannot be stopped part
		// way, so a superseded run finishes on its pool thread and is thrown away.
		Task::blocking(move |_| {
			Msg::Detect(DetectMsg::Done(Box::new(Outcome {
				generation,
				found: find(&raster, sensitivity, kind, glass),
			})))
		})
		.keyed("detect")
		.label("detect")
	}

	/// A detection message.
	pub(crate) fn detect_update(&mut self, message: DetectMsg) -> Task<Msg> {
		match message {
			DetectMsg::Run => self.start_detect(),
			DetectMsg::Done(outcome) => self.detected(*outcome),
		}
	}

	/// The worker's answer: merged into the selections, with the toast and its Undo.
	fn detected(&mut self, outcome: Outcome) -> Task<Msg> {
		// A run superseded by another is never delivered (the task is keyed). One whose preview was replaced or reset
		// meanwhile still arrives, and the generation drops it; that check goes when the preview owns a task group (PLT-401).
		if outcome.generation != self.preview.detect.generation
			|| self.preview.phase() != Phase::Done
		{
			return Task::none();
		}
		self.preview.detect.running = false;
		if self.job.busy() {
			return Task::none();
		}
		let defaults = self.form.settings.adjust_defaults;
		let straighten = self.form.straighten;
		let merged = merge(
			&mut self.preview.selections,
			&mut self.preview.detect,
			&outcome.found,
			straighten,
			&defaults,
		);
		self.preview.limit_hit = !self.preview.selections.has_room();
		self.sync_form_from_active();
		for id in &merged.added {
			self.preview.note(*id, true);
		}
		if merged.added.is_empty() && merged.replaced == 0 {
			// Nothing changed: there is nothing to undo.
			self.preview.undo_offered = None;
			self.clear_undo_toast();
			return self.found_toast(0, false);
		}
		self.preview.undo_offered = Some(Offer::Found(merged.added.len()));
		self.offer_undo()
	}

	/// The "n items found" toast, with an Undo when something changed.
	pub(super) fn found_toast(&mut self, count: usize, undoable: bool) -> Task<Msg> {
		self.clear_undo_toast();
		let text = match count {
			0 => ui(keys::PLATEN_PREVIEW_TOAST_FOUND_NONE),
			1 => ui(keys::PLATEN_PREVIEW_TOAST_FOUND_ONE),
			n => t(keys::PLATEN_PREVIEW_TOAST_FOUND_MANY)
				.arg("count", n)
				.ui(),
		};
		let mut toast = Toast::new(ToastTone::Info, text).lasts(None);
		if undoable {
			toast = toast.action(
				ui(keys::PLATEN_PREVIEW_TOAST_UNDO),
				Msg::History(crate::history::HistoryMsg::Undo),
			);
		}
		let (id, announce) = self.toasts.push(toast);
		self.undo_toast = Some(id);
		announce
	}

	/// Straighten was switched: the proposals that are still as detected swap between the tilted and the upright geometry.
	pub(crate) fn apply_straighten(&mut self) {
		let upright = !self.form.straighten;
		let area = self.form.glass();
		let moved: Vec<(u64, Proposal)> = self
			.preview
			.selections
			.items()
			.iter()
			.filter_map(|item| {
				self.preview
					.detect
					.proposal(item.id, &item.sel)
					.filter(|p| p.upright != upright)
					.map(|p| (item.id, *p))
			})
			.collect();
		for (id, mut proposal) in moved {
			proposal.upright = upright;
			let (rect, angle) = proposal.geometry();
			if let Some(item) = self.preview.selections.get_mut(id) {
				item.sel.rect = rect;
				item.sel.angle_deg = angle;
				// The proposal already lies on the glass; this only guards a rounding at the edge.
				item.sel.clamp_to(&area);
				if (item.sel.rect, item.sel.angle_deg) != (rect, angle) {
					continue;
				}
			}
			self.preview.detect.proposals.insert(id, proposal);
			self.preview.detect.measured.insert(
				id,
				MeasuredAt {
					rect,
					angle,
					values: proposal.measured_for(upright),
				},
			);
			self.preview.note(id, true);
		}
		self.sync_form_from_active();
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn found(cx: f64, cy: f64, w: f64, h: f64, angle: f64) -> Found {
		let item = DetectedItem {
			rect: Rect::new(cx - w / 2.0, cy - h / 2.0, w, h),
			angle_deg: angle,
			kind: platen_imaging::detect::ItemKind::Photo,
			confidence: 1.0,
		};
		Found {
			item,
			upright: upright_box(&item, (215.9, 296.9)),
			tilted: Measured::NEUTRAL,
			upright_measured: Measured::NEUTRAL,
		}
	}

	fn defaults() -> AdjustDefaults {
		AdjustDefaults {
			auto: true,
			..AdjustDefaults::default()
		}
	}

	#[test]
	fn the_same_item_inherits_manual_values_and_new_ones_start_from_the_defaults() {
		let mut list = Selections::default();
		let mut state = DetectState::default();
		let first = [
			found(60.0, 60.0, 80.0, 60.0, 5.0),
			found(150.0, 200.0, 50.0, 70.0, 0.0),
		];
		let m = merge(&mut list, &mut state, &first, true, &defaults());
		assert_eq!((m.added.len(), m.replaced), (2, 0));
		let id = m.added[0];
		let item = list.get_mut(id).unwrap();
		item.sel.adjust.manual.brightness = Some(20);
		item.sel.adjust.auto.enabled = false;
		item.sel.included = false;
		// The same two items again, one nudged by a millimetre (IoU well over 0.8), one moved far away.
		let again = [
			found(61.0, 60.5, 80.0, 60.0, 5.0),
			found(40.0, 250.0, 50.0, 30.0, 0.0),
		];
		let m = merge(&mut list, &mut state, &again, true, &defaults());
		assert_eq!((m.added.len(), m.replaced), (2, 2));
		let heir = list.get(m.added[0]).unwrap().sel;
		assert_eq!(heir.adjust.manual.brightness, Some(20));
		assert!(!heir.adjust.auto.enabled && !heir.included);
		let fresh = list.get(m.added[1]).unwrap().sel;
		assert!(fresh.adjust.manual.is_empty() && fresh.adjust.auto.enabled && fresh.included);
	}

	#[test]
	fn a_hand_made_selection_survives_and_a_find_over_it_is_not_proposed_twice() {
		let mut list = Selections::default();
		let mut state = DetectState::default();
		let hand = list.add(Rect::new(10.0, 10.0, 30.0, 30.0)).unwrap();
		list.get_mut(hand).unwrap().sel.adjust.manual.contrast = Some(10);
		let first = [found(120.0, 120.0, 60.0, 60.0, 0.0)];
		merge(&mut list, &mut state, &first, true, &defaults());
		assert_eq!(list.len(), 2);
		// A proposal the person moved becomes theirs.
		let mine = list.items()[1].id;
		list.get_mut(mine).unwrap().sel.rect.x += 3.0;
		let again = [
			found(120.0, 120.0, 60.0, 60.0, 0.0),
			found(25.0, 25.0, 30.0, 30.0, 0.0),
		];
		let m = merge(&mut list, &mut state, &again, true, &defaults());
		// Both finds sit on selections the person owns now: nothing is proposed, nothing is lost.
		assert_eq!((m.added.len(), m.replaced, m.covered), (0, 0, 2));
		assert_eq!(list.len(), 2);
		assert_eq!(list.get(hand).unwrap().sel.adjust.manual.contrast, Some(10));
	}

	#[test]
	fn the_active_selection_follows_its_heir() {
		let mut list = Selections::default();
		let mut state = DetectState::default();
		let first = [
			found(60.0, 60.0, 80.0, 60.0, 0.0),
			found(150.0, 200.0, 50.0, 70.0, 0.0),
		];
		let m = merge(&mut list, &mut state, &first, true, &defaults());
		list.activate(Some(m.added[1]));
		let m = merge(&mut list, &mut state, &first, true, &defaults());
		assert_eq!(list.active_id(), Some(m.added[1]));
	}

	#[test]
	fn straighten_off_proposes_the_upright_box() {
		let mut list = Selections::default();
		let mut state = DetectState::default();
		let tilted = [found(100.0, 100.0, 80.0, 60.0, 10.0)];
		let m = merge(&mut list, &mut state, &tilted, false, &defaults());
		let sel = list.get(m.added[0]).unwrap().sel;
		assert_eq!(sel.angle_deg, 0.0);
		assert!(sel.rect.w > 80.0 && sel.rect.h > 60.0);
	}
}
