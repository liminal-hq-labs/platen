// Tests of crop, quarter turns, free-angle rotation, extraction and deskew.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Geometry tests: exact results for crop and quarter turns at every depth, rotation round
//! trips, the extraction of a detected tilted item, and deskew of a text page.

mod support;

use platen_core::{ColourSpace, PageParams, Raster, Rect, Rotation, Selection};
use platen_imaging::{
	Canvas, Edge, PixelRect, Sensitivity, crop, crop_mm, deskew, detect, detect_document,
	estimate_skew, extract_rect, extract_selection, rotate, rotate_quarters, straighten,
};
use support::{Glass, Item, mock_preview};

/// A raster whose pixel (x, y) holds a value that tells where it is.
fn ramp(w: u32, h: u32, space: ColourSpace, depth: u8) -> Raster {
	let mut r = Raster::new(w, h, space, depth, 100).unwrap();
	let n = r.params().bytes_per_row();
	for y in 0..h {
		for (i, b) in r.data_mut()[y as usize * n..(y as usize + 1) * n]
			.iter_mut()
			.enumerate()
		{
			*b = ((y as usize * 37 + i * 11) % 251) as u8;
		}
		if depth == 1 && !w.is_multiple_of(8) {
			r.data_mut()[(y as usize + 1) * n - 1] &= 0xffu8 << (8 - w % 8);
		}
	}
	r
}

#[test]
fn crop_copies_exactly_and_clips() {
	for (space, depth) in [
		(ColourSpace::Rgb, 8),
		(ColourSpace::Grey, 8),
		(ColourSpace::Rgb, 16),
		(ColourSpace::Grey, 1),
	] {
		let r = ramp(21, 13, space, depth);
		let c = crop(
			&r,
			PixelRect {
				x: 3,
				y: 2,
				w: 8,
				h: 5,
			},
		)
		.unwrap();
		assert_eq!((c.width(), c.height(), c.params().dpi), (8, 5, 100));
		if depth == 8 && space == ColourSpace::Grey {
			assert_eq!(c.row(0), &r.row(2)[3..11]);
			assert_eq!(c.row(4), &r.row(6)[3..11]);
		}
		if depth == 16 {
			assert_eq!(c.row(1), &r.row(3)[3 * 6..11 * 6]);
		}
		// Clipped at the far corner.
		let clipped = crop(
			&r,
			PixelRect {
				x: 15,
				y: 10,
				w: 50,
				h: 50,
			},
		)
		.unwrap();
		assert_eq!((clipped.width(), clipped.height()), (6, 3));
		assert!(
			crop(
				&r,
				PixelRect {
					x: 21,
					y: 0,
					w: 4,
					h: 4
				}
			)
			.is_none()
		);
	}
	let r = ramp(300, 200, ColourSpace::Rgb, 8); // 100 dpi
	let c = crop_mm(&r, &Rect::new(25.4, 25.4, 25.4, 12.7)).unwrap();
	assert!(
		(100..=102).contains(&c.width()) && (50..=52).contains(&c.height()),
		"{}x{}",
		c.width(),
		c.height()
	);
}

#[test]
fn quarter_turns_are_exact_and_compose() {
	for (space, depth) in [
		(ColourSpace::Rgb, 8),
		(ColourSpace::Grey, 16),
		(ColourSpace::Grey, 1),
		(ColourSpace::Grey, 8),
	] {
		let r = ramp(13, 7, space, depth);
		let r1 = rotate_quarters(&r, Rotation::quarters(1));
		assert_eq!((r1.width(), r1.height()), (7, 13));
		let r2 = rotate_quarters(&r1, Rotation::quarters(1));
		assert_eq!(r2, rotate_quarters(&r, Rotation::quarters(2)));
		let r4 = rotate_quarters(
			&rotate_quarters(&r2, Rotation::quarters(1)),
			Rotation::quarters(1),
		);
		assert_eq!(r4, r, "four quarters are the identity ({space:?} {depth})");
		assert_eq!(rotate_quarters(&r1, Rotation::quarters(3)), r);
	}
	// A clockwise turn sends the top-left pixel to the top-right.
	let mut r = Raster::new(3, 2, ColourSpace::Grey, 8, 100).unwrap();
	r.data_mut()[0] = 200;
	let t = rotate_quarters(&r, Rotation::quarters(1));
	assert_eq!((t.width(), t.height()), (2, 3));
	assert_eq!(t.row(0)[1], 200);
}

