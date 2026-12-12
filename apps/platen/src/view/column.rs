// The settings column: the fixed header, the scrolling body of sections and, side by side, the action footer.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The settings column (`docs/ui.md`, "The settings column"). Every control of Advanced is drawn; Basic hides the ones the
//! tables mark **A**. A control that depends on another (orientation on a paper size, most of Area on the feeder) follows
//! the model, so the static shell already behaves the way the generated column will.

use lintel_core::element::Element;
use lintel_core::layout::{Align, Dim, Space, column, row};
use lintel_core::reference::Label;
use lintel_core::region::{Landmark, Region};
use lintel_i18n::UiText;
use lintel_widgets::button::{Button, ButtonVariant};
use lintel_widgets::checkbox::Checkbox;
use lintel_widgets::scroll::scroll_view;
use lintel_widgets::segmented::segmented;
use lintel_widgets::switch::Switch;
use lintel_widgets::text_field::TextField;

use super::parts::{Dot, SectionHeader, Surface, panel, panel_edged};
use super::{INSET, caption, dropdown, field, footer, hint};
use crate::app::{Platen, format};
use crate::i18n::{keys, t, ui};
use crate::msg::{Detail, Kind, Msg, Pick, Section};

/// The settings column: header, body and, when `with_footer`, the action footer. Stacked windows pin the footer at the
/// window's bottom instead, so they pass `false`.
pub fn settings(app: &Platen, with_footer: bool) -> Element<Msg> {
	let mut parts = vec![header(app), body(app).grow(1.0).min_height(Dim::Px(0.0))];
	if with_footer {
		parts.push(footer::footer(app));
	}
	let content = column(parts).align(Align::Stretch);
	let surface = if with_footer {
		panel_edged(Surface::Sidebar, content)
	} else {
		panel(Surface::Sidebar, content)
	};
	surface.region(
		Region::new("settings", ui(keys::PLATEN_APP_REGION_SETTINGS))
			.landmark(Landmark::Navigation),
	)
}

/// The fixed header: scanner, preset and detail.
fn header(app: &Platen) -> Element<Msg> {
	let scanner = row([
		Dot::Ready.into(),
		dropdown(app, Pick::Scanner, keys::PLATEN_SCANNER_LABEL)
			.grow(1.0)
			.min_width(Dim::Px(0.0)),
		Element::from(
			Button::new(ui(keys::PLATEN_SCANNER_REFRESH_GLYPH))
				.accessible_name(ui(keys::PLATEN_SCANNER_REFRESH_LABEL))
				.on_press(Msg::Noop),
		)
		.shrink(0.0),
	])
	.gap(Space::S2)
	.align(Align::Center);
	let mut rows = vec![field(keys::PLATEN_SCANNER_LABEL, scanner)];
	// The preset row is Advanced only (Basic from P8), and a short window moves it into the app menu.
	if app.detail == Detail::Advanced && !app.compact() {
		let preset = row([
			dropdown(app, Pick::Preset, keys::PLATEN_SCANNER_PRESET_LABEL)
				.grow(1.0)
				.min_width(Dim::Px(0.0)),
			Element::from(
				Button::new(ui(keys::PLATEN_SCANNER_PRESET_SAVE))
					.accessible_name(ui(keys::PLATEN_SCANNER_PRESET_SAVE_A11Y))
					.on_press(Msg::Noop),
			)
			.shrink(0.0),
		])
		.gap(Space::S2)
		.align(Align::Center);
		rows.push(field(keys::PLATEN_SCANNER_PRESET_LABEL, preset));
	}
	rows.push(field(
		keys::PLATEN_SCANNER_DETAIL_LABEL,
		segmented(
			ui(keys::PLATEN_SCANNER_DETAIL_LABEL),
			[
				ui(keys::PLATEN_SCANNER_DETAIL_BASIC),
				ui(keys::PLATEN_SCANNER_DETAIL_ADVANCED),
			],
			usize::from(app.detail == Detail::Advanced),
			|index| {
				Msg::Detail(if index == 0 {
					Detail::Basic
				} else {
					Detail::Advanced
				})
			},
		),
	));
	column(rows)
		.padding(INSET)
		.gap(Space::S2)
		.align(Align::Stretch)
		.shrink(0.0)
}

