// The panel the preview pane shows when there is no scanner to preview with.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The scanner state panel (`docs/ui.md`, "States"; PLT-170): a headline, a line of help and the buttons that go with the
//! state, centred on the preview's ground. It stands in for the glass while the scanner is not ready, so the picture and
//! its tools are never offered for a scanner that cannot answer. A group named for the headline wraps it, and a state
//! change is also announced (`Platen::update`).

use lintel_core::element::Element;
use lintel_core::layout::Dim;
use lintel_widgets::button::{Button, ButtonVariant};
use lintel_widgets::progress::ProgressBar;

use crate::app::Platen;
use crate::backend::State;
use crate::i18n::{keys, ui};
use crate::msg::Msg;
use crate::scanner::states::{self, Action};

/// The panel for the scanner's state, or `None` when it is ready. With no scanner there is no glass, so none is drawn.
pub fn panel(app: &Platen) -> Option<Element<Msg>> {
	let panel = states::panel(app.state)?;
	let scanner = app.scanner_name().unwrap_or_default();
	let title = states::title(&panel, &scanner);
	let mut lines: Vec<Element<Msg>> = Vec::new();
	if let Some(body) = panel.body {
		lines.push(super::panel::line(ui(body)));
	}
	if let Some(waited) = states::waited(app) {
		lines.push(super::panel::line(waited));
	}
	if matches!(app.state, State::Searching | State::Opening) {
		lines.push(
			Element::from(
				ProgressBar::indeterminate(ui(keys::PLATEN_STATE_SEARCHING_TITLE))
					.clocked()
					.show_label(false),
			)
			.width(Dim::Px(240.0)),
		);
	}
	let buttons = panel
		.actions
		.iter()
		.enumerate()
		.map(|(index, action)| action_button(*action, index == 0))
		.collect();
	Some(super::panel::bare(
		ui(keys::PLATEN_PREVIEW_CANVAS_NAME),
		super::panel::content(title, lines, buttons),
	))
}

fn action_button(action: Action, first: bool) -> Element<Msg> {
	let mut button = Button::new(action.label()).on_press(action.message());
	if first {
		button = button.variant(ButtonVariant::Primary);
	}
	button.into()
}
