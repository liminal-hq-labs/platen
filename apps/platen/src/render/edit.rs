// The adjustment messages: the model side of what WP-PLT-24's controls drive, and what the drive actions drive today.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! `AdjustMsg` changes one selection's own adjustments (its Auto switch and its manual values) and nothing else; the render
//! worker then makes that selection's picture again (the reconcile at the end of `update`). The Adjustments section's sliders,
//! switches and menu send these messages (WP-PLT-24), and so do the `adjust.*` drive actions. A value is always a manual one:
//! Auto's values live in the measurement, never in these fields (PLT-61). Aimed at [`AdjustTarget::Default`] the same
//! messages edit the document defaults every selection follows for the controls it has not set (PLT-61).

use lintel_core::task::Task;
use lintel_widgets::toast::{Toast, ToastTone};
use platen_core::{
	AdjustDefaults, AdjustmentPatch, Emphasis, Level, Levels, PrintPattern, SelectionAdjust,
};

use crate::app::Platen;
use crate::i18n::{Key, keys, t, ui};
use crate::msg::Msg;
use crate::settings::adjust as model;

/// Which selection a message is about.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AdjustTarget {
	/// The active selection (nothing happens when there is none).
	Active,
	/// The selection with this id.
	Id(u64),
	/// The selection at this position in the list, from 0.
	Position(usize),
	/// The default every selection follows for what it has not set.
	Default,
}

/// A value the person can set by hand, named as the controls are.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AdjustField {
	/// -100 to 100.
	Brightness,
	/// -100 to 100.
	Contrast,
	/// -100 to 100.
	Saturation,
	/// 0.5 to 3.0.
	Gamma,
	/// 0 to 255; a negative value means automatic.
	Threshold,
	/// 0 (off) to 3 (high).
	Sharpen,
	/// 0 or 1.
	RestoreColour,
	/// Fix backlighting: 0 (off) to 3 (high).
	Backlight,
	/// Remove dust: 0 (off) to 3 (high).
	Dust,
	/// Reduce print pattern: 0 off, 1 newspaper, 2 magazine, 3 fine print.
	PrintPattern,
	/// Remove background: 0 off, 1 standard, 2 strong.
	Background,
	/// Enhance text: 0 off, 1 standard, 2 strong.
	Text,
	/// Black point of the levels, 0 to 255.
	LevelsBlack,
	/// Midtone of the levels (1.0 is no change).
	LevelsMid,
	/// White point of the levels, 0 to 255.
	LevelsWhite,
}

impl AdjustField {
	/// Every field, in the order the Adjustments section lists them.
	pub const ALL: [AdjustField; 15] = [
		AdjustField::Brightness,
		AdjustField::Contrast,
		AdjustField::Saturation,
		AdjustField::Gamma,
		AdjustField::Threshold,
		AdjustField::Sharpen,
		AdjustField::RestoreColour,
		AdjustField::Backlight,
		AdjustField::Dust,
		AdjustField::PrintPattern,
		AdjustField::Background,
		AdjustField::Text,
		AdjustField::LevelsBlack,
		AdjustField::LevelsMid,
		AdjustField::LevelsWhite,
	];

	/// The word a drive action names it by.
	pub fn word(self) -> &'static str {
		match self {
			AdjustField::Brightness => "brightness",
			AdjustField::Contrast => "contrast",
			AdjustField::Saturation => "saturation",
			AdjustField::Gamma => "gamma",
			AdjustField::Threshold => "threshold",
			AdjustField::Sharpen => "sharpen",
			AdjustField::RestoreColour => "restore_colour",
			AdjustField::Backlight => "backlight",
			AdjustField::Dust => "dust",
			AdjustField::PrintPattern => "print_pattern",
			AdjustField::Background => "background",
			AdjustField::Text => "text",
			AdjustField::LevelsBlack => "levels_black",
			AdjustField::LevelsMid => "levels_mid",
			AdjustField::LevelsWhite => "levels_white",
		}
	}

	/// The field a word names.
	pub fn from_word(word: &str) -> Option<AdjustField> {
		AdjustField::ALL.into_iter().find(|f| f.word() == word)
	}
}

