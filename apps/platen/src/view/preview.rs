// The preview pane: tool strip, canvas and readout row.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The preview pane (`docs/ui.md`, "The preview pane"), region `preview`, in its Idle state: the tool strip with
//! Detect items and the selection tools disabled for want of a preview or a selection, the empty glass with its
//! empty-state text, and the readout of the whole glass. The tool strip packs its groups into as many rows as the pane's
//! width needs, so a narrow pane keeps every tool; the Zoom group collapses into one dropdown below the Wide layout.

use lintel_core::element::Element;
use lintel_core::layout::{Align, Dim, Padding, Space, column, row, stack};
use lintel_core::reference::{Label, LabelTone};
use lintel_core::region::{Landmark, Region};
use lintel_i18n::UiText;
use lintel_widgets::button::Button;
use lintel_widgets::dropdown::{Dropdown, DropdownOption};
use lintel_widgets::segmented::segmented;
use lintel_widgets::separator::Separator;
use lintel_widgets::tooltip::{TooltipContent, tooltip};

use super::parts::{Ground, Mark, Surface, ToolButton, panel_ruled};
use super::{dropdown, options::options};
use crate::app::Platen;
use crate::i18n::{Key, keys, t, ui};
use crate::layout::{Layout, READOUT_HEIGHT, TOOL_STRIP_HEIGHT};
use crate::msg::{Detail, Msg, Pick, View};

/// The pane's horizontal padding, per side.
const PAD: f32 = 8.0;

/// What a hairline between two groups costs: the line and the gaps either side.
const SEPARATOR: f32 = 9.0;

/// The preview pane.
pub fn pane(app: &Platen) -> Element<Msg> {
	column([
		strip(app),
		canvas(app).grow(1.0).min_height(Dim::Px(0.0)),
		readout(app),
	])
	.align(Align::Stretch)
	.min_width(Dim::Px(0.0))
	.grow(1.0)
	.region(Region::new("preview", ui(keys::PLATEN_APP_REGION_PREVIEW)).landmark(Landmark::Main))
}

/// One group of the tool strip and the width it takes, estimated so the groups can be packed into rows.
struct Group {
	width: f32,
	items: Vec<Element<Msg>>,
}

/// A tool button with its tooltip: the action's name, and why it is disabled when it is.
fn tool(mark: Mark, name: Key, message: Msg, reason: Option<Key>) -> Element<Msg> {
	let mut content = TooltipContent::new(ui(name));
	if let Some(reason) = reason {
		content = content.reason(ui(reason));
	}
	let button: Element<Msg> = ToolButton::new(mark, ui(name), message).into();
	tooltip(button.disabled(reason.is_some()), content)
}

