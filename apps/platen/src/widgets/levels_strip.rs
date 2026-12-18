// The levels strip: a histogram of a selection's pixels with a black point, a midtone and a white point to drag.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The strip of J14 (`docs/ui.md`): 64 px of histogram with three markers under it. The grey fill is the count of the
//! selection's own pixels, the line over it is the count after its adjustments (both come from the render worker, never
//! from this widget). A press near a marker picks it up and a drag moves it, sending one message per distinct value; the
//! number fields beside it type the same numbers. Values Auto measured are drawn with muted markers. Everything is a theme
//! role, so both themes work, and it draws in one pass of 256 bars and two markers (the 4 ms budget).
//!
//! For assistive technology the strip is one group with three slider nodes inside it (black point, midtone, white point);
//! the keyboard reaches the same three numbers through the number fields under the strip.

use std::rc::Rc;
use std::sync::Arc;

use accesskit::{Node, Role};
use lintel_core::element::Element;
use lintel_core::event::{PointerButton, WidgetEvent};
use lintel_core::geometry::{BezPath, Point, Rect, Size};
use lintel_core::widget::{Access, AccessCx, Bounds, EventCx, MeasureCx, PaintCx, Widget};
use lintel_i18n::UiText;
use lintel_scene::Shape;

use crate::render::Counts;

/// The height of the histogram.
pub const CHART_HEIGHT: f64 = 64.0;
/// The height of the row of markers under it.
const MARKERS: f64 = 12.0;
/// How far the pointer may be from a marker's middle and still pick it up.
const CATCH: f64 = 10.0;
/// The half width of a marker.
const HALF: f64 = 5.0;

/// The three things the strip moves.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Marker {
	/// The black point, 0 to 254.
	Black,
	/// The midtone.
	Mid,
	/// The white point, 1 to 255.
	White,
}

/// What the strip is showing.
#[derive(Clone)]
pub struct Levels {
	/// The black point.
	pub black: u8,
	/// The midtone (gamma; 1.0 is no change).
	pub mid: f64,
	/// The white point.
	pub white: u8,
}

/// The strip.
pub struct LevelsStrip<Msg> {
	name: UiText,
	black: UiText,
	mid_name: UiText,
	white: UiText,
	levels: Option<Levels>,
	before: Option<Arc<Counts>>,
	after: Option<Arc<Counts>>,
	/// The markers are Auto's: drawn muted.
	auto: bool,
	on_move: Rc<dyn Fn(Marker, f64) -> Msg>,
}

/// What a drag remembers.
#[derive(Default)]
struct Drag {
	marker: Option<Marker>,
	sent: Option<f64>,
}

impl<Msg: Clone + 'static> LevelsStrip<Msg> {
	/// A strip named `name`; with `levels` of `None` (the Default scope) it draws the counts alone.
	pub fn new(
		name: UiText,
		names: [UiText; 3],
		levels: Option<Levels>,
		on_move: impl Fn(Marker, f64) -> Msg + 'static,
	) -> LevelsStrip<Msg> {
		let [black, mid_name, white] = names;
		LevelsStrip {
			name,
			black,
			mid_name,
			white,
			levels,
			before: None,
			after: None,
			auto: false,
			on_move: Rc::new(on_move),
		}
	}

	/// The counts of the pixels as scanned, and as adjusted.
	pub fn counts(mut self, before: Option<Arc<Counts>>, after: Option<Arc<Counts>>) -> Self {
		self.before = before;
		self.after = after;
		self
	}

	/// The markers show what Auto measured.
	pub fn auto(mut self, auto: bool) -> Self {
		self.auto = auto;
		self
	}
}

impl<Msg: Clone + 'static> From<LevelsStrip<Msg>> for Element<Msg> {
	fn from(strip: LevelsStrip<Msg>) -> Self {
		Element::new(strip)
	}
}

