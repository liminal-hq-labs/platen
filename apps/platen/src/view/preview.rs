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
use lintel_core::region::{Landmark, Region};
use lintel_i18n::UiText;
use lintel_widgets::button::{Button, ButtonVariant};
use lintel_widgets::dropdown::{Dropdown, DropdownOption};
use lintel_widgets::image_view::{ImageView, Zoom};
use lintel_widgets::marquee::{ChipPlacement, ChipStyle};
use lintel_widgets::ribbon::RibbonIcon;
use lintel_widgets::segmented::segmented;
use lintel_widgets::separator::Separator;
use lintel_widgets::tooltip::{TooltipContent, tooltip};

use super::options::options;
use super::panel;
use super::parts::{Ground, Mark, Surface, ToolButton, panel_ruled};
use crate::app::Platen;
use crate::i18n::{Key, keys, t, ui};
use crate::layout::TOOL_STRIP_HEIGHT;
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
	parts.extend(super::pages::strip(app));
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

/// One control of the tool strip, the width it takes (estimated, at the text scale 1) and when it goes into the overflow
/// list: `rank` 0 never does; a higher rank goes later, so rank 1 is the first to go when the strip runs out of room.
struct Item {
	width: f32,
	rank: u8,
	element: Element<Msg>,
}

impl Item {
	fn new(width: f32, rank: u8, element: Element<Msg>) -> Item {
		Item {
			width,
			rank,
			element,
		}
	}
}

/// A group of the tool strip: controls that belong together, with a hairline between groups.
type Group = Vec<Item>;

/// What the "⋯" button and its hairline cost.
const OVERFLOW_WIDTH: f32 = 36.0 + SEPARATOR;

/// A tool button's width with its gap, estimated.
const TOOL_WIDTH: f32 = 31.0;

/// A tool button with its tooltip: the action's name, and why it is disabled when it is.
fn tool(mark: Mark, name: Key, message: Msg, reason: Option<Key>) -> Element<Msg> {
	let mut content = TooltipContent::new(ui(name));
	if let Some(reason) = reason {
		content = content.reason(ui(reason));
	}
	let button: Element<Msg> = ToolButton::new(mark, ui(name), message).into();
	tooltip(button.disabled(reason.is_some()), content)
}

