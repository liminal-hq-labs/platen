// Shared plumbing of the area corrections: planes, blurs, reductions and rank filters.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! What the six area corrections share (WP-PLT-23, PLT-220 to PLT-230). Every function is pure
//! and uses integers or `f32` in a fixed order, so the result is the same on every platform.
//!
//! The corrections work on a [`Img`]: the raster's samples as `u16` in their own range (255 or
//! 65,535) and, for the steps that look at brightness only, a 16-bit luma plane.

use platen_core::{MM_PER_INCH, Raster};

use super::colour::luma;
use super::lut::{S8, S16, Sample};
use super::{BAND_ROWS, Cancel, RenderError};

/// Pixels per millimetre at `dpi`.
pub(crate) fn px_per_mm(dpi: u32) -> f64 {
	f64::from(dpi.max(1)) / MM_PER_INCH
}

/// A raster's samples as `u16`, interleaved, in the raster's own range.
pub(crate) struct Img {
	pub w: usize,
	pub h: usize,
	/// Channels: 1 or 3.
	pub n: usize,
	/// The largest sample: 255 or 65,535.
	pub max: u32,
	pub data: Vec<u16>,
}

impl Img {
	/// Reads an 8-bit or 16-bit raster (1-bit pages are widened before the chain).
	pub fn load(r: &Raster) -> Img {
		let p = r.params();
		let (w, h) = (p.width as usize, r.height() as usize);
		let n = p.space.channels();
		let mut data = vec![0u16; w * h * n];
		let stride = p.bytes_per_row();
		for (y, row) in r.data().chunks_exact(stride).enumerate() {
			let out = &mut data[y * w * n..(y + 1) * w * n];
			if p.depth == 8 {
				for (i, o) in out.iter_mut().enumerate() {
					*o = S8::get(row, i) as u16;
				}
			} else {
				for (i, o) in out.iter_mut().enumerate() {
					*o = S16::get(row, i) as u16;
				}
			}
		}
		Img {
			w,
			h,
			n,
			max: if p.depth == 8 { S8::MAX } else { S16::MAX },
			data,
		}
	}

	/// Writes the samples back into `r`, which must have the shape it was loaded from.
	pub fn store(&self, r: &mut Raster) {
		let p = r.params();
		let stride = p.bytes_per_row();
		let (w, n) = (self.w, self.n);
		for (y, row) in r.data_mut().chunks_exact_mut(stride).enumerate() {
			let src = &self.data[y * w * n..(y + 1) * w * n];
			if p.depth == 8 {
				for (i, v) in src.iter().enumerate() {
					S8::put(row, i, u32::from(*v));
				}
			} else {
				for (i, v) in src.iter().enumerate() {
					S16::put(row, i, u32::from(*v));
				}
			}
		}
	}

	/// The luma (Rec. 709 for colour) scaled to 0..=65,535.
	pub fn luma16(&self) -> Vec<u16> {
		let k = 65_535 / self.max; // 257 for 8-bit, 1 for 16-bit
		if self.n == 1 {
			return self
				.data
				.iter()
				.map(|&v| (u32::from(v) * k) as u16)
				.collect();
		}
		self.data
			.chunks_exact(3)
			.map(|p| (luma(u32::from(p[0]), u32::from(p[1]), u32::from(p[2])) * k) as u16)
			.collect()
	}

	/// One channel as its own plane.
	pub fn plane(&self, c: usize) -> Vec<u16> {
		self.data.iter().skip(c).step_by(self.n).copied().collect()
	}

	/// Writes one channel back.
	pub fn set_plane(&mut self, c: usize, plane: &[u16]) {
		for (d, &v) in self.data.iter_mut().skip(c).step_by(self.n).zip(plane) {
			*d = v;
		}
	}