/// The fraction of the way from black to white where the middle grey lands for a midtone of `mid`.
fn mid_fraction(mid: f64) -> f64 {
	0.5_f64.powf(mid.clamp(0.1, 10.0))
}

/// The midtone that puts the middle grey at `fraction` of the way from black to white.
fn mid_of(fraction: f64) -> f64 {
	let f = fraction.clamp(0.02, 0.98);
	((f.ln() / 0.5_f64.ln()) * 100.0).round() / 100.0
}

/// The height of the bar of one column from the three channels' counts: the average, on a square root so a peak does
/// not flatten the rest.
fn column_values(counts: &Counts) -> [f64; 256] {
	let mut out = [0.0; 256];
	for (bin, value) in out.iter_mut().enumerate() {
		*value =
			(f64::from(counts[0][bin]) + f64::from(counts[1][bin]) + f64::from(counts[2][bin]))
				/ 3.0;
	}
	out
}

impl<Msg: Clone + 'static> LevelsStrip<Msg> {
	fn x_of(rect: Rect, rtl: bool, value: f64) -> f64 {
		let inner = rect.x1 - rect.x0 - 2.0 * HALF;
		let t = (value / 255.0).clamp(0.0, 1.0);
		let t = if rtl { 1.0 - t } else { t };
		rect.x0 + HALF + t * inner
	}

	fn value_at(rect: Rect, rtl: bool, x: f64) -> f64 {
		let inner = (rect.x1 - rect.x0 - 2.0 * HALF).max(1.0);
		let t = ((x - rect.x0 - HALF) / inner).clamp(0.0, 1.0);
		(if rtl { 1.0 - t } else { t }) * 255.0
	}

	/// Where the three markers' middles are.
	fn xs(&self, rect: Rect, rtl: bool) -> Option<[(Marker, f64); 3]> {
		let levels = self.levels.as_ref()?;
		let (b, w) = (f64::from(levels.black), f64::from(levels.white));
		let mid = b + (w - b) * mid_fraction(levels.mid);
		Some([
			(Marker::Black, Self::x_of(rect, rtl, b)),
			(Marker::Mid, Self::x_of(rect, rtl, mid)),
			(Marker::White, Self::x_of(rect, rtl, w)),
		])
	}

	/// The message for the marker `marker` dragged to the pointer at `x`.
	fn value_for(&self, marker: Marker, rect: Rect, rtl: bool, x: f64) -> Option<f64> {
		let levels = self.levels.as_ref()?;
		let at = Self::value_at(rect, rtl, x);
		let (b, w) = (f64::from(levels.black), f64::from(levels.white));
		Some(match marker {
			Marker::Black => at.round().clamp(0.0, w - 1.0),
			Marker::White => at.round().clamp(b + 1.0, 255.0),
			Marker::Mid => mid_of((at - b) / (w - b).max(1.0)),
		})
	}
}

