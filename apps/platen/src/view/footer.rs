// The action footer: Preview and Scan, always in the same place, with one line saying what Scan will do.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The action footer (`docs/ui.md`, "Action footer"), idle state. Preview is the default button and Scan the only accent
//! one. The footer never scrolls; in the stacked layout it is pinned at the window's bottom in both tabs. A short window
//! drops the summary line.

use lintel_core::element::Element;
use lintel_core::layout::{Align, Dim, Space, column, row};
use lintel_core::reference::{Label, LabelTone};
use lintel_i18n::UiText;
use lintel_widgets::button::{Button, ButtonVariant};
use lintel_widgets::progress::ProgressBar;
use lintel_widgets::shortcuts::{NamedKey, Shortcut};
use lintel_widgets::tooltip::{TooltipContent, tooltip};

use super::parts::{Surface, panel_ruled};
use super::{INSET, hint};
use crate::app::Platen;
use crate::i18n::{keys, t, ui};
use crate::msg::Msg;
use crate::preview::{CanvasMsg, Phase};
use crate::settings::naming::folder_name;
use crate::view::menu::{preview_key, scan_key};

/// The footer.
pub fn footer(app: &Platen) -> Element<Msg> {
	if app.preview.busy() {
		return running(app);
	}
	let ready = app.state == crate::backend::State::Ready;
	let preview = tooltip(
		Element::from(Button::new(ui(keys::PLATEN_JOB_PREVIEW)).on_press(Msg::Preview))
			.width(Dim::Percent(100.0))
			.disabled(!ready),
		TooltipContent::new(ui(keys::PLATEN_JOB_PREVIEW))
			.shortcut(UiText::data(preview_key().label())),
	);
	let scan = tooltip(
		Element::from(
			Button::new(ui(keys::PLATEN_JOB_SCAN))
				.variant(ButtonVariant::Primary)
				.on_press(Msg::Scan),
		)
		.width(Dim::Percent(100.0))
		.disabled(!ready),
		TooltipContent::new(ui(keys::PLATEN_JOB_SCAN)).shortcut(UiText::data(scan_key().label())),
	);
	let mut parts = vec![
		row([
			preview.grow(1.0).min_width(Dim::Px(0.0)),
			scan.grow(1.0).min_width(Dim::Px(0.0)),
		])
		.gap(Space::S2)
		.align(Align::Stretch),
	];
	if !app.compact() {
		parts.push(hint(
			t(keys::PLATEN_JOB_SUMMARY)
				.arg("folder", folder_name(&app.form.folder))
				.ui(),
		));
	}
	panel_ruled(
		Surface::Sidebar,
		true,
		column(parts)
			.padding(INSET)
			.gap(Space::S2)
			.align(Align::Stretch),
	)
	.shrink(0.0)
}

/// The footer while a preview runs: the bar, what it is doing and Cancel. After Cancel the bar goes indeterminate, says
/// "Cancelling…" and Cancel is disabled.
fn running(app: &Platen) -> Element<Msg> {
	let cancelling = app.preview.phase() == Phase::Cancelling;
	let name = ui(keys::PLATEN_JOB_PROGRESS_NAME);
	let bar = if cancelling {
		ProgressBar::indeterminate(name).clocked()
	} else {
		ProgressBar::determinate(name, app.preview.fraction())
	}
	.show_label(false);
	let status = if cancelling {
		ui(keys::PLATEN_JOB_CANCELLING)
	} else {
		t(keys::PLATEN_JOB_PREVIEWING)
			.arg("percent", app.preview.percent())
			.ui()
	};
	let cancel = tooltip(
		Element::from(
			Button::new(ui(keys::PLATEN_JOB_CANCEL)).on_press(Msg::Canvas(CanvasMsg::Cancel)),
		)
		.disabled(cancelling),
		TooltipContent::new(ui(keys::PLATEN_JOB_CANCEL))
			.shortcut(UiText::data(Shortcut::named(NamedKey::Escape).label())),
	);
	panel_ruled(
		Surface::Sidebar,
		true,
		column([
			Element::from(bar).width(Dim::Percent(100.0)),
			row([
				Element::from(Label::new(status).style("ui-sm").tone(LabelTone::Secondary))
					.grow(1.0)
					.min_width(Dim::Px(0.0)),
				cancel.shrink(0.0),
			])
			.gap(Space::S2)
			.align(Align::Center),
		])
		.padding(INSET)
		.gap(Space::S2)
		.align(Align::Stretch),
	)
	.shrink(0.0)
}
