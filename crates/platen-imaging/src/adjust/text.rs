// Enhance text: flatten the page, then deepen the strokes.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Enhance text (WP-PLT-23, PLT-226). The page background is estimated as the luma closed with a
//! 2 mm square (which removes strokes narrower than that), smoothed, and kept at or above 0.7 of
//! the page's own paper level (the 90th percentile of the estimate) so large dark areas, a
//! photograph or a filled heading, are not turned white. Each channel is divided by it, which
//! flattens uneven light, then stretched: Standard sends 0.20 to black and 0.90 to white;
//! Strong sends 0.35 and 0.80 and rounds the ends with a smoothstep.

use platen_core::{Emphasis, Raster};

use super::area::{Img, check, close, factor_for, gaussian, px_per_mm, reduce, upsample};
use super::{Cancel, RenderError};

/// The closing radius in millimetres (half the square's side).
pub const CLOSE_RADIUS_MM: f64 = 1.0;
/// The size of one block of the reduced copy.
const BLOCK_MM: f64 = 0.25;
/// The background is never taken below this fraction of the page's paper level.
const FLOOR: f32 = 0.7;

/// The stretch and whether the ends are rounded, per strength.
pub const fn curve(e: Emphasis) -> Option<(f32, f32, bool)> {
	match e {
		Emphasis::Off => None,
		Emphasis::Standard => Some((0.20, 0.90, false)),
		Emphasis::Strong => Some((0.35, 0.80, true)),
	}
}

/// Enhances the text of `work` in place at `dpi`.
pub fn enhance_text(
	work: &mut Raster,
	emphasis: Emphasis,
	dpi: u32,
	cancel: &Cancel,
) -> Result<(), RenderError> {
	let Some((lo, hi, smooth)) = curve(emphasis) else {
		return Ok(());
	};
	let mut img = Img::load(work);
	let (w, h) = (img.w, img.h);
	let f = factor_for(dpi, BLOCK_MM);
	let block_mm = f as f64 / px_per_mm(dpi);
	let (small, rw, rh) = reduce(&img.luma16(), w, h, f);
	let r = ((CLOSE_RADIUS_MM / block_mm).round() as usize).max(1);
	let closed = close(&small, rw, rh, r, cancel)?;
	let smoothed = gaussian(&closed, rw, rh, r as f64 / 2.0, cancel)?;
	let mut sorted: Vec<u16> = smoothed.iter().map(|v| v >> 4).collect();
	sorted.sort_unstable();
	let paper = f32::from(sorted[(sorted.len() * 9 / 10).min(sorted.len() - 1)] << 4) + 8.0;
	let floor = (paper * FLOOR).max(1.0);
	let bg = upsample(&smoothed, rw, rh, f, w, h);
	let (n, max) = (img.n, img.max as f32);
	for y in 0..h {
		check(cancel, y)?;
		for x in 0..w {
			let i = y * w + x;
			let b = f32::from(bg[i]).max(floor) / 65_535.0;
			for v in &mut img.data[i * n..(i + 1) * n] {
				let nrm = f32::from(*v) / max / b;
				let mut t = ((nrm - lo) / (hi - lo)).clamp(0.0, 1.0);
				if smooth {
					t = t * t * (3.0 - 2.0 * t);
				}
				*v = (t * max + 0.5) as u16;
			}
		}
	}
	img.store(work);
	Ok(())
}
