// The encoders: a raster in, the bytes of a file out.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use platen_core::{ColourSpace, Raster};

use crate::error::OutputError;
use crate::format::{Format, Metadata, OutputFormat};

pub(crate) mod jpeg;
mod pdf;
mod png;
pub(crate) mod tiff;

/// Encodes one page. The resolution written is the raster's own `dpi` (PLT-35).
///
/// Memory: the encoders borrow the raster, so the peak is the raster plus the output plus, for 16-bit data that must be
/// byte-swapped, one more copy of the raster. That stays under three times the raster.
pub fn encode(
	raster: &Raster,
	format: &OutputFormat,
	meta: &Metadata,
) -> Result<Vec<u8>, OutputError> {
	let params = raster.params();
	if !format.format().can_hold(params.space, params.depth) {
		return Err(encode_error(
			format.format(),
			format!("{} bits per sample cannot be held", params.depth),
		));
	}
	if raster.width() == 0 || raster.height() == 0 {
		return Err(encode_error(
			format.format(),
			"the page is empty".to_owned(),
		));
	}
	match *format {
		OutputFormat::Jpeg { quality } => jpeg::encode(raster, quality, meta),
		OutputFormat::Png { compression } => png::encode(raster, compression, meta),
		OutputFormat::Tiff { compression } => tiff::encode(raster, compression, meta),
		OutputFormat::Pdf { image, quality } => pdf::encode(raster, image, quality, meta),
	}
}

pub(crate) fn encode_error(format: Format, detail: String) -> OutputError {
	OutputError::Encode { format, detail }
}

/// A 1-bit raster as 8-bit grey: a set bit is black (0), a clear bit is white (255).
pub(crate) fn expand_1bit(raster: &Raster) -> Vec<u8> {
	let w = raster.width() as usize;
	let mut out = Vec::with_capacity(w * raster.height() as usize);
	for y in 0..raster.height() {
		let row = raster.row(y);
		out.extend((0..w).map(|x| {
			if row[x / 8] >> (7 - x % 8) & 1 == 1 {
				0
			} else {
				255
			}
		}));
	}
	out
}

/// True for the colour spaces with three channels.
pub(crate) fn is_rgb(raster: &Raster) -> bool {
	raster.params().space == ColourSpace::Rgb
}

/// The dpi as the 16-bit number JPEG's header holds.
pub(crate) fn dpi_u16(dpi: u32) -> u16 {
	u16::try_from(dpi).unwrap_or(u16::MAX)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn expanding_one_bit_makes_set_bits_black() {
		let r = Raster::from_data(
			platen_core::PageParams {
				width: 10,
				height: Some(1),
				space: ColourSpace::Grey,
				depth: 1,
				dpi: 75,
			},
			1,
			vec![0b1010_0000, 0b0100_0000],
		)
		.unwrap();
		assert_eq!(
			expand_1bit(&r),
			[0, 255, 0, 255, 255, 255, 255, 255, 255, 0]
		);
	}
}
