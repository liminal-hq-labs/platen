// The synthetic glass: a deterministic scene sampled at any resolution.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use platen_core::SourceKind;

/// A splitmix64 hash, so the mock needs no random-number crate.
pub(crate) fn hash(mut x: u64) -> u64 {
	x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
	x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
	x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
	x ^ (x >> 31)
}

type Rgb = [u8; 3];

#[derive(Clone, Copy)]
enum Fill {
	Solid(Rgb),
	/// Top to bottom, with a little deterministic texture.
	Photo(Rgb, Rgb),
	/// Lines of text-like dashes on paper.
	Text {
		seed: u64,
	},
}

struct Shape {
	cx: f64,
	cy: f64,
	hw: f64,
	hh: f64,
	cos: f64,
	sin: f64,
	bbox: (f64, f64, f64, f64),
	fill: Fill,
}

impl Shape {
	fn new(cx: f64, cy: f64, w: f64, h: f64, angle_deg: f64, fill: Fill) -> Self {
		let (sin, cos) = angle_deg.to_radians().sin_cos();
		let (hw, hh) = (w / 2.0, h / 2.0);
		let ex = hw * cos.abs() + hh * sin.abs();
		let ey = hw * sin.abs() + hh * cos.abs();
		Self {
			cx,
			cy,
			hw,
			hh,
			cos,
			sin,
			bbox: (cx - ex, cy - ey, cx + ex, cy + ey),
			fill,
		}
	}
}

/// A scene in device millimetres.
pub(crate) struct Scene {
	base: Rgb,
	shapes: Vec<Shape>,
}

/// The lid's tone: what an empty glass reads as.
pub(crate) const LID: Rgb = [236, 236, 233];

impl Scene {
	/// The scene for one page of `source` on a glass of `width` by `height` millimetres.
	/// `side` is 0 for fronts and 1 for backs of duplex sheets.
	pub(crate) fn new(
		kind: SourceKind,
		width: f64,
		height: f64,
		seed: u64,
		document_on_glass: bool,
		blank: bool,
	) -> Self {
		let (w, h) = (width, height);
		let mut shapes = Vec::new();
		let base = match kind {
			SourceKind::Feeder | SourceKind::FeederDuplex => {
				if !blank {
					shapes.push(Shape::new(w / 2.0, h / 2.0, w, h, 0.0, Fill::Text { seed }));
				}
				[250, 250, 247]
			}
			SourceKind::Transparency => {
				shapes.push(Shape::new(
					w / 2.0,
					h / 2.0,
					w * 0.8,
					h * 0.96,
					0.0,
					Fill::Solid([14, 12, 11]),
				));
				for i in 0..4 {
					let cy = h * (0.15 + 0.23 * f64::from(i));
					let a =
						[[60, 90, 160], [170, 110, 60], [60, 140, 80], [150, 70, 120]][i as usize];
					let b = [
						[200, 220, 250],
						[250, 220, 150],
						[190, 235, 170],
						[240, 190, 220],
					][i as usize];
					shapes.push(Shape::new(
						w / 2.0,
						cy,
						w * 0.62,
						h * 0.17,
						0.0,
						Fill::Photo(a, b),
					));
				}
				[6, 6, 6]
			}
			_ => {
				shapes.push(Shape::new(
					0.30 * w,
					0.30 * h,
					0.36 * w,
					0.25 * h,
					7.0,
					Fill::Photo([70, 120, 190], [235, 200, 140]),
				));
				shapes.push(Shape::new(
					0.68 * w,
					0.62 * h,
					0.30 * w,
					0.38 * h,
					-12.0,
					Fill::Photo([40, 90, 50], [220, 230, 170]),
				));
				shapes.push(Shape::new(
					0.25 * w,
					0.80 * h,
					85.6_f64.min(w * 0.8),
					54.0_f64.min(h * 0.5),
					0.0,
					Fill::Solid([200, 60, 50]),
				));
				if document_on_glass {
					shapes.push(Shape::new(
						w / 2.0,
						h / 2.0,
						w * 0.97,
						h * 0.97,
						1.5,
						Fill::Text { seed },
					));
				}
				LID
			}
		};
		Self { base, shapes }
	}

	/// The shapes whose bounding box reaches the row at `y`, front to back: most rows of a glass
	/// touch few or none, which keeps a preview fast.
	pub(crate) fn row_shapes(&self, y: f64) -> Vec<usize> {
		(0..self.shapes.len())
			.rev()
			.filter(|i| y >= self.shapes[*i].bbox.1 && y <= self.shapes[*i].bbox.3)
			.collect()
	}

	/// The colour at a point, in millimetres, looking only at `candidates` (from `row_shapes`).
	pub(crate) fn sample(&self, candidates: &[usize], x: f64, y: f64) -> Rgb {
		for s in candidates.iter().map(|i| &self.shapes[*i]) {
			if x < s.bbox.0 || x > s.bbox.2 || y < s.bbox.1 || y > s.bbox.3 {
				continue;
			}
			let (dx, dy) = (x - s.cx, y - s.cy);
			let u = dx * s.cos + dy * s.sin;
			let v = -dx * s.sin + dy * s.cos;
			if u.abs() > s.hw || v.abs() > s.hh {
				continue;
			}
			return match s.fill {
				Fill::Solid(c) => c,
				Fill::Photo(top, bottom) => {
					let t = (v + s.hh) / (2.0 * s.hh);
					let tex = (u * 0.9).sin() * (v * 1.3).cos() * 7.0;
					let mix = |a: u8, b: u8| {
						(f64::from(a) + (f64::from(b) - f64::from(a)) * t + tex).clamp(0.0, 255.0)
							as u8
					};
					[
						mix(top[0], bottom[0]),
						mix(top[1], bottom[1]),
						mix(top[2], bottom[2]),
					]
				}
				Fill::Text { seed } => text(seed, u + s.hw, v + s.hh, s.hw * 2.0, s.hh * 2.0),
			};
		}
		self.base
	}
}

fn text(seed: u64, lu: f64, lv: f64, w: f64, h: f64) -> Rgb {
	const PAPER: Rgb = [250, 250, 247];
	const INK: Rgb = [28, 28, 32];
	let margin = 15.0;
	let pitch = 6.0;
	if lu < margin || lu > w - margin || lv < margin || lv > h - margin {
		return PAPER;
	}
	let line = ((lv - margin) / pitch).floor();
	let frac = (lv - margin) - line * pitch;
	if !(pitch * 0.3..pitch * 0.7).contains(&frac) {
		return PAPER;
	}
	let line_no = line as u64;
	if line_no % 9 == 8 {
		return PAPER; // a paragraph gap
	}
	let span = w - 2.0 * margin;
	let len = span * (0.55 + 0.45 * (hash(seed ^ line_no) % 1000) as f64 / 1000.0);
	let x = lu - margin;
	if x > len {
		return PAPER;
	}
	let word = (x / 14.0).floor() as u64;
	let in_gap = x - word as f64 * 14.0 > 11.0;
	let skip = hash(seed ^ (line_no << 20) ^ word).is_multiple_of(7);
	if in_gap || skip { PAPER } else { INK }
}
