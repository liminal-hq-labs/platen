// The adjustment messages: the model side of what WP-PLT-24's controls drive, and what the drive actions drive today.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! `AdjustMsg` changes one selection's own adjustments (its Auto switch and its manual values) and nothing else; the render
//! worker then makes that selection's picture again (the reconcile at the end of `update`). WP-PLT-24 puts its sliders and
//! switches on these messages; until then `adjust.set`, `adjust.auto`, `adjust.clear` and `adjust.undo` of the drive interface
//! are the only senders. A value is always a manual one: Auto's values live in the measurement, never in these fields (PLT-61).

use platen_core::{AdjustmentPatch, Level, Levels, SelectionAdjust};

use crate::app::Platen;

/// Which selection a message is about.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AdjustTarget {
	/// The active selection (nothing happens when there is none).
	Active,
	/// The selection with this id.
	Id(u64),
	/// The selection at this position in the list, from 0.
	Position(usize),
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
	/// Black point of the levels, 0 to 255.
	LevelsBlack,
	/// Midtone of the levels (1.0 is no change).
	LevelsMid,
	/// White point of the levels, 0 to 255.
	LevelsWhite,
}

impl AdjustField {
	/// Every field, in the order the Adjustments section lists them.
	pub const ALL: [AdjustField; 10] = [
		AdjustField::Brightness,
		AdjustField::Contrast,
		AdjustField::Saturation,
		AdjustField::Gamma,
		AdjustField::Threshold,
		AdjustField::Sharpen,
		AdjustField::RestoreColour,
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
	/// Sets a manual value (drags of a slider send one of these for each step).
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
	/// Drops every manual value of the selection (Reset to auto).
	Revert(AdjustTarget),
	/// Takes back the last change.
	Undo,
	/// "Show adjustments": off draws the preview as scanned, with no tile.
	Show(bool),
	/// "Before" is held: the same, while it is.
	Before(bool),
}

/// How many changes Undo can take back.
const UNDO_DEPTH: usize = 64;

/// The levels a selection holds when only one of its three numbers has been set.
const NEUTRAL_LEVELS: Levels = Levels {
	black: 0,
	mid: 1.0,
	white: 255,
};

/// `patch` with `field` set to `value`.
fn set(patch: &mut AdjustmentPatch, field: AdjustField, value: f64) {
	let whole = |low: f64, high: f64| value.round().clamp(low, high);
	let levels = |patch: &AdjustmentPatch| patch.levels.flatten().unwrap_or(NEUTRAL_LEVELS);
	match field {
		AdjustField::Brightness => patch.brightness = Some(whole(-100.0, 100.0) as i32),
		AdjustField::Contrast => patch.contrast = Some(whole(-100.0, 100.0) as i32),
		AdjustField::Saturation => patch.saturation = Some(whole(-100.0, 100.0) as i32),
		AdjustField::Gamma => patch.gamma = Some(value.clamp(0.5, 3.0)),
		AdjustField::Threshold => {
			patch.threshold = Some((value >= 0.0).then(|| whole(0.0, 255.0) as u8));
		}
		AdjustField::Sharpen => {
			patch.sharpen = Some(match whole(0.0, 3.0) as u8 {
				0 => Level::Off,
				1 => Level::Low,
				2 => Level::Medium,
				_ => Level::High,
			});
		}
		AdjustField::RestoreColour => patch.restore_colour = Some(value >= 0.5),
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
		AdjustField::LevelsBlack | AdjustField::LevelsMid | AdjustField::LevelsWhite => {
			patch.levels = None;
		}
	}
}

impl Platen {
	/// The id a target names.
	fn adjust_id(&self, target: AdjustTarget) -> Option<u64> {
		let selections = self.preview.selections();
		match target {
			AdjustTarget::Active => selections.active_id(),
			AdjustTarget::Id(id) => selections.get(id).map(|item| item.id),
			AdjustTarget::Position(at) => selections.items().get(at).map(|item| item.id),
		}
	}

	/// Applies `change` to a selection's adjustments, keeping what it was for Undo when it changes anything.
	fn change_adjust(&mut self, target: AdjustTarget, change: impl FnOnce(&mut SelectionAdjust)) {
		let Some(id) = self.adjust_id(target) else {
			return;
		};
		let Some(item) = self.preview.selections_mut().get_mut(id) else {
			return;
		};
		let before = item.sel.adjust;
		change(&mut item.sel.adjust);
		if item.sel.adjust != before {
			let undo = &mut self.render.undo;
			if undo.len() >= UNDO_DEPTH {
				undo.remove(0);
			}
			undo.push((id, before));
		}
	}

	/// An adjustment message. The picture is made again by the reconcile that follows every update.
	pub(crate) fn adjust_update(&mut self, message: AdjustMsg) {
		match message {
			AdjustMsg::Set {
				target,
				field,
				value,
			} => self.change_adjust(target, |adjust| set(&mut adjust.manual, field, value)),
			AdjustMsg::Clear { target, field } => {
				self.change_adjust(target, |adjust| clear(&mut adjust.manual, field));
			}
			AdjustMsg::Auto { target, on } => {
				self.change_adjust(target, |adjust| adjust.auto.enabled = on);
			}
			AdjustMsg::Revert(target) => self.change_adjust(target, SelectionAdjust::revert_manual),
			AdjustMsg::Undo => {
				while let Some((id, before)) = self.render.undo.pop() {
					if let Some(item) = self.preview.selections_mut().get_mut(id) {
						item.sel.adjust = before;
						break;
					}
				}
			}
			AdjustMsg::Show(on) => self.render.show = on,
			AdjustMsg::Before(held) => self.render.before = held,
		}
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
