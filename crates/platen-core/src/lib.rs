// The `platen-core` crate.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The scan model: capabilities, settings, geometry, rasters and errors. No UI, no scanner
//! dependency, no I/O.
//!
//! Everything a backend reports is untrusted: [`Capabilities::normalised`] applies the rules for
//! distrust from `docs/scanner-capabilities.md`, and [`ScanSettings::validated`] fits a person's
//! settings to what the device actually offers.

mod adjust;
mod caps;
mod error;
mod geometry;
mod option;
mod paper;
mod raster;
mod settings;
mod units;

pub use adjust::{
	AUTO_MID_RANGE, AdjustDefaults, AdjustmentPatch, Adjustments, AutoAdjust, Emphasis, Level,
	Levels, MeasureQuality, Measured, OutputMode, PrintPattern, ResolvedAdjustments,
	SelectionAdjust, resolve,
};
pub use caps::{
	COMMON_RESOLUTIONS, Capabilities, ColourMode, ModeCaps, NativeControls, Resolutions,
	SourceCaps, SourceKind,
};
pub use error::ScanError;
pub use geometry::{Area, Rect, Rotation, Selection};
pub use option::{Constraint, DeviceId, DeviceOption, OptionId, OptionKind, OptionValue};
pub use paper::{PAPER_SIZES, PaperSize, paper_sizes_for};
pub use raster::{ColourSpace, PageParams, Raster, rows_to_rgba8};
pub use settings::{ScanRequest, ScanSettings, SettingField, ids};
pub use units::{LengthUnit, MM_PER_INCH, Unit, mm_to_pixels, pixels_to_mm};

/// The crate's name, which the smoke test checks.
pub const CRATE_NAME: &str = "platen-core";

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn crate_is_wired_into_the_workspace() {
		assert_eq!(CRATE_NAME, env!("CARGO_PKG_NAME"));
	}
}
