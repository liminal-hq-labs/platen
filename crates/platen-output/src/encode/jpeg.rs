// JPEG through `image`'s built-in encoder (PLT-30), with the resolution and software in an Exif block.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use image::codecs::jpeg::{JpegEncoder, PixelDensity};
use image::{ExtendedColorType, ImageEncoder};
use platen_core::Raster;

use super::{dpi_u16, encode_error, expand_1bit, is_rgb};
use crate::clock::LocalDateTime;
use crate::error::OutputError;
use crate::format::{Format, Metadata};

pub(crate) fn encode(
	raster: &Raster,
	quality: u8,
	meta: &Metadata,
) -> Result<Vec<u8>, OutputError> {
	let params = raster.params();
	let quality = quality.clamp(1, 100);
	let expanded;
	let (data, colour): (&[u8], ExtendedColorType) = if params.depth == 1 {
		expanded = expand_1bit(raster);
		(&expanded, ExtendedColorType::L8)
	} else if is_rgb(raster) {
		(raster.data(), ExtendedColorType::Rgb8)
	} else {
		(raster.data(), ExtendedColorType::L8)
	};
	let mut out = Vec::new();
	let mut encoder = JpegEncoder::new_with_quality(&mut out, quality);
	// JFIF carries the resolution for every reader; Exif repeats it with the software tag below.
	encoder.set_pixel_density(PixelDensity::dpi(dpi_u16(params.dpi)));
	if let Some(icc) = &meta.icc_profile {
		encoder
			.set_icc_profile(icc.clone())
			.map_err(|e| encode_error(Format::Jpeg, e.to_string()))?;
	}
	encoder
		.write_image(data, raster.width(), raster.height(), colour)
		.map_err(|e| encode_error(Format::Jpeg, e.to_string()))?;
	Ok(insert_exif(
		out,
		&exif(params.dpi, &meta.software, meta.created),
	))
}

/// A little-endian Exif block (the TIFF structure inside an APP1 segment): resolution, its unit, the software and the date.
fn exif(dpi: u32, software: &str, created: Option<LocalDateTime>) -> Vec<u8> {
	const ASCII: u16 = 2;
	const SHORT: u16 = 3;
	const RATIONAL: u16 = 5;
	struct Entry {
		tag: u16,
		kind: u16,
		count: u32,
		/// The value if it fits in four bytes, else the bytes that go after the table.
		data: Vec<u8>,
	}
	let ascii = |s: &str| {
		let mut v = s.as_bytes().to_vec();
		v.push(0);
		v
	};
	let rational = |n: u32, d: u32| [n.to_le_bytes(), d.to_le_bytes()].concat();
	let mut entries = vec![
		Entry {
			tag: 0x011A,
			kind: RATIONAL,
			count: 1,
			data: rational(dpi, 1),
		},
		Entry {
			tag: 0x011B,
			kind: RATIONAL,
			count: 1,
			data: rational(dpi, 1),
		},
		Entry {
			tag: 0x0128,
			kind: SHORT,
			count: 1,
			data: 2u16.to_le_bytes().to_vec(),
		},
	];
	let software = ascii(software);
	entries.push(Entry {
		tag: 0x0131,
		kind: ASCII,
		count: software.len() as u32,
		data: software,
	});
	if let Some(t) = created {
		let date = ascii(&t.tiff_string());
		entries.push(Entry {
			tag: 0x0132,
			kind: ASCII,
			count: date.len() as u32,
			data: date,
		});
	}
	entries.sort_by_key(|e| e.tag);

	let table_len = 2 + entries.len() * 12 + 4;
	let mut tiff = vec![b'I', b'I', 42, 0, 8, 0, 0, 0];
	tiff.extend_from_slice(&(entries.len() as u16).to_le_bytes());
	let mut overflow = Vec::new();
	let overflow_start = 8 + table_len;
	for e in &entries {
		tiff.extend_from_slice(&e.tag.to_le_bytes());
		tiff.extend_from_slice(&e.kind.to_le_bytes());
		tiff.extend_from_slice(&e.count.to_le_bytes());
		if e.data.len() <= 4 {
			let mut field = e.data.clone();
			field.resize(4, 0);
			tiff.extend_from_slice(&field);
		} else {
			tiff.extend_from_slice(&((overflow_start + overflow.len()) as u32).to_le_bytes());
			overflow.extend_from_slice(&e.data);
			if overflow.len() % 2 == 1 {
				overflow.push(0);
			}
		}
	}
	tiff.extend_from_slice(&0u32.to_le_bytes());
	tiff.extend_from_slice(&overflow);
	[b"Exif\0\0".as_slice(), &tiff].concat()
}

/// Puts an APP1 segment after the JFIF header, which `image` writes first (the file starts `FFD8 FFE0`).
fn insert_exif(jpeg: Vec<u8>, payload: &[u8]) -> Vec<u8> {
	debug_assert!(jpeg.starts_with(&[0xFF, 0xD8]));
	let mut at = 2;
	if jpeg[2..].starts_with(&[0xFF, 0xE0]) {
		let len = usize::from(u16::from_be_bytes([jpeg[4], jpeg[5]]));
		at = 4 + len;
	}
	let len = (payload.len() + 2) as u16;
	let mut out = Vec::with_capacity(jpeg.len() + payload.len() + 4);
	out.extend_from_slice(&jpeg[..at]);
	out.extend_from_slice(&[0xFF, 0xE1]);
	out.extend_from_slice(&len.to_be_bytes());
	out.extend_from_slice(payload);
	out.extend_from_slice(&jpeg[at..]);
	out
}