/// A change to a selection's adjustments, or to how they are shown.
#[derive(Clone, Debug, PartialEq)]
pub enum AdjustMsg {
	/// A step of a drag in progress: sets the value like [`AdjustMsg::Set`] but leaves Undo to the commit that ends the drag.
	Draft {
		/// The selection.
		target: AdjustTarget,
		/// The value.
		field: AdjustField,
		/// The new value.
		value: f64,
	},
	/// Sets a manual value (a slider's release, a typed number, a menu pick).
	Set {
		/// The selection.
		target: AdjustTarget,
		/// The value.
		field: AdjustField,
		/// The new value.
		value: f64,
	},
	/// Takes one manual value away (the reset glyph beside a control).
	Clear {
		/// The selection.
		target: AdjustTarget,
		/// The value.
		field: AdjustField,
	},
	/// Switches the selection's Auto.
	Auto {
		/// The selection.
		target: AdjustTarget,
		/// On or off.
		on: bool,
	},
	/// Drops every manual value of the selection and leaves its Auto as it is.
	Revert(AdjustTarget),
	/// Reset to auto: drops every manual value and turns Auto on.
	ResetToAuto(AdjustTarget),
	/// Reset to default: drops every manual value and follows the default's Auto state. In the Default scope: the kind's
	/// own defaults again.
	ResetToDefault(AdjustTarget),
	/// Keep these values: turns Auto off and keeps what it measured as manual levels.
	KeepValues(AdjustTarget),
	/// Switches the selection's Auto the other way (Ctrl+U).
	ToggleAuto(AdjustTarget),
	/// Copies the selection's adjustments to every other selection (one Undo).
	CopyToAll,
	/// Puts the selection's adjustments on the clipboard of adjustments.
	Copy,
	/// Lays the clipboard's adjustments on the selection.
	Paste,
	/// In the Default scope: every selection drops its manual values and follows the default.
	ApplyToAll,
	/// Takes back the last change.
	Undo,
	/// "Show adjustments": off draws the preview as scanned, with no tile.
	Show(bool),
	/// "Before" is held: the same, while it is.
	Before(bool),
}

/// How many changes Undo can take back.
const UNDO_DEPTH: usize = 64;

/// One change Undo can take back.
#[derive(Clone, Debug)]
pub(crate) enum Undo {
	/// One selection's adjustments as they were.
	Selection(u64, SelectionAdjust),
	/// Several selections' adjustments as they were (Copy to all, Apply to all).
	Many(Vec<(u64, SelectionAdjust)>),
	/// The document defaults as they were.
	Default(AdjustDefaults),
}

/// The levels a selection holds when only one of its three numbers has been set.
const NEUTRAL_LEVELS: Levels = Levels {
	black: 0,
	mid: 1.0,
	white: 255,
};

fn level_of(value: f64) -> Level {
	match value.round().clamp(0.0, 3.0) as u8 {
		0 => Level::Off,
		1 => Level::Low,
		2 => Level::Medium,
		_ => Level::High,
	}
}

fn emphasis_of(value: f64) -> Emphasis {
	match value.round().clamp(0.0, 2.0) as u8 {
		0 => Emphasis::Off,
		1 => Emphasis::Standard,
		_ => Emphasis::Strong,
	}
}

fn pattern_of(value: f64) -> PrintPattern {
	match value.round().clamp(0.0, 3.0) as u8 {
		0 => PrintPattern::Off,
		1 => PrintPattern::Newspaper,
		2 => PrintPattern::Magazine,
		_ => PrintPattern::FinePrint,
	}
}

/// `patch` with `field` set to `value`; a levels number changes the one given and keeps the other two as `shown`.
fn set(patch: &mut AdjustmentPatch, field: AdjustField, value: f64) {
	set_over(patch, field, value, NEUTRAL_LEVELS);
}

