// Sample access and the lookup tables the point steps compose into.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! One table per channel: 256 entries at 8 bits, 65,536 at 16 (architecture.md, "The pipeline").
//! A tone-only change is one table build and one pass over the pixels.

use platen_core::ResolvedAdjustments;

use super::{levels, tone};

/// A sample width: 8-bit bytes or 16-bit little-endian pairs.
pub(crate) trait Sample {
	/// The largest value.
	const MAX: u32;
	/// Bytes per sample.
	const BYTES: usize;
	/// Reads sample `i` of a row.
	fn get(row: &[u8], i: usize) -> u32;
	/// Writes sample `i` of a row.
	fn put(row: &mut [u8], i: usize, v: u32);
}

/// 8-bit samples.
pub(crate) struct S8;
/// 16-bit samples, little-endian.
pub(crate) struct S16;

impl Sample for S8 {
	const MAX: u32 = 255;
	const BYTES: usize = 1;
	#[inline(always)]
	fn get(row: &[u8], i: usize) -> u32 {
		u32::from(row[i])
	}
	#[inline(always)]
	fn put(row: &mut [u8], i: usize, v: u32) {
		row[i] = v as u8;
	}
}

impl Sample for S16 {
	const MAX: u32 = 65_535;
	const BYTES: usize = 2;
	#[inline(always)]
	fn get(row: &[u8], i: usize) -> u32 {
		u32::from(u16::from_le_bytes([row[i * 2], row[i * 2 + 1]]))
	}
	#[inline(always)]
	fn put(row: &mut [u8], i: usize, v: u32) {
		let b = (v as u16).to_le_bytes();
		row[i * 2] = b[0];
		row[i * 2 + 1] = b[1];
	}
}

/// The point steps (levels, restore faded colour's per-channel levels, brightness, contrast,
/// gamma) as one table per channel. Channels with the same levels share a table.
pub(crate) struct Lut {
	tables: Vec<Vec<u16>>,
	index: [usize; 3],
}

impl Lut {
	/// Builds the tables for samples up to `max`.
	pub(crate) fn build(r: &ResolvedAdjustments, max: u32) -> Self {
		let mut tables: Vec<Vec<u16>> = Vec::new();
		let mut keys: Vec<(u32, u32)> = Vec::new();
		let mut index = [0; 3];
		for ch in 0..3 {
			let key = (r.black[ch].to_bits(), r.white[ch].to_bits());
			if let Some(p) = keys.iter().position(|k| *k == key) {
				index[ch] = p;
				continue;
			}
			index[ch] = tables.len();
			keys.push(key);
			let m = f64::from(max);
			tables.push(
				(0..=max)
					.map(|i| {
						let x = f64::from(i) / m;
						let y = tone::tone(r, levels::levels(r, ch, x));
						(y * m).round().clamp(0.0, m) as u16
					})
					.collect(),
			);
		}
		Lut { tables, index }
	}

	/// The table for a channel.
	#[inline(always)]
	pub(crate) fn channel(&self, ch: usize) -> &[u16] {
		&self.tables[self.index[ch]]
	}
}
