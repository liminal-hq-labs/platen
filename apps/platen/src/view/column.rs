// The settings column: the fixed header, the scrolling body of generated sections and, side by side, the action footer.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The settings column (`docs/ui.md`, "The settings column"). The body is generated: [`controls`] says which controls the
//! open scanner and the chosen detail allow, and this file only draws each one. Advanced draws every control the scanner
//! reports; Basic draws the ones marked **B** and never moves one (PLT-31).

use lintel_core::element::Element;
use lintel_core::layout::{Align, Dim, Padding, Space, column, row};
use lintel_core::reference::{Label, LabelTone};
use lintel_core::region::{Landmark, Region};
use lintel_i18n::UiText;
use lintel_widgets::button::{Button, ButtonVariant};
use lintel_widgets::checkbox::Checkbox;
use lintel_widgets::dropdown::{Dropdown, DropdownOption};
use lintel_widgets::radio::{RadioGroup, RadioOption};
use lintel_widgets::ribbon::RibbonIcon;
use lintel_widgets::scroll::scroll_view;
use lintel_widgets::segmented::Segmented;
use lintel_widgets::switch::Switch;
use lintel_widgets::text_field::TextField;
use lintel_widgets::tooltip::{TooltipContent, tooltip};
use platen_core::{Constraint, DeviceOption, OptionKind, OptionValue};

use super::options::{self, mode_label};
use super::parts::{Surface, panel, panel_edged};
use super::{INSET, caption, dropdown, field, field_text, footer, hint};
use crate::app::Platen;
use crate::backend::State;
use crate::i18n::{Key, keys, t, ui};
use crate::job::Problem;
use crate::msg::{Detail, Kind, Msg, NumberField, Pick, Section};
use crate::presets::PresetMsg;
use crate::scanner::states;
use crate::settings::controls::colour_as_dropdown;
use crate::settings::form::{AreaField, SizeChoice, Units, number_text};
use crate::settings::{Control, Notice, controls};
use crate::widgets::section::fold;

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

/// The notice's text.
fn notice_text(notice: Notice) -> UiText {
	ui(match notice {
		Notice::SavedNotRead => keys::PLATEN_SCANNER_NOTICE_SAVED_NOT_READ,
		Notice::SavedAdjusted => keys::PLATEN_SCANNER_NOTICE_SAVED_ADJUSTED,
		Notice::Busy => keys::PLATEN_SCANNER_NOTICE_BUSY,
		Notice::Offline => keys::PLATEN_SCANNER_NOTICE_OFFLINE,
		Notice::AccessDenied => keys::PLATEN_SCANNER_NOTICE_ACCESS_DENIED,
		Notice::Rejected => keys::PLATEN_SCANNER_NOTICE_REJECTED,
		Notice::Problem => keys::PLATEN_SCANNER_NOTICE_PROBLEM,
	})
}

/// The height of the header's dropdowns and buttons, a little under their natural 36 px (PLT-351).
const CONTROL: f32 = 32.0;

/// A label at the start of a row with its control after it (P3): "Preset [Last used v] [Save...]".
fn inline(label: Key, control: Element<Msg>) -> Element<Msg> {
	inline_row(label, vec![control.grow(1.0).min_width(Dim::Px(0.0))])
}

/// [`inline`] with several elements after the label.
fn inline_row(label: Key, parts: Vec<Element<Msg>>) -> Element<Msg> {
	let mut items = vec![
		Element::from(
			Label::new(ui(label))
				.style("ui-sm")
				.tone(LabelTone::Secondary),
		)
		.shrink(0.0),
	];
	items.extend(parts);
	row(items).gap(Space::S2).align(Align::Center)
}

