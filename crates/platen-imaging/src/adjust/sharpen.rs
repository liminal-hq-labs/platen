// Sharpen: an unsharp mask on the luma.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Sharpen (WP-PLT-23, PLT-221). The radius is a physical size converted with the resolution, so
//! the same setting covers the same amount of paper at any scan resolution (PLT-64).

use platen_core::{Level, Raster};

use super::area::{Img, check, px_per_mm, unsharp_delta};
use super::{Cancel, RenderError};

/// The blur radius (sigma, millimetres) and amount of each strength.
pub const fn params(level: Level) -> Option<(f64, f32)> {
	match level {
		Level::Off => None,
		Level::Low => Some((0.20, 0.6)),
		Level::Medium => Some((0.25, 1.0)),
		Level::High => Some((0.30, 1.4)),
	}
}

/// Sharpens `work` in place at `dpi`. Only the brightness changes, so colour edges do not
/// fringe; the change is cored (a little noise is ignored) and softly limited (no strong halos).
/// Off leaves every byte alone. A sigma under a quarter of a pixel (a very coarse scan) does
/// nothing.
pub fn sharpen(
	work: &mut Raster,
	level: Level,
	dpi: u32,
	cancel: &Cancel,
) -> Result<(), RenderError> {
	let Some((sigma_mm, amount)) = params(level) else {
		return Ok(());
	};
	let mut img = Img::load(work);
	let luma = img.luma16();
	let delta = unsharp_delta(
		&luma,
		img.w,
		img.h,
		sigma_mm * px_per_mm(dpi),
		amount,
		cancel,
	)?;
	for y in 0..img.h {
		check(cancel, y)?;
		for i in y * img.w..(y + 1) * img.w {
			if delta[i] != 0 {
				img.add_delta(i, delta[i]);
			}
		}
	}
	img.store(work);
	Ok(())
}
