// Measuring a selection's own pixels, and the histogram of a raster.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Measuring a selection's own pixels (PLT-61, PLT-65) and the histogram.

use platen_core::{ColourSpace, MM_PER_INCH, MeasureQuality, Measured, Raster, Selection};

use super::colour::luma;
use super::lut::{S8, S16, Sample};
use super::threshold::otsu;

/// The share of each edge Auto ignores, so a sliver of lid or a white border does not set the
/// white point (PLT-65).
pub const MARGIN: f64 = 0.03;
/// The fraction of pixels at each end that the black and white points leave out.
pub const TAIL: f64 = 0.001;
/// A selection under this many preview pixels on a side is `TooSmall`.
pub const MIN_SIDE: f64 = 32.0;
/// A range under this many levels of 255 is `Flat`.
pub const MIN_RANGE: usize = 16;
/// The resolution measuring works at: larger rasters are box-reduced to about this first.
pub const MEASURE_DPI: f64 = 75.0;

/// A 256-bin histogram per channel: red, green, blue. A grey raster repeats its one channel in
/// all three; a 1-bit raster has black at 0 and white at 255; 16-bit uses the high byte.
pub fn histogram(raster: &Raster) -> [[u32; 256]; 3] {
	let p = raster.params();
	let mut h = [[0u32; 256]; 3];
	let (w, rows) = (p.width as usize, raster.height());
	for y in 0..rows {
		let row = raster.row(y);
		match (p.space, p.depth) {
			(ColourSpace::Grey, 1) => {
				for x in 0..w {
					let v = if row[x / 8] >> (7 - x % 8) & 1 == 1 {
						0
					} else {
						255
					};
					h[0][v] += 1;
				}
			}
			(ColourSpace::Grey, 8) => row.iter().for_each(|&v| h[0][usize::from(v)] += 1),
			(ColourSpace::Grey, _) => (0..w).for_each(|x| h[0][usize::from(row[x * 2 + 1])] += 1),
			(ColourSpace::Rgb, 8) => {
				for px in row.chunks_exact(3) {
					for c in 0..3 {
						h[c][usize::from(px[c])] += 1;
					}
				}
			}
			(ColourSpace::Rgb, _) => {
				for x in 0..w {
					for c in 0..3 {
						h[c][usize::from(row[x * 6 + c * 2 + 1])] += 1;
					}
				}
			}
		}
	}
	if p.space == ColourSpace::Grey {
		h[1] = h[0];
		h[2] = h[0];
	}
	h
}

/// Statistics of the whole raster, as for a selection that covers all of it (no selections: the
/// scan area is the one item).
pub fn measure_whole(raster: &Raster) -> Measured {
	let (w, h) = (f64::from(raster.width()), f64::from(raster.height()));
	measure_px(raster, (w / 2.0, h / 2.0), (w, h), 0.0)
}

/// Statistics of one selection's own pixels: black and white points at 0.1% from each end per
/// channel, the median luma, Otsu's threshold, the paper colour (the brightest populated peak)
/// and a quality. Reads the inner 94% of the selection (inside the turned rectangle when it is
/// tilted) and box-reduces input above preview resolution to about 75 dpi first, so a
/// measurement from a 600 dpi scan is the same kind of measurement as one from a preview.
/// `origin_mm` is where the raster's corner lies in the selection's coordinates.
pub fn measure(raster: &Raster, selection: &Selection, origin_mm: (f64, f64)) -> Measured {
	let px = f64::from(raster.params().dpi) / MM_PER_INCH;
	let (cx, cy) = selection.rect.centre();
	measure_px(
		raster,
		((cx - origin_mm.0) * px, (cy - origin_mm.1) * px),
		(selection.rect.w * px, selection.rect.h * px),
		selection.angle_deg,
	)
}

/// The same, with the rectangle given in raster pixels (centre, size, tilt in degrees).
pub fn measure_px(
	raster: &Raster,
	(cx, cy): (f64, f64),
	(w, h): (f64, f64),
	angle_deg: f64,
) -> Measured {
	match raster.params().depth {
		1 | 8 => measure_with::<S8>(raster, cx, cy, w, h, angle_deg),
		_ => measure_with::<S16>(raster, cx, cy, w, h, angle_deg),
	}
}

