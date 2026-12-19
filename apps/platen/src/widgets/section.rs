// The settings column's folding heading: chevron in the gutter, title and a muted summary on one 32 px line.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The column's own disclosure section (PLT-350 to PLT-352), standing in for Lintel's `section` (`docs/lintel-gaps.md`,
//! G5, "Section draws its body 24 px in and its summary under the title"). It differs from Lintel's in three ways, all from
//! the design review (P2, P3):
//!
//! - **Flush body.** The body starts at the column's own padding (16 px), the same edge as the header's controls. Only the
//!   12 px chevron hangs in the gutter to the start side of that edge.
//! - **One line.** The heading is 32 px high: chevron, an optional leading chip, the title in the bright text colour and,
//!   while the section is folded, the muted summary at the end of the line. A summary that does not fit ends in an
//!   ellipsis; the title never wraps.
//! - **Sub-headings.** [`Fold::sub`] draws the same row in the secondary text colour for a fold inside a section (the
//!   Adjustments "Corrections" grid).
//!
//! Keys, accessibility and the toggling click are Lintel's: the heading is a Tab stop and a button named by its title that
//! says whether it is expanded (the summary is its description); Enter and Space toggle; a trailing control is a Tab stop
//! of its own and a click on it does not toggle.

use std::rc::Rc;

use accesskit::{Action, Node, Role};
use lintel_core::cursor::{CursorCx, CursorShape};
use lintel_core::element::Element;
use lintel_core::event::{Key, PointerButton, WidgetEvent};
use lintel_core::geometry::{BezPath, Point, Size};
use lintel_core::layout::{Align, Dim, Padding, Space, column, row};
use lintel_core::widget::{
	Access, AccessCx, Bounds, EventCx, MeasureCx, PaintCx, TextAlign, Widget,
};
use lintel_i18n::UiText;
use lintel_scene::Shape;
use lintel_tokens::Theme;

/// The heading's height.
pub const HEADING_HEIGHT: f32 = 32.0;
/// The chevron's box and the width of the gutter it hangs in.
const CHEVRON: f64 = 12.0;
const GUTTER: f32 = 16.0;
/// The mark that ends a shortened text.
const ELLIPSIS: &str = "\u{2026}"; // check-i18n: allow

type Toggle<Msg> = Rc<dyn Fn(bool) -> Msg>;

/// Which text colour a line takes.
#[derive(Copy, Clone, PartialEq, Eq)]
enum Tone {
	Bright,
	Secondary,
	Muted,
}

/// One line of text that ends in an ellipsis instead of wrapping.
struct Line {
	text: UiText,
	style: &'static str,
	tone: Tone,
	/// Draw at the end of the line's box (the summary), not the start.
	at_end: bool,
}

impl Line {
	fn element<Msg: 'static>(self) -> Element<Msg> {
		Element::new(self)
	}
}

impl<Msg: 'static> Widget<Msg> for Line {
	fn measure(&self, cx: &MeasureCx<'_>, bounds: Bounds) -> Size {
		let style = cx.text_style(self.style);
		let one = cx.measure_text(&self.text.resolve(), &style, None);
		if bounds.min_content {
			return Size::new(0.0, one.height);
		}
		one
	}

	fn paint(&self, cx: &mut PaintCx<'_>) {
		let style = cx.text_style(self.style);
		let rect = cx.rect();
		let (shown, _) = ellipsise(cx, &self.text.resolve(), &style, rect.width());
		let theme = cx.theme();
		let colour = match self.tone {
			Tone::Bright => theme.text.bright,
			Tone::Secondary => theme.text.secondary,
			Tone::Muted => theme.text.muted,
		};
		let align = if self.at_end {
			TextAlign::End
		} else {
			TextAlign::Start
		};
		cx.draw_text(&shown, &style, rect, colour, align);
	}

	fn hit_testable(&self) -> bool {
		false
	}
}

/// `text` shortened at a character to fit `max_width` with an ellipsis, and its width. A text that fits comes back whole.
fn ellipsise(
	cx: &PaintCx<'_>,
	text: &str,
	style: &lintel_core::text_measure::TextStyle,
	max_width: f64,
) -> (String, f64) {
	let width_of = |candidate: &str| cx.measure_text(candidate, style, None).width;
	let whole = width_of(text);
	if whole <= max_width + 0.01 {
		return (text.to_string(), whole);
	}
	let ends: Vec<usize> = text
		.char_indices()
		.map(|(at, ch)| at + ch.len_utf8())
		.collect();
	let (mut low, mut high) = (0, ends.len());
	while low < high {
		let middle = (low + high).div_ceil(2);
		let candidate = format!("{}{ELLIPSIS}", text[..ends[middle - 1]].trim_end());
		if width_of(&candidate) <= max_width {
			low = middle;
		} else {
			high = middle - 1;
		}
	}
	let kept = if low == 0 {
		""
	} else {
		text[..ends[low - 1]].trim_end()
	};
	let shortened = format!("{kept}{ELLIPSIS}");
	let width = width_of(&shortened);
	(shortened, width)
}

