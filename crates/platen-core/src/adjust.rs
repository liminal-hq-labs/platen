// Per-selection image adjustments: plain data and the overlay rule. The maths is in platen-imaging.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use serde::{Deserialize, Serialize};

/// A strength for the adjustments that offer Off, Low, Medium and High.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Level {
	/// Not applied.
	#[default]
	Off,
	/// Light.
	Low,
	/// Moderate.
	Medium,
	/// Strong.
	High,
}

/// How hard remove background and enhance text work (Off, Standard, Strong).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Emphasis {
	/// Not applied.
	#[default]
	Off,
	/// The usual amount.
	Standard,
	/// More.
	Strong,
}

/// The print screen to reduce: the halftone dot pitch of the original (reduce print pattern).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PrintPattern {
	/// Not applied.
	#[default]
	Off,
	/// A coarse screen of about 85 lines to the inch.
	Newspaper,
	/// A screen of about 133 lines to the inch.
	Magazine,
	/// A fine screen of about 175 lines to the inch.
	FinePrint,
}

/// Black, midtone and white points for the Levels dialog.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Levels {
	/// Black point, 0 to 255.
	pub black: u8,
	/// Midtone gamma (1.0 is no change).
	pub mid: f64,
	/// White point, 0 to 255.
	pub white: u8,
}

/// A complete set of adjustment values, as `docs/ui.md` J2 to J14 lists them. Pure data: the same
/// values give the same pixels. New adjustments are added as fields here and in
/// [`AdjustmentPatch`] (both `#[serde(default)]`, so older files still load).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Adjustments {
	/// Brightness, -100 to 100.
	pub brightness: i32,
	/// Contrast, -100 to 100.
	pub contrast: i32,
	/// Saturation, -100 to 100.
	pub saturation: i32,
	/// Gamma, 0.5 to 3.0; 1.0 is no change.
	pub gamma: f64,
	/// Threshold for black and white; `None` is automatic.
	pub threshold: Option<u8>,
	/// Unsharp mask strength.
	pub sharpen: Level,
	/// Levels, when set.
	pub levels: Option<Levels>,
	/// Restore faded colour: per-channel levels from the selection plus a saturation lift.
	pub restore_colour: bool,
	/// Fix backlighting: lift shadows in dark surroundings.
	pub backlight: Level,
	/// Remove dust: small specks filled from their surroundings.
	pub dust: Level,
	/// Reduce print pattern (descreen) for the given screen.
	pub print_pattern: PrintPattern,
	/// Remove background: the paper colour becomes white.
	pub background: Emphasis,
	/// Enhance text: flatten the page and deepen the strokes.
	pub text: Emphasis,
}

impl Default for Adjustments {
	fn default() -> Self {
		Self {
			brightness: 0,
			contrast: 0,
			saturation: 0,
			gamma: 1.0,
			threshold: None,
			sharpen: Level::Off,
			levels: None,
			restore_colour: false,
			backlight: Level::Off,
			dust: Level::Off,
			print_pattern: PrintPattern::Off,
			background: Emphasis::Off,
			text: Emphasis::Off,
		}
	}
}

/// A set of values that override some of an [`Adjustments`] and leave the rest alone. Used both
/// for what Auto derived and for what the person changed by hand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AdjustmentPatch {
	/// Overrides brightness.
	pub brightness: Option<i32>,
	/// Overrides contrast.
	pub contrast: Option<i32>,
	/// Overrides saturation.
	pub saturation: Option<i32>,
	/// Overrides gamma.
	pub gamma: Option<f64>,
	/// Overrides threshold (`Some(None)` forces automatic).
	pub threshold: Option<Option<u8>>,
	/// Overrides sharpen.
	pub sharpen: Option<Level>,
	/// Overrides levels (`Some(None)` clears them).
	pub levels: Option<Option<Levels>>,
	/// Overrides restore faded colour.
	pub restore_colour: Option<bool>,
	/// Overrides fix backlighting.
	pub backlight: Option<Level>,
	/// Overrides remove dust.
	pub dust: Option<Level>,
	/// Overrides reduce print pattern.
	pub print_pattern: Option<PrintPattern>,
	/// Overrides remove background.
	pub background: Option<Emphasis>,
	/// Overrides enhance text.
	pub text: Option<Emphasis>,
}