/// The reduction factor: whole raster pixels per measured cell.
fn factor(dpi: u32) -> usize {
	((f64::from(dpi) / MEASURE_DPI).round() as usize).max(1)
}

struct Acc {
	hist: [[u32; 256]; 3],
	luma: [u32; 256],
	/// Per luma bin: the sum of each channel and the count, for the paper colour.
	by_luma: Vec<[u64; 3]>,
	total: u64,
}

impl Acc {
	#[inline(always)]
	fn add(&mut self, rgb: [u8; 3]) {
		for c in 0..3 {
			self.hist[c][usize::from(rgb[c])] += 1;
		}
		let l = luma(rgb[0].into(), rgb[1].into(), rgb[2].into()) as usize;
		self.luma[l] += 1;
		let e = &mut self.by_luma[l];
		e[0] += u64::from(rgb[0]);
		e[1] += u64::from(rgb[1]);
		e[2] += u64::from(rgb[2]);
		self.total += 1;
	}
}

fn measure_with<S: Sample>(
	raster: &Raster,
	cx: f64,
	cy: f64,
	w: f64,
	h: f64,
	angle_deg: f64,
) -> Measured {
	let p = raster.params();
	let f = factor(p.dpi);
	let one_bit = p.depth == 1;
	let grey = p.space == ColourSpace::Grey;
	let narrow = |v: u32| -> u8 {
		if S::BYTES == 2 {
			((v + 128) >> 8).min(255) as u8
		} else {
			v as u8
		}
	};
	// Samples of pixel (x, y) as 8-bit values. A 1-bit page is widened on the fly.
	let pixel = |x: usize, y: usize| -> [u8; 3] {
		let row = raster.row(y as u32);
		if one_bit {
			let v = if row[x / 8] >> (7 - x % 8) & 1 == 1 {
				0
			} else {
				255
			};
			[v; 3]
		} else if grey {
			let v = narrow(S::get(row, x));
			[v; 3]
		} else {
			[
				narrow(S::get(row, x * 3)),
				narrow(S::get(row, x * 3 + 1)),
				narrow(S::get(row, x * 3 + 2)),
			]
		}
	};

	let (rw, rh) = (p.width as usize, raster.height() as usize);
	let mut acc = Acc {
		hist: [[0; 256]; 3],
		luma: [0; 256],
		by_luma: vec![[0; 3]; 256],
		total: 0,
	};
	let (iw, ih) = (w * (1.0 - 2.0 * MARGIN), h * (1.0 - 2.0 * MARGIN));
	let (s, c) = angle_deg.to_radians().sin_cos();
	let turned = angle_deg != 0.0;
	let ff = f as f64;
	// The bounding box of the inner rectangle, in cells.
	let (ex, ey) = if turned {
		(
			(iw * c.abs() + ih * s.abs()) / 2.0,
			(iw * s.abs() + ih * c.abs()) / 2.0,
		)
	} else {
		(iw / 2.0, ih / 2.0)
	};
	let cells_w = rw.div_ceil(f);
	let cells_h = rh.div_ceil(f);
	let lo = |centre: f64, e: f64, n: usize| {
		((centre - e) / ff - 0.5).ceil().clamp(0.0, n as f64) as usize
	};
	let hi = |centre: f64, e: f64, n: usize| {
		((centre + e) / ff - 0.5)
			.floor()
			.clamp(-1.0, n as f64 - 1.0)
	};
	let (j0, j1) = (lo(cy, ey, cells_h), hi(cy, ey, cells_h));
	let (i0, i1) = (lo(cx, ex, cells_w), hi(cx, ex, cells_w));
	if j1 >= 0.0 && i1 >= 0.0 {
		let (j1, i1) = (j1 as usize, i1 as usize);
		for j in j0..=j1 {
			let y_mid = (j as f64 + 0.5) * ff;
			for i in i0..=i1 {
				let x_mid = (i as f64 + 0.5) * ff;
				if turned {
					let (dx, dy) = (x_mid - cx, y_mid - cy);
					let u = dx * c + dy * s;
					let v = -dx * s + dy * c;
					if u.abs() > iw / 2.0 || v.abs() > ih / 2.0 {
						continue;
					}
				}
				if f == 1 {
					acc.add(pixel(i, j));
				} else {
					let (x0, y0) = (i * f, j * f);
					let (x1, y1) = ((x0 + f).min(rw), (y0 + f).min(rh));
					let mut sum = [0u32; 3];
					let n = ((x1 - x0) * (y1 - y0)) as u32;
					for y in y0..y1 {
						for x in x0..x1 {
							let q = pixel(x, y);
							sum[0] += u32::from(q[0]);
							sum[1] += u32::from(q[1]);
							sum[2] += u32::from(q[2]);
						}
					}
					acc.add([
						((sum[0] + n / 2) / n) as u8,
						((sum[1] + n / 2) / n) as u8,
						((sum[2] + n / 2) / n) as u8,
					]);
				}
			}
		}
	}
	finish(&acc, grey || one_bit, (w / ff, h / ff))
}

