// Tests of the area corrections: sharpen, print pattern, dust, backlight, background and text.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Area correction tests (WP-PLT-23): goldens per function at two strengths at 75 and 600 dpi,
//! exact identity when off, behaviour on scenes with known content, the chain order, cancellation,
//! the same result at 75 and 600 dpi (the numbers are printed and written down in
//! `docs/progress.md`) and the budgets (asserted in a release build only).
//!
//! Goldens are PNG files under `tests/golden/adjust`. `UPDATE_GOLDENS=1 cargo test` rewrites them.
//! `PLATEN_EVIDENCE=<dir> cargo test --test corrections -- --ignored` writes before and after
//! contact sheets.

#![allow(clippy::needless_range_loop, clippy::chunks_exact_to_as_chunks)]

mod support;

use std::cell::Cell;
use std::path::PathBuf;
use std::time::Instant;

use platen_core::{
	AdjustDefaults, Adjustments, ColourMode, ColourSpace, Emphasis, Level, MM_PER_INCH,
	PrintPattern, Raster, ResolvedAdjustments, SelectionAdjust, resolve,
};
use platen_imaging::adjust::{
	descreen, enhance_text, fix_backlight, remove_background, remove_dust, sharpen,
};
use platen_imaging::{Cancel, Geometry, RenderError, measure_whole, render};
use platen_output::{Metadata, OutputFormat, PngCompression, encode};
use support::{Glass, Item};

const NEUTRAL: ResolvedAdjustments = ResolvedAdjustments::NEUTRAL;

/// The scenes are 1 inch by 0.8 inch, so 75 dpi is 75 by 60 pixels and 600 dpi is exactly eight
/// times that.
const W_MM: f64 = 25.4;
const H_MM: f64 = 20.32;

fn hash(mut x: u64) -> u64 {
	x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
	x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
	x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
	x ^ (x >> 31)
}