	/// Adds a 16-bit-scaled change of brightness to every channel of pixel `i`.
	#[inline]
	pub fn add_delta(&mut self, i: usize, delta16: i32) {
		let d = (delta16 as f32 * (self.max as f32 / 65_535.0)).round() as i32;
		if d == 0 {
			return;
		}
		let m = self.max as i32;
		for v in &mut self.data[i * self.n..(i + 1) * self.n] {
			*v = (i32::from(*v) + d).clamp(0, m) as u16;
		}
	}
}

/// Checks the cancel flag once per [`BAND_ROWS`] rows.
#[inline]
pub(crate) fn check(cancel: &Cancel, row: usize) -> Result<(), RenderError> {
	if row.is_multiple_of(BAND_ROWS) && cancel.is_cancelled() {
		return Err(RenderError::Cancelled);
	}
	Ok(())
}

/// The largest sigma, in pixels, blurred with a true Gaussian kernel; above it, three box blurs.
const DIRECT_SIGMA: f64 = 3.0;

/// Blurs a plane with a Gaussian of `sigma` pixels (edges repeat). Sigma under a quarter of a
/// pixel changes nothing.
pub(crate) fn gaussian(
	plane: &[u16],
	w: usize,
	h: usize,
	sigma: f64,
	cancel: &Cancel,
) -> Result<Vec<u16>, RenderError> {
	if sigma < 0.25 || w == 0 || h == 0 {
		return Ok(plane.to_vec());
	}
	if sigma <= DIRECT_SIGMA {
		return direct_gaussian(plane, w, h, sigma, cancel);
	}
	// Three equal boxes: variance 3 * (width^2 - 1) / 12.
	let r = (((4.0 * sigma * sigma + 1.0).sqrt() - 1.0) / 2.0)
		.round()
		.max(1.0) as usize;
	let mut cur = plane.to_vec();
	for _ in 0..3 {
		box_h(&mut cur, w, h, r, cancel)?;
		box_v(&mut cur, w, h, r, cancel)?;
	}
	Ok(cur)
}

fn direct_gaussian(
	plane: &[u16],
	w: usize,
	h: usize,
	sigma: f64,
	cancel: &Cancel,
) -> Result<Vec<u16>, RenderError> {
	let rad = (sigma * 3.0).ceil() as usize;
	let mut k: Vec<f32> = (0..=2 * rad)
		.map(|i| {
			let d = i as f64 - rad as f64;
			(-d * d / (2.0 * sigma * sigma)).exp() as f32
		})
		.collect();
	let sum: f32 = k.iter().sum();
	for v in &mut k {
		*v /= sum;
	}
	let mut tmp = vec![0f32; w * h];
	for y in 0..h {
		check(cancel, y)?;
		let src = &plane[y * w..(y + 1) * w];
		let dst = &mut tmp[y * w..(y + 1) * w];
		for (x, o) in dst.iter_mut().enumerate() {
			let mut acc = 0f32;
			if x >= rad && x + rad < w {
				for (j, kv) in k.iter().enumerate() {
					acc += kv * f32::from(src[x + j - rad]);
				}
			} else {
				for (j, kv) in k.iter().enumerate() {
					let xi = (x + j).saturating_sub(rad).min(w - 1);
					acc += kv * f32::from(src[xi]);
				}
			}
			*o = acc;
		}
	}
	let mut out = vec![0u16; w * h];
	let mut acc = vec![0f32; w];
	for y in 0..h {
		check(cancel, y)?;
		acc.fill(0.0);
		for (j, kv) in k.iter().enumerate() {
			let yi = (y + j).saturating_sub(rad).min(h - 1);
			let row = &tmp[yi * w..(yi + 1) * w];
			for (a, &v) in acc.iter_mut().zip(row) {
				*a += kv * v;
			}
		}
		for (o, &a) in out[y * w..(y + 1) * w].iter_mut().zip(&acc) {
			*o = (a + 0.5) as u16;
		}
	}
	Ok(out)
}