/// The tool strip's groups, each control with its width and when it makes way for the "⋯" list (`Item::rank`): Sensitivity
/// first, then the zoom controls, then Rotate, then Duplicate and Remove all (PLT-420).
fn groups(app: &Platen) -> Vec<Group> {
	let advanced = app.detail == Detail::Advanced;
	let mut groups: Vec<Group> = vec![
		vec![Item::new(
			124.0,
			0,
			segmented(
				ui(keys::PLATEN_PREVIEW_VIEW_LABEL),
				[
					ui(keys::PLATEN_PREVIEW_VIEW_GLASS),
					ui(keys::PLATEN_PREVIEW_VIEW_ITEMS),
				],
				usize::from(app.view == View::Items),
				|index| Msg::View(if index == 0 { View::Glass } else { View::Items }),
			),
		)],
		vec![Item::new(112.0, 0, detect_button(app))],
	];
	if advanced {
		groups.push(vec![Item::new(
			172.0,
			1,
			Element::from(
				Dropdown::new(
					ui(keys::PLATEN_PREVIEW_TOOL_SENSITIVITY),
					options(app, Pick::Sensitivity)
						.into_iter()
						.map(DropdownOption::new),
				)
				// The closed value says what it is a value of ("Sensitivity: Normal"); Lintel's dropdown shows the
				// chosen option's own text, so the closed label is the placeholder (`docs/lintel-gaps.md`).
				.selected(None)
				.placeholder(
					t(keys::PLATEN_PREVIEW_TOOL_SENSITIVITY_VALUE)
						.arg(
							"level",
							options(app, Pick::Sensitivity)
								.get(app.pick(Pick::Sensitivity))
								.map(UiText::resolve)
								.unwrap_or_default(),
						)
						.ui(),
				)
				.open(app.open_pick == Some(Pick::Sensitivity))
				.on_open_change(|open| Msg::Open(Pick::Sensitivity, open))
				.on_select(|index| Msg::Pick(Pick::Sensitivity, index)),
			)
			.width(Dim::Px(170.0 * app.text_scale())),
		)]);
	}
	let pv = &app.preview;
	let busy = pv.busy() || app.job.busy();
	let has_active = pv.selections().active().is_some();
	// A feeder takes whole sheets: it has no items to make (S2).
	let feeder = app
		.form
		.feeder()
		.then_some(keys::PLATEN_PREVIEW_TOOL_FEEDER);
	// Why an item tool is off, if it is: the preview is running, or there is nothing to act on.
	let needs_selection = if feeder.is_some() {
		feeder
	} else if busy {
		Some(keys::PLATEN_PREVIEW_TOOL_PREVIEWING)
	} else if !has_active {
		Some(keys::PLATEN_PREVIEW_TOOL_NO_SELECTION)
	} else {
		None
	};
	let needs_any = if feeder.is_some() {
		feeder
	} else if busy {
		Some(keys::PLATEN_PREVIEW_TOOL_PREVIEWING)
	} else if pv.selections().is_empty() {
		Some(keys::PLATEN_PREVIEW_TOOL_NO_SELECTION)
	} else {
		None
	};
	let add_reason = if feeder.is_some() {
		feeder
	} else if busy {
		Some(keys::PLATEN_PREVIEW_TOOL_PREVIEWING)
	} else if !pv.selections().has_room() {
		Some(keys::PLATEN_PREVIEW_TOOL_LIMIT)
	} else {
		None
	};
	let pane = Msg::Canvas;
	let icon = |rank, mark, name, message, reason| {
		Item::new(TOOL_WIDTH, rank, tool(mark, name, message, reason))
	};
	groups.push(vec![
		icon(
			0,
			Mark::Plus,
			keys::PLATEN_PREVIEW_TOOL_ADD,
			pane(CanvasMsg::Add),
			add_reason,
		),
		icon(
			4,
			Mark::Duplicate,
			keys::PLATEN_PREVIEW_TOOL_DUPLICATE,
			pane(CanvasMsg::Duplicate),
			needs_selection.or(add_reason.filter(|_| has_active)),
		),
		icon(
			0,
			Mark::Icon(RibbonIcon::Remove),
			keys::PLATEN_PREVIEW_TOOL_REMOVE,
			pane(CanvasMsg::Remove),
			needs_selection,
		),
		icon(
			4,
			Mark::IconAll(RibbonIcon::Remove),
			keys::PLATEN_PREVIEW_TOOL_REMOVE_ALL,
			pane(CanvasMsg::RemoveAll),
			needs_any,
		),
	]);
	groups.push(vec![
		icon(
			3,
			Mark::Icon(RibbonIcon::RotateLeft),
			keys::PLATEN_PREVIEW_TOOL_ROTATE_LEFT,
			pane(CanvasMsg::Turn(false)),
			needs_selection,
		),
		icon(
			3,
			Mark::Icon(RibbonIcon::RotateRight),
			keys::PLATEN_PREVIEW_TOOL_ROTATE_RIGHT,
			pane(CanvasMsg::Turn(true)),
			needs_selection,
		),
	]);
	let zoom_reason = (!has_active).then_some(keys::PLATEN_PREVIEW_TOOL_NO_SELECTION);
	groups.push(vec![
		icon(
			2,
			Mark::Icon(RibbonIcon::ZoomOut),
			keys::PLATEN_PREVIEW_TOOL_ZOOM_OUT,
			pane(CanvasMsg::ZoomOut),
			None,
		),
		Item::new(80.0, 2, zoom_level(app)),
		icon(
			2,
			Mark::Icon(RibbonIcon::ZoomIn),
			keys::PLATEN_PREVIEW_TOOL_ZOOM_IN,
			pane(CanvasMsg::ZoomIn),
			None,
		),
		icon(
			2,
			Mark::Icon(RibbonIcon::ZoomSelection),
			keys::PLATEN_PREVIEW_TOOL_ZOOM_SELECTION,
			pane(CanvasMsg::ZoomSelection),
			zoom_reason,
		),
	]);
	groups
}