fn grey_square() -> Raster {
	// 100 x 100 mid grey with a black 20 x 20 block at (60, 30).
	let mut r = Raster::new(100, 100, ColourSpace::Grey, 8, 100).unwrap();
	r.data_mut().fill(200);
	for y in 30..50 {
		for x in 60..80 {
			r.data_mut()[y * 100 + x] = 0;
		}
	}
	r
}

#[test]
fn free_rotation_by_zero_is_the_identity_and_keeps_the_resolution() {
	let r = ramp(40, 30, ColourSpace::Rgb, 8);
	let z = rotate(&r, 0.0, Canvas::Keep, Edge::WHITE);
	assert_eq!(z, r);
	let r16 = ramp(40, 30, ColourSpace::Grey, 16);
	assert_eq!(rotate(&r16, 0.0, Canvas::Keep, Edge::WHITE), r16);
}

#[test]
fn rotation_moves_a_block_where_geometry_says_and_expands_the_canvas() {
	let r = grey_square();
	// 90 degrees clockwise about the centre: (70, 40) goes to (60, 70).
	let t = rotate(&r, 90.0, Canvas::Keep, Edge::WHITE);
	assert!(t.row(70)[60] < 20, "{}", t.row(70)[60]);
	assert_eq!(t.row(40)[70], 200);
	// Expanding a turn of 30 degrees grows the canvas to the turned box.
	let e = rotate(&r, 30.0, Canvas::Expand, Edge::Colour([10, 10, 10]));
	let want = (100.0 * 30f64.to_radians().cos() + 100.0 * 30f64.to_radians().sin()).ceil() as u32;
	assert_eq!((e.width(), e.height()), (want, want));
	assert_eq!(e.row(0)[0], 10, "the corner takes the edge fill");
	// Replicate repeats the edge instead.
	let rep = rotate(&r, 30.0, Canvas::Expand, Edge::Replicate);
	assert_eq!(rep.row(0)[0], 200);
}

#[test]
fn rotating_there_and_back_stays_close() {
	let g = Glass::new(
		[236, 236, 233],
		vec![Item {
			cx: 100.0,
			cy: 100.0,
			w: 60.0,
			h: 40.0,
			angle: 0.0,
			top: [30, 60, 120],
			bottom: [220, 180, 90],
		}],
	);
	let r = g.render();
	let there = rotate(&r, 17.0, Canvas::Expand, Edge::Colour([236, 236, 233]));
	let back = rotate(&there, -17.0, Canvas::Keep, Edge::Colour([236, 236, 233]));
	// Compare the middle (the expanded canvas is a different size, so centre-crop).
	let (dx, dy) = (
		(back.width() - r.width()) / 2,
		(back.height() - r.height()) / 2,
	);
	let back = crop(
		&back,
		PixelRect {
			x: dx,
			y: dy,
			w: r.width(),
			h: r.height(),
		},
	)
	.unwrap_or(back);
	let (mut sum, mut n) = (0u64, 0u64);
	for y in 20..r.height() - 20 {
		for x in 20..r.width() - 20 {
			let i = x as usize * 3;
			for k in 0..3 {
				sum += u64::from(r.row(y)[i + k].abs_diff(back.row(y)[i + k]));
				n += 1;
			}
		}
	}
	let mad = sum as f64 / n as f64;
	println!("round trip mean absolute difference {mad:.2}");
	assert!(mad < 3.0, "{mad}");
}

#[test]
fn extracting_a_detected_item_straightens_it_to_the_known_size() {
	let raster = mock_preview(false);
	let (w, h) = (
		f64::from(raster.width()) / 75.0 * 25.4,
		f64::from(raster.height()) / 75.0 * 25.4,
	);
	let found = detect(&raster, Sensitivity::Normal);
	// The first photo: 0.36 w by 0.25 h, tilted 7 degrees.
	let (tw, th) = (0.36 * w, 0.25 * h);
	let item = found
		.iter()
		.find(|i| {
			i.iou(
				&Rect::new(0.30 * w - tw / 2.0, 0.30 * h - th / 2.0, tw, th),
				7.0,
			) > 0.9
		})
		.expect("photo 1");
	let out = extract_selection(&raster, &item.selection(), (0.0, 0.0), Edge::Replicate).unwrap();
	let want = (tw * 75.0 / 25.4, th * 75.0 / 25.4);
	assert!(
		(f64::from(out.width()) - want.0).abs() < 4.0
			&& (f64::from(out.height()) - want.1).abs() < 4.0,
		"{}x{} against {want:?}",
		out.width(),
		out.height()
	);
	// Level: the top edge row is one colour all along (the mock's gradient runs top to bottom).
	let mid = out.row(out.height() / 2);
	let (a, b) = (mid[3 * 10], mid[3 * (out.width() as usize - 10)]);
	assert!(a.abs_diff(b) < 25, "{a} {b}");
	// With the output turned a quarter the size swaps.
	let mut sel = item.selection();
	sel.rotation = Rotation::quarters(1);
	let turned = extract_selection(&raster, &sel, (0.0, 0.0), Edge::Replicate).unwrap();
	assert_eq!(
		(turned.width(), turned.height()),
		(out.height(), out.width())
	);
	// And extraction of an untilted rectangle is a plain crop (within resampling).
	let plain = extract_rect(&raster, (100.0, 100.0), (50.0, 40.0), 0.0, Edge::Replicate).unwrap();
	let cropped = crop(
		&raster,
		PixelRect {
			x: 75,
			y: 80,
			w: 50,
			h: 40,
		},
	)
	.unwrap();
	assert_eq!(plain, cropped);
}

