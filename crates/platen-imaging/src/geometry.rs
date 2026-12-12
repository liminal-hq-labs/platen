// Geometry on rasters: crop, quarter turns, free-angle rotation, straightening and deskew.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Geometry on [`Raster`]s (WP-PLT-13, PLT-111 to PLT-114).
//!
//! Every function takes a raster and returns a new one with the same colour space, depth and
//! resolution. Angles are in degrees, positive clockwise on screen, as in [`Selection`].
//! 1-bit rasters are handled by widening to 8-bit grey and thresholding back at the end.

use platen_core::{ColourSpace, MM_PER_INCH, PageParams, Raster, Rect, Rotation, Selection};

/// A rectangle of whole pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelRect {
	/// Left column.
	pub x: u32,
	/// Top row.
	pub y: u32,
	/// Width in pixels.
	pub w: u32,
	/// Height in pixels.
	pub h: u32,
}

/// What lies beyond the raster's edge when a turned picture is sampled there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
	/// A flat colour (8-bit red, green, blue; grey uses their mean, 16-bit scales up).
	Colour([u8; 3]),
	/// The nearest edge pixel, repeated.
	Replicate,
}

impl Edge {
	/// White, the usual lid.
	pub const WHITE: Edge = Edge::Colour([255, 255, 255]);
}

/// How big the output of [`rotate`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Canvas {
	/// The same size, so the corners are cut off and the edge fill shows at the sides.
	Keep,
	/// Large enough to hold the whole turned picture.
	Expand,
}

// ---------------------------------------------------------------------------------------------
// Crop and quarter turns

/// Copies a rectangle of pixels, clipped to the raster; `None` when nothing is left.
pub fn crop(raster: &Raster, rect: PixelRect) -> Option<Raster> {
	let (rw, rh) = (raster.width(), raster.height());
	let x1 = rect.x.saturating_add(rect.w).min(rw);
	let y1 = rect.y.saturating_add(rect.h).min(rh);
	if rect.x >= x1 || rect.y >= y1 {
		return None;
	}
	let (w, h) = (x1 - rect.x, y1 - rect.y);
	let params = PageParams {
		width: w,
		height: Some(h),
		..raster.params()
	};
	if raster.params().depth == 1 {
		let mut out = Raster::new(w, h, ColourSpace::Grey, 1, params.dpi)?;
		for y in 0..h {
			for x in 0..w {
				if bit(raster, rect.x + x, rect.y + y) {
					set_bit(&mut out, x, y);
				}
			}
		}
		return Some(out);
	}
	let bpp = bytes_per_pixel(raster);
	let mut data = Vec::with_capacity(w as usize * h as usize * bpp);
	for y in rect.y..y1 {
		let row = raster.row(y);
		data.extend_from_slice(&row[rect.x as usize * bpp..x1 as usize * bpp]);
	}
	Raster::from_data(params, h, data)
}

/// Crops a rectangle in millimetres from the raster's top-left corner, rounded outward to whole
/// pixels.
pub fn crop_mm(raster: &Raster, rect: &Rect) -> Option<Raster> {
	let px = f64::from(raster.params().dpi) / MM_PER_INCH;
	let x0 = (rect.x * px).floor().max(0.0);
	let y0 = (rect.y * px).floor().max(0.0);
	let x1 = (rect.right() * px).ceil().max(0.0);
	let y1 = (rect.bottom() * px).ceil().max(0.0);
	crop(
		raster,
		PixelRect {
			x: x0 as u32,
			y: y0 as u32,
			w: (x1 - x0) as u32,
			h: (y1 - y0) as u32,
		},
	)
}

