// Geometry in device millimetres: rectangles, scan areas and selections.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use serde::{Deserialize, Serialize};

use crate::adjust::{AdjustDefaults, SelectionAdjust};

const EPS: f64 = 1e-9;

/// An axis-aligned rectangle in millimetres, origin at the device's corner (top left of the glass).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rect {
	/// Left edge.
	pub x: f64,
	/// Top edge.
	pub y: f64,
	/// Width.
	pub w: f64,
	/// Height.
	pub h: f64,
}

impl Rect {
	/// A rectangle from its corner and size.
	pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
		Self { x, y, w, h }
	}

	/// The right edge.
	pub fn right(&self) -> f64 {
		self.x + self.w
	}

	/// The bottom edge.
	pub fn bottom(&self) -> f64 {
		self.y + self.h
	}

	/// The centre point.
	pub fn centre(&self) -> (f64, f64) {
		(self.x + self.w / 2.0, self.y + self.h / 2.0)
	}

	/// The area in square millimetres.
	pub fn area(&self) -> f64 {
		self.w * self.h
	}

	/// True when every number is finite and the size is positive.
	pub fn is_valid(&self) -> bool {
		[self.x, self.y, self.w, self.h]
			.iter()
			.all(|v| v.is_finite())
			&& self.w > 0.0
			&& self.h > 0.0
	}

	/// True when `other` lies inside this rectangle, within `tolerance` millimetres.
	pub fn contains(&self, other: &Rect, tolerance: f64) -> bool {
		other.x >= self.x - tolerance
			&& other.y >= self.y - tolerance
			&& other.right() <= self.right() + tolerance
			&& other.bottom() <= self.bottom() + tolerance
	}

	/// The smallest rectangle covering both.
	pub fn union(&self, other: &Rect) -> Rect {
		let x = self.x.min(other.x);
		let y = self.y.min(other.y);
		Rect::new(
			x,
			y,
			self.right().max(other.right()) - x,
			self.bottom().max(other.bottom()) - y,
		)
	}

	/// The overlap of the two, or `None` when they do not overlap.
	pub fn intersection(&self, other: &Rect) -> Option<Rect> {
		let x = self.x.max(other.x);
		let y = self.y.max(other.y);
		let r = self.right().min(other.right());
		let b = self.bottom().min(other.bottom());
		(r > x && b > y).then(|| Rect::new(x, y, r - x, b - y))
	}

	/// Rounds the edges outward to a grid of `step` millimetres (a pass snapped outward to device
	/// steps, see `docs/architecture.md`). A step of zero or less returns the rectangle unchanged.
	pub fn snapped_outward(&self, step: f64) -> Rect {
		if step <= 0.0 {
			return *self;
		}
		let x = (self.x / step + EPS).floor() * step;
		let y = (self.y / step + EPS).floor() * step;
		let r = (self.right() / step - EPS).ceil() * step;
		let b = (self.bottom() / step - EPS).ceil() * step;
		Rect::new(x, y, r - x, b - y)
	}
}

/// The largest extent a source can scan, plus the smallest size and the step where known.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Area {
	/// Maximum width in millimetres.
	pub width: f64,
	/// Maximum height in millimetres.
	pub height: f64,
	/// The smallest width or height the device accepts, where known.
	pub min_size: Option<f64>,
	/// The grid the device rounds geometry to, where known.
	pub step: Option<f64>,
}

impl Area {
	/// An area with no minimum and no step.
	pub const fn new(width: f64, height: f64) -> Self {
		Self {
			width,
			height,
			min_size: None,
			step: None,
		}
	}

	/// The whole area as a rectangle at the origin.
	pub fn rect(&self) -> Rect {
		Rect::new(0.0, 0.0, self.width, self.height)
	}

	/// True when the extent is usable.
	pub fn is_valid(&self) -> bool {
		self.width.is_finite() && self.height.is_finite() && self.width > 0.0 && self.height > 0.0
	}

