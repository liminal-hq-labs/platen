// App-local building blocks: a painted surface, a status dot, the collapsible section header and the preview ground.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! App-local building blocks the static layout needs and Lintel lacks (`docs/lintel-gaps.md`): [`panel`] puts a theme
//! role behind a child, [`Dot`] is the status dot, [`SectionHeader`] is the collapsible section's heading, and
//! [`Ground`] draws the preview surround and the glass. Every colour is a theme role.

use accesskit::{Action, Node, Role};
use lintel_core::cursor::{CursorCx, CursorShape};
use lintel_core::element::Element;
use lintel_core::event::{Key, PointerButton, WidgetEvent};
use lintel_core::geometry::{BezPath, Point, Rect, Size};
use lintel_core::layout::stack;
use lintel_core::widget::{
	Access, AccessCx, Bounds, EventCx, MeasureCx, PaintCx, TextAlign, Widget,
};
use lintel_i18n::UiText;
use lintel_scene::Shape;
use lintel_tokens::{Rgba, Scheme, Theme};
use lintel_widgets::button::paint_glyph;
use lintel_widgets::ribbon::RibbonIcon;

/// The width of a hairline, in logical pixels.
const HAIRLINE: f64 = 1.0;

/// Which theme role fills a [`Fill`].
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Surface {
	/// `bg-sidebar`: the settings column.
	Sidebar,
	/// `bg-app`: the window's ground.
	App,
	/// `bg-panel`: the tool strip and readout.
	Panel,
}

impl Surface {
	fn colour(self, theme: &Theme) -> Rgba {
		match self {
			Surface::Sidebar => theme.surface.sidebar,
			Surface::App => theme.surface.app,
			Surface::Panel => theme.surface.panel,
		}
	}
}

/// A flat fill behind a sibling, with an optional hairline on one edge.
struct Fill {
	role: Surface,
	/// A hairline on the edge facing the content: `Some(true)` at the end side, `Some(false)` at the start side.
	edge: Option<bool>,
	/// A hairline along the top (`Some(true)`) or bottom (`Some(false)`) edge.
	rule: Option<bool>,
}

impl<Msg: 'static> Widget<Msg> for Fill {
	fn measure(&self, _cx: &MeasureCx<'_>, _bounds: Bounds) -> Size {
		Size::ZERO
	}

	fn paint(&self, cx: &mut PaintCx<'_>) {
		let rect = cx.rect();
		let fill = self.role.colour(cx.theme());
		cx.fill(rect, fill);
		let line = cx.theme().border.subtle;
		if let Some(end) = self.edge {
			let on_right = end != cx.is_rtl();
			let bar = if on_right {
				Rect::new(rect.x1 - HAIRLINE, rect.y0, rect.x1, rect.y1)
			} else {
				Rect::new(rect.x0, rect.y0, rect.x0 + HAIRLINE, rect.y1)
			};
			cx.fill(bar, line);
		}
		if let Some(top) = self.rule {
			let bar = if top {
				Rect::new(rect.x0, rect.y0, rect.x1, rect.y0 + HAIRLINE)
			} else {
				Rect::new(rect.x0, rect.y1 - HAIRLINE, rect.x1, rect.y1)
			};
			cx.fill(bar, line);
		}
	}

	fn hit_testable(&self) -> bool {
		false
	}
}

/// `child` on a flat `role` fill.
pub fn panel<Msg: 'static>(role: Surface, child: Element<Msg>) -> Element<Msg> {
	stack([
		Element::new(Fill {
			role,
			edge: None,
			rule: None,
		}),
		child,
	])
}

/// `child` on a flat `role` fill with a hairline on its end edge (the side that faces the content).
pub fn panel_edged<Msg: 'static>(role: Surface, child: Element<Msg>) -> Element<Msg> {
	stack([
		Element::new(Fill {
			role,
			edge: Some(true),
			rule: None,
		}),
		child,
	])
}

/// `child` on a flat `role` fill with a hairline along its top (`true`) or bottom (`false`) edge.
pub fn panel_ruled<Msg: 'static>(role: Surface, top: bool, child: Element<Msg>) -> Element<Msg> {
	stack([
		Element::new(Fill {
			role,
			edge: None,
			rule: Some(top),
		}),
		child,
	])
}

