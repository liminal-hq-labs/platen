// The selections on the glass: the list, the active one, and the conversions to and from the viewer's marquees.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Selections (`docs/ui.md`, "Selections (marquees)"). Every rectangle is in device millimetres, as `platen-core`'s
//! [`Selection`] holds it; the viewer works in the same units (its content is the glass in millimetres), so a
//! marquee and a selection convert one to one. Nothing here knows a pixel.

use lintel_core::geometry::{Point, Size};
use lintel_widgets::marquee::{MarqueeId, MarqueeRect, MarqueeRules, Quarter};
use platen_core::{Area, Rect, Rotation, Selection};

/// The most selections on the glass.
pub const MAX_SELECTIONS: usize = 50;

/// The smallest a selection may be when the device names no minimum, in millimetres.
pub const MIN_SIZE_MM: f64 = 5.0;

/// How far a duplicate is offset from its original, in millimetres.
pub const DUPLICATE_OFFSET_MM: f64 = 5.0;

/// A selection with its identity: the viewer names a marquee by id, and the number on the chip is its position.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
	/// Stable while the item exists; never reused.
	pub id: u64,
	/// The rectangle, tilt, output rotation, tick and adjustments.
	pub sel: Selection,
}

/// The selections and which one is active.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Selections {
	items: Vec<Item>,
	active: Option<u64>,
	next: u64,
}

impl Selections {
	/// The items in output order.
	pub fn items(&self) -> &[Item] {
		&self.items
	}

	/// How many there are.
	pub fn len(&self) -> usize {
		self.items.len()
	}

	/// Whether there are none.
	pub fn is_empty(&self) -> bool {
		self.items.is_empty()
	}

	/// Whether another can be added.
	pub fn has_room(&self) -> bool {
		self.items.len() < MAX_SELECTIONS
	}

	/// The active item's id.
	pub fn active_id(&self) -> Option<u64> {
		self.active
	}

	/// The active item.
	pub fn active(&self) -> Option<&Item> {
		let id = self.active?;
		self.items.iter().find(|item| item.id == id)
	}

	/// The item with `id`.
	pub fn get(&self, id: u64) -> Option<&Item> {
		self.items.iter().find(|item| item.id == id)
	}

	/// Every item, writable.
	pub fn items_mut(&mut self) -> &mut [Item] {
		&mut self.items
	}

	/// The item with `id`, writable.
	pub fn get_mut(&mut self, id: u64) -> Option<&mut Item> {
		self.items.iter_mut().find(|item| item.id == id)
	}

	/// The position of the item with `id`, from zero.
	pub fn position(&self, id: u64) -> Option<usize> {
		self.items.iter().position(|item| item.id == id)
	}

	/// Makes `id` the active item, or none. An id that is not there leaves the active item as it was.
	pub fn activate(&mut self, id: Option<u64>) {
		if id.is_none_or(|id| self.get(id).is_some()) {
			self.active = id;
		}
	}

	/// Adds a ticked selection over `rect`, active, and returns its id; `None` when there is no room.
	pub fn add(&mut self, rect: Rect) -> Option<u64> {
		self.add_selection(Selection::new(rect))
	}

	/// Adds `sel` as it is, active.
	pub fn add_selection(&mut self, sel: Selection) -> Option<u64> {
		if !self.has_room() {
			return None;
		}
		self.next += 1;
		let id = self.next;
		self.items.push(Item { id, sel });
		self.active = Some(id);
		Some(id)
	}

	/// Copies the active selection, offset by [`DUPLICATE_OFFSET_MM`] and kept inside `area`; the copy carries the
	/// adjustments and is active. `None` when there is no active selection or no room.
	pub fn duplicate_active(&mut self, area: &Area) -> Option<u64> {
		let mut copy = self.active()?.sel;
		copy.rect.x += DUPLICATE_OFFSET_MM;
		copy.rect.y += DUPLICATE_OFFSET_MM;
		copy.clamp_to(area);
		self.add_selection(copy)
	}