impl AdjustmentPatch {
	/// True when nothing is overridden.
	pub fn is_empty(&self) -> bool {
		*self == Self::default()
	}
}

impl Adjustments {
	/// These values with `patch` laid over them.
	pub fn overlaid(mut self, patch: &AdjustmentPatch) -> Self {
		if let Some(v) = patch.brightness {
			self.brightness = v;
		}
		if let Some(v) = patch.contrast {
			self.contrast = v;
		}
		if let Some(v) = patch.saturation {
			self.saturation = v;
		}
		if let Some(v) = patch.gamma {
			self.gamma = v;
		}
		if let Some(v) = patch.threshold {
			self.threshold = v;
		}
		if let Some(v) = patch.sharpen {
			self.sharpen = v;
		}
		if let Some(v) = patch.levels {
			self.levels = v;
		}
		if let Some(v) = patch.restore_colour {
			self.restore_colour = v;
		}
		if let Some(v) = patch.backlight {
			self.backlight = v;
		}
		if let Some(v) = patch.dust {
			self.dust = v;
		}
		if let Some(v) = patch.print_pattern {
			self.print_pattern = v;
		}
		if let Some(v) = patch.background {
			self.background = v;
		}
		if let Some(v) = patch.text {
			self.text = v;
		}
		self
	}
}

/// The document-level starting point for new selections.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AdjustDefaults {
	/// The values every selection starts from.
	pub values: Adjustments,
	/// Whether new selections start with Auto on (J1: photos on, documents off).
	pub auto: bool,
}

/// A selection's Auto state. What Auto derived is kept apart from the person's changes, so the
/// person can tweak on top of Auto and revert to it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AutoAdjust {
	/// Whether Auto is on for this selection.
	pub enabled: bool,
	/// What Auto derived from this selection's own pixels; filled in by `platen-imaging` and
	/// refreshed when the pixels under the selection change. Ignored while `enabled` is false.
	pub derived: AdjustmentPatch,
}

/// A selection's own adjustments: Auto, plus manual overrides on top.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SelectionAdjust {
	/// The Auto state.
	pub auto: AutoAdjust,
	/// The person's overrides; these win over Auto.
	pub manual: AdjustmentPatch,
}

impl SelectionAdjust {
	/// A selection that starts from the document defaults.
	pub fn from_defaults(defaults: &AdjustDefaults) -> Self {
		Self {
			auto: AutoAdjust {
				enabled: defaults.auto,
				derived: AdjustmentPatch::default(),
			},
			manual: AdjustmentPatch::default(),
		}
	}

	/// The values to apply: `defaults`, overlaid by what Auto derived (when on), overlaid by the
	/// manual overrides.
	pub fn effective(&self, defaults: &AdjustDefaults) -> Adjustments {
		let base = defaults.values;
		let with_auto = if self.auto.enabled {
			base.overlaid(&self.auto.derived)
		} else {
			base
		};
		with_auto.overlaid(&self.manual)
	}

	/// Drops the manual overrides, returning to Auto (or to the defaults when Auto is off).
	pub fn revert_manual(&mut self) {
		self.manual = AdjustmentPatch::default();
	}

	/// True when anything differs from the document defaults.
	pub fn is_changed(&self, defaults: &AdjustDefaults) -> bool {
		self.auto.enabled != defaults.auto || !self.manual.is_empty()
	}
}

// ---------------------------------------------------------------------------------------------
// What Auto measured, and the concrete values the pipeline takes (WP-PLT-15, PLT-61, PLT-120)

/// How far a measurement can be trusted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MeasureQuality {
	/// Enough pixels and enough tonal range.
	#[default]
	Good,
	/// Under 32 by 32 preview pixels: left at neutral levels ("Too small to measure").
	TooSmall,
	/// Under 16 levels of range: left at neutral levels ("Nothing to measure").
	Flat,
}

