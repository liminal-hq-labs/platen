// Per-selection adjustments: measuring, the tone steps and the one pipeline.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The adjustment pipeline (WP-PLT-15, PLT-62, PLT-120 to PLT-127).
//!
//! `measure` reads a selection's own pixels; `platen_core::resolve` lays the default, Auto's
//! measurement and the person's values over each other; `render` is the one function that turns
//! pixels and resolved values into an output picture, for the scan and the preview alike;
//! `render_in_place` is the same chain on the selection's box for the Glass view. All of them are
//! pure: no clock, no randomness, no threads that change a result.

#![allow(clippy::needless_range_loop, clippy::chunks_exact_to_as_chunks)]

use std::sync::atomic::{AtomicBool, Ordering};

mod area;
pub mod background;
pub mod backlight;
pub mod colour;
pub mod descreen;
pub mod dust;
pub mod levels;
mod lut;
pub mod measure;
pub mod render;
pub mod sharpen;
pub mod text;
pub mod threshold;
pub mod tone;

pub use background::remove_background;
pub use backlight::fix_backlight;
pub use descreen::descreen;
pub use dust::remove_dust;
pub use measure::{histogram, measure, measure_px, measure_whole};
pub use render::{Geometry, Tile, render, render_in_place};
pub use sharpen::sharpen;
pub use text::enhance_text;

/// How many rows the chain works through between looks at the cancel flag.
pub const BAND_ROWS: usize = 32;

/// Why a render gave nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderError {
	/// The caller's cancel check said stop; no half-made picture is returned (PLT-63).
	Cancelled,
	/// The region holds no pixels.
	Empty,
}

impl std::fmt::Display for RenderError {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		match self {
			RenderError::Cancelled => f.write_str("the render was cancelled"),
			RenderError::Empty => f.write_str("the region holds no pixels"),
		}
	}
}

impl std::error::Error for RenderError {}

/// A way to ask "should this stop?", looked at once per [`BAND_ROWS`] rows.
#[derive(Clone, Copy)]
pub enum Cancel<'a> {
	/// Never.
	Never,
	/// When the flag is set.
	Flag(&'a AtomicBool),
	/// When the function says so (the render worker compares a generation counter).
	Check(&'a dyn Fn() -> bool),
}

impl Cancel<'_> {
	/// True when the work should stop.
	pub fn is_cancelled(&self) -> bool {
		match self {
			Cancel::Never => false,
			Cancel::Flag(f) => f.load(Ordering::Relaxed),
			Cancel::Check(f) => f(),
		}
	}
}

/// One step of the fixed chain ([scanner-capabilities.md], "The order adjustments run in").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
	/// Crop, rotate and straighten.
	Geometry,
	/// Levels: Auto's measured points or the manual ones.
	Levels,
	/// Restore faded colour: per-channel levels, then a saturation lift.
	RestoreColour,
	/// Fix backlighting (WP-PLT-23).
	Backlight,
	/// Brightness, then contrast, then gamma.
	BrightnessContrastGamma,
	/// Saturation.
	Saturation,
	/// Remove background (WP-PLT-23).
	RemoveBackground,
	/// Reduce print pattern (WP-PLT-23).
	ReducePrintPattern,
	/// Remove dust (WP-PLT-23).
	RemoveDust,
	/// Sharpen (WP-PLT-23).
	Sharpen,
	/// Enhance text (WP-PLT-23).
	EnhanceText,
	/// Colour-mode conversion and threshold.
	ModeAndThreshold,
}

/// The chain, in order, with whether `render` runs the step (all of them, since WP-PLT-23).
pub const CHAIN: [(Step, bool); 12] = [
	(Step::Geometry, true),
	(Step::Levels, true),
	(Step::RestoreColour, true),
	(Step::Backlight, true),
	(Step::BrightnessContrastGamma, true),
	(Step::Saturation, true),
	(Step::RemoveBackground, true),
	(Step::ReducePrintPattern, true),
	(Step::RemoveDust, true),
	(Step::Sharpen, true),
	(Step::EnhanceText, true),
	(Step::ModeAndThreshold, true),
];
