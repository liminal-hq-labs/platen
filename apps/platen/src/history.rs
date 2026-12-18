// One undo and redo history for everything a person does to the items.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Undo and Redo (WP-PLT-33, PLT-380 to PLT-389). There is one history. It covers drawing, moving, resizing, turning, removing
//! and ticking an item, finding items, and every change to the adjustments (a slider drag is one step; Auto, a reset and a
//! correction are one step each).
//!
//! **How a step is kept.** The model that changes is small: the list of selections (rectangle, tilt, turn, tick and
//! adjustments, with the active one) and the document's adjustment defaults. Around every message that can change either,
//! `Platen::update` takes a [`Snapshot`] before and compares it with the model after; a difference becomes one [`Entry`]
//! that keeps the parts that changed, as they were. Undo swaps an entry's parts with the live model and puts what was there
//! on the redo side, so Redo is the same swap the other way. A step therefore never needs to know how its change was made,
//! and a new route that edits the selections is covered with no further code (PLT-381).
//!
//! **A drag** (a slider) sends drafts: the first draft keeps the snapshot from before it, the release's commit uses that as
//! the "before", and the whole drag is one step. A marquee drag never changes the model until its release.
//!
//! **Limits.** 64 steps, as the adjustment stack was (PLT-237). A new step empties the redo side; a new preview empties both
//! (the selections of the old picture are gone from view and the steps would not mean what they said). The history belongs to
//! the preview pane's state, so a different scanner starts with none.
//!
//! **What the person is told.** A change of state is announced aloud, "Undone: item drawn.", and the menu and the shortcuts
//! window list the commands. Undo and Redo are disabled when there is nothing to do ([`Platen::can_undo`],
//! [`Platen::can_redo`]); the title bar's buttons will ask the same and send the same [`HistoryMsg`]s.

use lintel_core::task::{Command, Task};
use lintel_widgets::image_view::MarqueeEvent;
use platen_core::AdjustDefaults;

use crate::app::Platen;
use crate::i18n::{Key, keys, t, ui};
use crate::msg::Msg;
use crate::preview::CanvasMsg;
use crate::preview::detect::DetectMsg;
use crate::preview::items::ItemsMsg;
use crate::preview::selections::Selections;
use crate::render::{AdjustField, AdjustMsg};

/// How many steps the history keeps on each side.
pub const DEPTH: usize = 64;

/// The messages that run the history: the menu, the shortcuts, the toasts' Undo buttons and (later) the title bar's buttons.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum HistoryMsg {
	/// Take back the last step.
	Undo,
	/// Do the step that was taken back.
	Redo,
}

/// What a step did, in the words an announcement uses.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Step {
	/// An item was drawn on the glass.
	Draw,
	/// An item was added, copied or made to cover the glass.
	Add,
	/// An item was moved, resized or tilted.
	Move,
	/// An item's output was turned.
	Turn,
	/// One or more items were removed.
	Remove,
	/// An item was ticked or unticked.
	Tick,
	/// Detection found items.
	Found,
	/// A slider, a number or a menu pick changed an adjustment.
	Adjust,
	/// A correction (sharpen, backlight, dust, print pattern, background, text) changed.
	Correction,
	/// Auto was switched.
	Auto,
	/// A reset, a revert or "Apply to all".
	Reset,
	/// The Area section or the Size controls changed an item.
	Area,
}

impl Step {
	/// The phrase that completes "Undone: …" and "Redone: …".
	pub fn phrase(self) -> Key {
		match self {
			Step::Draw => keys::PLATEN_HISTORY_STEP_DRAW,
			Step::Add => keys::PLATEN_HISTORY_STEP_ADD,
			Step::Move => keys::PLATEN_HISTORY_STEP_MOVE,
			Step::Turn => keys::PLATEN_HISTORY_STEP_TURN,
			Step::Remove => keys::PLATEN_HISTORY_STEP_REMOVE,
			Step::Tick => keys::PLATEN_HISTORY_STEP_TICK,
			Step::Found => keys::PLATEN_HISTORY_STEP_FOUND,
			Step::Adjust => keys::PLATEN_HISTORY_STEP_ADJUST,
			Step::Correction => keys::PLATEN_HISTORY_STEP_CORRECTION,
			Step::Auto => keys::PLATEN_HISTORY_STEP_AUTO,
			Step::Reset => keys::PLATEN_HISTORY_STEP_RESET,
			Step::Area => keys::PLATEN_HISTORY_STEP_AREA,
		}
	}
}