fn groups(app: &Platen) -> Vec<Group> {
	let advanced = app.detail == Detail::Advanced;
	let mut groups = vec![
		Group {
			width: 124.0,
			items: vec![segmented(
				ui(keys::PLATEN_PREVIEW_VIEW_LABEL),
				[
					ui(keys::PLATEN_PREVIEW_VIEW_GLASS),
					ui(keys::PLATEN_PREVIEW_VIEW_ITEMS),
				],
				usize::from(app.view == View::Items),
				|index| Msg::View(if index == 0 { View::Glass } else { View::Items }),
			)],
		},
		Group {
			width: 112.0,
			items: vec![tooltip(
				Element::from(
					Button::new(ui(keys::PLATEN_PREVIEW_TOOL_DETECT)).on_press(Msg::Noop),
				)
				.disabled(true),
				TooltipContent::new(ui(keys::PLATEN_PREVIEW_TOOL_DETECT))
					.reason(ui(keys::PLATEN_PREVIEW_TOOL_DETECT_REASON)),
			)],
		},
	];
	if advanced {
		groups.push(Group {
			width: 86.0,
			items: vec![
				Element::from(
					Dropdown::new(
						ui(keys::PLATEN_PREVIEW_TOOL_SENSITIVITY),
						options(app, Pick::Sensitivity)
							.into_iter()
							.map(DropdownOption::new),
					)
					.selected(Some(app.pick(Pick::Sensitivity)))
					.open(app.open_pick == Some(Pick::Sensitivity))
					.on_open_change(|open| Msg::Open(Pick::Sensitivity, open))
					.on_select(|index| Msg::Pick(Pick::Sensitivity, index)),
				)
				.width(Dim::Px(84.0)),
			],
		});
	}
	let none = Some(keys::PLATEN_PREVIEW_TOOL_NO_SELECTION);
	groups.push(Group {
		width: 124.0,
		items: vec![
			tool(Mark::Plus, keys::PLATEN_PREVIEW_TOOL_ADD, Msg::Noop, None),
			tool(
				Mark::Duplicate,
				keys::PLATEN_PREVIEW_TOOL_DUPLICATE,
				Msg::Noop,
				none,
			),
			tool(
				Mark::Cross,
				keys::PLATEN_PREVIEW_TOOL_REMOVE,
				Msg::Noop,
				none,
			),
			tool(
				Mark::CrossAll,
				keys::PLATEN_PREVIEW_TOOL_REMOVE_ALL,
				Msg::Noop,
				none,
			),
		],
	});
	groups.push(Group {
		width: 60.0,
		items: vec![
			tool(
				Mark::Glyph(ui(keys::PLATEN_PREVIEW_TOOL_ROTATE_LEFT_GLYPH)),
				keys::PLATEN_PREVIEW_TOOL_ROTATE_LEFT,
				Msg::Noop,
				None,
			),
			tool(
				Mark::Glyph(ui(keys::PLATEN_PREVIEW_TOOL_ROTATE_RIGHT_GLYPH)),
				keys::PLATEN_PREVIEW_TOOL_ROTATE_RIGHT,
				Msg::Noop,
				None,
			),
		],
	});
	let level = Element::from(
		Dropdown::new(
			ui(keys::PLATEN_PREVIEW_TOOL_ZOOM_LEVEL),
			options(app, Pick::Zoom)
				.into_iter()
				.map(DropdownOption::new),
		)
		.selected(Some(app.pick(Pick::Zoom)))
		.open(app.open_pick == Some(Pick::Zoom))
		.on_open_change(|open| Msg::Open(Pick::Zoom, open))
		.on_select(|index| Msg::Pick(Pick::Zoom, index)),
	)
	.width(Dim::Px(76.0));
	if app.layout() == Layout::Wide {
		groups.push(Group {
			width: 176.0,
			items: vec![
				tool(
					Mark::Minus,
					keys::PLATEN_PREVIEW_TOOL_ZOOM_OUT,
					Msg::Noop,
					None,
				),
				level,
				tool(
					Mark::Plus,
					keys::PLATEN_PREVIEW_TOOL_ZOOM_IN,
					Msg::Noop,
					None,
				),
				tool(
					Mark::Frame,
					keys::PLATEN_PREVIEW_TOOL_ZOOM_SELECTION,
					Msg::Noop,
					none,
				),
			],
		});
	} else {
		groups.push(Group {
			width: 88.0,
			items: vec![level],
		});
	}
	groups
}

/// The pane's width, from the window's and the layout.
fn pane_width(app: &Platen) -> f32 {
	match app.layout().column_width() {
		Some(column) => app.width - column,
		None => app.width,
	}
}

/// The tool strip: the groups, in as many 36 px rows as the pane's width asks for.
fn strip(app: &Platen) -> Element<Msg> {
	let room = pane_width(app) - PAD * 2.0 - 16.0;
	let mut rows: Vec<Vec<Element<Msg>>> = vec![Vec::new()];
	let mut used = 0.0_f32;
	for group in groups(app) {
		let first = rows.last().is_some_and(Vec::is_empty);
		if !first && used + SEPARATOR + group.width > room {
			rows.push(Vec::new());
			used = 0.0;
		}
		let current = rows.last_mut().expect("a row");
		if !current.is_empty() {
			current.push(
				Element::from(Separator::vertical())
					.height(Dim::Px(20.0))
					.shrink(0.0),
			);
		}
		current.push(
			row(group.items)
				.gap(Space::S1)
				.align(Align::Center)
				.shrink(0.0),
		);
		used += SEPARATOR + group.width;
	}
	let lines: Vec<Element<Msg>> = rows
		.into_iter()
		.map(|items| {
			row(items)
				.gap(Space::S2)
				.align(Align::Center)
				.height(Dim::Px(TOOL_STRIP_HEIGHT))
		})
		.collect();
	panel_ruled(
		Surface::Panel,
		false,
		column(lines)
			.padding(Padding::symmetric(Space::S2, Space::None))
			.align(Align::Stretch),
	)
	.shrink(0.0)
}

