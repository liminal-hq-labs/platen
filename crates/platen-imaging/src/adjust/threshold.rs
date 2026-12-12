// Colour-mode conversion and the black and white threshold.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Otsu's threshold and the colour-mode conversion that ends the chain.

use platen_core::{ColourSpace, OutputMode, PageParams, Raster, ResolvedAdjustments};

use super::colour::luma;
use super::lut::{S8, S16, Sample};
use super::{BAND_ROWS, Cancel, RenderError};

/// Otsu's threshold on a 256-bin histogram: the cut that best separates dark from light. Values
/// in bins up to and including the result are the dark class. Returns 127 for an empty histogram.
pub fn otsu(hist: &[u32; 256]) -> u8 {
	let total: u64 = hist.iter().map(|&c| u64::from(c)).sum();
	if total == 0 {
		return 127;
	}
	let sum_all: u64 = hist
		.iter()
		.enumerate()
		.map(|(i, &c)| i as u64 * u64::from(c))
		.sum();
	let (mut w0, mut sum0) = (0u64, 0u64);
	let mut best = (0.0f64, 127u8);
	for (t, &c) in hist.iter().enumerate() {
		w0 += u64::from(c);
		if w0 == 0 {
			continue;
		}
		let w1 = total - w0;
		if w1 == 0 {
			break;
		}
		sum0 += t as u64 * u64::from(c);
		let m0 = sum0 as f64 / w0 as f64;
		let m1 = (sum_all - sum0) as f64 / w1 as f64;
		let between = w0 as f64 * w1 as f64 * (m0 - m1) * (m0 - m1);
		if between > best.0 {
			best = (between, t as u8);
		}
	}
	best.1
}

/// Converts to the resolved colour mode as the chain's last step: grey takes the luma, lineart
/// is one bit with a set bit for black (darker than the threshold). Returns the raster unchanged
/// for colour, and for grey on a raster that is already grey.
pub(crate) fn convert(
	work: Raster,
	r: &ResolvedAdjustments,
	cancel: &Cancel,
) -> Result<Raster, RenderError> {
	let p = work.params();
	match r.mode {
		OutputMode::Colour => Ok(work),
		OutputMode::Grey if p.space == ColourSpace::Grey => Ok(work),
		OutputMode::Grey => to_grey(&work, cancel),
		OutputMode::Lineart => {
			if p.space == ColourSpace::Grey && p.depth == 1 {
				return Ok(work);
			}
			to_lineart(&work, r.threshold, cancel)
		}
	}
}

fn to_grey(src: &Raster, cancel: &Cancel) -> Result<Raster, RenderError> {
	match src.params().depth {
		8 => to_grey_with::<S8>(src, cancel),
		_ => to_grey_with::<S16>(src, cancel),
	}
}

fn to_grey_with<S: Sample>(src: &Raster, cancel: &Cancel) -> Result<Raster, RenderError> {
	let p = src.params();
	let (w, h) = (p.width as usize, src.height() as usize);
	let mut out = Raster::new(p.width, src.height(), ColourSpace::Grey, p.depth, p.dpi)
		.ok_or(RenderError::Empty)?;
	let ostride = out.params().bytes_per_row();
	for y0 in (0..h).step_by(BAND_ROWS) {
		if cancel.is_cancelled() {
			return Err(RenderError::Cancelled);
		}
		for y in y0..(y0 + BAND_ROWS).min(h) {
			let row = src.row(y as u32);
			let orow = &mut out.data_mut()[y * ostride..(y + 1) * ostride];
			for x in 0..w {
				let v = luma(
					S::get(row, x * 3),
					S::get(row, x * 3 + 1),
					S::get(row, x * 3 + 2),
				);
				S::put(orow, x, v);
			}
		}
	}
	Ok(out)
}

fn to_lineart(src: &Raster, threshold: f32, cancel: &Cancel) -> Result<Raster, RenderError> {
	let p = src.params();
	let (w, h) = (p.width as usize, src.height() as usize);
	let max = if p.depth == 8 { 255.0 } else { 65_535.0 };
	let cut = (f64::from(threshold.clamp(0.0, 1.0)) * max).round() as u32;
	let mut out = Raster::new(p.width, src.height(), ColourSpace::Grey, 1, p.dpi)
		.ok_or(RenderError::Empty)?;
	let ostride = out.params().bytes_per_row();
	let rgb = p.space == ColourSpace::Rgb;
	for y0 in (0..h).step_by(BAND_ROWS) {
		if cancel.is_cancelled() {
			return Err(RenderError::Cancelled);
		}
		for y in y0..(y0 + BAND_ROWS).min(h) {
			let row = src.row(y as u32);
			let orow = &mut out.data_mut()[y * ostride..(y + 1) * ostride];
			for x in 0..w {
				let v = match (p.depth, rgb) {
					(8, true) => luma(
						row[x * 3].into(),
						row[x * 3 + 1].into(),
						row[x * 3 + 2].into(),
					),
					(8, false) => u32::from(row[x]),
					(_, true) => luma(
						S16::get(row, x * 3),
						S16::get(row, x * 3 + 1),
						S16::get(row, x * 3 + 2),
					),
					(_, false) => S16::get(row, x),
				};
				if v < cut {
					orow[x / 8] |= 0x80 >> (x % 8);
				}
			}
		}
	}
	Ok(out)
}

/// A 1-bit raster widened to 8-bit grey (a set bit is black), so the chain has one path.
pub(crate) fn widen_1bit(src: &Raster) -> Raster {
	let p = src.params();
	let (w, h) = (p.width as usize, src.height() as usize);
	let params = PageParams { depth: 8, ..p };
	let mut data = Vec::with_capacity(w * h);
	for y in 0..h {
		let row = src.row(y as u32);
		for x in 0..w {
			data.push(if row[x / 8] >> (7 - x % 8) & 1 == 1 {
				0
			} else {
				255
			});
		}
	}
	Raster::from_data(params, h as u32, data).expect("sizes match")
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn otsu_splits_two_humps() {
		let mut h = [0u32; 256];
		h[40] = 500;
		h[200] = 500;
		let t = otsu(&h);
		assert!((40..200).contains(&t), "got {t}");
		assert_eq!(otsu(&[0; 256]), 127);
	}
}
