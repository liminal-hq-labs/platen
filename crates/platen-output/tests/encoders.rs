// Encode, then decode with an independent decoder and compare (architecture.md, "Testing").
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Encoders against independent decoders.

mod common;

use std::io::Cursor;

use common::{psnr, raster, test_meta};
use platen_core::{ColourSpace, Raster};
use platen_output::{
	Format, Metadata, OutputError, OutputFormat, PdfImage, PngCompression, TiffCompression, encode,
};

const GREY: ColourSpace = ColourSpace::Grey;
const RGB: ColourSpace = ColourSpace::Rgb;

// ---------------------------------------------------------------- PNG

fn decode_png(bytes: &[u8]) -> (png::Info<'static>, Vec<u8>) {
	let decoder = png::Decoder::new(Cursor::new(bytes));
	let mut reader = decoder.read_info().unwrap();
	let mut buf = vec![0; reader.output_buffer_size().unwrap()];
	let frame = reader.next_frame(&mut buf).unwrap();
	buf.truncate(frame.buffer_size());
	(reader.info().clone(), buf)
}

#[test]
fn png_is_lossless_at_every_depth_and_level() {
	let cases = [(GREY, 8), (RGB, 8), (GREY, 16), (RGB, 16), (GREY, 1)];
	for (space, depth) in cases {
		for compression in [
			PngCompression::Fast,
			PngCompression::Balanced,
			PngCompression::Smallest,
		] {
			let r = raster(space, depth, 37, 29, 300);
			let bytes = encode(&r, &OutputFormat::Png { compression }, &test_meta()).unwrap();
			let (info, pixels) = decode_png(&bytes);
			assert_eq!((info.width, info.height), (37, 29));
			let expected: Vec<u8> = match depth {
				// PNG: 0 is black; the raster: a set bit is black.
				1 => r.data().iter().map(|b| !b).collect(),
				16 => r.data().chunks(2).flat_map(|p| [p[1], p[0]]).collect(),
				_ => r.data().to_vec(),
			};
			// Row padding bits at the end of a 1-bit row are not defined; compare the pixels.
			if depth == 1 {
				let stride = r.params().bytes_per_row();
				for y in 0..29usize {
					for x in 0..37usize {
						let bit = |d: &[u8]| d[y * stride + x / 8] >> (7 - x % 8) & 1;
						assert_eq!(bit(&pixels), bit(&expected), "({x},{y})");
					}
				}
			} else {
				assert_eq!(pixels, expected, "{space:?} {depth} {compression:?}");
			}
		}
	}
}

#[test]
fn png_writes_the_resolution_and_the_software() {
	let r = raster(RGB, 8, 20, 10, 300);
	let bytes = encode(&r, &OutputFormat::PNG, &test_meta()).unwrap();
	let (info, _) = decode_png(&bytes);
	let dims = info.pixel_dims.expect("a pHYs chunk");
	// 300 dpi is 11811 pixels per metre.
	assert_eq!((dims.xppu, dims.yppu), (11811, 11811));
	assert_eq!(dims.unit, png::Unit::Meter);
	let text: Vec<_> = info
		.uncompressed_latin1_text
		.iter()
		.map(|t| (t.keyword.clone(), t.text.clone()))
		.collect();
	assert!(text.contains(&("Software".to_owned(), "Platen test".to_owned())));
	assert!(text.contains(&("Creation Time".to_owned(), "2026-12-12 14-03-27".to_owned())));
}

#[test]
fn png_compression_levels_order_by_size() {
	let r = raster(RGB, 8, 200, 150, 300);
	let size = |compression| {
		encode(&r, &OutputFormat::Png { compression }, &test_meta())
			.unwrap()
			.len()
	};
	assert!(size(PngCompression::Smallest) <= size(PngCompression::Balanced));
	assert!(size(PngCompression::Balanced) <= size(PngCompression::Fast));
}

#[test]
fn png_embeds_an_icc_profile_when_given() {
	let r = raster(RGB, 8, 8, 8, 300);
	let meta = Metadata {
		icc_profile: Some(vec![7; 64]),
		..test_meta()
	};
	let bytes = encode(&r, &OutputFormat::PNG, &meta).unwrap();
	let (info, _) = decode_png(&bytes);
	assert_eq!(info.icc_profile.as_deref(), Some(&[7u8; 64][..]));
}

// ---------------------------------------------------------------- TIFF

