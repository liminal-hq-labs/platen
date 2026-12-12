// Item detection: find the photos, the card or the page on a preview.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Item detection on a preview raster (WP-PLT-13, PLT-110 to PLT-114).
//!
//! The pipeline: estimate the lid's tone from the border; a per-pixel difference from that tone
//! and an edge cue (so a pale item on a pale lid still leaves an outline); close small gaps and
//! fill holes; label the connected components; drop the small ones; fit the minimum-area
//! rectangle to the convex hull of each; merge overlapping rectangles; sort in reading order.
//!
//! Everything is in millimetres from the raster's top-left corner, which is the glass's origin
//! for a preview of the whole area (PLT-9).

use imageproc::geometry::convex_hull;
use imageproc::image::{GrayImage, Luma};
use imageproc::point::Point;
use imageproc::region_labelling::{Connectivity, connected_components};
use platen_core::{Raster, Rect, Selection, pixels_to_mm};

/// How readily detection proposes an item (the toolbar's Low, Normal, High).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sensitivity {
	/// Only clear, sizeable items.
	Low,
	/// The default.
	#[default]
	Normal,
	/// Pale and small items too, at the price of the odd false find on a dirty glass.
	High,
}

/// What an item looks like, by its size and shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemKind {
	/// Anything else.
	Photo,
	/// A page: a large item of paper proportions.
	Document,
	/// A card of ISO/IEC 7810 ID-1 size (85.6 by 54 mm).
	Card,
}

/// One item found on the glass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DetectedItem {
	/// The item's rectangle in millimetres, untilted and centred on the item (the tilt is about
	/// its centre, as in [`Selection`]). The width runs along the edge nearest horizontal.
	pub rect: Rect,
	/// The tilt in degrees, positive clockwise, within -45 to 45.
	pub angle_deg: f64,
	/// A guess from size and shape.
	pub kind: ItemKind,
	/// How rectangular the found shape is, 0 to 1: the share of the rectangle it fills.
	pub confidence: f64,
}

impl DetectedItem {
	/// A ticked selection with this rectangle and tilt.
	pub fn selection(&self) -> Selection {
		let mut s = Selection::new(self.rect);
		s.angle_deg = self.angle_deg;
		s
	}

	/// The four corners in millimetres, clockwise from the top left of the untilted rectangle.
	pub fn corners(&self) -> [(f64, f64); 4] {
		corners(&self.rect, self.angle_deg)
	}

	/// Intersection over union with another tilted rectangle.
	pub fn iou(&self, rect: &Rect, angle_deg: f64) -> f64 {
		tilted_iou((&self.rect, self.angle_deg), (rect, angle_deg))
	}
}

/// The corners of a rectangle tilted about its centre, clockwise from the untilted top left.
pub fn corners(rect: &Rect, angle_deg: f64) -> [(f64, f64); 4] {
	let (cx, cy) = rect.centre();
	let (s, c) = angle_deg.to_radians().sin_cos();
	let (hw, hh) = (rect.w / 2.0, rect.h / 2.0);
	[(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)]
		.map(|(u, v)| (cx + u * c - v * s, cy + u * s + v * c))
}

/// Intersection over union of two tilted rectangles, each a [`Rect`] and an angle in degrees.
/// This is the measure WP-PLT-14 uses to decide that a new find covers the same item.
pub fn tilted_iou(a: (&Rect, f64), b: (&Rect, f64)) -> f64 {
	let (pa, pb) = (corners(a.0, a.1).to_vec(), corners(b.0, b.1).to_vec());
	let inter = polygon_area(&clip(&pa, &pb));
	let union = a.0.area() + b.0.area() - inter;
	if union <= 0.0 { 0.0 } else { inter / union }
}

/// Finds every item on a preview, in reading order.
pub fn detect(raster: &Raster, sensitivity: Sensitivity) -> Vec<DetectedItem> {
	find(raster, sensitivity)
		.into_iter()
		.map(|c| c.item)
		.collect()
}

/// For a page-like single item (the Document kind): the largest thing on the glass, as a
/// [`ItemKind::Document`], or `None` when nothing is there.
pub fn detect_document(raster: &Raster, sensitivity: Sensitivity) -> Option<DetectedItem> {
	find(raster, sensitivity)
		.into_iter()
		.max_by(|a, b| a.item.rect.area().total_cmp(&b.item.rect.area()))
		.map(|c| DetectedItem {
			kind: ItemKind::Document,
			..c.item
		})
}

