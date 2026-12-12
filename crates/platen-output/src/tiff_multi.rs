// Multi-page TIFF: a chain of IFDs, each page with its own size, resolution, depth and compression.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The TIFF half of the multi-page writer.
//!
//! Every page is written by hand (the `tiff` crate's encoder writes a whole file in order and cannot reorder). A page's strips
//! (about 64 KiB of rows, compressed on their own) go to the spill as they are made; the IFDs are built at finish, when the
//! order, the turns and the offsets are known. The layout is `header, [strips, IFD] per page`, with each IFD pointing to the
//! next, so one forward pass writes the file and no seeking is needed.
//!
//! Classic TIFF offsets are 32 bits, so a file over 4 GiB is refused with a message that says so (PLT-134); use PDF, or split
//! the job.
//!
//! Tags: baseline plus `NewSubfileType` (page of a multi-page image) and `PageNumber` when there is more than one page,
//! `Orientation` for a turn, `Predictor` (horizontal differencing) with LZW and Deflate at 8 and 16 bits.

use std::io::Write;
use std::path::Path;

use platen_core::{ColourSpace, Raster};

use crate::encode::tiff::{lzw, packbits};
use crate::error::OutputError;
use crate::format::{Format, Metadata, TiffCompression};
use crate::fsys::map_io;
use crate::multipage::{CountingWriter, PageId, PageInfo, PagePlan, Rotation, Spill, spill_error};

const ICC_TAG: u16 = 34675;
const ASCII: u16 = 2;
const SHORT: u16 = 3;
const LONG: u16 = 4;
const RATIONAL: u16 = 5;
const UNDEFINED: u16 = 7;
/// Rows of a strip total about this many bytes.
const STRIP_BYTES: usize = 65_536;

/// One page in the spill.
#[derive(Clone, Debug)]
pub(crate) struct TiffPage {
	width: u32,
	height: u32,
	dpi: u32,
	samples: u16,
	depth: u8,
	code: u16,
	predictor: bool,
	rows_per_strip: u32,
	/// Offset and length of each compressed strip in the spill.
	strips: Vec<(u64, u32)>,
}

impl TiffPage {
	pub(crate) fn info(&self, id: PageId) -> PageInfo {
		PageInfo {
			id,
			width: self.width,
			height: self.height,
			dpi: self.dpi,
			encoded_bytes: self.strips.iter().map(|s| u64::from(s.1)).sum(),
		}
	}
}

/// Horizontal differencing, in place, on one row (TIFF predictor 2). 16-bit samples are little-endian, as the file is.
fn predict(row: &mut [u8], samples: usize, depth: u8) {
	if depth == 8 {
		for i in (samples..row.len()).rev() {
			row[i] = row[i].wrapping_sub(row[i - samples]);
		}
	} else {
		let count = row.len() / 2;
		for i in (samples..count).rev() {
			let a = u16::from_le_bytes([row[2 * i], row[2 * i + 1]]);
			let b = u16::from_le_bytes([row[2 * (i - samples)], row[2 * (i - samples) + 1]]);
			row[2 * i..2 * i + 2].copy_from_slice(&a.wrapping_sub(b).to_le_bytes());
		}
	}
}