fn box_h(p: &mut [u16], w: usize, h: usize, r: usize, cancel: &Cancel) -> Result<(), RenderError> {
	let n = (2 * r + 1) as u32;
	let mut row_copy = vec![0u16; w];
	for y in 0..h {
		check(cancel, y)?;
		let row = &mut p[y * w..(y + 1) * w];
		row_copy.copy_from_slice(row);
		let at = |i: isize| u32::from(row_copy[i.clamp(0, w as isize - 1) as usize]);
		let mut sum: u32 = (-(r as isize)..=r as isize).map(at).sum();
		for x in 0..w {
			row[x] = ((sum + n / 2) / n) as u16;
			sum = sum + at((x + r + 1) as isize) - at(x as isize - r as isize);
		}
	}
	Ok(())
}

fn box_v(p: &mut [u16], w: usize, h: usize, r: usize, cancel: &Cancel) -> Result<(), RenderError> {
	let n = (2 * r + 1) as u32;
	let src = p.to_vec();
	let row_at = |i: isize| {
		let i = i.clamp(0, h as isize - 1) as usize;
		&src[i * w..(i + 1) * w]
	};
	let mut col = vec![0u32; w];
	for k in -(r as isize)..=r as isize {
		for (c, &v) in col.iter_mut().zip(row_at(k)) {
			*c += u32::from(v);
		}
	}
	for y in 0..h {
		check(cancel, y)?;
		for (o, &c) in p[y * w..(y + 1) * w].iter_mut().zip(&col) {
			*o = ((c + n / 2) / n) as u16;
		}
		let (add, sub) = (
			row_at((y + r + 1) as isize),
			row_at(y as isize - r as isize),
		);
		for ((c, &a), &s) in col.iter_mut().zip(add).zip(sub) {
			*c = *c + u32::from(a) - u32::from(s);
		}
	}
	Ok(())
}

/// Averages `f` by `f` blocks (the last ones are smaller). Returns the plane and its size.
pub(crate) fn reduce(plane: &[u16], w: usize, h: usize, f: usize) -> (Vec<u16>, usize, usize) {
	if f <= 1 {
		return (plane.to_vec(), w, h);
	}
	let (rw, rh) = (w.div_ceil(f), h.div_ceil(f));
	let mut out = vec![0u16; rw * rh];
	for by in 0..rh {
		let (y0, y1) = (by * f, ((by + 1) * f).min(h));
		for bx in 0..rw {
			let (x0, x1) = (bx * f, ((bx + 1) * f).min(w));
			let mut s = 0u64;
			for y in y0..y1 {
				s += plane[y * w + x0..y * w + x1]
					.iter()
					.map(|&v| u64::from(v))
					.sum::<u64>();
			}
			let c = ((y1 - y0) * (x1 - x0)) as u64;
			out[by * rw + bx] = ((s + c / 2) / c) as u16;
		}
	}
	(out, rw, rh)
}

/// Enlarges a reduced plane back to `w` by `h` with bilinear interpolation between block
/// centres.
pub(crate) fn upsample(
	small: &[u16],
	rw: usize,
	rh: usize,
	f: usize,
	w: usize,
	h: usize,
) -> Vec<u16> {
	if f <= 1 {
		return small.to_vec();
	}
	let axis = |n: usize, rn: usize| -> Vec<(usize, usize, f32)> {
		(0..n)
			.map(|i| {
				let s = ((i as f32 + 0.5) / f as f32 - 0.5).clamp(0.0, rn as f32 - 1.0);
				let i0 = s.floor() as usize;
				(i0, (i0 + 1).min(rn - 1), s - i0 as f32)
			})
			.collect()
	};
	let xs = axis(w, rw);
	let ys = axis(h, rh);
	let mut out = vec![0u16; w * h];
	for (y, &(y0, y1, fy)) in ys.iter().enumerate() {
		let (a, b) = (
			&small[y0 * rw..(y0 + 1) * rw],
			&small[y1 * rw..(y1 + 1) * rw],
		);
		for (x, &(x0, x1, fx)) in xs.iter().enumerate() {
			let top = f32::from(a[x0]) * (1.0 - fx) + f32::from(a[x1]) * fx;
			let bot = f32::from(b[x0]) * (1.0 - fx) + f32::from(b[x1]) * fx;
			out[y * w + x] = (top * (1.0 - fy) + bot * fy + 0.5) as u16;
		}
	}
	out
}