/// Statistics of one selection's own pixels, as fractions of the range (0.0 to 1.0) so they mean
/// the same at 8 and 16 bits. A cache, not a setting: it can always be measured again.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Measured {
	/// Black point per channel (red, green, blue; a grey page repeats its one channel).
	pub black: [f32; 3],
	/// White point per channel.
	pub white: [f32; 3],
	/// The median of the luma.
	pub mid: f32,
	/// The automatic threshold (Otsu) on the luma: darker than this is black.
	pub threshold: f32,
	/// The paper colour: the brightest populated peak.
	pub paper: [f32; 3],
	/// How far to trust the rest.
	pub quality: MeasureQuality,
}

impl Measured {
	/// What a measurement of nothing says: neutral levels, middle threshold, white paper.
	pub const NEUTRAL: Measured = Measured {
		black: [0.0; 3],
		white: [1.0; 3],
		mid: 0.5,
		threshold: 0.5,
		paper: [1.0; 3],
		quality: MeasureQuality::TooSmall,
	};
}

/// The output colour mode the pipeline converts to as its last step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum OutputMode {
	/// Keep the colour channels.
	#[default]
	Colour,
	/// One grey channel.
	Grey,
	/// One bit: black or white at the threshold.
	Lineart,
}

/// Every value concrete: the only thing `platen-imaging`'s `render` accepts. Levels, brightness,
/// contrast and gamma are point steps; they are fractions so they mean the same at any depth.
/// Gamma and the midtone follow one rule: the output is the input raised to `1 / gamma`, so
/// more than 1.0 brightens. The area corrections are named steps with no numbers of their own:
/// their sizes are physical (millimetres) and live in `platen-imaging`, converted with the
/// raster's resolution.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ResolvedAdjustments {
	/// Black point per channel.
	pub black: [f32; 3],
	/// White point per channel.
	pub white: [f32; 3],
	/// Midtone gamma of the levels step.
	pub mid: f32,
	/// Brightness, -1.0 to 1.0.
	pub brightness: f32,
	/// Contrast, -1.0 to 1.0.
	pub contrast: f32,
	/// Gamma, 0.5 to 3.0.
	pub gamma: f32,
	/// Saturation, -1.0 to 1.0.
	pub saturation: f32,
	/// Restore faded colour (the per-channel levels are already in `black` and `white`).
	pub restore_colour: bool,
	/// The threshold for [`OutputMode::Lineart`], as a fraction.
	pub threshold: f32,
	/// The paper colour, for remove background (WP-PLT-23).
	pub paper: [f32; 3],
	/// Unsharp mask strength.
	pub sharpen: Level,
	/// Fix backlighting.
	pub backlight: Level,
	/// Remove dust.
	pub dust: Level,
	/// Reduce print pattern.
	pub print_pattern: PrintPattern,
	/// Remove background.
	pub background: Emphasis,
	/// Enhance text.
	pub text: Emphasis,
	/// The colour mode to convert to.
	pub mode: OutputMode,
}

impl ResolvedAdjustments {
	/// Nothing changes: the point steps are the identity and the mode is colour.
	pub const NEUTRAL: ResolvedAdjustments = ResolvedAdjustments {
		black: [0.0; 3],
		white: [1.0; 3],
		mid: 1.0,
		brightness: 0.0,
		contrast: 0.0,
		gamma: 1.0,
		saturation: 0.0,
		restore_colour: false,
		threshold: 0.5,
		paper: [1.0; 3],
		sharpen: Level::Off,
		backlight: Level::Off,
		dust: Level::Off,
		print_pattern: PrintPattern::Off,
		background: Emphasis::Off,
		text: Emphasis::Off,
		mode: OutputMode::Colour,
	};

