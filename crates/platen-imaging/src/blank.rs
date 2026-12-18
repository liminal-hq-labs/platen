// Blank page detection for the feeder's "Skip blank pages".
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Whether a scanned page holds anything (PLT-281). The test is on ink coverage: a pixel is ink when its luma is more than
//! [`INK_LEVELS`] below the page's own paper (the median luma, so a cream or grey sheet counts as paper), and a page is blank
//! when ink covers less than [`COVERAGE`] of what is looked at. The outer [`MARGIN`] of the page is left out, because the
//! edge of a scan often holds a shadow or the feeder's roller marks. Pages are sampled on a grid of at most about
//! [`SAMPLES`] pixels, so the cost does not grow with the resolution.

use platen_core::{PageParams, Raster, rows_to_rgba8};

/// How far below the paper a pixel must be to count as ink, in levels of 255.
pub const INK_LEVELS: u8 = 48;

/// The share of the sampled pixels that may be ink on a blank page (0.2%): a speck, a punch hole's shadow or scanner noise.
pub const COVERAGE: f64 = 0.002;

/// The share of each side left out of the test.
pub const MARGIN: f64 = 0.03;

/// About how many pixels are sampled.
pub const SAMPLES: usize = 400_000;

/// Whether `raster` is a blank page.
pub fn is_blank(raster: &Raster) -> bool {
	let (w, h) = (raster.width() as usize, raster.height() as usize);
	if w == 0 || h == 0 {
		return true;
	}
	let (x0, x1) = inner(w);
	let (y0, y1) = inner(h);
	let (iw, ih) = (x1 - x0, y1 - y0);
	let step = (((iw * ih) as f64 / SAMPLES as f64).sqrt().ceil() as usize).max(1);
	let params = raster.params();
	let one_row = PageParams {
		height: Some(1),
		..params
	};
	let mut lumas: Vec<u8> = Vec::with_capacity(iw.div_ceil(step) * ih.div_ceil(step));
	for y in (y0..y1).step_by(step) {
		let rgba = rows_to_rgba8(&one_row, raster.row(y as u32));
		for x in (x0..x1).step_by(step) {
			let p = &rgba[x * 4..x * 4 + 3];
			lumas.push(
				((u32::from(p[0]) * 299 + u32::from(p[1]) * 587 + u32::from(p[2]) * 114) / 1000)
					as u8,
			);
		}
	}
	if lumas.is_empty() {
		return true;
	}
	let mut sorted = lumas.clone();
	sorted.sort_unstable();
	let paper = sorted[sorted.len() / 2];
	let floor = paper.saturating_sub(INK_LEVELS);
	let ink = lumas.iter().filter(|l| **l < floor).count();
	(ink as f64) / (lumas.len() as f64) < COVERAGE
}

/// The range left after the margin is taken from both ends of a side of `len` pixels.
fn inner(len: usize) -> (usize, usize) {
	let cut = ((len as f64) * MARGIN) as usize;
	if len > 2 * cut + 1 {
		(cut, len - cut)
	} else {
		(0, len)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use platen_core::ColourSpace;

	fn page(width: u32, height: u32, fill: u8) -> Raster {
		let mut r = Raster::new(width, height, ColourSpace::Grey, 8, 100).unwrap();
		r.data_mut().fill(fill);
		r
	}

	fn ink(r: &mut Raster, x: std::ops::Range<u32>, y: std::ops::Range<u32>) {
		let stride = r.params().bytes_per_row();
		for yy in y {
			for xx in x.clone() {
				r.data_mut()[yy as usize * stride + xx as usize] = 20;
			}
		}
	}

	#[test]
	fn an_empty_white_page_is_blank() {
		assert!(is_blank(&page(300, 400, 250)));
	}

	#[test]
	fn a_grey_sheet_with_nothing_on_it_is_blank_too() {
		assert!(is_blank(&page(300, 400, 150)));
	}

	#[test]
	fn a_page_with_a_paragraph_is_not() {
		let mut p = page(300, 400, 250);
		ink(&mut p, 50..250, 100..130);
		assert!(!is_blank(&p));
	}

	#[test]
	fn a_speck_is_still_blank_and_a_shadow_on_the_edge_is_left_out() {
		let mut p = page(300, 400, 250);
		ink(&mut p, 100..102, 100..102);
		ink(&mut p, 0..6, 0..400);
		assert!(is_blank(&p));
	}

	#[test]
	fn faint_show_through_is_not_ink() {
		let mut p = page(300, 400, 250);
		let stride = p.params().bytes_per_row();
		for y in 50..350usize {
			for x in 40..260usize {
				p.data_mut()[y * stride + x] = 225;
			}
		}
		assert!(is_blank(&p));
	}

	#[test]
	fn a_one_bit_page_reads_the_same_way() {
		let mut p = Raster::new(160, 200, ColourSpace::Grey, 1, 100).unwrap();
		assert!(is_blank(&p));
		let stride = p.params().bytes_per_row();
		for y in 60..90usize {
			for byte in 5..15usize {
				p.data_mut()[y * stride + byte] = 0xff;
			}
		}
		assert!(!is_blank(&p));
	}
}