/// The scrolling body: the sections in order.
fn body(app: &Platen) -> Element<Msg> {
	let advanced = app.detail == Detail::Advanced;
	let mut sections = vec![
		section(app, Section::Scan, keys::PLATEN_SCAN_SECTION, scan(app)),
		section(app, Section::Area, keys::PLATEN_AREA_SECTION, area(app)),
		section(
			app,
			Section::Adjustments,
			keys::PLATEN_ADJUST_SECTION,
			vec![hint(ui(keys::PLATEN_ADJUST_PENDING))],
		),
	];
	if advanced {
		sections.push(section(
			app,
			Section::Device,
			keys::PLATEN_DEVICE_SECTION,
			vec![hint(ui(keys::PLATEN_DEVICE_EMPTY))],
		));
	}
	sections.push(section(
		app,
		Section::Output,
		keys::PLATEN_OUTPUT_SECTION,
		output(app),
	));
	scroll_view(
		ui(keys::PLATEN_APP_REGION_SETTINGS),
		column(sections)
			.padding(INSET)
			.gap(Space::S2)
			.align(Align::Stretch)
			.max_width(Dim::Percent(100.0))
			.min_width(Dim::Px(0.0)),
	)
	.min_width(Dim::Px(0.0))
}

/// A collapsible section: its heading and, when open, `controls`.
fn section(
	app: &Platen,
	which: Section,
	title: crate::i18n::Key,
	controls: Vec<Element<Msg>>,
) -> Element<Msg> {
	let open = app.is_open(which);
	let mut parts = vec![Element::from(SectionHeader::new(
		ui(title),
		open,
		Msg::Section(which),
	))];
	if open {
		parts.push(
			column(controls)
				.gap(Space::S3)
				.align(Align::Stretch)
				.padding(lintel_core::layout::Padding::symmetric(
					Space::None,
					Space::S1,
				)),
		);
	}
	column(parts).gap(Space::S1).align(Align::Stretch)
}

fn on_off(label: crate::i18n::Key, on: bool, message: fn(bool) -> Msg) -> Element<Msg> {
	Switch::new(ui(label), on).on_change(message).into()
}

/// The Scan section: S1 to S6.
fn scan(app: &Platen) -> Vec<Element<Msg>> {
	let advanced = app.detail == Detail::Advanced;
	let mut rows = vec![field(
		keys::PLATEN_SCAN_KIND_LABEL,
		segmented(
			ui(keys::PLATEN_SCAN_KIND_LABEL),
			[
				ui(keys::PLATEN_SCAN_KIND_PHOTO),
				ui(keys::PLATEN_SCAN_KIND_DOCUMENT),
			],
			usize::from(app.kind == Kind::Document),
			|index| {
				Msg::Kind(if index == 0 {
					Kind::Photo
				} else {
					Kind::Document
				})
			},
		),
	)];
	// S2: shown when the device reports more than one source.
	rows.push(field(
		keys::PLATEN_SCAN_SOURCE_LABEL,
		dropdown(app, Pick::Source, keys::PLATEN_SCAN_SOURCE_LABEL),
	));
	if app.feeder() {
		rows.push(on_off(
			keys::PLATEN_SCAN_DUPLEX_LABEL,
			app.duplex,
			Msg::Duplex,
		));
	}
	rows.push(field(
		keys::PLATEN_SCAN_COLOUR_LABEL,
		segmented(
			ui(keys::PLATEN_SCAN_COLOUR_LABEL),
			[
				ui(keys::PLATEN_SCAN_COLOUR_COLOUR),
				ui(keys::PLATEN_SCAN_COLOUR_GREYSCALE),
				ui(keys::PLATEN_SCAN_COLOUR_BW_SHORT),
			],
			app.colour,
			Msg::Colour,
		),
	));
	if advanced {
		rows.push(field(
			keys::PLATEN_SCAN_DEPTH_LABEL,
			dropdown(app, Pick::Depth, keys::PLATEN_SCAN_DEPTH_LABEL),
		));
	}
	let (width, height) = app.fixture.glass_px(app.dpi());
	rows.push(
		column([
			field(
				keys::PLATEN_SCAN_RESOLUTION_LABEL,
				dropdown(app, Pick::Resolution, keys::PLATEN_SCAN_RESOLUTION_LABEL),
			),
			hint(
				t(keys::PLATEN_SCAN_RESOLUTION_HINT)
					.arg("width", width)
					.arg("height", height)
					.ui(),
			),
		])
		.gap(Space::S1)
		.align(Align::Stretch),
	);
	rows
}

