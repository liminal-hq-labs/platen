// The results strip: one tile for every file a scan wrote.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The results strip (`docs/ui.md`, "Scan, preview and cancel", step 3), region `results`, between the glass and the
//! readout row. Each finished output is a tile: a thumbnail, the file name, and Open and Show in folder. It grows while a
//! job runs, stays after it, and closes with its button or when the next scan starts. The newest tiles are shown when
//! there are more than fit; the toast and the folder have the rest.

use lintel_core::element::Element;
use lintel_core::layout::{Align, Dim, Padding, Space, column, row};
use lintel_core::reference::{Label, LabelTone};
use lintel_core::region::{Landmark, Region};
use lintel_widgets::button::{Button, ButtonVariant};
use lintel_widgets::picture::Picture;

use super::parts::{Surface, panel_ruled};
use crate::app::Platen;
use crate::i18n::{keys, t, ui};
use crate::job::results::ResultItem;
use crate::msg::Msg;

/// The room a tile takes: its thumbnail, a name of the default length and the two buttons.
const TILE_WIDTH: f32 = 290.0;

/// The height of a thumbnail, in logical pixels.
const THUMB: f32 = 56.0;

/// The strip, or `None` when there is nothing to list.
pub fn strip(app: &Platen) -> Option<Element<Msg>> {
	let results = app.job.results();
	if results.is_empty() {
		return None;
	}
	// As many of the newest tiles as the pane has room for, at least one.
	let room = super::preview::pane_width(app) - 32.0;
	let fit = ((room / TILE_WIDTH).floor() as usize).max(1);
	let skipped = results.len().saturating_sub(fit);
	let tiles: Vec<Element<Msg>> = results[skipped..].iter().map(tile).collect();
	let mut heading = vec![
		Element::from(
			Label::new(ui(keys::PLATEN_RESULTS_TITLE))
				.style("ui-sm")
				.tone(LabelTone::Secondary),
		)
		.grow(1.0),
	];
	if !app.job.busy() {
		heading.push(
			Element::from(
				Button::new(ui(keys::PLATEN_RESULTS_DISMISS))
					.variant(ButtonVariant::Ghost)
					.on_press(Msg::DismissResults),
			)
			.shrink(0.0),
		);
	}
	let body = column([
		row(heading).align(Align::Center),
		row(tiles).gap(Space::S3).align(Align::Center),
	])
	.gap(Space::S1)
	.align(Align::Stretch)
	.padding(Padding::symmetric(Space::S4, Space::S2));
	Some(
		panel_ruled(Surface::Panel, true, body).shrink(0.0).region(
			Region::new("results", ui(keys::PLATEN_RESULTS_REGION)).landmark(Landmark::Region),
		),
	)
}

fn tile(item: &ResultItem) -> Element<Msg> {
	let name = item.name.clone();
	let thumb: Element<Msg> = match &item.image {
		Some(image) => Element::from(
			Picture::new(image.clone())
				.label(t(keys::PLATEN_RESULTS_THUMB).arg("name", &name).ui()),
		)
		.width(Dim::Px(THUMB))
		.height(Dim::Px(THUMB)),
		None => Element::from(Label::new(ui(keys::PLATEN_RESULTS_TITLE)))
			.width(Dim::Px(THUMB))
			.height(Dim::Px(THUMB)),
	};
	let open = Element::from(
		Button::new(ui(keys::PLATEN_RESULTS_OPEN))
			.accessible_name(t(keys::PLATEN_RESULTS_OPEN_A11Y).arg("name", &name).ui())
			.on_press(Msg::OpenPath(item.path.clone())),
	)
	.shrink(0.0);
	let show = Element::from(
		Button::new(ui(keys::PLATEN_RESULTS_SHOW))
			.accessible_name(t(keys::PLATEN_RESULTS_SHOW_A11Y).arg("name", &name).ui())
			.on_press(Msg::OpenPath(item.folder())),
	)
	.shrink(0.0);
	row([
		thumb.shrink(0.0),
		column([
			Element::from(Label::new(lintel_i18n::UiText::data(name)).style("code-inline"))
				.min_width(Dim::Px(0.0)),
			row([open, show]).gap(Space::S1),
		])
		.gap(Space::S1)
		.align(Align::Start)
		.min_width(Dim::Px(0.0)),
	])
	.gap(Space::S2)
	.align(Align::Center)
	.shrink(1.0)
	.min_width(Dim::Px(0.0))
}
