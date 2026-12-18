// The one state panel: centred text over the preview's ground, used by every state that has no picture to show.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! No scanner, denied, offline, busy, the preview that failed, the empty Items view and the feeder before its first page
//! all use [`state_panel`] (P21): everything centred, 420 px at the widest, 8 px between lines and 16 px above the buttons.
//! Lintel's `Label` draws start-aligned, so the text here is [`Centred`], a label that centres its lines.

use accesskit::{Node, Role};
use lintel_core::element::Element;
use lintel_core::geometry::Size;
use lintel_core::layout::{Align, Dim, Justify, Padding, Space, column, row, stack};
use lintel_core::reference::LabelTone;
use lintel_core::widget::{Access, AccessCx, Bounds, MeasureCx, PaintCx, TextAlign, Widget};
use lintel_i18n::UiText;
use lintel_tokens::Rgba;

use super::parts::Ground;
use crate::msg::Msg;

/// The panel's widest line, in logical pixels.
pub const MAX_WIDTH: f32 = 420.0;

/// Text whose lines are centred in the box it is given.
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

	fn colour(&self, cx: &PaintCx<'_>) -> Rgba {
		let theme = cx.theme();
		match self.tone {
			LabelTone::Primary => theme.text.primary,
			LabelTone::Secondary => theme.text.secondary,
			LabelTone::Muted => theme.text.muted,
			LabelTone::Bright => theme.text.bright,
			LabelTone::Error => theme.status.error,
		}
	}
}

impl From<Centred> for Element<Msg> {
	fn from(text: Centred) -> Self {
		Element::new(text).max_width(Dim::Px(MAX_WIDTH)).shrink(1.0)
	}
}

/// Greedy word wrap into lines no wider than `max` by `width_of` (a measuring closure). Lintel's text layout aligns every line
/// of a paragraph to the start, so a centred paragraph is laid out here a line at a time (`docs/lintel-gaps.md`).
fn lines(text: &str, max: f64, width_of: impl Fn(&str) -> f64) -> Vec<String> {
	let mut out: Vec<String> = Vec::new();
	let mut line = String::new();
	for word in text.split_whitespace() {
		let candidate = if line.is_empty() {
			word.to_string()
		} else {
			format!("{line} {word}")
		};
		if !line.is_empty() && width_of(&candidate) > max {
			out.push(std::mem::take(&mut line));
			line = word.to_string();
		} else {
			line = candidate;
		}
	}
	if !line.is_empty() {
		out.push(line);
	}
	out
}

impl<Msg: 'static> Widget<Msg> for Centred {
	fn measure(&self, cx: &MeasureCx<'_>, bounds: Bounds) -> Size {
		let style = cx.text_style(self.token);
		let text = self.text.resolve();
		let max = if bounds.min_content {
			0.0
		} else {
			bounds.max_width.map_or(f64::INFINITY, f64::from)
		};
		let one = |line: &str| cx.measure_text(line, &style, None);
		let lines = lines(&text, max, |line| one(line).width);
		let height = one("Ag").height;
		let width = lines
			.iter()
			.map(|line| one(line).width)
			.fold(0.0_f64, f64::max);
		Size::new(width, height * lines.len().max(1) as f64)
	}

	fn paint(&self, cx: &mut PaintCx<'_>) {
		let style = cx.text_style(self.token);
		let colour = self.colour(cx);
		let rect = cx.rect();
		let text = self.text.resolve();
		let (lines, height) = {
			let one = |line: &str| cx.measure_text(line, &style, None);
			(
				lines(&text, rect.width() + 0.5, |line| one(line).width),
				one("Ag").height,
			)
		};
		for (index, line) in lines.iter().enumerate() {
			let top = rect.y0 + height * index as f64;
			let area = lintel_core::geometry::Rect::new(rect.x0, top, rect.x1, top + height);
			cx.draw_text(line, &style, area, colour, TextAlign::Center);
		}
	}

	fn access(&self, _cx: &AccessCx<'_>) -> Option<Access> {
		let mut node = Node::new(Role::Label);
		node.set_label(self.text.resolve());
		Some(Access::new(node))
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
