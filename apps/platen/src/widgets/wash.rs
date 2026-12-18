// A translucent wash over a control, drawn in the column colour: a value Auto supplied reads as muted.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A wash: a rectangle in the sidebar surface colour at a fixed opacity, laid over a control in a stack. It takes no
//! pointer or key events (it is not hit-testable), so the control under it still edits. Lintel's `TextField` has no tone
//! for its text (`docs/lintel-gaps.md`, "Text tone"), so a number Auto supplied is drawn through this wash: the same digits,
//! quieter, until the person types one of their own (design review P4).

use lintel_core::element::Element;
use lintel_core::geometry::Size;
use lintel_core::widget::{Bounds, MeasureCx, PaintCx, Widget};
use lintel_scene::Shape;

/// How much of the column colour covers the control, 0 to 1.
const STRENGTH: f32 = 0.45;

/// The wash.
pub struct Wash;

impl Wash {
	/// The wash as an element that fills its parent.
	pub fn element<Msg: 'static>() -> Element<Msg> {
		Element::new(Wash)
	}
}

impl<Msg: 'static> Widget<Msg> for Wash {
	fn measure(&self, _cx: &MeasureCx<'_>, _bounds: Bounds) -> Size {
		Size::new(0.0, 0.0)
	}

	fn paint(&self, cx: &mut PaintCx<'_>) {
		let rect = cx.rect().inflate(-1.0, -1.0);
		let radius = f64::from(cx.theme().radius.sm);
		let mut colour = cx.theme().surface.sidebar;
		colour.a = (f32::from(colour.a) * STRENGTH) as u8;
		cx.fill(Shape::rounded(rect, radius), colour);
	}

	fn hit_testable(&self) -> bool {
		false
	}
}
