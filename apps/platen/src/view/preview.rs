// The preview pane: tool strip, canvas and readout row.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The preview pane (`docs/ui.md`, "The preview pane"), region `preview`: the tool strip (Detect items stays off until
//! WP-PLT-14), Lintel's image viewer as the canvas, and the readout row (`crate::preview::readout`). The tool strip packs its groups into as many rows as the pane's
//! width needs, so a narrow pane keeps every tool; the Zoom group collapses into one dropdown below the Wide layout.

use lintel_core::element::Element;
use lintel_core::geometry::Size;
use lintel_core::layout::{Align, Dim, Padding, Space, column, row, stack};
use lintel_core::reference::{Label, LabelTone};
use lintel_core::region::{Landmark, Region};
use lintel_widgets::button::Button;
use lintel_widgets::dropdown::{Dropdown, DropdownOption};
use lintel_widgets::image_view::{ImageView, Zoom};
use lintel_widgets::segmented::segmented;
use lintel_widgets::separator::Separator;
use lintel_widgets::tooltip::{TooltipContent, tooltip};

use super::options::options;
use super::parts::{Ground, Mark, Surface, ToolButton, panel_ruled};
use crate::app::Platen;
use crate::i18n::{Key, keys, t, ui};
use crate::layout::{Layout, TOOL_STRIP_HEIGHT};
use crate::msg::{Detail, Msg, Pick, View};
use crate::preview::{CanvasMsg, Phase, selections, transform};

/// The pane's horizontal padding, per side.
const PAD: f32 = 8.0;

/// What a hairline between two groups costs: the line and the gaps either side.
const SEPARATOR: f32 = 9.0;

