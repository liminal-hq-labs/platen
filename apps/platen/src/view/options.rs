// The options of each dropdown, from the catalogue and the form.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The list each dropdown holds. Text from the device and folder names are data; every other entry is a catalogue string.

use lintel_i18n::UiText;
use platen_core::ColourMode;

use crate::app::Platen;
use crate::backend::display_name;
use crate::i18n::{Key, keys, t, ui};
use crate::msg::Pick;
use crate::settings::form::Format;
use crate::settings::{SizeChoice, SourceLabel};

/// The catalogue string for a paper size's key in the paper table.
fn paper(key: &str) -> UiText {
	let text: Option<Key> = match key {
		"a4" => Some(keys::PLATEN_AREA_PAPER_A4),
		"a5" => Some(keys::PLATEN_AREA_PAPER_A5),
		"a6" => Some(keys::PLATEN_AREA_PAPER_A6),
		"b5" => Some(keys::PLATEN_AREA_PAPER_B5),
		"letter" => Some(keys::PLATEN_AREA_PAPER_LETTER),
		"legal" => Some(keys::PLATEN_AREA_PAPER_LEGAL),
		"10x15cm" => Some(keys::PLATEN_AREA_PAPER_10X15CM),
		"13x18cm" => Some(keys::PLATEN_AREA_PAPER_13X18CM),
		"4x6in" => Some(keys::PLATEN_AREA_PAPER_4X6IN),
		"5x7in" => Some(keys::PLATEN_AREA_PAPER_5X7IN),
		"business-card" => Some(keys::PLATEN_AREA_PAPER_BUSINESS_CARD),
		_ => None,
	};
	text.map_or_else(|| UiText::data(key.to_string()), ui)
}

/// A colour mode's name: the short form for the segmented switch, the long one for a dropdown.
pub fn mode_label(mode: &ColourMode, short: bool) -> UiText {
	match mode {
		ColourMode::Colour => ui(keys::PLATEN_SCAN_COLOUR_COLOUR),
		ColourMode::Grey => ui(keys::PLATEN_SCAN_COLOUR_GREYSCALE),
		ColourMode::Lineart if short => ui(keys::PLATEN_SCAN_COLOUR_BW_SHORT),
		ColourMode::Lineart => ui(keys::PLATEN_SCAN_COLOUR_BW),
		ColourMode::Other(label) => UiText::data(label.clone()),
	}
}

