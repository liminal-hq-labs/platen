// TIFF: 8 and 16 bits with the `tiff` crate; 1 bit written by hand because that crate has no 1-bit colour type.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::io::Cursor;

use platen_core::Raster;
use tiff::encoder::colortype::{Gray8, Gray16, RGB8, RGB16};
use tiff::encoder::compression::DeflateLevel;
use tiff::encoder::{Compression, Predictor, Rational, TiffEncoder};
use tiff::tags::{ResolutionUnit, Tag};

use super::{encode_error, is_rgb};
use crate::error::OutputError;
use crate::format::{Format, Metadata, TiffCompression};

pub(crate) fn encode(
	raster: &Raster,
	compression: TiffCompression,
	meta: &Metadata,
) -> Result<Vec<u8>, OutputError> {
	if raster.params().depth == 1 {
		return Ok(one_bit(raster, compression, meta));
	}
	let fail = |e: tiff::TiffError| encode_error(Format::Tiff, e.to_string());
	let (compression_setting, predictor) = match compression {
		TiffCompression::None => (Compression::Uncompressed, Predictor::None),
		TiffCompression::Lzw => (Compression::Lzw, Predictor::Horizontal),
		TiffCompression::Deflate => (
			Compression::Deflate(DeflateLevel::Balanced),
			Predictor::Horizontal,
		),
		TiffCompression::PackBits => (Compression::Packbits, Predictor::None),
	};
	let params = raster.params();
	let mut cursor = Cursor::new(Vec::new());
	let mut encoder = TiffEncoder::new(&mut cursor)
		.map_err(fail)?
		.with_compression(compression_setting)
		.with_predictor(predictor);
	let (w, h) = (raster.width(), raster.height());
	let rational = Rational {
		n: params.dpi,
		d: 1,
	};

	macro_rules! write {
		($colour:ty, $data:expr) => {{
			let mut image = encoder.new_image::<$colour>(w, h).map_err(fail)?;
			image.resolution(ResolutionUnit::Inch, rational);
			image
				.encoder()
				.write_tag(Tag::Software, meta.software.as_str())
				.map_err(fail)?;
			if let Some(t) = meta.created {
				image
					.encoder()
					.write_tag(Tag::DateTime, t.tiff_string().as_str())
					.map_err(fail)?;
			}
			if let Some(icc) = &meta.icc_profile {
				image
					.encoder()
					.write_tag(Tag::Unknown(ICC_TAG), icc.as_slice())
					.map_err(fail)?;
			}
			image.write_data($data).map_err(fail)?;
		}};
	}

	match (params.depth, is_rgb(raster)) {
		(8, true) => write!(RGB8, raster.data()),
		(8, false) => write!(Gray8, raster.data()),
		(_, rgb) => {
			// 16-bit samples are little-endian bytes in the raster and native numbers for the encoder, which writes the file's
			// byte order itself.
			let samples: Vec<u16> = raster
				.data()
				.as_chunks::<2>()
				.0
				.iter()
				.map(|p| u16::from_le_bytes(*p))
				.collect();
			if rgb {
				write!(RGB16, &samples);
			} else {
				write!(Gray16, &samples);
			}
		}
	}
	Ok(cursor.into_inner())
}

/// The TIFF tag for an embedded ICC profile.
const ICC_TAG: u16 = 34675;

