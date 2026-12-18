// The `platen-imaging` crate.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Image processing in plain Rust: detection, straightening and adjustments. No UI, no scanner dependency.

pub mod adjust;
pub mod blank;
pub mod detect;
pub mod geometry;

pub use adjust::{
	CHAIN, Cancel, Geometry, RenderError, Step, Tile, histogram, measure, measure_whole, render,
	render_in_place,
};
pub use blank::is_blank;
pub use detect::{
	DetectedItem, ItemKind, Sensitivity, corners, detect, detect_document, tilted_iou,
};
pub use geometry::{
	Canvas, Edge, PixelRect, Skew, crop, crop_mm, deskew, estimate_skew, extract_rect,
	extract_selection, rotate, rotate_quarters, straighten,
};

/// The crate's name, which the smoke test checks.
pub const CRATE_NAME: &str = "platen-imaging";

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn crate_is_wired_into_the_workspace() {
		assert_eq!(CRATE_NAME, env!("CARGO_PKG_NAME"));
	}
}