/// A text page of dark dashes on white, as lines tilted by `skew` degrees (clockwise).
fn text_page(skew: f64) -> Raster {
	let mut g = Glass::new([252, 252, 250], vec![]);
	g.w_mm = 160.0;
	g.h_mm = 200.0;
	let level = g.render();
	let mut r = level.clone();
	let (s, c) = skew.to_radians().sin_cos();
	let (cx, cy) = (f64::from(r.width()) / 2.0, f64::from(r.height()) / 2.0);
	let n = r.params().bytes_per_row();
	for y in 0..r.height() {
		for x in 0..r.width() {
			// Unturn the pixel into the page's own frame.
			let (dx, dy) = (f64::from(x) - cx, f64::from(y) - cy);
			let (u, v) = (dx * c + dy * s + cx, -dx * s + dy * c + cy);
			let (line, frac) = ((v / 12.0).floor(), (v / 12.0).fract());
			let word = (u / 28.0).floor();
			let ink = (0.3..0.65).contains(&frac)
				&& (40.0..440.0).contains(&u)
				&& (2.0..40.0).contains(&line)
				&& (u / 28.0).fract() < 0.8
				&& ((word as i64 + line as i64) % 5 != 0);
			if ink {
				let i = y as usize * n + x as usize * 3;
				r.data_mut()[i..i + 3].copy_from_slice(&[30, 30, 34]);
			}
		}
	}
	r
}

#[test]
fn deskew_finds_the_tilt_of_a_text_page_within_a_third_of_a_degree() {
	for skew in [-3.0, -1.2, 0.0, 0.7, 2.4, 4.0] {
		let page = text_page(skew);
		let sk = estimate_skew(&page, 6.0).expect("a skew estimate");
		println!(
			"page tilted {skew}: found {:.2} (confidence {:.2})",
			sk.angle_deg, sk.confidence
		);
		assert!((sk.angle_deg - skew).abs() < 0.33, "{skew}: {sk:?}");
	}
}

#[test]
fn straightening_a_tilted_page_leaves_a_residual_near_zero() {
	let page = text_page(2.4);
	let (level, sk) = deskew(&page, 6.0, 0.1, Edge::Colour([252, 252, 250]));
	assert!(sk.is_some());
	let after = estimate_skew(&level, 6.0).unwrap();
	println!("residual after deskew {:.2}", after.angle_deg);
	assert!(after.angle_deg.abs() < 0.33, "{after:?}");
	// Straightening by hand with the same angle gives the same picture.
	assert_eq!(
		level,
		straighten(&page, sk.unwrap().angle_deg, Edge::Colour([252, 252, 250]))
	);
}

#[test]
fn the_mock_page_residual_matches_its_known_tilt_and_a_blank_page_has_none() {
	let raster = mock_preview(true);
	let page = detect_document(&raster, Sensitivity::Normal).unwrap();
	let cut = extract_selection(&raster, &page.selection(), (0.0, 0.0), Edge::Replicate).unwrap();
	let residual = estimate_skew(&cut, 5.0).unwrap();
	println!(
		"mock page: detected {:.2}, residual after extraction {:.2}",
		page.angle_deg, residual.angle_deg
	);
	assert!(residual.angle_deg.abs() < 0.5, "{residual:?}");
	let blank = Glass::new([250, 250, 250], vec![]).render();
	assert!(estimate_skew(&blank, 5.0).is_none());
	let _ = (
		PageParams {
			width: 1,
			height: None,
			space: ColourSpace::Grey,
			depth: 8,
			dpi: 1,
		},
		Selection::new(Rect::default()),
	);
}
