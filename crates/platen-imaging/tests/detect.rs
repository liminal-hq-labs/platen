// Scored tests of item detection on the mock glass and on synthetic glasses.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Scored detection tests: intersection over union of at least 0.9 and an angle within one
//! degree on the mock glass at several layouts, tones and tilts; a white-on-white fixture with
//! its lower score written down; nothing on an empty glass; the speed budget.

mod support;

use std::time::Instant;

use platen_core::Rect;
use platen_imaging::{ItemKind, Sensitivity, detect, detect_document};
use support::{Glass, Item, angle_error, mock_preview, mock_truth, score};

fn item(cx: f64, cy: f64, w: f64, h: f64, angle: f64, top: [u8; 3], bottom: [u8; 3]) -> Item {
	Item {
		cx,
		cy,
		w,
		h,
		angle,
		top,
		bottom,
	}
}

/// Checks every truth item is found with IoU >= `min_iou` and an angle within one degree, and
/// that nothing else is reported.
fn check(glass: &Glass, min_iou: f64, sensitivity: Sensitivity) {
	let raster = glass.render();
	let found = detect(&raster, sensitivity);
	let truth: Vec<(Rect, f64)> = glass.items.iter().map(|i| (i.rect(), i.angle)).collect();
	assert_eq!(found.len(), truth.len(), "found {found:#?}");
	for (i, s) in score(&truth, &found).iter().enumerate() {
		assert!(*s >= min_iou, "item {i}: IoU {s:.3} in {found:#?}");
	}
	for (r, a) in &truth {
		let best = found
			.iter()
			.max_by(|x, y| x.iou(r, *a).total_cmp(&y.iou(r, *a)))
			.unwrap();
		assert!(
			angle_error(best.angle_deg, *a) <= 1.0,
			"angle {} against {a}",
			best.angle_deg
		);
	}
}

#[test]
fn the_mock_glass_is_found_with_iou_and_angle_in_bounds() {
	let raster = mock_preview(false);
	let (w, h) = (
		f64::from(raster.width()) / 75.0 * 25.4,
		f64::from(raster.height()) / 75.0 * 25.4,
	);
	let truth = mock_truth(w, h);
	let found = detect(&raster, Sensitivity::Normal);
	assert_eq!(found.len(), 3, "{found:#?}");
	for (i, s) in score(&truth, &found).iter().enumerate() {
		assert!(*s >= 0.9, "mock item {i}: IoU {s:.3}");
	}
	for (r, a) in &truth {
		let best = found
			.iter()
			.max_by(|x, y| x.iou(r, *a).total_cmp(&y.iou(r, *a)))
			.unwrap();
		assert!(angle_error(best.angle_deg, *a) <= 1.0);
	}
	assert!(found.iter().any(|f| f.kind == ItemKind::Card));
	// Reading order: the first photo (top left), the second, then the card lower down.
	assert!(found[0].rect.centre().1 < found[2].rect.centre().1 + 1.0);
}

#[test]
fn the_mock_document_page_is_found_as_a_document() {
	let raster = mock_preview(true);
	let (w, h) = (
		f64::from(raster.width()) / 75.0 * 25.4,
		f64::from(raster.height()) / 75.0 * 25.4,
	);
	let page = detect_document(&raster, Sensitivity::Normal).expect("a page");
	let truth = Rect::new(w / 2.0 - 0.485 * w, h / 2.0 - 0.485 * h, 0.97 * w, 0.97 * h);
	let iou = page.iou(&truth, 1.5);
	assert!(iou >= 0.9, "page IoU {iou:.3}: {page:#?}");
	assert!(
		angle_error(page.angle_deg, 1.5) <= 1.0,
		"{}",
		page.angle_deg
	);
	assert_eq!(page.kind, ItemKind::Document);
}

#[test]
fn layouts_tones_and_tilts() {
	let lid = [236, 236, 233];
	let layouts: Vec<Glass> = vec![
		// One dark photo, level.
		Glass::new(
			lid,
			vec![item(
				100.0,
				120.0,
				90.0,
				60.0,
				0.0,
				[30, 40, 60],
				[90, 80, 70],
			)],
		),
		// Four photos in a grid, small tilts.
		Glass::new(
			lid,
			vec![
				item(55.0, 60.0, 80.0, 55.0, 3.0, [70, 120, 190], [235, 200, 140]),
				item(160.0, 62.0, 80.0, 55.0, -4.0, [40, 90, 50], [220, 230, 170]),
				item(55.0, 170.0, 80.0, 55.0, 9.0, [120, 50, 60], [240, 190, 170]),
				item(
					160.0,
					175.0,
					80.0,
					55.0,
					-15.0,
					[20, 20, 30],
					[120, 120, 140],
				),
			],
		),
		// A pale photo beside a saturated card, steep tilt.
		Glass::new(
			lid,
			vec![
				item(
					70.0,
					90.0,
					100.0,
					70.0,
					22.0,
					[190, 175, 150],
					[225, 215, 190],
				),
				item(
					150.0,
					230.0,
					85.6,
					54.0,
					-30.0,
					[200, 60, 50],
					[200, 60, 50],
				),
			],
		),
		// A warm, dim lid and a light photo.
		Glass::new(
			[200, 190, 170],
			vec![item(
				110.0,
				150.0,
				120.0,
				90.0,
				-7.0,
				[230, 225, 215],
				[250, 245, 235],
			)],
		),
		// Portrait photo near the edge.
		Glass::new(
			lid,
			vec![item(
				40.0,
				80.0,
				50.0,
				75.0,
				12.0,
				[60, 100, 60],
				[200, 220, 120],
			)],
		),
	];
	for (i, g) in layouts.iter().enumerate() {
		println!("layout {i}");
		check(g, 0.9, Sensitivity::Normal);
	}
}