/// The canvas: the ground with the empty-state text centred on it.
fn canvas(app: &Platen) -> Element<Msg> {
	let (width, height) = app.fixture.glass_mm;
	let text = match app.view {
		View::Glass => ui(keys::PLATEN_PREVIEW_CANVAS_EMPTY),
		View::Items => ui(keys::PLATEN_PREVIEW_ITEMS_EMPTY),
	};
	let message = Element::from(Label::new(text).tone(LabelTone::Secondary))
		.max_width(Dim::Px(280.0))
		.shrink(1.0);
	stack([
		Element::from(Ground::new(
			ui(keys::PLATEN_PREVIEW_CANVAS_NAME),
			width / height,
		)),
		column([message])
			.align(Align::Center)
			.justify(lintel_core::layout::Justify::Center)
			.padding(Padding::all(Space::S6)),
	])
}

/// A length in millimetres shown in the chosen unit: millimetres and inches to one decimal, pixels whole.
fn length(app: &Platen, mm: f64) -> String {
	match app.pick(Pick::Units) {
		1 => format!("{:.1}", mm / 25.4),
		2 => app.fixture.glass_px(app.dpi()).0.to_string(),
		_ => format!("{mm:.1}"),
	}
}

/// The readout row: what the whole glass is, in the chosen unit and in pixels, with the units dropdown at the end.
fn readout(app: &Platen) -> Element<Msg> {
	let unit: UiText = options(app, Pick::Units)[app.pick(Pick::Units)].clone();
	let (mm_w, mm_h) = app.fixture.glass_mm;
	let (px_w, px_h) = app.fixture.glass_px(app.dpi());
	let size = if app.pick(Pick::Units) == 2 {
		format!("{px_w} × {px_h} {}", unit.resolve())
	} else {
		t(keys::PLATEN_PREVIEW_READOUT_SIZE)
			.arg("width", length(app, mm_w))
			.arg("height", length(app, mm_h))
			.arg("unit", unit.resolve())
			.resolve()
	};
	let mut parts: Vec<Element<Msg>> = vec![
		Label::new(ui(keys::PLATEN_PREVIEW_READOUT_WHOLE))
			.style("ui-sm")
			.into(),
		Label::new(UiText::data(size)).style("code-inline").into(),
	];
	// The readout drops the pixel size in the Medium layout, where the pane is narrow.
	if app.layout() != Layout::Medium && app.pick(Pick::Units) != 2 {
		parts.push(
			Label::new(
				t(keys::PLATEN_PREVIEW_READOUT_PIXELS)
					.arg("width", px_w)
					.arg("height", px_h)
					.ui(),
			)
			.style("code-inline")
			.tone(LabelTone::Muted)
			.into(),
		);
	}
	let units = dropdown(app, Pick::Units, keys::PLATEN_AREA_UNIT_LABEL).width(Dim::Px(76.0));
	let line = row([
		row(parts)
			.gap(Space::S4)
			.align(Align::Center)
			.grow(1.0)
			.min_width(Dim::Px(0.0)),
		units.shrink(0.0),
	])
	.gap(Space::S3)
	.align(Align::Center)
	.padding(Padding::symmetric(Space::S3, Space::None))
	.height(Dim::Px(READOUT_HEIGHT + 8.0));
	panel_ruled(Surface::Panel, true, line).shrink(0.0)
}