/// How a message relates to the history.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Track {
	/// It cannot change what the history keeps.
	No,
	/// A step of a drag: kept as the drag's "before", not a step yet.
	Draft,
	/// It may change the model: a step when it does.
	Edit(Step),
}

/// What the history tracks of the model.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Snapshot {
	selections: Selections,
	defaults: AdjustDefaults,
}

/// One step, as the parts it changed were before it (or, on the redo side, after it).
#[derive(Clone, Debug)]
struct Entry {
	step: Step,
	selections: Option<Selections>,
	defaults: Option<AdjustDefaults>,
}

/// The undo and redo sides.
#[derive(Clone, Debug, Default)]
pub struct History {
	undo: Vec<Entry>,
	redo: Vec<Entry>,
	/// What a drag in progress started from.
	draft: Option<Snapshot>,
}

impl History {
	/// Whether there is a step to take back.
	pub fn can_undo(&self) -> bool {
		!self.undo.is_empty() || self.draft.is_some()
	}

	/// Whether there is a step to do again.
	pub fn can_redo(&self) -> bool {
		!self.redo.is_empty()
	}

	/// What Undo would take back.
	pub fn undo_step(&self) -> Option<Step> {
		self.undo.last().map(|entry| entry.step)
	}

	/// What Redo would do again.
	pub fn redo_step(&self) -> Option<Step> {
		self.redo.last().map(|entry| entry.step)
	}

	/// How many steps Undo can take back.
	pub fn undo_depth(&self) -> usize {
		self.undo.len()
	}

	/// How many steps Redo can do again.
	pub fn redo_depth(&self) -> usize {
		self.redo.len()
	}

	/// Forgets everything (a new preview).
	pub fn clear(&mut self) {
		*self = History::default();
	}

	fn push_undo(&mut self, entry: Entry) {
		if self.undo.len() >= DEPTH {
			self.undo.remove(0);
		}
		self.undo.push(entry);
	}

	fn push_redo(&mut self, entry: Entry) {
		if self.redo.len() >= DEPTH {
			self.redo.remove(0);
		}
		self.redo.push(entry);
	}

	/// A change was made: keeps the parts of `before` that differ from `after`. Returns whether anything changed.
	fn record(&mut self, step: Step, before: Snapshot, after: &Snapshot) -> bool {
		let selections = (before.selections != after.selections).then_some(before.selections);
		let defaults = (before.defaults != after.defaults).then_some(before.defaults);
		if selections.is_none() && defaults.is_none() {
			return false;
		}
		self.redo.clear();
		self.push_undo(Entry {
			step,
			selections,
			defaults,
		});
		true
	}
}

/// How `message` relates to the history.
pub(crate) fn track_of(message: &Msg) -> Track {
	match message {
		Msg::Canvas(canvas) => match canvas {
			CanvasMsg::Add | CanvasMsg::Duplicate | CanvasMsg::SelectAll => Track::Edit(Step::Add),
			CanvasMsg::Remove | CanvasMsg::RemoveAll => Track::Edit(Step::Remove),
			CanvasMsg::TickAt(_) => Track::Edit(Step::Tick),
			CanvasMsg::Turn(_) => Track::Edit(Step::Turn),
			CanvasMsg::Marquee(event) => match event {
				MarqueeEvent::Changed(_) => Track::Edit(Step::Move),
				MarqueeEvent::Create(_) => Track::Edit(Step::Draw),
				MarqueeEvent::Remove(_) => Track::Edit(Step::Remove),
				MarqueeEvent::Toggle(_) => Track::Edit(Step::Tick),
				_ => Track::No,
			},
			_ => Track::No,
		},
		Msg::Items(items) => match items {
			ItemsMsg::Tick(..) => Track::Edit(Step::Tick),
			ItemsMsg::Action(_, action) => match action {
				lintel_widgets::tile_grid::TileAction::Rotate => Track::Edit(Step::Turn),
				_ => Track::Edit(Step::Remove),
			},
			_ => Track::No,
		},
		Msg::Detect(DetectMsg::Done(_)) => Track::Edit(Step::Found),
		Msg::Adjust(adjust) => match adjust {
			AdjustMsg::Draft { .. } => Track::Draft,
			AdjustMsg::Set { field, .. } | AdjustMsg::Clear { field, .. } => {
				Track::Edit(if is_correction(*field) {
					Step::Correction
				} else {
					Step::Adjust
				})
			}
			AdjustMsg::Auto { .. } | AdjustMsg::ToggleAuto(_) => Track::Edit(Step::Auto),
			AdjustMsg::Revert(_)
			| AdjustMsg::ResetToAuto(_)
			| AdjustMsg::ResetToDefault(_)
			| AdjustMsg::ApplyToAll => Track::Edit(Step::Reset),
			AdjustMsg::KeepValues(_) | AdjustMsg::CopyToAll | AdjustMsg::Paste => {
				Track::Edit(Step::Adjust)
			}
			AdjustMsg::Copy | AdjustMsg::Show(_) | AdjustMsg::Before(_) => Track::No,
		},
		Msg::History(_) => Track::No,
		other => match crate::preview::FormEdit::of(other) {
			crate::preview::FormEdit::None => Track::No,
			_ => Track::Edit(Step::Area),
		},
	}
}