// ---------------------------------------------------------------------------------------------
// Thresholds

struct Tuning {
	/// The least difference from the lid, in levels of 255, that counts as item.
	diff_floor: u8,
	/// The least step between neighbours, in levels, that counts as an edge.
	edge_floor: u8,
	/// The smallest item, in square millimetres.
	min_area_mm2: f64,
	/// The shortest side of an item, in millimetres.
	min_side_mm: f64,
}

impl Tuning {
	fn for_sensitivity(s: Sensitivity) -> Self {
		match s {
			Sensitivity::Low => Self {
				diff_floor: 28,
				edge_floor: 20,
				min_area_mm2: 400.0,
				min_side_mm: 12.0,
			},
			Sensitivity::Normal => Self {
				diff_floor: 12,
				edge_floor: 10,
				min_area_mm2: 150.0,
				min_side_mm: 8.0,
			},
			Sensitivity::High => Self {
				diff_floor: 6,
				edge_floor: 5,
				min_area_mm2: 50.0,
				min_side_mm: 5.0,
			},
		}
	}
}

// ---------------------------------------------------------------------------------------------
// The pipeline

struct Candidate {
	item: DetectedItem,
	/// The hull points, in pixels, for merging.
	hull: Vec<(f64, f64)>,
}

fn find(raster: &Raster, sensitivity: Sensitivity) -> Vec<Candidate> {
	let (w, h) = (raster.width() as usize, raster.height() as usize);
	if w < 16 || h < 16 {
		return Vec::new();
	}
	let tune = Tuning::for_sensitivity(sensitivity);
	let rgba = raster.to_rgba8();
	let lid = lid_tone(&rgba, w, h);
	let diff = difference(&rgba, lid);
	let band = border_percentile(&diff, w, h, 75);
	let thr_d = tune.diff_floor.max(
		band.saturating_mul(3)
			.min(tune.diff_floor.saturating_mul(3)),
	);
	let (edges, _) = edge_map(&rgba, w, h, &tune);

	// The edge cue on its own: close the outline, fill it, then take back the one-pixel halo
	// the fat outline leaves outside the item.
	let mut edge_mask = edges;
	close(&mut edge_mask, w, h, 3);
	fill_holes(&mut edge_mask, w, h);
	slide(&mut edge_mask, w, h, 1, false, false);
	let mut mask: Vec<u8> = diff.iter().map(|d| u8::from(*d > thr_d)).collect();
	for (m, e) in mask.iter_mut().zip(&edge_mask) {
		*m |= *e;
	}
	close(&mut mask, w, h, 2);
	fill_holes(&mut mask, w, h);
	open_thin(&mut mask, w, h);

	let mm_per_px = pixels_to_mm(1, raster.params().dpi);
	let glass_mm2 = (w as f64 * mm_per_px) * (h as f64 * mm_per_px);
	let min_px = (tune.min_area_mm2 / (mm_per_px * mm_per_px)).max(16.0) as u32;

	let gray = GrayImage::from_raw(
		w as u32,
		h as u32,
		mask.iter().map(|m| if *m != 0 { 255 } else { 0 }).collect(),
	)
	.expect("the mask has the raster's size");
	let labels = connected_components(&gray, Connectivity::Eight, Luma([0u8]));
	let lab = labels.as_raw();
	let n_labels = lab.iter().copied().max().unwrap_or(0) as usize;
	if n_labels == 0 {
		return Vec::new();
	}
	let mut area = vec![0u32; n_labels + 1];
	for l in lab {
		area[*l as usize] += 1;
	}
	// Boundary points (pixel centres, doubled so they stay whole numbers) of the labels worth keeping.
	let mut points: Vec<Vec<Point<i32>>> = vec![Vec::new(); n_labels + 1];
	for y in 0..h {
		for x in 0..w {
			let l = lab[y * w + x];
			if l == 0 || area[l as usize] < min_px {
				continue;
			}
			let differs = |nx: isize, ny: isize| {
				nx < 0
					|| ny < 0 || nx >= w as isize
					|| ny >= h as isize
					|| lab[ny as usize * w + nx as usize] != l
			};
			let (xi, yi) = (x as isize, y as isize);
			if differs(xi - 1, yi)
				|| differs(xi + 1, yi)
				|| differs(xi, yi - 1)
				|| differs(xi, yi + 1)
			{
				points[l as usize].push(Point::new(2 * x as i32 + 1, 2 * y as i32 + 1));
			}
		}
	}

	let mut found: Vec<Candidate> = Vec::new();
	for l in 1..=n_labels {
		if points[l].is_empty() {
			continue;
		}
		let hull_i = convex_hull(std::mem::take(&mut points[l]));
		let hull: Vec<(f64, f64)> = hull_i
			.iter()
			.map(|p| (f64::from(p.x) / 2.0, f64::from(p.y) / 2.0))
			.collect();
		let fit = min_area_rect(&hull);
		let (rw, rh) = (fit.w * mm_per_px, fit.h * mm_per_px);
		if rw.min(rh) < tune.min_side_mm || rw * rh < tune.min_area_mm2 {
			continue;
		}
		let confidence = (f64::from(area[l]) / (fit.w * fit.h)).clamp(0.0, 1.0);
		found.push(Candidate {
			item: item_from_fit(&fit, mm_per_px, confidence, glass_mm2),
			hull,
		});
	}

	let mut found = merge_overlapping(found, mm_per_px, glass_mm2);
	reading_order(&mut found);
	found
}