/// The fixed header: scanner, preset, detail and, when there is one, what to tell the person.
fn header(app: &Platen) -> Element<Msg> {
	let dot = states::dot(app.state);
	// The scanner row has no label line over it: the dropdown carries the accessible name "Scanner".
	let scanner = row([
		dot.into(),
		dropdown(app, Pick::Scanner, keys::PLATEN_SCANNER_LABEL)
			.grow(1.0)
			.height(Dim::Px(CONTROL))
			.min_width(Dim::Px(0.0)),
		Element::from(
			Button::new(ui(keys::PLATEN_SCANNER_REFRESH_LABEL))
				.variant(ButtonVariant::Ghost)
				.icon_only(RibbonIcon::Refresh)
				.on_press(Msg::Refresh),
		)
		.shrink(0.0),
	])
	.gap(Space::S2)
	.align(Align::Center);
	let mut rows = vec![scanner];
	// A short window moves the preset row into the app menu. Basic shows it too (owner decision 37).
	if !app.compact() {
		let mut parts = vec![
			dropdown(app, Pick::Preset, keys::PLATEN_SCANNER_PRESET_LABEL)
				.grow(1.0)
				.height(Dim::Px(CONTROL))
				.min_width(Dim::Px(0.0)),
		];
		// Update rewrites the applied preset; it is offered only when there is something to write.
		if let Some(name) = app.presets.updatable(&app.form) {
			parts.push(
				Element::from(
					Button::new(ui(keys::PLATEN_PRESETS_UPDATE))
						.accessible_name(t(keys::PLATEN_PRESETS_UPDATE_A11Y).arg("name", name).ui())
						.on_press(Msg::Preset(PresetMsg::Update)),
				)
				.height(Dim::Px(CONTROL))
				.shrink(0.0),
			);
		}
		parts.push(
			Element::from(
				Button::new(ui(keys::PLATEN_SCANNER_PRESET_SAVE))
					.accessible_name(ui(keys::PLATEN_SCANNER_PRESET_SAVE_A11Y))
					.on_press(Msg::Preset(PresetMsg::OpenSave)),
			)
			.height(Dim::Px(CONTROL))
			.shrink(0.0),
		);
		rows.push(inline_row(keys::PLATEN_SCANNER_PRESET_LABEL, parts));
		// What applying a preset skipped or changed stays until the next edit.
		if let Some(note) = &app.presets.note {
			rows.push(
				Element::from(
					Label::new(UiText::data(note.clone()))
						.style("ui-sm")
						.tone(LabelTone::Secondary),
				)
				.width(Dim::Percent(100.0))
				.region(Region::new(
					"preset-note",
					ui(keys::PLATEN_PRESETS_NOTE_LABEL),
				)),
			);
		}
	}
	rows.push(inline(
		keys::PLATEN_SCANNER_DETAIL_LABEL,
		Segmented::new(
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
		)
		.fill(true)
		.into(),
	));
	if let Some(notice) = app.form.notice {
		rows.push(
			Element::from(
				Label::new(notice_text(notice))
					.style("ui-sm")
					.tone(LabelTone::Error),
			)
			.width(Dim::Percent(100.0)),
		);
	}
	column(rows)
		.padding(INSET)
		.gap(Space::S2)
		.align(Align::Stretch)
		.shrink(0.0)
}

/// The scrolling body: the sections in order, each holding the generated controls that belong to it.
fn body(app: &Platen) -> Element<Msg> {
	let all = controls(&app.form, app.detail);
	let of =
		|which: Section| -> Vec<&Control> { all.iter().filter(|c| c.section() == which).collect() };
	let mut sections = vec![section(
		app,
		Section::Scan,
		keys::PLATEN_SCAN_SECTION,
		rows(app, &of(Section::Scan)),
	)];
	let area = of(Section::Area);
	if !area.is_empty() {
		sections.push(section(
			app,
			Section::Area,
			keys::PLATEN_AREA_SECTION,
			rows(app, &area),
		));
	}
	sections.push(section(
		app,
		Section::Adjustments,
		keys::PLATEN_ADJUST_SECTION,
		super::adjust::body(app),
	));
	sections.push(section(
		app,
		Section::Output,
		keys::PLATEN_OUTPUT_SECTION,
		rows(app, &of(Section::Output)),
	));
	if app.detail == Detail::Advanced && app.form.caps.is_some() {
		sections.push(section(
			app,
			Section::Device,
			keys::PLATEN_DEVICE_SECTION,
			device_options(app, &of(Section::Device)),
		));
	}
	// Without a ready scanner the controls are drawn but off: there is nothing for them to act on.
	scroll_view(
		ui(keys::PLATEN_APP_REGION_SETTINGS),
		column(sections)
			.padding(Padding::symmetric(Space::None, Space::S1))
			.gap(Space::None)
			.align(Align::Stretch)
			.max_width(Dim::Percent(100.0))
			.min_width(Dim::Px(0.0))
			.disabled(app.state != State::Ready || app.job.busy()),
	)
	.min_width(Dim::Px(0.0))
}

/// A collapsible section: its one-line heading (chevron in the gutter, title, and the summary at the end while it is
/// closed) and, when open, `controls` flush with the header's edge (P2, P3). The Area and Adjustments headings carry the chip
/// of the item they edit (PLT-66); Adjustments also holds the eye toggle.
fn section(app: &Platen, which: Section, title: Key, controls: Vec<Element<Msg>>) -> Element<Msg> {
	let open = app.is_open(which);
	let gap = match which {
		Section::Adjustments => Space::S1,
		_ => Space::S3,
	};
	let body = column(controls).gap(gap).align(Align::Stretch);
	let mut heading = fold(ui(title), open, move |_| Msg::Section(which), body);
	match which {
		Section::Area if app.preview.selections().active().is_some() => {
			heading = heading.leading(super::adjust::chip(app));
		}
		Section::Adjustments => {
			heading = heading
				.leading(super::adjust::chip(app))
				.trailing(super::adjust::show_toggle(app));
		}
		_ => {}
	}
	if let Some(summary) = summary(app, which) {
		heading = heading.summary(summary);
	}
	heading.into()
}

