// Reduce print pattern: a low-pass matched to the screen, then a light sharpen.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Reduce print pattern (WP-PLT-23, PLT-222). The low-pass sigma is a third of the screen's dot
//! pitch (a Gaussian that size takes the dot frequency to under a tenth), in millimetres; the
//! light sharpen afterwards brings the edges back.

use platen_core::{PrintPattern, Raster};

use super::area::{Img, check, gaussian, px_per_mm, unsharp_delta};
use super::{Cancel, RenderError};

/// The low-pass sigma in millimetres for a screen, or `None` when off.
pub const fn sigma_mm(p: PrintPattern) -> Option<f64> {
	match p {
		PrintPattern::Off => None,
		// 85 lines to the inch: a 0.30 mm pitch.
		PrintPattern::Newspaper => Some(0.105),
		// 133 lines: 0.19 mm.
		PrintPattern::Magazine => Some(0.067),
		// 175 lines: 0.145 mm.
		PrintPattern::FinePrint => Some(0.05),
	}
}

/// The light sharpen after the low-pass: its sigma is this many times the low-pass sigma...
const RESHARPEN_SIGMA: f64 = 1.8;
/// ... and its amount.
const RESHARPEN_AMOUNT: f32 = 0.6;

/// Reduces the print pattern of `work` in place at `dpi`. A low-pass under a quarter of a
/// pixel (a preview, where the screen is finer than a pixel) changes nothing: the pattern is
/// not there to remove, and the control says "Approximate in preview".
pub fn descreen(
	work: &mut Raster,
	pattern: PrintPattern,
	dpi: u32,
	cancel: &Cancel,
) -> Result<(), RenderError> {
	let Some(s_mm) = sigma_mm(pattern) else {
		return Ok(());
	};
	let sigma = s_mm * px_per_mm(dpi);
	if sigma < 0.25 {
		return Ok(());
	}
	let mut img = Img::load(work);
	for c in 0..img.n {
		let blurred = gaussian(&img.plane(c), img.w, img.h, sigma, cancel)?;
		img.set_plane(c, &blurred);
	}
	let luma = img.luma16();
	let delta = unsharp_delta(
		&luma,
		img.w,
		img.h,
		sigma * RESHARPEN_SIGMA,
		RESHARPEN_AMOUNT,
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