/// The heading: a button holding the chevron, the leading element, the title and the summary.
struct Heading<Msg> {
	title: UiText,
	description: Option<UiText>,
	open: bool,
	on_toggle: Toggle<Msg>,
}

impl<Msg: 'static> Heading<Msg> {
	fn toggle(&self, cx: &mut EventCx<'_, Msg>) {
		cx.emit((self.on_toggle)(!self.open));
		cx.consume();
	}
}

impl<Msg: 'static> Widget<Msg> for Heading<Msg> {
	fn cursor(&self, _cx: &CursorCx<'_>, _pos: Point) -> Option<CursorShape> {
		Some(CursorShape::Pointer)
	}

	fn paint(&self, cx: &mut PaintCx<'_>) {
		let interaction = cx.interaction();
		if interaction.hovered && !interaction.disabled {
			let wash = if interaction.pressed {
				cx.theme().surface.hover_strong
			} else {
				cx.theme().surface.hover
			};
			let radius = f64::from(cx.theme().radius.sm);
			let rect = cx.rect();
			cx.fill(Shape::rounded(rect, radius), wash);
		}
	}

	fn event(&self, cx: &mut EventCx<'_, Msg>, event: &WidgetEvent) {
		match event {
			WidgetEvent::PointerDown {
				button: PointerButton::Primary,
				..
			} => cx.consume(),
			WidgetEvent::Click {
				button: PointerButton::Primary,
				..
			} => self.toggle(cx),
			WidgetEvent::Key(key)
				if key.pressed
					&& !key.repeat && !key.modifiers.ctrl
					&& !key.modifiers.alt
					&& matches!(key.key, Key::Space | Key::Enter) =>
			{
				self.toggle(cx);
			}
			_ => {}
		}
	}

	fn access(&self, _cx: &AccessCx<'_>) -> Option<Access> {
		let mut node = Node::new(Role::Button);
		node.set_label(self.title.resolve());
		node.set_expanded(self.open);
		if let Some(description) = &self.description {
			node.set_description(description.resolve());
		}
		node.add_action(Action::Click);
		Some(Access::new(node))
	}

	fn focusable(&self) -> bool {
		true
	}

	fn focus_radius(&self, theme: &Theme) -> f32 {
		theme.radius.sm
	}
}

/// The chevron: 12 px, centred in the 16 px gutter.
struct Chevron {
	open: bool,
}

impl<Msg: 'static> Widget<Msg> for Chevron {
	fn measure(&self, _cx: &MeasureCx<'_>, _bounds: Bounds) -> Size {
		Size::new(f64::from(GUTTER), CHEVRON)
	}

	fn paint(&self, cx: &mut PaintCx<'_>) {
		let rect = cx.rect();
		let (x, y) = (
			rect.x0 + (rect.width() - CHEVRON) / 2.0,
			rect.y0 + (rect.height() - CHEVRON) / 2.0,
		);
		let (arm, depth) = (CHEVRON / 4.0, CHEVRON / 4.0);
		let mut path = BezPath::new();
		if self.open {
			path.move_to((x + CHEVRON / 2.0 - arm, y + CHEVRON / 2.0 - depth / 2.0));
			path.line_to((x + CHEVRON / 2.0, y + CHEVRON / 2.0 + depth / 2.0));
			path.line_to((x + CHEVRON / 2.0 + arm, y + CHEVRON / 2.0 - depth / 2.0));
		} else {
			let (tail, tip) = if cx.is_rtl() {
				(
					x + CHEVRON / 2.0 + depth / 2.0,
					x + CHEVRON / 2.0 - depth / 2.0,
				)
			} else {
				(
					x + CHEVRON / 2.0 - depth / 2.0,
					x + CHEVRON / 2.0 + depth / 2.0,
				)
			};
			path.move_to((tail, y + CHEVRON / 2.0 - arm));
			path.line_to((tip, y + CHEVRON / 2.0));
			path.line_to((tail, y + CHEVRON / 2.0 + arm));
		}
		let colour = cx.theme().text.secondary;
		cx.stroke(path, 1.5, colour);
	}

	fn hit_testable(&self) -> bool {
		false
	}
}

/// The body: a group named by the section's title.
struct Body {
	title: UiText,
}

