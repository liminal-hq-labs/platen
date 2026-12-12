// Tests of measuring, the tone steps and the one pipeline.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Adjustment tests (WP-PLT-15): goldens per function at two strengths, exact identity at neutral
//! values in 8 and 16 bits, the chain order, `measure` on rasters with known answers, cancellation,
//! the equality contract and the budgets (asserted in a release build only).
//!
//! Goldens are PNG files under `tests/golden/adjust`. `UPDATE_GOLDENS=1 cargo test` rewrites them.

#![allow(clippy::needless_range_loop, clippy::chunks_exact_to_as_chunks)]

mod support;

use std::cell::Cell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use platen_core::{
	AdjustDefaults, Adjustments, ColourMode, ColourSpace, Levels, MM_PER_INCH, MeasureQuality,
	Measured, OutputMode, Raster, Rect, ResolvedAdjustments, Selection, SelectionAdjust, resolve,
};
use platen_imaging::adjust::{CHAIN, Step};
use platen_imaging::{
	Cancel, Edge, Geometry, PixelRect, RenderError, crop, extract_selection, histogram, measure,
	measure_whole, render, render_in_place,
};
use platen_output::{Metadata, OutputFormat, PngCompression, encode};
use support::mock_preview;

const NEUTRAL: ResolvedAdjustments = ResolvedAdjustments::NEUTRAL;

fn rgb8(w: u32, h: u32, dpi: u32, f: impl Fn(u32, u32) -> [u8; 3]) -> Raster {
	let mut r = Raster::new(w, h, ColourSpace::Rgb, 8, dpi).unwrap();
	let stride = r.params().bytes_per_row();
	for y in 0..h {
		for x in 0..w {
			let i = y as usize * stride + x as usize * 3;
			r.data_mut()[i..i + 3].copy_from_slice(&f(x, y));
		}
	}
	r
}

/// The same picture at 16 bits: every sample times 257, so 0 and 255 map to 0 and 65,535.
fn widen16(r: &Raster) -> Raster {
	let p = r.params();
	let mut data = Vec::with_capacity(r.data().len() * 2);
	for &b in r.data() {
		data.extend_from_slice(&(u16::from(b) * 257).to_le_bytes());
	}
	let params = platen_core::PageParams { depth: 16, ..p };
	Raster::from_data(params, r.height(), data).unwrap()
}

fn grey_of(r: &Raster) -> Raster {
	let p = r.params();
	let mut g = Raster::new(p.width, r.height(), ColourSpace::Grey, 8, p.dpi).unwrap();
	for (i, px) in r.data().chunks_exact(3).enumerate() {
		g.data_mut()[i] = px[1];
	}
	g
}

/// The golden fixture: a grey ramp over six colour bars, 96 by 64.
fn fixture() -> Raster {
	let bars = [
		[200, 40, 40],
		[40, 170, 60],
		[50, 70, 200],
		[222, 170, 140],
		[120, 170, 220],
		[128, 128, 128],
	];
	rgb8(96, 64, 75, |x, y| {
		if y < 24 {
			let v = (x * 255 / 95) as u8;
			[v, v, v]
		} else {
			let b = bars[(x / 16) as usize];
			let k = 0.55 + 0.45 * f64::from(y - 24) / 39.0;
			[0, 1, 2]
				.map(|c| (f64::from(b[c]) * k) as u8)
				.into_iter()
				.collect::<Vec<_>>()
				.try_into()
				.unwrap()
		}
	})
}

