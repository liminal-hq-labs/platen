// Multi-page PDF and TIFF tests, read back with independent decoders.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Multi-page output (WP-PLT-18): page counts, sizes, resolutions and pixels read back with `lopdf` and `tiff`, then the
//! same files through poppler and libtiff when they are installed; plan edits; partial save and cancel; failures.

mod common;

use std::io::Cursor;
use std::path::{Path, PathBuf};

use common::{raster, test_meta};
use lopdf::{Document, Object};
use platen_core::{ColourSpace, Raster};
use platen_output::{
	FileSpill, Format, Kind, LocalDateTime, MemFs, MemSpill, MultiPageWriter, NameAllocator,
	NameContext, NamePlan, OutputError, OutputFormat, PageId, PageOptions, PagePlan, PagesMode,
	PdfImage, PdfOverlay, RealFs, Rotation, SaveTarget, Template, TiffCompression, job_names,
};
use tiff::decoder::{Decoder, DecodingResult, ifd::Value};
use tiff::tags::Tag;

const GREY: ColourSpace = ColourSpace::Grey;
const RGB: ColourSpace = ColourSpace::Rgb;
const DIR: &str = "/scans";

fn ctx() -> NameContext {
	NameContext {
		now: LocalDateTime::new(2026, 12, 12, 14, 3, 27),
		scanner: "Mock Office".to_owned(),
		kind: Kind::Document,
		dpi: 300,
	}
}

fn names(mode: PagesMode, format: Format) -> NameAllocator {
	job_names(mode, NamePlan::default(), ctx(), format)
}

fn pdf_format() -> OutputFormat {
	OutputFormat::PDF
}

fn tiff_format(compression: TiffCompression) -> OutputFormat {
	OutputFormat::Tiff { compression }
}

fn writer(format: OutputFormat) -> MultiPageWriter {
	MultiPageWriter::new(format, test_meta(), Box::new(MemSpill::new())).unwrap()
}

fn mem() -> MemFs {
	let fs = MemFs::new();
	fs.add_dir(DIR);
	fs
}

/// Finishes in order into a memory disk and returns the file's bytes.
fn finish_bytes(w: MultiPageWriter, plan: &PagePlan, ext: Format) -> Vec<u8> {
	let fs = mem();
	let target = SaveTarget {
		fs: &fs,
		dir: Path::new(DIR),
		create_missing: false,
	};
	let mut n = names(PagesMode::AllInOne, ext);
	let saved = w.finish(plan, &target, &mut n, 1).unwrap();
	assert_eq!(fs.temp_count(), 0);
	fs.read(&saved.path).unwrap()
}

// ---------------------------------------------------------------- PDF helpers

struct PdfPageInfo {
	media: Vec<f32>,
	rotate: i64,
	image: lopdf::Dictionary,
	data: Vec<u8>,
	content: Vec<u8>,
}

fn pdf_pages(bytes: &[u8]) -> Vec<PdfPageInfo> {
	let doc = Document::load_mem(bytes).unwrap();
	doc.get_pages()
		.values()
		.map(|&id| {
			let page = doc.get_dictionary(id).unwrap();
			let media = page
				.get(b"MediaBox")
				.unwrap()
				.as_array()
				.unwrap()
				.iter()
				.map(|o| o.as_float().unwrap())
				.collect();
			let rotate = page.get(b"Rotate").ok().map_or(0, |o| o.as_i64().unwrap());
			let resources = doc.get_page_resources(id).unwrap().0.unwrap();
			let im = resources
				.get(b"XObject")
				.and_then(Object::as_dict)
				.unwrap()
				.get(b"Im0")
				.and_then(Object::as_reference)
				.unwrap();
			let stream = doc.get_object(im).unwrap().as_stream().unwrap();
			let content = doc.get_page_content(id).unwrap();
			PdfPageInfo {
				media,
				rotate,
				image: stream.dict.clone(),
				data: stream.content.clone(),
				content,
			}
		})
		.collect()
}

fn inflate(zlib: &[u8]) -> Vec<u8> {
	let mut stream = lopdf::Stream::new(
		lopdf::Dictionary::from_iter([("Filter", Object::Name(b"FlateDecode".to_vec()))]),
		zlib.to_vec(),
	);
	stream.decompress();
	stream.content
}

fn int(d: &lopdf::Dictionary, key: &[u8]) -> i64 {
	d.get(key).unwrap().as_i64().unwrap()
}

