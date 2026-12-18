// The readout row under the preview and the spoken description of a selection.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The readout (`docs/ui.md`, "Readout row"): one line of mono digits that says what the active selection is, in the
//! chosen unit and in pixels at the chosen resolution, with the size the file will be about. With no selection it says what
//! the whole glass is and where the pointer is. X and Y are measured from the device's origin corner. Units are the same
//! setting as the Area section's.

use lintel_core::element::Element;
use lintel_core::layout::{Align, Dim, Padding, Space};
use lintel_core::reference::{Label, LabelTone};
use lintel_i18n::UiText;
use platen_core::{Selection, mm_to_pixels};

use crate::app::Platen;
use crate::i18n::{keys, t, ui};
use crate::layout::{Layout, READOUT_HEIGHT};
use crate::msg::{Msg, Pick};
use crate::settings::Units;
use crate::view::column::file_size;
use crate::view::dropdown;
use crate::view::options::options;
use crate::view::parts::{Surface, panel_ruled};

/// A length in millimetres shown in the chosen unit: millimetres and inches to one decimal (inches to two), pixels whole.
pub fn length(app: &Platen, mm: f64) -> String {
	match app.form.units {
		Units::Mm => format!("{mm:.1}"),
		Units::In => format!("{:.2}", mm / platen_core::MM_PER_INCH),
		Units::Px => mm_to_pixels(mm, app.dpi()).to_string(),
	}
}

/// The chosen unit's short name: mm, in or px.
pub fn unit(app: &Platen) -> UiText {
	options(app, Pick::Units)[app.pick(Pick::Units)].clone()
}

/// The chosen unit written out, for a spoken description.
fn unit_long(app: &Platen) -> UiText {
	ui(match app.form.units {
		Units::Mm => keys::PLATEN_PREVIEW_UNIT_MM,
		Units::In => keys::PLATEN_PREVIEW_UNIT_IN,
		Units::Px => keys::PLATEN_PREVIEW_UNIT_PX,
	})
}

/// What a selection says about itself to assistive technology: where it is and how big, in the chosen unit, and whether it
/// is scanned.
pub fn describe(app: &Platen, sel: &Selection) -> UiText {
	let state = ui(if sel.included {
		keys::PLATEN_PREVIEW_SELECTION_INCLUDED
	} else {
		keys::PLATEN_PREVIEW_SELECTION_EXCLUDED
	});
	let described = t(keys::PLATEN_PREVIEW_SELECTION_DESCRIPTION)
		.arg("x", length(app, sel.rect.x))
		.arg("y", length(app, sel.rect.y))
		.arg("width", length(app, sel.rect.w))
		.arg("height", length(app, sel.rect.h))
		.arg("unit", unit_long(app).resolve())
		.arg("state", state.resolve())
		.ui();
	match super::badge::describe(&sel.adjust) {
		Some(adjust) => UiText::data(format!("{}, {}", described.resolve(), adjust.resolve())),
		None => described,
	}
}

/// One piece of the readout: its text, and whether it is secondary.
pub struct Part {
	/// The text.
	pub text: String,
	/// Drawn mono (digits) rather than as a label.
	pub mono: bool,
	/// Drawn in the muted tone.
	pub muted: bool,
}

fn label(text: String) -> Part {
	Part {
		text,
		mono: false,
		muted: false,
	}
}

fn digits(text: String) -> Part {
	Part {
		text,
		mono: true,
		muted: false,
	}
}

fn muted(text: String) -> Part {
	Part {
		text,
		mono: true,
		muted: true,
	}
}

/// Whether the pane is too narrow for the pixel size and the estimate: the Medium layout's, and a stacked window under 560 px.
fn compact(app: &Platen) -> bool {
	match app.layout() {
		Layout::Medium => true,
		Layout::Stacked => app.effective_width() < 560.0 || app.text_scale() > 1.0,
		Layout::Wide => false,
	}
}

