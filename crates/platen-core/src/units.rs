// Units and conversion between millimetres, inches and pixels.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use serde::{Deserialize, Serialize};

/// Millimetres in one inch.
pub const MM_PER_INCH: f64 = 25.4;

/// The unit of a device option's value, as SANE reports it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Unit {
	/// No unit.
	#[default]
	None,
	/// Pixels.
	Pixel,
	/// Bits.
	Bit,
	/// Millimetres.
	Mm,
	/// Dots per inch.
	Dpi,
	/// Percent.
	Percent,
	/// Microseconds.
	Microsecond,
}

impl Unit {
	/// The suffix the UI shows after a value (not translated: symbols only).
	pub fn suffix(self) -> &'static str {
		match self {
			Unit::None => "",
			Unit::Pixel => "px",
			Unit::Bit => "bit",
			Unit::Mm => "mm",
			Unit::Dpi => "dpi",
			Unit::Percent => "%",
			Unit::Microsecond => "\u{b5}s",
		}
	}
}

/// A length unit a person can choose for the scan area.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LengthUnit {
	/// Millimetres.
	#[default]
	Millimetre,
	/// Centimetres.
	Centimetre,
	/// Inches.
	Inch,
}

impl LengthUnit {
	/// Converts a value in this unit to millimetres.
	pub fn to_mm(self, value: f64) -> f64 {
		match self {
			LengthUnit::Millimetre => value,
			LengthUnit::Centimetre => value * 10.0,
			LengthUnit::Inch => value * MM_PER_INCH,
		}
	}

	/// Converts millimetres to a value in this unit.
	pub fn from_mm(self, mm: f64) -> f64 {
		match self {
			LengthUnit::Millimetre => mm,
			LengthUnit::Centimetre => mm / 10.0,
			LengthUnit::Inch => mm / MM_PER_INCH,
		}
	}
}

/// The number of whole pixels that cover `mm` at `dpi` (rounded to nearest, at least one).
pub fn mm_to_pixels(mm: f64, dpi: u32) -> u32 {
	((mm / MM_PER_INCH) * f64::from(dpi)).round().max(1.0) as u32
}

/// The length in millimetres of `pixels` at `dpi`.
pub fn pixels_to_mm(pixels: u32, dpi: u32) -> f64 {
	f64::from(pixels) / f64::from(dpi.max(1)) * MM_PER_INCH
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn length_units_round_trip() {
		for unit in [
			LengthUnit::Millimetre,
			LengthUnit::Centimetre,
			LengthUnit::Inch,
		] {
			let back = unit.from_mm(unit.to_mm(12.5));
			assert!((back - 12.5).abs() < 1e-9);
		}
		assert!((LengthUnit::Inch.to_mm(1.0) - 25.4).abs() < 1e-12);
		assert!((LengthUnit::Centimetre.to_mm(2.0) - 20.0).abs() < 1e-12);
	}

	#[test]
	fn pixels_for_a_known_glass() {
		// The Brother's glass at 100 dpi: 850 x 1169 (docs/scanner-capabilities.md).
		assert_eq!(mm_to_pixels(215.9, 100), 850);
		assert_eq!(mm_to_pixels(296.926, 100), 1169);
		assert_eq!(mm_to_pixels(0.001, 75), 1);
		assert!((pixels_to_mm(300, 300) - 25.4).abs() < 1e-12);
	}
}