impl<Msg: 'static> Widget<Msg> for Body {
	fn access(&self, _cx: &AccessCx<'_>) -> Option<Access> {
		let mut node = Node::new(Role::Group);
		node.set_label(self.title.resolve());
		Some(Access::new(node))
	}
}

/// A folding section; build it with [`fold`] and turn it into an element.
pub struct Fold<Msg> {
	title: UiText,
	open: bool,
	on_toggle: Toggle<Msg>,
	body: Element<Msg>,
	leading: Option<Element<Msg>>,
	trailing: Option<Element<Msg>>,
	summary: Option<UiText>,
	sub: bool,
}

/// A section titled `title`, showing `body` while `open`. `on_toggle` receives the open state the person asked for.
pub fn fold<Msg: 'static>(
	title: UiText,
	open: bool,
	on_toggle: impl Fn(bool) -> Msg + 'static,
	body: Element<Msg>,
) -> Fold<Msg> {
	Fold {
		title,
		open,
		on_toggle: Rc::new(on_toggle),
		body,
		leading: None,
		trailing: None,
		summary: None,
		sub: false,
	}
}

impl<Msg: 'static> Fold<Msg> {
	/// An element after the chevron and before the title, such as a selection chip.
	pub fn leading(mut self, element: Element<Msg>) -> Self {
		self.leading = Some(element);
		self
	}

	/// An element at the end of the heading row: its own Tab stop; a click on it does not toggle.
	pub fn trailing(mut self, element: Element<Msg>) -> Self {
		self.trailing = Some(element);
		self
	}

	/// The muted text at the end of the heading while the section is folded.
	pub fn summary(mut self, text: UiText) -> Self {
		self.summary = Some(text);
		self
	}

	/// A fold inside a section: the title in the secondary colour and the body flush with it (no extra indent).
	#[allow(clippy::should_implement_trait)] // A builder flag, not subtraction; `.sub(true)` reads as the fold it makes.
	pub fn sub(mut self, sub: bool) -> Self {
		self.sub = sub;
		self
	}
}

impl<Msg: 'static> From<Fold<Msg>> for Element<Msg> {
	fn from(fold: Fold<Msg>) -> Self {
		let Fold {
			title,
			open,
			on_toggle,
			body,
			leading,
			trailing,
			summary,
			sub,
		} = fold;
		let summary = summary.filter(|_| !open);
		let mut parts = vec![
			Element::new(Chevron { open })
				.width(Dim::Px(GUTTER))
				.shrink(0.0)
				.key("chevron"),
		];
		if let Some(leading) = leading {
			parts.push(
				column([leading])
					.padding(Padding {
						end: Space::S2,
						..Padding::default()
					})
					.align_self(Align::Center)
					.shrink(0.0)
					.key("leading"),
			);
		}
		parts.push(
			Line {
				text: title.clone(),
				style: "ui-base",
				tone: if sub { Tone::Secondary } else { Tone::Bright },
				at_end: false,
			}
			.element()
			.shrink(0.0)
			.key("title"),
		);
		let description = summary.clone();
		parts.push(match summary {
			Some(text) => Line {
				text,
				style: "ui-sm",
				tone: Tone::Muted,
				at_end: true,
			}
			.element()
			.grow(1.0)
			.min_width(Dim::Px(0.0))
			.key("summary"),
			None => row([]).grow(1.0).key("summary"),
		});
		let heading = Element::new(Heading {
			title: title.clone(),
			description,
			open,
			on_toggle,
		})
		.children(parts)
		.align(Align::Center)
		.padding(Padding {
			start: Space::None,
			end: Space::S2,
			top: Space::S1,
			bottom: Space::S1,
		})
		.min_height(Dim::Px(HEADING_HEIGHT))
		.min_width(Dim::Px(0.0))
		.grow(1.0)
		.key("heading");
		let mut heading_row = vec![heading];
		if let Some(trailing) = trailing {
			heading_row.push(
				trailing
					.align_self(Align::Center)
					.shrink(0.0)
					.key("trailing"),
			);
		}
		let mut stack = vec![
			row(heading_row)
				.gap(Space::S1)
				.padding(Padding {
					start: Space::None,
					end: Space::S4,
					top: Space::None,
					bottom: Space::None,
				})
				.key("row"),
		];
		if open {
			stack.push(
				Element::new(Body { title })
					.child(body.grow(1.0).min_width(Dim::Px(0.0)))
					.padding(Padding {
						start: if sub { Space::None } else { Space::S4 },
						end: if sub { Space::None } else { Space::S4 },
						top: Space::S1,
						bottom: if sub { Space::S1 } else { Space::S3 },
					})
					.key("body"),
			);
		}
		column(stack)
	}
}