/// A text field standing in for a number field until WP-PLT-4 supplies one.
fn number(name: UiText, value: impl Into<String>, enabled: bool) -> Element<Msg> {
	Element::from(TextField::<Msg>::new(name, value).read_only(true)).disabled(!enabled)
}

/// The Area section: A1 to A6. The feeder shows the paper size and Straighten only.
fn area(app: &Platen) -> Vec<Element<Msg>> {
	let advanced = app.detail == Detail::Advanced;
	let feeder = app.feeder();
	let size_label = if feeder {
		keys::PLATEN_AREA_SIZE_PAPER_LABEL
	} else {
		keys::PLATEN_AREA_SIZE_LABEL
	};
	let mut rows = vec![field(size_label, dropdown(app, Pick::Size, size_label))];
	if !feeder {
		if app.paper_size() {
			rows.push(field(
				keys::PLATEN_AREA_ORIENTATION_LABEL,
				segmented(
					ui(keys::PLATEN_AREA_ORIENTATION_LABEL),
					[
						ui(keys::PLATEN_AREA_ORIENTATION_PORTRAIT),
						ui(keys::PLATEN_AREA_ORIENTATION_LANDSCAPE),
					],
					app.orientation,
					Msg::Orientation,
				),
			));
		}
		// A3 is Advanced, or Basic when the size is Custom. With no selection it is disabled and says so.
		if advanced || app.pick(Pick::Size) == crate::app::size::CUSTOM {
			let cell = |key| {
				field(key, number(ui(key), "", false))
					.grow(1.0)
					.min_width(Dim::Px(0.0))
			};
			rows.push(
				column([
					caption(ui(keys::PLATEN_AREA_POSITION_LABEL)),
					row([
						cell(keys::PLATEN_AREA_POSITION_X),
						cell(keys::PLATEN_AREA_POSITION_Y),
					])
					.gap(Space::S2),
					row([
						cell(keys::PLATEN_AREA_POSITION_WIDTH),
						cell(keys::PLATEN_AREA_POSITION_HEIGHT),
					])
					.gap(Space::S2),
					hint(ui(keys::PLATEN_AREA_POSITION_NONE)),
					field(
						keys::PLATEN_AREA_UNIT_LABEL,
						dropdown(app, Pick::Units, keys::PLATEN_AREA_UNIT_LABEL),
					),
				])
				.gap(Space::S1)
				.align(Align::Stretch),
			);
		}
		if advanced {
			rows.push(
				Checkbox::new(ui(keys::PLATEN_AREA_LOCK_LABEL), app.lock)
					.on_change(Msg::Lock)
					.into(),
			);
		}
		rows.push(field(
			keys::PLATEN_AREA_ROTATE_LABEL,
			segmented(
				ui(keys::PLATEN_AREA_ROTATE_LABEL),
				[
					UiText::data("0°"),
					UiText::data("90°"),
					UiText::data("180°"),
					UiText::data("270°"),
				],
				app.rotate,
				Msg::Rotate,
			),
		));
	}
	rows.push(
		column([
			on_off(
				keys::PLATEN_AREA_STRAIGHTEN_LABEL,
				app.straighten,
				Msg::Straighten,
			),
			hint(ui(keys::PLATEN_AREA_STRAIGHTEN_HINT)),
		])
		.gap(Space::S1)
		.align(Align::Stretch),
	);
	rows
}

