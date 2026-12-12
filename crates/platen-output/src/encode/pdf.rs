// A single-page PDF with `pdf-writer`: the page is the picture, at its physical size.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use pdf_writer::{Content, Date, Filter, Finish, Name, Pdf, Rect, Ref, TextStr};
use platen_core::Raster;

use super::{is_rgb, jpeg};
use crate::error::OutputError;
use crate::format::{Metadata, PdfImage};

const CATALOG: Ref = Ref::new(1);
const PAGES: Ref = Ref::new(2);
const PAGE: Ref = Ref::new(3);
const CONTENT: Ref = Ref::new(4);
const IMAGE: Ref = Ref::new(5);
const INFO: Ref = Ref::new(6);

pub(super) fn encode(
	raster: &Raster,
	image: PdfImage,
	quality: u8,
	meta: &Metadata,
) -> Result<Vec<u8>, OutputError> {
	let params = raster.params();
	let use_jpeg = match image {
		PdfImage::Jpeg => true,
		PdfImage::Lossless => false,
		// Colour and grey are photographs or pages with shading; black and white is text, which Flate keeps exactly.
		PdfImage::Automatic => params.depth != 1,
	};
	// The JPEG is embedded exactly as the JPEG encoder wrote it, so a PDF page and a `.jpg` of the same scan are the same
	// bytes (the Exif block is part of them and is ignored by PDF readers).
	let jpeg_bytes;
	let flate_bytes;
	let (samples, filter): (&[u8], Filter) = if use_jpeg {
		jpeg_bytes = jpeg::encode(raster, quality, meta)?;
		(&jpeg_bytes, Filter::DctDecode)
	} else {
		flate_bytes = miniz_oxide::deflate::compress_to_vec_zlib(raster.data(), 6);
		(&flate_bytes, Filter::FlateDecode)
	};

	// The page is the scan's physical size: pixels over dpi is inches, and a point is 1/72 inch.
	let dpi = f32::from(super::dpi_u16(params.dpi).max(1));
	let width_pt = raster.width() as f32 * 72.0 / dpi;
	let height_pt = raster.height() as f32 * 72.0 / dpi;
	let grey_or_jpeg_colour_is_rgb = is_rgb(raster) && params.depth != 1;

	let mut pdf = Pdf::new();
	pdf.catalog(CATALOG).pages(PAGES);
	pdf.pages(PAGES).kids([PAGE]).count(1);
	{
		let mut page = pdf.page(PAGE);
		page.parent(PAGES)
			.media_box(Rect::new(0.0, 0.0, width_pt, height_pt))
			.contents(CONTENT);
		page.resources().x_objects().pair(Name(b"Im0"), IMAGE);
		page.finish();
	}
	let mut content = Content::new();
	content
		.save_state()
		.transform([width_pt, 0.0, 0.0, height_pt, 0.0, 0.0])
		.x_object(Name(b"Im0"))
		.restore_state();
	pdf.stream(CONTENT, &content.finish());

	{
		let mut xobject = pdf.image_xobject(IMAGE, samples);
		xobject.filter(filter);
		xobject.width(raster.width() as i32);
		xobject.height(raster.height() as i32);
		if grey_or_jpeg_colour_is_rgb {
			xobject.color_space().device_rgb();
		} else {
			xobject.color_space().device_gray();
		}
		// A 1-bit raster's set bit is black, and PDF's DeviceGray 1 is white: `/Decode [1 0]` swaps them, so the bytes stay as
		// the scanner made them. A JPEG of a 1-bit page is 8-bit grey, already the right way round.
		let bits = if use_jpeg { 8 } else { i32::from(params.depth) };
		xobject.bits_per_component(bits);
		if !use_jpeg && params.depth == 1 {
			xobject.decode([1.0, 0.0]);
		}
		xobject.finish();
	}

	let mut info = pdf.document_info(INFO);
	info.producer(TextStr(&meta.software));
	info.creator(TextStr(&meta.software));
	if let Some(t) = meta.created {
		let date = Date::new(t.year.clamp(0, 9999) as u16)
			.month(t.month)
			.day(t.day)
			.hour(t.hour)
			.minute(t.minute)
			.second(t.second);
		let date = match t.utc_offset_minutes {
			Some(m) => date
				.utc_offset_hour((m / 60) as i8)
				.utc_offset_minute((m.abs() % 60) as u8),
			None => date,
		};
		info.creation_date(date);
	}
	info.finish();
	Ok(pdf.finish())
}
