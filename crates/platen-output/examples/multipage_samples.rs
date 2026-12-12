// Writes multi-page PDF and TIFF samples from synthetic pages, for the evidence folder.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! `cargo run -p platen-output --example multipage_samples -- <folder>` writes four multi-page files through the real writer
//! and save path: a PDF with mixed sizes, a PDF reordered and turned at finish, a TIFF with mixed depths and compressions and
//! a PDF saved part way as after a jam.

use std::path::PathBuf;

use platen_core::{ColourSpace, PageParams, Raster};
use platen_output::{
	FileSpill, Format, Kind, LocalDateTime, Metadata, MultiPageWriter, NameContext, NamePlan,
	OutputFormat, PageId, PageOptions, PagePlan, PagesMode, PdfImage, RealFs, Rotation, SaveTarget,
	Template, TiffCompression, job_names,
};

/// 3x5 digit shapes, one row a line.
const DIGITS: [[u8; 5]; 10] = [
	[7, 5, 5, 5, 7],
	[2, 6, 2, 2, 7],
	[7, 1, 7, 4, 7],
	[7, 1, 7, 1, 7],
	[5, 5, 7, 1, 1],
	[7, 4, 7, 1, 7],
	[7, 4, 7, 5, 7],
	[7, 1, 1, 1, 1],
	[7, 5, 7, 5, 7],
	[7, 5, 7, 1, 7],
];

/// A page with its number in big digits, a frame, a tick in the top left corner so a turn is visible, and a tint.
fn page(
	number: usize,
	space: ColourSpace,
	depth: u8,
	w: u32,
	h: u32,
	dpi: u32,
	tint: [u8; 3],
) -> Raster {
	let params = PageParams {
		width: w,
		height: Some(h),
		space,
		depth,
		dpi,
	};
	let scale = (w.min(h) / 8).max(2);
	let (dw, dh) = (3 * scale, 5 * scale);
	let (x0, y0) = ((w - dw) / 2, (h - dh) / 2);
	let ink = |x: u32, y: u32| -> bool {
		let edge = x < 3 || y < 3 || x + 3 >= w || y + 3 >= h;
		let tick = x < w / 6 && y < h / 6 && (x < 6 || y < 6);
		let digit = x >= x0 && x < x0 + dw && y >= y0 && y < y0 + dh && {
			let (cx, cy) = (((x - x0) / scale) as usize, ((y - y0) / scale) as usize);
			DIGITS[number % 10][cy] >> (2 - cx) & 1 == 1
		};
		edge || tick || digit
	};
	let mut data = Vec::new();
	for y in 0..h {
		if depth == 1 {
			let mut row = vec![0u8; params.bytes_per_row()];
			for x in 0..w {
				if ink(x, y) {
					row[(x / 8) as usize] |= 0x80 >> (x % 8);
				}
			}
			data.extend(row);
			continue;
		}
		for x in 0..w {
			let dark = ink(x, y);
			let channels = space.channels();
			for &t in tint.iter().take(channels) {
				let paper = 255 - u32::from(t) * (x + y) / (w + h) / 2;
				let v = if dark { 20 } else { paper } as u16;
				if depth == 8 {
					data.push(v as u8);
				} else {
					data.extend_from_slice(&(v * 257).to_le_bytes());
				}
			}
		}
	}
	Raster::from_data(params, h, data).unwrap()
}