	/// Fits `r` into the area: size within the minimum and the extent, position inside, then
	/// snapped to the step. Clamping a clamped rectangle changes nothing.
	pub fn clamp_rect(&self, r: Rect) -> Rect {
		let min = self
			.min_size
			.unwrap_or(0.0)
			.min(self.width)
			.min(self.height);
		let step = self.step.filter(|s| *s > 0.0);
		let fix = |v: f64, lo: f64, hi: f64| {
			let v = if v.is_finite() { v } else { lo };
			let v = v.clamp(lo, hi);
			match step {
				Some(s) if v < hi - EPS => ((v / s).round() * s).clamp(lo, hi),
				_ => v,
			}
		};
		let w = fix(r.w, min, self.width);
		let h = fix(r.h, min, self.height);
		let x = fix(r.x, 0.0, (self.width - w).max(0.0));
		let y = fix(r.y, 0.0, (self.height - h).max(0.0));
		Rect::new(x, y, w, h)
	}
}

/// A quarter-turn rotation applied to a selection's output.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rotation(u8);

impl Rotation {
	/// No rotation.
	pub const NONE: Rotation = Rotation(0);

	/// A rotation of `quarters` quarter turns clockwise (taken modulo four).
	pub const fn quarters(quarters: u8) -> Self {
		Rotation(quarters % 4)
	}

	/// The number of quarter turns, 0 to 3.
	pub const fn count(self) -> u8 {
		self.0
	}

	/// The angle in degrees: 0, 90, 180 or 270.
	pub const fn degrees(self) -> u16 {
		self.0 as u16 * 90
	}

	/// One more quarter turn clockwise.
	pub const fn clockwise(self) -> Self {
		Rotation((self.0 + 1) % 4)
	}

	/// One quarter turn anticlockwise.
	pub const fn anticlockwise(self) -> Self {
		Rotation((self.0 + 3) % 4)
	}

	/// True when width and height swap in the output.
	pub const fn swaps_axes(self) -> bool {
		self.0 % 2 == 1
	}
}

/// One item to scan: a rectangle, tilted by an angle, with an output rotation and a tick.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Selection {
	/// The unrotated rectangle; the tilt is about its centre.
	pub rect: Rect,
	/// The tilt in degrees, positive clockwise, as found or set by the person.
	pub angle_deg: f64,
	/// The quarter turn applied to the saved picture.
	pub rotation: Rotation,
	/// Whether it is scanned (new selections are ticked, PLT-27).
	pub included: bool,
	/// This selection's own adjustments (Auto and manual overrides), computed from and applied to
	/// its own pixels.
	pub adjust: SelectionAdjust,
}

impl Selection {
	/// A ticked, untilted, unrotated selection.
	pub fn new(rect: Rect) -> Self {
		Self {
			rect,
			angle_deg: 0.0,
			rotation: Rotation::NONE,
			included: true,
			adjust: SelectionAdjust::default(),
		}
	}

	/// A new selection that starts from the document's adjustment defaults.
	pub fn with_defaults(rect: Rect, defaults: &AdjustDefaults) -> Self {
		Self {
			adjust: SelectionAdjust::from_defaults(defaults),
			..Self::new(rect)
		}
	}

	/// The axis-aligned box that holds the tilted rectangle.
	pub fn bounding_box(&self) -> Rect {
		let (cx, cy) = self.rect.centre();
		let (s, c) = self.angle_deg.to_radians().sin_cos();
		let (hw, hh) = (self.rect.w / 2.0, self.rect.h / 2.0);
		let ex = hw * c.abs() + hh * s.abs();
		let ey = hw * s.abs() + hh * c.abs();
		Rect::new(cx - ex, cy - ey, ex * 2.0, ey * 2.0)
	}

	/// The size of the saved picture in millimetres, after the quarter turn.
	pub fn output_size(&self) -> (f64, f64) {
		if self.rotation.swaps_axes() {
			(self.rect.h, self.rect.w)
		} else {
			(self.rect.w, self.rect.h)
		}
	}