// ---------------------------------------------------------------- PDF

#[test]
fn pdf_pages_keep_their_own_size_and_picture() {
	let a4 = raster(RGB, 8, 62, 88, 150);
	let card = raster(GREY, 8, 40, 24, 300);
	let bw = raster(GREY, 1, 50, 30, 600);
	let mut w = writer(pdf_format());
	assert_eq!(w.add_page(&a4).unwrap(), PageId(0));
	assert_eq!(
		w.add_page_with(
			&card,
			&PageOptions {
				encoding: Some(OutputFormat::Pdf {
					image: PdfImage::Lossless,
					quality: 90
				}),
				..PageOptions::default()
			}
		)
		.unwrap(),
		PageId(1)
	);
	assert_eq!(w.add_page(&bw).unwrap(), PageId(2));
	assert_eq!(w.page_count(), 3);
	let infos = w.pages();
	assert_eq!(
		(infos[1].width, infos[1].height, infos[1].dpi),
		(40, 24, 300)
	);
	let bytes = finish_bytes(w, &PagePlan::all(3), Format::Pdf);
	assert!(bytes.starts_with(b"%PDF-1.7"));

	let pages = pdf_pages(&bytes);
	assert_eq!(pages.len(), 3);
	// Media box is pixels over dpi in points: 62/150 in = 29.76 pt, 88/150 = 42.24, 40/300 = 9.6, 24/300 = 5.76, 50/600 = 6, 30/600 = 3.6.
	let expected = [[29.76, 42.24], [9.6, 5.76], [6.0, 3.6]];
	for (p, e) in pages.iter().zip(expected) {
		assert_eq!(p.media[..2], [0.0, 0.0]);
		assert!(
			(p.media[2] - e[0]).abs() < 0.01 && (p.media[3] - e[1]).abs() < 0.01,
			"{:?} vs {e:?}",
			p.media
		);
		assert_eq!(p.rotate, 0);
	}
	// Page 1: automatic colour is JPEG, embedded as the bytes of the .jpg encoder.
	assert_eq!(
		pages[0].image.get(b"Filter").unwrap().as_name().unwrap(),
		b"DCTDecode"
	);
	let jpg = platen_output::encode(&a4, &OutputFormat::JPEG, &test_meta()).unwrap();
	assert_eq!(pages[0].data, jpg, "the JPEG is embedded untouched");
	let decoded =
		image::load_from_memory_with_format(&pages[0].data, image::ImageFormat::Jpeg).unwrap();
	assert_eq!((decoded.width(), decoded.height()), (62, 88));
	// Page 2: lossless, every pixel back.
	assert_eq!(
		pages[1].image.get(b"Filter").unwrap().as_name().unwrap(),
		b"FlateDecode"
	);
	assert_eq!(inflate(&pages[1].data), card.data());
	assert_eq!(
		(
			int(&pages[1].image, b"Width"),
			int(&pages[1].image, b"Height")
		),
		(40, 24)
	);
	// Page 3: black and white is Flate, one bit, with the decode swap.
	assert_eq!(int(&pages[2].image, b"BitsPerComponent"), 1);
	assert_eq!(inflate(&pages[2].data), bw.data());
	let decode: Vec<f32> = pages[2]
		.image
		.get(b"Decode")
		.unwrap()
		.as_array()
		.unwrap()
		.iter()
		.map(|o| o.as_float().unwrap())
		.collect();
	assert_eq!(decode, [1.0, 0.0]);
}

#[test]
fn pdf_info_carries_the_metadata() {
	let mut w = writer(pdf_format());
	w.add_page(&raster(GREY, 8, 8, 8, 100)).unwrap();
	let bytes = finish_bytes(w, &PagePlan::all(1), Format::Pdf);
	let doc = Document::load_mem(&bytes).unwrap();
	let info = doc
		.trailer
		.get(b"Info")
		.and_then(Object::as_reference)
		.and_then(|r| doc.get_dictionary(r))
		.unwrap();
	assert_eq!(
		info.get(b"Producer").unwrap().as_str().unwrap(),
		b"Platen test"
	);
	assert_eq!(
		info.get(b"CreationDate").unwrap().as_str().unwrap(),
		b"D:20261212140327"
	);
}

