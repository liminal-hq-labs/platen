// Geometry options: unit conversion and the order edges are set in.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Platen's geometry is millimetres from the device's origin (PLT-8). A device's `tl-x`, `tl-y`,
//! `br-x` and `br-y` may be fixed point or whole numbers, in millimetres or in pixels. This module
//! converts between the two and plans the order edges are written in, so that no intermediate
//! state is one a backend would reject (`docs/scanner-capabilities.md`, "Rules for distrust").

use platen_core::MM_PER_INCH;

use crate::api::{RawOption, RawType, RawUnit, RawValue, fix, unfix};

/// What a geometry option's number means.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EdgeUnit {
	/// Millimetres.
	Mm,
	/// Pixels at this resolution.
	Pixel(f64),
}

impl EdgeUnit {
	/// The unit of `option`, given the resolution in force. Pixels need a resolution; without one
	/// the edge cannot be converted and `None` says so.
	pub fn of(option: &RawOption, dpi: Option<f64>) -> Option<EdgeUnit> {
		match option.unit {
			RawUnit::Pixel => dpi.filter(|d| *d > 0.0).map(EdgeUnit::Pixel),
			_ => Some(EdgeUnit::Mm),
		}
	}

	/// A device number to millimetres.
	pub fn to_mm(self, option: &RawOption, raw: i32) -> f64 {
		let n = match option.kind {
			RawType::Fixed => unfix(raw),
			_ => f64::from(raw),
		};
		match self {
			EdgeUnit::Mm => n,
			EdgeUnit::Pixel(dpi) => n / dpi * MM_PER_INCH,
		}
	}

	/// Millimetres to the device's own number and type, rounded to the nearest representable
	/// value (the device rounds again and says so with `INEXACT`).
	pub fn from_mm(self, option: &RawOption, mm: f64) -> RawValue {
		let n = match self {
			EdgeUnit::Mm => mm,
			EdgeUnit::Pixel(dpi) => mm / MM_PER_INCH * dpi,
		};
		match option.kind {
			RawType::Fixed => RawValue::Fixed(fix(n)),
			_ => RawValue::Int(n.round().clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32),
		}
	}
}

/// One of the four scan-area options.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
	/// `tl-x`.
	Left,
	/// `tl-y`.
	Top,
	/// `br-x`.
	Right,
	/// `br-y`.
	Bottom,
}

/// The scan area as four edges in device millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edges {
	/// `tl-x`.
	pub left: f64,
	/// `tl-y`.
	pub top: f64,
	/// `br-x`.
	pub right: f64,
	/// `br-y`.
	pub bottom: f64,
}

/// The writes that take the area from `current` to `target`, in order. `min_left` and `min_top`
/// are the smallest values the top-left options accept (normally zero).
///
/// The rule from the distrust list, made exact per axis:
///
/// - **Shrinking** an axis: move its top-left edge to the minimum first, then set the bottom-right
///   edge, then the top-left edge. The box is never narrower than the final box on the way, so a
///   backend with a minimum size never rejects an intermediate state.
/// - **Growing or keeping** the size: set the bottom-right edge first, unless the new bottom-right
///   would not clear the old top-left edge (a move to the left or up), when the top-left edge goes
///   first.
///
/// Writes that would not change a value are left out.
pub fn plan(current: Edges, target: Edges, min_left: f64, min_top: f64) -> Vec<(Edge, f64)> {
	let mut out = Vec::new();
	axis(
		&mut out,
		(Edge::Left, Edge::Right),
		(current.left, current.right),
		(target.left, target.right),
		min_left,
	);
	axis(
		&mut out,
		(Edge::Top, Edge::Bottom),
		(current.top, current.bottom),
		(target.top, target.bottom),
		min_top,
	);
	out
}

const SAME: f64 = 1e-3;