	/// True when none of the six area corrections is on.
	pub fn area_is_neutral(&self) -> bool {
		self.sharpen == Level::Off
			&& self.backlight == Level::Off
			&& self.dust == Level::Off
			&& self.print_pattern == PrintPattern::Off
			&& self.background == Emphasis::Off
			&& self.text == Emphasis::Off
	}

	/// True when the levels, brightness, contrast, gamma and saturation steps change nothing.
	pub fn tone_is_neutral(&self) -> bool {
		self.black == [0.0; 3]
			&& self.white == [1.0; 3]
			&& self.mid == 1.0
			&& self.brightness == 0.0
			&& self.contrast == 0.0
			&& self.gamma == 1.0
			&& self.saturation == 0.0
			&& !self.restore_colour
	}
}

impl Default for ResolvedAdjustments {
	fn default() -> Self {
		Self::NEUTRAL
	}
}

/// How far Auto may lift or drop the midtone: the damping of PLT-120.
pub const AUTO_MID_RANGE: (f32, f32) = (0.7, 1.5);

fn fraction(v: u8) -> f32 {
	f32::from(v) / 255.0
}

/// The values to render with: the document defaults, overlaid by what Auto measured for this
/// selection (when Auto is on and the measurement is `Good`; levels come from the measurement,
/// the automatic threshold and the paper colour whenever there is one), overlaid by the
/// selection's manual values. A manual value always wins and survives a new measurement. Pure.
///
/// Without Restore faded colour the levels take one black and one white for all channels (the
/// lowest and the highest measured), so a colour cast is kept; with it each channel gets its own.
pub fn resolve(
	defaults: &AdjustDefaults,
	selection: &SelectionAdjust,
	measured: Option<&Measured>,
	mode: &crate::ColourMode,
) -> ResolvedAdjustments {
	let eff = selection.effective(defaults);
	let good = measured.filter(|m| m.quality == MeasureQuality::Good);

	let (black, white, mid) = if selection.manual.levels.is_some() {
		levels_of(eff.levels)
	} else if let Some(m) = good.filter(|_| selection.auto.enabled) {
		let (b, w) = if eff.restore_colour {
			(m.black, m.white)
		} else {
			let b = m.black[0].min(m.black[1]).min(m.black[2]);
			let w = m.white[0].max(m.white[1]).max(m.white[2]);
			([b; 3], [w; 3])
		};
		let span = (w[0] - b[0]).max(1e-4);
		let n = ((m.mid - b[0]) / span).clamp(0.02, 0.98);
		let gamma = (n.ln() / 0.5f32.ln()).clamp(AUTO_MID_RANGE.0, AUTO_MID_RANGE.1);
		(b, w, gamma)
	} else {
		levels_of(eff.levels)
	};

	let threshold = match eff.threshold {
		Some(t) => fraction(t),
		None => measured.map_or(0.5, |m| m.threshold),
	};
	ResolvedAdjustments {
		black,
		white,
		mid,
		brightness: eff.brightness.clamp(-100, 100) as f32 / 100.0,
		contrast: eff.contrast.clamp(-100, 100) as f32 / 100.0,
		gamma: eff.gamma.clamp(0.5, 3.0) as f32,
		saturation: eff.saturation.clamp(-100, 100) as f32 / 100.0,
		restore_colour: eff.restore_colour,
		threshold,
		paper: measured.map_or([1.0; 3], |m| m.paper),
		sharpen: eff.sharpen,
		backlight: eff.backlight,
		dust: eff.dust,
		print_pattern: eff.print_pattern,
		background: eff.background,
		text: eff.text,
		mode: match mode {
			crate::ColourMode::Grey => OutputMode::Grey,
			crate::ColourMode::Lineart => OutputMode::Lineart,
			_ => OutputMode::Colour,
		},
	}
}