/// Encodes one page, strip by strip, into the spill.
pub(crate) fn add_page(
	spill: &mut dyn Spill,
	raster: &Raster,
	compression: TiffCompression,
) -> Result<TiffPage, OutputError> {
	let params = raster.params();
	let stride = params.bytes_per_row();
	let samples = if params.depth == 1 {
		1
	} else {
		params.space.channels()
	};
	let height = raster.height() as usize;
	let rows_per_strip = (STRIP_BYTES / stride).clamp(1, height);
	let predictor =
		params.depth > 1 && matches!(compression, TiffCompression::Lzw | TiffCompression::Deflate);
	let code = match compression {
		TiffCompression::None => 1,
		TiffCompression::Lzw => 5,
		TiffCompression::Deflate => 8,
		TiffCompression::PackBits => 32773,
	};
	let mut strips = Vec::with_capacity(height.div_ceil(rows_per_strip));
	for raw in raster.data().chunks(stride * rows_per_strip) {
		let mut owned;
		let strip: &[u8] = if predictor {
			owned = raw.to_vec();
			for row in owned.chunks_mut(stride) {
				predict(row, samples, params.depth);
			}
			&owned
		} else {
			raw
		};
		let packed;
		let bytes: &[u8] = match compression {
			TiffCompression::None => strip,
			TiffCompression::PackBits => {
				packed = strip.chunks(stride).flat_map(packbits).collect::<Vec<u8>>();
				&packed
			}
			TiffCompression::Lzw => {
				packed = lzw(strip);
				&packed
			}
			TiffCompression::Deflate => {
				packed = miniz_oxide::deflate::compress_to_vec_zlib(strip, 6);
				&packed
			}
		};
		let len = u32::try_from(bytes.len()).map_err(|_| OutputError::Encode {
			format: Format::Tiff,
			detail: "a strip is over 4 GiB".to_owned(),
		})?;
		let offset = spill.append(bytes).map_err(|e| spill_error(spill, &e))?;
		strips.push((offset, len));
	}
	Ok(TiffPage {
		width: raster.width(),
		height: raster.height(),
		dpi: params.dpi,
		samples: samples as u16,
		depth: params.depth,
		code,
		predictor,
		rows_per_strip: rows_per_strip as u32,
		strips,
	})
}

/// A size to check free space against (close to exact: strips plus the IFDs).
pub(crate) fn estimate(pages: &[TiffPage], plan: &PagePlan) -> u64 {
	plan.items()
		.iter()
		.map(|(id, _)| {
			let p = &pages[id.0 as usize];
			p.strips.iter().map(|s| u64::from(s.1) + 1).sum::<u64>()
				+ 400 + 4 * p.strips.len() as u64 * 2
		})
		.sum::<u64>()
		+ 8
}

struct Entry {
	tag: u16,
	kind: u16,
	count: u32,
	data: Vec<u8>,
}

fn short(v: u16) -> Vec<u8> {
	v.to_le_bytes().to_vec()
}

fn long(v: u32) -> Vec<u8> {
	v.to_le_bytes().to_vec()
}

