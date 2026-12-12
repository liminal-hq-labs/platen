// Brightness, contrast and gamma as one curve.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Brightness, contrast and gamma.

use platen_core::ResolvedAdjustments;

/// The strongest brightness shift, as a fraction of the range, at brightness 1.0.
pub const BRIGHTNESS_SPAN: f64 = 0.5;

/// The slope contrast gives at its two ends: `contrast` -1.0 and 1.0 (0.0 is a slope of 1).
pub fn contrast_slope(c: f64) -> f64 {
	if c == 0.0 {
		1.0
	} else {
		((c * 0.9 + 1.0) * std::f64::consts::FRAC_PI_4).tan()
	}
}

/// Brightness, then contrast about the middle, then gamma (`x^(1/gamma)`), on `x` in 0 to 1.
/// Each step is skipped when it is at its neutral value, so neutral is exactly the identity.
#[inline]
pub fn tone(r: &ResolvedAdjustments, x: f64) -> f64 {
	let mut v = x;
	let b = f64::from(r.brightness);
	if b != 0.0 {
		v = (v + b * BRIGHTNESS_SPAN).clamp(0.0, 1.0);
	}
	let c = f64::from(r.contrast);
	if c != 0.0 {
		v = ((v - 0.5) * contrast_slope(c) + 0.5).clamp(0.0, 1.0);
	}
	let g = f64::from(r.gamma);
	if g != 1.0 {
		v = v.powf(1.0 / g);
	}
	v
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn neutral_is_identity_and_each_step_moves_the_right_way() {
		let n = ResolvedAdjustments::NEUTRAL;
		assert_eq!(tone(&n, 0.37), 0.37);
		let up = ResolvedAdjustments {
			brightness: 0.4,
			..n
		};
		assert!(tone(&up, 0.5) > 0.5);
		let hi = ResolvedAdjustments { contrast: 0.5, ..n };
		assert!(tone(&hi, 0.7) > 0.7 && tone(&hi, 0.3) < 0.3);
		assert!((tone(&hi, 0.5) - 0.5).abs() < 1e-12);
		let g = ResolvedAdjustments { gamma: 2.0, ..n };
		assert!((tone(&g, 0.25) - 0.5).abs() < 1e-12);
	}

	#[test]
	fn the_order_is_brightness_then_contrast_then_gamma() {
		let r = ResolvedAdjustments {
			brightness: 0.2,
			contrast: 0.4,
			gamma: 1.5,
			..ResolvedAdjustments::NEUTRAL
		};
		let by_hand = {
			let f = |x: f32| f64::from(x);
			let v = (0.4f64 + f(0.2) * BRIGHTNESS_SPAN).clamp(0.0, 1.0);
			let v = ((v - 0.5) * contrast_slope(f(0.4)) + 0.5).clamp(0.0, 1.0);
			v.powf(1.0 / f(1.5))
		};
		assert_eq!(tone(&r, 0.4), by_hand);
	}
}