/// The lid's tone: the median of each channel over the outer rim of the raster.
fn lid_tone(rgba: &[u8], w: usize, h: usize) -> [u8; 3] {
	let rim = 3.min(w / 4).min(h / 4).max(1);
	let mut hist = [[0u32; 256]; 3];
	let mut add = |x: usize, y: usize| {
		let i = (y * w + x) * 4;
		for c in 0..3 {
			hist[c][rgba[i + c] as usize] += 1;
		}
	};
	for y in 0..h {
		if y < rim || y >= h - rim {
			(0..w).for_each(|x| add(x, y));
		} else {
			(0..rim).for_each(|x| add(x, y));
			(w - rim..w).for_each(|x| add(x, y));
		}
	}
	let mut lid = [0u8; 3];
	for c in 0..3 {
		let total: u32 = hist[c].iter().sum();
		let mut run = 0;
		for (v, n) in hist[c].iter().enumerate() {
			run += n;
			if run * 2 >= total {
				lid[c] = v as u8;
				break;
			}
		}
	}
	lid
}

/// The largest difference over the channels from the lid's tone, per pixel.
fn difference(rgba: &[u8], lid: [u8; 3]) -> Vec<u8> {
	let diff: Vec<u8> = rgba
		.as_chunks::<4>()
		.0
		.iter()
		.map(|p| {
			let d = |c: usize| p[c].abs_diff(lid[c]);
			d(0).max(d(1)).max(d(2))
		})
		.collect();
	diff
}

fn border_percentile(diff: &[u8], w: usize, h: usize, pct: usize) -> u8 {
	let rim = 3.min(w / 4).min(h / 4).max(1);
	let mut hist = [0u32; 256];
	let mut total = 0u32;
	for y in 0..h {
		let inner_row = y >= rim && y < h - rim;
		for x in 0..w {
			if inner_row && x >= rim && x < w - rim {
				continue;
			}
			hist[diff[y * w + x] as usize] += 1;
			total += 1;
		}
	}
	let target = (u64::from(total) * pct as u64 / 100) as u32;
	let mut run = 0;
	for (v, n) in hist.iter().enumerate() {
		run += n;
		if run >= target {
			return v as u8;
		}
	}
	255
}

