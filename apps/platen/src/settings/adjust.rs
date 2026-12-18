// What the Adjustments section shows, worked out from the model: the kind's defaults, the levels on display, the badges.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Pure functions over `platen-core`'s adjustment types, so the section's rules are tested without a window (WP-PLT-24).
//! A control's value is the default, overlaid by what Auto measured, overlaid by the selection's manual value (PLT-61); a
//! control is "changed" when the selection holds a manual value for it.

use platen_core::{
	AdjustDefaults, AdjustmentPatch, Adjustments, Emphasis, Level, Levels, MeasureQuality,
	Measured, PrintPattern, SelectionAdjust,
};

use crate::msg::Kind;
use crate::render::AdjustField;

/// The adjustment defaults of a kind (J1, J7): a photograph has Auto on and Sharpen Low; a document neither.
pub fn kind_defaults(kind: Kind) -> AdjustDefaults {
	match kind {
		Kind::Photo => AdjustDefaults {
			auto: true,
			values: Adjustments {
				sharpen: Level::Low,
				..Adjustments::default()
			},
		},
		Kind::Document => AdjustDefaults::default(),
	}
}

/// Where the levels on display come from.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum LevelsSource {
	/// Auto measured them from the selection's own pixels.
	Auto,
	/// The person set them.
	Manual,
	/// Nothing: neutral levels.
	Neutral,
}

/// The black point, midtone and white point the levels strip shows for a selection, and where they come from. Auto's are
/// worked out as `platen_core::resolve` works them out (one black and one white for all channels unless Restore faded
/// colour is on; the midtone damped to 0.7 to 1.5), rounded for display.
pub fn levels_shown(
	adjust: &SelectionAdjust,
	defaults: &AdjustDefaults,
	measured: Option<&Measured>,
) -> (Levels, LevelsSource) {
	if let Some(Some(levels)) = adjust.manual.levels {
		return (levels, LevelsSource::Manual);
	}
	let effective = adjust.effective(defaults);
	if let Some(m) = measured.filter(|m| m.quality == MeasureQuality::Good && adjust.auto.enabled) {
		let (b, w) = if effective.restore_colour {
			(m.black, m.white)
		} else {
			let b = m.black[0].min(m.black[1]).min(m.black[2]);
			let w = m.white[0].max(m.white[1]).max(m.white[2]);
			([b; 3], [w; 3])
		};
		let span = (w[0] - b[0]).max(1e-4);
		let n = ((m.mid - b[0]) / span).clamp(0.02, 0.98);
		let gamma = (n.ln() / 0.5f32.ln())
			.clamp(platen_core::AUTO_MID_RANGE.0, platen_core::AUTO_MID_RANGE.1);
		let to_u8 = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
		return (
			Levels {
				black: to_u8(b[0].min(b[1]).min(b[2])),
				mid: (f64::from(gamma) * 100.0).round() / 100.0,
				white: to_u8(w[0].max(w[1]).max(w[2])),
			},
			LevelsSource::Auto,
		);
	}
	match effective.levels {
		Some(levels) => (levels, LevelsSource::Manual),
		None => (
			Levels {
				black: 0,
				mid: 1.0,
				white: 255,
			},
			LevelsSource::Neutral,
		),
	}
}

/// The badge on a chip and a tile (PLT-66).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Badge {
	/// Auto is off and nothing was changed by hand: the selection follows the defaults.
	None,
	/// Auto is on and nothing was changed by hand.
	Auto,
	/// Auto is on, with changes by hand.
	AutoPlus,
	/// Auto is off, with values set by hand.
	Manual,
}

impl Badge {
	/// The badge for a selection's adjustments.
	pub fn of(adjust: &SelectionAdjust) -> Badge {
		match (adjust.auto.enabled, adjust.manual.is_empty()) {
			(true, true) => Badge::Auto,
			(true, false) => Badge::AutoPlus,
			(false, false) => Badge::Manual,
			(false, true) => Badge::None,
		}
	}

	/// The badge's text: `A`, `A+` or `M`, nothing for none. The same words in every language.
	pub fn text(self) -> &'static str {
		match self {
			Badge::None => "",
			Badge::Auto => "A",
			Badge::AutoPlus => "A+",
			Badge::Manual => "M",
		}
	}
}

/// How many values the person has set by hand (levels count as one).
pub fn manual_count(patch: &AdjustmentPatch) -> usize {
	[
		patch.brightness.is_some(),
		patch.contrast.is_some(),
		patch.saturation.is_some(),
		patch.gamma.is_some(),
		patch.threshold.is_some(),
		patch.sharpen.is_some(),
		patch.levels.is_some(),
		patch.restore_colour.is_some(),
		patch.backlight.is_some(),
		patch.dust.is_some(),
		patch.print_pattern.is_some(),
		patch.background.is_some(),
		patch.text.is_some(),
	]
	.into_iter()
	.filter(|set| *set)
	.count()
}