impl<Msg: Clone + 'static> Widget<Msg> for LevelsStrip<Msg> {
	fn measure(&self, _cx: &MeasureCx<'_>, bounds: Bounds) -> Size {
		Size::new(
			f64::from(bounds.max_width.unwrap_or(240.0)),
			CHART_HEIGHT + MARKERS,
		)
	}

	fn paint(&self, cx: &mut PaintCx<'_>) {
		let rect = cx.rect();
		let rtl = cx.is_rtl();
		let theme = cx.theme();
		let (ground, edge) = (theme.surface.panel, theme.border.subtle);
		let (fill, line) = (theme.text.muted, cx.accent());
		let strong = theme.border.strong;
		let (bright, muted) = (theme.text.bright, theme.text.muted);
		let radius = f64::from(theme.radius.sm);
		let chart = Rect::new(rect.x0, rect.y0, rect.x1, rect.y0 + CHART_HEIGHT);
		cx.fill(Shape::rounded(chart, radius), ground);
		let width = chart.x1 - chart.x0 - 2.0 * HALF;
		let bottom = chart.y1 - 2.0;
		let tall = CHART_HEIGHT - 6.0;
		let area = |cx: &mut PaintCx<'_>, counts: &Counts, outline: bool, colour| {
			let values = column_values(counts);
			let peak = values
				.iter()
				.copied()
				.fold(0.0_f64, f64::max)
				.max(1.0)
				.sqrt();
			let point = |bin: usize| {
				let x = Self::x_of(chart, rtl, bin as f64);
				let h = values[bin].sqrt() / peak * tall;
				Point::new(x, bottom - h)
			};
			let mut path = BezPath::new();
			if outline {
				path.move_to(point(0));
				for bin in 1..256 {
					path.line_to(point(bin));
				}
				cx.stroke(path, 1.5, colour);
			} else {
				let first = Self::x_of(chart, rtl, 0.0);
				path.move_to(Point::new(first, bottom));
				for bin in 0..256 {
					path.line_to(point(bin));
				}
				path.line_to(Point::new(Self::x_of(chart, rtl, 255.0), bottom));
				path.close_path();
				cx.fill(path, colour);
			}
		};
		cx.push_clip(Shape::rounded(chart, radius));
		if let Some(before) = &self.before {
			// The grey fill is the pixels as scanned.
			let mut soft = fill;
			soft.a = (f32::from(soft.a) * 0.55) as u8;
			area(cx, before, false, soft);
		}
		if let Some(after) = &self.after {
			area(cx, after, true, line);
		}
		cx.pop_clip();
		cx.stroke(Shape::rounded(chart, radius), 1.0, edge);
		let _ = width;

		let Some(marks) = self.xs(rect, rtl) else {
			return;
		};
		// The span being stretched, drawn under the chart's bottom edge.
		let row_top = chart.y1 + 1.0;
		for (marker, x) in marks {
			let colour = if self.auto {
				muted
			} else {
				match marker {
					Marker::Black => bright,
					Marker::Mid => theme_mid(bright, muted),
					Marker::White => bright,
				}
			};
			let mut tri = BezPath::new();
			tri.move_to(Point::new(x, row_top));
			tri.line_to(Point::new(x - HALF, row_top + MARKERS - 1.0));
			tri.line_to(Point::new(x + HALF, row_top + MARKERS - 1.0));
			tri.close_path();
			match marker {
				Marker::White => {
					cx.fill(tri.clone(), bright);
					cx.stroke(tri, 1.0, strong);
				}
				Marker::Mid => {
					cx.fill(tri.clone(), colour);
					cx.stroke(tri, 1.0, strong);
				}
				Marker::Black => {
					cx.fill(tri.clone(), strong);
					cx.stroke(tri, 1.0, colour);
				}
			}
			// A hairline up the chart from the marker.
			cx.fill(
				Rect::new(x - 0.5, chart.y0 + 2.0, x + 0.5, chart.y1 - 1.0),
				if self.auto { muted } else { colour },
			);
		}
	}

	fn event(&self, cx: &mut EventCx<'_, Msg>, event: &WidgetEvent) {
		let rect = cx.rect();
		let rtl = cx.direction() == lintel_i18n::Direction::RightToLeft;
		match event {
			WidgetEvent::PointerDown {
				pos,
				button: PointerButton::Primary,
			} => {
				let Some(marks) = self.xs(rect, rtl) else {
					return;
				};
				cx.consume();
				// The nearest marker within reach; at a tie the one that can still move that way.
				let picked = marks
					.iter()
					.filter(|(_, x)| (pos.x - x).abs() <= CATCH)
					.min_by(|a, b| (pos.x - a.1).abs().total_cmp(&(pos.x - b.1).abs()))
					.map(|(marker, _)| *marker);
				*cx.state_mut::<Drag>() = Drag {
					marker: picked,
					sent: None,
				};
			}
			WidgetEvent::PointerMove { pos } => {
				let drag = cx.state_mut::<Drag>();
				let Some(marker) = drag.marker else {
					return;
				};
				if !cx.interaction().pressed {
					cx.state_mut::<Drag>().marker = None;
					return;
				}
				if let Some(value) = self.value_for(marker, rect, rtl, pos.x)
					&& cx.state_mut::<Drag>().sent != Some(value)
				{
					cx.state_mut::<Drag>().sent = Some(value);
					cx.emit((self.on_move)(marker, value));
				}
				cx.consume();
			}
			WidgetEvent::PointerUp {
				button: PointerButton::Primary,
				pos,
			} => {
				let drag = std::mem::take(cx.state_mut::<Drag>());
				if let Some(marker) = drag.marker
					&& let Some(value) = self.value_for(marker, rect, rtl, pos.x)
					&& drag.sent != Some(value)
				{
					cx.emit((self.on_move)(marker, value));
				}
			}
			_ => {}
		}
	}

	fn access(&self, cx: &AccessCx<'_>) -> Option<Access> {
		let mut node = Node::new(Role::Group);
		node.set_label(self.name.resolve());
		let mut access = Access::new(node);
		if let Some(levels) = &self.levels {
			let parts = [
				(1, &self.black, f64::from(levels.black), 0.0, 254.0),
				(2, &self.mid_name, levels.mid, 0.1, 10.0),
				(3, &self.white, f64::from(levels.white), 1.0, 255.0),
			];
			for (n, name, value, min, max) in parts {
				let mut slider = Node::new(Role::Slider);
				slider.set_label(name.resolve());
				slider.set_numeric_value(value);
				slider.set_min_numeric_value(min);
				slider.set_max_numeric_value(max);
				access.parts.push((cx.id().part(n), slider));
			}
		}
		Some(access)
	}
}