fn decode_tiff(bytes: &[u8]) -> tiff::decoder::Decoder<Cursor<&[u8]>> {
	tiff::decoder::Decoder::new(Cursor::new(bytes)).unwrap()
}

const TIFF_COMPRESSIONS: [TiffCompression; 4] = [
	TiffCompression::None,
	TiffCompression::Lzw,
	TiffCompression::Deflate,
	TiffCompression::PackBits,
];

#[test]
fn tiff_is_lossless_at_8_and_16_bits_with_every_compression() {
	for (space, depth) in [(GREY, 8), (RGB, 8), (GREY, 16), (RGB, 16)] {
		for compression in TIFF_COMPRESSIONS {
			let r = raster(space, depth, 41, 33, 600);
			let bytes = encode(&r, &OutputFormat::Tiff { compression }, &test_meta()).unwrap();
			let mut d = decode_tiff(&bytes);
			assert_eq!(d.dimensions().unwrap(), (41, 33));
			let got = d.read_image().unwrap();
			match (depth, got) {
				(8, tiff::decoder::DecodingResult::U8(v)) => assert_eq!(v, r.data()),
				(16, tiff::decoder::DecodingResult::U16(v)) => {
					let expected: Vec<u16> = r
						.data()
						.chunks(2)
						.map(|p| u16::from_le_bytes([p[0], p[1]]))
						.collect();
					assert_eq!(v, expected, "{space:?} {depth} {compression:?}");
				}
				(_, other) => panic!("unexpected decode: {other:?}"),
			}
		}
	}
}

#[test]
fn tiff_one_bit_round_trips_with_every_compression() {
	for compression in TIFF_COMPRESSIONS {
		// Wide enough for several strips: 64 KiB strips, so 9000 pixels wide is 1125 bytes a row, 58 rows a strip.
		let r = raster(GREY, 1, 9000, 200, 600);
		let bytes = encode(&r, &OutputFormat::Tiff { compression }, &test_meta()).unwrap();
		let mut d = decode_tiff(&bytes);
		assert_eq!(d.dimensions().unwrap(), (9000, 200));
		let tiff::decoder::DecodingResult::U8(pixels) = d.read_image().unwrap() else {
			panic!("a 1-bit TIFF decodes to bytes");
		};
		// The file is `WhiteIsZero`, which the decoder hands back as 0 for black (it normalises to its own convention); the raster's
		// set bit is black, so the decoded bits are the raster's inverted. This also proves the photometric tag is the right way round.
		let inverted: Vec<u8> = r.data().iter().map(|b| !b).collect();
		assert_eq!(pixels, inverted, "{compression:?}");
	}
}

#[test]
fn tiff_one_bit_has_the_baseline_tags() {
	let r = raster(GREY, 1, 100, 40, 300);
	let bytes = encode(
		&r,
		&OutputFormat::Tiff {
			compression: TiffCompression::PackBits,
		},
		&test_meta(),
	)
	.unwrap();
	let mut d = decode_tiff(&bytes);
	use tiff::tags::Tag;
	assert_eq!(d.get_tag_u32(Tag::ImageWidth).unwrap(), 100);
	assert_eq!(d.get_tag_u32(Tag::ImageLength).unwrap(), 40);
	assert_eq!(d.get_tag_u32(Tag::BitsPerSample).unwrap(), 1);
	assert_eq!(d.get_tag_u32(Tag::Compression).unwrap(), 32773);
	assert_eq!(d.get_tag_u32(Tag::PhotometricInterpretation).unwrap(), 0);
	assert_eq!(d.get_tag_u32(Tag::ResolutionUnit).unwrap(), 2);
	assert_eq!(rational(&mut d, Tag::XResolution), 300.0);
	assert_eq!(rational(&mut d, Tag::YResolution), 300.0);
	assert_eq!(
		d.get_tag_ascii_string(Tag::Software).unwrap(),
		"Platen test"
	);
	assert_eq!(
		d.get_tag_ascii_string(Tag::DateTime).unwrap(),
		"2026:12:12 14:03:27"
	);
}

