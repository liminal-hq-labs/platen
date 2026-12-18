// The one state panel: centred text over the preview's ground, used by every state that has no picture to show.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! No scanner, denied, offline, busy, the preview that failed, the empty Items view and the feeder before its first page
//! all use [`state_panel`] (P21): everything centred, 420 px at the widest, 8 px between lines and 16 px above the buttons.
//! The text here is [`Centred`], a Lintel `Label` that centres every line of a wrapped paragraph.

use accesskit::{Node, Role};
use lintel_core::element::Element;
use lintel_core::layout::{Align, Dim, Justify, Padding, Space, column, row, stack};
use lintel_core::reference::{Label, LabelTone};
use lintel_core::widget::{Access, AccessCx, TextAlign, Widget};
use lintel_i18n::UiText;

use super::parts::Ground;
use crate::msg::Msg;

/// The panel's widest line, in logical pixels.
pub const MAX_WIDTH: f32 = 420.0;

/// Text whose lines are centred in the box it is given: Lintel's `Label` with `align(TextAlign::Center)`, which places every
/// line of a wrapped paragraph (G-PLT-31c, resolved by UIK-407; PLT-397). It was a widget of Platen's own that wrapped and
/// centred a line at a time.
pub struct Centred {
	text: UiText,
	token: &'static str,
	tone: LabelTone,
}

impl Centred {
	/// Centred text in the base style, secondary colour.
	pub fn new(text: UiText) -> Centred {
		Centred {
			text,
			token: "ui-base",
			tone: LabelTone::Secondary,
		}
	}

	/// The text style token.
	#[must_use]
	pub fn style(mut self, token: &'static str) -> Centred {
		self.token = token;
		self
	}

	/// The text colour.
	#[must_use]
	pub fn tone(mut self, tone: LabelTone) -> Centred {
		self.tone = tone;
		self
	}
}

impl From<Centred> for Element<Msg> {
	fn from(text: Centred) -> Self {
		Element::from(
			Label::new(text.text)
				.style(text.token)
				.tone(text.tone)
				.align(TextAlign::Center),
		)
		.max_width(Dim::Px(MAX_WIDTH))
		.shrink(1.0)
	}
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

/// The panel's content: the headline, the lines under it, then the buttons 16 px below the last line.
pub fn content(
	title: UiText,
	lines: Vec<Element<Msg>>,
	buttons: Vec<Element<Msg>>,
) -> Element<Msg> {
	let mut parts: Vec<Element<Msg>> = vec![
		Centred::new(title.clone())
			.style("app-subheading")
			.tone(LabelTone::Bright)
			.into(),
	];
	parts.extend(lines);
	if !buttons.is_empty() {
		// The column's 8 px gap and 8 px of padding make the 16 px above the buttons.
		parts.push(
			column([row(buttons).gap(Space::S2).align(Align::Center)])
				.padding(Padding {
					top: Space::S2,
					..Padding::default()
				})
				.align(Align::Center),
		);
	}
	column([Element::new(Named { name: title })
		.child(column(parts).gap(Space::S2).align(Align::Center))])
	.align(Align::Center)
	.justify(Justify::Center)
	.padding(Padding::all(Space::S6))
}

/// A body line in the panel.
pub fn line(text: UiText) -> Element<Msg> {
	Centred::new(text).into()
}

/// The panel over the preview's ground with no glass outline: there is no glass to show proportions for.
pub fn bare(name: UiText, content: Element<Msg>) -> Element<Msg> {
	stack([Element::from(Ground::new(name, 1.0).bare()), content])
}

/// The panel over the ground with the glass drawn, for a state of a scanner that is there.
pub fn on_glass(name: UiText, aspect: f64, content: Element<Msg>) -> Element<Msg> {
	stack([Element::from(Ground::new(name, aspect)), content])
}