#[test]
fn pdf_plan_reorders_drops_and_turns() {
	let mut w = writer(pdf_format());
	// Three sizes tell the pages apart: 10, 20 and 30 pixels wide at 72 dpi are 10, 20 and 30 points.
	for width in [10, 20, 30] {
		w.add_page(&raster(GREY, 8, width, 12, 72)).unwrap();
	}
	let mut plan = PagePlan::in_order([PageId(2), PageId(0), PageId(1)]);
	plan.remove(PageId(1));
	plan.rotate(PageId(2), Rotation::Cw90);
	plan.rotate(PageId(2), Rotation::Cw270);
	plan.rotate(PageId(0), Rotation::Cw180);
	let pages = pdf_pages(&finish_bytes(w, &plan, Format::Pdf));
	let widths: Vec<i32> = pages.iter().map(|p| p.media[2].round() as i32).collect();
	assert_eq!(widths, [30, 10]);
	assert_eq!([pages[0].rotate, pages[1].rotate], [0, 180]);
}

#[test]
fn pdf_a_page_can_be_listed_twice_and_moved() {
	let mut w = writer(pdf_format());
	for width in [10, 20] {
		w.add_page(&raster(GREY, 8, width, 12, 72)).unwrap();
	}
	let mut plan = PagePlan::all(2);
	plan.move_page(1, 0);
	plan.push(PageId(0), Rotation::Cw90);
	let pages = pdf_pages(&finish_bytes(w, &plan, Format::Pdf));
	let widths: Vec<i32> = pages.iter().map(|p| p.media[2].round() as i32).collect();
	assert_eq!(widths, [20, 10, 10]);
	assert_eq!(pages[2].rotate, 90);
}

#[test]
fn pdf_overlay_is_drawn_after_the_picture_with_its_font() {
	let mut w = writer(pdf_format());
	w.add_page(&raster(GREY, 8, 20, 20, 72)).unwrap();
	w.add_page_with(
		&raster(GREY, 8, 20, 20, 72),
		&PageOptions {
			overlay: Some(PdfOverlay {
				content: b"BT /PlatenText 10 Tf 3 Tr 5 5 Td (hello) Tj ET".to_vec(),
			}),
			..PageOptions::default()
		},
	)
	.unwrap();
	let bytes = finish_bytes(w, &PagePlan::all(2), Format::Pdf);
	let pages = pdf_pages(&bytes);
	assert!(!String::from_utf8_lossy(&pages[0].content).contains("hello"));
	let text = String::from_utf8_lossy(&pages[1].content).into_owned();
	assert!(text.contains("/Im0 Do") && text.contains("3 Tr") && text.contains("(hello) Tj"));
	assert!(text.find("Do").unwrap() < text.find("hello").unwrap());
	let doc = Document::load_mem(&bytes).unwrap();
	let id = *doc.get_pages().get(&2).unwrap();
	let fonts = doc.get_page_fonts(id).unwrap();
	assert_eq!(
		fonts
			.get(b"PlatenText".as_slice())
			.unwrap()
			.get(b"BaseFont")
			.unwrap()
			.as_name()
			.unwrap(),
		b"Helvetica"
	);
}

// ---------------------------------------------------------------- TIFF

fn rational(d: &mut Decoder<Cursor<&[u8]>>, tag: Tag) -> f64 {
	match d.get_tag(tag).unwrap() {
		Value::Rational(n, den) => f64::from(n) / f64::from(den),
		other => panic!("{other:?}"),
	}
}

fn pixels_u8(d: &mut Decoder<Cursor<&[u8]>>) -> Vec<u8> {
	match d.read_image().unwrap() {
		DecodingResult::U8(v) => v,
		other => panic!("{other:?}"),
	}
}