/// Turns the picture by whole quarter turns, clockwise.
pub fn rotate_quarters(raster: &Raster, turns: Rotation) -> Raster {
	let n = turns.count() % 4;
	if n == 0 {
		return raster.clone();
	}
	if raster.params().depth == 1 {
		let grey = widen_1bit(raster);
		return narrow_1bit(&rotate_quarters(&grey, turns));
	}
	let (w, h) = (raster.width() as usize, raster.height() as usize);
	let bpp = bytes_per_pixel(raster);
	let (ow, oh) = if n == 2 { (w, h) } else { (h, w) };
	let mut out = vec![0u8; ow * oh * bpp];
	for y in 0..h {
		let row = raster.row(y as u32);
		for x in 0..w {
			let (ox, oy) = match n {
				1 => (h - 1 - y, x),
				2 => (w - 1 - x, h - 1 - y),
				_ => (y, w - 1 - x),
			};
			let o = (oy * ow + ox) * bpp;
			out[o..o + bpp].copy_from_slice(&row[x * bpp..(x + 1) * bpp]);
		}
	}
	let params = PageParams {
		width: ow as u32,
		height: Some(oh as u32),
		..raster.params()
	};
	Raster::from_data(params, oh as u32, out).expect("sizes match by construction")
}

// ---------------------------------------------------------------------------------------------
// Free-angle rotation

/// Turns the whole picture clockwise by `angle_deg` about its centre, with bilinear sampling.
pub fn rotate(raster: &Raster, angle_deg: f64, canvas: Canvas, edge: Edge) -> Raster {
	let (w, h) = (f64::from(raster.width()), f64::from(raster.height()));
	let (s, c) = angle_deg.to_radians().sin_cos();
	let (ow, oh) = match canvas {
		Canvas::Keep => (w, h),
		Canvas::Expand => (
			(w * c.abs() + h * s.abs()).ceil(),
			(w * s.abs() + h * c.abs()).ceil(),
		),
	};
	// Output pixels are the picture turned by `angle`, so each looks up the source turned back.
	resample(
		raster,
		(w / 2.0, h / 2.0),
		(ow as u32, oh as u32),
		-angle_deg,
		edge,
	)
}

/// Takes the rectangle with centre (`cx`, `cy`), size `w` by `h` and tilt `angle_deg` (all in
/// pixels and degrees) out of the raster as an upright picture of `round(w)` by `round(h)`
/// pixels: crop and straighten in one resampling.
pub fn extract_rect(
	raster: &Raster,
	(cx, cy): (f64, f64),
	(w, h): (f64, f64),
	angle_deg: f64,
	edge: Edge,
) -> Option<Raster> {
	let (ow, oh) = (w.round(), h.round());
	if !(ow >= 1.0 && oh >= 1.0) || ow > 65_536.0 || oh > 65_536.0 {
		return None;
	}
	Some(resample(
		raster,
		(cx, cy),
		(ow as u32, oh as u32),
		angle_deg,
		edge,
	))
}

/// Extracts a selection: its tilted rectangle straightened, then its output quarter turn.
/// `origin_mm` is where the raster's top-left corner lies in the selection's coordinates (the
/// scanned area's corner; zero for a preview of the whole glass).
pub fn extract_selection(
	raster: &Raster,
	selection: &Selection,
	origin_mm: (f64, f64),
	edge: Edge,
) -> Option<Raster> {
	let px = f64::from(raster.params().dpi) / MM_PER_INCH;
	let (cx, cy) = selection.rect.centre();
	let out = extract_rect(
		raster,
		((cx - origin_mm.0) * px, (cy - origin_mm.1) * px),
		(selection.rect.w * px, selection.rect.h * px),
		selection.angle_deg,
		edge,
	)?;
	Some(rotate_quarters(&out, selection.rotation))
}

/// Straightens a picture whose content is tilted by `skew_deg` clockwise (as
/// [`estimate_skew`] reports it): turns it back, expanding the canvas, with `edge` at the corners.
pub fn straighten(raster: &Raster, skew_deg: f64, edge: Edge) -> Raster {
	rotate(raster, -skew_deg, Canvas::Expand, edge)
}