/// Whether the selection has set `field` by hand. The three levels numbers are one setting.
pub fn is_manual(patch: &AdjustmentPatch, field: AdjustField) -> bool {
	match field {
		AdjustField::Brightness => patch.brightness.is_some(),
		AdjustField::Contrast => patch.contrast.is_some(),
		AdjustField::Saturation => patch.saturation.is_some(),
		AdjustField::Gamma => patch.gamma.is_some(),
		AdjustField::Threshold => patch.threshold.is_some(),
		AdjustField::Sharpen => patch.sharpen.is_some(),
		AdjustField::RestoreColour => patch.restore_colour.is_some(),
		AdjustField::Backlight => patch.backlight.is_some(),
		AdjustField::Dust => patch.dust.is_some(),
		AdjustField::PrintPattern => patch.print_pattern.is_some(),
		AdjustField::Background => patch.background.is_some(),
		AdjustField::Text => patch.text.is_some(),
		AdjustField::LevelsBlack | AdjustField::LevelsMid | AdjustField::LevelsWhite => {
			patch.levels.is_some()
		}
	}
}

/// The value of `field` in `values`, as the number a control and `AdjustMsg::Set` use.
pub fn value_of(values: &Adjustments, field: AdjustField) -> f64 {
	let level = |l: Level| match l {
		Level::Off => 0.0,
		Level::Low => 1.0,
		Level::Medium => 2.0,
		Level::High => 3.0,
	};
	let emphasis = |e: Emphasis| match e {
		Emphasis::Off => 0.0,
		Emphasis::Standard => 1.0,
		Emphasis::Strong => 2.0,
	};
	match field {
		AdjustField::Brightness => f64::from(values.brightness),
		AdjustField::Contrast => f64::from(values.contrast),
		AdjustField::Saturation => f64::from(values.saturation),
		AdjustField::Gamma => values.gamma,
		AdjustField::Threshold => values.threshold.map_or(-1.0, f64::from),
		AdjustField::Sharpen => level(values.sharpen),
		AdjustField::RestoreColour => f64::from(u8::from(values.restore_colour)),
		AdjustField::Backlight => level(values.backlight),
		AdjustField::Dust => level(values.dust),
		AdjustField::PrintPattern => match values.print_pattern {
			PrintPattern::Off => 0.0,
			PrintPattern::Newspaper => 1.0,
			PrintPattern::Magazine => 2.0,
			PrintPattern::FinePrint => 3.0,
		},
		AdjustField::Background => emphasis(values.background),
		AdjustField::Text => emphasis(values.text),
		AdjustField::LevelsBlack => values.levels.map_or(0.0, |l| f64::from(l.black)),
		AdjustField::LevelsMid => values.levels.map_or(1.0, |l| l.mid),
		AdjustField::LevelsWhite => values.levels.map_or(255.0, |l| f64::from(l.white)),
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_photo_starts_with_auto_and_a_document_without() {
		assert!(kind_defaults(Kind::Photo).auto);
		assert_eq!(kind_defaults(Kind::Photo).values.sharpen, Level::Low);
		assert!(!kind_defaults(Kind::Document).auto);
		assert_eq!(kind_defaults(Kind::Document).values.sharpen, Level::Off);
	}

	#[test]
	fn the_badge_says_how_the_selection_stands() {
		let mut adjust = SelectionAdjust::default();
		assert_eq!(Badge::of(&adjust), Badge::None);
		adjust.auto.enabled = true;
		assert_eq!(Badge::of(&adjust).text(), "A");
		adjust.manual.contrast = Some(12);
		assert_eq!(Badge::of(&adjust).text(), "A+");
		adjust.auto.enabled = false;
		assert_eq!(Badge::of(&adjust).text(), "M");
	}

	#[test]
	fn levels_come_from_auto_until_the_person_sets_them() {
		let mut adjust = SelectionAdjust::default();
		adjust.auto.enabled = true;
		let measured = Measured {
			black: [12.0 / 255.0; 3],
			white: [243.0 / 255.0; 3],
			mid: 0.5,
			quality: MeasureQuality::Good,
			..Measured::NEUTRAL
		};
		let defaults = AdjustDefaults::default();
		let (levels, source) = levels_shown(&adjust, &defaults, Some(&measured));
		assert_eq!(
			(levels.black, levels.white, source),
			(12, 243, LevelsSource::Auto)
		);
		adjust.manual.levels = Some(Some(Levels {
			black: 30,
			mid: 1.2,
			white: 200,
		}));
		let (levels, source) = levels_shown(&adjust, &defaults, Some(&measured));
		assert_eq!((levels.black, source), (30, LevelsSource::Manual));
		adjust.manual.levels = None;
		adjust.auto.enabled = false;
		assert_eq!(
			levels_shown(&adjust, &defaults, Some(&measured)).1,
			LevelsSource::Neutral
		);
	}

	#[test]
	fn a_control_is_changed_only_when_the_selection_set_it() {
		let mut patch = AdjustmentPatch::default();
		assert_eq!(manual_count(&patch), 0);
		patch.contrast = Some(5);
		patch.levels = Some(None);
		assert!(is_manual(&patch, AdjustField::Contrast));
		assert!(!is_manual(&patch, AdjustField::Brightness));
		assert!(is_manual(&patch, AdjustField::LevelsMid));
		assert_eq!(manual_count(&patch), 2);
	}
}
