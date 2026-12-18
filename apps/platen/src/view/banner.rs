// The panel the preview pane shows when there is no scanner to preview with.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The scanner state panel (`docs/ui.md`, "States"; PLT-170): a headline, a line of help and the buttons that go with the
//! state, centred on the preview's ground. It stands in for the glass while the scanner is not ready, so the picture and
//! its tools are never offered for a scanner that cannot answer. A group named for the headline wraps it, and a state
//! change is also announced (`Platen::update`).

use accesskit::{Node, Role};
use lintel_core::element::Element;
use lintel_core::layout::{Align, Dim, Justify, Padding, Space, column, row, stack};
use lintel_core::reference::{Label, LabelTone};
use lintel_core::widget::{Access, AccessCx, Widget};
use lintel_i18n::UiText;
use lintel_widgets::button::{Button, ButtonVariant};
use lintel_widgets::progress::ProgressBar;

use super::parts::Ground;
use crate::app::Platen;
use crate::backend::State;
use crate::i18n::{keys, ui};
use crate::msg::Msg;
use crate::scanner::states::{self, Action};

/// The panel for the scanner's state, or `None` when it is ready.
pub fn panel(app: &Platen) -> Option<Element<Msg>> {
	let panel = states::panel(app.state)?;
	let scanner = app.scanner_name().unwrap_or_default();
	let title = states::title(&panel, &scanner);
	let mut parts: Vec<Element<Msg>> = vec![
		Element::from(
			Label::new(title.clone())
				.style("app-subheading")
				.tone(LabelTone::Bright),
		)
		.max_width(Dim::Px(320.0))
		.shrink(1.0),
	];
	if let Some(body) = panel.body {
		parts.push(
			Element::from(Label::new(ui(body)).tone(LabelTone::Secondary))
				.max_width(Dim::Px(320.0))
				.shrink(1.0),
		);
	}
	if matches!(app.state, State::Searching | State::Opening) {
		parts.push(
			Element::from(
				ProgressBar::indeterminate(ui(keys::PLATEN_STATE_SEARCHING_TITLE))
					.clocked()
					.show_label(false),
			)
			.width(Dim::Px(240.0)),
		);
	}
	if !panel.actions.is_empty() {
		parts.push(
			row(panel
				.actions
				.iter()
				.enumerate()
				.map(|(index, action)| action_button(*action, index == 0)))
			.gap(Space::S2)
			.align(Align::Center),
		);
	}
	let (width, height) = app.glass_mm();
	Some(stack([
		Element::from(Ground::new(
			ui(keys::PLATEN_PREVIEW_CANVAS_NAME),
			width / height,
		)),
		column([Element::new(Named { name: title })
			.child(column(parts).gap(Space::S3).align(Align::Center))])
		.align(Align::Center)
		.justify(Justify::Center)
		.padding(Padding::all(Space::S6)),
	]))
}

fn action_button(action: Action, first: bool) -> Element<Msg> {
	let mut button = Button::new(action.label()).on_press(action.message());
	if first {
		button = button.variant(ButtonVariant::Primary);
	}
	button.into()
}

/// A group in the accessibility tree named for the panel's headline, so the state is found by name.
struct Named {
	name: UiText,
}

impl<Msg: 'static> Widget<Msg> for Named {
	fn access(&self, _cx: &AccessCx<'_>) -> Option<Access> {
		let mut node = Node::new(Role::Group);
		node.set_label(self.name.resolve());
		Some(Access::new(node))
	}
}