fn finish(acc: &Acc, grey: bool, (cells_w, cells_h): (f64, f64)) -> Measured {
	if acc.total == 0 {
		return Measured::NEUTRAL;
	}
	let k = (acc.total as f64 * TAIL).max(1.0);
	let end = |hist: &[u32; 256], from_top: bool| -> usize {
		let mut cum = 0.0;
		for n in 0..256 {
			let b = if from_top { 255 - n } else { n };
			cum += f64::from(hist[b]);
			if cum >= k {
				return b;
			}
		}
		if from_top { 0 } else { 255 }
	};
	let mut black = [0.0f32; 3];
	let mut white = [1.0f32; 3];
	let mut range = 0usize;
	let chans = if grey { 1 } else { 3 };
	let mut bw = [(0usize, 255usize); 3];
	for c in 0..chans {
		bw[c] = (end(&acc.hist[c], false), end(&acc.hist[c], true));
	}
	for c in chans..3 {
		bw[c] = bw[0];
	}
	for c in 0..3 {
		let (b, w) = bw[c];
		black[c] = b as f32 / 255.0;
		white[c] = w as f32 / 255.0;
		range = range.max(w.saturating_sub(b));
	}
	let mut cum = 0u64;
	let mut median = 0usize;
	for (b, &n) in acc.luma.iter().enumerate() {
		cum += u64::from(n);
		if cum * 2 >= acc.total {
			median = b;
			break;
		}
	}
	let threshold = (f32::from(otsu(&acc.luma)) + 1.0) / 255.0;
	let paper = paper_colour(acc).unwrap_or([1.0; 3]);
	let quality = if cells_w.round() < MIN_SIDE || cells_h.round() < MIN_SIDE {
		MeasureQuality::TooSmall
	} else if range < MIN_RANGE {
		MeasureQuality::Flat
	} else {
		MeasureQuality::Good
	};
	Measured {
		black,
		white,
		mid: median as f32 / 255.0,
		threshold,
		paper,
		quality,
	}
}

/// The brightest luma peak holding at least 2% of the pixels, averaged over the bins near it.
fn paper_colour(acc: &Acc) -> Option<[f32; 3]> {
	let h = &acc.luma;
	let smooth = |i: usize| -> u64 {
		let l = if i > 0 { u64::from(h[i - 1]) } else { 0 };
		let r = if i < 255 { u64::from(h[i + 1]) } else { 0 };
		l + 2 * u64::from(h[i]) + r
	};
	let need = acc.total * 4 / 50;
	let peak = (0..256).rev().find(|&i| {
		let s = smooth(i);
		let left = if i > 0 { smooth(i - 1) } else { 0 };
		let right = if i < 255 { smooth(i + 1) } else { 0 };
		s >= need && s > right && s >= left
	})?;
	let (mut sum, mut n) = ([0u64; 3], 0u64);
	for b in peak.saturating_sub(3)..=(peak + 3).min(255) {
		for c in 0..3 {
			sum[c] += acc.by_luma[b][c];
		}
		n += u64::from(h[b]);
	}
	(n > 0).then(|| [0, 1, 2].map(|c| sum[c] as f32 / n as f32 / 255.0))
}
