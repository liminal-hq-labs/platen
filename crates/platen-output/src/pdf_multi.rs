// Multi-page PDF: each page is its own picture at its own size, written in one pass from the spill.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The PDF half of the multi-page writer.
//!
//! Each page holds one image and nothing else: the media box is pixels over the page's own dpi (PLT-107), the image is the
//! JPEG the `.jpg` encoder makes (embedded untouched) or lossless Flate, per page. The file is written by hand, object by
//! object, because `pdf-writer` builds the whole document in memory and a job must not.
//!
//! # Extension point for the searchable PDF (WP-PLT-19)
//!
//! A page may carry a [`PdfOverlay`]: content-stream operators drawn after the picture, inside their own `q … Q`. Platen's
//! one font resource, `/PlatenText` (Helvetica, WinAnsi, a base-14 font so nothing is embedded), is in the page's resources
//! whenever any page has an overlay. The OCR code writes `BT /PlatenText 10 Tf 3 Tr … Tj ET` (render mode 3 is invisible)
//! with positions in points from the page's own origin (bottom left, before `/Rotate`). Swapping in an embedded font later is
//! a change to [`write`] only.

use std::io::Write;
use std::path::Path;

use platen_core::Raster;

use crate::clock::LocalDateTime;
use crate::encode::jpeg;
use crate::error::OutputError;
use crate::format::{Metadata, PdfImage};
use crate::fsys::map_io;
use crate::multipage::{CountingWriter, PageId, PageInfo, PagePlan, Rotation, Spill, spill_error};

/// Content-stream operators for one page, appended after its picture. See the module notes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PdfOverlay {
	/// Raw operators, for example `BT /PlatenText 10 Tf 3 Tr 1 0 0 1 72 700 Tm (word) Tj ET`.
	pub content: Vec<u8>,
}

/// How the picture's bytes are filtered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Filter {
	Dct,
	Flate,
}

/// One page in the spill: what the PDF needs to write it, and where its picture is.
#[derive(Clone, Debug)]
pub(crate) struct PdfPage {
	width: u32,
	height: u32,
	dpi: u32,
	filter: Filter,
	rgb: bool,
	bits: u8,
	/// A 1-bit raster's set bit is black and PDF's `DeviceGray` 1 is white: `/Decode [1 0]` swaps them.
	invert: bool,
	offset: u64,
	len: u64,
	overlay: Option<Vec<u8>>,
}

impl PdfPage {
	pub(crate) fn info(&self, id: PageId) -> PageInfo {
		PageInfo {
			id,
			width: self.width,
			height: self.height,
			dpi: self.dpi,
			encoded_bytes: self.len,
		}
	}

	fn size_pt(&self) -> (f64, f64) {
		let dpi = f64::from(self.dpi.max(1));
		(
			f64::from(self.width) * 72.0 / dpi,
			f64::from(self.height) * 72.0 / dpi,
		)
	}
}

/// Encodes one page into the spill and returns its record.
pub(crate) fn add_page(
	spill: &mut dyn Spill,
	raster: &Raster,
	image: PdfImage,
	quality: u8,
	meta: &Metadata,
	overlay: Option<&PdfOverlay>,
) -> Result<PdfPage, OutputError> {
	let params = raster.params();
	let use_jpeg = match image {
		PdfImage::Jpeg => true,
		PdfImage::Lossless => false,
		PdfImage::Automatic => params.depth != 1,
	};
	let bytes = if use_jpeg {
		jpeg::encode(raster, quality, meta)?
	} else {
		miniz_oxide::deflate::compress_to_vec_zlib(raster.data(), 6)
	};
	let offset = spill.append(&bytes).map_err(|e| spill_error(spill, &e))?;
	Ok(PdfPage {
		width: raster.width(),
		height: raster.height(),
		dpi: params.dpi,
		filter: if use_jpeg { Filter::Dct } else { Filter::Flate },
		rgb: params.space == platen_core::ColourSpace::Rgb && params.depth != 1,
		bits: if use_jpeg { 8 } else { params.depth },
		invert: !use_jpeg && params.depth == 1,
		offset,
		len: bytes.len() as u64,
		overlay: overlay.map(|o| o.content.clone()),
	})
}

/// A size to check free space against: the pictures plus a generous allowance a page for dictionaries.
pub(crate) fn estimate(pages: &[PdfPage], plan: &PagePlan) -> u64 {
	plan.items()
		.iter()
		.map(|(id, _)| {
			let p = &pages[id.0 as usize];
			p.len + 1024 + p.overlay.as_ref().map_or(0, |o| o.len() as u64)
		})
		.sum::<u64>()
		+ 4096
}

/// A number for a PDF: up to three decimals, no trailing zeros.
fn num(v: f64) -> String {
	let s = format!("{v:.3}");
	let s = s.trim_end_matches('0').trim_end_matches('.');
	if s.is_empty() || s == "-0" {
		"0".to_owned()
	} else {
		s.to_owned()
	}
}

/// A PDF text string: a literal in printable ASCII, else UTF-16BE with a byte order mark in hex.
fn text_string(s: &str) -> String {
	if s.bytes().all(|b| (0x20..0x7f).contains(&b)) {
		let mut out = String::from("(");
		for c in s.chars() {
			if matches!(c, '(' | ')' | '\\') {
				out.push('\\');
			}
			out.push(c);
		}
		out.push(')');
		out
	} else {
		let mut out = String::from("<FEFF");
		for unit in s.encode_utf16() {
			out.push_str(&format!("{unit:04X}"));
		}
		out.push('>');
		out
	}
}

