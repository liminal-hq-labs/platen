// The tile cache: how much the adjusted pictures hold, and which to let go.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The adjusted pictures are capped at 32 MB. When the total is over, the pictures shown least recently go first (a selection
//! out of view was last shown when it went out), and never the active selection's. A picture let go is made again when its
//! selection becomes active, or comes into view while the cache has room for it.

/// The most the tiles may hold.
pub const CAP_BYTES: usize = 32 * 1024 * 1024;

/// What the cache knows of one selection's pictures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Held {
	/// The selection.
	pub id: u64,
	/// Bytes its pictures hold.
	pub bytes: usize,
	/// When it was last shown (a counter, higher is later).
	pub shown: u64,
	/// Whether it may not be let go: the active selection's.
	pub keep: bool,
}

/// The selections whose pictures to let go so that the rest fit in `cap`, least recently shown first.
pub fn evict(held: &[Held], cap: usize) -> Vec<u64> {
	let mut total: usize = held.iter().map(|h| h.bytes).sum();
	if total <= cap {
		return Vec::new();
	}
	let mut candidates: Vec<&Held> = held.iter().filter(|h| !h.keep && h.bytes > 0).collect();
	candidates.sort_by_key(|h| (h.shown, h.id));
	let mut out = Vec::new();
	for h in candidates {
		if total <= cap {
			break;
		}
		total -= h.bytes;
		out.push(h.id);
	}
	out
}

#[cfg(test)]
mod tests {
	use super::*;

	fn held(id: u64, bytes: usize, shown: u64, keep: bool) -> Held {
		Held {
			id,
			bytes,
			shown,
			keep,
		}
	}

	#[test]
	fn nothing_goes_while_it_fits() {
		assert!(evict(&[held(1, 10, 1, false), held(2, 10, 2, false)], 20).is_empty());
	}

	#[test]
	fn the_least_recently_shown_go_first_and_the_kept_never() {
		let all = [
			held(1, 10, 5, false),
			held(2, 10, 1, false),
			held(3, 10, 3, false),
			held(4, 10, 0, true),
		];
		assert_eq!(evict(&all, 30), vec![2]);
		assert_eq!(evict(&all, 20), vec![2, 3]);
		// Only kept ones are left when the cap is below them.
		assert_eq!(evict(&all, 0), vec![2, 3, 1]);
	}
}
