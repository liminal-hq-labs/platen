// The paper-size table and the sizes that fit a source.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use crate::geometry::Area;

/// A named size in portrait millimetres (width, then height).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaperSize {
	/// A stable key (`a4`, `letter`, `4x6in`); the app maps it to a catalogue string.
	pub key: &'static str,
	/// Width in millimetres.
	pub width: f64,
	/// Height in millimetres.
	pub height: f64,
	/// True for North American sizes, which sort first where the system paper is Letter.
	pub north_american: bool,
}

const fn p(key: &'static str, width: f64, height: f64, north_american: bool) -> PaperSize {
	PaperSize {
		key,
		width,
		height,
		north_american,
	}
}

/// The sizes offered, in the order of `docs/scanner-capabilities.md` "Sizes".
pub const PAPER_SIZES: [PaperSize; 11] = [
	p("a4", 210.0, 297.0, false),
	p("a5", 148.0, 210.0, false),
	p("a6", 105.0, 148.0, false),
	p("b5", 176.0, 250.0, false),
	p("letter", 215.9, 279.4, true),
	p("legal", 215.9, 355.6, true),
	p("10x15cm", 100.0, 150.0, false),
	p("13x18cm", 130.0, 180.0, false),
	p("4x6in", 101.6, 152.4, true),
	p("5x7in", 127.0, 177.8, true),
	p("business-card", 85.6, 54.0, false),
];

/// The tolerance in millimetres when testing whether a size fits an area.
const TOLERANCE: f64 = 1.5;

/// The sizes that fit within `area` (portrait, anchored at the origin corner, with 1.5 mm of
/// tolerance), in table order, with North American sizes first when `letter_first`.
pub fn paper_sizes_for(area: &Area, letter_first: bool) -> Vec<PaperSize> {
	let mut fits: Vec<PaperSize> = PAPER_SIZES
		.iter()
		.copied()
		.filter(|s| s.width <= area.width + TOLERANCE && s.height <= area.height + TOLERANCE)
		.collect();
	if letter_first {
		fits.sort_by_key(|s| !s.north_american);
	}
	fits
}

impl PaperSize {
	/// The size clamped to the area (a size that fits within tolerance may overhang by up to
	/// 1.5 mm, as A4 on the Brother's 296.926 mm glass).
	pub fn clamped(&self, area: &Area) -> (f64, f64) {
		(self.width.min(area.width), self.height.min(area.height))
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn keys(v: &[PaperSize]) -> Vec<&'static str> {
		v.iter().map(|s| s.key).collect()
	}

	#[test]
	fn brother_glass_offers_a4_clamped() {
		let area = Area::new(215.9, 296.926);
		let sizes = paper_sizes_for(&area, false);
		assert!(keys(&sizes).contains(&"a4"));
		assert!(keys(&sizes).contains(&"letter"));
		assert!(!keys(&sizes).contains(&"legal"));
		let a4 = sizes.iter().find(|s| s.key == "a4").unwrap();
		assert_eq!(a4.clamped(&area), (210.0, 296.926));
	}

	#[test]
	fn a_feeder_that_takes_legal_offers_it() {
		let sizes = paper_sizes_for(&Area::new(215.9, 355.6), false);
		assert!(keys(&sizes).contains(&"legal"));
	}

	#[test]
	fn letter_first_orders_north_american_sizes_first() {
		let sizes = paper_sizes_for(&Area::new(215.9, 355.6), true);
		assert_eq!(sizes[0].key, "letter");
		assert!(sizes.iter().take_while(|s| s.north_american).count() >= 4);
		let a4_first = paper_sizes_for(&Area::new(215.9, 355.6), false);
		assert_eq!(a4_first[0].key, "a4");
	}

	#[test]
	fn a_small_film_area_offers_few_sizes() {
		let sizes = paper_sizes_for(&Area::new(60.0, 100.0), false);
		assert!(sizes.is_empty());
	}
}