#[test]
fn tiff_writes_the_resolution_and_software_at_8_and_16_bits() {
	use tiff::tags::Tag;
	for (space, depth) in [(RGB, 8), (GREY, 16)] {
		let r = raster(space, depth, 10, 10, 1200);
		let bytes = encode(&r, &OutputFormat::TIFF, &test_meta()).unwrap();
		let mut d = decode_tiff(&bytes);
		assert_eq!(rational(&mut d, Tag::XResolution), 1200.0);
		assert_eq!(rational(&mut d, Tag::YResolution), 1200.0);
		assert_eq!(d.get_tag_u32(Tag::ResolutionUnit).unwrap(), 2);
		assert_eq!(
			d.get_tag_ascii_string(Tag::Software).unwrap(),
			"Platen test"
		);
		assert!(
			d.get_tag_u32_vec(Tag::BitsPerSample)
				.unwrap()
				.iter()
				.all(|b| *b == u32::from(depth))
		);
	}
}

#[test]
fn tiff_compression_shrinks_a_flat_picture() {
	let r = Raster::new(300, 300, RGB, 8, 300).unwrap();
	let size = |compression| {
		encode(&r, &OutputFormat::Tiff { compression }, &test_meta())
			.unwrap()
			.len()
	};
	let none = size(TiffCompression::None);
	for c in [
		TiffCompression::Lzw,
		TiffCompression::Deflate,
		TiffCompression::PackBits,
	] {
		assert!(size(c) < none / 4, "{c:?}");
	}
	let one_bit = Raster::new(800, 800, GREY, 1, 300).unwrap();
	let size1 = |compression| {
		encode(&one_bit, &OutputFormat::Tiff { compression }, &test_meta())
			.unwrap()
			.len()
	};
	for c in [
		TiffCompression::Lzw,
		TiffCompression::Deflate,
		TiffCompression::PackBits,
	] {
		assert!(size1(c) < size1(TiffCompression::None) / 4, "1-bit {c:?}");
	}
}

#[test]
fn tiff_embeds_an_icc_profile_when_given() {
	let r = raster(RGB, 8, 8, 8, 300);
	let meta = Metadata {
		icc_profile: Some(vec![9; 100]),
		..test_meta()
	};
	for r in [r, raster(GREY, 1, 16, 8, 300)] {
		let bytes = encode(&r, &OutputFormat::TIFF, &meta).unwrap();
		let mut d = decode_tiff(&bytes);
		let icc = d.get_tag_u8_vec(tiff::tags::Tag::Unknown(34675)).unwrap();
		assert_eq!(icc, vec![9; 100]);
	}
}

// ---------------------------------------------------------------- JPEG

fn decode_jpeg(bytes: &[u8]) -> image::DynamicImage {
	image::load_from_memory_with_format(bytes, image::ImageFormat::Jpeg).unwrap()
}

#[test]
fn jpeg_at_90_stays_close_to_the_picture() {
	for (space, channels) in [(RGB, 3usize), (GREY, 1)] {
		let r = raster(space, 8, 120, 90, 300);
		let bytes = encode(&r, &OutputFormat::JPEG, &test_meta()).unwrap();
		let decoded = decode_jpeg(&bytes);
		let pixels = if channels == 3 {
			decoded.to_rgb8().into_raw()
		} else {
			decoded.to_luma8().into_raw()
		};
		let db = psnr(r.data(), &pixels);
		assert!(db > 35.0, "{space:?}: {db:.1} dB");
	}
}

#[test]
fn jpeg_quality_orders_by_size_and_is_clamped() {
	let r = raster(RGB, 8, 120, 90, 300);
	let size = |quality| {
		encode(&r, &OutputFormat::Jpeg { quality }, &test_meta())
			.unwrap()
			.len()
	};
	assert!(size(30) < size(90));
	assert!(size(90) < size(100));
	// Out-of-range qualities do not fail.
	assert_eq!(size(0), size(1));
	assert_eq!(size(200), size(100));
}

#[test]
fn jpeg_carries_the_resolution_in_jfif_and_exif() {
	let r = raster(RGB, 8, 32, 24, 600);
	let bytes = encode(&r, &OutputFormat::JPEG, &test_meta()).unwrap();
	// SOI, then the JFIF APP0: marker, length, "JFIF\0", version, units (1 is dots per inch), x and y density.
	assert_eq!(&bytes[..4], &[0xFF, 0xD8, 0xFF, 0xE0]);
	assert_eq!(&bytes[6..11], b"JFIF\0");
	assert_eq!(bytes[13], 1);
	assert_eq!(u16::from_be_bytes([bytes[14], bytes[15]]), 600);
	assert_eq!(u16::from_be_bytes([bytes[16], bytes[17]]), 600);
	// Then the Exif APP1, which `image` reads back.
	use image::ImageDecoder;
	let mut decoder = image::codecs::jpeg::JpegDecoder::new(Cursor::new(&bytes)).unwrap();
	let exif = decoder.exif_metadata().unwrap().expect("an Exif block");
	let text = String::from_utf8_lossy(&exif);
	assert!(text.contains("Platen test"));
	assert!(text.contains("2026:12:12 14:03:27"));
	// The 600 dpi rational is in the block as 600/1, little-endian.
	assert!(exif.windows(8).any(|w| w == [0x58, 2, 0, 0, 1, 0, 0, 0]));
}