/// The reduction factor that puts a block at about `block_mm` millimetres (never under 1).
pub(crate) fn factor_for(dpi: u32, block_mm: f64) -> usize {
	((block_mm * px_per_mm(dpi)).round() as usize).max(1)
}

fn slide_row(
	row: &mut [u16],
	r: usize,
	is_min: bool,
	pad: &mut Vec<u16>,
	g: &mut Vec<u16>,
	hh: &mut Vec<u16>,
) {
	let w = row.len();
	let s = 2 * r + 1;
	let l = w + 2 * r;
	pad.clear();
	pad.extend(std::iter::repeat_n(row[0], r));
	pad.extend_from_slice(row);
	pad.extend(std::iter::repeat_n(row[w - 1], r));
	g.resize(l, 0);
	hh.resize(l, 0);
	let op = |a: u16, b: u16| if is_min { a.min(b) } else { a.max(b) };
	for j in 0..l {
		g[j] = if j % s == 0 {
			pad[j]
		} else {
			op(g[j - 1], pad[j])
		};
	}
	for j in (0..l).rev() {
		hh[j] = if (j + 1) % s == 0 || j == l - 1 {
			pad[j]
		} else {
			op(hh[j + 1], pad[j])
		};
	}
	for i in 0..w {
		row[i] = op(hh[i], g[i + s - 1]);
	}
}

fn rows_morph(
	p: &mut [u16],
	w: usize,
	h: usize,
	r: usize,
	is_min: bool,
	cancel: &Cancel,
) -> Result<(), RenderError> {
	let (mut pad, mut g, mut hh) = (Vec::new(), Vec::new(), Vec::new());
	for y in 0..h {
		check(cancel, y)?;
		slide_row(
			&mut p[y * w..(y + 1) * w],
			r,
			is_min,
			&mut pad,
			&mut g,
			&mut hh,
		);
	}
	Ok(())
}

fn transpose(p: &[u16], w: usize, h: usize) -> Vec<u16> {
	let mut out = vec![0u16; w * h];
	const T: usize = 32;
	for by in (0..h).step_by(T) {
		for bx in (0..w).step_by(T) {
			for y in by..(by + T).min(h) {
				for x in bx..(bx + T).min(w) {
					out[x * h + y] = p[y * w + x];
				}
			}
		}
	}
	out
}

/// Erosion (`is_min`) or dilation of a plane by a square of side `2 * r + 1`.
pub(crate) fn morph(
	plane: &[u16],
	w: usize,
	h: usize,
	r: usize,
	is_min: bool,
	cancel: &Cancel,
) -> Result<Vec<u16>, RenderError> {
	if r == 0 || w == 0 || h == 0 {
		return Ok(plane.to_vec());
	}
	let mut a = plane.to_vec();
	rows_morph(&mut a, w, h, r, is_min, cancel)?;
	let mut t = transpose(&a, w, h);
	rows_morph(&mut t, h, w, r, is_min, cancel)?;
	Ok(transpose(&t, h, w))
}

/// The grey-level opening: erosion, then dilation. Removes bright features narrower than the
/// square.
pub(crate) fn open(
	plane: &[u16],
	w: usize,
	h: usize,
	r: usize,
	cancel: &Cancel,
) -> Result<Vec<u16>, RenderError> {
	let e = morph(plane, w, h, r, true, cancel)?;
	morph(&e, w, h, r, false, cancel)
}

/// The grey-level closing: dilation, then erosion. Removes dark features narrower than the square.
pub(crate) fn close(
	plane: &[u16],
	w: usize,
	h: usize,
	r: usize,
	cancel: &Cancel,
) -> Result<Vec<u16>, RenderError> {
	let d = morph(plane, w, h, r, false, cancel)?;
	morph(&d, w, h, r, true, cancel)
}