#[test]
fn tiff_every_page_has_its_size_resolution_depth_and_compression() {
	let compressions = [
		TiffCompression::None,
		TiffCompression::Lzw,
		TiffCompression::Deflate,
		TiffCompression::PackBits,
	];
	let mut rasters = Vec::new();
	let mut w = writer(tiff_format(TiffCompression::Lzw));
	let mut k = 0;
	for (space, depth, width, height, dpi) in [
		(RGB, 8, 41, 33, 300),
		(GREY, 8, 17, 90, 150),
		(RGB, 16, 23, 19, 600),
		(GREY, 16, 70, 5, 200),
		(GREY, 1, 90, 40, 1200),
		(RGB, 8, 3000, 40, 300),
	] {
		for compression in compressions {
			let r = raster(space, depth, width, height, dpi);
			w.add_page_with(
				&r,
				&PageOptions {
					encoding: Some(tiff_format(compression)),
					..PageOptions::default()
				},
			)
			.unwrap();
			rasters.push((r, compression));
			k += 1;
		}
	}
	let bytes = finish_bytes(w, &PagePlan::all(k), Format::Tiff);
	let mut d = Decoder::new(Cursor::new(&bytes[..])).unwrap();
	for (i, (r, compression)) in rasters.iter().enumerate() {
		let label = format!(
			"page {i} {:?} {} bits {compression:?}",
			r.params().space,
			r.params().depth
		);
		assert_eq!(d.dimensions().unwrap(), (r.width(), r.height()), "{label}");
		assert_eq!(
			rational(&mut d, Tag::XResolution),
			f64::from(r.params().dpi),
			"{label}"
		);
		assert_eq!(
			rational(&mut d, Tag::YResolution),
			f64::from(r.params().dpi),
			"{label}"
		);
		assert_eq!(d.get_tag_u32(Tag::ResolutionUnit).unwrap(), 2);
		assert_eq!(
			d.get_tag_u32(Tag::Compression).unwrap(),
			match compression {
				TiffCompression::None => 1,
				TiffCompression::Lzw => 5,
				TiffCompression::Deflate => 8,
				TiffCompression::PackBits => 32773,
			}
		);
		assert_eq!(
			d.get_tag_u32_vec(Tag::Unknown(297)).unwrap(),
			[i as u32, rasters.len() as u32]
		);
		match (r.params().depth, d.read_image().unwrap()) {
			(8, DecodingResult::U8(v)) => assert_eq!(v, r.data(), "{label}"),
			(16, DecodingResult::U16(v)) => {
				let expected: Vec<u16> = r
					.data()
					.chunks(2)
					.map(|p| u16::from_le_bytes([p[0], p[1]]))
					.collect();
				assert_eq!(v, expected, "{label}");
			}
			(1, DecodingResult::U8(v)) => {
				let inverted: Vec<u8> = r.data().iter().map(|b| !b).collect();
				assert_eq!(v, inverted, "{label}");
			}
			(_, other) => panic!("{label}: {other:?}"),
		}
		if i + 1 < rasters.len() {
			assert!(d.more_images(), "{label}");
			d.next_image().unwrap();
		} else {
			assert!(!d.more_images(), "the chain ends");
		}
	}
}

#[test]
fn tiff_plan_reorders_drops_and_turns() {
	let mut w = writer(tiff_format(TiffCompression::Deflate));
	for width in [10, 20, 30] {
		w.add_page(&raster(GREY, 8, width, 12, 72)).unwrap();
	}
	let mut plan = PagePlan::in_order([PageId(2), PageId(0), PageId(1)]);
	plan.remove(PageId(0));
	plan.rotate(PageId(1), Rotation::Cw90);
	plan.rotate(PageId(2), Rotation::Cw180);
	let bytes = finish_bytes(w, &plan, Format::Tiff);
	let mut d = Decoder::new(Cursor::new(&bytes[..])).unwrap();
	assert_eq!(d.dimensions().unwrap().0, 30);
	assert_eq!(d.get_tag_u32(Tag::Orientation).unwrap(), 3);
	assert_eq!(d.get_tag_u32_vec(Tag::Unknown(297)).unwrap(), [0, 2]);
	assert!(d.more_images());
	d.next_image().unwrap();
	assert_eq!(d.dimensions().unwrap().0, 20);
	assert_eq!(d.get_tag_u32(Tag::Orientation).unwrap(), 6);
	assert!(!d.more_images());
}

#[test]
fn tiff_single_page_has_no_page_tags_and_carries_metadata() {
	let mut w = MultiPageWriter::new(
		tiff_format(TiffCompression::Lzw),
		platen_output::Metadata {
			icc_profile: Some(vec![9; 40]),
			..test_meta()
		},
		Box::new(MemSpill::new()),
	)
	.unwrap();
	w.add_page(&raster(RGB, 8, 12, 12, 300)).unwrap();
	let bytes = finish_bytes(w, &PagePlan::all(1), Format::Tiff);
	let mut d = Decoder::new(Cursor::new(&bytes[..])).unwrap();
	assert!(d.get_tag(Tag::Unknown(297)).is_err());
	assert_eq!(
		d.get_tag_ascii_string(Tag::Software).unwrap(),
		"Platen test"
	);
	assert_eq!(
		d.get_tag_ascii_string(Tag::DateTime).unwrap(),
		"2026:12:12 14:03:27"
	);
	assert_eq!(d.get_tag_u8_vec(Tag::Unknown(34675)).unwrap(), [9; 40]);
	assert_eq!(pixels_u8(&mut d).len(), 12 * 12 * 3);
}