#[test]
fn jpeg_of_a_one_bit_page_is_8_bit_grey() {
	let r = raster(GREY, 1, 40, 30, 300);
	let bytes = encode(&r, &OutputFormat::JPEG, &test_meta()).unwrap();
	let decoded = decode_jpeg(&bytes).to_luma8();
	assert_eq!(decoded.dimensions(), (40, 30));
	// The frame is black, the inside has white somewhere.
	assert!(decoded.get_pixel(0, 0).0[0] < 60);
	assert!(decoded.pixels().any(|p| p.0[0] > 200));
}

#[test]
fn jpeg_embeds_an_icc_profile_when_given() {
	let r = raster(RGB, 8, 16, 16, 300);
	let meta = Metadata {
		icc_profile: Some(vec![5; 300]),
		..test_meta()
	};
	let bytes = encode(&r, &OutputFormat::JPEG, &meta).unwrap();
	assert!(bytes.windows(12).any(|w| w == b"ICC_PROFILE\0"));
}

// ---------------------------------------------------------------- PDF

use lopdf::{Document, Object};

fn pdf_image(doc: &Document) -> (lopdf::Dictionary, Vec<u8>) {
	let pages = doc.get_pages();
	assert_eq!(pages.len(), 1, "one page");
	let page_id = *pages.values().next().unwrap();
	let images = doc.get_page_images(page_id).unwrap();
	assert_eq!(images.len(), 1, "one image");
	let id = doc
		.get_page_resources(page_id)
		.unwrap()
		.0
		.unwrap()
		.get(b"XObject")
		.and_then(Object::as_dict)
		.unwrap()
		.get(b"Im0")
		.and_then(Object::as_reference)
		.unwrap();
	let stream = doc.get_object(id).unwrap().as_stream().unwrap();
	(stream.dict.clone(), stream.content.clone())
}

fn media_box(doc: &Document) -> Vec<f32> {
	let page_id = *doc.get_pages().values().next().unwrap();
	let page = doc.get_dictionary(page_id).unwrap();
	page.get(b"MediaBox")
		.unwrap()
		.as_array()
		.unwrap()
		.iter()
		.map(|o| o.as_float().unwrap())
		.collect()
}

#[test]
fn pdf_jpeg_page_embeds_the_jpeg_untouched() {
	let r = raster(RGB, 8, 120, 90, 300);
	let meta = test_meta();
	let pdf = encode(&r, &OutputFormat::PDF, &meta).unwrap();
	let jpeg = encode(&r, &OutputFormat::Jpeg { quality: 90 }, &meta).unwrap();
	let doc = Document::load_mem(&pdf).unwrap();
	let (dict, content) = pdf_image(&doc);
	assert_eq!(
		dict.get(b"Filter").unwrap().as_name().unwrap(),
		b"DCTDecode"
	);
	assert_eq!(
		dict.get(b"ColorSpace").unwrap().as_name().unwrap(),
		b"DeviceRGB"
	);
	assert_eq!(dict.get(b"BitsPerComponent").unwrap().as_i64().unwrap(), 8);
	assert_eq!(dict.get(b"Width").unwrap().as_i64().unwrap(), 120);
	assert_eq!(dict.get(b"Height").unwrap().as_i64().unwrap(), 90);
	assert_eq!(content, jpeg, "the stream is the JPEG, byte for byte");
	// And it is a picture.
	assert!(psnr(r.data(), decode_jpeg(&content).to_rgb8().as_raw()) > 35.0);
}

#[test]
fn pdf_grey_jpeg_page_uses_device_gray() {
	let r = raster(GREY, 8, 50, 40, 150);
	let doc = Document::load_mem(&encode(&r, &OutputFormat::PDF, &test_meta()).unwrap()).unwrap();
	let (dict, _) = pdf_image(&doc);
	assert_eq!(
		dict.get(b"ColorSpace").unwrap().as_name().unwrap(),
		b"DeviceGray"
	);
	assert_eq!(
		dict.get(b"Filter").unwrap().as_name().unwrap(),
		b"DCTDecode"
	);
}