/// The soft limit used by the unsharp mask: small changes pass, large ones saturate at `limit`
/// (a fraction of the range), which bounds halos.
#[inline]
pub(crate) fn soft_limit(d: f32, limit: f32) -> f32 {
	d / (1.0 + d.abs() / limit)
}

/// An unsharp mask on the luma: the change to add to each pixel, in 16-bit units. `amount` times
/// the difference from a Gaussian of `sigma` pixels, with the first `core` of the range ignored
/// (noise) and the rest limited softly to `limit`.
pub(crate) fn unsharp_delta(
	luma: &[u16],
	w: usize,
	h: usize,
	sigma: f64,
	amount: f32,
	cancel: &Cancel,
) -> Result<Vec<i32>, RenderError> {
	const CORE: f32 = 0.012;
	const LIMIT: f32 = 0.10;
	let blur = gaussian(luma, w, h, sigma, cancel)?;
	let mut out = vec![0i32; w * h];
	for y in 0..h {
		check(cancel, y)?;
		for i in y * w..(y + 1) * w {
			let d = (f32::from(luma[i]) - f32::from(blur[i])) / 65_535.0;
			let c = (d.abs() - CORE).max(0.0).copysign(d);
			out[i] = (soft_limit(amount * c, LIMIT) * 65_535.0).round() as i32;
		}
	}
	Ok(out)
}

#[cfg(test)]
mod tests {
	use super::*;

	fn ramp(w: usize, h: usize) -> Vec<u16> {
		(0..w * h)
			.map(|i| ((i % w) * 997 + (i / w) * 331) as u16)
			.collect()
	}

	#[test]
	fn rank_filters_match_the_obvious_version() {
		let (w, h) = (23, 17);
		let p: Vec<u16> = (0..w * h).map(|i| ((i * 2654435761) >> 7) as u16).collect();
		for r in [1usize, 2, 5] {
			for is_min in [true, false] {
				let got = morph(&p, w, h, r, is_min, &Cancel::Never).unwrap();
				for y in 0..h {
					for x in 0..w {
						let mut best = if is_min { u16::MAX } else { 0 };
						for dy in -(r as isize)..=r as isize {
							for dx in -(r as isize)..=r as isize {
								let xx = (x as isize + dx).clamp(0, w as isize - 1) as usize;
								let yy = (y as isize + dy).clamp(0, h as isize - 1) as usize;
								let v = p[yy * w + xx];
								best = if is_min { best.min(v) } else { best.max(v) };
							}
						}
						assert_eq!(got[y * w + x], best, "r {r} min {is_min} at {x},{y}");
					}
				}
			}
		}
	}

	#[test]
	fn blurs_keep_a_flat_plane_and_the_mean() {
		let flat = vec![30_000u16; 40 * 30];
		for s in [0.6, 2.0, 5.0] {
			assert_eq!(gaussian(&flat, 40, 30, s, &Cancel::Never).unwrap(), flat);
		}
		let p = ramp(64, 48);
		for s in [1.0, 6.0] {
			let b = gaussian(&p, 64, 48, s, &Cancel::Never).unwrap();
			let mean = |v: &[u16]| v.iter().map(|&x| f64::from(x)).sum::<f64>() / v.len() as f64;
			assert!((mean(&b) - mean(&p)).abs() < 700.0, "sigma {s}");
		}
	}

	#[test]
	fn reduce_and_upsample_round_trip_a_flat_plane() {
		let flat = vec![12_345u16; 37 * 23];
		let (s, rw, rh) = reduce(&flat, 37, 23, 4);
		assert_eq!(upsample(&s, rw, rh, 4, 37, 23), flat);
	}

	#[test]
	fn a_tiny_sigma_changes_nothing() {
		let p = ramp(10, 10);
		assert_eq!(gaussian(&p, 10, 10, 0.1, &Cancel::Never).unwrap(), p);
	}
}