/// Edge pixels: the largest per-channel Sobel step (in levels) above the floor, as a fat outline. Returns the map (0 or 1) and the threshold.
fn edge_map(rgba: &[u8], w: usize, h: usize, tune: &Tuning) -> (Vec<u8>, u8) {
	let mut g = vec![0u8; w * h];
	for y in 1..h - 1 {
		for x in 1..w - 1 {
			let mut best = 0i32;
			for c in 0..3 {
				let at =
					|dx: usize, dy: usize| i32::from(rgba[((y + dy - 1) * w + x + dx - 1) * 4 + c]);
				let gx =
					(at(2, 0) + 2 * at(2, 1) + at(2, 2)) - (at(0, 0) + 2 * at(0, 1) + at(0, 2));
				let gy =
					(at(0, 2) + 2 * at(1, 2) + at(2, 2)) - (at(0, 0) + 2 * at(1, 0) + at(2, 0));
				let m = (gx.abs() + gy.abs()) / 4;
				if m > best {
					best = m;
				}
			}
			g[y * w + x] = best.min(255) as u8;
		}
	}
	// Noise on the lid shows in the gradient of the rim; keep the threshold above it (but never
	// more than three times the floor, so a rim full of item cannot blind the cue).
	let rim = 4.min(w / 4).min(h / 4).max(2);
	let mut hist = [0u32; 256];
	let mut total = 0u32;
	for y in 1..h - 1 {
		let inner_row = y >= rim && y < h - rim;
		for x in 1..w - 1 {
			if inner_row && x >= rim && x < w - rim {
				continue;
			}
			hist[g[y * w + x] as usize] += 1;
			total += 1;
		}
	}
	let (mut run, mut p90) = (0u32, 0u8);
	for (v, n) in hist.iter().enumerate() {
		run += n;
		if u64::from(run) * 10 >= u64::from(total) * 9 {
			p90 = v as u8;
			break;
		}
	}
	let thr = tune
		.edge_floor
		.max(p90.saturating_mul(2).min(tune.edge_floor.saturating_mul(3)));
	let mut out = vec![0u8; w * h];
	for y in 1..h - 1 {
		for x in 1..w - 1 {
			let i = y * w + x;
			if g[i] < thr {
				continue;
			}
			out[i] = 1;
		}
	}
	(out, thr)
}

/// Binary closing with a square element of radius `r`; the glass's edge counts as lid for the
/// dilation and as item for the erosion, so nothing grows or shrinks at the frame.
fn close(mask: &mut [u8], w: usize, h: usize, r: usize) {
	slide(mask, w, h, r, true, false);
	slide(mask, w, h, r, false, true);
}

/// Opening of radius 1 along each axis in turn would remove one-pixel whiskers; here it only
/// clears isolated specks left by the edge cue.
fn open_thin(mask: &mut [u8], w: usize, h: usize) {
	let src = mask.to_vec();
	for y in 1..h - 1 {
		for x in 1..w - 1 {
			let i = y * w + x;
			if src[i] == 0 {
				continue;
			}
			let n = src[i - 1] + src[i + 1] + src[i - w] + src[i + w];
			if n == 0 {
				mask[i] = 0;
			}
		}
	}
}

/// A separable square dilation (`dilate`) or erosion over a window of `2r + 1`.
fn slide(mask: &mut [u8], w: usize, h: usize, r: usize, dilate: bool, outside_set: bool) {
	let window = 2 * r + 1;
	let mut line = vec![0u8; w.max(h) + 2 * r];
	// Rows, then columns.
	for pass in 0..2 {
		let (len, count, stride, step) = if pass == 0 {
			(w, h, 1, w)
		} else {
			(h, w, w, 1)
		};
		for k in 0..count {
			let base = k * step;
			let pad = u8::from(outside_set);
			line[..r].fill(pad);
			line[r + len..r + len + r].fill(pad);
			for i in 0..len {
				line[r + i] = mask[base + i * stride];
			}
			let mut sum: usize = line[..window].iter().map(|v| *v as usize).sum();
			for i in 0..len {
				if i > 0 {
					sum += line[i + window - 1] as usize;
					sum -= line[i - 1] as usize;
				}
				mask[base + i * stride] = u8::from(if dilate { sum > 0 } else { sum == window });
			}
		}
	}
}