/// The output pixel (i, j) is read from the source at `centre + R(angle) * (offset from the
/// output's centre)`, with R turning clockwise on screen.
fn resample(
	raster: &Raster,
	centre: (f64, f64),
	(ow, oh): (u32, u32),
	angle_deg: f64,
	edge: Edge,
) -> Raster {
	if raster.params().depth == 1 {
		let grey = widen_1bit(raster);
		return narrow_1bit(&resample(&grey, centre, (ow, oh), angle_deg, edge));
	}
	let params = PageParams {
		width: ow,
		height: Some(oh),
		..raster.params()
	};
	let mut out = Raster::from_data(params, oh, vec![0u8; params.bytes_per_row() * oh as usize])
		.expect("valid by construction");
	if raster.params().depth == 8 {
		resample_with::<U8>(raster, &mut out, centre, angle_deg, edge);
	} else {
		resample_with::<U16>(raster, &mut out, centre, angle_deg, edge);
	}
	out
}

trait Sample {
	const BYTES: usize;
	const MAX: f32;
	fn get(row: &[u8], index: usize) -> f32;
	fn put(row: &mut [u8], index: usize, v: f32);
}

struct U8;
struct U16;

impl Sample for U8 {
	const BYTES: usize = 1;
	const MAX: f32 = 255.0;
	fn get(row: &[u8], index: usize) -> f32 {
		f32::from(row[index])
	}
	fn put(row: &mut [u8], index: usize, v: f32) {
		row[index] = v.round().clamp(0.0, 255.0) as u8;
	}
}

impl Sample for U16 {
	const BYTES: usize = 2;
	const MAX: f32 = 65535.0;
	fn get(row: &[u8], index: usize) -> f32 {
		f32::from(u16::from_le_bytes([row[index * 2], row[index * 2 + 1]]))
	}
	fn put(row: &mut [u8], index: usize, v: f32) {
		let n = v.round().clamp(0.0, 65535.0) as u16;
		row[index * 2..index * 2 + 2].copy_from_slice(&n.to_le_bytes());
	}
}

fn resample_with<S: Sample>(
	src: &Raster,
	out: &mut Raster,
	(cx, cy): (f64, f64),
	angle_deg: f64,
	edge: Edge,
) {
	let channels = src.params().space.channels();
	let (sw, sh) = (src.width() as i64, src.height() as i64);
	let (ow, oh) = (out.width() as usize, out.height() as usize);
	let (s, c) = angle_deg.to_radians().sin_cos();
	let fill: Vec<f32> = {
		let scale = S::MAX / 255.0;
		let [r, g, b] = match edge {
			Edge::Colour(rgb) => rgb,
			Edge::Replicate => [0, 0, 0],
		};
		if channels == 1 {
			vec![((f32::from(r) + f32::from(g) + f32::from(b)) / 3.0) * scale]
		} else {
			vec![
				f32::from(r) * scale,
				f32::from(g) * scale,
				f32::from(b) * scale,
			]
		}
	};
	let replicate = edge == Edge::Replicate;
	let fetch = |x: i64, y: i64, ch: usize| -> f32 {
		if x < 0 || y < 0 || x >= sw || y >= sh {
			if replicate {
				let (xc, yc) = (x.clamp(0, sw - 1), y.clamp(0, sh - 1));
				return S::get(src.row(yc as u32), xc as usize * channels + ch);
			}
			return fill[ch];
		}
		S::get(src.row(y as u32), x as usize * channels + ch)
	};
	let (hx, hy) = (ow as f64 / 2.0, oh as f64 / 2.0);
	let _ = S::BYTES;
	for j in 0..oh {
		let v = j as f64 + 0.5 - hy;
		let mut row = vec![0u8; out.params().bytes_per_row()];
		for i in 0..ow {
			let u = i as f64 + 0.5 - hx;
			// Source position in continuous pixel coordinates, then to sample-grid coordinates.
			let sx = cx + u * c - v * s - 0.5;
			let sy = cy + u * s + v * c - 0.5;
			let (x0, y0) = (sx.floor(), sy.floor());
			let (fx, fy) = ((sx - x0) as f32, (sy - y0) as f32);
			let (x0, y0) = (x0 as i64, y0 as i64);
			for ch in 0..channels {
				let top = fetch(x0, y0, ch) * (1.0 - fx) + fetch(x0 + 1, y0, ch) * fx;
				let bottom = fetch(x0, y0 + 1, ch) * (1.0 - fx) + fetch(x0 + 1, y0 + 1, ch) * fx;
				S::put(&mut row, i * channels + ch, top * (1.0 - fy) + bottom * fy);
			}
		}
		let n = row.len();
		out.data_mut()[j * n..(j + 1) * n].copy_from_slice(&row);
	}
}

