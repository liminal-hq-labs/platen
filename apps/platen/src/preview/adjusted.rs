// Each selection drawn through its own adjustments: the Glass view's overlays and the Items view's pictures.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The pictures come from the render worker (`crate::render`); this module only places them. In the Glass view the canvas draws
//! the unadjusted preview once, dimmed, and over it one image per selection at the selection's box, the active selection's last
//! (overlapping selections are drawn as the active one renders them). "Show adjustments" off and "Before" held draw no
//! overlay. While a selection is dragged its picture moves with the marquee. The Items view is a stub until WP-PLT-8: one
//! picture per selection, in rows, each from `render` on the preview's pixels.

use lintel_core::element::Element;
use lintel_core::geometry::{Point, Size};
use lintel_core::layout::{Align, Dim, Padding, Space, column, row};
use lintel_widgets::image_view::RegionOverlay;
use lintel_widgets::marquee::{MarqueeId, MarqueeRect};
use lintel_widgets::picture::Picture;

use crate::app::Platen;
use crate::i18n::{keys, t};
use crate::msg::Msg;
use crate::render::TileKind;

/// The side of an Items picture's box.
pub const ITEM_BOX: f32 = 168.0;

/// The overlays for the Glass view, in drawing order: the active selection last.
pub fn overlays(app: &Platen) -> Vec<RegionOverlay> {
	let render = app.render_state();
	if !render.drawn() {
		return Vec::new();
	}
	let selections = app.preview.selections();
	let active = selections.active_id();
	let live = app.preview.live();
	let mut ids: Vec<u64> = selections
		.items()
		.iter()
		.map(|item| item.id)
		.filter(|id| Some(*id) != active)
		.collect();
	ids.extend(active);
	ids.into_iter()
		.filter_map(|id| {
			let tile = render.tile(id, TileKind::Glass)?;
			// A drag moves the picture it has with the marquee; the picture is made again when the drag rests or ends.
			let (dx, dy) =
				live.iter()
					.find(|(marquee, _)| marquee.0 == id)
					.map_or((0.0, 0.0), |(_, rect)| {
						let (cx, cy) = tile.geometry.0.centre();
						(rect.centre.x - cx, rect.centre.y - cy)
					});
			let place = MarqueeRect {
				centre: Point::new(tile.centre.0 + dx, tile.centre.1 + dy),
				size: Size::new(tile.size.0, tile.size.1),
				angle: 0.0,
			};
			Some(RegionOverlay::new(tile.image.clone(), place).clip(MarqueeId(id)))
		})
		.collect()
}

/// The Items view: one picture per selection, or `None` when there is none yet (the view shows its empty text).
pub fn items(app: &Platen) -> Option<Element<Msg>> {
	let render = app.render_state();
	let selections = app.preview.selections();
	let count = selections.len();
	let mut boxes: Vec<Element<Msg>> = Vec::new();
	for (index, item) in selections.items().iter().enumerate() {
		let Some(tile) = render.tile(item.id, TileKind::Item) else {
			continue;
		};
		let name = t(keys::PLATEN_PREVIEW_SELECTION_NAME)
			.arg("index", index + 1)
			.arg("count", count)
			.ui();
		boxes.push(
			Element::from(Picture::new(tile.image.clone()).label(name))
				.width(Dim::Px(ITEM_BOX))
				.height(Dim::Px(ITEM_BOX)),
		);
	}
	if boxes.is_empty() {
		return None;
	}
	let per_row = ((crate::view::preview::pane_width(app) - 32.0) / (ITEM_BOX + 12.0))
		.floor()
		.max(1.0) as usize;
	let mut rows: Vec<Element<Msg>> = Vec::new();
	let mut rest = boxes.into_iter().peekable();
	while rest.peek().is_some() {
		let line: Vec<Element<Msg>> = rest.by_ref().take(per_row).collect();
		rows.push(row(line).gap(Space::S3));
	}
	Some(
		column(rows)
			.gap(Space::S3)
			.align(Align::Start)
			.padding(Padding::all(Space::S4)),
	)
}