	/// Removes the items in `ids`. The active one, if removed, is replaced by the item now at its position, else the last,
	/// else none.
	pub fn remove(&mut self, ids: &[u64]) {
		let at = self.active.and_then(|id| self.position(id));
		self.items.retain(|item| !ids.contains(&item.id));
		if self.active.is_some_and(|id| self.get(id).is_none()) {
			self.active = at
				.and_then(|at| self.items.get(at).or(self.items.last()))
				.map(|item| item.id);
		}
	}

	/// Removes every item.
	pub fn clear(&mut self) {
		self.items.clear();
		self.active = None;
	}

	/// Ticks or unticks an item.
	pub fn toggle(&mut self, id: u64) {
		if let Some(item) = self.get_mut(id) {
			item.sel.included = !item.sel.included;
		}
	}

	/// Turns the output of item `id` by a quarter turn.
	pub fn turn(&mut self, id: u64, clockwise: bool) {
		if let Some(item) = self.get_mut(id) {
			let rotation = item.sel.rotation;
			item.sel.rotation = if clockwise {
				rotation.clockwise()
			} else {
				rotation.anticlockwise()
			};
		}
	}

	/// Puts item `id`'s geometry where the viewer proposes it, kept inside `area` (the tilted rectangle's box too).
	pub fn set_geometry(&mut self, id: u64, rect: MarqueeRect, area: &Area) {
		if let Some(item) = self.get_mut(id) {
			let (rect, angle) = to_selection_geometry(rect);
			item.sel.rect = rect;
			item.sel.angle_deg = angle;
			item.sel.clamp_to(area);
		}
	}

	/// Replaces the list, for undo.
	pub fn restore(&mut self, saved: Selections) {
		*self = saved;
	}

	/// The items as the viewer draws them: its marquees, in output order.
	pub fn marquee_rects(&self) -> Vec<(MarqueeId, MarqueeRect)> {
		self.items
			.iter()
			.map(|item| (MarqueeId(item.id), marquee_rect(&item.sel)))
			.collect()
	}
}

/// A selection's rectangle as the viewer's marquee rectangle.
pub fn marquee_rect(sel: &Selection) -> MarqueeRect {
	let (cx, cy) = sel.rect.centre();
	MarqueeRect {
		centre: Point::new(cx, cy),
		size: Size::new(sel.rect.w, sel.rect.h),
		angle: sel.angle_deg,
	}
}

/// A marquee rectangle as the selection's unturned rectangle and tilt.
pub fn to_selection_geometry(rect: MarqueeRect) -> (Rect, f64) {
	(
		Rect::new(
			rect.centre.x - rect.size.width / 2.0,
			rect.centre.y - rect.size.height / 2.0,
			rect.size.width,
			rect.size.height,
		),
		rect.angle,
	)
}

/// Which way the output's top edge points after `rotation`.
pub fn quarter(rotation: Rotation) -> Quarter {
	match rotation.count() {
		1 => Quarter::Right,
		2 => Quarter::Down,
		3 => Quarter::Left,
		_ => Quarter::Up,
	}
}

/// What constrains the marquees: the glass for bounds, the device's minimum (or 5 mm) and step, the tilt handle in
/// Advanced only, proportions when locked.
pub fn rules(area: &Area, advanced: bool, lock: bool) -> MarqueeRules {
	let min = area.min_size.unwrap_or(0.0).max(MIN_SIZE_MM);
	let step = area.step.filter(|step| *step > 0.0);
	MarqueeRules {
		bounds: Some(lintel_core::geometry::Rect::new(
			0.0,
			0.0,
			area.width,
			area.height,
		)),
		min_size: Size::new(min, min),
		snap: step.map(|step| Size::new(step, step)),
		rotatable: advanced,
		keep_aspect: lock,
		..MarqueeRules::default()
	}
}

/// A new selection for "Add": centred, a quarter of the glass (half the width and half the height).
pub fn centred_quarter(area: &Area) -> Rect {
	let (w, h) = (area.width / 2.0, area.height / 2.0);
	Rect::new((area.width - w) / 2.0, (area.height - h) / 2.0, w, h)
}

#[cfg(test)]
mod tests {
	use super::*;
	use lintel_widgets::marquee::{self, Nudge};

	fn glass() -> Area {
		Area {
			width: 215.9,
			height: 296.926,
			min_size: Some(1.35),
			step: None,
		}
	}

