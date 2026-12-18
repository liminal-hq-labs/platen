// Each selection drawn through its own adjustments: the Glass view's overlays and the Items view's pictures.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The pictures come from the render worker (`crate::render`); this module only places them. In the Glass view the canvas draws
//! the unadjusted preview once, dimmed, and over it one image per selection at the selection's box, the active selection's last
//! (overlapping selections are drawn as the active one renders them). "Show adjustments" off and "Before" held draw no
//! overlay. While a selection is dragged its picture moves with the marquee. The Items view's tiles are `preview::items`.

use lintel_core::geometry::{Point, Size};
use lintel_widgets::image_view::RegionOverlay;
use lintel_widgets::marquee::{MarqueeId, MarqueeRect};

use crate::app::Platen;
use crate::render::TileKind;

/// The overlays for the Glass view, in drawing order: the active selection last.
pub fn overlays(app: &Platen) -> Vec<RegionOverlay> {
	let mut overlays = adjusted(app);
	overlays.extend(unticked(app));
	overlays
}

/// How much of the glass's dimness an unticked selection takes: it reads as left out of the scan (P15).
const UNTICKED_DIM: f32 = 0.45;

/// A dark veil over each unticked selection, clipped to its outline, so it looks dimmed like the glass around it and not
/// scanned. The outline itself is Lintel's.
fn unticked(app: &Platen) -> Vec<RegionOverlay> {
	use lintel_scene::image::Image;
	let Some(veil) = Image::from_rgba8(1, 1, &[0, 0, 0, 255]) else {
		return Vec::new();
	};
	let live = app.preview.live();
	app.preview
		.selections()
		.items()
		.iter()
		.filter(|item| !item.sel.included)
		.map(|item| {
			let place = live.iter().find(|(id, _)| id.0 == item.id).map_or_else(
				|| super::selections::marquee_rect(&item.sel),
				|(_, rect)| *rect,
			);
			RegionOverlay::new(veil.clone(), place)
				.clip(MarqueeId(item.id))
				.opacity(UNTICKED_DIM)
		})
		.collect()
}

/// The overlays of the selections' adjusted pictures.
fn adjusted(app: &Platen) -> Vec<RegionOverlay> {
	let render = app.render_state();
	if !render.drawn() {
		return Vec::new();
	}
	let selections = app.preview.selections();
	let active = selections.active_id();
	// "Before" shows the selection being edited unadjusted (every selection, in the Default scope).
	let before = render.before_held();
	if before && active.is_none() {
		return Vec::new();
	}
	let live = app.preview.live();
	let mut ids: Vec<u64> = selections
		.items()
		.iter()
		.map(|item| item.id)
		.filter(|id| Some(*id) != active)
		.collect();
	ids.extend(active);
	ids.into_iter()
		.filter(|id| !(before && Some(*id) == active))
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
