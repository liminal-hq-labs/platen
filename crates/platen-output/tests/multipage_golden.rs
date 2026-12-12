// Byte-exact goldens for the multi-page writers.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Byte-exact multi-page files on tiny synthetic pages. `UPDATE_GOLDENS=1` rewrites them; read the diff after.

mod common;

use std::path::{Path, PathBuf};

use common::{raster, test_meta};
use platen_core::ColourSpace;
use platen_output::{
	Format, Kind, LocalDateTime, MemFs, MemSpill, MultiPageWriter, NameContext, NamePlan,
	OutputFormat, PageId, PageOptions, PagePlan, PagesMode, PdfImage, Rotation, SaveTarget,
	TiffCompression, job_names,
};

fn check(name: &str, bytes: &[u8]) {
	let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
		.join("tests/golden")
		.join(name);
	if std::env::var_os("UPDATE_GOLDENS").is_some() {
		std::fs::write(&path, bytes).unwrap();
		return;
	}
	let expected = std::fs::read(&path).unwrap_or_else(|e| {
		panic!(
			"{}: {e} (run with UPDATE_GOLDENS=1 to make it)",
			path.display()
		)
	});
	if expected != bytes {
		let at = expected
			.iter()
			.zip(bytes)
			.position(|(a, b)| a != b)
			.unwrap_or(expected.len().min(bytes.len()));
		panic!(
			"{name}: {} bytes expected, {} made; first difference at byte {at}",
			expected.len(),
			bytes.len()
		);
	}
}

/// Colour space, depth, width, height, dpi and an encoding for the page alone.
type PageSpec = (ColourSpace, u8, u32, u32, u32, Option<OutputFormat>);

fn build(
	format: OutputFormat,
	ext: Format,
	pages: &[PageSpec],
	plan: impl FnOnce(&mut PagePlan),
) -> Vec<u8> {
	let mut w = MultiPageWriter::new(format, test_meta(), Box::new(MemSpill::new())).unwrap();
	for &(space, depth, width, height, dpi, encoding) in pages {
		w.add_page_with(
			&raster(space, depth, width, height, dpi),
			&PageOptions {
				encoding,
				..PageOptions::default()
			},
		)
		.unwrap();
	}
	let mut plan_value = PagePlan::all(w.page_count());
	plan(&mut plan_value);
	let fs = MemFs::new();
	fs.add_dir("/g");
	let target = SaveTarget {
		fs: &fs,
		dir: Path::new("/g"),
		create_missing: false,
	};
	let ctx = NameContext {
		now: LocalDateTime::new(2026, 12, 12, 14, 3, 27),
		scanner: "Mock".to_owned(),
		kind: Kind::Document,
		dpi: 300,
	};
	let mut names = job_names(PagesMode::AllInOne, NamePlan::default(), ctx, ext);
	let saved = w.finish(&plan_value, &target, &mut names, 1).unwrap();
	fs.read(saved.path).unwrap()
}

#[test]
fn multipage_goldens() {
	const GREY: ColourSpace = ColourSpace::Grey;
	const RGB: ColourSpace = ColourSpace::Rgb;
	let lossless = Some(OutputFormat::Pdf {
		image: PdfImage::Lossless,
		quality: 90,
	});
	check(
		"multi.mixed.pdf",
		&build(
			OutputFormat::PDF,
			Format::Pdf,
			&[
				(RGB, 8, 16, 12, 300, None),
				(GREY, 8, 10, 14, 150, lossless),
				(GREY, 1, 20, 12, 600, None),
			],
			|plan| {
				plan.move_page(2, 0);
				plan.rotate(PageId(1), Rotation::Cw90);
			},
		),
	);
	let tiff = |c| Some(OutputFormat::Tiff { compression: c });
	check(
		"multi.mixed.tif",
		&build(
			OutputFormat::TIFF,
			Format::Tiff,
			&[
				(RGB, 8, 16, 12, 300, None),
				(GREY, 16, 10, 14, 150, tiff(TiffCompression::Deflate)),
				(GREY, 1, 20, 12, 600, tiff(TiffCompression::PackBits)),
				(RGB, 16, 9, 7, 200, tiff(TiffCompression::None)),
			],
			|plan| {
				plan.remove(PageId(3));
				plan.rotate(PageId(0), Rotation::Cw180);
			},
		),
	);
}