fn main() {
	let dir: PathBuf = std::env::args_os()
		.nth(1)
		.map(PathBuf::from)
		.expect("usage: multipage_samples <folder>");
	std::fs::create_dir_all(&dir).unwrap();
	let now = LocalDateTime::new(2026, 12, 12, 14, 3, 27);
	let ctx = |dpi| NameContext {
		now,
		scanner: "Mock Office".to_owned(),
		kind: Kind::Document,
		dpi,
	};
	let plan_for = |name: &str| NamePlan {
		template: Template::parse(name).unwrap(),
		digits: 3,
		first_n: 1,
	};
	let target = SaveTarget {
		fs: &RealFs,
		dir: &dir,
		create_missing: false,
	};
	let meta = Metadata::platen().at(now);
	let new_writer = |format| {
		MultiPageWriter::new(
			format,
			meta.clone(),
			Box::new(FileSpill::in_dir(&dir).unwrap()),
		)
		.unwrap()
	};
	let colour = [60, 120, 200];

	// 1. PDF, mixed sizes and resolutions: a letter page, a postcard, a receipt strip and a black and white page.
	let mut w = new_writer(OutputFormat::PDF);
	w.add_page(&page(1, ColourSpace::Rgb, 8, 510, 660, 60, colour))
		.unwrap();
	w.add_page(&page(2, ColourSpace::Rgb, 8, 592, 400, 100, [200, 100, 40]))
		.unwrap();
	w.add_page(&page(3, ColourSpace::Grey, 8, 200, 640, 100, [0; 3]))
		.unwrap();
	w.add_page_with(
		&page(4, ColourSpace::Grey, 1, 850, 1100, 100, [0; 3]),
		&PageOptions {
			encoding: Some(OutputFormat::Pdf {
				image: PdfImage::Lossless,
				quality: 90,
			}),
			..PageOptions::default()
		},
	)
	.unwrap();
	let mut names = job_names(
		PagesMode::AllInOne,
		plan_for("mixed-sizes"),
		ctx(100),
		Format::Pdf,
	);
	println!(
		"{}",
		w.finish_all(&target, &mut names, 1).unwrap().path.display()
	);

	// 2. PDF, six pages scanned in order, then finished reordered with page 3 deleted and pages turned.
	let mut w = new_writer(OutputFormat::PDF);
	for n in 1..=6 {
		w.add_page(&page(n, ColourSpace::Rgb, 8, 340, 440, 100, colour))
			.unwrap();
	}
	let mut plan = PagePlan::in_order([
		PageId(5),
		PageId(0),
		PageId(1),
		PageId(2),
		PageId(4),
		PageId(3),
	]);
	plan.remove(PageId(2));
	plan.rotate(PageId(0), Rotation::Cw90);
	plan.rotate(PageId(4), Rotation::Cw180);
	let mut names = job_names(
		PagesMode::AllInOne,
		plan_for("reordered-6-1-2-5-4"),
		ctx(100),
		Format::Pdf,
	);
	println!(
		"{}",
		w.finish(&plan, &target, &mut names, 1)
			.unwrap()
			.path
			.display()
	);

	// 3. TIFF: 8-bit colour with LZW, 16-bit grey with Deflate, 1-bit with PackBits, 16-bit colour uncompressed.
	let tiff = |c| Some(OutputFormat::Tiff { compression: c });
	let mut w = new_writer(OutputFormat::TIFF);
	let opts = |c| PageOptions {
		encoding: tiff(c),
		..PageOptions::default()
	};
	w.add_page_with(
		&page(1, ColourSpace::Rgb, 8, 300, 400, 100, colour),
		&opts(TiffCompression::Lzw),
	)
	.unwrap();
	w.add_page_with(
		&page(2, ColourSpace::Grey, 16, 420, 300, 200, [0; 3]),
		&opts(TiffCompression::Deflate),
	)
	.unwrap();
	w.add_page_with(
		&page(3, ColourSpace::Grey, 1, 400, 520, 300, [0; 3]),
		&opts(TiffCompression::PackBits),
	)
	.unwrap();
	w.add_page_with(
		&page(4, ColourSpace::Rgb, 16, 260, 260, 150, [200, 100, 40]),
		&opts(TiffCompression::None),
	)
	.unwrap();
	let mut names = job_names(
		PagesMode::AllInOne,
		plan_for("mixed-depths"),
		ctx(100),
		Format::Tiff,
	);
	println!(
		"{}",
		w.finish_all(&target, &mut names, 1).unwrap().path.display()
	);

	// 4. A jam after the third page of a five page job: the three pages are saved.
	let mut w = new_writer(OutputFormat::PDF);
	for n in 1..=3 {
		w.add_page(&page(n, ColourSpace::Rgb, 8, 340, 440, 100, colour))
			.unwrap();
	}
	let mut names = job_names(
		PagesMode::AllInOne,
		plan_for("jam-after-3-of-5"),
		ctx(100),
		Format::Pdf,
	);
	println!(
		"{}",
		w.save_partial(&target, &mut names, 1)
			.unwrap()
			.unwrap()
			.path
			.display()
	);
}