/// The preview pane.
pub fn pane(app: &Platen) -> Element<Msg> {
	// With no scanner to use the panel stands where the glass would be, in either view.
	let body = super::banner::panel(app).unwrap_or_else(|| canvas(app));
	let mut parts = vec![strip(app), body.grow(1.0).min_height(Dim::Px(0.0))];
	parts.extend(super::results::strip(app));
	parts.push(crate::preview::readout::bar(app));
	column(parts)
		.align(Align::Stretch)
		.min_width(Dim::Px(0.0))
		.grow(1.0)
		.region(
			Region::new("preview", ui(keys::PLATEN_APP_REGION_PREVIEW)).landmark(Landmark::Main),
		)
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
			items: vec![detect_button(app)],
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
	let pv = &app.preview;
	let busy = pv.busy() || app.job.busy();
	let has_active = pv.selections().active().is_some();
	// Why a selection tool is off, if it is: the preview is running, or there is nothing to act on.
	let needs_selection = if busy {
		Some(keys::PLATEN_PREVIEW_TOOL_PREVIEWING)
	} else if !has_active {
		Some(keys::PLATEN_PREVIEW_TOOL_NO_SELECTION)
	} else {
		None
	};
	let needs_any = if busy {
		Some(keys::PLATEN_PREVIEW_TOOL_PREVIEWING)
	} else if pv.selections().is_empty() {
		Some(keys::PLATEN_PREVIEW_TOOL_NO_SELECTION)
	} else {
		None
	};
	let add_reason = if busy {
		Some(keys::PLATEN_PREVIEW_TOOL_PREVIEWING)
	} else if !pv.selections().has_room() {
		Some(keys::PLATEN_PREVIEW_TOOL_LIMIT)
	} else {
		None
	};
	let pane = Msg::Canvas;
	groups.push(Group {
		width: 124.0,
		items: vec![
			tool(
				Mark::Plus,
				keys::PLATEN_PREVIEW_TOOL_ADD,
				pane(CanvasMsg::Add),
				add_reason,
			),
			tool(
				Mark::Duplicate,
				keys::PLATEN_PREVIEW_TOOL_DUPLICATE,
				pane(CanvasMsg::Duplicate),
				needs_selection.or(add_reason.filter(|_| has_active)),
			),
			tool(
				Mark::Cross,
				keys::PLATEN_PREVIEW_TOOL_REMOVE,
				pane(CanvasMsg::Remove),
				needs_selection,
			),
			tool(
				Mark::CrossAll,
				keys::PLATEN_PREVIEW_TOOL_REMOVE_ALL,
				pane(CanvasMsg::RemoveAll),
				needs_any,
			),
		],
	});
	groups.push(Group {
		width: 60.0,
		items: vec![
			tool(
				Mark::Glyph(ui(keys::PLATEN_PREVIEW_TOOL_ROTATE_LEFT_GLYPH)),
				keys::PLATEN_PREVIEW_TOOL_ROTATE_LEFT,
				pane(CanvasMsg::Turn(false)),
				needs_selection,
			),
			tool(
				Mark::Glyph(ui(keys::PLATEN_PREVIEW_TOOL_ROTATE_RIGHT_GLYPH)),
				keys::PLATEN_PREVIEW_TOOL_ROTATE_RIGHT,
				pane(CanvasMsg::Turn(true)),
				needs_selection,
			),
		],
	});
	let level = zoom_level(app);
	let zoom_reason = (!has_active).then_some(keys::PLATEN_PREVIEW_TOOL_NO_SELECTION);
	if app.layout() == Layout::Wide {
		groups.push(Group {
			width: 176.0,
			items: vec![
				tool(
					Mark::Minus,
					keys::PLATEN_PREVIEW_TOOL_ZOOM_OUT,
					pane(CanvasMsg::ZoomOut),
					None,
				),
				level,
				tool(
					Mark::Plus,
					keys::PLATEN_PREVIEW_TOOL_ZOOM_IN,
					pane(CanvasMsg::ZoomIn),
					None,
				),
				tool(
					Mark::Frame,
					keys::PLATEN_PREVIEW_TOOL_ZOOM_SELECTION,
					pane(CanvasMsg::ZoomSelection),
					zoom_reason,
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

/// Detect items: on with a finished preview, off with the reason when it is not.
fn detect_button(app: &Platen) -> Element<Msg> {
	let reason = if app.preview.busy() || app.job.busy() {
		Some(keys::PLATEN_PREVIEW_TOOL_PREVIEWING)
	} else if app.preview.detect_state().running() {
		Some(keys::PLATEN_PREVIEW_TOOL_DETECTING)
	} else if !app.can_detect() {
		Some(keys::PLATEN_PREVIEW_TOOL_DETECT_REASON)
	} else {
		None
	};
	let mut content = TooltipContent::new(ui(keys::PLATEN_PREVIEW_TOOL_DETECT)).shortcut(
		lintel_i18n::UiText::data(lintel_widgets::shortcuts::Shortcut::ctrl('d').label()),
	);
	if let Some(reason) = reason {
		content = content.reason(ui(reason));
	}
	tooltip(
		Element::from(
			Button::new(ui(keys::PLATEN_PREVIEW_TOOL_DETECT))
				.on_press(Msg::Detect(crate::preview::detect::DetectMsg::Run)),
		)
		.disabled(reason.is_some()),
		content,
	)
}

/// The zoom level dropdown: Fit, Fill and the fixed levels; a level reached by the wheel shows as its percent.
fn zoom_level(app: &Platen) -> Element<Msg> {
	let view = app.preview.view();
	let shown = transform::pick_for(view.zoom);
	let mut level = Dropdown::new(
		ui(keys::PLATEN_PREVIEW_TOOL_ZOOM_LEVEL),
		options(app, Pick::Zoom)
			.into_iter()
			.map(DropdownOption::new),
	)
	.selected(shown)
	.open(app.open_pick == Some(Pick::Zoom))
	.on_open_change(|open| Msg::Open(Pick::Zoom, open))
	.on_select(|index| Msg::Pick(Pick::Zoom, index));
	if let (None, Zoom::Scale(scale)) = (shown, view.zoom) {
		level = level.placeholder(
			t(keys::PLATEN_PREVIEW_ZOOM_CUSTOM)
				.arg("percent", transform::percent(scale))
				.ui(),
		);
	}
	Element::from(level).width(Dim::Px(76.0))
}

/// The pane's width, from the window's and the layout.
pub(crate) fn pane_width(app: &Platen) -> f32 {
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
	if app.view == View::Items {
		return crate::preview::adjusted::items(app).unwrap_or_else(|| items_stub(app));
	}
	let pv = &app.preview;
	let (width, height) = app.glass_mm();
	let area = app.form.glass();
	let step = area.step.filter(|step| *step > 0.0).unwrap_or(0.1);
	let previewing = pv.busy();
	let mut viewer = ImageView::new(
		ui(keys::PLATEN_PREVIEW_CANVAS_NAME),
		Size::new(width, height),
	)
	.marquee_label(ui(keys::PLATEN_PREVIEW_SELECTIONS_NAME))
	.picture_label(ui(keys::PLATEN_PREVIEW_PICTURE_NAME))
	.pixels_per_unit(pv.pixels_per_mm())
	.view(pv.view())
	.on_view(|view| Msg::Canvas(CanvasMsg::View(view)))
	.on_marquee(|event| Msg::Canvas(CanvasMsg::Marquee(event)))
	.on_pointer(|point| Msg::Canvas(CanvasMsg::Pointer(point)))
	.rules(selections::rules(
		&area,
		app.detail == Detail::Advanced,
		app.form.lock,
	))
	.nudge_steps(1.0, 10.0, step)
	.dim_outside(Some(0.35))
	.show_marquees(!previewing)
	.marquees(app.marquees())
	.overlays(crate::preview::adjusted::overlays(app))
	.active(
		pv.selections()
			.active_id()
			.map(lintel_widgets::marquee::MarqueeId),
	)
	.scan_line(pv.phase() == Phase::Previewing);
	match pv
		.picture()
		.and_then(|picture| Some((picture, picture.image()?)))
	{
		Some((picture, image)) => {
			viewer = viewer
				.picture(
					image.clone(),
					lintel_core::geometry::Rect::new(0.0, 0.0, width, height),
				)
				.rows_ready(previewing.then_some(picture.ready()));
		}
		None if previewing => {}
		None => {
			let text = if pv.phase() == Phase::Failed {
				keys::PLATEN_PREVIEW_CANVAS_FAILED
			} else {
				keys::PLATEN_PREVIEW_CANVAS_EMPTY
			};
			viewer = viewer.empty_text(ui(text));
		}
	}
	viewer.into()
}

/// The Items view's place until WP-PLT-8: the empty-state text on the ground.
fn items_stub(app: &Platen) -> Element<Msg> {
	let (width, height) = app.glass_mm();
	let message =
		Element::from(Label::new(ui(keys::PLATEN_PREVIEW_ITEMS_EMPTY)).tone(LabelTone::Secondary))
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
