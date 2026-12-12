// Writes the WP-PLT-13 evidence pictures: detected rectangles over each glass, straighten and deskew.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! `cargo run --release -p platen-imaging --example evidence -- <folder>` writes PNGs of the mock
//! glass with the detected rectangles drawn over it, and before and after pictures of straighten
//! and deskew.

#![allow(missing_docs)]

#[path = "../tests/support/mod.rs"]
mod support;

use std::path::Path;

use platen_core::{ColourSpace, MM_PER_INCH, Raster};
use platen_imaging::{
	DetectedItem, Edge, PixelRect, Sensitivity, crop, deskew, detect, detect_document,
	estimate_skew, extract_selection,
};
use platen_output::{Metadata, OutputFormat, PngCompression, encode};
use support::{Glass, Item, mock_preview};

fn save(dir: &Path, name: &str, r: &Raster) {
	let bytes = encode(
		r,
		&OutputFormat::Png {
			compression: PngCompression::Balanced,
		},
		&Metadata::default(),
	)
	.unwrap();
	std::fs::write(dir.join(name), bytes).unwrap();
}

fn line(r: &mut Raster, a: (f64, f64), b: (f64, f64), rgb: [u8; 3]) {
	let n = ((b.0 - a.0).hypot(b.1 - a.1) * 2.0).ceil().max(1.0) as usize;
	let stride = r.params().bytes_per_row();
	for k in 0..=n {
		let t = k as f64 / n as f64;
		let (x, y) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
		for (dx, dy) in [(0, 0), (1, 0), (0, 1)] {
			let (px, py) = (x as i64 + dx, y as i64 + dy);
			if px >= 0 && py >= 0 && (px as u32) < r.width() && (py as u32) < r.height() {
				let i = py as usize * stride + px as usize * 3;
				r.data_mut()[i..i + 3].copy_from_slice(&rgb);
			}
		}
	}
}

fn draw(raster: &Raster, items: &[DetectedItem]) -> Raster {
	let mut out = raster.clone();
	let px = f64::from(raster.params().dpi) / MM_PER_INCH;
	for it in items {
		let c = it.corners().map(|(x, y)| (x * px, y * px));
		for i in 0..4 {
			line(&mut out, c[i], c[(i + 1) % 4], [255, 0, 200]);
		}
	}
	out
}

fn main() {
	let dir = std::env::args().nth(1).expect("a folder");
	let dir = Path::new(&dir);
	std::fs::create_dir_all(dir).unwrap();

	let glass = mock_preview(false);
	let items = detect(&glass, Sensitivity::Normal);
	save(dir, "01-mock-glass-detected.png", &draw(&glass, &items));
	println!("mock glass: {items:#?}");

	let page = mock_preview(true);
	let doc = detect_document(&page, Sensitivity::Normal).unwrap();
	save(dir, "02-mock-document-detected.png", &draw(&page, &[doc]));

	let lid = [236, 236, 233];
	let it = |cx, cy, w, h, angle, top, bottom| Item {
		cx,
		cy,
		w,
		h,
		angle,
		top,
		bottom,
	};
	let layouts = [
		Glass::new(
			lid,
			vec![
				it(55.0, 60.0, 80.0, 55.0, 3.0, [70, 120, 190], [235, 200, 140]),
				it(160.0, 62.0, 80.0, 55.0, -4.0, [40, 90, 50], [220, 230, 170]),
				it(55.0, 170.0, 80.0, 55.0, 9.0, [120, 50, 60], [240, 190, 170]),
				it(
					160.0,
					175.0,
					80.0,
					55.0,
					-15.0,
					[20, 20, 30],
					[120, 120, 140],
				),
			],
		),
		Glass::new(
			lid,
			vec![
				it(
					70.0,
					90.0,
					100.0,
					70.0,
					22.0,
					[190, 175, 150],
					[225, 215, 190],
				),
				it(
					150.0,
					230.0,
					85.6,
					54.0,
					-30.0,
					[200, 60, 50],
					[200, 60, 50],
				),
			],
		),
		Glass::new(
			[200, 190, 170],
			vec![it(
				110.0,
				150.0,
				120.0,
				90.0,
				-7.0,
				[230, 225, 215],
				[250, 245, 235],
			)],
		),
	];
	for (i, g) in layouts.iter().enumerate() {
		let r = g.render();
		save(
			dir,
			&format!("03-layout-{}-detected.png", i + 1),
			&draw(&r, &detect(&r, Sensitivity::Normal)),
		);
	}
	let mut wow = Glass::new(
		[242, 242, 240],
		vec![it(
			108.0,
			150.0,
			150.0,
			200.0,
			2.0,
			[250, 250, 248],
			[250, 250, 248],
		)],
	);
	wow.noise = 2;
	let r = wow.render();
	save(
		dir,
		"04-white-on-white-high.png",
		&draw(&r, &detect(&r, Sensitivity::High)),
	);

	// Straighten: the second mock photo, before (its bounding box on the glass) and after.
	let item = items.iter().find(|i| i.angle_deg < -8.0).unwrap();
	let sel = item.selection();
	let bb = sel.bounding_box();
	let px = 75.0 / MM_PER_INCH;
	let before = crop(
		&glass,
		PixelRect {
			x: (bb.x * px) as u32,
			y: (bb.y * px) as u32,
			w: (bb.w * px) as u32 + 1,
			h: (bb.h * px) as u32 + 1,
		},
	)
	.unwrap();
	save(dir, "05-straighten-before.png", &before);
	save(
		dir,
		"06-straighten-after.png",
		&extract_selection(&glass, &sel, (0.0, 0.0), Edge::Replicate).unwrap(),
	);

	// Deskew: the mock page cut out as detected, and a text page tilted 2.4 degrees.
	let doc_sel = doc.selection();
	let cut = extract_selection(&page, &doc_sel, (0.0, 0.0), Edge::WHITE).unwrap();
	save(dir, "07-mock-page-straightened.png", &cut);
	println!(
		"mock page residual after extraction: {:?}",
		estimate_skew(&cut, 5.0)
	);
	let _ = ColourSpace::Rgb;
	let tilted = tilted_text_page(2.4);
	let (level, sk) = deskew(&tilted, 6.0, 0.1, Edge::Colour([252, 252, 250]));
	println!("text page: {sk:?}");
	save(dir, "08-deskew-before.png", &tilted);
	save(dir, "09-deskew-after.png", &level);
}

fn tilted_text_page(skew: f64) -> Raster {
	let mut g = Glass::new([252, 252, 250], vec![]);
	g.w_mm = 160.0;
	g.h_mm = 200.0;
	let mut r = g.render();
	let (s, c) = skew.to_radians().sin_cos();
	let (cx, cy) = (f64::from(r.width()) / 2.0, f64::from(r.height()) / 2.0);
	let n = r.params().bytes_per_row();
	for y in 0..r.height() {
		for x in 0..r.width() {
			let (dx, dy) = (f64::from(x) - cx, f64::from(y) - cy);
			let (u, v) = (dx * c + dy * s + cx, -dx * s + dy * c + cy);
			let (line, frac) = ((v / 12.0).floor(), (v / 12.0).fract());
			let word = (u / 28.0).floor();
			let ink = (0.3..0.65).contains(&frac)
				&& (40.0..440.0).contains(&u)
				&& (2.0..40.0).contains(&line)
				&& (u / 28.0).fract() < 0.8
				&& ((word as i64 + line as i64) % 5 != 0);
			if ink {
				let i = y as usize * n + x as usize * 3;
				r.data_mut()[i..i + 3].copy_from_slice(&[30, 30, 34]);
			}
		}
	}
	r
}
