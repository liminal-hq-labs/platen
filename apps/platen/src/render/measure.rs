// What Auto measured for each selection, and when it must be measured again.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Auto's measurement belongs to the rectangle it was taken from (`MeasuredAt`). It is measured again, once, when the
//! selection's geometry has settled (a release, a typed value, a key step, or a drag that has paused for [`SETTLE_MS`]) and
//! never on every step of a drag; a manual value never starts a measurement and survives every one (PLT-61, PLT-125).
//! Detection measures each find from its own pixels; that measurement is used as it stands while the selection still holds the
//! rectangle it was found at.

use platen_core::{ColourMode, Measured, Rect, Selection};

use crate::app::Platen;

/// How long a drag may rest before Auto is measured at the place it has reached.
pub const SETTLE_MS: u64 = 150;

/// A measurement and the rectangle and tilt it was taken from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeasuredAt {
	/// The rectangle.
	pub rect: Rect,
	/// The tilt in degrees.
	pub angle: f64,
	/// What was measured.
	pub values: Measured,
}

impl MeasuredAt {
	/// Whether this measurement is of `geometry`.
	pub fn is_of(&self, geometry: (Rect, f64)) -> bool {
		(self.rect, self.angle) == geometry
	}
}

/// Whether a selection's picture depends on a measurement: Auto is on, or the output is black and white with the threshold left
/// automatic.
pub fn needs_measuring(
	selection: &Selection,
	defaults: &platen_core::AdjustDefaults,
	mode: &ColourMode,
) -> bool {
	selection.adjust.auto.enabled
		|| (*mode == ColourMode::Lineart
			&& selection.adjust.effective(defaults).threshold.is_none())
}

impl Platen {
	/// What Auto measured from selection `id`'s own pixels, while it holds the rectangle that was measured: this package's
	/// own measurement, else the one detection made.
	pub fn measured_for(&self, id: u64) -> Option<Measured> {
		let item = self.preview.selections().get(id)?;
		let geometry = (item.sel.rect, item.sel.angle_deg);
		self.render
			.measured(id)
			.filter(|m| m.is_of(geometry))
			.map(|m| m.values)
			.or_else(|| self.preview.detect_state().measured(id, &item.sel))
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use platen_core::AdjustDefaults;

	#[test]
	fn only_auto_or_an_automatic_threshold_in_lineart_needs_a_measurement() {
		let defaults = AdjustDefaults::default();
		let mut sel = Selection::new(Rect::new(0.0, 0.0, 10.0, 10.0));
		assert!(!needs_measuring(&sel, &defaults, &ColourMode::Colour));
		assert!(needs_measuring(&sel, &defaults, &ColourMode::Lineart));
		sel.adjust.manual.threshold = Some(Some(100));
		assert!(!needs_measuring(&sel, &defaults, &ColourMode::Lineart));
		sel.adjust.auto.enabled = true;
		assert!(needs_measuring(&sel, &defaults, &ColourMode::Colour));
	}
}
