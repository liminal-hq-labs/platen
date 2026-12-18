// Remove background: the paper colour becomes white.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Remove background (WP-PLT-23, PLT-225). Each channel is divided by the paper colour that
//! `measure` found for the selection (Strong divides by a little less, so faint tint and show-through
//! clip to white too), through one lookup table per channel. A paper that is not paper-like
//! (a luma under 0.55, as on a dark photograph) is left alone, and a white paper at Standard changes
//! nothing.

use platen_core::{Emphasis, Raster};

use super::area::{Img, check};
use super::colour::luma;
use super::{Cancel, RenderError};

/// The darkest paper colour (luma, fraction) that is treated as paper.
pub const MIN_PAPER: f32 = 0.55;

/// What fraction of the paper colour becomes white, per strength.
pub const fn white_fraction(e: Emphasis) -> Option<f32> {
	match e {
		Emphasis::Off => None,
		Emphasis::Standard => Some(1.0),
		Emphasis::Strong => Some(0.88),
	}
}

/// Makes the paper white in `work`, in place. `paper` is the measured colour (fractions).
pub fn remove_background(
	work: &mut Raster,
	emphasis: Emphasis,
	paper: [f32; 3],
	cancel: &Cancel,
) -> Result<(), RenderError> {
	let Some(k) = white_fraction(emphasis) else {
		return Ok(());
	};
	if cancel.is_cancelled() {
		return Err(RenderError::Cancelled);
	}
	let lum = luma(
		(paper[0] * 1000.0) as u32,
		(paper[1] * 1000.0) as u32,
		(paper[2] * 1000.0) as u32,
	) as f32
		/ 1000.0;
	if lum < MIN_PAPER {
		return Ok(());
	}
	let mut img = Img::load(work);
	let n = img.n;
	let max = img.max;
	let white: Vec<f32> = (0..n)
		.map(|c| {
			let p = if n == 1 { lum } else { paper[c] };
			(p * k).clamp(0.2, 1.0)
		})
		.collect();
	if white.iter().all(|&w| w == 1.0) {
		return Ok(());
	}
	let tables: Vec<Vec<u16>> = white
		.iter()
		.map(|&w| {
			(0..=max)
				.map(|v| ((v as f32 / max as f32 / w).min(1.0) * max as f32 + 0.5) as u16)
				.collect()
		})
		.collect();
	let row_len = img.w * n;
	for (y, row) in img.data.chunks_exact_mut(row_len).enumerate() {
		check(cancel, y)?;
		for px in row.chunks_exact_mut(n) {
			for (c, v) in px.iter_mut().enumerate() {
				*v = tables[c][usize::from(*v)];
			}
		}
	}
	img.store(work);
	Ok(())
}