/// Detect items: on with a finished preview, off with the reason when it is not.
fn detect_button(app: &Platen) -> Element<Msg> {
	let reason = if app.form.feeder() {
		Some(keys::PLATEN_PREVIEW_TOOL_FEEDER)
	} else if app.preview.busy() || app.job.busy() {
		Some(keys::PLATEN_PREVIEW_TOOL_PREVIEWING)
	} else if app.preview.detect_state().running() {
		Some(keys::PLATEN_PREVIEW_TOOL_DETECTING)
	} else if !app.can_detect() {
		Some(keys::PLATEN_PREVIEW_TOOL_DETECT_REASON)
	} else {
		None
	};
	let mut content = TooltipContent::new(ui(keys::PLATEN_PREVIEW_TOOL_DETECT)).shortcut(
		lintel_i18n::UiText::data_ltr(lintel_widgets::shortcuts::Shortcut::ctrl('d').label()),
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
	Element::from(level).width(Dim::Px(76.0 * app.text_scale()))
}

/// The pane's width, from the window's and the layout.
pub(crate) fn pane_width(app: &Platen) -> f32 {
	match app.column_px() {
		Some(column) => app.width - column,
		None => app.width,
	}
}

/// The width a list of groups takes at the text scale: the controls, a hairline between groups.
fn span(groups: &[Group], scale: f32) -> f32 {
	let shown: Vec<f32> = groups
		.iter()
		.map(|group| group.iter().map(|item| item.width).sum::<f32>())
		.filter(|width| *width > 0.0)
		.collect();
	let rules = shown.len().saturating_sub(1) as f32;
	(shown.iter().sum::<f32>() + rules * SEPARATOR) * scale
}

/// Splits the groups into what stays on the strip and what goes into the overflow list. Controls leave by rank (the lowest
/// rank above 0 first) until the strip, with its "⋯" button, fits on one row (PLT-420).
fn shed(mut groups: Vec<Group>, room: f32, scale: f32) -> (Vec<Group>, Vec<Group>) {
	let mut gone: Vec<Group> = groups.iter().map(|_| Vec::new()).collect();
	let mut any = false;
	for rank in 1..=4 {
		let needed = span(&groups, scale) + if any { OVERFLOW_WIDTH * scale } else { 0.0 };
		if needed <= room {
			break;
		}
		for (group, away) in groups.iter_mut().zip(gone.iter_mut()) {
			let (out, keep): (Vec<Item>, Vec<Item>) = std::mem::take(group)
				.into_iter()
				.partition(|item| item.rank == rank);
			any |= !out.is_empty();
			*group = keep;
			away.extend(out);
		}
	}
	(groups, gone)
}

/// Packs groups into rows no wider than `room`, a hairline between neighbours, one 36 px row each.
fn pack(groups: Vec<Group>, room: f32, scale: f32, height: f32) -> Vec<Element<Msg>> {
	let mut rows: Vec<Vec<Element<Msg>>> = vec![Vec::new()];
	let mut used = 0.0_f32;
	for group in groups.into_iter().filter(|group| !group.is_empty()) {
		let width: f32 = group.iter().map(|item| item.width).sum::<f32>() * scale;
		let first = rows.last().is_some_and(Vec::is_empty);
		if !first && used + SEPARATOR + width > room {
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
			row(group.into_iter().map(|item| item.element))
				.gap(Space::S1)
				.align(Align::Center)
				.shrink(0.0),
		);
		used += SEPARATOR + width;
	}
	rows.into_iter()
		.filter(|items| !items.is_empty())
		.map(|items| {
			row(items)
				.gap(Space::S2)
				.align(Align::Center)
				.height(Dim::Px(height))
		})
		.collect()
}

/// The tool strip, on one row. Controls that do not fit go into a list the "⋯" button opens under the strip (the same
/// controls, so the same messages, tooltips and accessible names), in as many rows as the pane's width asks for.
fn strip(app: &Platen) -> Element<Msg> {
	let room = pane_width(app) - PAD * 2.0 - 16.0;
	let scale = app.text_scale();
	let height = TOOL_STRIP_HEIGHT * scale;
	let (mut shown, gone) = shed(groups(app), room, scale);
	let overflow = gone.iter().any(|group| !group.is_empty());
	let open = overflow && app.strip_open;
	let more = tooltip(
		Element::from(
			Button::new(ui(keys::PLATEN_PREVIEW_TOOL_MORE))
				.icon_only(RibbonIcon::More)
				.toggled(Some(open))
				.on_press(Msg::StripMore(!open)),
		)
		.shrink(0.0),
		TooltipContent::new(ui(keys::PLATEN_PREVIEW_TOOL_MORE)),
	);
	if overflow {
		shown.push(vec![Item::new(36.0, 0, more)]);
	}
	let mut lines = pack(shown, room, scale, height);
	if open {
		lines.push(
			Element::from(Separator::horizontal())
				.height(Dim::Px(1.0))
				.shrink(0.0),
		);
		lines.extend(pack(gone, room, scale, height));
	}
	panel_ruled(
		Surface::Panel,
		false,
		column(lines)
			.padding(Padding::symmetric(Space::S2, Space::None))
			.align(Align::Stretch),
	)
	.shrink(0.0)
}

/// The canvas: the glass, or for a feeder its pages, or the panel for a preview that failed.
fn canvas(app: &Platen) -> Element<Msg> {
	if app.view == View::Items {
		return crate::preview::items::view(app);
	}
	if app.form.feeder() {
		return feeder_pane(app);
	}
	let pv = &app.preview;
	if pv.phase() == Phase::Failed {
		return failed_panel(app);
	}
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
	// The chip is dark with light text in every theme, lifted above a small selection, and a left-out selection's outline
	// is muted (G-PLT-31a, PLT-395).
	.chip_style(ChipStyle::Dark)
	.chip_placement(ChipPlacement::OutsideWhenSmall)
	.muted_unticked(true)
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
		None => viewer = viewer.empty_text(ui(keys::PLATEN_PREVIEW_CANVAS_EMPTY)),
	}
	viewer.into()
}