/// The options of `pick`, in order.
pub fn options(app: &Platen, pick: Pick) -> Vec<UiText> {
	let form = &app.form;
	match pick {
		Pick::Scanner => app
			.devices
			.iter()
			.map(|info| UiText::data(display_name(info)))
			.chain([ui(keys::PLATEN_SCANNER_CHOOSE)])
			.collect(),
		Pick::Preset => preset_options(app),
		Pick::Source => form
			.source_entries()
			.into_iter()
			.map(|entry| match entry.label {
				SourceLabel::Flatbed => ui(keys::PLATEN_SCAN_SOURCE_FLATBED),
				SourceLabel::Feeder => ui(keys::PLATEN_SCAN_SOURCE_FEEDER),
				SourceLabel::Transparency => ui(keys::PLATEN_SCAN_SOURCE_TRANSPARENCY),
				SourceLabel::Device(text) => UiText::data(text),
			})
			.collect(),
		Pick::Mode => form
			.modes()
			.iter()
			.map(|mode| mode_label(mode, false))
			.collect(),
		Pick::Depth => form
			.depths()
			.into_iter()
			.map(|bits| match bits {
				8 => ui(keys::PLATEN_SCAN_DEPTH_8),
				16 => ui(keys::PLATEN_SCAN_DEPTH_16),
				other => t(keys::PLATEN_SCAN_DEPTH_OTHER).arg("bits", other).ui(),
			})
			.collect(),
		Pick::Resolution => {
			let mut list: Vec<UiText> = form
				.resolutions()
				.iter()
				.map(|dpi| t(keys::PLATEN_SCAN_RESOLUTION_VALUE).arg("dpi", dpi).ui())
				.collect();
			if form.resolution_is_range() {
				list.push(ui(keys::PLATEN_SCAN_RESOLUTION_CUSTOM));
			}
			list
		}
		Pick::Size => form
			.size_choices()
			.into_iter()
			.map(|choice| match choice {
				SizeChoice::Automatic => ui(keys::PLATEN_AREA_SIZE_AUTOMATIC),
				SizeChoice::WholeGlass if form.feeder() => ui(keys::PLATEN_AREA_SIZE_WHOLE_SHEET),
				SizeChoice::WholeGlass => ui(keys::PLATEN_AREA_SIZE_WHOLE_GLASS),
				SizeChoice::Paper(key) => paper(&key),
				SizeChoice::Custom => ui(keys::PLATEN_AREA_SIZE_CUSTOM),
			})
			.collect(),
		Pick::Units => vec![
			ui(keys::PLATEN_AREA_UNIT_MM),
			ui(keys::PLATEN_AREA_UNIT_IN),
			ui(keys::PLATEN_AREA_UNIT_PX),
		],
		Pick::Format => vec![
			ui(keys::PLATEN_OUTPUT_FORMAT_JPEG),
			ui(keys::PLATEN_OUTPUT_FORMAT_PNG),
			ui(keys::PLATEN_OUTPUT_FORMAT_TIFF),
			ui(keys::PLATEN_OUTPUT_FORMAT_PDF),
		],
		Pick::Compression => match form.format {
			Format::Tiff => vec![
				ui(keys::PLATEN_OUTPUT_COMPRESSION_LZW),
				ui(keys::PLATEN_OUTPUT_COMPRESSION_NONE),
				ui(keys::PLATEN_OUTPUT_COMPRESSION_DEFLATE),
				ui(keys::PLATEN_OUTPUT_COMPRESSION_PACKBITS),
			],
			Format::Png => vec![
				ui(keys::PLATEN_OUTPUT_COMPRESSION_BALANCED),
				ui(keys::PLATEN_OUTPUT_COMPRESSION_FAST),
				ui(keys::PLATEN_OUTPUT_COMPRESSION_SMALLEST),
			],
			_ => vec![
				ui(keys::PLATEN_OUTPUT_COMPRESSION_AUTOMATIC),
				ui(keys::PLATEN_OUTPUT_COMPRESSION_JPEG),
				ui(keys::PLATEN_OUTPUT_COMPRESSION_LOSSLESS),
			],
		},
		Pick::Digits => (2..=6)
			.map(|digits| UiText::data(digits.to_string()))
			.collect(),
		Pick::Recent => form
			.recent
			.iter()
			.map(|folder| UiText::data(folder.clone()))
			.collect(),
		Pick::Sensitivity => vec![
			ui(keys::PLATEN_PREVIEW_SENSITIVITY_LOW),
			ui(keys::PLATEN_PREVIEW_SENSITIVITY_NORMAL),
			ui(keys::PLATEN_PREVIEW_SENSITIVITY_HIGH),
		],
		Pick::Scope => scope_options(app),
		Pick::More => more_options(app),
		Pick::Sharpen | Pick::Dust | Pick::Backlight => levels(),
		Pick::PrintPattern => vec![
			ui(keys::PLATEN_ADJUST_PATTERN_OFF),
			ui(keys::PLATEN_ADJUST_PATTERN_NEWSPAPER),
			ui(keys::PLATEN_ADJUST_PATTERN_MAGAZINE),
			ui(keys::PLATEN_ADJUST_PATTERN_FINE),
		],
		Pick::Background | Pick::Text => vec![
			ui(keys::PLATEN_ADJUST_EMPHASIS_OFF),
			ui(keys::PLATEN_ADJUST_EMPHASIS_STANDARD),
			ui(keys::PLATEN_ADJUST_EMPHASIS_STRONG),
		],
		Pick::Zoom => vec![
			ui(keys::PLATEN_PREVIEW_ZOOM_FIT),
			ui(keys::PLATEN_PREVIEW_ZOOM_FILL),
			ui(keys::PLATEN_PREVIEW_ZOOM_50),
			ui(keys::PLATEN_PREVIEW_ZOOM_100),
			ui(keys::PLATEN_PREVIEW_ZOOM_200),
			ui(keys::PLATEN_PREVIEW_ZOOM_400),
		],
	}
}