/// Sets every pixel the lid cannot reach (not connected to the frame through unset pixels).
fn fill_holes(mask: &mut [u8], w: usize, h: usize) {
	let mut outside = vec![false; w * h];
	let mut stack: Vec<usize> = Vec::new();
	let seed = |i: usize, stack: &mut Vec<usize>, outside: &mut Vec<bool>| {
		if mask[i] == 0 && !outside[i] {
			outside[i] = true;
			stack.push(i);
		}
	};
	for x in 0..w {
		seed(x, &mut stack, &mut outside);
		seed((h - 1) * w + x, &mut stack, &mut outside);
	}
	for y in 0..h {
		seed(y * w, &mut stack, &mut outside);
		seed(y * w + w - 1, &mut stack, &mut outside);
	}
	while let Some(i) = stack.pop() {
		let (x, y) = (i % w, i / w);
		let mut push = |j: usize, stack: &mut Vec<usize>| {
			if mask[j] == 0 && !outside[j] {
				outside[j] = true;
				stack.push(j);
			}
		};
		if x > 0 {
			push(i - 1, &mut stack);
		}
		if x + 1 < w {
			push(i + 1, &mut stack);
		}
		if y > 0 {
			push(i - w, &mut stack);
		}
		if y + 1 < h {
			push(i + w, &mut stack);
		}
	}
	for (m, o) in mask.iter_mut().zip(&outside) {
		if !*o {
			*m = 1;
		}
	}
}

// ---------------------------------------------------------------------------------------------
// Rectangle fitting

/// A rectangle in pixels, tilted about its centre.
struct Fit {
	cx: f64,
	cy: f64,
	w: f64,
	h: f64,
	angle_deg: f64,
}

/// The minimum-area enclosing rectangle of a convex hull of pixel centres, grown by half a pixel
/// each side (the centres lie half a pixel inside the true edge), with the width along the edge
/// nearest horizontal.
fn min_area_rect(hull: &[(f64, f64)]) -> Fit {
	let n = hull.len();
	let mut best: Option<(f64, Fit)> = None;
	for i in 0..n {
		let (a, b) = (hull[i], hull[(i + 1) % n]);
		let (dx, dy) = (b.0 - a.0, b.1 - a.1);
		let len = dx.hypot(dy);
		if len < 1e-9 {
			continue;
		}
		let (ux, uy) = (dx / len, dy / len);
		let (mut u0, mut u1, mut v0, mut v1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
		for p in hull {
			let u = p.0 * ux + p.1 * uy;
			let v = -p.0 * uy + p.1 * ux;
			u0 = u0.min(u);
			u1 = u1.max(u);
			v0 = v0.min(v);
			v1 = v1.max(v);
		}
		let area = (u1 - u0) * (v1 - v0);
		if best.as_ref().is_none_or(|(a, _)| area < *a) {
			let (cu, cv) = ((u0 + u1) / 2.0, (v0 + v1) / 2.0);
			let mut angle = uy.atan2(ux).to_degrees();
			let (mut w, mut h) = (u1 - u0 + 1.0, v1 - v0 + 1.0);
			// Bring the angle into -45..=45, swapping the sides each quarter turn.
			while angle > 45.0 {
				angle -= 90.0;
				std::mem::swap(&mut w, &mut h);
			}
			while angle <= -45.0 {
				angle += 90.0;
				std::mem::swap(&mut w, &mut h);
			}
			best = Some((
				area,
				Fit {
					cx: cu * ux - cv * uy,
					cy: cu * uy + cv * ux,
					w,
					h,
					angle_deg: angle,
				},
			));
		}
	}
	best.map_or(
		Fit {
			cx: hull.first().map_or(0.0, |p| p.0),
			cy: hull.first().map_or(0.0, |p| p.1),
			w: 1.0,
			h: 1.0,
			angle_deg: 0.0,
		},
		|(_, f)| f,
	)
}

fn item_from_fit(fit: &Fit, mm_per_px: f64, confidence: f64, glass_mm2: f64) -> DetectedItem {
	// The centre of a pixel coordinate system whose pixel (0, 0) covers 0..1 is at +0.5.
	let (cx, cy) = (fit.cx * mm_per_px, fit.cy * mm_per_px);
	let (w, h) = (fit.w * mm_per_px, fit.h * mm_per_px);
	let rect = Rect::new(cx - w / 2.0, cy - h / 2.0, w, h);
	DetectedItem {
		rect,
		angle_deg: fit.angle_deg,
		kind: classify(w, h, glass_mm2),
		confidence,
	}
}

fn classify(w: f64, h: f64, glass_mm2: f64) -> ItemKind {
	let (long, short) = (w.max(h), w.min(h));
	let ratio = long / short;
	if (1.5..1.68).contains(&ratio) && (78.0..94.0).contains(&long) && (49.0..60.0).contains(&short)
	{
		ItemKind::Card
	} else if w * h >= 0.35 * glass_mm2 && (1.25..1.5).contains(&ratio) {
		ItemKind::Document
	} else {
		ItemKind::Photo
	}
}

// ---------------------------------------------------------------------------------------------
// Merging and order

fn merge_overlapping(mut items: Vec<Candidate>, mm_per_px: f64, glass_mm2: f64) -> Vec<Candidate> {
	'again: loop {
		for i in 0..items.len() {
			for j in i + 1..items.len() {
				let (a, b) = (&items[i].item, &items[j].item);
				let pa = corners(&a.rect, a.angle_deg).to_vec();
				let pb = corners(&b.rect, b.angle_deg).to_vec();
				let inter = polygon_area(&clip(&pa, &pb));
				if inter > 0.5 * a.rect.area().min(b.rect.area()) {
					let b = items.remove(j);
					let a = items.remove(i);
					let mut hull = a.hull;
					hull.extend(b.hull);
					let hull_i = convex_hull(
						hull.iter()
							.map(|p| Point::new((p.0 * 2.0) as i32, (p.1 * 2.0) as i32))
							.collect::<Vec<_>>(),
					);
					let hull: Vec<(f64, f64)> = hull_i
						.iter()
						.map(|p| (f64::from(p.x) / 2.0, f64::from(p.y) / 2.0))
						.collect();
					let fit = min_area_rect(&hull);
					let confidence = a.item.confidence.min(b.item.confidence);
					items.push(Candidate {
						item: item_from_fit(&fit, mm_per_px, confidence, glass_mm2),
						hull,
					});
					continue 'again;
				}
			}
		}
		return items;
	}
}

