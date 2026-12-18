// The page strip: the pages of a feeder scan along the bottom of the preview, to turn, remove and put in order.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The page strip (`docs/ui.md`, "Scan, preview and cancel" step 6; PLT-282 to PLT-284), region `pages`. It is Lintel's
//! [`TileGrid`] as a strip: one tile for each page, in the order of the file, with the page's picture turned the way the file
//! will turn it, its number, its side when both sides are scanned, a tick (a page that is not ticked is left out), and
//! Rotate and Remove. Dragging a tile, or Ctrl and the arrows, moves it. Nothing is written until Save, so the order is
//! the file's order.
//!
//! It shows while a feeder job runs and while its pages wait for Save or Discard, and goes when the file is written. A job
//! that writes one file a page has no strip: its files are listed in the results strip as they are written.

use lintel_core::element::Element;
use lintel_core::layout::{Align, Dim, Padding, Space, column, row};
use lintel_core::reference::{Label, LabelTone};
use lintel_core::region::{Landmark, Region};
use lintel_widgets::button::{Button, ButtonVariant};
use lintel_widgets::tile_grid::{Tile, TileAction, TileGrid, TileLayout};

use super::parts::{Surface, panel_ruled};
use crate::app::Platen;
use crate::i18n::{keys, t, ui};
use crate::job::feeder::{PageItem, PagesMsg, Side};
use crate::msg::Msg;

/// The room under the tiles for the strip's horizontal scroll bar: the grid clips its text to the tile height less this, so
/// the element is this much taller than the tiles (`docs/lintel-gaps.md`).
const GUTTER: f32 = 16.0;

/// The strip's height, in logical pixels: the tile's picture, its caption and its detail.
pub const STRIP_HEIGHT: f32 = 176.0;

/// The strip, or `None` when no feeder job has anything to show.
pub fn strip(app: &Platen) -> Option<Element<Msg>> {
	let feeder = app.job.feeder.as_ref()?;
	if !feeder.one_file || (feeder.pages.is_empty() && !app.job.busy() && !app.pages_waiting()) {
		return None;
	}
	let count = feeder.pages.len();
	let tiles: Vec<Tile> = feeder
		.pages
		.iter()
		.enumerate()
		.map(|(index, page)| tile(index, count, page, feeder.duplex))
		.collect();
	let waiting = app.pages_waiting();
	let included = feeder.included();
	let grid = TileGrid::new(
		ui(keys::PLATEN_PAGES_NAME),
		TileLayout::Strip {
			height: STRIP_HEIGHT,
		},
		tiles,
	)
	.selection(&feeder.selected)
	.actions(&[TileAction::Rotate, TileAction::Remove])
	.reorderable(true)
	.empty_text(ui(keys::PLATEN_PAGES_EMPTY))
	.on_change(|selection| Msg::Pages(PagesMsg::Select(selection)))
	.on_toggle(|id, on| Msg::Pages(PagesMsg::Tick(id, on)))
	.on_action(|id, action| {
		Msg::Pages(match action {
			TileAction::Rotate => PagesMsg::Rotate(id),
			TileAction::Remove => PagesMsg::Remove(id),
		})
	})
	.on_move(|id, to| Msg::Pages(PagesMsg::Move(id, to)));
	let save_label = if included == 1 {
		ui(keys::PLATEN_PAGES_SAVE_ONE)
	} else {
		t(keys::PLATEN_PAGES_SAVE_MANY).arg("count", included).ui()
	};
	let mut heading = vec![
		Element::from(
			Label::new(ui(keys::PLATEN_PAGES_TITLE))
				.style("ui-sm")
				.tone(LabelTone::Secondary),
		)
		.grow(1.0),
	];
	if feeder.blanks > 0 {
		heading.push(
			Element::from(
				Label::new(t(keys::PLATEN_PAGES_BLANK).arg("count", feeder.blanks).ui())
					.style("ui-sm")
					.tone(LabelTone::Muted),
			)
			.shrink(0.0),
		);
	}
	heading.push(
		Element::from(
			Button::new(ui(keys::PLATEN_PAGES_DISCARD))
				.variant(ButtonVariant::Ghost)
				.on_press(Msg::Pages(PagesMsg::Discard)),
		)
		.disabled(!waiting)
		.shrink(0.0),
	);
	heading.push(
		Element::from(
			Button::new(save_label)
				.variant(ButtonVariant::Primary)
				.on_press(Msg::Pages(PagesMsg::Save)),
		)
		.disabled(!waiting || included == 0)
		.shrink(0.0),
	);
	let mut parts = vec![
		row(heading).gap(Space::S2).align(Align::Center),
		Element::from(grid)
			.width(Dim::Percent(100.0))
			.height(Dim::Px(STRIP_HEIGHT + GUTTER))
			.shrink(0.0),
	];
	if waiting {
		parts.push(Element::from(
			Label::new(ui(keys::PLATEN_PAGES_HINT))
				.style("ui-sm")
				.tone(LabelTone::Muted),
		));
	}
	let body = column(parts)
		.gap(Space::S1)
		.align(Align::Stretch)
		.padding(Padding::symmetric(Space::S4, Space::S2));
	Some(
		panel_ruled(Surface::Panel, true, body)
			.shrink(0.0)
			.region(Region::new("pages", ui(keys::PLATEN_PAGES_REGION)).landmark(Landmark::Region)),
	)
}

fn side_word(side: Side) -> lintel_i18n::UiText {
	ui(match side {
		Side::Front => keys::PLATEN_PAGES_SIDE_FRONT,
		Side::Back => keys::PLATEN_PAGES_SIDE_BACK,
	})
}

fn tile(index: usize, count: usize, page: &PageItem, duplex: bool) -> Tile {
	let position = index + 1;
	let (width, height) = page.size();
	let name = t(keys::PLATEN_PAGES_TILE)
		.arg("index", position)
		.arg("count", count)
		.ui();
	let side = page.side.filter(|_| duplex);
	let detail = match side {
		Some(side) => side_word(side),
		None => t(keys::PLATEN_PAGES_DETAIL)
			.arg("width", width)
			.arg("height", height)
			.ui(),
	};
	let description = match side {
		Some(side) => t(keys::PLATEN_PAGES_DESCRIPTION)
			.arg("side", side_word(side).resolve())
			.arg("width", width)
			.arg("height", height)
			.ui(),
		None => t(keys::PLATEN_PAGES_DESCRIPTION_ONE_SIDED)
			.arg("width", width)
			.arg("height", height)
			.ui(),
	};
	let mut tile = Tile::new(page.id.0.into(), name)
		.caption(t(keys::PLATEN_PAGES_CAPTION).arg("index", position).ui())
		.detail(detail)
		.description(description)
		.checked(page.included);
	if let Some(image) = page.image() {
		tile = tile.picture(image.clone());
	}
	tile
}
