// Saturation, restore faded colour's lift, and luma.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Saturation, Restore faded colour's lift and the luma, in integers so every platform agrees.

use platen_core::ResolvedAdjustments;

use super::lut::Sample;

/// The extra saturation Restore faded colour adds on top of the person's (a fifth of the range).
pub const RESTORE_LIFT: f32 = 0.2;

/// Rec. 709 luma of three samples, in integers so every platform agrees.
#[inline(always)]
pub(crate) fn luma(r: u32, g: u32, b: u32) -> u32 {
	(2126 * r + 7152 * g + 722 * b + 5000) / 10_000
}

/// The saturation mix as a 1/256 fixed-point factor, or `None` when it changes nothing.
pub(crate) fn saturation_factor(r: &ResolvedAdjustments) -> Option<i32> {
	let s = r.saturation + if r.restore_colour { RESTORE_LIFT } else { 0.0 };
	if s == 0.0 {
		return None;
	}
	Some(((1.0 + s) * 256.0).round().clamp(0.0, 1024.0) as i32)
}

/// Mixes one RGB pixel with its own luma: factor 256 keeps it, 0 is grey, more is stronger.
#[inline(always)]
pub(crate) fn mix(rgb: [u32; 3], k: i32, max: u32) -> [u32; 3] {
	let g = luma(rgb[0], rgb[1], rgb[2]) as i32;
	let f = |c: u32| (g + (((c as i32 - g) * k + 128) >> 8)).clamp(0, max as i32) as u32;
	[f(rgb[0]), f(rgb[1]), f(rgb[2])]
}

/// Saturation applied to a band of RGB rows in place.
pub(crate) fn saturate<S: Sample>(rows: &mut [u8], stride: usize, width: usize, k: i32) {
	for row in rows.chunks_exact_mut(stride) {
		for x in 0..width {
			let i = x * 3;
			let out = mix(
				[S::get(row, i), S::get(row, i + 1), S::get(row, i + 2)],
				k,
				S::MAX,
			);
			S::put(row, i, out[0]);
			S::put(row, i + 1, out[1]);
			S::put(row, i + 2, out[2]);
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn mix_keeps_grey_and_zero_is_grey() {
		assert_eq!(mix([100, 100, 100], 400, 255), [100, 100, 100]);
		assert_eq!(mix([200, 40, 40], 256, 255), [200, 40, 40]);
		let g = mix([200, 40, 40], 0, 255);
		assert!(g[0] == g[1] && g[1] == g[2]);
		let more = mix([200, 40, 40], 512, 255);
		assert!(more[0] > 200 && more[1] < 40);
	}
}
