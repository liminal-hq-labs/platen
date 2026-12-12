// The options of each dropdown, from the catalogue and the fixture.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The list each dropdown holds. Text from the device and folder names are data; every other entry is a catalogue string.

use lintel_i18n::UiText;

use crate::app::{Platen, format};
use crate::i18n::{keys, t, ui};
use crate::msg::Pick;

/// The options of `pick`, in order.
pub fn options(app: &Platen, pick: Pick) -> Vec<UiText> {
	match pick {
		Pick::Scanner => vec![
			UiText::data(app.fixture.scanner),
			ui(keys::PLATEN_SCANNER_CHOOSE),
		],
		Pick::Preset => vec![
			ui(keys::PLATEN_SCANNER_PRESET_LAST_USED),
			ui(keys::PLATEN_SCANNER_PRESET_PHOTO),
			ui(keys::PLATEN_SCANNER_PRESET_DOCUMENT),
			ui(keys::PLATEN_SCANNER_PRESET_MANAGE),
		],
		Pick::Source => vec![
			ui(keys::PLATEN_SCAN_SOURCE_FLATBED),
			ui(keys::PLATEN_SCAN_SOURCE_FEEDER),
		],
		Pick::Depth => vec![
			ui(keys::PLATEN_SCAN_DEPTH_8),
			ui(keys::PLATEN_SCAN_DEPTH_16),
		],
		Pick::Resolution => app
			.fixture
			.resolutions
			.iter()
			.map(|dpi| t(keys::PLATEN_SCAN_RESOLUTION_VALUE).arg("dpi", dpi).ui())
			.collect(),
		Pick::Size => vec![
			ui(keys::PLATEN_AREA_SIZE_AUTOMATIC),
			ui(keys::PLATEN_AREA_SIZE_WHOLE_GLASS),
			ui(keys::PLATEN_AREA_SIZE_LETTER),
			ui(keys::PLATEN_AREA_SIZE_A4),
			ui(keys::PLATEN_AREA_SIZE_PHOTO),
			ui(keys::PLATEN_AREA_SIZE_CUSTOM),
		],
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
		Pick::Compression => match app.pick(Pick::Format) {
			format::TIFF => vec![
				ui(keys::PLATEN_OUTPUT_COMPRESSION_LZW),
				ui(keys::PLATEN_OUTPUT_COMPRESSION_NONE),
				ui(keys::PLATEN_OUTPUT_COMPRESSION_DEFLATE),
				ui(keys::PLATEN_OUTPUT_COMPRESSION_PACKBITS),
			],
			format::PNG => vec![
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
		Pick::Recent => app
			.fixture
			.recent_folders
			.iter()
			.map(|folder| UiText::data(*folder))
			.collect(),
		Pick::Sensitivity => vec![
			ui(keys::PLATEN_PREVIEW_SENSITIVITY_LOW),
			ui(keys::PLATEN_PREVIEW_SENSITIVITY_NORMAL),
			ui(keys::PLATEN_PREVIEW_SENSITIVITY_HIGH),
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