/// A 1-bit page as a baseline bilevel TIFF: `WhiteIsZero`, so the raster's set bit (black) is the file's 1, and the rows are
/// stored as they are. Strips of about 64 KiB; PackBits packs each row on its own, as the specification asks.
fn one_bit(raster: &Raster, compression: TiffCompression, meta: &Metadata) -> Vec<u8> {
	const ASCII: u16 = 2;
	const SHORT: u16 = 3;
	const LONG: u16 = 4;
	const RATIONAL: u16 = 5;
	const UNDEFINED: u16 = 7;

	let params = raster.params();
	let stride = params.bytes_per_row();
	let height = raster.height() as usize;
	let rows_per_strip = (65_536 / stride).clamp(1, height);
	let code: u16 = match compression {
		TiffCompression::None => 1,
		TiffCompression::Lzw => 5,
		TiffCompression::Deflate => 8,
		TiffCompression::PackBits => 32773,
	};
	let strips: Vec<Vec<u8>> = raster
		.data()
		.chunks(stride * rows_per_strip)
		.map(|strip| match compression {
			TiffCompression::None => strip.to_vec(),
			TiffCompression::PackBits => strip.chunks(stride).flat_map(packbits).collect(),
			TiffCompression::Lzw => lzw(strip),
			TiffCompression::Deflate => miniz_oxide::deflate::compress_to_vec_zlib(strip, 6),
		})
		.collect();

	struct Entry {
		tag: u16,
		kind: u16,
		count: u32,
		data: Vec<u8>,
	}
	let short = |v: u16| v.to_le_bytes().to_vec();
	let long = |v: u32| v.to_le_bytes().to_vec();
	let ascii = |s: &str| {
		let mut v = s.as_bytes().to_vec();
		v.push(0);
		v
	};
	let rational = [params.dpi.to_le_bytes(), 1u32.to_le_bytes()].concat();

	// Strips come right after the 8-byte header, each padded to an even offset.
	let mut body = Vec::new();
	let mut offsets = Vec::new();
	let mut counts = Vec::new();
	for strip in &strips {
		offsets.push(8 + body.len() as u32);
		counts.push(strip.len() as u32);
		body.extend_from_slice(strip);
		if body.len() % 2 == 1 {
			body.push(0);
		}
	}
	let longs = |values: &[u32]| {
		values
			.iter()
			.flat_map(|v| v.to_le_bytes())
			.collect::<Vec<u8>>()
	};

	let mut entries = vec![
		Entry {
			tag: 256,
			kind: LONG,
			count: 1,
			data: long(params.width),
		},
		Entry {
			tag: 257,
			kind: LONG,
			count: 1,
			data: long(raster.height()),
		},
		Entry {
			tag: 258,
			kind: SHORT,
			count: 1,
			data: short(1),
		},
		Entry {
			tag: 259,
			kind: SHORT,
			count: 1,
			data: short(code),
		},
		// 0 is WhiteIsZero: a stored 1 is black.
		Entry {
			tag: 262,
			kind: SHORT,
			count: 1,
			data: short(0),
		},
		Entry {
			tag: 273,
			kind: LONG,
			count: offsets.len() as u32,
			data: longs(&offsets),
		},
		Entry {
			tag: 277,
			kind: SHORT,
			count: 1,
			data: short(1),
		},
		Entry {
			tag: 278,
			kind: LONG,
			count: 1,
			data: long(rows_per_strip as u32),
		},
		Entry {
			tag: 279,
			kind: LONG,
			count: counts.len() as u32,
			data: longs(&counts),
		},
		Entry {
			tag: 282,
			kind: RATIONAL,
			count: 1,
			data: rational.clone(),
		},
		Entry {
			tag: 283,
			kind: RATIONAL,
			count: 1,
			data: rational,
		},
		// 2 is inches.
		Entry {
			tag: 296,
			kind: SHORT,
			count: 1,
			data: short(2),
		},
	];
	let software = ascii(&meta.software);
	entries.push(Entry {
		tag: 305,
		kind: ASCII,
		count: software.len() as u32,
		data: software,
	});
	if let Some(t) = meta.created {
		let date = ascii(&t.tiff_string());
		entries.push(Entry {
			tag: 306,
			kind: ASCII,
			count: date.len() as u32,
			data: date,
		});
	}
	if let Some(icc) = &meta.icc_profile {
		entries.push(Entry {
			tag: ICC_TAG,
			kind: UNDEFINED,
			count: icc.len() as u32,
			data: icc.clone(),
		});
	}
	entries.sort_by_key(|e| e.tag);

	let ifd_at = 8 + body.len();
	let table_len = 2 + entries.len() * 12 + 4;
	let overflow_start = ifd_at + table_len;
	let mut table = Vec::with_capacity(table_len);
	let mut overflow = Vec::new();
	table.extend_from_slice(&(entries.len() as u16).to_le_bytes());
	for e in &entries {
		table.extend_from_slice(&e.tag.to_le_bytes());
		table.extend_from_slice(&e.kind.to_le_bytes());
		table.extend_from_slice(&e.count.to_le_bytes());
		if e.data.len() <= 4 {
			let mut field = e.data.clone();
			field.resize(4, 0);
			table.extend_from_slice(&field);
		} else {
			table.extend_from_slice(&((overflow_start + overflow.len()) as u32).to_le_bytes());
			overflow.extend_from_slice(&e.data);
			if overflow.len() % 2 == 1 {
				overflow.push(0);
			}
		}
	}
	table.extend_from_slice(&0u32.to_le_bytes());

	let mut out = Vec::with_capacity(ifd_at + table_len + overflow.len());
	out.extend_from_slice(&[b'I', b'I', 42, 0]);
	out.extend_from_slice(&(ifd_at as u32).to_le_bytes());
	out.extend_from_slice(&body);
	out.extend_from_slice(&table);
	out.extend_from_slice(&overflow);
	out
}

