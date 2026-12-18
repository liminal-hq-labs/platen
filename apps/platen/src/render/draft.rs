// The reduced picture a big selection is drawn from first.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A selection over an eighth of a megapixel gets a half-scale draft before its full render (WP-PLT-16): the preview raster
//! averaged two by two, made once per preview and shared. It is only a smaller input; the draft goes through the same
//! `render_in_place` as the full picture. The half raster's resolution is a whole number of dots per inch, so the selection
//! is scaled by the small difference to keep the draft over the same part of the glass.

use platen_core::{PageParams, Raster, Selection};

/// A selection of more pixels than this (an eighth of a megapixel) is drawn as a draft first.
pub const DRAFT_ABOVE_PIXELS: f64 = 131_072.0;

/// The resolution of the half-scale copy.
pub fn half_dpi(dpi: u32) -> u32 {
	(dpi.div_ceil(2)).max(1)
}

/// The raster with every two by two pixels averaged, rounding to nearest. `None` for a page that is not 8-bit or is too small
/// to halve.
pub fn halve(raster: &Raster) -> Option<Raster> {
	let p = raster.params();
	if p.depth != 8 || raster.width() < 2 || raster.height() < 2 {
		return None;
	}
	let (w, h) = (raster.width() / 2, raster.height() / 2);
	let channels = p.space.channels();
	let mut data = vec![0_u8; w as usize * h as usize * channels];
	for y in 0..h as usize {
		let (top, bottom) = (raster.row(y as u32 * 2), raster.row(y as u32 * 2 + 1));
		let out = &mut data[y * w as usize * channels..(y + 1) * w as usize * channels];
		for x in 0..w as usize {
			for c in 0..channels {
				let at = x * 2 * channels + c;
				let sum = u32::from(top[at])
					+ u32::from(top[at + channels])
					+ u32::from(bottom[at])
					+ u32::from(bottom[at + channels]);
				out[x * channels + c] = ((sum + 2) / 4) as u8;
			}
		}
	}
	Raster::from_data(
		PageParams {
			width: w,
			height: Some(h),
			space: p.space,
			depth: 8,
			dpi: half_dpi(p.dpi),
		},
		h,
		data,
	)
}

/// `selection` with its millimetres scaled so that, read at the half raster's whole-number resolution, it lies over the same
/// part of the glass as the original does at the full resolution.
pub fn scaled_for_half(selection: &Selection, dpi: u32) -> Selection {
	let scale = (f64::from(dpi) / 2.0) / f64::from(half_dpi(dpi));
	let mut out = *selection;
	out.rect.x *= scale;
	out.rect.y *= scale;
	out.rect.w *= scale;
	out.rect.h *= scale;
	out
}

#[cfg(test)]
mod tests {
	use super::*;
	use platen_core::{ColourSpace, Rect};

	#[test]
	fn halving_averages_two_by_two_and_halves_the_resolution() {
		let mut r = Raster::new(4, 2, ColourSpace::Rgb, 8, 75).unwrap();
		for (i, v) in r.data_mut().iter_mut().enumerate() {
			*v = (i % 256) as u8;
		}
		let half = halve(&r).unwrap();
		assert_eq!((half.width(), half.height(), half.params().dpi), (2, 1, 38));
		// Red of the first output pixel: (0, 3, 12, 15) averaged.
		assert_eq!(half.data()[0], ((0 + 3 + 12 + 15 + 2) / 4) as u8);
	}

	#[test]
	fn a_page_that_is_not_eight_bit_has_no_draft() {
		let r = Raster::new(8, 8, ColourSpace::Rgb, 16, 75).unwrap();
		assert!(halve(&r).is_none());
	}

	#[test]
	fn an_even_resolution_leaves_the_selection_as_it_is() {
		let sel = Selection::new(Rect::new(10.0, 20.0, 30.0, 40.0));
		assert_eq!(scaled_for_half(&sel, 300), sel);
		let odd = scaled_for_half(&sel, 75);
		assert!((odd.rect.x - 10.0 * 37.5 / 38.0).abs() < 1e-9);
	}
}