/// The state a status dot shows. The dot is always paired with text (never colour alone).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Dot {
	/// Green: the scanner is ready.
	Ready,
	/// Amber: the scanner is busy or being opened.
	Busy,
	/// Red: the scanner cannot be reached.
	Offline,
	/// Muted: there is no scanner.
	Idle,
}

/// The dot's diameter, 6 px (`docs/ui.md`, H1).
const DOT: f32 = 6.0;

impl<Msg: 'static> From<Dot> for Element<Msg> {
	fn from(dot: Dot) -> Self {
		Element::new(dot)
			.width(lintel_core::layout::Dim::Px(DOT))
			.height(lintel_core::layout::Dim::Px(DOT))
			.shrink(0.0)
	}
}

impl<Msg: 'static> Widget<Msg> for Dot {
	fn measure(&self, _cx: &MeasureCx<'_>, _bounds: Bounds) -> Size {
		Size::new(f64::from(DOT), f64::from(DOT))
	}

	fn paint(&self, cx: &mut PaintCx<'_>) {
		let rect = cx.rect();
		let colour = match self {
			Dot::Ready => cx.theme().status.success,
			Dot::Busy => cx.theme().status.warning,
			Dot::Offline => cx.theme().status.error,
			Dot::Idle => cx.theme().text.muted,
		};
		cx.fill(Shape::rounded(rect, rect.width() / 2.0), colour);
	}

	fn hit_testable(&self) -> bool {
		false
	}
}

/// A section's heading: a chevron and the title, one Tab stop, announced as collapsed or expanded.
pub struct SectionHeader<Msg> {
	title: UiText,
	open: bool,
	on_toggle: Msg,
}

impl<Msg: Clone + 'static> SectionHeader<Msg> {
	/// A heading titled `title`, open or closed, that sends `on_toggle` when pressed.
	pub fn new(title: UiText, open: bool, on_toggle: Msg) -> SectionHeader<Msg> {
		SectionHeader {
			title,
			open,
			on_toggle,
		}
	}
}

impl<Msg: Clone + 'static> From<SectionHeader<Msg>> for Element<Msg> {
	fn from(header: SectionHeader<Msg>) -> Self {
		Element::new(header)
	}
}

/// The section heading's height and the width its chevron takes.
const HEADER_HEIGHT: f64 = 28.0;
const CHEVRON_SLOT: f64 = 20.0;

impl<Msg: Clone + 'static> Widget<Msg> for SectionHeader<Msg> {
	fn cursor(&self, _cx: &CursorCx<'_>, _pos: Point) -> Option<CursorShape> {
		Some(CursorShape::Pointer)
	}

	fn measure(&self, cx: &MeasureCx<'_>, bounds: Bounds) -> Size {
		let style = cx.text_style("ui-base");
		let room = bounds
			.max_width
			.map(|width| (width - CHEVRON_SLOT as f32).max(0.0));
		let text = cx.measure_text(&self.title.resolve(), &style, room);
		Size::new(text.width + CHEVRON_SLOT, text.height.max(HEADER_HEIGHT))
	}

	fn paint(&self, cx: &mut PaintCx<'_>) {
		let rect = cx.rect();
		let rtl = cx.is_rtl();
		let interaction = cx.interaction();
		if interaction.hovered && !interaction.disabled {
			let hover = cx.theme().surface.hover;
			cx.fill(Shape::rounded(rect, f64::from(cx.theme().radius.md)), hover);
		}
		let ink = cx.theme().text.secondary;
		// The chevron: down when open, towards the start side when closed.
		let (cx0, cy) = (
			if rtl {
				rect.x1 - CHEVRON_SLOT / 2.0 - 2.0
			} else {
				rect.x0 + CHEVRON_SLOT / 2.0 + 2.0
			},
			(rect.y0 + rect.y1) / 2.0,
		);
		let mut path = BezPath::new();
		if self.open {
			path.move_to((cx0 - 4.0, cy - 2.0));
			path.line_to((cx0 + 4.0, cy - 2.0));
			path.line_to((cx0, cy + 3.0));
		} else if rtl {
			path.move_to((cx0 + 2.0, cy - 4.0));
			path.line_to((cx0 + 2.0, cy + 4.0));
			path.line_to((cx0 - 3.0, cy));
		} else {
			path.move_to((cx0 - 2.0, cy - 4.0));
			path.line_to((cx0 - 2.0, cy + 4.0));
			path.line_to((cx0 + 3.0, cy));
		}
		path.close_path();
		cx.fill(path, ink);
		let mut style = cx.text_style("ui-base");
		style.weight = 600;
		let text_area = if rtl {
			Rect::new(rect.x0, rect.y0, rect.x1 - CHEVRON_SLOT - 4.0, rect.y1)
		} else {
			Rect::new(rect.x0 + CHEVRON_SLOT + 4.0, rect.y0, rect.x1, rect.y1)
		};
		let bright = cx.theme().text.bright;
		cx.draw_text(
			&self.title.resolve(),
			&style,
			text_area,
			bright,
			TextAlign::Start,
		);
	}

	fn event(&self, cx: &mut EventCx<'_, Msg>, event: &WidgetEvent) {
		if is_press(cx, event) {
			cx.emit(self.on_toggle.clone());
			cx.consume();
		}
	}

	fn access(&self, _cx: &AccessCx<'_>) -> Option<Access> {
		let mut node = Node::new(Role::Button);
		node.set_label(self.title.resolve());
		node.set_expanded(self.open);
		node.add_action(Action::Click);
		Some(Access::new(node))
	}

	fn focusable(&self) -> bool {
		true
	}

	fn focus_radius(&self, theme: &Theme) -> f32 {
		theme.radius.md
	}
}