// ---------------------------------------------------------------------------------------------
// Deskew

/// The residual tilt of a page or photo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skew {
	/// The content's tilt in degrees, positive clockwise; [`straighten`] with it makes it level.
	pub angle_deg: f64,
	/// How clearly the lines stood out, 0 to 1. Under about 0.1 the angle is a guess.
	pub confidence: f64,
}

/// Estimates how far the content of a page or photo is tilted, by finding the angle at which
/// its strong edges (text lines, the borders of a picture) line up in rows and columns.
/// Searches `-max_deg..=max_deg`; `None` when there is too little to go on.
pub fn estimate_skew(raster: &Raster, max_deg: f64) -> Option<Skew> {
	let (grey, w, h) = reduced_grey(raster, 900);
	if w < 16 || h < 16 {
		return None;
	}
	// Gradient strength; keep the strongest pixels.
	let mut g = vec![0u16; w * h];
	let mut hist = [0u32; 1021];
	for y in 1..h - 1 {
		for x in 1..w - 1 {
			let at = |dx: usize, dy: usize| i32::from(grey[(y + dy - 1) * w + x + dx - 1]);
			let gx = (at(2, 0) + 2 * at(2, 1) + at(2, 2)) - (at(0, 0) + 2 * at(0, 1) + at(0, 2));
			let gy = (at(0, 2) + 2 * at(1, 2) + at(2, 2)) - (at(0, 0) + 2 * at(1, 0) + at(2, 0));
			let m = ((gx.abs() + gy.abs()) / 4) as u16;
			g[y * w + x] = m;
			hist[m as usize] += 1;
		}
	}
	// The threshold keeps about the strongest 4%, and nothing under 24 levels.
	let total: u32 = hist.iter().sum();
	let mut run = 0;
	let mut thr = 1020;
	for (v, n) in hist.iter().enumerate().rev() {
		run += n;
		if run >= total / 25 {
			thr = v;
			break;
		}
	}
	let thr = thr.max(24) as u16;
	let mut points: Vec<(f32, f32)> = Vec::new();
	let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
	for y in 1..h - 1 {
		for x in 1..w - 1 {
			if g[y * w + x] >= thr {
				points.push((x as f32 - cx, y as f32 - cy));
			}
		}
	}
	if points.len() < 200 {
		return None;
	}
	let stride = points.len().div_ceil(40_000);
	let points: Vec<(f32, f32)> = points.into_iter().step_by(stride).collect();
	let reach = (w * w + h * h) as f32;
	let bins = reach.sqrt().ceil() as usize + 2;

	let score = |deg: f64| -> f64 {
		let (s, c) = (deg.to_radians().sin() as f32, deg.to_radians().cos() as f32);
		let mut rows = vec![0u32; bins];
		let mut cols = vec![0u32; bins];
		let off = bins as f32 / 2.0;
		for (x, y) in &points {
			let yr = y * c - x * s + off;
			let xr = x * c + y * s + off;
			rows[(yr as usize).min(bins - 1)] += 1;
			cols[(xr as usize).min(bins - 1)] += 1;
		}
		let sq = |v: &[u32]| v.iter().map(|n| f64::from(*n) * f64::from(*n)).sum::<f64>();
		sq(&rows) + sq(&cols)
	};

	let max_deg = max_deg.abs().max(0.1);
	let coarse = 0.2;
	let steps = (max_deg / coarse).floor() as i32;
	let mut scores: Vec<(f64, f64)> = (-steps..=steps)
		.map(|k| {
			let a = f64::from(k) * coarse;
			(a, score(a))
		})
		.collect();
	let (mut best_a, mut best_s) = scores
		.iter()
		.copied()
		.max_by(|a, b| a.1.total_cmp(&b.1))
		.expect("at least one angle");
	let centre = best_a;
	for k in -10..=10 {
		let a = centre + f64::from(k) * 0.02;
		let s = score(a);
		if s > best_s {
			best_s = s;
			best_a = a;
		}
	}
	scores.sort_by(|a, b| a.1.total_cmp(&b.1));
	let median = scores[scores.len() / 2].1;
	let confidence = if best_s > 0.0 {
		((best_s - median) / best_s).clamp(0.0, 1.0)
	} else {
		0.0
	};
	Some(Skew {
		angle_deg: best_a,
		confidence,
	})
}