/// [`set`] with the levels a first levels edit starts from (what Auto measured, else neutral).
fn set_over(patch: &mut AdjustmentPatch, field: AdjustField, value: f64, shown: Levels) {
	let whole = |low: f64, high: f64| value.round().clamp(low, high);
	let levels = |patch: &AdjustmentPatch| patch.levels.flatten().unwrap_or(shown);
	match field {
		AdjustField::Brightness => patch.brightness = Some(whole(-100.0, 100.0) as i32),
		AdjustField::Contrast => patch.contrast = Some(whole(-100.0, 100.0) as i32),
		AdjustField::Saturation => patch.saturation = Some(whole(-100.0, 100.0) as i32),
		AdjustField::Gamma => patch.gamma = Some(value.clamp(0.5, 3.0)),
		AdjustField::Threshold => {
			patch.threshold = Some((value >= 0.0).then(|| whole(0.0, 255.0) as u8));
		}
		AdjustField::Sharpen => patch.sharpen = Some(level_of(value)),
		AdjustField::RestoreColour => patch.restore_colour = Some(value >= 0.5),
		AdjustField::Backlight => patch.backlight = Some(level_of(value)),
		AdjustField::Dust => patch.dust = Some(level_of(value)),
		AdjustField::PrintPattern => patch.print_pattern = Some(pattern_of(value)),
		AdjustField::Background => patch.background = Some(emphasis_of(value)),
		AdjustField::Text => patch.text = Some(emphasis_of(value)),
		AdjustField::LevelsBlack => {
			let current = levels(patch);
			patch.levels = Some(Some(Levels {
				black: whole(0.0, 254.0) as u8,
				..current
			}));
		}
		AdjustField::LevelsMid => {
			let current = levels(patch);
			patch.levels = Some(Some(Levels {
				mid: value.clamp(0.1, 10.0),
				..current
			}));
		}
		AdjustField::LevelsWhite => {
			let current = levels(patch);
			patch.levels = Some(Some(Levels {
				white: whole(1.0, 255.0) as u8,
				..current
			}));
		}
	}
}

/// `patch` with `field` not set by hand.
fn clear(patch: &mut AdjustmentPatch, field: AdjustField) {
	match field {
		AdjustField::Brightness => patch.brightness = None,
		AdjustField::Contrast => patch.contrast = None,
		AdjustField::Saturation => patch.saturation = None,
		AdjustField::Gamma => patch.gamma = None,
		AdjustField::Threshold => patch.threshold = None,
		AdjustField::Sharpen => patch.sharpen = None,
		AdjustField::RestoreColour => patch.restore_colour = None,
		AdjustField::Backlight => patch.backlight = None,
		AdjustField::Dust => patch.dust = None,
		AdjustField::PrintPattern => patch.print_pattern = None,
		AdjustField::Background => patch.background = None,
		AdjustField::Text => patch.text = None,
		AdjustField::LevelsBlack | AdjustField::LevelsMid | AdjustField::LevelsWhite => {
			patch.levels = None;
		}
	}
}

/// The toast an adjustments command shows, with its Undo.
struct Said {
	text: Key,
	count: Option<usize>,
}

impl Platen {
	/// The value `field` shows now for what is being edited (the active selection, else the default): the default, overlaid
	/// by what Auto measured, overlaid by the manual value.
	pub fn adjust_value(&self, field: AdjustField) -> f64 {
		let defaults = &self.form.settings.adjust_defaults;
		let values = match self.preview.selections().active() {
			Some(item) => item.sel.adjust.effective(defaults),
			None => defaults.values,
		};
		model::value_of(&values, field)
	}

	/// Whether the selection being edited has set `field` by hand.
	pub fn adjust_changed(&self, field: AdjustField) -> bool {
		self.preview
			.selections()
			.active()
			.is_some_and(|item| model::is_manual(&item.sel.adjust.manual, field))
	}