#[test]
fn pdf_lossless_page_is_flate_and_exact() {
	for (space, depth) in [(RGB, 8), (GREY, 8)] {
		let r = raster(space, depth, 61, 47, 300);
		let bytes = encode(
			&r,
			&OutputFormat::Pdf {
				image: PdfImage::Lossless,
				quality: 90,
			},
			&test_meta(),
		)
		.unwrap();
		let doc = Document::load_mem(&bytes).unwrap();
		let (dict, content) = pdf_image(&doc);
		assert_eq!(
			dict.get(b"Filter").unwrap().as_name().unwrap(),
			b"FlateDecode"
		);
		let inflated = miniz_inflate(&content);
		assert_eq!(inflated, r.data(), "{space:?}");
	}
}

fn miniz_inflate(zlib: &[u8]) -> Vec<u8> {
	// lopdf can decompress the stream itself: an independent inflater.
	let mut stream = lopdf::Stream::new(
		lopdf::Dictionary::from_iter([("Filter", Object::Name(b"FlateDecode".to_vec()))]),
		zlib.to_vec(),
	);
	stream.decompress();
	stream.content
}

#[test]
fn pdf_automatic_keeps_black_and_white_lossless() {
	let r = raster(GREY, 1, 90, 50, 300);
	let bytes = encode(&r, &OutputFormat::PDF, &test_meta()).unwrap();
	let doc = Document::load_mem(&bytes).unwrap();
	let (dict, content) = pdf_image(&doc);
	assert_eq!(
		dict.get(b"Filter").unwrap().as_name().unwrap(),
		b"FlateDecode"
	);
	assert_eq!(dict.get(b"BitsPerComponent").unwrap().as_i64().unwrap(), 1);
	assert_eq!(
		dict.get(b"ColorSpace").unwrap().as_name().unwrap(),
		b"DeviceGray"
	);
	let decode: Vec<f32> = dict
		.get(b"Decode")
		.unwrap()
		.as_array()
		.unwrap()
		.iter()
		.map(|o| o.as_float().unwrap())
		.collect();
	assert_eq!(decode, [1.0, 0.0], "a set bit is black");
	assert_eq!(miniz_inflate(&content), r.data());
}

#[test]
fn pdf_page_is_the_scans_physical_size() {
	// A4 is 210 x 297 mm: 8.2677 x 11.6929 inches, so at 300 dpi 2480 x 3508 pixels, and in points 595.2 x 841.9.
	let r = Raster::new(2480, 3508, GREY, 1, 300).unwrap();
	let doc = Document::load_mem(&encode(&r, &OutputFormat::PDF, &test_meta()).unwrap()).unwrap();
	let mb = media_box(&doc);
	assert_eq!(mb[0], 0.0);
	assert_eq!(mb[1], 0.0);
	assert!((mb[2] - 595.2).abs() < 0.01, "{}", mb[2]);
	assert!((mb[3] - 841.92).abs() < 0.01, "{}", mb[3]);
	// The same scan at 150 dpi is twice as big on paper per pixel: half the pixels, the same paper.
	let half = Raster::new(1240, 1754, GREY, 1, 150).unwrap();
	let doc =
		Document::load_mem(&encode(&half, &OutputFormat::PDF, &test_meta()).unwrap()).unwrap();
	let mb = media_box(&doc);
	assert!((mb[2] - 595.2).abs() < 0.01 && (mb[3] - 841.92).abs() < 0.01);
	// Letter, 8.5 x 11 in at 100 dpi.
	let letter = Raster::new(850, 1100, GREY, 8, 100).unwrap();
	let doc =
		Document::load_mem(&encode(&letter, &OutputFormat::PDF, &test_meta()).unwrap()).unwrap();
	assert_eq!(media_box(&doc), [0.0, 0.0, 612.0, 792.0]);
}