/// What the row says, from the start side to the end.
pub fn parts(app: &Platen) -> Vec<Part> {
	let unit = unit(app).resolve();
	let state = &app.preview;
	let mut parts = Vec::new();
	// With no scanner there is no glass, and a size would be an invented one (P23).
	if app.state != crate::backend::State::Ready {
		return parts;
	}
	let (width, height, pixels) = match state.selections().active() {
		Some(item) => {
			let position = state.selections().position(item.id).map_or(1, |at| at + 1);
			parts.push(label(
				t(keys::PLATEN_PREVIEW_READOUT_SELECTION)
					.arg("index", position)
					.arg("count", state.selections().len())
					.resolve(),
			));
			// While a drag is going the form's area holds what it proposes.
			let area = app.form.settings.area;
			parts.push(digits(
				t(keys::PLATEN_PREVIEW_READOUT_POSITION)
					.arg("x", length(app, area.x))
					.arg("y", length(app, area.y))
					.resolve(),
			));
			(area.w, area.h, app.form.area_px())
		}
		None => {
			parts.push(label(
				ui(if app.form.feeder() {
					keys::PLATEN_PREVIEW_READOUT_SHEET
				} else {
					keys::PLATEN_PREVIEW_READOUT_WHOLE
				})
				.resolve(),
			));
			let (w, h) = app.glass_mm();
			(w, h, app.glass_px())
		}
	};
	let size = if app.form.units == Units::Px {
		format!("{} × {} {unit}", pixels.0, pixels.1)
	} else {
		t(keys::PLATEN_PREVIEW_READOUT_SIZE)
			.arg("width", length(app, width))
			.arg("height", length(app, height))
			.arg("unit", &unit)
			.resolve()
	};
	parts.push(digits(size));
	// The Medium layout's pane is narrow: the pixel size and the estimate go first.
	if !compact(app) && app.form.units != Units::Px {
		parts.push(muted(
			t(keys::PLATEN_PREVIEW_READOUT_PIXELS)
				.arg("width", pixels.0)
				.arg("height", pixels.1)
				.resolve(),
		));
	}
	if state.selections().active().is_some() && !compact(app) {
		parts.push(muted(
			t(keys::PLATEN_PREVIEW_READOUT_ESTIMATE)
				.arg("size", file_size(app.form.estimate_bytes()))
				.resolve(),
		));
	}
	if state.limit_hit() {
		parts.push(label(
			t(keys::PLATEN_PREVIEW_READOUT_LIMIT)
				.arg("count", super::MAX_SELECTIONS)
				.resolve(),
		));
	} else if state.selections().active().is_none()
		&& let Some((x, y)) = app.preview.pointer_mm()
	{
		parts.push(muted(
			t(keys::PLATEN_PREVIEW_READOUT_POINTER)
				.arg("x", length(app, x))
				.arg("y", length(app, y))
				.resolve(),
		));
	}
	fit(app, parts)
}

/// Drops the muted parts from the end while the row would run under the units dropdown (P39): the pane's width less the
/// dropdown and the row's padding, against about 7.6 px a character and 16 px between parts.
fn fit(app: &Platen, mut parts: Vec<Part>) -> Vec<Part> {
	let room = crate::view::preview::pane_width(app) - 76.0 * app.text_scale() - 48.0;
	let width = |parts: &[Part]| -> f32 {
		parts
			.iter()
			.map(|part| part.text.chars().count() as f32 * 7.6 * app.text_scale() + 16.0)
			.sum()
	};
	while parts.last().is_some_and(|part| part.muted) && width(&parts) > room {
		parts.pop();
	}
	parts
}

/// The readout row: the parts, with the units dropdown at the end.
pub fn bar(app: &Platen) -> Element<Msg> {
	let items: Vec<Element<Msg>> = parts(app)
		.into_iter()
		.map(|part| {
			let mut text = Label::new(UiText::data(part.text)).style(if part.mono {
				"code-inline"
			} else {
				"ui-sm"
			});
			if part.muted {
				text = text.tone(LabelTone::Muted);
			}
			text.into()
		})
		.collect();
	let units = dropdown(app, Pick::Units, keys::PLATEN_AREA_UNIT_LABEL)
		.width(Dim::Px(76.0 * app.text_scale()));
	let line = lintel_core::layout::row([
		lintel_core::layout::row(items)
			.gap(Space::S4)
			.align(Align::Center)
			.grow(1.0)
			.min_width(Dim::Px(0.0)),
		units.shrink(0.0),
	])
	.gap(Space::S3)
	.align(Align::Center)
	.padding(Padding::symmetric(Space::S3, Space::None))
	.height(Dim::Px((READOUT_HEIGHT + 8.0) * app.text_scale()));
	panel_ruled(Surface::Panel, true, line).shrink(0.0)
}
