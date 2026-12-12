// Test support: a synthetic glass with known items, and a capture of the mock backend's glass.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

#![allow(dead_code, missing_docs, clippy::needless_range_loop)]

use platen_backend::{Backend, MOCK_FLATBED, MockBackend, MockOptions};
use platen_core::{ColourSpace, MM_PER_INCH, Raster, Rect, ScanSettings};
use platen_imaging::DetectedItem;

/// One item of a synthetic glass: a rectangle with a top-to-bottom gradient and a little texture.
#[derive(Clone, Copy, Debug)]
pub struct Item {
	pub cx: f64,
	pub cy: f64,
	pub w: f64,
	pub h: f64,
	pub angle: f64,
	pub top: [u8; 3],
	pub bottom: [u8; 3],
}

impl Item {
	pub fn rect(&self) -> Rect {
		Rect::new(
			self.cx - self.w / 2.0,
			self.cy - self.h / 2.0,
			self.w,
			self.h,
		)
	}
}

pub struct Glass {
	pub w_mm: f64,
	pub h_mm: f64,
	pub dpi: u32,
	pub lid: [u8; 3],
	pub items: Vec<Item>,
	/// Peak amplitude of deterministic noise, in levels.
	pub noise: u8,
}

fn hash(mut x: u64) -> u64 {
	x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
	x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
	x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
	x ^ (x >> 31)
}

impl Glass {
	pub fn new(lid: [u8; 3], items: Vec<Item>) -> Self {
		Self {
			w_mm: 216.0,
			h_mm: 297.0,
			dpi: 75,
			lid,
			items,
			noise: 0,
		}
	}

	pub fn render(&self) -> Raster {
		let mm = MM_PER_INCH / f64::from(self.dpi);
		let w = (self.w_mm / mm).round() as u32;
		let h = (self.h_mm / mm).round() as u32;
		let mut r = Raster::new(w, h, ColourSpace::Rgb, 8, self.dpi).unwrap();
		for y in 0..h {
			for x in 0..w {
				let (px, py) = ((f64::from(x) + 0.5) * mm, (f64::from(y) + 0.5) * mm);
				let mut c = self.lid;
				for it in self.items.iter().rev() {
					let (dx, dy) = (px - it.cx, py - it.cy);
					let (s, co) = it.angle.to_radians().sin_cos();
					let (u, v) = (dx * co + dy * s, -dx * s + dy * co);
					if u.abs() <= it.w / 2.0 && v.abs() <= it.h / 2.0 {
						let t = (v + it.h / 2.0) / it.h;
						let tex = (u * 0.9).sin() * (v * 1.3).cos() * 3.0;
						for k in 0..3 {
							let a = f64::from(it.top[k]);
							let b = f64::from(it.bottom[k]);
							c[k] = (a + (b - a) * t + tex).clamp(0.0, 255.0) as u8;
						}
						break;
					}
				}
				if self.noise > 0 {
					let n = hash(u64::from(y) * 100_003 + u64::from(x));
					for k in 0..3 {
						let d = ((n >> (k * 8)) & 0xff) as f64 / 255.0 * 2.0 - 1.0;
						c[k] =
							(f64::from(c[k]) + d * f64::from(self.noise)).clamp(0.0, 255.0) as u8;
					}
				}
				let i = x as usize * 3;
				let row = (y as usize) * r.params().bytes_per_row();
				r.data_mut()[row + i..row + i + 3].copy_from_slice(&c);
			}
		}
		r
	}
}

/// The mock flatbed's preview, as the app would take it.
pub fn mock_preview(document_on_glass: bool) -> Raster {
	let mut backend = MockBackend::new().with_options(MockOptions {
		document_on_glass,
		..MockOptions::default()
	});
	let mut dev = backend.open(&MOCK_FLATBED.into()).unwrap();
	let caps = dev.capabilities().unwrap().normalised();
	let s = ScanSettings::defaults_for(&caps);
	let (s, _) = s.validated(&caps);
	let req = s.request(&caps, true).unwrap();
	let mut stream = dev.start(&req).unwrap();
	let params = stream.params();
	let mut data = Vec::new();
	while stream.read_rows(&mut data, 64).unwrap() > 0 {}
	let h = (data.len() / params.bytes_per_row()) as u32;
	Raster::from_data(params, h, data).unwrap()
}

/// The mock's items as ground truth, from its scene definition, for a glass of `w` by `h` mm.
pub fn mock_truth(w: f64, h: f64) -> Vec<(Rect, f64)> {
	let r = |cx: f64, cy: f64, ww: f64, hh: f64| Rect::new(cx - ww / 2.0, cy - hh / 2.0, ww, hh);
	vec![
		(r(0.30 * w, 0.30 * h, 0.36 * w, 0.25 * h), 7.0),
		(r(0.68 * w, 0.62 * h, 0.30 * w, 0.38 * h), -12.0),
		(r(0.25 * w, 0.80 * h, 85.6, 54.0), 0.0),
	]
}

/// Best match for each truth item among the found: its IoU, or 0.
pub fn score(truth: &[(Rect, f64)], found: &[DetectedItem]) -> Vec<f64> {
	truth
		.iter()
		.map(|(r, a)| found.iter().map(|f| f.iou(r, *a)).fold(0.0, f64::max))
		.collect()
}

/// The angle difference in degrees, modulo 90 (a rectangle looks the same turned a quarter).
pub fn angle_error(a: f64, b: f64) -> f64 {
	let d = (a - b).rem_euclid(90.0);
	d.min(90.0 - d)
}
