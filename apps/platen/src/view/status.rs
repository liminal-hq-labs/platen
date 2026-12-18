// The status bar: the scanner's state at the start, the output summary at the end.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The status bar (`docs/ui.md`, "Window anatomy"), region `status`. The dot is always paired with the word beside it.

use lintel_core::element::Element;
use lintel_core::layout::{Align, Dim, Space, column, row};
use lintel_core::reference::{Label, LabelTone};
use lintel_core::region::{Landmark, Region};
use lintel_i18n::UiText;
use lintel_widgets::status_bar::StatusBar;

use super::parts::{Dot, StatusStop};
use crate::app::Platen;
use crate::backend::State;
use crate::i18n::{keys, t, ui};
use crate::layout::STATUS_HEIGHT;
use crate::msg::{Msg, Pick};
use crate::view::options::options;

/// The status bar.
pub fn bar(app: &Platen) -> Element<Msg> {
	let word = ui(match app.state {
		State::Ready => keys::PLATEN_SCANNER_STATUS_READY,
		State::Busy => keys::PLATEN_SCANNER_STATUS_BUSY,
		State::Offline => keys::PLATEN_SCANNER_STATUS_OFFLINE,
		State::Opening => keys::PLATEN_SCANNER_STATUS_OPENING,
		State::None => keys::PLATEN_SCANNER_STATUS_NONE,
	})
	.resolve();
	let word = if app.preview.busy() {
		if app.preview.phase() == crate::preview::Phase::Cancelling {
			ui(keys::PLATEN_JOB_CANCELLING).resolve()
		} else {
			t(keys::PLATEN_JOB_STATUS_PREVIEWING)
				.arg("percent", app.preview.percent())
				.resolve()
		}
	} else {
		word
	};
	let state = match app.scanner_name() {
		Some(name) if app.state != State::None => t(keys::PLATEN_STATE_STATUS_SCANNER)
			.arg("scanner", name)
			.arg("state", word)
			.resolve(),
		_ => word,
	};
	let dot = match app.state {
		State::Ready => Dot::Ready,
		State::Busy | State::Opening => Dot::Busy,
		State::Offline => Dot::Offline,
		State::None => Dot::Idle,
	};
	let format = options(app, Pick::Format)[app.pick(Pick::Format)].resolve();
	let output = t(keys::PLATEN_STATE_STATUS_OUTPUT)
		.arg("format", format)
		.arg("dpi", app.dpi())
		.arg("folder", &app.form.folder)
		.resolve();
	let bar = StatusBar::new()
		.start(
			row([
				dot.into(),
				Label::new(UiText::data(state.clone()))
					.style("ui-sm")
					.into(),
			])
			.gap(Space::S2)
			.align(Align::Center),
		)
		.end(
			Label::new(UiText::data(output.clone()))
				.style("ui-sm")
				.tone(LabelTone::Muted),
		);
	column([StatusStop::wrap(
		t(keys::PLATEN_STATE_STATUS_SPOKEN)
			.arg("state", &state)
			.arg("output", &output)
			.ui(),
		Element::from(bar)
			.width(Dim::Percent(100.0))
			.height(Dim::Px(STATUS_HEIGHT)),
	)])
	.shrink(0.0)
	.align(Align::Stretch)
	.region(
		Region::new("status", ui(keys::PLATEN_APP_REGION_STATUS)).landmark(Landmark::ContentInfo),
	)
}