/// Rows from the top, left to right within a row; items whose centres are within half the
/// shorter item's height of the row's first belong to that row.
fn reading_order(items: &mut [Candidate]) {
	items.sort_by(|a, b| a.item.rect.centre().1.total_cmp(&b.item.rect.centre().1));
	let mut row_start = 0;
	let mut i = 0;
	while i < items.len() {
		let first = &items[row_start].item;
		let tol = 0.5 * first.rect.h.min(first.rect.w);
		if items[i].item.rect.centre().1 - first.rect.centre().1 > tol {
			items[row_start..i]
				.sort_by(|a, b| a.item.rect.centre().0.total_cmp(&b.item.rect.centre().0));
			row_start = i;
		}
		i += 1;
	}
	items[row_start..].sort_by(|a, b| a.item.rect.centre().0.total_cmp(&b.item.rect.centre().0));
}

// ---------------------------------------------------------------------------------------------
// Convex polygon clipping (Sutherland-Hodgman) for overlap and IoU

fn clip(subject: &[(f64, f64)], clipper: &[(f64, f64)]) -> Vec<(f64, f64)> {
	let mut out = subject.to_vec();
	// The corner order is clockwise on screen, which is positive in a y-down cross product.
	for i in 0..clipper.len() {
		let (a, b) = (clipper[i], clipper[(i + 1) % clipper.len()]);
		let inside = |p: (f64, f64)| (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0) >= 0.0;
		let cross = |p: (f64, f64), q: (f64, f64)| {
			let (dp, dq) = (
				(b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0),
				(b.0 - a.0) * (q.1 - a.1) - (b.1 - a.1) * (q.0 - a.0),
			);
			let t = dp / (dp - dq);
			(p.0 + t * (q.0 - p.0), p.1 + t * (q.1 - p.1))
		};
		let input = std::mem::take(&mut out);
		for k in 0..input.len() {
			let (p, q) = (input[k], input[(k + 1) % input.len()]);
			match (inside(p), inside(q)) {
				(true, true) => out.push(q),
				(true, false) => out.push(cross(p, q)),
				(false, true) => {
					out.push(cross(p, q));
					out.push(q);
				}
				(false, false) => {}
			}
		}
		if out.is_empty() {
			break;
		}
	}
	out
}

fn polygon_area(p: &[(f64, f64)]) -> f64 {
	if p.len() < 3 {
		return 0.0;
	}
	let mut s = 0.0;
	for i in 0..p.len() {
		let (a, b) = (p[i], p[(i + 1) % p.len()]);
		s += a.0 * b.1 - b.0 * a.1;
	}
	s.abs() / 2.0
}