/// The midtone marker's ink: halfway between the bright and the muted text.
fn theme_mid(bright: lintel_tokens::Rgba, muted: lintel_tokens::Rgba) -> lintel_tokens::Rgba {
	let mix = |a: u8, b: u8| ((u16::from(a) + u16::from(b)) / 2) as u8;
	lintel_tokens::Rgba {
		r: mix(bright.r, muted.r),
		g: mix(bright.g, muted.g),
		b: mix(bright.b, muted.b),
		a: 255,
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_midtone_round_trips_through_its_place_on_the_strip() {
		for mid in [0.7, 1.0, 1.08, 1.5, 2.0] {
			let back = mid_of(mid_fraction(mid));
			assert!((back - mid).abs() < 0.011, "{mid} came back as {back}");
		}
		assert!((mid_fraction(1.0) - 0.5).abs() < 1e-9);
	}

	#[test]
	fn a_marker_sits_where_its_value_is_and_mirrors() {
		let rect = Rect::new(0.0, 0.0, 210.0, 76.0);
		assert_eq!(LevelsStrip::<()>::x_of(rect, false, 0.0), HALF);
		assert_eq!(LevelsStrip::<()>::x_of(rect, false, 255.0), 205.0);
		assert_eq!(LevelsStrip::<()>::x_of(rect, true, 0.0), 205.0);
		let x = LevelsStrip::<()>::x_of(rect, false, 100.0);
		assert!((LevelsStrip::<()>::value_at(rect, false, x) - 100.0).abs() < 1e-9);
	}

	#[test]
	fn the_black_point_cannot_pass_the_white() {
		let strip = LevelsStrip::<()>::new(
			UiText::data("Levels"),
			[UiText::data("b"), UiText::data("m"), UiText::data("w")],
			Some(Levels {
				black: 10,
				mid: 1.0,
				white: 200,
			}),
			|_, _| (),
		);
		let rect = Rect::new(0.0, 0.0, 210.0, 76.0);
		let far = strip.value_for(Marker::Black, rect, false, 5000.0).unwrap();
		assert_eq!(far, 199.0);
		let near = strip.value_for(Marker::White, rect, false, -50.0).unwrap();
		assert_eq!(near, 11.0);
	}
}