	/// Makes the selection at `position` active, or none (the Default scope): the scope row and the canvas are one state.
	pub(crate) fn activate_scope(&mut self, position: Option<usize>) {
		let id = position.and_then(|at| {
			self.preview
				.selections()
				.items()
				.get(at)
				.map(|item| item.id)
		});
		if position.is_none() || id.is_some() {
			self.preview.selections_mut().activate(id);
			self.sync_form_from_active();
		}
	}

	/// A command of the scope row's "More" list, by its place in the list.
	pub(crate) fn more_command(&mut self, index: usize) -> Task<Msg> {
		let message = if self.preview.selections().active().is_some() {
			match index {
				0 => AdjustMsg::ResetToAuto(AdjustTarget::Active),
				1 => AdjustMsg::KeepValues(AdjustTarget::Active),
				2 => AdjustMsg::CopyToAll,
				3 => AdjustMsg::Copy,
				4 => AdjustMsg::Paste,
				_ => AdjustMsg::ResetToDefault(AdjustTarget::Active),
			}
		} else {
			match index {
				0 => AdjustMsg::ResetToDefault(AdjustTarget::Default),
				_ => AdjustMsg::ApplyToAll,
			}
		};
		self.adjust_update(message)
	}

	/// The Adjustments section opens by itself the first time a preview finishes in a session, and keeps what the person
	/// does with it after that.
	pub(crate) fn open_adjustments_once(&mut self) {
		if !self.render.opened_once && self.preview.phase() == crate::preview::Phase::Done {
			self.render.opened_once = true;
			self.sections[crate::msg::Section::Adjustments as usize] = true;
		}
	}

	/// What Copy took, if anything.
	pub fn adjust_clipboard(&self) -> Option<&SelectionAdjust> {
		self.render.clipboard.as_ref()
	}

	/// The id a target names.
	fn adjust_id(&self, target: AdjustTarget) -> Option<u64> {
		let selections = self.preview.selections();
		match target {
			AdjustTarget::Active => selections.active_id(),
			AdjustTarget::Id(id) => selections.get(id).map(|item| item.id),
			AdjustTarget::Position(at) => selections.items().get(at).map(|item| item.id),
			AdjustTarget::Default => None,
		}
	}

	/// Whether a message about `target` is about the defaults: aimed there, or at the active selection when there is none.
	fn adjust_is_default(&self, target: AdjustTarget) -> bool {
		match target {
			AdjustTarget::Default => true,
			AdjustTarget::Active => self.preview.selections().active_id().is_none(),
			_ => false,
		}
	}

	fn push_undo(&mut self, entry: Undo) {
		let undo = &mut self.render.undo;
		if undo.len() >= UNDO_DEPTH {
			undo.remove(0);
		}
		undo.push(entry);
	}

	/// Applies `change` to a selection's adjustments, keeping what it was for Undo when it changes anything.
	fn change_adjust(&mut self, target: AdjustTarget, change: impl FnOnce(&mut SelectionAdjust)) {
		self.change_adjust_as(target, false, change);
	}

	/// [`Self::change_adjust`]; a `draft` is a step of a drag, and the one Undo entry is made when the drag is committed.
	fn change_adjust_as(
		&mut self,
		target: AdjustTarget,
		draft: bool,
		change: impl FnOnce(&mut SelectionAdjust),
	) {
		let Some(id) = self.adjust_id(target) else {
			return;
		};
		let Some(item) = self.preview.selections_mut().get_mut(id) else {
			return;
		};
		let before = item.sel.adjust;
		change(&mut item.sel.adjust);
		let after = item.sel.adjust;
		if draft {
			if after != before && self.render.draft.is_none() {
				self.render.draft = Some(Undo::Selection(id, before));
			}
			return;
		}
		let base = match self.render.draft.take() {
			Some(Undo::Selection(started, kept)) if started == id => kept,
			_ => before,
		};
		if after != base {
			self.push_undo(Undo::Selection(id, base));
		}
	}