/// The fields the Corrections fold holds.
fn is_correction(field: AdjustField) -> bool {
	matches!(
		field,
		AdjustField::Sharpen
			| AdjustField::RestoreColour
			| AdjustField::Backlight
			| AdjustField::Dust
			| AdjustField::PrintPattern
			| AdjustField::Background
			| AdjustField::Text
	)
}

/// What is said aloud after Undo (`undo`) or Redo of `step`.
pub fn announcement(undo: bool, step: Step) -> lintel_i18n::UiText {
	let key = if undo {
		keys::PLATEN_HISTORY_UNDONE
	} else {
		keys::PLATEN_HISTORY_REDONE
	};
	t(key).arg("step", ui(step.phrase()).resolve()).ui()
}

impl Platen {
	/// Whether Undo has a step to take back.
	pub fn can_undo(&self) -> bool {
		self.preview.history().can_undo()
	}

	/// Whether Redo has a step to do again.
	pub fn can_redo(&self) -> bool {
		self.preview.history().can_redo()
	}

	/// The history, for the tests and the title bar.
	pub fn history(&self) -> &History {
		self.preview.history()
	}

	/// What the history tracks, as it is now.
	pub(crate) fn history_snapshot(&self) -> Snapshot {
		Snapshot {
			selections: self.preview.selections().clone(),
			defaults: self.form.settings.adjust_defaults,
		}
	}

	/// A message that can change the model has been handled: `before` is the snapshot from ahead of it.
	pub(crate) fn history_after(
		&mut self,
		track: Track,
		before: Snapshot,
		toast_before: Option<lintel_widgets::toast::ToastId>,
	) {
		let after = self.history_snapshot();
		let history = self.preview.history_mut();
		match track {
			Track::No => {}
			Track::Draft => {
				if history.draft.is_none() && before != after {
					history.draft = Some(before);
				}
			}
			Track::Edit(step) => {
				// A drag's commit is measured from where the drag began.
				let base = history.draft.take().unwrap_or(before);
				if history.record(step, base, &after)
					&& self.undo_toast.is_some()
					&& self.undo_toast == toast_before
				{
					// The toast offers to take back an older step: Undo would take back this one, so it goes.
					self.clear_undo_toast();
				}
			}
		}
	}

	/// Swaps an entry's parts with the live model and returns what was there.
	fn history_swap(&mut self, entry: Entry) -> Entry {
		let selections = entry
			.selections
			.map(|saved| std::mem::replace(self.preview.selections_mut(), saved));
		let defaults = entry
			.defaults
			.map(|saved| std::mem::replace(&mut self.form.settings.adjust_defaults, saved));
		Entry {
			step: entry.step,
			selections,
			defaults,
		}
	}

	/// Undo or Redo was chosen.
	pub(crate) fn history_update(&mut self, message: HistoryMsg) -> Task<Msg> {
		let undo = message == HistoryMsg::Undo;
		// A drag that has not been released is taken back as it stands.
		let draft = if undo {
			self.preview.history_mut().draft.take()
		} else {
			None
		};
		let entry = match draft {
			Some(before) => {
				let after = self.history_snapshot();
				Some(Entry {
					step: Step::Adjust,
					selections: (before.selections != after.selections)
						.then_some(before.selections),
					defaults: (before.defaults != after.defaults).then_some(before.defaults),
				})
			}
			None if undo => self.preview.history_mut().undo.pop(),
			None => self.preview.history_mut().redo.pop(),
		};
		let Some(entry) = entry else {
			return Task::none();
		};
		self.clear_undo_toast();
		let step = entry.step;
		let inverse = self.history_swap(entry);
		let history = self.preview.history_mut();
		if undo {
			history.push_redo(inverse);
		} else {
			history.push_undo(inverse);
		}
		self.preview.limit_hit = false;
		self.sync_form_from_active();
		let text = announcement(undo, step);
		Task::command(Command::Announce(text))
	}
}
