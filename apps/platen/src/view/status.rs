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

use super::parts::StatusStop;
use crate::app::Platen;
use crate::backend::State;
use crate::i18n::{keys, t, ui};
use crate::layout::STATUS_HEIGHT;
use crate::msg::{Msg, Pick};
use crate::scanner::states;
use crate::view::options::options;

/// The status bar.
pub fn bar(app: &Platen) -> Element<Msg> {
	let word = ui(states::word(app.state)).resolve();
	let word = if app.job.busy() {
		match app.job.stage {
			crate::job::Stage::Cancelling => ui(keys::PLATEN_JOB_CANCELLING).resolve(),
			crate::job::Stage::Saving => ui(keys::PLATEN_JOB_STATUS_SAVING).resolve(),
			crate::job::Stage::Jammed => ui(keys::PLATEN_JOB_FEEDER_JAMMED).resolve(),
			_ if app.job.feeder.is_some() => t(keys::PLATEN_JOB_STATUS_FEEDER)
				.arg(
					"page",
					app.job.feeder.as_ref().map_or(1, |f| f.started.max(1)),
				)
				.resolve(),
			_ => t(keys::PLATEN_JOB_STATUS_SCANNING)
				.arg("percent", app.job.percent())
				.resolve(),
		}
	} else if app.preview.busy() {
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
	let state = if app.demo {
		t(keys::PLATEN_STATE_STATUS_DEMO)
			.arg("state", state)
			.resolve()
	} else {
		state
	};
	// A jam needs the person: amber, never the ready green (P25).
	let dot = if app.job.busy() && app.job.stage == crate::job::Stage::Jammed {
		crate::view::parts::Dot::Busy
	} else {
		states::dot(app.state)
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
			.height(Dim::Px(STATUS_HEIGHT * app.text_scale())),
	)])
	.shrink(0.0)
	.align(Align::Stretch)
	.region(
		Region::new("status", ui(keys::PLATEN_APP_REGION_STATUS)).landmark(Landmark::ContentInfo),
	)
}