/// Whether option `index` of `pick` is not offered right now: a format that cannot hold the chosen depth (PLT-22).
pub fn disabled(app: &Platen, pick: Pick, index: usize) -> bool {
	match pick {
		Pick::Format => Format::ALL
			.get(index)
			.is_some_and(|format| !app.form.format_enabled(*format)),
		_ => false,
	}
}

/// Off, Low, Medium and High.
fn levels() -> Vec<UiText> {
	vec![
		ui(keys::PLATEN_ADJUST_LEVEL_OFF),
		ui(keys::PLATEN_ADJUST_LEVEL_LOW),
		ui(keys::PLATEN_ADJUST_LEVEL_MEDIUM),
		ui(keys::PLATEN_ADJUST_LEVEL_HIGH),
	]
}

/// "Default", then "Selection 1" to "Selection n" (the scope row's list).
fn scope_options(app: &Platen) -> Vec<UiText> {
	let mut list = vec![ui(keys::PLATEN_ADJUST_SCOPE_DEFAULT)];
	list.extend((1..=app.preview.selections().len()).map(|index| {
		t(keys::PLATEN_ADJUST_SCOPE_SELECTION)
			.arg("index", index)
			.ui()
	}));
	list
}

/// The scope row's commands: for a selection, then for the default.
fn more_options(app: &Platen) -> Vec<UiText> {
	if app.preview.selections().active().is_some() {
		vec![
			ui(keys::PLATEN_ADJUST_COMMAND_RESET_AUTO),
			ui(keys::PLATEN_ADJUST_COMMAND_KEEP),
			ui(keys::PLATEN_ADJUST_COMMAND_COPY_TO_ALL),
			ui(keys::PLATEN_ADJUST_COMMAND_COPY),
			ui(keys::PLATEN_ADJUST_COMMAND_PASTE),
			ui(keys::PLATEN_ADJUST_COMMAND_RESET_DEFAULT),
		]
	} else {
		vec![
			ui(keys::PLATEN_ADJUST_COMMAND_RESET_KIND),
			ui(keys::PLATEN_ADJUST_COMMAND_APPLY_TO_ALL),
		]
	}
}

/// The Preset dropdown's list: Last used, the two built-in sets, the saved presets and Manage presets… (PLT-304). The applied
/// entry is marked "(changed)" once the form has moved away from it.
fn preset_options(app: &Platen) -> Vec<UiText> {
	let state = &app.presets;
	let changed = state.changed(&app.form);
	let selected = state.selected();
	let label = |index: usize, text: UiText| {
		if changed && index == selected {
			t(keys::PLATEN_PRESETS_ENTRY_CHANGED)
				.arg("name", text.resolve())
				.ui()
		} else {
			text
		}
	};
	let mut list = vec![
		ui(keys::PLATEN_SCANNER_PRESET_LAST_USED),
		label(1, ui(keys::PLATEN_SCANNER_PRESET_PHOTO)),
		label(2, ui(keys::PLATEN_SCANNER_PRESET_DOCUMENT)),
	];
	for (at, preset) in state.list.iter().enumerate() {
		list.push(label(
			crate::presets::state::FIRST_NAMED + at,
			UiText::data(preset.name.clone()),
		));
	}
	list.push(ui(keys::PLATEN_SCANNER_PRESET_MANAGE));
	list
}
