// Shared helpers for the output tests: synthetic rasters, the fixed metadata and PSNR.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

#![allow(dead_code)]

use platen_core::{ColourSpace, PageParams, Raster};
use platen_output::{LocalDateTime, Metadata};

/// A smooth, deterministic picture: a diagonal gradient per channel with a bright block, so JPEG has something to get wrong
/// and every pixel differs from its neighbours (a mix-up of rows or channels shows).
pub fn raster(space: ColourSpace, depth: u8, width: u32, height: u32, dpi: u32) -> Raster {
	let params = PageParams {
		width,
		height: Some(height),
		space,
		depth,
		dpi,
	};
	let channels = space.channels();
	let mut data = Vec::with_capacity(params.bytes_per_row() * height as usize);
	for y in 0..height {
		if depth == 1 {
			let mut row = vec![0u8; params.bytes_per_row()];
			for x in 0..width {
				// A diagonal stripe and a frame: black where set.
				let black =
					(x + y) % 7 < 3 || x == 0 || y == 0 || x == width - 1 || y == height - 1;
				if black {
					row[(x / 8) as usize] |= 0x80 >> (x % 8);
				}
			}
			data.extend_from_slice(&row);
			continue;
		}
		for x in 0..width {
			for c in 0..channels {
				let base = (x * 200 / width.max(1) + y * 55 / height.max(1) + c as u32 * 20) % 256;
				let value = if (width / 3..width / 2).contains(&x)
					&& (height / 3..height / 2).contains(&y)
				{
					250 - c as u32 * 10
				} else {
					base
				};
				if depth == 8 {
					data.push(value as u8);
				} else {
					// 16-bit: spread over the range, with the low byte different from the high one.
					let v = value * 257 + x % 5;
					data.extend_from_slice(&(v as u16).to_le_bytes());
				}
			}
		}
	}
	Raster::from_data(params, height, data).expect("the synthetic raster is valid")
}

/// Fixed metadata so files repeat byte for byte.
pub fn test_meta() -> Metadata {
	Metadata {
		software: "Platen test".to_owned(),
		created: Some(LocalDateTime::new(2026, 12, 12, 14, 3, 27)),
		icc_profile: None,
	}
}

/// Peak signal-to-noise ratio in dB between two equal-length 8-bit buffers.
pub fn psnr(a: &[u8], b: &[u8]) -> f64 {
	assert_eq!(a.len(), b.len());
	let mse: f64 = a
		.iter()
		.zip(b)
		.map(|(x, y)| {
			let d = f64::from(*x) - f64::from(*y);
			d * d
		})
		.sum::<f64>()
		/ a.len() as f64;
	if mse == 0.0 {
		f64::INFINITY
	} else {
		10.0 * (255.0f64 * 255.0 / mse).log10()
	}
}