/// Residual angle, then the picture made level: the two steps the Straighten switch does.
/// Returns the straightened raster and the skew found, or the input unchanged when the
/// estimate is not confident enough (`min_confidence`).
pub fn deskew(
	raster: &Raster,
	max_deg: f64,
	min_confidence: f64,
	edge: Edge,
) -> (Raster, Option<Skew>) {
	match estimate_skew(raster, max_deg) {
		Some(sk) if sk.confidence >= min_confidence && sk.angle_deg.abs() > 0.02 => {
			(straighten(raster, sk.angle_deg, edge), Some(sk))
		}
		other => (raster.clone(), other),
	}
}

// ---------------------------------------------------------------------------------------------
// Helpers

fn bytes_per_pixel(raster: &Raster) -> usize {
	let p = raster.params();
	p.space.channels() * usize::from(p.depth / 8)
}

fn bit(raster: &Raster, x: u32, y: u32) -> bool {
	raster.row(y)[x as usize / 8] >> (7 - x % 8) & 1 == 1
}

fn set_bit(raster: &mut Raster, x: u32, y: u32) {
	let n = raster.params().bytes_per_row();
	raster.data_mut()[y as usize * n + x as usize / 8] |= 0x80 >> (x % 8);
}

/// A 1-bit raster (set bit is black) as 8-bit grey.
fn widen_1bit(raster: &Raster) -> Raster {
	let (w, h) = (raster.width(), raster.height());
	let mut out = Raster::new(w, h, ColourSpace::Grey, 8, raster.params().dpi).expect("valid");
	for y in 0..h {
		for x in 0..w {
			out.data_mut()[(y * w + x) as usize] = if bit(raster, x, y) { 0 } else { 255 };
		}
	}
	out
}

fn narrow_1bit(grey: &Raster) -> Raster {
	let (w, h) = (grey.width(), grey.height());
	let mut out = Raster::new(w, h, ColourSpace::Grey, 1, grey.params().dpi).expect("valid");
	for y in 0..h {
		for x in 0..w {
			if grey.row(y)[x as usize] < 128 {
				set_bit(&mut out, x, y);
			}
		}
	}
	out
}

/// 8-bit luma, reduced by whole-number box averaging until the long side is at most `limit`.
fn reduced_grey(raster: &Raster, limit: usize) -> (Vec<u8>, usize, usize) {
	let (w, h) = (raster.width() as usize, raster.height() as usize);
	let rgba = raster.to_rgba8();
	let factor = w.max(h).div_ceil(limit).max(1);
	let (ow, oh) = (w / factor, h / factor);
	let mut out = vec![0u8; ow * oh];
	for y in 0..oh {
		for x in 0..ow {
			let mut sum = 0u32;
			for dy in 0..factor {
				for dx in 0..factor {
					let i = ((y * factor + dy) * w + x * factor + dx) * 4;
					sum += (u32::from(rgba[i]) * 299
						+ u32::from(rgba[i + 1]) * 587
						+ u32::from(rgba[i + 2]) * 114)
						/ 1000;
				}
			}
			out[y * ow + x] = (sum / (factor * factor) as u32) as u8;
		}
	}
	(out, ow, oh)
}
