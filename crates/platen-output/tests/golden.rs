// Byte-exact golden outputs.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Byte-exact golden outputs on small synthetic rasters. Set `UPDATE_GOLDENS=1` to rewrite them after a deliberate change
//! (for example a dependency upgrade), then read the diff.

mod common;

use std::path::PathBuf;

use common::{raster, test_meta};
use platen_core::ColourSpace;
use platen_output::{OutputFormat, PdfImage, PngCompression, TiffCompression, encode};

const GREY: ColourSpace = ColourSpace::Grey;
const RGB: ColourSpace = ColourSpace::Rgb;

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

fn tiff(compression: TiffCompression) -> OutputFormat {
	OutputFormat::Tiff { compression }
}

#[test]
fn goldens() {
	let m = test_meta();
	let rgb8 = raster(RGB, 8, 16, 12, 300);
	let grey8 = raster(GREY, 8, 16, 12, 300);
	let rgb16 = raster(RGB, 16, 16, 12, 300);
	let grey16 = raster(GREY, 16, 16, 12, 300);
	let bw = raster(GREY, 1, 20, 12, 600);

	check(
		"rgb8.q90.jpg",
		&encode(&rgb8, &OutputFormat::JPEG, &m).unwrap(),
	);
	check(
		"grey8.q50.jpg",
		&encode(&grey8, &OutputFormat::Jpeg { quality: 50 }, &m).unwrap(),
	);

	let png = |c| OutputFormat::Png { compression: c };
	check(
		"rgb8.balanced.png",
		&encode(&rgb8, &png(PngCompression::Balanced), &m).unwrap(),
	);
	check(
		"grey16.fast.png",
		&encode(&grey16, &png(PngCompression::Fast), &m).unwrap(),
	);
	check(
		"bw.smallest.png",
		&encode(&bw, &png(PngCompression::Smallest), &m).unwrap(),
	);

	check(
		"rgb8.none.tif",
		&encode(&rgb8, &tiff(TiffCompression::None), &m).unwrap(),
	);
	check(
		"rgb8.lzw.tif",
		&encode(&rgb8, &tiff(TiffCompression::Lzw), &m).unwrap(),
	);
	check(
		"rgb8.deflate.tif",
		&encode(&rgb8, &tiff(TiffCompression::Deflate), &m).unwrap(),
	);
	check(
		"rgb8.packbits.tif",
		&encode(&rgb8, &tiff(TiffCompression::PackBits), &m).unwrap(),
	);
	check(
		"rgb16.lzw.tif",
		&encode(&rgb16, &tiff(TiffCompression::Lzw), &m).unwrap(),
	);
	check(
		"bw.none.tif",
		&encode(&bw, &tiff(TiffCompression::None), &m).unwrap(),
	);
	check(
		"bw.packbits.tif",
		&encode(&bw, &tiff(TiffCompression::PackBits), &m).unwrap(),
	);
	check(
		"bw.lzw.tif",
		&encode(&bw, &tiff(TiffCompression::Lzw), &m).unwrap(),
	);
	check(
		"bw.deflate.tif",
		&encode(&bw, &tiff(TiffCompression::Deflate), &m).unwrap(),
	);

	check(
		"rgb8.auto.pdf",
		&encode(&rgb8, &OutputFormat::PDF, &m).unwrap(),
	);
	check(
		"rgb8.lossless.pdf",
		&encode(
			&rgb8,
			&OutputFormat::Pdf {
				image: PdfImage::Lossless,
				quality: 90,
			},
			&m,
		)
		.unwrap(),
	);
	check("bw.auto.pdf", &encode(&bw, &OutputFormat::PDF, &m).unwrap());
}

#[test]
fn encoding_is_repeatable() {
	let m = test_meta();
	let r = raster(RGB, 8, 40, 30, 300);
	for f in [
		OutputFormat::JPEG,
		OutputFormat::PNG,
		OutputFormat::TIFF,
		OutputFormat::PDF,
	] {
		assert_eq!(
			encode(&r, &f, &m).unwrap(),
			encode(&r, &f, &m).unwrap(),
			"{f:?}"
		);
	}
}