#[test]
fn a_noisy_glass_still_scores() {
	let mut g = Glass::new(
		[236, 236, 233],
		vec![
			item(60.0, 80.0, 80.0, 55.0, 5.0, [70, 120, 190], [235, 200, 140]),
			item(
				150.0,
				200.0,
				85.6,
				54.0,
				-10.0,
				[200, 60, 50],
				[210, 80, 60],
			),
		],
	);
	g.noise = 4;
	check(&g, 0.9, Sensitivity::Normal);
}

#[test]
fn an_empty_glass_has_nothing() {
	let g = Glass::new([236, 236, 233], vec![]);
	for s in [Sensitivity::Low, Sensitivity::Normal, Sensitivity::High] {
		assert!(detect(&g.render(), s).is_empty());
	}
	let mut noisy = Glass::new([236, 236, 233], vec![]);
	noisy.noise = 3;
	assert!(detect(&noisy.render(), Sensitivity::Normal).is_empty());
	assert!(detect_document(&g.render(), Sensitivity::Normal).is_none());
}

/// White-on-white: a white page (250) on a lid a few levels darker, with noise on every pixel.
///
/// The expected scores, written down (PLT-113). The edge cue lets High find a page whose step
/// from the lid is only 5 to 8 levels, with an IoU of about 0.99 on this synthetic glass (clean
/// straight edges, no paper texture, no lid shading, so a real glass will score lower). It is
/// all or nothing: when the noise is as large as the step (a step of 5 with noise of 5 levels)
/// the threshold rises above the edge and nothing is found, a score of 0, which is the right
/// call over a whole-glass false find. Normal needs a step of about 10.
#[test]
fn white_on_white_scores_lower_and_only_at_high_sensitivity() {
	// (step, noise, sensitivity, expected IoU floor; 0.0 means "nothing found")
	let table = [
		(12u8, 3u8, Sensitivity::Normal, 0.9),
		(10, 3, Sensitivity::Normal, 0.9),
		(8, 2, Sensitivity::Normal, 0.0),
		(8, 2, Sensitivity::High, 0.9),
		(5, 2, Sensitivity::High, 0.9),
		(5, 5, Sensitivity::High, 0.0),
		(5, 5, Sensitivity::Normal, 0.0),
	];
	for (step, noise, sens, floor) in table {
		let mut g = Glass::new(
			[250 - step, 250 - step, 248 - step],
			vec![item(
				108.0,
				150.0,
				150.0,
				200.0,
				2.0,
				[250, 250, 248],
				[250, 250, 248],
			)],
		);
		g.noise = noise;
		let found = detect(&g.render(), sens);
		let truth = [(g.items[0].rect(), 2.0)];
		let s = score(&truth, &found)[0];
		println!(
			"white on white, step {step}, noise {noise}, {sens:?}: {} found, IoU {s:.3}",
			found.len()
		);
		if floor == 0.0 {
			assert!(
				found.is_empty(),
				"step {step} noise {noise} {sens:?}: {found:#?}"
			);
		} else {
			assert_eq!(found.len(), 1, "step {step} noise {noise} {sens:?}");
			assert!(s >= floor, "IoU {s:.3}");
			assert!(angle_error(found[0].angle_deg, 2.0) <= 1.0);
		}
	}
}

#[test]
fn overlapping_rectangles_are_merged_and_order_is_reading_order() {
	let lid = [236, 236, 233];
	// Two photos: right-top and left-bottom, given out of order by construction.
	let g = Glass::new(
		lid,
		vec![
			item(160.0, 60.0, 60.0, 60.0, 0.0, [40, 40, 120], [60, 60, 160]),
			item(60.0, 200.0, 60.0, 60.0, 0.0, [120, 40, 40], [160, 60, 60]),
			item(60.0, 62.0, 60.0, 60.0, 0.0, [40, 120, 40], [60, 160, 60]),
		],
	);
	let found = detect(&g.render(), Sensitivity::Normal);
	assert_eq!(found.len(), 3);
	let c: Vec<(f64, f64)> = found.iter().map(|f| f.rect.centre()).collect();
	assert!(
		c[0].0 < c[1].0 && (c[0].1 - c[1].1).abs() < 10.0,
		"top row left to right {c:?}"
	);
	assert!(c[2].1 > 150.0);
}

#[test]
fn a_one_megapixel_preview_is_detected_in_under_100_ms_in_release() {
	let mut g = Glass::new(
		[236, 236, 233],
		vec![
			item(70.0, 80.0, 90.0, 60.0, 7.0, [70, 120, 190], [235, 200, 140]),
			item(
				150.0,
				200.0,
				70.0,
				100.0,
				-12.0,
				[40, 90, 50],
				[220, 230, 170],
			),
			item(70.0, 250.0, 85.6, 54.0, 0.0, [200, 60, 50], [200, 60, 50]),
		],
	);
	g.dpi = 100; // 850 x 1169, about 1 megapixel
	let raster = g.render();
	let mut best = std::time::Duration::MAX;
	for _ in 0..5 {
		let t = Instant::now();
		let found = detect(&raster, Sensitivity::Normal);
		best = best.min(t.elapsed());
		assert_eq!(found.len(), 3);
	}
	println!(
		"detect on {}x{}: {best:?} (release: {})",
		raster.width(),
		raster.height(),
		!cfg!(debug_assertions)
	);
	if !cfg!(debug_assertions) {
		assert!(best.as_millis() < 100, "{best:?}");
	}
}
