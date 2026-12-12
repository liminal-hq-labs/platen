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
}