/// The preview's ground: a neutral surround with the glass drawn as a rectangle in the device's proportions, centred.
/// It is a group named "Preview" in the accessibility tree.
pub struct Ground {
	name: UiText,
	/// The glass's width over its height.
	aspect: f64,
	/// Draw the glass's rectangle (not for a state with no glass: no scanner, a feeder).
	glass: bool,
}

impl Ground {
	/// A ground named `name` with the glass at `aspect` (width over height).
	pub fn new(name: UiText, aspect: f64) -> Ground {
		Ground {
			name,
			aspect,
			glass: true,
		}
	}

	/// The same ground with no glass drawn on it.
	#[must_use]
	pub fn bare(mut self) -> Ground {
		self.glass = false;
		self
	}

	/// The glass's rectangle inside `area`: as large as fits with a margin, centred.
	pub fn glass(area: Rect, aspect: f64) -> Rect {
		let margin = 24.0;
		let room_w = (area.width() - margin * 2.0).max(8.0);
		let room_h = (area.height() - margin * 2.0).max(8.0);
		let (w, h) = if room_w / room_h > aspect {
			(room_h * aspect, room_h)
		} else {
			(room_w, room_w / aspect)
		};
		let (x, y) = (
			area.x0 + (area.width() - w) / 2.0,
			area.y0 + (area.height() - h) / 2.0,
		);
		Rect::new(x, y, x + w, y + h)
	}
}

impl<Msg: 'static> From<Ground> for Element<Msg> {
	fn from(ground: Ground) -> Self {
		Element::new(ground)
	}
}

impl<Msg: 'static> Widget<Msg> for Ground {
	fn measure(&self, _cx: &MeasureCx<'_>, _bounds: Bounds) -> Size {
		Size::ZERO
	}

	fn paint(&self, cx: &mut PaintCx<'_>) {
		let rect = cx.rect();
		let theme = cx.theme();
		// Neutral in every theme so colour judgments are not skewed: the app ground in dark themes, a mid neutral from the
		// panel family in light themes. The glass is the deepest well in dark themes and the raised layer in light ones.
		let (surround, glass) = match theme.scheme {
			Scheme::Dark => (theme.surface.app, theme.surface.deep),
			_ => (theme.surface.deep, theme.surface.raised),
		};
		let edge = theme.border.default;
		cx.fill(rect, surround);
		if !self.glass {
			return;
		}
		let glass_rect = Ground::glass(rect, self.aspect);
		cx.fill(glass_rect, glass);
		cx.stroke(
			glass_rect.inflate(-HAIRLINE / 2.0, -HAIRLINE / 2.0),
			HAIRLINE,
			edge,
		);
	}

	fn hit_testable(&self) -> bool {
		false
	}

	fn access(&self, _cx: &AccessCx<'_>) -> Option<Access> {
		let mut node = Node::new(Role::Group);
		node.set_label(self.name.resolve());
		Some(Access::new(node))
	}
}

