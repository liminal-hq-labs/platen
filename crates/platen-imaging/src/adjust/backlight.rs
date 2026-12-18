// Fix backlighting: lift shadows that sit in dark surroundings.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Fix backlighting (WP-PLT-23, PLT-224). The local brightness is the luma blurred over about
//! 6 mm (done on a reduced copy, so it costs the same at any resolution). Where it is below the
//! picture's own mean, each pixel goes through `x^(1/g)`, a curve that keeps black and white
//! and lifts the shadows, with `g = 1 + amount * how_much_darker`. A uniformly dark picture is
//! not touched: only what is dark against its own picture is lifted.

use platen_core::{Level, Raster};

use super::area::{Img, check, factor_for, gaussian, reduce, upsample};
use super::{Cancel, RenderError};

/// The strength of each level: the extra gamma at full shadow.
pub const fn amount(level: Level) -> Option<f32> {
	match level {
		Level::Off => None,
		Level::Low => Some(0.8),
		Level::Medium => Some(1.5),
		Level::High => Some(2.5),
	}
}

/// The sigma of the local brightness, in millimetres.
pub const WINDOW_SIGMA_MM: f64 = 3.0;
/// How much darker than the picture a place must be before it is lifted at all.
const DEAD_ZONE: f32 = 0.05;
/// The size of one block of the reduced copy, in millimetres.
const BLOCK_MM: f64 = 0.5;

/// Lifts the shadows of `work` in place at `dpi`.
pub fn fix_backlight(
	work: &mut Raster,
	level: Level,
	dpi: u32,
	cancel: &Cancel,
) -> Result<(), RenderError> {
	let Some(amount) = amount(level) else {
		return Ok(());
	};
	let mut img = Img::load(work);
	let (w, h) = (img.w, img.h);
	let f = factor_for(dpi, BLOCK_MM);
	let (small, rw, rh) = reduce(&img.luma16(), w, h, f);
	let block_mm = f as f64 / super::area::px_per_mm(dpi);
	let blurred = gaussian(&small, rw, rh, WINDOW_SIGMA_MM / block_mm, cancel)?;
	let mean = small.iter().map(|&v| f64::from(v)).sum::<f64>() / small.len() as f64 / 65_535.0;
	let mean = (mean as f32).max(0.02);
	let local = upsample(&blurred, rw, rh, f, w, h);
	let max = img.max as f32;
	let n = img.n;
	for y in 0..h {
		check(cancel, y)?;
		for x in 0..w {
			let i = y * w + x;
			let m = f32::from(local[i]) / 65_535.0;
			let dark = (((mean - m) / mean - DEAD_ZONE).max(0.0) / (1.0 - DEAD_ZONE)).min(1.0);
			if dark == 0.0 {
				continue;
			}
			let inv = 1.0 / (1.0 + amount * dark);
			for v in &mut img.data[i * n..(i + 1) * n] {
				*v = ((f32::from(*v) / max).powf(inv) * max + 0.5) as u16;
			}
		}
	}
	img.store(work);
	Ok(())
}