	/// A small, repeatable source of numbers.
	fn numbers() -> impl FnMut() -> f64 {
		let mut seed = 0x5eed_u64;
		move || {
			seed = seed
				.wrapping_mul(6364136223846793005)
				.wrapping_add(1442695040888963407);
			(seed >> 33) as f64 / (1u64 << 31) as f64
		}
	}

	#[test]
	fn a_selection_never_leaves_the_glass() {
		let area = glass();
		let mut next = numbers();
		let mut list = Selections::default();
		let id = list.add(Rect::new(10.0, 10.0, 50.0, 50.0)).unwrap();
		for _ in 0..2000 {
			let rect = MarqueeRect {
				centre: Point::new(next() * 600.0 - 150.0, next() * 600.0 - 150.0),
				size: Size::new(next() * 400.0 + 0.1, next() * 400.0 + 0.1),
				angle: if next() < 0.5 { 0.0 } else { next() * 360.0 },
			};
			list.set_geometry(id, rect, &area);
			let sel = list.get(id).unwrap().sel;
			assert!(
				area.rect().contains(&sel.bounding_box(), 1e-6),
				"{sel:?} left the glass"
			);
		}
	}

	#[test]
	fn marquee_and_selection_convert_one_to_one() {
		let mut sel = Selection::new(Rect::new(12.5, 30.0, 100.0, 60.0));
		sel.angle_deg = 12.0;
		let (rect, angle) = to_selection_geometry(marquee_rect(&sel));
		assert!((rect.x - 12.5).abs() < 1e-9 && (rect.w - 100.0).abs() < 1e-9);
		assert_eq!(angle, 12.0);
	}

	#[test]
	fn resizing_then_the_inverse_resize_is_the_identity_within_a_step() {
		let area = glass();
		let rules = rules(&area, true, false);
		let start = marquee_rect(&Selection::new(Rect::new(40.0, 50.0, 80.0, 60.0)));
		for step in [0.1, 1.0, 10.0] {
			let there = marquee::nudge(start, step, step, Nudge::Resize, &rules);
			let back = marquee::nudge(there, -step, -step, Nudge::Resize, &rules);
			assert!((back.size.width - start.size.width).abs() <= step);
			assert!((back.size.height - start.size.height).abs() <= step);
			assert!((back.centre.x - start.centre.x).abs() <= step);
		}
	}

	#[test]
	fn there_are_at_most_fifty() {
		let mut list = Selections::default();
		for _ in 0..MAX_SELECTIONS {
			assert!(list.add(Rect::new(0.0, 0.0, 10.0, 10.0)).is_some());
		}
		assert!(list.add(Rect::new(0.0, 0.0, 10.0, 10.0)).is_none());
		assert!(!list.has_room());
	}

	#[test]
	fn removing_the_active_one_activates_its_neighbour() {
		let mut list = Selections::default();
		let a = list.add(Rect::new(0.0, 0.0, 10.0, 10.0)).unwrap();
		let b = list.add(Rect::new(20.0, 0.0, 10.0, 10.0)).unwrap();
		let c = list.add(Rect::new(40.0, 0.0, 10.0, 10.0)).unwrap();
		list.activate(Some(b));
		list.remove(&[b]);
		assert_eq!(list.active_id(), Some(c));
		list.remove(&[c]);
		assert_eq!(list.active_id(), Some(a));
		list.remove(&[a]);
		assert_eq!(list.active_id(), None);
	}

	#[test]
	fn a_duplicate_carries_the_adjustments_and_stays_inside() {
		let area = glass();
		let mut list = Selections::default();
		let id = list.add(Rect::new(200.0, 280.0, 15.0, 16.0)).unwrap();
		list.get_mut(id).unwrap().sel.rotation = Rotation::quarters(1);
		list.get_mut(id).unwrap().sel.adjust.auto.enabled = true;
		let copy = list.duplicate_active(&area).unwrap();
		let sel = list.get(copy).unwrap().sel;
		assert_eq!(sel.rotation, Rotation::quarters(1));
		assert!(sel.adjust.auto.enabled, "the copy keeps the Auto switch");
		assert!(area.rect().contains(&sel.rect, 1e-6));
		assert_eq!(list.active_id(), Some(copy));
	}
}
