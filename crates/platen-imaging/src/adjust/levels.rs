// The levels step: black point, white point and midtone, per channel.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The levels step.

use platen_core::ResolvedAdjustments;

/// Levels on a value `x` in 0 to 1 for channel `ch`: stretch the black to white span to the full
/// range, then the midtone gamma (`x^(1/mid)`, so more than 1.0 brightens). With Restore faded
/// colour the black and white points differ by channel; that is the whole of "restore", plus a
/// saturation lift in the colour step.
#[inline]
pub fn levels(r: &ResolvedAdjustments, ch: usize, x: f64) -> f64 {
	let (b, w) = (f64::from(r.black[ch]), f64::from(r.white[ch]));
	let mut v = if b == 0.0 && w == 1.0 {
		x
	} else {
		((x - b) / (w - b).max(1e-4)).clamp(0.0, 1.0)
	};
	let mid = f64::from(r.mid);
	if mid != 1.0 {
		v = v.powf(1.0 / mid.max(0.01));
	}
	v
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn neutral_is_exact_and_points_stretch() {
		let n = ResolvedAdjustments::NEUTRAL;
		for i in 0..=255 {
			let x = f64::from(i) / 255.0;
			assert_eq!(levels(&n, 0, x), x);
		}
		let r = ResolvedAdjustments {
			black: [0.2; 3],
			white: [0.8; 3],
			..n
		};
		assert_eq!(levels(&r, 1, 0.1), 0.0);
		assert_eq!(levels(&r, 1, 0.9), 1.0);
		assert!((levels(&r, 1, 0.5) - 0.5).abs() < 1e-6);
		let m = ResolvedAdjustments { mid: 2.0, ..n };
		assert!(
			(levels(&m, 0, 0.25) - 0.5).abs() < 1e-12,
			"mid 2 lifts 0.25 to 0.5"
		);
	}
}