fn axis(
	out: &mut Vec<(Edge, f64)>,
	(near, far): (Edge, Edge),
	(cur_near, cur_far): (f64, f64),
	(new_near, new_far): (f64, f64),
	min_near: f64,
) {
	let mut push = |edge: Edge, value: f64, now: &mut f64| {
		if (value - *now).abs() > SAME {
			out.push((edge, value));
			*now = value;
		}
	};
	let (mut a, mut b) = (cur_near, cur_far);
	if new_far - new_near < cur_far - cur_near - SAME {
		// Shrinking.
		if a > min_near {
			push(near, min_near, &mut a);
		}
		push(far, new_far, &mut b);
		push(near, new_near, &mut a);
	} else if new_far > a + SAME {
		push(far, new_far, &mut b);
		push(near, new_near, &mut a);
	} else {
		push(near, new_near, &mut a);
		push(far, new_far, &mut b);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::api::RawConstraint;

	fn edges(l: f64, t: f64, r: f64, b: f64) -> Edges {
		Edges {
			left: l,
			top: t,
			right: r,
			bottom: b,
		}
	}

	/// A backend that is as strict as the notes say: every write must leave `near < far` and a
	/// minimum size, or it is refused.
	fn replay(start: Edges, writes: &[(Edge, f64)], min: f64) -> Result<Edges, String> {
		let mut e = start;
		for (edge, v) in writes {
			match edge {
				Edge::Left => e.left = *v,
				Edge::Top => e.top = *v,
				Edge::Right => e.right = *v,
				Edge::Bottom => e.bottom = *v,
			}
			if e.right - e.left < min - 1e-9 || e.bottom - e.top < min - 1e-9 {
				return Err(format!("{edge:?}={v} left {e:?}"));
			}
		}
		Ok(e)
	}

	#[test]
	fn every_pair_of_boxes_is_reachable_without_an_invalid_state() {
		let boxes = [
			edges(0.0, 0.0, 215.9, 296.9),
			edges(10.0, 10.0, 100.0, 120.0),
			edges(90.0, 100.0, 95.0, 105.0),
			edges(92.0, 102.0, 94.0, 104.0),
			edges(150.0, 200.0, 200.0, 250.0),
			edges(0.0, 0.0, 50.0, 50.0),
			edges(20.0, 0.0, 215.9, 20.0),
		];
		for from in boxes {
			for to in boxes {
				let writes = plan(from, to, 0.0, 0.0);
				let end = replay(from, &writes, 1.35)
					.unwrap_or_else(|e| panic!("{from:?} -> {to:?}: {e}"));
				assert_eq!(end, to, "{from:?} -> {to:?}");
			}
		}
	}

	#[test]
	fn shrinking_moves_the_top_left_to_the_minimum_first() {
		let writes = plan(
			edges(90.0, 90.0, 95.0, 95.0),
			edges(92.0, 92.0, 94.0, 94.0),
			0.0,
			0.0,
		);
		assert_eq!(
			writes[..3],
			[(Edge::Left, 0.0), (Edge::Right, 94.0), (Edge::Left, 92.0)]
		);
	}

	#[test]
	fn growing_sets_the_bottom_right_first() {
		let writes = plan(
			edges(10.0, 10.0, 50.0, 50.0),
			edges(0.0, 0.0, 100.0, 100.0),
			0.0,
			0.0,
		);
		assert_eq!(writes[0], (Edge::Right, 100.0));
		assert_eq!(writes[1], (Edge::Left, 0.0));
	}

	#[test]
	fn unchanged_edges_are_not_written() {
		let a = edges(0.0, 0.0, 215.9, 296.9);
		assert!(plan(a, a, 0.0, 0.0).is_empty());
	}

	fn option(kind: RawType, unit: RawUnit) -> RawOption {
		RawOption {
			index: 1,
			name: "tl-x".into(),
			title: String::new(),
			desc: String::new(),
			kind,
			unit,
			size: 4,
			cap: 0,
			constraint: RawConstraint::None,
		}
	}

	#[test]
	fn conversions_between_device_numbers_and_millimetres() {
		let fixed_mm = option(RawType::Fixed, RawUnit::Mm);
		let u = EdgeUnit::of(&fixed_mm, None).unwrap();
		assert_eq!(u.from_mm(&fixed_mm, 215.9), RawValue::Fixed(14_149_222));
		assert!((u.to_mm(&fixed_mm, 14_149_222) - 215.9).abs() < 1e-4);
		let int_px = option(RawType::Int, RawUnit::Pixel);
		assert_eq!(EdgeUnit::of(&int_px, None), None);
		let u = EdgeUnit::of(&int_px, Some(300.0)).unwrap();
		assert_eq!(u.from_mm(&int_px, 25.4), RawValue::Int(300));
		assert!((u.to_mm(&int_px, 300) - 25.4).abs() < 1e-9);
		let int_mm = option(RawType::Int, RawUnit::Mm);
		let u = EdgeUnit::of(&int_mm, None).unwrap();
		assert_eq!(u.from_mm(&int_mm, 10.4), RawValue::Int(10));
	}
}