/// The Output section: O1 to O12. O4, O6 and O11 appear when their conditions do, which the static shell never meets.
fn output(app: &Platen) -> Vec<Element<Msg>> {
	let advanced = app.detail == Detail::Advanced;
	let chosen = app.pick(Pick::Format);
	let mut rows = vec![field(
		keys::PLATEN_OUTPUT_FORMAT_LABEL,
		dropdown(app, Pick::Format, keys::PLATEN_OUTPUT_FORMAT_LABEL),
	)];
	if matches!(chosen, format::JPEG | format::PDF) {
		rows.push(field(
			keys::PLATEN_OUTPUT_QUALITY_LABEL,
			row([number(
				ui(keys::PLATEN_OUTPUT_QUALITY_LABEL),
				t(keys::PLATEN_OUTPUT_QUALITY_VALUE)
					.arg("quality", 90)
					.resolve(),
				true,
			)
			.width(Dim::Px(88.0))]),
		));
	}
	if advanced && chosen != format::JPEG {
		rows.push(field(
			keys::PLATEN_OUTPUT_COMPRESSION_LABEL,
			dropdown(
				app,
				Pick::Compression,
				keys::PLATEN_OUTPUT_COMPRESSION_LABEL,
			),
		));
	}
	if advanced {
		rows.push(on_off(
			keys::PLATEN_OUTPUT_PROFILE_LABEL,
			app.embed,
			Msg::Embed,
		));
	}
	let template = Element::from(
		TextField::new(ui(keys::PLATEN_OUTPUT_NAME_LABEL), app.template.clone())
			.on_change(Msg::Template),
	)
	.grow(1.0)
	.min_width(Dim::Px(0.0));
	let insert = Element::from(
		Button::new(ui(keys::PLATEN_OUTPUT_NAME_INSERT))
			.accessible_name(ui(keys::PLATEN_OUTPUT_NAME_INSERT_A11Y))
			.on_press(Msg::Noop),
	)
	.shrink(0.0);
	let name = app.next_name();
	rows.push(
		column([
			field(
				keys::PLATEN_OUTPUT_NAME_LABEL,
				row([template, insert]).gap(Space::S2).align(Align::Center),
			),
			Element::from(Label::new(UiText::data(name)).style("code-inline"))
				.width(Dim::Percent(100.0)),
		])
		.gap(Space::S1)
		.align(Align::Stretch),
	);
	if advanced {
		rows.push(
			column([
				caption(ui(keys::PLATEN_OUTPUT_COUNTER_LABEL)),
				row([
					number(
						ui(keys::PLATEN_OUTPUT_COUNTER_LABEL),
						app.fixture.counter.0.to_string(),
						true,
					)
					.grow(1.0)
					.min_width(Dim::Px(0.0)),
					field(
						keys::PLATEN_OUTPUT_COUNTER_DIGITS,
						dropdown(app, Pick::Digits, keys::PLATEN_OUTPUT_COUNTER_DIGITS),
					)
					.grow(1.0)
					.min_width(Dim::Px(0.0)),
				])
				.gap(Space::S2)
				.align(Align::End),
			])
			.gap(Space::S1)
			.align(Align::Stretch),
		);
	}
	let folder = Element::from(
		TextField::new(ui(keys::PLATEN_OUTPUT_FOLDER_LABEL), app.folder.clone())
			.on_change(Msg::Folder),
	)
	.grow(1.0)
	.min_width(Dim::Px(0.0));
	let browse =
		Element::from(Button::new(ui(keys::PLATEN_OUTPUT_FOLDER_BROWSE)).on_press(Msg::Noop))
			.shrink(0.0);
	let mut destination = vec![field(
		keys::PLATEN_OUTPUT_FOLDER_LABEL,
		row([folder, browse]).gap(Space::S2).align(Align::Center),
	)];
	if advanced {
		destination.push(
			row([
				dropdown(app, Pick::Recent, keys::PLATEN_OUTPUT_FOLDER_RECENT)
					.grow(1.0)
					.min_width(Dim::Px(0.0)),
				Element::from(
					Button::new(ui(keys::PLATEN_OUTPUT_FOLDER_RESET))
						.variant(ButtonVariant::Ghost)
						.accessible_name(ui(keys::PLATEN_OUTPUT_FOLDER_RESET_A11Y))
						.on_press(Msg::Folder(app.fixture.default_folder.to_string())),
				)
				.shrink(0.0),
			])
			.gap(Space::S2)
			.align(Align::Center),
		);
	}
	rows.push(column(destination).gap(Space::S1).align(Align::Stretch));
	rows.push(on_off(
		keys::PLATEN_OUTPUT_OPEN_AFTER_LABEL,
		app.open_after,
		Msg::OpenAfter,
	));
	rows
}