	/// Applies `change` to the document defaults, keeping what they were for Undo when they change.
	fn change_defaults(&mut self, change: impl FnOnce(&mut AdjustDefaults)) {
		self.change_defaults_as(false, change);
	}

	fn change_defaults_as(&mut self, draft: bool, change: impl FnOnce(&mut AdjustDefaults)) {
		let before = self.form.settings.adjust_defaults;
		change(&mut self.form.settings.adjust_defaults);
		let after = self.form.settings.adjust_defaults;
		if draft {
			if after != before && self.render.draft.is_none() {
				self.render.draft = Some(Undo::Default(before));
			}
			return;
		}
		let base = match self.render.draft.take() {
			Some(Undo::Default(kept)) => kept,
			_ => before,
		};
		if after != base {
			self.push_undo(Undo::Default(base));
		}
	}

	/// The levels a first edit of one of the three numbers starts from: what the strip shows now.
	fn shown_levels(&self, id: u64) -> Levels {
		let defaults = self.form.settings.adjust_defaults;
		self.preview
			.selections()
			.get(id)
			.map_or(NEUTRAL_LEVELS, |item| {
				model::levels_shown(
					&item.sel.adjust,
					&defaults,
					self.render.measured(id).map(|m| &m.values),
				)
				.0
			})
	}

	/// A toast naming what a command did, with Undo.
	fn said(&mut self, said: Said) -> Task<Msg> {
		self.clear_undo_toast();
		let text = match said.count {
			Some(count) => t(said.text).arg("count", count).ui(),
			None => ui(said.text),
		};
		let toast = Toast::new(ToastTone::Info, text).action(
			ui(keys::PLATEN_ADJUST_TOAST_UNDO),
			Msg::Adjust(AdjustMsg::Undo),
		);
		let (id, announce) = self.toasts.push(toast);
		self.undo_toast = Some(id);
		announce
	}