	/// Keeps the tilted selection inside `area`: shrinks it about its centre when its bounding
	/// box is too large, then slides it in. The area's step and minimum apply to an untilted
	/// selection only, as a tilted one is cropped in software.
	pub fn clamp_to(&mut self, area: &Area) {
		if !self.rect.is_valid() || !area.is_valid() {
			return;
		}
		if self.angle_deg == 0.0 {
			self.rect = area.clamp_rect(self.rect);
			return;
		}
		let bb = self.bounding_box();
		let scale = (area.width / bb.w).min(area.height / bb.h);
		if scale < 1.0 {
			let (cx, cy) = self.rect.centre();
			self.rect.w *= scale;
			self.rect.h *= scale;
			self.rect.x = cx - self.rect.w / 2.0;
			self.rect.y = cy - self.rect.h / 2.0;
		}
		let bb = self.bounding_box();
		let dx = (-bb.x).max(0.0) - (bb.right() - area.width).max(0.0);
		let dy = (-bb.y).max(0.0) - (bb.bottom() - area.height).max(0.0);
		self.rect.x += dx;
		self.rect.y += dy;
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn brother() -> Area {
		Area {
			width: 215.9,
			height: 296.926,
			min_size: Some(1.35466),
			step: None,
		}
	}

	#[test]
	fn clamp_keeps_a_rectangle_inside() {
		let a = brother();
		let r = a.clamp_rect(Rect::new(-5.0, 400.0, 500.0, 0.1));
		assert!(a.rect().contains(&r, 1e-9), "{r:?}");
		assert!(r.w <= a.width && r.h >= 1.35466 - 1e-12);
	}

	#[test]
	fn clamp_is_idempotent_with_and_without_a_step() {
		let stepped = Area {
			width: 203.2,
			height: 254.0,
			min_size: None,
			step: Some(0.5),
		};
		let mut seed = 12345u64;
		let mut next = || {
			seed = seed
				.wrapping_mul(6364136223846793005)
				.wrapping_add(1442695040888963407);
			((seed >> 33) as f64 / (1u64 << 31) as f64) * 600.0 - 100.0
		};
		for area in [brother(), stepped] {
			for _ in 0..500 {
				let r = Rect::new(next(), next(), next(), next());
				let once = area.clamp_rect(r);
				assert!(
					area.rect().contains(&once, 1e-9),
					"{once:?} outside {area:?}"
				);
				assert_eq!(area.clamp_rect(once), once);
			}
		}
	}

	#[test]
	fn clamp_snaps_to_the_step() {
		let a = Area {
			width: 100.0,
			height: 100.0,
			min_size: None,
			step: Some(2.0),
		};
		let r = a.clamp_rect(Rect::new(10.9, 3.1, 20.2, 30.9));
		assert_eq!(r, Rect::new(10.0, 4.0, 20.0, 30.0));
	}

	#[test]
	fn tilted_selection_stays_inside() {
		let a = brother();
		for angle in [-80.0, -12.0, 7.0, 45.0, 89.0] {
			let mut s = Selection::new(Rect::new(180.0, 250.0, 150.0, 90.0));
			s.angle_deg = angle;
			s.clamp_to(&a);
			assert!(
				a.rect().contains(&s.bounding_box(), 1e-6),
				"{angle}: {:?}",
				s.bounding_box()
			);
		}
	}

	#[test]
	fn rotation_wraps_and_swaps() {
		assert_eq!(Rotation::quarters(5).count(), 1);
		assert_eq!(Rotation::NONE.anticlockwise().degrees(), 270);
		let mut s = Selection::new(Rect::new(0.0, 0.0, 30.0, 20.0));
		assert_eq!(s.output_size(), (30.0, 20.0));
		s.rotation = s.rotation.clockwise();
		assert_eq!(s.output_size(), (20.0, 30.0));
	}

	#[test]
	fn snapped_outward_grows_to_the_grid() {
		let r = Rect::new(10.3, 20.7, 5.0, 5.0).snapped_outward(1.0);
		assert_eq!(r, Rect::new(10.0, 20.0, 6.0, 6.0));
		assert!(r.contains(&Rect::new(10.3, 20.7, 5.0, 5.0), 1e-9));
	}

	#[test]
	fn union_and_intersection() {
		let a = Rect::new(0.0, 0.0, 10.0, 10.0);
		let b = Rect::new(5.0, 5.0, 10.0, 10.0);
		assert_eq!(a.union(&b), Rect::new(0.0, 0.0, 15.0, 15.0));
		assert_eq!(a.intersection(&b), Some(Rect::new(5.0, 5.0, 5.0, 5.0)));
		assert_eq!(a.intersection(&Rect::new(20.0, 0.0, 1.0, 1.0)), None);
	}
}