/// A preview that failed: the panel with the reason in plain words, Try again and Details (P24).
fn failed_panel(app: &Platen) -> Element<Msg> {
	let pv = &app.preview;
	let mut lines = vec![panel::line(ui(pv
		.reason()
		.unwrap_or(keys::PLATEN_PREVIEW_FAILED_OTHER)))];
	if pv.details_open()
		&& let Some(error) = pv.error()
	{
		lines.push(panel::line(
			t(keys::PLATEN_PREVIEW_FAILED_TECHNICAL)
				.arg("error", error)
				.ui(),
		));
	}
	let details = if pv.details_open() {
		keys::PLATEN_PREVIEW_FAILED_HIDE
	} else {
		keys::PLATEN_PREVIEW_FAILED_DETAILS
	};
	let buttons = vec![
		Element::from(
			Button::new(ui(keys::PLATEN_STATE_ACTION_TRY_AGAIN))
				.variant(ButtonVariant::Primary)
				.on_press(Msg::Preview),
		),
		Element::from(Button::new(ui(details)).on_press(Msg::Canvas(CanvasMsg::Details))),
	];
	let (width, height) = app.glass_mm();
	panel::on_glass(
		ui(keys::PLATEN_PREVIEW_CANVAS_NAME),
		width / height,
		panel::content(ui(keys::PLATEN_PREVIEW_FAILED_TITLE), lines, buttons),
	)
}

/// A feeder has no glass, so no outline: before a scan the instruction, centred; once pages exist the highlighted page
/// large in the pane, the strip under it (P26).
fn feeder_pane(app: &Platen) -> Element<Msg> {
	let name = ui(keys::PLATEN_PREVIEW_CANVAS_NAME);
	let page = app.job.feeder.as_ref().and_then(|feeder| {
		let chosen = feeder.selected.iter().next();
		feeder
			.pages
			.iter()
			.find(|page| Some(lintel_widgets::tile_grid::ItemId::from(page.id.0)) == chosen)
			.or_else(|| feeder.pages.last())
			.and_then(|page| page.image())
	});
	match page {
		Some(image) => stack([
			Element::from(Ground::new(name, 1.0).bare()),
			column([Element::from(
				lintel_widgets::picture::Picture::new(image.clone())
					.label(ui(keys::PLATEN_PREVIEW_PICTURE_NAME)),
			)
			.grow(1.0)
			.min_height(Dim::Px(0.0))])
			.align(Align::Stretch)
			.padding(Padding::all(Space::S4)),
		]),
		None => panel::bare(
			name,
			panel::content(
				ui(keys::PLATEN_PREVIEW_CANVAS_EMPTY_FEEDER),
				Vec::new(),
				Vec::new(),
			),
		),
	}
}