// ---------------------------------------------------------------- Jams, cancels and failures

fn three_page_writer(format: OutputFormat) -> MultiPageWriter {
	let mut w = writer(format);
	for width in [30, 40, 50] {
		w.add_page(&raster(GREY, 8, width, 20, 100)).unwrap();
	}
	w
}

#[test]
fn a_jam_saves_the_pages_so_far_as_a_valid_file() {
	for (format, ext) in [
		(pdf_format(), Format::Pdf),
		(tiff_format(TiffCompression::Lzw), Format::Tiff),
	] {
		let fs = mem();
		let target = SaveTarget {
			fs: &fs,
			dir: Path::new(DIR),
			create_missing: false,
		};
		let mut n = names(PagesMode::AllInOne, ext);
		let saved = three_page_writer(format)
			.save_partial(&target, &mut n, 1)
			.unwrap()
			.expect("three pages were scanned");
		assert_eq!(
			saved.name,
			format!("scan_2026-12-12_001.{}", ext.extension())
		);
		assert_eq!(fs.files().len(), 1);
		assert_eq!(fs.temp_count(), 0);
		let bytes = fs.read(&saved.path).unwrap();
		assert_eq!(saved.bytes, bytes.len() as u64);
		match ext {
			Format::Pdf => assert_eq!(pdf_pages(&bytes).len(), 3),
			_ => {
				let mut d = Decoder::new(Cursor::new(&bytes[..])).unwrap();
				let mut count = 1;
				while d.more_images() {
					d.next_image().unwrap();
					count += 1;
				}
				assert_eq!(count, 3);
			}
		}
	}
}

#[test]
fn a_jam_before_any_page_makes_no_file() {
	let fs = mem();
	let target = SaveTarget {
		fs: &fs,
		dir: Path::new(DIR),
		create_missing: false,
	};
	let mut n = names(PagesMode::AllInOne, Format::Pdf);
	let saved = writer(pdf_format())
		.save_partial(&target, &mut n, 1)
		.unwrap();
	assert_eq!(saved, None);
	assert!(fs.files().is_empty());
}

#[test]
fn cancel_leaves_no_file_and_no_temporary_file() {
	let fs = mem();
	let w = three_page_writer(pdf_format());
	assert!(w.spilled_bytes() > 0);
	w.cancel();
	assert!(fs.files().is_empty());
	assert_eq!(fs.temp_count(), 0);
}