	/// An adjustment message. The picture is made again by the reconcile that follows every update.
	pub(crate) fn adjust_update(&mut self, message: AdjustMsg) -> Task<Msg> {
		match message {
			AdjustMsg::Draft {
				target,
				field,
				value,
			} => self.adjust_set(target, field, value, true),
			AdjustMsg::Set {
				target,
				field,
				value,
			} => self.adjust_set(target, field, value, false),
			AdjustMsg::Clear { target, field } => {
				if self.adjust_is_default(target) {
					if matches!(
						field,
						AdjustField::LevelsBlack
							| AdjustField::LevelsMid
							| AdjustField::LevelsWhite
					) {
						return Task::none();
					}
					let kind = model::kind_defaults(self.form.kind);
					self.change_defaults(|defaults| {
						let mut from = AdjustmentPatch::default();
						set(&mut from, field, model::value_of(&kind.values, field));
						let mut base = defaults.values;
						base = base.overlaid(&from);
						defaults.values = base;
					});
				} else {
					self.change_adjust(target, |adjust| clear(&mut adjust.manual, field));
				}
			}
			AdjustMsg::Auto { target, on } => {
				if self.adjust_is_default(target) {
					self.change_defaults(|defaults| defaults.auto = on);
				} else {
					self.change_adjust(target, |adjust| adjust.auto.enabled = on);
				}
			}
			AdjustMsg::ToggleAuto(target) => {
				let on = if self.adjust_is_default(target) {
					!self.form.settings.adjust_defaults.auto
				} else {
					let Some(item) = self
						.adjust_id(target)
						.and_then(|id| self.preview.selections().get(id))
					else {
						return Task::none();
					};
					!item.sel.adjust.auto.enabled
				};
				return self.adjust_update(AdjustMsg::Auto { target, on });
			}
			AdjustMsg::Revert(target) => {
				if self.adjust_is_default(target) {
					return self.adjust_update(AdjustMsg::ResetToDefault(AdjustTarget::Default));
				}
				self.change_adjust(target, SelectionAdjust::revert_manual);
			}
			AdjustMsg::ResetToAuto(target) => {
				if self.adjust_is_default(target) {
					return self.adjust_update(AdjustMsg::ResetToDefault(AdjustTarget::Default));
				}
				self.change_adjust(target, |adjust| {
					adjust.revert_manual();
					adjust.auto.enabled = true;
				});
				return self.said(Said {
					text: keys::PLATEN_ADJUST_TOAST_RESET_AUTO,
					count: None,
				});
			}
			AdjustMsg::ResetToDefault(target) => {
				if self.adjust_is_default(target) {
					let kind = model::kind_defaults(self.form.kind);
					self.change_defaults(|defaults| *defaults = kind);
					return self.said(Said {
						text: keys::PLATEN_ADJUST_TOAST_DEFAULTS_RESET,
						count: None,
					});
				}
				let auto = self.form.settings.adjust_defaults.auto;
				self.change_adjust(target, |adjust| {
					adjust.revert_manual();
					adjust.auto.enabled = auto;
				});
				return self.said(Said {
					text: keys::PLATEN_ADJUST_TOAST_RESET_DEFAULT,
					count: None,
				});
			}
			AdjustMsg::KeepValues(target) => {
				let Some(id) = self.adjust_id(target) else {
					return Task::none();
				};
				let shown = self.shown_levels(id);
				self.change_adjust(target, |adjust| {
					if adjust.auto.enabled && adjust.manual.levels.is_none() {
						adjust.manual.levels = Some(Some(shown));
					}
					adjust.auto.enabled = false;
				});
				return self.said(Said {
					text: keys::PLATEN_ADJUST_TOAST_KEPT,
					count: None,
				});
			}
			AdjustMsg::CopyToAll => {
				let Some(source) = self.preview.selections().active().map(|i| i.sel.adjust) else {
					return Task::none();
				};
				let active = self.preview.selections().active_id();
				let mut before = Vec::new();
				for item in self.preview.selections_mut().items_mut() {
					if Some(item.id) != active && item.sel.adjust != source {
						before.push((item.id, item.sel.adjust));
						item.sel.adjust.auto.enabled = source.auto.enabled;
						item.sel.adjust.manual = source.manual;
					}
				}
				let count = self.preview.selections().len().saturating_sub(1);
				if !before.is_empty() {
					self.push_undo(Undo::Many(before));
				}
				return self.said(Said {
					text: keys::PLATEN_ADJUST_TOAST_COPIED_ALL,
					count: Some(count),
				});
			}
			AdjustMsg::ApplyToAll => {
				let mut before = Vec::new();
				for item in self.preview.selections_mut().items_mut() {
					if !item.sel.adjust.manual.is_empty() {
						before.push((item.id, item.sel.adjust));
						item.sel.adjust.revert_manual();
					}
				}
				let count = before.len();
				if !before.is_empty() {
					self.push_undo(Undo::Many(before));
				}
				return self.said(Said {
					text: keys::PLATEN_ADJUST_TOAST_APPLIED_ALL,
					count: Some(count),
				});
			}
			AdjustMsg::Copy => {
				self.render.clipboard = self.preview.selections().active().map(|i| i.sel.adjust);
				return self.said(Said {
					text: keys::PLATEN_ADJUST_TOAST_COPIED,
					count: None,
				});
			}
			AdjustMsg::Paste => {
				let Some(source) = self.render.clipboard else {
					return Task::none();
				};
				self.change_adjust(AdjustTarget::Active, |adjust| {
					adjust.auto.enabled = source.auto.enabled;
					adjust.manual = source.manual;
				});
				return self.said(Said {
					text: keys::PLATEN_ADJUST_TOAST_PASTED,
					count: None,
				});
			}
			AdjustMsg::Undo => {
				while let Some(entry) = self.render.undo.pop() {
					match entry {
						Undo::Selection(id, before) => {
							if let Some(item) = self.preview.selections_mut().get_mut(id) {
								item.sel.adjust = before;
								break;
							}
						}
						Undo::Many(list) => {
							let mut any = false;
							for (id, before) in list {
								if let Some(item) = self.preview.selections_mut().get_mut(id) {
									item.sel.adjust = before;
									any = true;
								}
							}
							if any {
								break;
							}
						}
						Undo::Default(before) => {
							self.form.settings.adjust_defaults = before;
							break;
						}
					}
				}
				self.clear_undo_toast();
			}
			AdjustMsg::Show(on) => self.render.show = on,
			AdjustMsg::Before(held) => self.render.before = held,
		}
		Task::none()
	}