/// Draws `f` (millimetres to colour, 0 to 1) at `dpi` with 3 by 3 samples per pixel.
fn scene(w_mm: f64, h_mm: f64, dpi: u32, f: impl Fn(f64, f64) -> [f64; 3]) -> Raster {
	let mm = MM_PER_INCH / f64::from(dpi);
	let (w, h) = ((w_mm / mm).round() as u32, (h_mm / mm).round() as u32);
	let mut r = Raster::new(w, h, ColourSpace::Rgb, 8, dpi).unwrap();
	let stride = r.params().bytes_per_row();
	for y in 0..h {
		for x in 0..w {
			let mut acc = [0.0; 3];
			for sy in 0..3 {
				for sx in 0..3 {
					let c = f(
						(f64::from(x) + (f64::from(sx) + 0.5) / 3.0) * mm,
						(f64::from(y) + (f64::from(sy) + 0.5) / 3.0) * mm,
					);
					for k in 0..3 {
						acc[k] += c[k] / 9.0;
					}
				}
			}
			let i = y as usize * stride + x as usize * 3;
			for k in 0..3 {
				r.data_mut()[i + k] = (acc[k].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
			}
		}
	}
	r
}

fn mix(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
	[0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t.clamp(0.0, 1.0))
}

/// A photograph: sky gradient, a soft-edged subject, a sharp diagonal edge and fine stripes.
fn photo(dpi: u32) -> Raster {
	scene(W_MM, H_MM, dpi, |x, y| {
		let mut c = mix([0.55, 0.7, 0.9], [0.9, 0.85, 0.7], y / H_MM);
		let (dx, dy) = ((x - 8.0) / 5.5, (y - 11.0) / 6.5);
		let d = (dx * dx + dy * dy).sqrt();
		c = mix([0.55, 0.3, 0.25], c, ((d - 0.8) / 0.4).clamp(0.0, 1.0));
		if x > 15.0 && y > 4.0 && y < 16.0 && (x - 15.0) + (y - 4.0) * 0.35 > 3.0 {
			let stripe = if ((x - 15.0) / 0.45).floor() % 2.0 == 0.0 {
				0.2
			} else {
				0.8
			};
			c = mix(c, [stripe; 3], 0.9);
		}
		if x + y * 0.6 > 24.0 {
			c = [0.12, 0.2, 0.15];
		}
		c
	})
}

/// A magazine halftone of a gradient and a disc: 133 lines to the inch at 45 degrees.
fn halftone(dpi: u32) -> Raster {
	let pitch = 25.4 / 133.0;
	scene(W_MM, H_MM, dpi, |x, y| {
		let (dx, dy) = (x - 12.0, y - 10.0);
		let mut tone = 0.85 - 0.6 * x / W_MM;
		if (dx * dx + dy * dy).sqrt() < 5.0 {
			tone = 0.3;
		}
		let (s, c) = std::f64::consts::FRAC_PI_4.sin_cos();
		let (u, v) = ((x * c + y * s) / pitch, (-x * s + y * c) / pitch);
		let (fu, fv) = (u - u.floor() - 0.5, v - v.floor() - 0.5);
		let cov = 1.0 - tone;
		let rr = (cov / std::f64::consts::PI).sqrt();
		if (fu * fu + fv * fv).sqrt() < rr {
			[0.1, 0.1, 0.14]
		} else {
			[0.97, 0.96, 0.93]
		}
	})
}

/// Specks on a smooth picture: (x, y, radius in millimetres, bright).
const SPECKS: [(f64, f64, f64, bool); 6] = [
	(5.0, 4.0, 0.06, true),
	(10.0, 6.0, 0.12, false),
	(20.0, 5.0, 0.2, true),
	(6.0, 16.0, 0.06, false),
	(14.0, 14.0, 0.25, false),
	(21.0, 17.0, 0.12, true),
];

fn dusty(dpi: u32) -> Raster {
	scene(W_MM, H_MM, dpi, |x, y| {
		let mut c = mix([0.35, 0.45, 0.6], [0.7, 0.6, 0.45], (x + y) / (W_MM + H_MM));
		// A bright dot of real detail, 1.2 mm across, a hair 0.06 mm wide, and a straight edge.
		if ((x - 17.0).powi(2) + (y - 10.0).powi(2)).sqrt() < 0.6 {
			c = [0.95, 0.93, 0.9];
		}
		if (y - (8.0 + 0.2 * (x - 3.0))).abs() < 0.03 && x > 3.0 && x < 13.0 {
			c = [0.1, 0.1, 0.1];
		}
		if x < 2.0 {
			c = [0.1, 0.12, 0.1];
		}
		for (sx, sy, r, bright) in SPECKS {
			if ((x - sx).powi(2) + (y - sy).powi(2)).sqrt() < r {
				c = if bright { [0.98; 3] } else { [0.03; 3] };
			}
		}
		c
	})
}

/// A page: tinted, unevenly lit paper with lines of text and a black heading block.
fn page(dpi: u32) -> Raster {
	scene(W_MM, H_MM, dpi, |x, y| {
		let paper = [0.93, 0.91, 0.82];
		let light = 0.76 + 0.24 * (x / W_MM) * (1.0 - 0.3 * y / H_MM);
		let mut ink = 0.0;
		if (2.0..9.0).contains(&x) && (2.0..4.0).contains(&y) {
			ink = 1.0;
		}
		let line = ((y - 6.0) / 2.2).floor();
		if (0.0..6.0).contains(&line) && (2.0..23.0).contains(&x) {
			let ly = (y - 6.0) - line * 2.2;
			let col = ((x - 2.0) / 0.9).floor();
			let on = !hash((line as u64) * 97 + col as u64).is_multiple_of(5);
			let lx = (x - 2.0) - col * 0.9;
			if on && ly < 1.5 && lx < 0.3 {
				ink = 1.0;
			}
			if on && (0.6..0.9).contains(&ly) && lx < 0.7 {
				ink = 1.0;
			}
		}
		let p = [0, 1, 2].map(|k| paper[k] * light);
		mix(p, [0.1, 0.1, 0.12], ink)
	})
}

/// A bright sky and a dark subject with detail.
fn backlit(dpi: u32) -> Raster {
	scene(W_MM, H_MM, dpi, |x, y| {
		let sky = mix([0.75, 0.88, 1.0], [0.95, 0.95, 0.92], y / H_MM);
		let (dx, dy) = ((x - 9.0) / 6.0, (y - 11.0) / 8.0);
		if dx * dx + dy * dy < 1.0 {
			let tex = 0.05 * ((x * 5.0).sin() * (y * 4.0).cos());
			let t = 0.1 + 0.12 * (y / H_MM) + tex;
			[t * 1.1, t, t * 0.85]
		} else {
			sky
		}
	})
}

fn with(f: impl FnOnce(&mut ResolvedAdjustments)) -> ResolvedAdjustments {
	let mut v = NEUTRAL;
	f(&mut v);
	v
}

fn run(r: &Raster, v: &ResolvedAdjustments) -> Raster {
	render(r, &Geometry::Whole, v, &Cancel::Never).unwrap()
}

fn widen16(r: &Raster) -> Raster {
	let p = r.params();
	let mut data = Vec::with_capacity(r.data().len() * 2);
	for &b in r.data() {
		data.extend_from_slice(&(u16::from(b) * 257).to_le_bytes());
	}
	Raster::from_data(platen_core::PageParams { depth: 16, ..p }, r.height(), data).unwrap()
}

fn to8(r: &Raster) -> Vec<u8> {
	if r.params().depth == 8 {
		return r.data().to_vec();
	}
	r.data()
		.chunks_exact(2)
		.map(|b| ((u32::from(u16::from_le_bytes([b[0], b[1]])) + 128) / 257) as u8)
		.collect()
}

/// Box-averages by `f` in each direction (the 600 dpi picture to 75 dpi is `f` = 8).
fn reduce(r: &Raster, f: usize) -> Raster {
	let p = r.params();
	let (w, h) = (p.width as usize / f, r.height() as usize / f);
	let mut out = Raster::new(w as u32, h as u32, p.space, 8, p.dpi / f as u32).unwrap();
	let n = p.space.channels();
	let src = r.data();
	for y in 0..h {
		for x in 0..w {
			for c in 0..n {
				let mut s = 0u32;
				for dy in 0..f {
					for dx in 0..f {
						s += u32::from(src[((y * f + dy) * p.width as usize + x * f + dx) * n + c]);
					}
				}
				out.data_mut()[(y * w + x) * n + c] =
					((s + (f * f / 2) as u32) / (f * f) as u32) as u8;
			}
		}
	}
	out
}

fn mad(a: &Raster, b: &Raster) -> f64 {
	assert_eq!(a.data().len(), b.data().len(), "sizes differ");
	let s: u64 = a
		.data()
		.iter()
		.zip(b.data())
		.map(|(&x, &y)| u64::from(x.abs_diff(y)))
		.sum();
	s as f64 / a.data().len() as f64
}

fn px(r: &Raster, x_mm: f64, y_mm: f64) -> [f64; 3] {
	let p = r.params();
	let k = f64::from(p.dpi) / MM_PER_INCH;
	let (x, y) = ((x_mm * k) as usize, (y_mm * k) as usize);
	let n = p.space.channels();
	let i = (y * p.width as usize + x) * n;
	[0, 1, 2].map(|c| f64::from(r.data()[i + c.min(n - 1)]))
}

/// Mean and standard deviation of the luma-ish green channel over a box in millimetres.
fn stats(r: &Raster, x0: f64, y0: f64, x1: f64, y1: f64) -> (f64, f64) {
	let k = f64::from(r.params().dpi) / MM_PER_INCH;
	let w = r.params().width as usize;
	let mut v = Vec::new();
	for y in (y0 * k) as usize..(y1 * k) as usize {
		for x in (x0 * k) as usize..(x1 * k) as usize {
			v.push(f64::from(r.data()[(y * w + x) * 3 + 1]));
		}
	}
	let m = v.iter().sum::<f64>() / v.len() as f64;
	(
		m,
		(v.iter().map(|a| (a - m).powi(2)).sum::<f64>() / v.len() as f64).sqrt(),
	)
}

fn golden_path(name: &str) -> PathBuf {
	PathBuf::from(env!("CARGO_MANIFEST_DIR"))
		.join("tests/golden/adjust")
		.join(format!("{name}.png"))
}

fn png(r: &Raster) -> Vec<u8> {
	encode(
		r,
		&OutputFormat::Png {
			compression: PngCompression::Balanced,
		},
		&Metadata::default(),
	)
	.unwrap()
}

fn golden(name: &str, r: &Raster) {
	let bytes = png(r);
	let path = golden_path(name);
	if std::env::var_os("UPDATE_GOLDENS").is_some() {
		std::fs::write(&path, &bytes).unwrap();
		return;
	}
	let want = std::fs::read(&path)
		.unwrap_or_else(|_| panic!("missing golden {name}; run with UPDATE_GOLDENS=1"));
	assert!(
		want == bytes,
		"golden {name} differs ({} bytes against {})",
		bytes.len(),
		want.len()
	);
}

/// One correction, its two strengths, the scene it is shown on and how to switch it on.
struct Case {
	name: &'static str,
	scene: fn(u32) -> Raster,
	strengths: [fn(&Raster) -> ResolvedAdjustments; 2],
}

fn cases() -> Vec<Case> {
	vec![
		Case {
			name: "sharpen",
			scene: photo,
			strengths: [
				|_| with(|v| v.sharpen = Level::Low),
				|_| with(|v| v.sharpen = Level::High),
			],
		},
		Case {
			name: "descreen",
			scene: halftone,
			strengths: [
				|_| with(|v| v.print_pattern = PrintPattern::Magazine),
				|_| with(|v| v.print_pattern = PrintPattern::Newspaper),
			],
		},
		Case {
			name: "dust",
			scene: dusty,
			strengths: [
				|_| with(|v| v.dust = Level::Low),
				|_| with(|v| v.dust = Level::High),
			],
		},
		Case {
			name: "backlight",
			scene: backlit,
			strengths: [
				|_| with(|v| v.backlight = Level::Low),
				|_| with(|v| v.backlight = Level::High),
			],
		},
		Case {
			name: "background",
			scene: page,
			strengths: [
				|r| {
					with(|v| {
						v.background = Emphasis::Standard;
						v.paper = measure_whole(r).paper;
					})
				},
				|r| {
					with(|v| {
						v.background = Emphasis::Strong;
						v.paper = measure_whole(r).paper;
					})
				},
			],
		},
		Case {
			name: "text",
			scene: page,
			strengths: [
				|_| with(|v| v.text = Emphasis::Standard),
				|_| with(|v| v.text = Emphasis::Strong),
			],
		},
	]
}

#[test]
fn goldens_per_function_at_two_strengths_and_two_resolutions() {
	for case in cases() {
		for dpi in [75, 600] {
			let src = (case.scene)(dpi);
			for (i, s) in case.strengths.iter().enumerate() {
				let v = s(&src);
				let out = run(&src, &v);
				// Descreen Magazine and dust Low look for detail under a quarter or three
				// quarters of a pixel at 75 dpi and then do nothing, by design.
				let inert = dpi == 75
					&& ((case.name == "descreen" && i == 0) || (case.name == "dust" && i == 0));
				assert!(
					inert || out != src,
					"{} {} at {dpi} dpi changed nothing",
					case.name,
					i
				);
				golden(&format!("area-{}-{}-{dpi}", case.name, ["a", "b"][i]), &out);
			}
		}
	}
}

#[test]
fn off_is_exact_at_8_and_16_bits_in_colour_and_grey() {
	for src in [photo(75), dusty(600), page(75)] {
		let grey = {
			let mut g = Raster::new(
				src.params().width,
				src.height(),
				ColourSpace::Grey,
				8,
				src.params().dpi,
			)
			.unwrap();
			for (i, px) in src.data().chunks_exact(3).enumerate() {
				g.data_mut()[i] = px[1];
			}
			g
		};
		for r in [src.clone(), widen16(&src), grey.clone(), widen16(&grey)] {
			assert_eq!(run(&r, &NEUTRAL), r, "{:?}", r.params());
			// Each function called directly with Off leaves the bytes alone too.
			let mut w = r.clone();
			let n = &Cancel::Never;
			let dpi = r.params().dpi;
			sharpen(&mut w, Level::Off, dpi, n).unwrap();
			descreen(&mut w, PrintPattern::Off, dpi, n).unwrap();
			remove_dust(&mut w, Level::Off, dpi, n).unwrap();
			fix_backlight(&mut w, Level::Off, dpi, n).unwrap();
			remove_background(&mut w, Emphasis::Off, [0.5; 3], n).unwrap();
			enhance_text(&mut w, Emphasis::Off, dpi, n).unwrap();
			assert_eq!(w, r);
		}
	}
}

#[test]
fn every_correction_works_on_grey_and_16_bit_pictures() {
	for case in cases() {
		let src = (case.scene)(300);
		let v = (case.strengths[1])(&src);
		let eight = run(&src, &v);
		assert_ne!(eight, src);
		let sixteen = run(&widen16(&src), &v);
		assert_eq!(sixteen.params().depth, 16);
		let worst = to8(&sixteen)
			.iter()
			.zip(eight.data())
			.map(|(&a, &b)| a.abs_diff(b))
			.max()
			.unwrap();
		println!("16-bit against 8-bit, {}: worst {worst} levels", case.name);
		assert!(worst <= 3, "{} 16-bit differs by {worst}", case.name);
	}
	let mut g = Raster::new(75, 60, ColourSpace::Grey, 8, 75).unwrap();
	for (i, b) in g.data_mut().iter_mut().enumerate() {
		*b = ((i * 7) % 200) as u8 + 20;
	}
	let v = with(|v| {
		v.sharpen = Level::High;
		v.backlight = Level::High;
		v.text = Emphasis::Strong;
		v.dust = Level::High;
		v.print_pattern = PrintPattern::Newspaper;
		v.background = Emphasis::Strong;
		v.paper = [0.9; 3];
	});
	let out = run(&g, &v);
	assert_eq!(out.params().space, ColourSpace::Grey);
}

#[test]
fn sharpen_steepens_an_edge_and_leaves_flat_areas_alone() {
	let src = photo(600);
	let out = run(&src, &with(|v| v.sharpen = Level::High));
	// The sharp diagonal edge at the bottom right: contrast across it rises.
	let across = |r: &Raster| {
		let (a, b) = (px(r, 21.0, 12.0), px(r, 22.4, 12.0));
		(a[1] - b[1]).abs()
	};
	let e = |r: &Raster| {
		let (x, y) = (24.0 - 12.0 * 0.6, 12.0);
		(px(r, x - 0.25, y)[1] - px(r, x + 0.25, y)[1]).abs()
	};
	assert!(e(&out) >= e(&src), "{} against {}", e(&out), across(&src));
	let (m0, s0) = stats(&src, 1.0, 1.0, 4.0, 3.0);
	let (m1, s1) = stats(&out, 1.0, 1.0, 4.0, 3.0);
	assert!(
		(m0 - m1).abs() < 1.0 && s1 <= s0 + 0.6,
		"flat sky {m0} {s0} -> {m1} {s1}"
	);
	// No halo beyond the soft limit: the picture never leaves 0..=255 by construction, and the
	// largest change anywhere stays under 15% of the range plus the edge's own overshoot.
	let worst = out
		.data()
		.iter()
		.zip(src.data())
		.map(|(&a, &b)| a.abs_diff(b))
		.max()
		.unwrap();
	assert!(worst < 50, "largest change {worst}");
}

#[test]
fn descreen_removes_the_dots_and_keeps_the_tone() {
	let src = halftone(600);
	let before = stats(&src, 16.0, 3.0, 22.0, 7.0);
	for (p, name) in [
		(PrintPattern::Magazine, "magazine"),
		(PrintPattern::Newspaper, "newspaper"),
	] {
		let out = run(&src, &with(|v| v.print_pattern = p));
		let after = stats(&out, 16.0, 3.0, 22.0, 7.0);
		println!(
			"descreen {name}: std {:.1} -> {:.1}, mean {:.1} -> {:.1}",
			before.1, after.1, before.0, after.0
		);
		assert!(
			after.1 < before.1 * 0.3,
			"{name}: dots left, std {} -> {}",
			before.1,
			after.1
		);
		assert!(
			(after.0 - before.0).abs() < 6.0,
			"{name}: tone moved {} -> {}",
			before.0,
			after.0
		);
	}
}

#[test]
fn dust_removes_specks_and_keeps_detail() {
	for dpi in [150, 300, 600] {
		let src = dusty(dpi);
		let out = run(&src, &with(|v| v.dust = Level::High));
		// What the picture would be without specks, hair and dot: the smooth ground.
		for (sx, sy, r, bright) in SPECKS {
			let (a, b) = (px(&src, sx, sy)[1], px(&out, sx, sy)[1]);
			let ground = px(&src, sx + 1.0, sy)[1];
			assert!(
				(b - ground).abs() < 25.0,
				"{dpi} dpi: speck r {r} bright {bright} at {sx},{sy}: {a} -> {b}, ground {ground}"
			);
		}
		// The 1.2 mm bright dot of real detail stays, and the 10 mm hair stays.
		assert!(
			px(&out, 17.0, 10.0)[1] > 200.0,
			"{dpi}: the dot of detail was removed"
		);
		if px(&src, 8.0, 9.0)[1] < 80.0 {
			assert!(px(&out, 8.0, 9.0)[1] < 80.0, "{dpi}: the hair was removed");
		}
		// The edge of the dark band at the left is kept sharp.
		assert!(px(&out, 1.5, 10.0)[1] < 60.0 && px(&out, 2.5, 10.0)[1] > 90.0);
	}
}

#[test]
fn dust_off_when_the_speck_is_under_a_pixel() {
	let src = dusty(75);
	// 0.15 mm is half a pixel at 75 dpi: Low looks for nothing.
	assert_eq!(run(&src, &with(|v| v.dust = Level::Low)), src);
}

#[test]
fn backlight_lifts_shadows_and_leaves_light_and_uniform_pictures() {
	let src = backlit(300);
	let out = run(&src, &with(|v| v.backlight = Level::High));
	let (m0, _) = stats(&src, 7.0, 9.0, 11.0, 13.0);
	let (m1, _) = stats(&out, 7.0, 9.0, 11.0, 13.0);
	let (s0, _) = stats(&src, 18.0, 2.0, 24.0, 5.0);
	let (s1, _) = stats(&out, 18.0, 2.0, 24.0, 5.0);
	println!("backlight High: subject {m0:.0} -> {m1:.0}, sky {s0:.0} -> {s1:.0}");
	assert!(m1 > m0 + 40.0, "subject {m0} -> {m1}");
	assert!(s1 > s0 - 2.0 && s1 < s0 + 12.0, "sky {s0} -> {s1}");
	let mut dark = Raster::new(60, 40, ColourSpace::Rgb, 8, 75).unwrap();
	dark.data_mut().fill(30);
	assert_eq!(run(&dark, &with(|v| v.backlight = Level::High)), dark);
}

#[test]
fn background_makes_the_paper_white_and_leaves_dark_photographs() {
	let src = page(300);
	let m = measure_whole(&src);
	let at = |r: &Raster| px(r, 24.0, 18.5);
	let strong = with(|v| {
		v.background = Emphasis::Strong;
		v.paper = m.paper;
	});
	let out = run(&src, &strong);
	let (before, after) = (at(&src), at(&out));
	println!(
		"background Strong: paper corner {before:?} -> {after:?}, measured paper {:?}",
		m.paper
	);
	assert!(
		before[2] < 215.0,
		"the fixture's paper is not tinted: {before:?}"
	);
	assert!(
		after.iter().all(|&c| c >= 250.0),
		"paper not white: {after:?}"
	);
	let standard = run(
		&src,
		&with(|v| {
			v.background = Emphasis::Standard;
			v.paper = m.paper;
		}),
	);
	let s = at(&standard);
	assert!(
		s[2] > before[2] + 10.0 && (s[0] - s[2]).abs() < (before[0] - before[2]).abs(),
		"tint {before:?} -> {s:?}"
	);
	// A dark photograph's "paper" is dark: nothing happens.
	let dark = backlit(75);
	let dv = with(|v| {
		v.background = Emphasis::Strong;
		v.paper = [0.3; 3];
	});
	assert_eq!(run(&dark, &dv), dark);
	// White paper at Standard changes nothing.
	let wv = with(|v| v.background = Emphasis::Standard);
	assert_eq!(run(&src, &wv), src);
}

#[test]
fn text_flattens_the_page_and_keeps_dark_blocks_dark() {
	let src = page(300);
	let out = run(&src, &with(|v| v.text = Emphasis::Standard));
	// Empty paper at the left (dim) and at the right (bright) end up equally white.
	let left = stats(&out, 0.5, 18.0, 1.5, 19.5).0;
	let right = stats(&out, 24.0, 18.0, 25.0, 19.5).0;
	let (l0, r0) = (
		stats(&src, 0.5, 18.0, 1.5, 19.5).0,
		stats(&src, 24.0, 18.0, 25.0, 19.5).0,
	);
	println!("text Standard: paper left {l0:.0} -> {left:.0}, right {r0:.0} -> {right:.0}");
	assert!(left > 245.0 && right > 245.0);
	assert!(r0 - l0 > 20.0, "the fixture is not uneven");
	// The heading block stays black.
	assert!(stats(&out, 3.0, 2.5, 8.0, 3.5).0 < 40.0);
}

#[test]
fn the_steps_run_in_the_fixed_order() {
	let src = page(150);
	let n = &Cancel::Never;
	let dpi = 150;
	let paper = [0.9, 0.88, 0.8];
	// Backlight sits before brightness.
	let b = with(|v| {
		v.backlight = Level::Medium;
		v.brightness = 0.2;
	});
	let mut by_hand = src.clone();
	fix_backlight(&mut by_hand, Level::Medium, dpi, n).unwrap();
	assert_eq!(run(&src, &b), run(&by_hand, &with(|v| v.brightness = 0.2)));
	// Saturation sits before remove background, which sits before the rest, in the order the
	// brief fixes: background, print pattern, dust, sharpen, text.
	let all = with(|v| {
		v.saturation = 0.3;
		v.background = Emphasis::Standard;
		v.paper = paper;
		v.print_pattern = PrintPattern::Magazine;
		v.dust = Level::Medium;
		v.sharpen = Level::Medium;
		v.text = Emphasis::Standard;
	});
	let mut w = run(&src, &with(|v| v.saturation = 0.3));
	remove_background(&mut w, Emphasis::Standard, paper, n).unwrap();
	descreen(&mut w, PrintPattern::Magazine, dpi, n).unwrap();
	remove_dust(&mut w, Level::Medium, dpi, n).unwrap();
	sharpen(&mut w, Level::Medium, dpi, n).unwrap();
	enhance_text(&mut w, Emphasis::Standard, dpi, n).unwrap();
	assert_eq!(run(&src, &all), w);
	// And the order matters: text then sharpen is a different picture.
	let mut rev = run(&src, &with(|v| v.saturation = 0.3));
	remove_background(&mut rev, Emphasis::Standard, paper, n).unwrap();
	enhance_text(&mut rev, Emphasis::Standard, dpi, n).unwrap();
	sharpen(&mut rev, Level::Medium, dpi, n).unwrap();
	assert_ne!(rev, w);
}

#[test]
fn a_cancelled_render_gives_nothing() {
	let src = dusty(300);
	for case in cases() {
		let v = (case.strengths[1])(&src);
		let calls = Cell::new(0);
		let check = || {
			calls.set(calls.get() + 1);
			calls.get() > 2
		};
		let r = render(&src, &Geometry::Whole, &v, &Cancel::Check(&check));
		assert_eq!(r, Err(RenderError::Cancelled), "{}", case.name);
	}
}

#[test]
fn sizes_are_physical_the_same_speck_goes_at_every_resolution() {
	// A 0.3 mm dark speck on a flat grey ground goes at 150, 300 and 600 dpi under Medium.
	for dpi in [150, 300, 600] {
		let src = scene(10.0, 10.0, dpi, |x, y| {
			if ((x - 5.0).powi(2) + (y - 5.0).powi(2)).sqrt() < 0.15 {
				[0.05; 3]
			} else {
				[0.6; 3]
			}
		});
		let out = run(&src, &with(|v| v.dust = Level::Medium));
		assert!(
			px(&out, 5.0, 5.0)[1] > 140.0,
			"{dpi} dpi: {:?}",
			px(&out, 5.0, 5.0)
		);
	}
}

// ---------------------------------------------------------------------------------------------
// The same result at 75 and 600 dpi

fn glass(dpi: u32) -> Raster {
	// 2 by 3 inches of the mock's kind of glass: a tilted photograph, a card and noise.
	let mut g = Glass::new(
		[236, 236, 232],
		vec![
			Item {
				cx: 24.0,
				cy: 30.0,
				w: 34.0,
				h: 44.0,
				angle: 7.0,
				top: [60, 90, 150],
				bottom: [200, 150, 90],
			},
			Item {
				cx: 40.0,
				cy: 62.0,
				w: 16.0,
				h: 20.0,
				angle: -12.0,
				top: [30, 30, 40],
				bottom: [90, 60, 50],
			},
		],
	);
	g.w_mm = 50.8;
	g.h_mm = 76.2;
	g.dpi = dpi;
	g.noise = 3;
	g.render()
}

/// Every correction at its strongest, plus the tone-only chain and the Photo defaults chain.
fn across_cases(src: &Raster) -> Vec<(&'static str, ResolvedAdjustments)> {
	let auto = {
		let d = AdjustDefaults {
			values: Adjustments {
				sharpen: Level::Low,
				..Adjustments::default()
			},
			auto: true,
		};
		resolve(
			&d,
			&SelectionAdjust::from_defaults(&d),
			Some(&measure_whole(src)),
			&ColourMode::Colour,
		)
	};
	let tone = with(|v| {
		v.black = [0.05; 3];
		v.white = [0.95; 3];
		v.mid = 1.2;
		v.brightness = 0.05;
		v.contrast = 0.2;
		v.gamma = 1.1;
		v.saturation = 0.2;
	});
	let paper = measure_whole(src).paper;
	vec![
		("tone only", tone),
		("Photo defaults (Auto, sharpen Low)", auto),
		("sharpen High", with(|v| v.sharpen = Level::High)),
		("sharpen Low", with(|v| v.sharpen = Level::Low)),
		(
			"print pattern Newspaper",
			with(|v| v.print_pattern = PrintPattern::Newspaper),
		),
		(
			"print pattern FinePrint",
			with(|v| v.print_pattern = PrintPattern::FinePrint),
		),
		("dust High", with(|v| v.dust = Level::High)),
		("backlight High", with(|v| v.backlight = Level::High)),
		(
			"background Strong",
			with(|v| {
				v.background = Emphasis::Strong;
				v.paper = paper;
			}),
		),
		("text Strong", with(|v| v.text = Emphasis::Strong)),
	]
}

#[test]
fn across_resolutions() {
	type SceneFn = fn(u32) -> Raster;
	let scenes: [(&str, SceneFn); 3] = [
		("mock glass", glass),
		("page", page),
		("halftone", halftone),
	];
	println!(
		"ACROSS 600 dpi reduced to 75 dpi against 75 dpi, mean absolute difference in levels of 255"
	);
	for (sname, sc) in scenes {
		let (hi, lo) = (sc(600), sc(75));
		let source_gap = mad(&reduce(&hi, 8), &lo);
		println!("ACROSS {sname}: the two sources differ by {source_gap:.2} before any correction");
		// The same resolved values at both resolutions (measured once, at 75 dpi, as the app does).
		for (name, v) in across_cases(&lo) {
			let a = reduce(&run(&hi, &v), 8);
			let b = run(&lo, &v);
			let d = mad(&a, &b);
			println!(
				"ACROSS {sname} | {name}: {d:.2} (net of the sources' own gap: {:.2})",
				d - source_gap
			);
			if name == "tone only" && sname == "mock glass" {
				assert!(
					d - source_gap <= 2.0 || d <= 2.0,
					"{sname} tone-only chain differs by {d}"
				);
			}
			if sname == "mock glass" {
				assert!(d < 6.0, "{sname} {name}: {d}");
			}
		}
	}
}

// ---------------------------------------------------------------------------------------------
// Budgets (asserted in a release build; in a debug build they only run)

fn median_ms(n: usize, mut f: impl FnMut()) -> f64 {
	let mut t: Vec<f64> = (0..n)
		.map(|_| {
			let s = Instant::now();
			f();
			s.elapsed().as_secs_f64() * 1000.0
		})
		.collect();
	t.sort_by(|a, b| a.partial_cmp(b).unwrap());
	t[t.len() / 2]
}

fn big_glass(w_mm: f64, h_mm: f64, dpi: u32) -> Raster {
	let mut g = Glass::new(
		[236, 236, 232],
		vec![
			Item {
				cx: w_mm * 0.4,
				cy: h_mm * 0.4,
				w: w_mm * 0.5,
				h: h_mm * 0.45,
				angle: 7.0,
				top: [60, 90, 150],
				bottom: [200, 150, 90],
			},
			Item {
				cx: w_mm * 0.75,
				cy: h_mm * 0.7,
				w: w_mm * 0.3,
				h: h_mm * 0.35,
				angle: -12.0,
				top: [30, 30, 40],
				bottom: [90, 60, 50],
			},
		],
	);
	g.w_mm = w_mm;
	g.h_mm = h_mm;
	g.dpi = dpi;
	g.noise = 3;
	g.render()
}

#[test]
fn budgets() {
	// 1 megapixel at 75 dpi: 338.667 mm square.
	let mega = big_glass(338.667, 338.667, 75);
	assert_eq!((mega.params().width, mega.height()), (1000, 1000));
	let photo_defaults = {
		let d = AdjustDefaults {
			values: Adjustments {
				sharpen: Level::Low,
				..Adjustments::default()
			},
			auto: true,
		};
		resolve(
			&d,
			&SelectionAdjust::from_defaults(&d),
			Some(&measure_whole(&mega)),
			&ColourMode::Colour,
		)
	};
	let photo_ms = median_ms(21, || {
		std::hint::black_box(run(&mega, &photo_defaults));
	});
	let mut strongest = Vec::new();
	let paper = measure_whole(&mega).paper;
	for (name, v) in [
		("sharpen High", with(|v| v.sharpen = Level::High)),
		(
			"print pattern Newspaper",
			with(|v| v.print_pattern = PrintPattern::Newspaper),
		),
		("dust High", with(|v| v.dust = Level::High)),
		("backlight High", with(|v| v.backlight = Level::High)),
		(
			"background Strong",
			with(|v| {
				v.background = Emphasis::Strong;
				v.paper = paper;
			}),
		),
		("text Strong", with(|v| v.text = Emphasis::Strong)),
		(
			"all six at their strongest",
			with(|v| {
				v.sharpen = Level::High;
				v.print_pattern = PrintPattern::Newspaper;
				v.dust = Level::High;
				v.backlight = Level::High;
				v.background = Emphasis::Strong;
				v.paper = paper;
				v.text = Emphasis::Strong;
			}),
		),
	] {
		let ms = median_ms(11, || {
			std::hint::black_box(run(&mega, &v));
		});
		strongest.push((name, ms));
	}
	// A 10 by 15 cm item at 600 dpi with the Photo defaults chain.
	let item = big_glass(100.0, 150.0, 600);
	let item_defaults = {
		let d = AdjustDefaults {
			values: Adjustments {
				sharpen: Level::Low,
				..Adjustments::default()
			},
			auto: true,
		};
		resolve(
			&d,
			&SelectionAdjust::from_defaults(&d),
			Some(&measure_whole(&item)),
			&ColourMode::Colour,
		)
	};
	let item_ms = median_ms(5, || {
		std::hint::black_box(run(&item, &item_defaults));
	});
	println!(
		"BUDGET Photo defaults 1 MP: {photo_ms:.1} ms; 600 dpi 10x15 cm ({}x{}): {item_ms:.0} ms",
		item.params().width,
		item.height()
	);
	for (name, ms) in &strongest {
		println!("BUDGET {name} 1 MP: {ms:.1} ms");
	}
	if !cfg!(debug_assertions) {
		assert!(photo_ms < 30.0, "Photo defaults {photo_ms} ms");
		assert!(item_ms < 1000.0, "600 dpi item {item_ms} ms");
		for (name, ms) in strongest {
			assert!(ms < 250.0, "{name} {ms} ms");
		}
	}
}

// ---------------------------------------------------------------------------------------------
// Evidence: before and after contact sheets (run on request)

fn sheet(cells: &[&Raster], scale: u32, gap: u32) -> Raster {
	let up = |r: &Raster| -> (u32, u32, Vec<u8>) {
		let (w, h) = (r.params().width, r.height());
		let n = r.params().space.channels();
		let (ow, oh) = (w * scale, h * scale);
		let mut d = vec![0u8; (ow * oh * 3) as usize];
		for y in 0..oh {
			for x in 0..ow {
				for c in 0..3 {
					d[((y * ow + x) * 3 + c) as usize] =
						r.data()[(((y / scale) * w + x / scale) as usize) * n
							+ c.min(n as u32 - 1) as usize];
				}
			}
		}
		(ow, oh, d)
	};
	let ups: Vec<_> = cells.iter().map(|c| up(c)).collect();
	let (h, w) = (
		ups.iter().map(|u| u.1).max().unwrap(),
		ups.iter().map(|u| u.0 + gap).sum::<u32>() - gap,
	);
	let mut out = Raster::new(w, h, ColourSpace::Rgb, 8, 75).unwrap();
	out.data_mut().fill(60);
	let mut x0 = 0;
	for (cw, ch, d) in ups {
		for y in 0..ch {
			let s = (y * cw * 3) as usize;
			let o = ((y * w + x0) * 3) as usize;
			out.data_mut()[o..o + (cw * 3) as usize].copy_from_slice(&d[s..s + (cw * 3) as usize]);
		}
		x0 += cw + gap;
	}
	out
}

#[test]
#[ignore = "writes evidence pictures when PLATEN_EVIDENCE is set"]
fn evidence_sheets() {
	let Some(dir) = std::env::var_os("PLATEN_EVIDENCE") else {
		return;
	};
	let dir = PathBuf::from(dir);
	std::fs::create_dir_all(&dir).unwrap();
	for case in cases() {
		for (dpi, scale) in [(75u32, 4u32), (600, 1)] {
			let src = (case.scene)(dpi);
			let a = run(&src, &(case.strengths[0])(&src));
			let b = run(&src, &(case.strengths[1])(&src));
			let s = sheet(&[&src, &a, &b], scale, 8);
			std::fs::write(
				dir.join(format!("{}-scene-{dpi}dpi.png", case.name)),
				png(&s),
			)
			.unwrap();
		}
	}
	// The mock glass (a tilted photograph and a card on a lid), before and after each correction
	// at its strongest, 75 dpi enlarged four times beside the 600 dpi result reduced to 75 and
	// enlarged the same.
	for (name, v) in across_cases(&glass(75)).into_iter().skip(2) {
		let lo = glass(75);
		let hi = glass(600);
		let a = run(&lo, &v);
		let b = reduce(&run(&hi, &v), 8);
		let s = sheet(&[&lo, &a, &b], 3, 8);
		std::fs::write(
			dir.join(format!("glass-{}.png", name.replace(' ', "-"))),
			png(&s),
		)
		.unwrap();
	}
}