/// What a tool button shows: a glyph from the catalogue, or a small drawing for the ones the bundled font cannot show.
#[derive(Clone, Debug)]
pub enum Mark {
	/// A glyph, drawn as text.
	Glyph(UiText),
	/// A plus.
	Plus,
	/// A minus.
	Minus,
	/// A cross.
	Cross,
	/// Two crosses.
	CrossAll,
	/// Two overlapping squares.
	Duplicate,
	/// A square held by four corner brackets.
	Frame,
	/// One of Lintel's 16 px glyphs.
	Icon(RibbonIcon),
	/// Lintel's bin with a second one behind it, for "all of them".
	IconAll(RibbonIcon),
}

/// A small square button with a mark, for the preview's tool strip. Named by its action, never by its mark.
pub struct ToolButton<Msg> {
	mark: Mark,
	name: UiText,
	on_press: Msg,
	pressed: bool,
}

impl<Msg: Clone + 'static> ToolButton<Msg> {
	/// A tool button drawn with `mark` and named `name`, sending `on_press`.
	pub fn new(mark: Mark, name: UiText, on_press: Msg) -> ToolButton<Msg> {
		ToolButton {
			mark,
			name,
			on_press,
			pressed: false,
		}
	}

	/// Whether the button is a toggle that is on.
	#[must_use]
	pub fn on(mut self, on: bool) -> ToolButton<Msg> {
		self.pressed = on;
		self
	}
}

impl<Msg: Clone + 'static> From<ToolButton<Msg>> for Element<Msg> {
	fn from(button: ToolButton<Msg>) -> Self {
		Element::new(button).shrink(0.0)
	}
}

/// The tool button's side.
const TOOL_SIDE: f64 = 28.0;

impl<Msg: Clone + 'static> Widget<Msg> for ToolButton<Msg> {
	fn cursor(&self, _cx: &CursorCx<'_>, _pos: Point) -> Option<CursorShape> {
		Some(CursorShape::Pointer)
	}

	fn measure(&self, _cx: &MeasureCx<'_>, _bounds: Bounds) -> Size {
		Size::new(TOOL_SIDE, TOOL_SIDE)
	}

	fn paint(&self, cx: &mut PaintCx<'_>) {
		let rect = cx.rect();
		let interaction = cx.interaction();
		let theme = cx.theme();
		let radius = f64::from(theme.radius.md);
		let fill = if interaction.disabled {
			None
		} else if interaction.pressed && interaction.hovered {
			Some(theme.surface.hover_strong)
		} else if interaction.hovered {
			Some(theme.surface.hover)
		} else if self.pressed {
			Some(theme.surface.hover_strong)
		} else {
			None
		};
		let ink = if interaction.disabled {
			theme.text.muted
		} else {
			theme.text.primary
		};
		if let Some(fill) = fill {
			cx.fill(Shape::rounded(rect, radius), fill);
		}
		self.paint_mark(cx, rect, ink);
	}

	fn event(&self, cx: &mut EventCx<'_, Msg>, event: &WidgetEvent) {
		if is_press(cx, event) {
			cx.emit(self.on_press.clone());
			cx.consume();
		}
	}

	fn access(&self, _cx: &AccessCx<'_>) -> Option<Access> {
		let mut node = Node::new(Role::Button);
		node.set_label(self.name.resolve());
		if self.pressed {
			node.set_toggled(accesskit::Toggled::True);
		}
		node.add_action(Action::Click);
		Some(Access::new(node))
	}

	fn focusable(&self) -> bool {
		true
	}

	fn focus_radius(&self, theme: &Theme) -> f32 {
		theme.radius.md
	}
}