	/// Sets one value by hand: on the selection, or on the default.
	fn adjust_set(&mut self, target: AdjustTarget, field: AdjustField, value: f64, draft: bool) {
		if self.adjust_is_default(target) {
			if matches!(
				field,
				AdjustField::LevelsBlack | AdjustField::LevelsMid | AdjustField::LevelsWhite
			) {
				// Levels are Auto's to measure; a default has none to set.
				return;
			}
			self.change_defaults_as(draft, |defaults| {
				let mut patch = AdjustmentPatch::default();
				set(&mut patch, field, value);
				exclusive(&mut patch, field, &defaults.values);
				defaults.values = defaults.values.overlaid(&patch);
			});
			return;
		}
		let Some(id) = self.adjust_id(target) else {
			return;
		};
		let shown = self.shown_levels(id);
		let defaults = self.form.settings.adjust_defaults;
		self.change_adjust_as(target, draft, |adjust| {
			set_over(&mut adjust.manual, field, value, shown);
			let effective = adjust.effective(&defaults);
			exclusive(&mut adjust.manual, field, &effective);
		});
	}
}

/// Remove background and Enhance text are mutually exclusive: choosing one sets the other to Off when it is on.
fn exclusive(patch: &mut AdjustmentPatch, field: AdjustField, current: &platen_core::Adjustments) {
	match field {
		AdjustField::Background if patch.background != Some(Emphasis::Off) => {
			if current.text != Emphasis::Off {
				patch.text = Some(Emphasis::Off);
			}
		}
		AdjustField::Text if patch.text != Some(Emphasis::Off) => {
			if current.background != Emphasis::Off {
				patch.background = Some(Emphasis::Off);
			}
		}
		_ => {}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn every_field_has_a_word_that_names_it_back() {
		for field in AdjustField::ALL {
			assert_eq!(AdjustField::from_word(field.word()), Some(field));
		}
		assert_eq!(AdjustField::from_word("hue"), None);
	}

	#[test]
	fn set_clamps_and_clear_takes_the_value_away() {
		let mut patch = AdjustmentPatch::default();
		set(&mut patch, AdjustField::Brightness, 250.0);
		set(&mut patch, AdjustField::Gamma, 9.0);
		assert_eq!((patch.brightness, patch.gamma), (Some(100), Some(3.0)));
		clear(&mut patch, AdjustField::Brightness);
		assert_eq!(patch.brightness, None);
		set(&mut patch, AdjustField::LevelsWhite, 200.0);
		set(&mut patch, AdjustField::LevelsBlack, 12.0);
		assert_eq!(
			patch.levels,
			Some(Some(Levels {
				black: 12,
				mid: 1.0,
				white: 200
			}))
		);
		clear(&mut patch, AdjustField::LevelsMid);
		assert_eq!(patch.levels, None);
	}

	#[test]
	fn a_negative_threshold_means_automatic() {
		let mut patch = AdjustmentPatch::default();
		set(&mut patch, AdjustField::Threshold, -1.0);
		assert_eq!(patch.threshold, Some(None));
		set(&mut patch, AdjustField::Threshold, 99.4);
		assert_eq!(patch.threshold, Some(Some(99)));
	}
}
