// The action footer: Preview and Scan, always in the same place, with one line saying what Scan will do.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The action footer (`docs/ui.md`, "Action footer"), idle state. Preview is the default button and Scan the only accent
//! one. The footer never scrolls; in the stacked layout it is pinned at the window's bottom in both tabs. A short window
//! drops the summary line.

use lintel_core::element::Element;
use lintel_core::layout::{Align, Dim, Space, column, row};
use lintel_i18n::UiText;
use lintel_widgets::button::{Button, ButtonVariant};
use lintel_widgets::tooltip::{TooltipContent, tooltip};

use super::parts::{Surface, panel_ruled};
use super::{INSET, hint};
use crate::app::Platen;
use crate::i18n::{keys, t, ui};
use crate::msg::Msg;
use crate::settings::naming::folder_name;
use crate::view::menu::{preview_key, scan_key};

/// The footer.
pub fn footer(app: &Platen) -> Element<Msg> {
	let preview = tooltip(
		Element::from(Button::new(ui(keys::PLATEN_JOB_PREVIEW)).on_press(Msg::Preview))
			.width(Dim::Percent(100.0)),
		TooltipContent::new(ui(keys::PLATEN_JOB_PREVIEW))
			.shortcut(UiText::data(preview_key().label())),
	);
	let scan = tooltip(
		Element::from(
			Button::new(ui(keys::PLATEN_JOB_SCAN))
				.variant(ButtonVariant::Primary)
				.on_press(Msg::Scan),
		)
		.width(Dim::Percent(100.0)),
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
