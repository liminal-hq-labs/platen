// Writes the WP-PLT-15 evidence pictures: before and after strips and the histogram.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! `cargo run --release -p platen-imaging --example adjust_evidence -- <folder>` writes strips of
//! the mock glass's photos and document page at neutral, Auto and manual overrides, each selection
//! measured and rendered on its own pixels, and a histogram chart.

#![allow(
	missing_docs,
	clippy::needless_range_loop,
	clippy::chunks_exact_to_as_chunks
)]

#[path = "../tests/support/mod.rs"]
mod support;

use std::path::Path;

use platen_core::{
	AdjustDefaults, Adjustments, ColourMode, ColourSpace, Raster, Rect, ResolvedAdjustments,
	Selection, SelectionAdjust, resolve,
};
use platen_imaging::{Cancel, Edge, Geometry, histogram, measure, measure_whole, render};
use platen_output::{Metadata, OutputFormat, PngCompression, encode};
use support::{mock_preview, mock_truth};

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

/// Places pictures side by side on a mid-grey strip with a gap.
fn row(pics: &[Raster]) -> Raster {
	let h = pics.iter().map(Raster::height).max().unwrap();
	let w: u32 = pics.iter().map(|p| p.width() + 8).sum::<u32>() + 8;
	let mut out = Raster::new(w, h + 16, ColourSpace::Rgb, 8, 75).unwrap();
	out.data_mut().fill(90);
	let stride = out.params().bytes_per_row();
	let mut x0 = 8u32;
	for p in pics {
		for y in 0..p.height() {
			let src = p.row(y);
			let o = (y + 8) as usize * stride + x0 as usize * 3;
			out.data_mut()[o..o + p.width() as usize * 3].copy_from_slice(src);
		}
		x0 += p.width() + 8;
	}
	out
}

fn stack(rows: &[Raster]) -> Raster {
	let w = rows.iter().map(Raster::width).max().unwrap();
	let h: u32 = rows.iter().map(Raster::height).sum();
	let mut out = Raster::new(w, h, ColourSpace::Rgb, 8, 75).unwrap();
	out.data_mut().fill(90);
	let stride = out.params().bytes_per_row();
	let mut y0 = 0usize;
	for r in rows {
		for y in 0..r.height() {
			let o = (y0 + y as usize) * stride;
			out.data_mut()[o..o + r.row(y).len()].copy_from_slice(r.row(y));
		}
		y0 += r.height() as usize;
	}
	out
}

fn render_sel(preview: &Raster, sel: &Selection, v: &ResolvedAdjustments) -> Raster {
	render(
		preview,
		&Geometry::Selection {
			selection: sel,
			origin_mm: (0.0, 0.0),
			edge: Edge::Replicate,
		},
		v,
		&Cancel::Never,
	)
	.unwrap()
}

fn main() {
	let dir = std::env::args()
		.nth(1)
		.expect("usage: adjust_evidence <folder>");
	let dir = Path::new(&dir);
	std::fs::create_dir_all(dir).unwrap();
	let defaults = AdjustDefaults {
		values: Adjustments::default(),
		auto: true,
	};

	let photos = mock_preview(false);
	let sels: Vec<Selection> = mock_truth(216.0, 297.0)
		.into_iter()
		.map(|(r, a)| Selection {
			angle_deg: a,
			..Selection::new(r)
		})
		.collect();
	let mut rows = Vec::new();
	for mode in 0..3 {
		let mut pics = Vec::new();
		for sel in &sels {
			let mut s = SelectionAdjust::from_defaults(&defaults);
			let m = measure(&photos, sel, (0.0, 0.0));
			let v = match mode {
				0 => ResolvedAdjustments::NEUTRAL,
				1 => resolve(&defaults, &s, Some(&m), &ColourMode::Colour),
				_ => {
					s.manual.brightness = Some(15);
					s.manual.contrast = Some(30);
					s.manual.saturation = Some(-40);
					s.manual.gamma = Some(1.3);
					resolve(&defaults, &s, Some(&m), &ColourMode::Colour)
				}
			};
			pics.push(render_sel(&photos, sel, &v));
		}
		rows.push(row(&pics));
	}
	save(dir, "photos-neutral-auto-manual.png", &stack(&rows));

	let page = mock_preview(true);
	let sel = Selection::new(Rect::new(0.0, 0.0, 216.0, 297.0));
	let m = measure_whole(&page);
	let mut doc_pics = Vec::new();
	let mut s = SelectionAdjust::from_defaults(&defaults);
	doc_pics.push(render_sel(&page, &sel, &ResolvedAdjustments::NEUTRAL));
	doc_pics.push(render_sel(
		&page,
		&sel,
		&resolve(&defaults, &s, Some(&m), &ColourMode::Colour),
	));
	s.manual.brightness = Some(-10);
	s.manual.contrast = Some(50);
	doc_pics.push(render_sel(
		&page,
		&sel,
		&resolve(&defaults, &s, Some(&m), &ColourMode::Colour),
	));
	let lineart = resolve(
		&defaults,
		&SelectionAdjust::default(),
		Some(&m),
		&ColourMode::Lineart,
	);
	let bw = render_sel(&page, &sel, &lineart).to_rgba8();
	let mut bwr = doc_pics[0].clone();
	for (i, p) in bw.chunks_exact(4).enumerate() {
		bwr.data_mut()[i * 3..i * 3 + 3].copy_from_slice(&p[..3]);
	}
	doc_pics.push(bwr);
	save(dir, "page-neutral-auto-manual-lineart.png", &row(&doc_pics));

	// Histograms of the first photo before and after Auto.
	let sel0 = &sels[1];
	let m0 = measure(&photos, sel0, (0.0, 0.0));
	let s0 = SelectionAdjust::from_defaults(&defaults);
	let before = render_sel(&photos, sel0, &ResolvedAdjustments::NEUTRAL);
	let after = render_sel(
		&photos,
		sel0,
		&resolve(&defaults, &s0, Some(&m0), &ColourMode::Colour),
	);
	let chart = |r: &Raster| {
		let h = histogram(r);
		let peak = h.iter().flatten().copied().max().unwrap().max(1) as f64;
		let mut out = Raster::new(256, 96, ColourSpace::Rgb, 8, 75).unwrap();
		for y in 0..96u32 {
			for x in 0..256u32 {
				let (c, ry) = ((y / 32) as usize, y % 32);
				let bar = (f64::from(h[c][x as usize]) / peak).sqrt() * 32.0;
				let mut px = [240u8; 3];
				if f64::from(31 - ry) < bar {
					px = [40, 40, 40];
					px[c] = 230;
				}
				let i = y as usize * 768 + x as usize * 3;
				out.data_mut()[i..i + 3].copy_from_slice(&px);
			}
		}
		out
	};
	save(
		dir,
		"histogram-before-after-auto.png",
		&row(&[chart(&before), chart(&after)]),
	);
	println!("wrote evidence to {}", dir.display());
}
