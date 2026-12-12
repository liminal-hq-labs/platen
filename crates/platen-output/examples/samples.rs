// Writes one sample of every format from synthetic rasters, for the evidence folder.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! `cargo run -p platen-output --example samples -- <folder>` writes sample files through the real save path.

use std::path::PathBuf;

use platen_core::{ColourSpace, PageParams, Raster};
use platen_output::{
	Clock, FixedClock, Kind, LocalDateTime, Metadata, NameAllocator, NameContext, NamePlan,
	OutputFormat, PdfImage, PngCompression, RealFs, SaveTarget, Template, TiffCompression,
	save_raster,
};

fn picture(space: ColourSpace, depth: u8, w: u32, h: u32, dpi: u32) -> Raster {
	let params = PageParams {
		width: w,
		height: Some(h),
		space,
		depth,
		dpi,
	};
	let mut data = Vec::new();
	for y in 0..h {
		if depth == 1 {
			let mut row = vec![0u8; params.bytes_per_row()];
			for x in 0..w {
				let (dx, dy) = (x as i32 - w as i32 / 2, y as i32 - h as i32 / 2);
				let ring = (((dx * dx + dy * dy) as f64).sqrt() as u32 / 6).is_multiple_of(2);
				if ring || x < 3 || y < 3 || x + 3 >= w || y + 3 >= h {
					row[(x / 8) as usize] |= 0x80 >> (x % 8);
				}
			}
			data.extend(row);
			continue;
		}
		for x in 0..w {
			let rgb = [x * 255 / w, y * 255 / h, 255 - (x + y) * 255 / (w + h)];
			for c in 0..space.channels() {
				let v = if space == ColourSpace::Grey {
					(rgb[0] + rgb[1]) / 2
				} else {
					rgb[c]
				};
				if depth == 8 {
					data.push(v as u8);
				} else {
					data.extend(((v * 257) as u16).to_le_bytes());
				}
			}
		}
	}
	Raster::from_data(params, h, data).unwrap()
}

fn main() {
	let dir = PathBuf::from(std::env::args().nth(1).expect("a folder"));
	let clock = FixedClock(LocalDateTime::new(2026, 12, 12, 14, 3, 27));
	let meta = Metadata::platen().at(clock.now());
	let ctx = NameContext {
		now: clock.now(),
		scanner: "Mock Flatbed".into(),
		kind: Kind::Photo,
		dpi: 300,
	};
	let rgb = picture(ColourSpace::Rgb, 8, 300, 200, 300);
	let rgb16 = picture(ColourSpace::Rgb, 16, 300, 200, 300);
	let bw = picture(ColourSpace::Grey, 1, 300, 200, 600);
	let grey = picture(ColourSpace::Grey, 8, 300, 200, 150);
	let t = |c| OutputFormat::Tiff { compression: c };
	let jobs: Vec<(&str, &Raster, OutputFormat)> = vec![
		("rgb8 jpeg q90", &rgb, OutputFormat::JPEG),
		("grey8 jpeg q50", &grey, OutputFormat::Jpeg { quality: 50 }),
		(
			"rgb8 png",
			&rgb,
			OutputFormat::Png {
				compression: PngCompression::Balanced,
			},
		),
		("rgb16 png", &rgb16, OutputFormat::PNG),
		("bw png", &bw, OutputFormat::PNG),
		("rgb8 tiff lzw", &rgb, t(TiffCompression::Lzw)),
		("rgb16 tiff deflate", &rgb16, t(TiffCompression::Deflate)),
		("bw tiff packbits", &bw, t(TiffCompression::PackBits)),
		("bw tiff lzw", &bw, t(TiffCompression::Lzw)),
		("rgb8 pdf jpeg", &rgb, OutputFormat::PDF),
		(
			"rgb8 pdf lossless",
			&rgb,
			OutputFormat::Pdf {
				image: PdfImage::Lossless,
				quality: 90,
			},
		),
		("bw pdf", &bw, OutputFormat::PDF),
	];
	for (label, raster, format) in jobs {
		let template =
			Template::parse(&format!("sample_{{n}}_{}", label.replace(' ', "-"))).unwrap();
		let mut names = NameAllocator::new(
			NamePlan {
				template,
				digits: 2,
				first_n: 1,
			},
			ctx.clone(),
			1,
			format.format().extension(),
		);
		let target = SaveTarget {
			fs: &RealFs,
			dir: &dir,
			create_missing: true,
		};
		let saved = save_raster(&target, &mut names, 1, raster, &format, &meta).unwrap();
		println!("{} ({} bytes)", saved.name, saved.bytes);
	}
}