/// One row of PackBits: runs of three or more equal bytes as a run, the rest as literals.
pub(crate) fn packbits(row: &[u8]) -> Vec<u8> {
	let mut out = Vec::with_capacity(row.len() + row.len() / 128 + 1);
	let mut i = 0;
	let mut literal_start = 0;
	let flush = |out: &mut Vec<u8>, from: usize, to: usize| {
		for chunk in row[from..to].chunks(128) {
			out.push((chunk.len() - 1) as u8);
			out.extend_from_slice(chunk);
		}
	};
	while i < row.len() {
		let mut run = 1;
		while i + run < row.len() && row[i + run] == row[i] && run < 128 {
			run += 1;
		}
		if run >= 3 {
			flush(&mut out, literal_start, i);
			out.push((257 - run) as u8);
			out.push(row[i]);
			i += run;
			literal_start = i;
		} else {
			i += run;
		}
	}
	flush(&mut out, literal_start, row.len());
	out
}

/// TIFF's LZW: most significant bit first, with the "early change" code width switch.
pub(crate) fn lzw(strip: &[u8]) -> Vec<u8> {
	weezl::encode::Encoder::with_tiff_size_switch(weezl::BitOrder::Msb, 8)
		.encode(strip)
		.expect("LZW encoding of a byte slice does not fail")
}

#[cfg(test)]
mod tests {
	use super::*;

	fn unpack(mut data: &[u8]) -> Vec<u8> {
		let mut out = Vec::new();
		while let Some((&n, rest)) = data.split_first() {
			let n = n as i8;
			if n >= 0 {
				let len = n as usize + 1;
				out.extend_from_slice(&rest[..len]);
				data = &rest[len..];
			} else if n != -128 {
				out.extend(std::iter::repeat_n(rest[0], (1 - i16::from(n)) as usize));
				data = &rest[1..];
			} else {
				data = rest;
			}
		}
		out
	}

	#[test]
	fn packbits_round_trips() {
		let rows: [&[u8]; 6] = [
			&[],
			&[7],
			&[1, 2, 3, 4],
			&[0; 300],
			&[1, 1, 2, 2, 2, 3, 3, 3, 3, 4],
			&[5, 5, 9, 9, 9, 9, 9, 9, 1, 2, 2, 7],
		];
		for row in rows {
			assert_eq!(unpack(&packbits(row)), row, "{row:?}");
		}
		let mixed: Vec<u8> = (0..1000u32).map(|i| (i / 7 % 5) as u8).collect();
		assert_eq!(unpack(&packbits(&mixed)), mixed);
	}
}