/// Whether `event` is a press of a button: a click, or Space or Enter. A pointer-down is taken so the click follows.
fn is_press<Msg>(cx: &mut EventCx<'_, Msg>, event: &WidgetEvent) -> bool {
	match event {
		WidgetEvent::PointerDown {
			button: PointerButton::Primary,
			..
		} => {
			cx.consume();
			false
		}
		WidgetEvent::Click {
			button: PointerButton::Primary,
			..
		} => true,
		WidgetEvent::Key(key) => {
			key.pressed
				&& !key.repeat
				&& !key.modifiers.ctrl
				&& !key.modifiers.alt
				&& matches!(key.key, Key::Space | Key::Enter)
		}
		_ => false,
	}
}

impl<Msg> ToolButton<Msg> {
	/// Draws the mark centred in `rect`: strokes on a 14 px square, so every drawing is the same weight as the glyphs.
	fn paint_mark(&self, cx: &mut PaintCx<'_>, rect: Rect, ink: Rgba) {
		let (x, y) = ((rect.x0 + rect.x1) / 2.0, (rect.y0 + rect.y1) / 2.0);
		let half = 5.0;
		let mut path = BezPath::new();
		let square = |path: &mut BezPath, x0: f64, y0: f64, x1: f64, y1: f64| {
			path.move_to((x0, y0));
			path.line_to((x1, y0));
			path.line_to((x1, y1));
			path.line_to((x0, y1));
			path.close_path();
		};
		let cross = |path: &mut BezPath, x: f64, y: f64, r: f64| {
			path.move_to((x - r, y - r));
			path.line_to((x + r, y + r));
			path.move_to((x + r, y - r));
			path.line_to((x - r, y + r));
		};
		match &self.mark {
			Mark::Icon(icon) => {
				paint_glyph(cx, *icon, (x - 8.0, y - 8.0), 16.0, ink);
				return;
			}
			Mark::IconAll(icon) => {
				paint_glyph(cx, *icon, (x - 6.0, y - 8.0), 16.0, ink);
				paint_glyph(
					cx,
					*icon,
					(x - 10.0, y - 10.0),
					16.0,
					Rgba { a: 110, ..ink },
				);
				return;
			}
			Mark::Glyph(glyph) => {
				let style = cx.text_style("ui-base");
				cx.draw_text(&glyph.resolve(), &style, rect, ink, TextAlign::Center);
				return;
			}
			Mark::Plus => {
				path.move_to((x - half, y));
				path.line_to((x + half, y));
				path.move_to((x, y - half));
				path.line_to((x, y + half));
			}
			Mark::Minus => {
				path.move_to((x - half, y));
				path.line_to((x + half, y));
			}
			Mark::Cross => cross(&mut path, x, y, 4.0),
			Mark::CrossAll => {
				cross(&mut path, x - 2.5, y - 2.5, 3.0);
				cross(&mut path, x + 2.5, y + 2.5, 3.0);
			}
			Mark::Duplicate => {
				square(&mut path, x - 6.0, y - 3.0, x + 2.0, y + 5.0);
				path.move_to((x - 2.0, y - 3.0));
				path.line_to((x - 2.0, y - 6.0));
				path.line_to((x + 6.0, y - 6.0));
				path.line_to((x + 6.0, y + 2.0));
				path.line_to((x + 2.0, y + 2.0));
			}
			Mark::Frame => {
				let (a, b) = (6.0, 3.0);
				for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
					path.move_to((x + sx * a, y + sy * b));
					path.line_to((x + sx * a, y + sy * a));
					path.line_to((x + sx * b, y + sy * a));
				}
			}
		}
		cx.stroke(path, 1.5, ink);
	}
}

/// A stop for F6 that holds the status bar: the bar has nothing of its own to focus, so without this F6 would skip it.
/// It draws no ring (a fallback stop) and reads out as a status named with the bar's text.
pub struct StatusStop {
	text: UiText,
}

impl StatusStop {
	/// A stop that reads `text`, wrapped around `bar`.
	pub fn wrap<Msg: 'static>(text: UiText, bar: Element<Msg>) -> Element<Msg> {
		Element::new(StatusStop { text }).child(bar)
	}
}

impl<Msg: 'static> Widget<Msg> for StatusStop {
	fn access(&self, _cx: &AccessCx<'_>) -> Option<Access> {
		let mut node = Node::new(Role::Status);
		node.set_label(self.text.resolve());
		Some(Access::new(node))
	}

	fn focusable(&self) -> bool {
		true
	}

	fn focus_fallback(&self) -> bool {
		true
	}
}