fn levels_of(levels: Option<Levels>) -> ([f32; 3], [f32; 3], f32) {
	match levels {
		Some(l) => (
			[fraction(l.black); 3],
			[fraction(l.white); 3],
			l.mid.clamp(0.1, 10.0) as f32,
		),
		None => ([0.0; 3], [1.0; 3], 1.0),
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn defaults() -> AdjustDefaults {
		AdjustDefaults {
			values: Adjustments {
				brightness: 5,
				sharpen: Level::Low,
				..Adjustments::default()
			},
			auto: true,
		}
	}

	#[test]
	fn effective_is_default_then_auto_then_manual() {
		let d = defaults();
		let mut s = SelectionAdjust::from_defaults(&d);
		assert!(s.auto.enabled);
		s.auto.derived = AdjustmentPatch {
			brightness: Some(20),
			contrast: Some(10),
			..Default::default()
		};
		s.manual = AdjustmentPatch {
			contrast: Some(-5),
			gamma: Some(1.4),
			..Default::default()
		};
		let e = s.effective(&d);
		assert_eq!(e.brightness, 20, "auto over default");
		assert_eq!(e.contrast, -5, "manual over auto");
		assert_eq!(e.gamma, 1.4);
		assert_eq!(e.sharpen, Level::Low, "untouched stays at the default");
		assert!(s.is_changed(&d));
	}

	#[test]
	fn auto_off_ignores_derived_values_and_keeps_them() {
		let d = defaults();
		let mut s = SelectionAdjust::from_defaults(&d);
		s.auto.derived.brightness = Some(40);
		s.auto.enabled = false;
		assert_eq!(s.effective(&d).brightness, 5);
		s.auto.enabled = true;
		assert_eq!(s.effective(&d).brightness, 40);
	}

	#[test]
	fn revert_returns_to_auto_and_nested_options_override_to_none() {
		let d = defaults();
		let mut s = SelectionAdjust::from_defaults(&d);
		s.auto.derived.levels = Some(Some(Levels {
			black: 10,
			mid: 1.0,
			white: 240,
		}));
		s.manual.levels = Some(None);
		s.manual.threshold = Some(Some(128));
		let e = s.effective(&d);
		assert_eq!(e.levels, None, "manual clears auto's levels");
		assert_eq!(e.threshold, Some(128));
		s.revert_manual();
		let e = s.effective(&d);
		assert_eq!(e.levels.map(|l| l.white), Some(240));
		assert_eq!(e.threshold, None);
		assert!(!s.is_changed(&d));
	}

	fn good() -> Measured {
		Measured {
			black: [0.1, 0.12, 0.08],
			white: [0.9, 0.88, 0.95],
			mid: 0.4,
			threshold: 0.45,
			paper: [0.9, 0.9, 0.9],
			quality: MeasureQuality::Good,
		}
	}

	fn resolve_with(
		d: &AdjustDefaults,
		s: &SelectionAdjust,
		m: Option<&Measured>,
	) -> ResolvedAdjustments {
		resolve(d, s, m, &crate::ColourMode::Colour)
	}

	#[test]
	fn resolve_default_only_is_the_default_values() {
		let d = AdjustDefaults {
			values: Adjustments {
				brightness: 20,
				gamma: 1.5,
				..Adjustments::default()
			},
			auto: false,
		};
		let s = SelectionAdjust::from_defaults(&d);
		let r = resolve_with(&d, &s, None);
		assert_eq!(r.brightness, 0.2);
		assert_eq!(r.gamma, 1.5);
		assert_eq!((r.black, r.white, r.mid), ([0.0; 3], [1.0; 3], 1.0));
		assert_eq!(
			resolve_with(
				&AdjustDefaults::default(),
				&SelectionAdjust::default(),
				None
			),
			ResolvedAdjustments::NEUTRAL
		);
	}

	#[test]
	fn resolve_auto_over_default_and_manual_over_auto() {
		let d = AdjustDefaults {
			values: Adjustments {
				levels: Some(Levels {
					black: 30,
					mid: 1.0,
					white: 220,
				}),
				..Adjustments::default()
			},
			auto: true,
		};
		let mut s = SelectionAdjust::from_defaults(&d);
		let m = good();
		let r = resolve_with(&d, &s, Some(&m));
		assert_eq!(
			r.black, [0.08; 3],
			"auto over the default levels; one black for all channels"
		);
		assert_eq!(r.white, [0.95; 3]);
		assert!(r.mid > 1.0, "a dark median is lifted");
		assert_eq!(r.threshold, 0.45);
		assert_eq!(r.paper, [0.9; 3]);
		s.manual.levels = Some(Some(Levels {
			black: 51,
			mid: 1.0,
			white: 204,
		}));
		let r = resolve_with(&d, &s, Some(&m));
		assert_eq!(
			(r.black, r.white, r.mid),
			([0.2; 3], [0.8; 3], 1.0),
			"manual over auto"
		);
		s.manual.levels = Some(None);
		let r = resolve_with(&d, &s, Some(&m));
		assert_eq!(
			(r.black, r.white),
			([0.0; 3], [1.0; 3]),
			"a cleared manual value means neutral"
		);
	}

	#[test]
	fn a_manual_value_survives_a_new_measurement() {
		let d = AdjustDefaults {
			values: Adjustments::default(),
			auto: true,
		};
		let mut s = SelectionAdjust::from_defaults(&d);
		s.manual.contrast = Some(-30);
		s.manual.threshold = Some(Some(102));
		let mut m = good();
		let a = resolve_with(&d, &s, Some(&m));
		m.black = [0.2; 3];
		m.white = [0.7; 3];
		m.threshold = 0.3;
		let b = resolve_with(&d, &s, Some(&m));
		assert_eq!((a.contrast, b.contrast), (-0.3, -0.3));
		assert_eq!((a.threshold, b.threshold), (0.4, 0.4));
		assert_ne!(a.white, b.white, "auto followed the new pixels");
	}

	#[test]
	fn auto_off_or_a_poor_measurement_leaves_levels_neutral() {
		let d = AdjustDefaults {
			values: Adjustments::default(),
			auto: true,
		};
		let mut s = SelectionAdjust::from_defaults(&d);
		for q in [MeasureQuality::TooSmall, MeasureQuality::Flat] {
			let m = Measured {
				quality: q,
				..good()
			};
			let r = resolve_with(&d, &s, Some(&m));
			assert_eq!((r.black, r.white, r.mid), ([0.0; 3], [1.0; 3], 1.0));
		}
		s.auto.enabled = false;
		let r = resolve_with(&d, &s, Some(&good()));
		assert_eq!((r.black, r.white), ([0.0; 3], [1.0; 3]));
	}

	#[test]
	fn restore_colour_keeps_each_channel_and_the_mode_follows_the_scan() {
		let d = AdjustDefaults::default();
		let mut s = SelectionAdjust::from_defaults(&d);
		s.auto.enabled = true;
		s.manual.restore_colour = Some(true);
		let r = resolve(&d, &s, Some(&good()), &crate::ColourMode::Lineart);
		assert_eq!(r.black, [0.1, 0.12, 0.08]);
		assert!(r.restore_colour);
		assert_eq!(r.mode, OutputMode::Lineart);
	}

	#[test]
	fn the_area_corrections_follow_the_three_layers() {
		let d = AdjustDefaults {
			values: Adjustments {
				backlight: Level::Low,
				text: Emphasis::Standard,
				..Adjustments::default()
			},
			auto: false,
		};
		let mut s = SelectionAdjust::from_defaults(&d);
		let r = resolve_with(&d, &s, None);
		assert_eq!((r.backlight, r.text), (Level::Low, Emphasis::Standard));
		assert!(!r.area_is_neutral());
		s.manual.backlight = Some(Level::Off);
		s.manual.print_pattern = Some(PrintPattern::Magazine);
		s.manual.dust = Some(Level::High);
		s.manual.background = Some(Emphasis::Strong);
		let r = resolve_with(&d, &s, None);
		assert_eq!(r.backlight, Level::Off);
		assert_eq!(r.print_pattern, PrintPattern::Magazine);
		assert_eq!((r.dust, r.background), (Level::High, Emphasis::Strong));
		assert!(ResolvedAdjustments::NEUTRAL.area_is_neutral());
	}
}
