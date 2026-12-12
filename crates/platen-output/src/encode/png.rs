// PNG with the `png` crate: 1, 8 and 16 bits, grey and RGB, the resolution in a `pHYs` chunk.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::borrow::Cow;

use platen_core::Raster;
use png::{BitDepth, ColorType, Compression, Info, PixelDimensions, Unit};

use super::{encode_error, is_rgb};
use crate::error::OutputError;
use crate::format::{Format, Metadata, PngCompression};

pub(super) fn encode(
	raster: &Raster,
	compression: PngCompression,
	meta: &Metadata,
) -> Result<Vec<u8>, OutputError> {
	let fail = |e: &dyn std::fmt::Display| encode_error(Format::Png, e.to_string());
	let params = raster.params();
	let mut info = Info::with_size(raster.width(), raster.height());
	info.color_type = if is_rgb(raster) {
		ColorType::Rgb
	} else {
		ColorType::Grayscale
	};
	info.bit_depth = match params.depth {
		1 => BitDepth::One,
		8 => BitDepth::Eight,
		_ => BitDepth::Sixteen,
	};
	// PNG counts pixels per metre.
	let ppm = (f64::from(params.dpi) / 0.0254).round() as u32;
	info.pixel_dims = Some(PixelDimensions {
		xppu: ppm,
		yppu: ppm,
		unit: Unit::Meter,
	});
	info.icc_profile = meta.icc_profile.as_deref().map(Cow::Borrowed);

	let mut out = Vec::new();
	let mut encoder = png::Encoder::with_info(&mut out, info).map_err(|e| fail(&e))?;
	encoder.set_compression(match compression {
		PngCompression::Fast => Compression::Fast,
		PngCompression::Balanced => Compression::Balanced,
		PngCompression::Smallest => Compression::High,
	});
	encoder
		.add_text_chunk("Software".to_owned(), meta.software.clone())
		.map_err(|e| fail(&e))?;
	if let Some(t) = meta.created {
		encoder
			.add_text_chunk("Creation Time".to_owned(), t.to_string())
			.map_err(|e| fail(&e))?;
	}
	let mut writer = encoder.write_header().map_err(|e| fail(&e))?;
	match params.depth {
		// PNG's grey 1-bit is 0 for black, and the raster's set bit is black.
		1 => {
			let flipped: Vec<u8> = raster.data().iter().map(|b| !b).collect();
			writer.write_image_data(&flipped)
		}
		// PNG samples are big-endian; the raster's are little-endian.
		16 => {
			let mut swapped = raster.data().to_vec();
			swapped
				.as_chunks_mut::<2>()
				.0
				.iter_mut()
				.for_each(|p| p.swap(0, 1));
			writer.write_image_data(&swapped)
		}
		_ => writer.write_image_data(raster.data()),
	}
	.map_err(|e| fail(&e))?;
	writer.finish().map_err(|e| fail(&e))?;
	Ok(out)
}