#[test]
fn pdf_content_draws_the_image_over_the_whole_page() {
	let r = raster(RGB, 8, 100, 50, 100);
	let doc = Document::load_mem(&encode(&r, &OutputFormat::PDF, &test_meta()).unwrap()).unwrap();
	let page_id = *doc.get_pages().values().next().unwrap();
	let content = doc.get_and_decode_page_content(page_id).unwrap();
	let ops: Vec<_> = content
		.operations
		.iter()
		.map(|o| o.operator.as_str())
		.collect();
	assert_eq!(ops, ["q", "cm", "Do", "Q"]);
	let cm: Vec<f32> = content.operations[1]
		.operands
		.iter()
		.map(|o| o.as_float().unwrap())
		.collect();
	assert_eq!(cm, [72.0, 0.0, 0.0, 36.0, 0.0, 0.0]);
}

#[test]
fn pdf_info_has_the_software_and_date() {
	let r = raster(GREY, 8, 10, 10, 300);
	let doc = Document::load_mem(&encode(&r, &OutputFormat::PDF, &test_meta()).unwrap()).unwrap();
	let info_ref = doc.trailer.get(b"Info").unwrap().as_reference().unwrap();
	let info = doc.get_dictionary(info_ref).unwrap();
	assert_eq!(
		info.get(b"Producer").unwrap().as_str().unwrap(),
		b"Platen test"
	);
	let date = info.get(b"CreationDate").unwrap().as_str().unwrap();
	assert!(
		date.starts_with(b"D:20261212140327"),
		"{}",
		String::from_utf8_lossy(date)
	);
}

// ---------------------------------------------------------------- Shared rules

#[test]
fn sixteen_bits_is_refused_by_jpeg_and_pdf_but_not_by_png_and_tiff() {
	let r = raster(RGB, 16, 8, 8, 300);
	for format in [OutputFormat::JPEG, OutputFormat::PDF] {
		let err = encode(&r, &format, &test_meta()).unwrap_err();
		assert!(
			matches!(err, OutputError::Encode { format: f, .. } if f == format.format()),
			"{err:?}"
		);
	}
	for format in [OutputFormat::PNG, OutputFormat::TIFF] {
		assert!(encode(&r, &format, &test_meta()).is_ok());
	}
	assert_eq!(Format::Jpeg.for_depth(RGB, 16), Format::Tiff);
}

#[test]
fn an_empty_page_is_refused_not_panicked_on() {
	let empty = Raster::new(4, 0, GREY, 8, 300).unwrap();
	for format in [
		OutputFormat::JPEG,
		OutputFormat::PNG,
		OutputFormat::TIFF,
		OutputFormat::PDF,
	] {
		assert!(
			matches!(
				encode(&empty, &format, &test_meta()),
				Err(OutputError::Encode { .. })
			),
			"{format:?}"
		);
	}
}

#[test]
fn a_one_pixel_page_encodes_in_every_format() {
	for (space, depth) in [(GREY, 1), (GREY, 8), (RGB, 8)] {
		let r = raster(space, depth, 1, 1, 72);
		for format in [
			OutputFormat::JPEG,
			OutputFormat::PNG,
			OutputFormat::TIFF,
			OutputFormat::PDF,
		] {
			assert!(
				encode(&r, &format, &test_meta()).is_ok(),
				"{space:?} {depth} {format:?}"
			);
		}
	}
}

#[test]
fn the_default_metadata_names_this_build() {
	let m = Metadata::platen();
	assert!(m.software.starts_with("Platen "));
	assert_eq!(m.created, None);
	assert_eq!(m.icc_profile, None);
}

fn rational(d: &mut tiff::decoder::Decoder<Cursor<&[u8]>>, tag: tiff::tags::Tag) -> f64 {
	match d.get_tag(tag).unwrap() {
		tiff::decoder::ifd::Value::Rational(n, den) => f64::from(n) / f64::from(den),
		other => panic!("not a rational: {other:?}"),
	}
}

#[test]
fn pdf_date_carries_the_utc_offset_when_known() {
	let r = raster(GREY, 8, 10, 10, 300);
	let meta = Metadata {
		created: Some(
			platen_output::LocalDateTime::new(2026, 12, 12, 14, 3, 27)
				.with_utc_offset_minutes(-300),
		),
		..test_meta()
	};
	let doc = Document::load_mem(&encode(&r, &OutputFormat::PDF, &meta).unwrap()).unwrap();
	let info_ref = doc.trailer.get(b"Info").unwrap().as_reference().unwrap();
	let date = doc
		.get_dictionary(info_ref)
		.unwrap()
		.get(b"CreationDate")
		.unwrap()
		.as_str()
		.unwrap()
		.to_vec();
	assert_eq!(String::from_utf8_lossy(&date), "D:20261212140327-05'00");
}