/// The one line a closed section shows under its title.
fn summary(app: &Platen, which: Section) -> Option<UiText> {
	let form = &app.form;
	Some(match which {
		Section::Scan => t(keys::PLATEN_SCAN_SUMMARY)
			.arg(
				"mode",
				super::options::mode_label(&form.settings.mode, false).resolve(),
			)
			.arg("dpi", form.settings.resolution)
			.ui(),
		Section::Area => {
			let (w, h) = (
				number_text(form.area_value(AreaField::Width)),
				number_text(form.area_value(AreaField::Height)),
			);
			t(keys::PLATEN_AREA_SUMMARY)
				.arg("width", w)
				.arg("height", h)
				.arg("unit", crate::preview::readout::unit(app).resolve())
				.ui()
		}
		Section::Adjustments => super::adjust::summary(app),
		Section::Output => {
			let format = super::options::options(app, Pick::Format)
				.get(form.format.index())
				.map(UiText::resolve)
				.unwrap_or_default();
			let folder = std::path::Path::new(&form.folder)
				.file_name()
				.map(|name| name.to_string_lossy().into_owned())
				.unwrap_or_else(|| form.folder.clone());
			t(keys::PLATEN_OUTPUT_SUMMARY)
				.arg("format", format)
				.arg("folder", folder)
				.ui()
		}
		Section::Device => return None,
	})
}

/// The elements of `controls`, each keyed by its id so focus and state stay with a control as others come and go.
fn rows(app: &Platen, controls: &[&Control]) -> Vec<Element<Msg>> {
	controls
		.iter()
		.map(|control| control_row(app, control).key(control.id()))
		.collect()
}

fn on_off(label: Key, on: bool, message: fn(bool) -> Msg) -> Element<Msg> {
	Switch::new(ui(label), on).on_change(message).into()
}

/// A number field standing in for the toolkit's `NumberField` (PLT-75): a text field that keeps what is typed, applies it
/// when it reads as a number and tidies it when the field is left. When `NumberField` arrives this is the one function to
/// swap; callers pass the same name, text, enabled flag and message.
fn number(
	app: &Platen,
	which: NumberField,
	name: UiText,
	shown: String,
	enabled: bool,
) -> Element<Msg> {
	let key = which.key();
	let text = app.form.draft_or(&key, || shown);
	let invalid =
		app.form.drafts.contains_key(&key) && text.trim().replace(',', ".").parse::<f64>().is_err();
	let on_change = which.clone();
	Element::from(
		TextField::new(name, text)
			.invalid(invalid)
			.on_change(move |text| Msg::Number(on_change.clone(), text))
			.on_blur(Msg::Blur(which)),
	)
	.disabled(!enabled)
}