/// A faded, cast-ridden version: each channel squeezed into its own narrow band.
fn faded() -> Raster {
	let f = fixture();
	let mut r = f.clone();
	let band = [(60.0, 215.0), (40.0, 190.0), (30.0, 160.0)];
	for (i, b) in r.data_mut().iter_mut().enumerate() {
		let (lo, hi) = band[i % 3];
		*b = (lo + f64::from(*b) / 255.0 * (hi - lo)) as u8;
	}
	r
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

fn run(r: &Raster, v: &ResolvedAdjustments) -> Raster {
	render(r, &Geometry::Whole, v, &Cancel::Never).unwrap()
}

fn with(f: impl FnOnce(&mut ResolvedAdjustments)) -> ResolvedAdjustments {
	let mut v = NEUTRAL;
	f(&mut v);
	v
}

// ---------------------------------------------------------------------------------------------
// Goldens, two strengths per function

#[test]
fn goldens_for_the_tone_steps() {
	let src = fixture();
	let cases: Vec<(&str, ResolvedAdjustments)> = vec![
		(
			"levels-a",
			with(|v| {
				v.black = [0.15; 3];
				v.white = [0.85; 3];
			}),
		),
		(
			"levels-b",
			with(|v| {
				v.black = [0.3; 3];
				v.white = [0.7; 3];
				v.mid = 1.6;
			}),
		),
		("brightness-a", with(|v| v.brightness = 0.3)),
		("brightness-b", with(|v| v.brightness = -0.5)),
		("contrast-a", with(|v| v.contrast = 0.3)),
		("contrast-b", with(|v| v.contrast = -0.6)),
		("gamma-a", with(|v| v.gamma = 1.5)),
		("gamma-b", with(|v| v.gamma = 0.6)),
		("saturation-a", with(|v| v.saturation = 0.6)),
		("saturation-b", with(|v| v.saturation = -0.7)),
		("mode-grey", with(|v| v.mode = OutputMode::Grey)),
		(
			"threshold-a",
			with(|v| {
				v.mode = OutputMode::Lineart;
				v.threshold = 0.35;
			}),
		),
		(
			"threshold-b",
			with(|v| {
				v.mode = OutputMode::Lineart;
				v.threshold = 0.65;
			}),
		),
	];
	for (name, v) in cases {
		golden(name, &run(&src, &v));
	}
}

fn resolved_from(r: &Raster, restore: bool) -> ResolvedAdjustments {
	let defaults = AdjustDefaults {
		values: Adjustments::default(),
		auto: true,
	};
	let mut sel = SelectionAdjust::from_defaults(&defaults);
	sel.manual.restore_colour = Some(restore);
	resolve(
		&defaults,
		&sel,
		Some(&measure_whole(r)),
		&ColourMode::Colour,
	)
}

#[test]
fn goldens_for_auto_and_restore_faded_colour() {
	let f = faded();
	golden("auto-faded", &run(&f, &resolved_from(&f, false)));
	golden("restore-faded", &run(&f, &resolved_from(&f, true)));
}

#[test]
fn golden_for_the_histogram() {
	// Two strengths: the plain fixture and the faded one, drawn as three stacked 256 by 32 charts.
	for (name, src) in [("histogram-a", fixture()), ("histogram-b", faded())] {
		golden(name, &histogram_picture(&src));
	}
}

fn histogram_picture(src: &Raster) -> Raster {
	let h = histogram(src);
	let peak = h.iter().flatten().copied().max().unwrap().max(1);
	rgb8(256, 96, 75, |x, y| {
		let (c, row) = ((y / 32) as usize, y % 32);
		let bar = (f64::from(h[c][x as usize]) / f64::from(peak)).sqrt() * 32.0;
		if f64::from(31 - row) < bar {
			let mut px = [30, 30, 30];
			px[c] = 230;
			px
		} else {
			[240, 240, 240]
		}
	})
}

// ---------------------------------------------------------------------------------------------
// Identity, depth and the chain

#[test]
fn neutral_is_exact_at_8_and_16_bits_in_colour_and_grey() {
	let f = fixture();
	for r in [f.clone(), widen16(&f), grey_of(&f), widen16(&grey_of(&f))] {
		assert_eq!(run(&r, &NEUTRAL), r, "{:?}", r.params());
	}
	let big = rgb8(40, 40, 75, |x, y| {
		[(x * 6) as u8, (y * 6) as u8, ((x ^ y) * 6) as u8]
	});
	assert_eq!(run(&big, &NEUTRAL), big);
}

#[test]
fn neutral_lineart_leaves_a_one_bit_page_alone() {
	let mut one = Raster::new(19, 5, ColourSpace::Grey, 1, 75).unwrap();
	for (i, b) in one.data_mut().iter_mut().enumerate() {
		*b = (i * 37) as u8;
	}
	let v = with(|v| v.mode = OutputMode::Lineart);
	assert_eq!(run(&one, &v), one);
	let wide = run(&one, &NEUTRAL);
	assert_eq!(
		(wide.params().depth, wide.params().space),
		(8, ColourSpace::Grey)
	);
	assert_eq!(
		wide.row(0)[0],
		if one.row(0)[0] & 0x80 != 0 { 0 } else { 255 }
	);
}

#[test]
fn sixteen_bit_agrees_with_eight_bit_within_one_level() {
	let f = fixture();
	let strong = ResolvedAdjustments {
		black: [0.1, 0.12, 0.08],
		white: [0.9, 0.88, 0.95],
		mid: 1.3,
		brightness: 0.1,
		contrast: 0.3,
		gamma: 1.2,
		saturation: 0.4,
		..NEUTRAL
	};
	let a = run(&f, &strong);
	let b = run(&widen16(&f), &strong);
	assert_eq!(b.params().depth, 16);
	let hi = b.to_rgba8();
	let lo = a.to_rgba8();
	let worst = hi
		.iter()
		.zip(&lo)
		.map(|(x, y)| x.abs_diff(*y))
		.max()
		.unwrap();
	assert!(worst <= 1, "worst difference {worst}");
}

#[test]
fn the_chain_is_in_the_fixed_order() {
	let order: Vec<Step> = CHAIN.iter().map(|(s, _)| *s).collect();
	assert_eq!(
		order,
		[
			Step::Geometry,
			Step::Levels,
			Step::RestoreColour,
			Step::Backlight,
			Step::BrightnessContrastGamma,
			Step::Saturation,
			Step::RemoveBackground,
			Step::ReducePrintPattern,
			Step::RemoveDust,
			Step::Sharpen,
			Step::EnhanceText,
			Step::ModeAndThreshold,
		]
	);
	let on: Vec<Step> = CHAIN
		.iter()
		.filter(|(_, on)| *on)
		.map(|(s, _)| *s)
		.collect();
	assert_eq!(on.len(), 6, "WP-PLT-23's steps are off until it lands");
}

#[test]
fn the_steps_run_in_that_order() {
	// One mid-grey pixel through levels, then brightness, then contrast, then gamma.
	let px = rgb8(1, 1, 75, |_, _| [100, 100, 100]);
	let v = with(|v| {
		v.black = [0.2; 3];
		v.white = [0.8; 3];
		v.brightness = 0.2;
		v.contrast = 0.5;
		v.gamma = 1.4;
	});
	let got = run(&px, &v).data()[0];
	let f = |x: f32| f64::from(x);
	let lv = ((100.0 / 255.0 - f(0.2)) / (f(0.8) - f(0.2))).clamp(0.0, 1.0);
	let br = (lv + f(0.2) * 0.5).clamp(0.0, 1.0);
	let co =
		((br - 0.5) * platen_imaging::adjust::tone::contrast_slope(f(0.5)) + 0.5).clamp(0.0, 1.0);
	let ga = co.powf(1.0 / f(1.4));
	assert_eq!(got, (ga * 255.0).round() as u8);
	// Swapping levels and brightness would give another answer.
	let swapped = ((100.0 / 255.0 + f(0.2) * 0.5 - f(0.2)) / (f(0.8) - f(0.2))).clamp(0.0, 1.0);
	assert_ne!((swapped * 255.0).round() as u8, (br * 255.0).round() as u8);

	// Saturation acts on the toned pixel, and the threshold on the saturated, toned one.
	let col = rgb8(1, 1, 75, |_, _| [200, 100, 60]);
	let toned = run(&col, &with(|v| v.brightness = -0.3));
	let then_sat = run(&toned, &with(|v| v.saturation = -1.0));
	let both = run(
		&col,
		&with(|v| {
			v.brightness = -0.3;
			v.saturation = -1.0;
		}),
	);
	assert_eq!(both, then_sat);
	let dark = run(
		&col,
		&with(|v| {
			v.mode = OutputMode::Lineart;
			v.threshold = 0.4;
		}),
	);
	let darker = run(
		&col,
		&with(|v| {
			v.mode = OutputMode::Lineart;
			v.threshold = 0.4;
			v.brightness = -0.4;
		}),
	);
	assert_eq!(
		(dark.data()[0] >> 7, darker.data()[0] >> 7),
		(0, 1),
		"the threshold sees the toned pixel"
	);
}

// ---------------------------------------------------------------------------------------------
// measure

/// A raster where each channel ramps from its own low to its own high across the width.
fn ramp_raster(w: u32, h: u32, dpi: u32, lo: [u8; 3], hi: [u8; 3]) -> Raster {
	rgb8(w, h, dpi, |x, _| {
		[0, 1, 2].map(|c| {
			let t = f64::from(x) / f64::from(w - 1);
			(f64::from(lo[c]) + (f64::from(hi[c]) - f64::from(lo[c])) * t).round() as u8
		})
	})
}

fn px_mm(px: f64, dpi: f64) -> f64 {
	px * MM_PER_INCH / dpi
}

fn sel_px(x: f64, y: f64, w: f64, h: f64, dpi: f64) -> Selection {
	Selection::new(Rect::new(
		px_mm(x, dpi),
		px_mm(y, dpi),
		px_mm(w, dpi),
		px_mm(h, dpi),
	))
}

fn near(a: f32, level: f32, tol: f32) {
	assert!(
		(a * 255.0 - level).abs() <= tol,
		"{} (x255) is not within {tol} of {level}",
		a * 255.0
	);
}

#[test]
fn measure_finds_known_black_and_white_points_per_channel() {
	let r = ramp_raster(200, 200, 75, [40, 50, 60], [200, 210, 220]);
	let m = measure(&r, &sel_px(0.0, 0.0, 200.0, 200.0, 75.0), (0.0, 0.0));
	assert_eq!(m.quality, MeasureQuality::Good);
	// The inner 94% starts 6 columns in, and 0.1% of the tail is dropped: a few levels in.
	for (c, lo) in [40.0, 50.0, 60.0].into_iter().enumerate() {
		near(m.black[c], lo + 160.0 * 6.0 / 199.0, 3.0);
		near(m.white[c], lo + 160.0 - 160.0 * 6.0 / 199.0, 3.0);
	}
	near(m.mid, 0.2126 * 120.0 + 0.7152 * 130.0 + 0.0722 * 140.0, 2.0);
}

#[test]
fn measure_leaves_a_white_border_out() {
	// Content 60 to 180 inside a 5 pixel white border (2.5% of 200).
	let r = rgb8(200, 200, 75, |x, y| {
		if x < 5 || y < 5 || x >= 195 || y >= 195 {
			[255; 3]
		} else {
			let v = (60.0 + 120.0 * f64::from(x - 5) / 189.0) as u8;
			[v; 3]
		}
	});
	let m = measure(&r, &sel_px(0.0, 0.0, 200.0, 200.0, 75.0), (0.0, 0.0));
	assert!(
		m.white[0] * 255.0 <= 180.0,
		"border leaked in: {}",
		m.white[0] * 255.0
	);
	// A border wider than the margin does count, which is the cue to select tighter.
	let wide = rgb8(200, 200, 75, |x, y| {
		if x < 20 || y < 20 || x >= 180 || y >= 180 {
			[255; 3]
		} else {
			[100; 3]
		}
	});
	let m = measure(&wide, &sel_px(0.0, 0.0, 200.0, 200.0, 75.0), (0.0, 0.0));
	assert_eq!(m.white[0], 1.0);
}

#[test]
fn measure_of_a_turned_region_uses_the_pixels_inside_the_turned_rectangle() {
	let (cx, cy, w, h, ang) = (150.0f64, 150.0f64, 140.0f64, 90.0f64, 25.0f64);
	let (s, c) = ang.to_radians().sin_cos();
	let r = rgb8(300, 300, 75, |x, y| {
		let (dx, dy) = (f64::from(x) + 0.5 - cx, f64::from(y) + 0.5 - cy);
		let (u, v) = (dx * c + dy * s, -dx * s + dy * c);
		if u.abs() <= w / 2.0 && v.abs() <= h / 2.0 {
			let t = (u + w / 2.0) / w;
			[(70.0 + 100.0 * t) as u8; 3]
		} else {
			[255; 3]
		}
	});
	let mut sel = sel_px(cx - w / 2.0, cy - h / 2.0, w, h, 75.0);
	sel.angle_deg = ang;
	let m = measure(&r, &sel, (0.0, 0.0));
	assert_eq!(m.quality, MeasureQuality::Good);
	assert!(
		m.white[0] * 255.0 <= 172.0,
		"the lid leaked in: {}",
		m.white[0] * 255.0
	);
	assert!(m.black[0] * 255.0 >= 70.0);
	// Measured as an unturned box the corners of the lid would set the white point.
	let boxed = measure(
		&r,
		&Selection {
			angle_deg: 0.0,
			..sel
		},
		(0.0, 0.0),
	);
	assert_eq!(boxed.white[0], 1.0);
}

#[test]
fn measure_says_when_there_is_too_little_to_go_on() {
	let r = ramp_raster(200, 200, 75, [40; 3], [200; 3]);
	let small = measure(&r, &sel_px(10.0, 10.0, 31.0, 80.0, 75.0), (0.0, 0.0));
	assert_eq!(small.quality, MeasureQuality::TooSmall);
	let ok = measure(&r, &sel_px(10.0, 10.0, 33.0, 80.0, 75.0), (0.0, 0.0));
	assert_eq!(ok.quality, MeasureQuality::Good);
	let flat = rgb8(100, 100, 75, |x, y| [120 + ((x + y) % 4) as u8; 3]);
	assert_eq!(measure_whole(&flat).quality, MeasureQuality::Flat);
	let blank = rgb8(100, 100, 75, |_, _| [255; 3]);
	assert_eq!(measure_whole(&blank).quality, MeasureQuality::Flat);
}

#[test]
fn measure_at_600_dpi_agrees_with_the_same_picture_at_75() {
	let lo = rgb8(160, 120, 75, |x, y| {
		let v = ((x * 3 + y * 5) % 200 + 30) as u8;
		[v, v.saturating_add(((x / 8) % 3) as u8 * 9), 255 - v / 2]
	});
	let hi = {
		let mut r = Raster::new(160 * 8, 120 * 8, ColourSpace::Rgb, 8, 600).unwrap();
		let stride = r.params().bytes_per_row();
		for y in 0..120 * 8 {
			for x in 0..160 * 8 {
				let s = lo.row(y / 8);
				let i = (x / 8) as usize * 3;
				let o = y as usize * stride + x as usize * 3;
				r.data_mut()[o..o + 3].copy_from_slice(&s[i..i + 3]);
			}
		}
		r
	};
	let a = measure(&lo, &sel_px(8.0, 8.0, 144.0, 104.0, 75.0), (0.0, 0.0));
	let b = measure(&hi, &sel_px(8.0, 8.0, 144.0, 104.0, 75.0), (0.0, 0.0));
	assert_eq!(a.quality, b.quality);
	for c in 0..3 {
		near(a.black[c], b.black[c] * 255.0, 1.0);
		near(a.white[c], b.white[c] * 255.0, 1.0);
		near(a.paper[c], b.paper[c] * 255.0, 1.0);
	}
	near(a.mid, b.mid * 255.0, 1.0);
	near(a.threshold, b.threshold * 255.0, 1.0);
}

#[test]
fn measure_reads_each_selection_apart_from_the_rest() {
	let r = support::Glass::new(
		[250, 250, 250],
		vec![
			support::Item {
				cx: 60.0,
				cy: 60.0,
				w: 70.0,
				h: 70.0,
				angle: 0.0,
				top: [20, 20, 25],
				bottom: [90, 85, 80],
			},
			support::Item {
				cx: 150.0,
				cy: 60.0,
				w: 70.0,
				h: 70.0,
				angle: 0.0,
				top: [140, 140, 150],
				bottom: [235, 230, 225],
			},
		],
	)
	.render();
	let dark = measure(
		&r,
		&Selection::new(Rect::new(30.0, 30.0, 60.0, 60.0)),
		(0.0, 0.0),
	);
	let light = measure(
		&r,
		&Selection::new(Rect::new(120.0, 30.0, 60.0, 60.0)),
		(0.0, 0.0),
	);
	let whole = measure_whole(&r);
	assert!(
		dark.white[0] < 0.4 && light.black[0] > 0.45,
		"{dark:?} {light:?}"
	);
	assert!(whole.white[0] > light.white[0] && whole.black[0] < dark.black[0] + 0.1);
	// Auto from each selection's own pixels stretches each one over the whole range.
	let defaults = AdjustDefaults {
		values: Adjustments::default(),
		auto: true,
	};
	let sel = SelectionAdjust::from_defaults(&defaults);
	for (rect, m) in [
		(Rect::new(30.0, 30.0, 60.0, 60.0), dark),
		(Rect::new(120.0, 30.0, 60.0, 60.0), light),
	] {
		let v = resolve(&defaults, &sel, Some(&m), &ColourMode::Colour);
		let tile =
			render_in_place(&r, &Selection::new(rect), (0.0, 0.0), &v, &Cancel::Never).unwrap();
		let lum: Vec<u8> = tile.rgba.chunks_exact(4).map(|p| p[1]).collect();
		let (lo, hi) = (*lum.iter().min().unwrap(), *lum.iter().max().unwrap());
		assert!(lo <= 12 && hi >= 243, "{lo} {hi}");
	}
}

#[test]
fn histogram_counts_every_pixel_at_every_depth() {
	let f = fixture();
	let n = 96 * 64;
	for r in [f.clone(), widen16(&f), grey_of(&f), widen16(&grey_of(&f))] {
		let h = histogram(&r);
		for c in 0..3 {
			assert_eq!(h[c].iter().sum::<u32>(), n);
		}
	}
	assert_eq!(
		histogram(&f),
		histogram(&widen16(&f)),
		"16-bit counts by the high byte"
	);
	let g = histogram(&grey_of(&f));
	assert_eq!(g[0], g[1]);
	let mut one = Raster::new(9, 2, ColourSpace::Grey, 1, 75).unwrap();
	one.data_mut()[0] = 0b1010_0000;
	let h = histogram(&one);
	assert_eq!((h[0][0], h[0][255]), (2, 16));
}

// ---------------------------------------------------------------------------------------------
// Cancellation

#[test]
fn render_checks_for_cancel_once_every_32_rows() {
	let tall = rgb8(16, 1000, 75, |x, y| [x as u8, y as u8, 7]);
	let v = with(|v| {
		v.contrast = 0.3;
		v.saturation = 0.2;
		v.mode = OutputMode::Grey;
	});
	let calls = Cell::new(0u32);
	let count = || {
		calls.set(calls.get() + 1);
		false
	};
	run_with(&tall, &v, &Cancel::Check(&count)).unwrap();
	// One look before the work, then one per 32 rows in the point stage and one per 32 in the
	// mode conversion: 1000 rows is 32 bands.
	assert_eq!(calls.get(), 1 + 32 + 32);
	for stop_after in [1u32, 2, 5, 40] {
		let n = Cell::new(0u32);
		let stop = || {
			n.set(n.get() + 1);
			n.get() >= stop_after
		};
		let out = run_with(&tall, &v, &Cancel::Check(&stop));
		assert_eq!(out, Err(RenderError::Cancelled));
		assert_eq!(n.get(), stop_after, "no work after the first answer");
	}
	let flag = AtomicBool::new(true);
	assert_eq!(
		run_with(&tall, &v, &Cancel::Flag(&flag)),
		Err(RenderError::Cancelled)
	);
	flag.store(false, Ordering::Relaxed);
	assert!(run_with(&tall, &v, &Cancel::Flag(&flag)).is_ok());
}

fn run_with(r: &Raster, v: &ResolvedAdjustments, c: &Cancel) -> Result<Raster, RenderError> {
	render(r, &Geometry::Whole, v, c)
}

// ---------------------------------------------------------------------------------------------
// The equality contract

fn auto_values(preview: &Raster, sel: &Selection, origin: (f64, f64)) -> ResolvedAdjustments {
	let defaults = AdjustDefaults {
		values: Adjustments {
			saturation: 10,
			..Adjustments::default()
		},
		auto: true,
	};
	let mut s = SelectionAdjust::from_defaults(&defaults);
	s.manual.brightness = Some(8);
	let m = measure(preview, sel, origin);
	resolve(&defaults, &s, Some(&m), &ColourMode::Colour)
}

/// What the scan job's pipeline worker calls for one output (WP-PLT-12): the raster it
/// assembled, the selection and the resolved values. Nothing else makes the picture.
fn scan_job_output(raster: &Raster, sel: &Selection, v: &ResolvedAdjustments) -> Raster {
	render(
		raster,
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

/// What the preview's Items view calls for the same selection (WP-PLT-16): the preview's pixels.
fn items_view_output(preview: &Raster, sel: &Selection, v: &ResolvedAdjustments) -> Raster {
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

#[test]
fn the_scan_and_the_items_view_are_one_call() {
	let preview = mock_preview(false);
	let mut sel = Selection::new(Rect::new(36.0, 60.0, 70.0, 55.0));
	sel.angle_deg = 7.0;
	let v = auto_values(&preview, &sel, (0.0, 0.0));
	assert_ne!(v, NEUTRAL, "Auto found something to do");
	let a = items_view_output(&preview, &sel, &v);
	let b = scan_job_output(&preview, &sel, &v);
	assert_eq!(a.params(), b.params());
	assert_eq!(
		a.data(),
		b.data(),
		"same pixels, same resolution, same resolved values, same bytes"
	);
	assert_eq!(png(&a), png(&b));
	// And again: pure.
	assert_eq!(scan_job_output(&preview, &sel, &v).data(), a.data());
	// The chain is geometry then the tone, in that order.
	let cut = extract_selection(&preview, &sel, (0.0, 0.0), Edge::Replicate).unwrap();
	assert_eq!(run(&cut, &v).data(), a.data());
	// The same values carried to a scan at 4 times the resolution give the same picture at
	// that resolution: the tone steps are point operations, so the values mean the same.
	let hi = {
		let mut r = Raster::new(
			preview.width() * 4,
			preview.height() * 4,
			ColourSpace::Rgb,
			8,
			300,
		)
		.unwrap();
		let stride = r.params().bytes_per_row();
		for y in 0..r.height() {
			for x in 0..r.width() {
				let i = (x / 4) as usize * 3;
				let o = y as usize * stride + x as usize * 3;
				r.data_mut()[o..o + 3].copy_from_slice(&preview.row(y / 4)[i..i + 3]);
			}
		}
		r
	};
	let c = scan_job_output(&hi, &sel, &v);
	assert_eq!(c.params().dpi, 300);
	let reduced = box_reduce(&c, 4);
	let diff = mean_abs_diff(&reduced, &a);
	assert!(diff <= 2.0, "mean difference {diff}");
}

fn box_reduce(r: &Raster, f: u32) -> Raster {
	let (w, h) = (r.width() / f, r.height() / f);
	let mut o = Raster::new(w, h, ColourSpace::Rgb, 8, r.params().dpi / f).unwrap();
	let so = o.params().bytes_per_row();
	for y in 0..h {
		for x in 0..w {
			for c in 0..3 {
				let mut s = 0u32;
				for dy in 0..f {
					for dx in 0..f {
						s += u32::from(r.row(y * f + dy)[((x * f + dx) * 3) as usize + c]);
					}
				}
				o.data_mut()[y as usize * so + x as usize * 3 + c] =
					((s + f * f / 2) / (f * f)) as u8;
			}
		}
	}
	o
}

fn mean_abs_diff(a: &Raster, b: &Raster) -> f64 {
	let (w, h) = (a.width().min(b.width()), a.height().min(b.height()));
	let mut s = 0u64;
	let mut n = 0u64;
	for y in 0..h {
		for i in 0..(w * 3) as usize {
			s += u64::from(a.row(y)[i].abs_diff(b.row(y)[i]));
			n += 1;
		}
	}
	s as f64 / n as f64
}

#[test]
fn render_is_the_only_function_that_makes_an_output_picture() {
	let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/adjust");
	let mut makers = Vec::new();
	for entry in std::fs::read_dir(dir).unwrap() {
		let path = entry.unwrap().path();
		let text = std::fs::read_to_string(&path).unwrap();
		for line in text.lines() {
			let l = line.trim();
			if l.starts_with("pub fn") && (l.contains("-> Raster") || l.contains("Result<Raster")) {
				makers.push(format!(
					"{}: {l}",
					path.file_name().unwrap().to_string_lossy()
				));
			}
		}
		// A multi-line signature ends with the return type on its own line.
		let mut in_pub = false;
		for line in text.lines() {
			let l = line.trim();
			if l.starts_with("pub fn") {
				in_pub = !l.contains('{');
			} else if in_pub && l.starts_with(") ->") {
				if l.contains("Raster") {
					makers.push(format!(
						"{}: {l}",
						path.file_name().unwrap().to_string_lossy()
					));
				}
				in_pub = false;
			}
		}
	}
	assert_eq!(makers.len(), 1, "{makers:?}");
	assert!(
		makers[0].starts_with("render.rs") && makers[0].contains("Result<Raster, RenderError>"),
		"{makers:?}"
	);
}

#[test]
fn render_in_place_on_an_unturned_region_is_render_without_the_crop() {
	let preview = mock_preview(false);
	let px = 75.0 / MM_PER_INCH;
	let sel = Selection::new(Rect::new(
		20.0 / px * 4.0,
		90.0 / px * 1.0,
		80.0 / px,
		120.0 / px,
	));
	let v = auto_values(&preview, &sel, (0.0, 0.0));
	let tile = render_in_place(&preview, &sel, (0.0, 0.0), &v, &Cancel::Never).unwrap();
	let boxr = PixelRect {
		x: tile.x,
		y: tile.y,
		w: tile.width,
		h: tile.height,
	};
	let cut = crop(&preview, boxr).unwrap();
	let want = run(&cut, &v).to_rgba8();
	assert_eq!(tile.rgba, want, "byte for byte");
	assert!(tile.rgba.chunks_exact(4).all(|p| p[3] == 255));
	// The box is the selection's own, to the nearest pixel.
	assert!((i64::from(tile.width) - 80).abs() <= 1 && (i64::from(tile.height) - 120).abs() <= 1);
}

#[test]
fn render_in_place_of_a_turned_region_is_transparent_outside_it() {
	let preview = mock_preview(false);
	let mut sel = Selection::new(Rect::new(30.0, 30.0, 70.0, 50.0));
	sel.angle_deg = 30.0;
	let v = auto_values(&preview, &sel, (0.0, 0.0));
	let tile = render_in_place(&preview, &sel, (0.0, 0.0), &v, &Cancel::Never).unwrap();
	let n = tile.rgba.chunks_exact(4).count();
	let clear = tile.rgba.chunks_exact(4).filter(|p| p[3] == 0).count();
	let solid = tile.rgba.chunks_exact(4).filter(|p| p[3] == 255).count();
	assert_eq!(clear + solid, n);
	// The rectangle fills 70*50 of its 30 degree bounding box (about 0.52).
	let share = solid as f64 / n as f64;
	assert!((0.46..0.58).contains(&share), "{share}");
	let boxr = PixelRect {
		x: tile.x,
		y: tile.y,
		w: tile.width,
		h: tile.height,
	};
	let whole = run(&crop(&preview, boxr).unwrap(), &v).to_rgba8();
	for (a, b) in tile.rgba.chunks_exact(4).zip(whole.chunks_exact(4)) {
		if a[3] == 255 {
			assert_eq!(a[..3], b[..3]);
		}
	}
}

#[test]
fn auto_lifts_a_dark_selection_and_leaves_a_poor_one_alone() {
	let defaults = AdjustDefaults {
		values: Adjustments::default(),
		auto: true,
	};
	let sel = SelectionAdjust::from_defaults(&defaults);
	let dark = ramp_raster(120, 120, 75, [5, 6, 8], [120, 118, 110]);
	let m = measure_whole(&dark);
	let v = resolve(&defaults, &sel, Some(&m), &ColourMode::Colour);
	let out = run(&dark, &v);
	let h = histogram(&out);
	let (lo, hi) = (first_bin(&h[1]), last_bin(&h[1]));
	assert!(lo <= 3 && hi >= 250, "{lo} {hi}");
	let flat = rgb8(60, 60, 75, |_, _| [128; 3]);
	let m: Measured = measure_whole(&flat);
	let v = resolve(&defaults, &sel, Some(&m), &ColourMode::Colour);
	assert_eq!(
		run(&flat, &v),
		flat,
		"nothing to measure leaves the picture alone"
	);
	let _ = Levels {
		black: 0,
		mid: 1.0,
		white: 255,
	};
}

fn first_bin(h: &[u32; 256]) -> usize {
	h.iter().position(|&c| c > 0).unwrap()
}
fn last_bin(h: &[u32; 256]) -> usize {
	h.iter().rposition(|&c| c > 0).unwrap()
}

// ---------------------------------------------------------------------------------------------
// Budgets (asserted in a release build; in a debug build they only run)

fn median_ms(mut f: impl FnMut()) -> f64 {
	let mut times: Vec<f64> = (0..21)
		.map(|_| {
			let t = Instant::now();
			f();
			t.elapsed().as_secs_f64() * 1000.0
		})
		.collect();
	times.sort_by(|a, b| a.partial_cmp(b).unwrap());
	times[times.len() / 2]
}

#[test]
fn budgets() {
	let mega = rgb8(1000, 1000, 75, |x, y| {
		let v = ((x * 7 + y * 3) % 211 + 20) as u8;
		[v, v.wrapping_add(11), v / 2 + 40]
	});
	let sel_mega = Selection::new(Rect::new(
		0.0,
		0.0,
		px_mm(1000.0, 75.0),
		px_mm(1000.0, 75.0),
	));
	let m = median_ms(|| {
		std::hint::black_box(measure(&mega, &sel_mega, (0.0, 0.0)));
	});
	let mut tilted = sel_mega;
	tilted.angle_deg = 12.0;
	let mt = median_ms(|| {
		std::hint::black_box(measure(&mega, &tilted, (0.0, 0.0)));
	});
	let tone = ResolvedAdjustments {
		black: [0.05; 3],
		white: [0.95; 3],
		mid: 1.2,
		brightness: 0.05,
		contrast: 0.2,
		gamma: 1.1,
		saturation: 0.2,
		..NEUTRAL
	};
	let typical = {
		let r = rgb8(295, 443, 75, |x, y| {
			[(x % 200) as u8 + 20, (y % 200) as u8 + 20, 90]
		});
		median_ms(|| {
			std::hint::black_box(render(&r, &Geometry::Whole, &tone, &Cancel::Never).unwrap());
		})
	};
	let full = median_ms(|| {
		std::hint::black_box(render(&mega, &Geometry::Whole, &tone, &Cancel::Never).unwrap());
	});
	let sixteen = widen16(&mega);
	let full16 = median_ms(|| {
		std::hint::black_box(render(&sixteen, &Geometry::Whole, &tone, &Cancel::Never).unwrap());
	});
	let tile = median_ms(|| {
		std::hint::black_box(
			render_in_place(
				&mega,
				&Selection::new(Rect::new(10.0, 10.0, 120.0, 90.0)),
				(0.0, 0.0),
				&tone,
				&Cancel::Never,
			)
			.unwrap(),
		);
	});
	println!(
		"BUDGET measure 1 MP: {m:.2} ms (tilted {mt:.2}); render 295x443: {typical:.2} ms; render 1 MP: {full:.2} ms; render 1 MP 16-bit: {full16:.2} ms; in place 120x90 mm: {tile:.2} ms"
	);
	if !cfg!(debug_assertions) {
		assert!(m < 10.0, "measure {m} ms");
		assert!(mt < 10.0, "measure tilted {mt} ms");
		assert!(typical < 5.0, "typical render {typical} ms");
		assert!(full < 30.0, "1 MP render {full} ms");
	}
}