fn longs(values: &[u32]) -> Vec<u8> {
	values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn ascii(s: &str) -> Vec<u8> {
	let mut v = s.as_bytes().to_vec();
	v.push(0);
	v
}

/// Where a page's pieces go in the file.
struct Placed {
	strip_offsets: Vec<u32>,
	ifd_at: u32,
	ifd_len: u32,
}

/// The IFD of a page (the table, then the values that do not fit in four bytes), given where everything lands.
#[allow(clippy::too_many_arguments)]
fn build_ifd(
	page: &TiffPage,
	placed: &Placed,
	next: u32,
	number: u16,
	total: u16,
	rotation: Rotation,
	meta: &Metadata,
	space: ColourSpace,
) -> Vec<u8> {
	let counts: Vec<u32> = page.strips.iter().map(|s| s.1).collect();
	let rational = [page.dpi.to_le_bytes(), 1u32.to_le_bytes()].concat();
	let photometric = if page.depth == 1 {
		// WhiteIsZero: a stored 1 is black, as the raster's set bit is (PLT-105).
		0
	} else if space == ColourSpace::Rgb {
		2
	} else {
		1
	};
	let mut entries = vec![
		Entry {
			tag: 256,
			kind: LONG,
			count: 1,
			data: long(page.width),
		},
		Entry {
			tag: 257,
			kind: LONG,
			count: 1,
			data: long(page.height),
		},
		Entry {
			tag: 258,
			kind: SHORT,
			count: u32::from(page.samples),
			data: (0..page.samples)
				.flat_map(|_| u16::from(page.depth).to_le_bytes())
				.collect(),
		},
		Entry {
			tag: 259,
			kind: SHORT,
			count: 1,
			data: short(page.code),
		},
		Entry {
			tag: 262,
			kind: SHORT,
			count: 1,
			data: short(photometric),
		},
		Entry {
			tag: 273,
			kind: LONG,
			count: placed.strip_offsets.len() as u32,
			data: longs(&placed.strip_offsets),
		},
		Entry {
			tag: 277,
			kind: SHORT,
			count: 1,
			data: short(page.samples),
		},
		Entry {
			tag: 278,
			kind: LONG,
			count: 1,
			data: long(page.rows_per_strip),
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
		Entry {
			tag: 284,
			kind: SHORT,
			count: 1,
			data: short(1),
		},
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
	if page.predictor {
		entries.push(Entry {
			tag: 317,
			kind: SHORT,
			count: 1,
			data: short(2),
		});
	}
	if total > 1 {
		// Bit 1: one page of a multi-page image.
		entries.push(Entry {
			tag: 254,
			kind: LONG,
			count: 1,
			data: long(2),
		});
		let mut both = number.to_le_bytes().to_vec();
		both.extend_from_slice(&total.to_le_bytes());
		entries.push(Entry {
			tag: 297,
			kind: SHORT,
			count: 2,
			data: both,
		});
	}
	// Orientation says how the stored rows are to be turned for display: 6 is a quarter turn clockwise, 3 a half, 8 three.
	let orientation = match rotation {
		Rotation::None => None,
		Rotation::Cw90 => Some(6),
		Rotation::Cw180 => Some(3),
		Rotation::Cw270 => Some(8),
	};
	if let Some(o) = orientation {
		entries.push(Entry {
			tag: 274,
			kind: SHORT,
			count: 1,
			data: short(o),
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

	let table_len = 2 + entries.len() * 12 + 4;
	let overflow_start = placed.ifd_at as usize + table_len;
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
	table.extend_from_slice(&next.to_le_bytes());
	table.extend_from_slice(&overflow);
	table
}

/// Streams the file: header, then each page's strips and IFD in the plan's order.
pub(crate) fn write(
	pages: &[TiffPage],
	plan: &PagePlan,
	meta: &Metadata,
	spill: &mut dyn Spill,
	out: &mut dyn Write,
	dir: &Path,
) -> Result<(), OutputError> {
	let io = |e: std::io::Error| map_io(dir, &e);
	let too_big = || {
		OutputError::Encode {
		format: Format::Tiff,
		detail: "the file would be over 4 GiB, which classic TIFF cannot address; use PDF or split the job".to_owned(),
	}
	};
	let total = u16::try_from(plan.len()).map_err(|_| OutputError::Encode {
		format: Format::Tiff,
		detail: "more than 65535 pages".to_owned(),
	})?;
	// Pass one: where everything lands. The IFD's length does not depend on the offsets in it.
	let mut placed = Vec::with_capacity(plan.len());
	let mut pos: u64 = 8;
	for (id, rotation) in plan.items() {
		let page = &pages[id.0 as usize];
		let mut strip_offsets = Vec::with_capacity(page.strips.len());
		for (_, len) in &page.strips {
			strip_offsets.push(u32::try_from(pos).map_err(|_| too_big())?);
			pos += u64::from(*len) + u64::from(len % 2);
		}
		let ifd_at = u32::try_from(pos).map_err(|_| too_big())?;
		let probe = Placed {
			strip_offsets,
			ifd_at,
			ifd_len: 0,
		};
		let ifd_len =
			build_ifd(page, &probe, 0, 1, total, *rotation, meta, space_of(page)).len() as u64;
		pos += ifd_len;
		u32::try_from(pos).map_err(|_| too_big())?;
		placed.push(Placed {
			ifd_len: ifd_len as u32,
			..probe
		});
	}

	let mut w = CountingWriter::new(out);
	w.write_all(&[b'I', b'I', 42, 0]).map_err(io)?;
	w.write_all(&placed[0].ifd_at.to_le_bytes()).map_err(io)?;
	for (k, (id, rotation)) in plan.items().iter().enumerate() {
		let page = &pages[id.0 as usize];
		for (offset, len) in &page.strips {
			spill
				.copy_to(*offset, u64::from(*len), &mut w)
				.map_err(|e| spill_error(spill, &e))?;
			if len % 2 == 1 {
				w.write_all(&[0]).map_err(io)?;
			}
		}
		let next = placed.get(k + 1).map_or(0, |p| p.ifd_at);
		let ifd = build_ifd(
			page,
			&placed[k],
			next,
			k as u16,
			total,
			*rotation,
			meta,
			space_of(page),
		);
		debug_assert_eq!(ifd.len() as u32, placed[k].ifd_len);
		w.write_all(&ifd).map_err(io)?;
	}
	Ok(())
}

/// The colour space a page was made in (a 1-bit page is grey whatever it was called).
fn space_of(page: &TiffPage) -> ColourSpace {
	if page.samples == 3 {
		ColourSpace::Rgb
	} else {
		ColourSpace::Grey
	}
}