/// The control as its row.
fn control_row(app: &Platen, control: &Control) -> Element<Msg> {
	let form = &app.form;
	match control {
		Control::Kind => field(
			keys::PLATEN_SCAN_KIND_LABEL,
			Segmented::new(
				ui(keys::PLATEN_SCAN_KIND_LABEL),
				[
					ui(keys::PLATEN_SCAN_KIND_PHOTO),
					ui(keys::PLATEN_SCAN_KIND_DOCUMENT),
				],
				usize::from(form.kind == Kind::Document),
				|index| {
					Msg::Kind(if index == 0 {
						Kind::Photo
					} else {
						Kind::Document
					})
				},
			)
			.fill(true)
			.into(),
		),
		Control::Source => field(
			keys::PLATEN_SCAN_SOURCE_LABEL,
			dropdown(app, Pick::Source, keys::PLATEN_SCAN_SOURCE_LABEL),
		),
		Control::Duplex => on_off(keys::PLATEN_SCAN_DUPLEX_LABEL, form.duplex(), Msg::Duplex),
		Control::SkipBlank => column([
			on_off(
				keys::PLATEN_SCAN_SKIP_BLANK_LABEL,
				form.skip_blank,
				Msg::SkipBlank,
			),
			hint(ui(keys::PLATEN_SCAN_SKIP_BLANK_HINT)),
		])
		.gap(Space::S1)
		.align(Align::Stretch),
		Control::Pages => field(
			keys::PLATEN_OUTPUT_PAGES_LABEL,
			RadioGroup::new(
				ui(keys::PLATEN_OUTPUT_PAGES_LABEL),
				[
					RadioOption::new(ui(keys::PLATEN_OUTPUT_PAGES_PER_FILE)),
					RadioOption::new(ui(keys::PLATEN_OUTPUT_PAGES_ONE_FILE)),
				],
			)
			.selected(Some(usize::from(form.one_file)))
			.on_select(|index| Msg::OneFile(index == 1))
			.into(),
		),
		Control::Colour if colour_as_dropdown(form) => field(
			keys::PLATEN_SCAN_COLOUR_LABEL,
			dropdown(app, Pick::Mode, keys::PLATEN_SCAN_COLOUR_LABEL),
		),
		Control::Colour => field(
			keys::PLATEN_SCAN_COLOUR_LABEL,
			Segmented::new(
				ui(keys::PLATEN_SCAN_COLOUR_LABEL),
				form.modes().iter().map(|mode| mode_label(mode, true)),
				form.mode_index(),
				Msg::Colour,
			)
			.fill(true)
			.into(),
		),
		Control::Depth => field(
			keys::PLATEN_SCAN_DEPTH_LABEL,
			dropdown(app, Pick::Depth, keys::PLATEN_SCAN_DEPTH_LABEL),
		),
		Control::Resolution => {
			let (width, height) = form.area_px();
			let whole = app.preview.selections().active().is_none()
				&& matches!(form.size, SizeChoice::Automatic | SizeChoice::WholeGlass);
			let size = if whole {
				t(keys::PLATEN_SCAN_RESOLUTION_HINT)
					.arg("width", width)
					.arg("height", height)
					.ui()
			} else {
				t(keys::PLATEN_SCAN_RESOLUTION_HINT_AREA)
					.arg("width", width)
					.arg("height", height)
					.arg("size", file_size(form.estimate_bytes()))
					.ui()
			};
			let mut parts = vec![
				field(
					keys::PLATEN_SCAN_RESOLUTION_LABEL,
					dropdown(app, Pick::Resolution, keys::PLATEN_SCAN_RESOLUTION_LABEL),
				),
				hint(size),
			];
			if form.settings.resolution > 1200 {
				parts.push(hint(ui(keys::PLATEN_SCAN_RESOLUTION_CAUTION)));
			}
			column(parts).gap(Space::S1).align(Align::Stretch)
		}
		Control::ResolutionCustom => field(
			keys::PLATEN_SCAN_RESOLUTION_CUSTOM_LABEL,
			number(
				app,
				NumberField::Resolution,
				ui(keys::PLATEN_SCAN_RESOLUTION_CUSTOM_LABEL),
				form.settings.resolution.to_string(),
				true,
			),
		),
		Control::Size => {
			let label = if form.feeder() {
				keys::PLATEN_AREA_SIZE_PAPER_LABEL
			} else {
				keys::PLATEN_AREA_SIZE_LABEL
			};
			field(label, dropdown(app, Pick::Size, label))
		}
		Control::Orientation => field(
			keys::PLATEN_AREA_ORIENTATION_LABEL,
			Segmented::new(
				ui(keys::PLATEN_AREA_ORIENTATION_LABEL),
				[
					ui(keys::PLATEN_AREA_ORIENTATION_PORTRAIT),
					ui(keys::PLATEN_AREA_ORIENTATION_LANDSCAPE),
				],
				usize::from(form.landscape),
				Msg::Orientation,
			)
			.fill(true)
			.into(),
		),
		Control::Position => position(app),
		Control::Lock => Checkbox::new(ui(keys::PLATEN_AREA_LOCK_LABEL), form.lock)
			.on_change(Msg::Lock)
			.into(),
		Control::Rotate => field(
			keys::PLATEN_AREA_ROTATE_LABEL,
			Segmented::new(
				ui(keys::PLATEN_AREA_ROTATE_LABEL),
				[
					UiText::data("0°"),
					UiText::data("90°"),
					UiText::data("180°"),
					UiText::data("270°"),
				],
				form.rotate,
				Msg::Rotate,
			)
			.fill(true)
			.into(),
		),
		Control::Straighten => column([
			on_off(
				keys::PLATEN_AREA_STRAIGHTEN_LABEL,
				form.straighten,
				Msg::Straighten,
			),
			hint(ui(keys::PLATEN_AREA_STRAIGHTEN_HINT)),
		])
		.gap(Space::S1)
		.align(Align::Stretch),
		Control::Format => {
			let mut parts = vec![field(
				keys::PLATEN_OUTPUT_FORMAT_LABEL,
				dropdown(app, Pick::Format, keys::PLATEN_OUTPUT_FORMAT_LABEL),
			)];
			if form.settings.depth > 8 {
				parts.push(hint(ui(keys::PLATEN_OUTPUT_FORMAT_DEPTH_HINT)));
			}
			column(parts).gap(Space::S1).align(Align::Stretch)
		}
		Control::Quality => quality_row(app),
		Control::Compression => field(
			keys::PLATEN_OUTPUT_COMPRESSION_LABEL,
			dropdown(
				app,
				Pick::Compression,
				keys::PLATEN_OUTPUT_COMPRESSION_LABEL,
			),
		),
		Control::Profile => on_off(keys::PLATEN_OUTPUT_PROFILE_LABEL, form.embed, Msg::Embed),
		Control::FileName => file_name(app),
		// Both labels sit on one line, over their controls (P10b).
		Control::Counter => row([
			field(
				keys::PLATEN_OUTPUT_COUNTER_LABEL,
				number(
					app,
					NumberField::Counter,
					ui(keys::PLATEN_OUTPUT_COUNTER_LABEL),
					form.counter.to_string(),
					true,
				),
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
		.align(Align::Start),
		Control::SaveTo => destination(app),
		Control::OpenAfter => on_off(
			keys::PLATEN_OUTPUT_OPEN_AFTER_LABEL,
			form.open_after,
			Msg::OpenAfter,
		),
		// Scanner options are drawn by `device_options`, which also draws the group headings between them.
		Control::Device(_) => column(Vec::<Element<Msg>>::new()),
	}
}

/// A file size as the resolution hint shows it.
pub(crate) fn file_size(bytes: u64) -> String {
	const KB: f64 = 1024.0;
	let bytes = bytes as f64;
	if bytes >= KB * KB * KB {
		t(keys::PLATEN_SCAN_SIZE_GB)
			.arg("value", number_text(bytes / (KB * KB * KB)))
			.resolve()
	} else if bytes >= KB * KB {
		t(keys::PLATEN_SCAN_SIZE_MB)
			.arg("value", format!("{:.0}", (bytes / (KB * KB)).max(1.0)))
			.resolve()
	} else {
		t(keys::PLATEN_SCAN_SIZE_KB)
			.arg("value", format!("{:.0}", (bytes / KB).max(1.0)))
			.resolve()
	}
}

/// A3: X, Y, width and height in two rows, and the unit. With Size on Automatic the area is for detection to find, so
/// the numbers are disabled and say so; otherwise typing in them makes the size Custom.
fn position(app: &Platen) -> Element<Msg> {
	let form = &app.form;
	let none = form.size == SizeChoice::Automatic && app.preview.selections().active().is_none();
	let decimals = |value: f64| match form.units {
		Units::Px => format!("{value:.0}"),
		_ => number_text(value),
	};
	let cell = |which: AreaField, key: Key| {
		field(
			key,
			number(
				app,
				NumberField::Area(which),
				ui(key),
				decimals(form.area_value(which)),
				!none,
			),
		)
		.grow(1.0)
		.min_width(Dim::Px(0.0))
	};
	let mut parts = vec![
		caption(ui(keys::PLATEN_AREA_POSITION_LABEL)),
		row([
			cell(AreaField::X, keys::PLATEN_AREA_POSITION_X),
			cell(AreaField::Y, keys::PLATEN_AREA_POSITION_Y),
		])
		.gap(Space::S2),
		row([
			cell(AreaField::Width, keys::PLATEN_AREA_POSITION_WIDTH),
			cell(AreaField::Height, keys::PLATEN_AREA_POSITION_HEIGHT),
		])
		.gap(Space::S2),
	];
	if none {
		parts.push(hint(ui(keys::PLATEN_AREA_POSITION_NONE)));
	}
	parts.push(field(
		keys::PLATEN_AREA_UNIT_LABEL,
		dropdown(app, Pick::Units, keys::PLATEN_AREA_UNIT_LABEL),
	));
	column(parts).gap(Space::S1).align(Align::Stretch)
}

/// O7 and O8: the template field with Insert, and the name it makes.
fn file_name(app: &Platen) -> Element<Msg> {
	let template = Element::from(
		TextField::new(
			ui(keys::PLATEN_OUTPUT_NAME_LABEL),
			app.form.template.clone(),
		)
		.invalid(template_error(app).is_some())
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
	let mut parts = vec![field(
		keys::PLATEN_OUTPUT_NAME_LABEL,
		row([template, insert]).gap(Space::S2).align(Align::Center),
	)];
	match template_error(app) {
		Some(why) => parts.push(problem_line(why)),
		None => {
			if let Some(name) = app.resulting_name() {
				parts.push(
					Element::from(Label::new(UiText::data(name)).style("code-inline"))
						.width(Dim::Percent(100.0)),
				);
			}
		}
	}
	column(parts).gap(Space::S1).align(Align::Stretch)
}

/// O10: the folder. The recent folders are a clock button at the end of the path row, and in Advanced a reset button
/// beside it that shows only when the folder is not the default (P10c).
fn destination(app: &Platen) -> Element<Msg> {
	let folder = Element::from(
		TextField::new(
			ui(keys::PLATEN_OUTPUT_FOLDER_LABEL),
			app.form.folder.clone(),
		)
		.on_change(Msg::Folder)
		.on_blur(Msg::FolderDone),
	)
	.grow(1.0)
	.min_width(Dim::Px(0.0));
	let browse =
		Element::from(Button::new(ui(keys::PLATEN_OUTPUT_FOLDER_BROWSE)).on_press(Msg::Noop))
			.shrink(0.0);
	let recent_open = app.open_pick == Some(Pick::Recent);
	let mut path = vec![folder, browse];
	if app.detail == Detail::Advanced {
		path.push(
			Element::from(
				Button::new(ui(keys::PLATEN_OUTPUT_FOLDER_RECENT))
					.icon_only(RibbonIcon::Recent)
					.toggled(Some(recent_open))
					.on_press(Msg::Open(Pick::Recent, !recent_open)),
			)
			.shrink(0.0),
		);
		if app.form.folder != app.form.default_folder {
			path.push(
				Element::from(
					Button::new(ui(keys::PLATEN_OUTPUT_FOLDER_RESET_A11Y))
						.icon_only(RibbonIcon::Reset)
						.on_press(Msg::Folder(app.form.default_folder.clone())),
				)
				.shrink(0.0),
			);
		}
	}
	let mut parts = vec![field(
		keys::PLATEN_OUTPUT_FOLDER_LABEL,
		row(path).gap(Space::S2).align(Align::Center),
	)];
	if recent_open {
		parts.push(
			column(
				options::options(app, Pick::Recent)
					.into_iter()
					.enumerate()
					.map(|(index, label)| {
						Element::from(
							Button::new(label)
								.variant(ButtonVariant::Ghost)
								.on_press(Msg::Pick(Pick::Recent, index)),
						)
						.width(Dim::Percent(100.0))
					}),
			)
			.align(Align::Stretch),
		);
	}
	if let Some(problem) = app
		.job
		.problem()
		.filter(|p| !matches!(p, Problem::Template(_)))
	{
		parts.push(problem_line(folder_problem(app, problem)));
		if matches!(problem, Problem::Missing(_)) {
			parts.push(
				Element::from(
					Button::new(ui(keys::PLATEN_OUTPUT_FOLDER_CREATE)).on_press(Msg::CreateFolder),
				)
				.shrink(0.0),
			);
		}
	}
	column(parts).gap(Space::S1).align(Align::Stretch)
}

/// Quality as a slider row with its number, like the adjustments (P10a): no reset glyph, so room for none.
fn quality_row(app: &Platen) -> Element<Msg> {
	use lintel_widgets::number_field::NumberField as Number;
	use lintel_widgets::slider::Slider;
	let name = ui(keys::PLATEN_OUTPUT_QUALITY_LABEL);
	let value = f64::from(app.form.quality);
	let send = |value: f64| Msg::Number(NumberField::Quality, format!("{}", value.round()));
	let track = Slider::new(name.clone(), value, 1.0, 100.0)
		.step(1.0)
		.label_inline(88.0)
		.on_change(send)
		.on_commit(send);
	let number = Number::new(name, value)
		.range(1.0, 100.0)
		.step(1.0)
		.decimals(0)
		.steppers(false)
		.on_commit(send);
	super::adjust::slider_row(
		track,
		number,
		row([])
			.width(Dim::Px(20.0))
			.height(Dim::Px(20.0))
			.shrink(0.0),
	)
}

/// Why the template is not valid, in words, or `None` when it is.
pub(crate) fn template_error(app: &Platen) -> Option<UiText> {
	use platen_output::TemplateError as E;
	Some(
		match crate::settings::output::template_problem(&app.form)? {
			E::Empty => ui(keys::PLATEN_OUTPUT_NAME_ERROR_EMPTY),
			E::PathSeparator { ch } => t(keys::PLATEN_OUTPUT_NAME_ERROR_SEPARATOR)
				.arg("ch", ch)
				.ui(),
			E::ControlCharacter => ui(keys::PLATEN_OUTPUT_NAME_ERROR_CONTROL),
			E::UnknownToken { name } => t(keys::PLATEN_OUTPUT_NAME_ERROR_UNKNOWN)
				.arg("name", format!("{{{name}}}"))
				.ui(),
			E::StrayBrace => ui(keys::PLATEN_OUTPUT_NAME_ERROR_BRACE),
			E::TooLong { bytes, limit } => t(keys::PLATEN_OUTPUT_NAME_ERROR_LONG)
				.arg("bytes", bytes)
				.arg("limit", limit)
				.ui(),
		},
	)
}

/// The words for a problem with the folder.
fn folder_problem(app: &Platen, problem: &Problem) -> UiText {
	match problem {
		Problem::Missing(_) => ui(keys::PLATEN_OUTPUT_FOLDER_MISSING),
		Problem::NotWritable(_) => ui(keys::PLATEN_OUTPUT_FOLDER_NOT_WRITABLE),
		Problem::Full(_) => t(keys::PLATEN_OUTPUT_FOLDER_FULL)
			.arg("folder", &app.form.folder)
			.ui(),
		Problem::Other(detail) => t(keys::PLATEN_OUTPUT_FOLDER_OTHER)
			.arg("detail", detail)
			.ui(),
		Problem::Template(_) => template_error(app).unwrap_or_else(|| UiText::data(String::new())),
	}
}

/// A line of text that says something is wrong, in the error tone.
fn problem_line(text: UiText) -> Element<Msg> {
	Element::from(Label::new(text).style("ui-sm").tone(LabelTone::Error)).width(Dim::Percent(100.0))
}

// ----- Scanner options ------------------------------------------------------------------------------------------

/// The ids of the options a scanner has that act inside the scanner before Platen's own adjustments (`docs/ui.md`).
const NATIVE: [&str; 5] = ["brightness", "contrast", "threshold", "sharpen", "gamma"];

/// The Scanner options section: the device's own options in its order, under its own group headings, then a line about
/// the ones that are inactive now.
fn device_options(app: &Platen, controls: &[&Control]) -> Vec<Element<Msg>> {
	let Some(caps) = &app.form.caps else {
		return Vec::new();
	};
	let mut rows: Vec<Element<Msg>> = Vec::new();
	let mut group: Option<&str> = None;
	for control in controls {
		let Control::Device(id) = control else {
			continue;
		};
		let Some(option) = caps.device_options.iter().find(|o| o.id == *id) else {
			continue;
		};
		if option.group.as_deref() != group {
			group = option.group.as_deref();
			if let Some(title) = group {
				rows.push(
					Element::from(
						Label::new(UiText::data(title.to_string()))
							.style("ui-base")
							.tone(LabelTone::Bright),
					)
					.width(Dim::Percent(100.0)),
				);
			}
		}
		rows.push(device_option(app, option).key(control.id()));
	}
	if controls.is_empty() {
		rows.push(hint(ui(keys::PLATEN_DEVICE_EMPTY)));
	}
	let inactive = caps.device_options.iter().filter(|o| !o.active).count();
	if inactive > 0 {
		rows.push(hint(
			t(keys::PLATEN_DEVICE_INACTIVE).arg("count", inactive).ui(),
		));
	}
	rows
}

/// One scanner option as its control, with its description as the tooltip and a hint where `docs/ui.md` asks for one.
fn device_option(app: &Platen, option: &DeviceOption) -> Element<Msg> {
	let form = &app.form;
	let id = option.id.clone();
	let title = UiText::data(option.title.clone());
	let value = form.option_value(&id);
	let auto = option.auto && form.auto_options.contains(&id);
	let mut hints: Vec<UiText> = Vec::new();
	let control: Element<Msg> =
		if option.read_only {
			let shown = value.as_ref().map(option_text).unwrap_or_default();
			field_text(
				title.clone(),
				Element::from(Label::new(UiText::data(shown)).style("ui-base"))
					.width(Dim::Percent(100.0)),
			)
		} else {
			match (option.kind, &option.constraint) {
				(OptionKind::Action, _) => {
					Element::from(Button::new(title.clone()).on_press(Msg::Action(id.clone())))
						.width(Dim::Percent(100.0))
				}
				(OptionKind::Bool, _) => {
					let set = id.clone();
					Switch::new(
						title.clone(),
						matches!(value, Some(OptionValue::Bool(true))),
					)
					.on_change(move |on| Msg::Option(set.clone(), OptionValue::Bool(on)))
					.into()
				}
				(
					OptionKind::Int | OptionKind::Number,
					Constraint::IntList(_) | Constraint::NumberList(_),
				) => {
					let entries = list_values(&option.constraint, option.kind);
					let current = value.as_ref().and_then(OptionValue::as_f64);
					let selected = entries
						.iter()
						.position(|entry| Some(entry.as_f64().unwrap_or(f64::NAN)) == current);
					field_text(
						title.clone(),
						option_dropdown(app, option, &entries, selected),
					)
				}
				(OptionKind::Text, Constraint::TextList(list)) => {
					let entries: Vec<OptionValue> =
						list.iter().cloned().map(OptionValue::Text).collect();
					let selected = value
						.as_ref()
						.and_then(|v| entries.iter().position(|entry| entry == v));
					field_text(
						title.clone(),
						option_dropdown(app, option, &entries, selected),
					)
				}
				(OptionKind::Int | OptionKind::Number, constraint) => {
					if let Constraint::Range { min, max, .. } = constraint {
						hints.push(
							t(keys::PLATEN_DEVICE_RANGE)
								.arg("min", number_text(*min))
								.arg("max", number_text(*max))
								.arg("unit", option.unit.suffix())
								.ui(),
						);
					} else if !option.unit.suffix().is_empty() {
						hints.push(UiText::data(option.unit.suffix()));
					}
					let shown = value.as_ref().map(option_text).unwrap_or_default();
					field_text(
						title.clone(),
						number(
							app,
							NumberField::Option(id.clone()),
							title.clone(),
							shown,
							!auto,
						),
					)
				}
				(OptionKind::Text, _) => {
					let set = id.clone();
					let shown = value
						.as_ref()
						.and_then(|v| v.as_text())
						.unwrap_or_default()
						.to_string();
					field_text(
						title.clone(),
						Element::from(TextField::new(title.clone(), shown).on_change(
							move |text| Msg::Option(set.clone(), OptionValue::Text(text)),
						))
						.disabled(auto),
					)
				}
			}
		};
	let mut parts = vec![control];
	if option.auto && !option.read_only {
		let set = id.clone();
		parts.push(
			Checkbox::new(
				t(keys::PLATEN_DEVICE_AUTO_NAMED)
					.arg("option", &option.title)
					.ui(),
				auto,
			)
			.on_change(move |on| Msg::OptionAuto(set.clone(), on))
			.into(),
		);
		hints.push(ui(keys::PLATEN_DEVICE_AUTO_HINT));
	}
	if NATIVE.contains(&option.id.as_str()) {
		hints.push(ui(keys::PLATEN_DEVICE_NATIVE));
	}
	parts.extend(hints.into_iter().map(hint));
	let element = column(parts).gap(Space::S1).align(Align::Stretch);
	if option.description.trim().is_empty() {
		element
	} else {
		tooltip(
			element,
			TooltipContent::new(title).description(UiText::data(option.description.clone())),
		)
	}
}

/// The values of a list constraint, as option values of the option's own kind.
fn list_values(constraint: &Constraint, kind: OptionKind) -> Vec<OptionValue> {
	match constraint {
		Constraint::IntList(list) => list
			.iter()
			.map(|v| match kind {
				OptionKind::Number => OptionValue::Number(*v as f64),
				_ => OptionValue::Int(*v),
			})
			.collect(),
		Constraint::NumberList(list) => list
			.iter()
			.map(|v| match kind {
				OptionKind::Int => OptionValue::Int(v.round() as i64),
				_ => OptionValue::Number(*v),
			})
			.collect(),
		_ => Vec::new(),
	}
}

/// A value as a field or a read-only label shows it.
fn option_text(value: &OptionValue) -> String {
	match value {
		OptionValue::Bool(on) => on.to_string(),
		OptionValue::Int(v) => v.to_string(),
		OptionValue::Number(v) => number_text(*v),
		OptionValue::Text(v) => v.clone(),
	}
}

/// A dropdown over a scanner option's list of values.
fn option_dropdown(
	app: &Platen,
	option: &DeviceOption,
	entries: &[OptionValue],
	selected: Option<usize>,
) -> Element<Msg> {
	let id = option.id.clone();
	let shown = app.open_option.as_ref() == Some(&id);
	let (open_id, set_id) = (id.clone(), id);
	let values = entries.to_vec();
	let mut dropdown = Dropdown::new(
		UiText::data(option.title.clone()),
		entries
			.iter()
			.map(|entry| DropdownOption::new(UiText::data(option_text(entry)))),
	)
	.selected(selected)
	.open(shown)
	.on_open_change(move |open| Msg::OpenOption(open_id.clone(), open))
	.on_select(move |index| match values.get(index) {
		Some(value) => Msg::Option(set_id.clone(), value.clone()),
		None => Msg::Noop,
	});
	if selected.is_none() {
		dropdown = dropdown.placeholder(UiText::data(String::new()));
	}
	let element: Element<Msg> = dropdown.into();
	element.disabled(app.form.auto_options.contains(&option.id))
}
