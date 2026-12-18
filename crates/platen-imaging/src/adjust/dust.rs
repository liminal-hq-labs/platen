// Remove dust: small bright or dark specks filled from their surroundings.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Remove dust (WP-PLT-23, PLT-223). A speck is what a grey-level opening (bright) or closing
//! (dark) with a square a little larger than the speck takes away, by more than a threshold, in
//! a patch of no more than the square's size. Those pixels and their one-pixel ring move to
//! the opened or closed value. Conservative: long thin features (hairs, text strokes) fail the
//! size test and stay, as do the clipped corners of larger round features (the patch must sit on
//! its own ground); specks under three quarters of a pixel are not looked for.

use platen_core::{Level, Raster};

use super::area::{Img, check, close, open, px_per_mm};
use super::{Cancel, RenderError};

/// The largest speck (millimetres across) and the least change (fraction of the range) of each
/// strength.
pub const fn params(level: Level) -> Option<(f64, f32)> {
	match level {
		Level::Off => None,
		Level::Low => Some((0.15, 0.20)),
		Level::Medium => Some((0.30, 0.14)),
		Level::High => Some((0.50, 0.10)),
	}
}

/// True when the patch is a speck on its own ground, not a sliver of something bigger (the
/// clipped corner of a round feature is as small as a speck): at least four in five of the pixels
/// around the patch must be no more extreme than the ground the patch would be filled with.
fn stands_alone(
	comp: &[usize],
	y: &[u16],
	d: &[i32],
	state: &[u8],
	w: usize,
	h: usize,
	t: i32,
) -> bool {
	let bright = d[comp[0]] < 0;
	let ground = comp
		.iter()
		.map(|&p| i64::from(y[p]) + i64::from(d[p]))
		.sum::<i64>()
		/ comp.len() as i64;
	let (mut ring, mut bad) = (0u32, 0u32);
	for &p in comp {
		let (px, py) = (p % w, p / w);
		for ny in py.saturating_sub(1)..=(py + 1).min(h - 1) {
			for nx in px.saturating_sub(1)..=(px + 1).min(w - 1) {
				let q = ny * w + nx;
				if state[q] == 2 {
					continue;
				}
				ring += 1;
				let v = i64::from(y[q]);
				let over = if bright { v - ground } else { ground - v };
				if over > i64::from(t) {
					bad += 1;
				}
			}
		}
	}
	bad * 5 <= ring
}

/// Removes specks from `work` in place at `dpi`.
pub fn remove_dust(
	work: &mut Raster,
	level: Level,
	dpi: u32,
	cancel: &Cancel,
) -> Result<(), RenderError> {
	let Some((diam_mm, thresh)) = params(level) else {
		return Ok(());
	};
	let d_px = diam_mm * px_per_mm(dpi);
	if d_px < 0.75 {
		return Ok(());
	}
	// A square one pixel wider than the speck, so its antialiased edge goes with it.
	let r = (((d_px + 1.0) / 2.0).ceil() as usize).max(1);
	let max_side = 2 * r; // the opening removes what is narrower than this
	let mut img = Img::load(work);
	let (w, h) = (img.w, img.h);
	let y = img.luma16();
	let op = open(&y, w, h, r, cancel)?;
	let cl = close(&y, w, h, r, cancel)?;
	let t = (thresh * 65_535.0) as i32;
	// d: the change that would remove the feature at each pixel (negative for bright specks).
	let mut d = vec![0i32; w * h];
	let mut state = vec![0u8; w * h]; // 1 candidate, 2 seen, 3 accepted
	for i in 0..w * h {
		let (db, dd) = (
			i32::from(y[i]) - i32::from(op[i]),
			i32::from(cl[i]) - i32::from(y[i]),
		);
		d[i] = if db >= dd { -db } else { dd };
		if d[i].abs() > t {
			state[i] = 1;
		}
	}
	let mut accepted: Vec<usize> = Vec::new();
	let mut stack: Vec<usize> = Vec::new();
	let mut comp: Vec<usize> = Vec::new();
	for start in 0..w * h {
		if start % w == 0 {
			check(cancel, start / w)?;
		}
		if state[start] != 1 {
			continue;
		}
		state[start] = 2;
		stack.push(start);
		comp.clear();
		let (mut x0, mut x1, mut y0, mut y1) = (usize::MAX, 0, usize::MAX, 0);
		while let Some(p) = stack.pop() {
			comp.push(p);
			let (px, py) = (p % w, p / w);
			x0 = x0.min(px);
			x1 = x1.max(px);
			y0 = y0.min(py);
			y1 = y1.max(py);
			for ny in py.saturating_sub(1)..=(py + 1).min(h - 1) {
				for nx in px.saturating_sub(1)..=(px + 1).min(w - 1) {
					let q = ny * w + nx;
					if state[q] == 1 {
						state[q] = 2;
						stack.push(q);
					}
				}
			}
		}
		if x1 - x0 < max_side && y1 - y0 < max_side && stands_alone(&comp, &y, &d, &state, w, h, t)
		{
			for &p in &comp {
				state[p] = 3;
			}
			accepted.extend_from_slice(&comp);
		}
	}
	// Apply to the speck and its ring, each pixel once (state 4).
	for &p in &accepted {
		let (px, py) = (p % w, p / w);
		for ny in py.saturating_sub(1)..=(py + 1).min(h - 1) {
			for nx in px.saturating_sub(1)..=(px + 1).min(w - 1) {
				let q = ny * w + nx;
				if state[q] != 4 {
					state[q] = 4;
					img.add_delta(q, d[q]);
				}
			}
		}
	}
	img.store(work);
	Ok(())
}