#[test]
fn cancel_removes_the_spill_file_on_the_real_disk() {
	let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
	let spill = FileSpill::in_dir(dir.path()).unwrap();
	let mut w = MultiPageWriter::new(pdf_format(), test_meta(), Box::new(spill)).unwrap();
	w.add_page(&raster(RGB, 8, 64, 64, 100)).unwrap();
	// The spill is an unlinked file: the folder shows nothing before or after.
	assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
	w.cancel();
	assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn a_write_that_fails_part_way_leaves_nothing_under_the_name() {
	let fs = mem();
	fs.fail_writes_after(300);
	let target = SaveTarget {
		fs: &fs,
		dir: Path::new(DIR),
		create_missing: false,
	};
	let mut n = names(PagesMode::AllInOne, Format::Tiff);
	let err = three_page_writer(tiff_format(TiffCompression::None))
		.finish_all(&target, &mut n, 1)
		.unwrap_err();
	assert!(matches!(err, OutputError::DiskFull { .. }), "{err:?}");
	assert!(fs.files().is_empty());
	assert_eq!(fs.temp_count(), 0);
}

#[test]
fn not_enough_room_is_refused_before_writing() {
	let fs = mem();
	fs.set_free_space(Some(100));
	let target = SaveTarget {
		fs: &fs,
		dir: Path::new(DIR),
		create_missing: false,
	};
	let mut n = names(PagesMode::AllInOne, Format::Pdf);
	let err = three_page_writer(pdf_format())
		.finish_all(&target, &mut n, 1)
		.unwrap_err();
	assert!(matches!(err, OutputError::DiskFull { .. }));
	assert_eq!(fs.temp_count(), 0);
}

#[test]
fn a_full_spill_fails_the_page_and_the_job_can_still_save_what_it_has() {
	// Room for the first page only.
	let first = raster(GREY, 8, 30, 20, 100);
	let one_page = {
		let mut w = writer(tiff_format(TiffCompression::None));
		w.add_page(&first).unwrap();
		w.spilled_bytes() as usize
	};
	let mut w = MultiPageWriter::new(
		tiff_format(TiffCompression::None),
		test_meta(),
		Box::new(MemSpill::with_limit(one_page + 10)),
	)
	.unwrap();
	w.add_page(&first).unwrap();
	let err = w.add_page(&raster(GREY, 8, 300, 200, 100)).unwrap_err();
	assert!(matches!(err, OutputError::DiskFull { .. }), "{err:?}");
	assert_eq!(w.page_count(), 1);
	let fs = mem();
	let target = SaveTarget {
		fs: &fs,
		dir: Path::new(DIR),
		create_missing: false,
	};
	let mut n = names(PagesMode::AllInOne, Format::Tiff);
	let saved = w.save_partial(&target, &mut n, 1).unwrap().unwrap();
	let bytes = fs.read(&saved.path).unwrap();
	let mut d = Decoder::new(Cursor::new(&bytes[..])).unwrap();
	assert_eq!(d.dimensions().unwrap(), (30, 20));
	assert!(!d.more_images());
}

#[test]
fn an_existing_file_is_never_replaced() {
	let fs = mem();
	fs.add_file("/scans/scan_2026-12-12_001.pdf", b"mine");
	let target = SaveTarget {
		fs: &fs,
		dir: Path::new(DIR),
		create_missing: false,
	};
	let mut n = names(PagesMode::AllInOne, Format::Pdf);
	let saved = three_page_writer(pdf_format())
		.finish_all(&target, &mut n, 1)
		.unwrap();
	assert_eq!(saved.name, "scan_2026-12-12_002.pdf");
	assert_eq!(fs.read("/scans/scan_2026-12-12_001.pdf").unwrap(), b"mine");
}

#[test]
fn another_program_taking_the_name_first_moves_to_the_next_one() {
	let fs = mem();
	fs.race_on_next_persist("/scans/scan_2026-12-12_001.tif");
	let target = SaveTarget {
		fs: &fs,
		dir: Path::new(DIR),
		create_missing: false,
	};
	let mut n = names(PagesMode::AllInOne, Format::Tiff);
	let saved = three_page_writer(tiff_format(TiffCompression::Lzw))
		.finish_all(&target, &mut n, 1)
		.unwrap();
	assert_eq!(saved.name, "scan_2026-12-12_002.tif");
	assert_eq!(
		fs.read("/scans/scan_2026-12-12_001.tif").unwrap(),
		b"someone else's file"
	);
	assert_eq!(fs.temp_count(), 0);
}

#[test]
fn a_missing_folder_is_made_when_asked_and_reported_when_not() {
	let fs = MemFs::new();
	let target = SaveTarget {
		fs: &fs,
		dir: Path::new("/new"),
		create_missing: false,
	};
	let mut n = names(PagesMode::AllInOne, Format::Pdf);
	let err = three_page_writer(pdf_format())
		.finish_all(&target, &mut n, 1)
		.unwrap_err();
	assert!(matches!(err, OutputError::DestinationMissing { .. }));
	let target = SaveTarget {
		fs: &fs,
		dir: Path::new("/new"),
		create_missing: true,
	};
	three_page_writer(pdf_format())
		.finish_all(&target, &mut n, 1)
		.unwrap();
	assert_eq!(fs.files().len(), 1);
}

#[test]
fn what_the_writer_refuses() {
	// JPEG and PNG hold one page.
	for f in [OutputFormat::JPEG, OutputFormat::PNG] {
		let err = MultiPageWriter::new(f, test_meta(), Box::new(MemSpill::new())).unwrap_err();
		assert!(matches!(err, OutputError::Encode { .. }));
	}
	let mut w = writer(pdf_format());
	// 16 bits in a PDF.
	assert!(w.add_page(&raster(GREY, 16, 8, 8, 100)).is_err());
	// A TIFF page in a PDF.
	let err = w
		.add_page_with(
			&raster(GREY, 8, 8, 8, 100),
			&PageOptions {
				encoding: Some(tiff_format(TiffCompression::None)),
				..PageOptions::default()
			},
		)
		.unwrap_err();
	assert!(matches!(
		err,
		OutputError::Encode {
			format: Format::Tiff,
			..
		}
	));
	assert_eq!(
		w.page_count(),
		0,
		"a refused page leaves the writer as it was"
	);
	// Nothing to write, and a page that is not there.
	let fs = mem();
	let target = SaveTarget {
		fs: &fs,
		dir: Path::new(DIR),
		create_missing: false,
	};
	let mut n = names(PagesMode::AllInOne, Format::Pdf);
	assert!(w.finish(&PagePlan::default(), &target, &mut n, 1).is_err());
	let mut w = writer(pdf_format());
	w.add_page(&raster(GREY, 8, 8, 8, 100)).unwrap();
	assert!(
		w.finish(&PagePlan::in_order([PageId(5)]), &target, &mut n, 1)
			.is_err()
	);
	assert!(fs.files().is_empty());
}

#[test]
fn rotations_add_up() {
	assert_eq!(Rotation::Cw90.then(Rotation::Cw270), Rotation::None);
	assert_eq!(Rotation::Cw180.then(Rotation::Cw180), Rotation::None);
	assert_eq!(Rotation::from_degrees(-90), Some(Rotation::Cw270));
	assert_eq!(Rotation::from_degrees(450), Some(Rotation::Cw90));
	assert_eq!(Rotation::from_degrees(45), None);
}

// ---------------------------------------------------------------- Naming

#[test]
fn naming_all_in_one_versus_a_file_a_page() {
	let fs = mem();
	let dir = Path::new(DIR);
	let one = names(PagesMode::AllInOne, Format::Pdf)
		.next_name(&fs, dir, 1)
		.unwrap()
		.name;
	assert_eq!(one, "scan_2026-12-12_001.pdf");
	// With the default template the counter tells the files apart, so there is no page suffix.
	let mut each = names(PagesMode::OnePerPage { pages: Some(3) }, Format::Jpeg);
	let got: Vec<String> = (1..=3)
		.map(|i| each.next_name(&fs, dir, i).unwrap().name)
		.collect();
	assert_eq!(
		got,
		[
			"scan_2026-12-12_001.jpg",
			"scan_2026-12-12_002.jpg",
			"scan_2026-12-12_003.jpg"
		]
	);
	// A template with neither {n} nor {i}: from two files up the page number is added (PLT-102).
	let plain = || NamePlan {
		template: Template::parse("scan").unwrap(),
		digits: 3,
		first_n: 1,
	};
	let mut known = job_names(
		PagesMode::OnePerPage { pages: Some(3) },
		plain(),
		ctx(),
		Format::Jpeg,
	);
	assert_eq!(known.next_name(&fs, dir, 2).unwrap().name, "scan_2.jpg");
	// A feeder that runs until empty does not know the count: the page number is always added (PLT-132).
	let mut feeder = job_names(
		PagesMode::OnePerPage { pages: None },
		plain(),
		ctx(),
		Format::Jpeg,
	);
	assert_eq!(feeder.next_name(&fs, dir, 1).unwrap().name, "scan_1.jpg");
	// One page known to be alone: no suffix.
	let mut alone = job_names(
		PagesMode::OnePerPage { pages: Some(1) },
		plain(),
		ctx(),
		Format::Jpeg,
	);
	assert_eq!(alone.next_name(&fs, dir, 1).unwrap().name, "scan.jpg");
	// A template with {i} places the number itself.
	let plan = NamePlan {
		template: Template::parse("doc_p{i}").unwrap(),
		digits: 3,
		first_n: 1,
	};
	let mut custom = job_names(
		PagesMode::OnePerPage { pages: None },
		plan,
		ctx(),
		Format::Tiff,
	);
	assert_eq!(custom.next_name(&fs, dir, 4).unwrap().name, "doc_p4.tif");
}

// ---------------------------------------------------------------- Many pages

#[test]
fn two_hundred_pages_in_each_format() {
	for (format, ext) in [
		(
			OutputFormat::Pdf {
				image: PdfImage::Lossless,
				quality: 90,
			},
			Format::Pdf,
		),
		(tiff_format(TiffCompression::Lzw), Format::Tiff),
	] {
		let mut w = writer(format);
		for i in 0..200u32 {
			// Every page a different size so the count and the order are visible.
			w.add_page(&raster(GREY, 8, 20 + i, 24, 100)).unwrap();
		}
		assert_eq!(w.page_count(), 200);
		let bytes = finish_bytes(w, &PagePlan::all(200), ext);
		match ext {
			Format::Pdf => {
				let pages = pdf_pages(&bytes);
				assert_eq!(pages.len(), 200);
				assert_eq!(int(&pages[199].image, b"Width"), 219);
			}
			_ => {
				let mut d = Decoder::new(Cursor::new(&bytes[..])).unwrap();
				let mut widths = vec![d.dimensions().unwrap().0];
				while d.more_images() {
					d.next_image().unwrap();
					widths.push(d.dimensions().unwrap().0);
				}
				assert_eq!(widths, (20..220).collect::<Vec<u32>>());
			}
		}
	}
}

// ---------------------------------------------------------------- Real disk and outside tools

fn squash(s: &str) -> String {
	s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn tool(name: &str) -> bool {
	std::process::Command::new(name).arg("-v").output().is_ok()
}

fn run(name: &str, args: &[&Path]) -> Option<String> {
	if !tool(name) {
		eprintln!("{name} is not installed; skipped");
		return None;
	}
	let out = std::process::Command::new(name)
		.args(args)
		.output()
		.unwrap();
	assert!(
		out.status.success(),
		"{name}: {}",
		String::from_utf8_lossy(&out.stderr)
	);
	Some(String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr))
}

fn real_job(format: OutputFormat, ext: Format, dir: &Path) -> (PathBuf, Vec<Raster>) {
	let rasters = vec![
		raster(RGB, 8, 124, 176, 150),
		raster(GREY, 8, 80, 48, 300),
		raster(GREY, 1, 100, 60, 600),
	];
	let spill = FileSpill::in_dir(dir).unwrap();
	let mut w = MultiPageWriter::new(format, test_meta(), Box::new(spill)).unwrap();
	for r in &rasters {
		w.add_page(r).unwrap();
	}
	let target = SaveTarget {
		fs: &RealFs,
		dir,
		create_missing: false,
	};
	let mut n = names(PagesMode::AllInOne, ext);
	let saved = w.finish_all(&target, &mut n, 1).unwrap();
	// Only the finished file is in the folder: no spill, no part file.
	assert_eq!(std::fs::read_dir(dir).unwrap().count(), 1);
	(saved.path, rasters)
}

#[test]
fn poppler_reads_the_pdf() {
	let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
	let (path, _) = real_job(pdf_format(), Format::Pdf, dir.path());
	let Some(info) = run("pdfinfo", &[&path]) else {
		return;
	};
	assert!(
		info.split_whitespace()
			.collect::<Vec<_>>()
			.join(" ")
			.contains("Pages: 3"),
		"{info}"
	);
	assert!(squash(&info).contains("Producer: Platen test"), "{info}");
	// Page 1: 124 px at 150 dpi is 59.52 pt wide; poppler rounds to 59.52 x 84.48.
	let one = run(
		"pdfinfo",
		&[
			Path::new("-f"),
			Path::new("1"),
			Path::new("-l"),
			Path::new("3"),
			&path,
		],
	)
	.unwrap();
	assert!(squash(&one).contains("59.52 x 84.48"), "{one}");
	assert!(squash(&one).contains("Page 2 size: 19.2 x 11.52"), "{one}");
	assert!(squash(&one).contains("Page 3 size: 12 x 7.2"), "{one}");
	let out = dir.path().join("page");
	run(
		"pdftoppm",
		&[
			Path::new("-png"),
			Path::new("-r"),
			Path::new("72"),
			&path,
			&out,
		],
	)
	.unwrap();
	for n in 1..=3 {
		assert!(
			dir.path().join(format!("page-{n}.png")).exists(),
			"page {n} rendered"
		);
	}
}

#[test]
fn libtiff_reads_the_tiff() {
	let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
	let (path, _) = real_job(
		tiff_format(TiffCompression::Deflate),
		Format::Tiff,
		dir.path(),
	);
	let Some(info) = run("tiffinfo", &[&path]) else {
		return;
	};
	assert_eq!(
		info.matches("TIFF Directory at offset").count(),
		3,
		"{info}"
	);
	assert!(
		info.contains("Image Width: 124 Image Length: 176"),
		"{info}"
	);
	assert!(info.contains("Resolution: 300, 300 pixels/inch"), "{info}");
	assert!(info.contains("Resolution: 600, 600 pixels/inch"), "{info}");
	assert!(info.contains("Page Number: 0-3"), "{info}");
	assert!(
		!info.to_lowercase().contains("warning") && !info.to_lowercase().contains("error"),
		"{info}"
	);
}