fn date_string(t: LocalDateTime) -> String {
	let mut s = format!(
		"(D:{:04}{:02}{:02}{:02}{:02}{:02}",
		t.year.clamp(0, 9999),
		t.month,
		t.day,
		t.hour,
		t.minute,
		t.second
	);
	match t.utc_offset_minutes {
		Some(0) => s.push('Z'),
		Some(m) => {
			let sign = if m < 0 { '-' } else { '+' };
			s.push_str(&format!("{sign}{:02}'{:02}'", m.abs() / 60, m.abs() % 60));
		}
		None => {}
	}
	s.push(')');
	s
}

/// Streams the file: header, catalogue, page tree, info, then each page's three objects with its picture copied from the
/// spill, the cross-reference table and the trailer.
pub(crate) fn write(
	pages: &[PdfPage],
	plan: &PagePlan,
	meta: &Metadata,
	spill: &mut dyn Spill,
	out: &mut dyn Write,
	dir: &Path,
) -> Result<(), OutputError> {
	let io = |e: std::io::Error| map_io(dir, &e);
	let mut w = CountingWriter::new(out);
	let n = plan.len();
	let has_font = plan
		.items()
		.iter()
		.any(|(id, _)| pages[id.0 as usize].overlay.is_some());
	// Objects: 1 catalogue, 2 page tree, 3 info, 4 font (when used), then three a page: page, content, image.
	let first_page_obj: u32 = if has_font { 5 } else { 4 };
	let total_objs = first_page_obj - 1 + 3 * n as u32;
	let mut offsets: Vec<u64> = Vec::with_capacity(total_objs as usize);

	w.write_all(b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n").map_err(io)?;

	offsets.push(w.written);
	w.write_all(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n")
		.map_err(io)?;

	offsets.push(w.written);
	let kids: String = (0..n as u32)
		.map(|k| format!("{} 0 R", first_page_obj + 3 * k))
		.collect::<Vec<_>>()
		.join(" ");
	write!(
		w,
		"2 0 obj\n<< /Type /Pages /Kids [{kids}] /Count {n} >>\nendobj\n"
	)
	.map_err(io)?;

	offsets.push(w.written);
	let mut info = format!(
		"3 0 obj\n<< /Producer {} /Creator {}",
		text_string(&meta.software),
		text_string(&meta.software)
	);
	if let Some(t) = meta.created {
		info.push_str(&format!(" /CreationDate {}", date_string(t)));
	}
	info.push_str(" >>\nendobj\n");
	w.write_all(info.as_bytes()).map_err(io)?;

	if has_font {
		offsets.push(w.written);
		w.write_all(
			b"4 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>\nendobj\n",
		)
		.map_err(io)?;
	}

	for (k, (id, rotation)) in plan.items().iter().enumerate() {
		let page = &pages[id.0 as usize];
		let obj = first_page_obj + 3 * k as u32;
		let (wpt, hpt) = page.size_pt();
		let (w_s, h_s) = (num(wpt), num(hpt));

		offsets.push(w.written);
		let rotate = match rotation {
			Rotation::None => String::new(),
			r => format!(" /Rotate {}", r.degrees()),
		};
		let font = if page.overlay.is_some() {
			" /Font << /PlatenText 4 0 R >>"
		} else {
			""
		};
		write!(
			w,
			"{obj} 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w_s} {h_s}] /Contents {} 0 R \
			 /Resources << /XObject << /Im0 {} 0 R >>{font} >>{rotate} >>\nendobj\n",
			obj + 1,
			obj + 2
		)
		.map_err(io)?;

		offsets.push(w.written);
		let mut content = format!("q\n{w_s} 0 0 {h_s} 0 0 cm\n/Im0 Do\nQ\n").into_bytes();
		if let Some(extra) = &page.overlay {
			content.extend_from_slice(b"q\n");
			content.extend_from_slice(extra);
			content.extend_from_slice(b"\nQ\n");
		}
		write!(
			w,
			"{} 0 obj\n<< /Length {} >>\nstream\n",
			obj + 1,
			content.len()
		)
		.map_err(io)?;
		w.write_all(&content).map_err(io)?;
		w.write_all(b"endstream\nendobj\n").map_err(io)?;

		offsets.push(w.written);
		let space = if page.rgb {
			"/DeviceRGB"
		} else {
			"/DeviceGray"
		};
		let filter = match page.filter {
			Filter::Dct => "/DCTDecode",
			Filter::Flate => "/FlateDecode",
		};
		let decode = if page.invert { " /Decode [1 0]" } else { "" };
		write!(
			w,
			"{} 0 obj\n<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace {space} \
			 /BitsPerComponent {} /Filter {filter}{decode} /Length {} >>\nstream\n",
			obj + 2,
			page.width,
			page.height,
			page.bits,
			page.len
		)
		.map_err(io)?;
		spill
			.copy_to(page.offset, page.len, &mut w)
			.map_err(|e| spill_error(spill, &e))?;
		w.write_all(b"\nendstream\nendobj\n").map_err(io)?;
	}

	let xref_at = w.written;
	let mut xref = format!("xref\n0 {}\n0000000000 65535 f \n", total_objs + 1);
	for off in &offsets {
		xref.push_str(&format!("{off:010} 00000 n \n"));
	}
	xref.push_str(&format!(
		"trailer\n<< /Size {} /Root 1 0 R /Info 3 0 R >>\nstartxref\n{xref_at}\n%%EOF\n",
		total_objs + 1
	));
	w.write_all(xref.as_bytes()).map_err(io)?;
	Ok(())
}
