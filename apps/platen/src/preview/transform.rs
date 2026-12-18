// The zoom list and the viewer's size, as the tool strip needs them.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The viewer owns the zoom maths (`lintel_widgets::image_view::{View, Zoom, Transform}`); what is left here is the
//! tool strip's list (Fit, Fill, 50%, 100%, 200%, 400%) and a stand-in for the viewer's size, which the toolkit does not
//! report to the app: the strip's buttons need it to step the zoom about the middle and to fit a selection.

use lintel_core::geometry::Size;
use lintel_widgets::image_view::{View, ViewGeometry, Zoom};

use crate::app::Platen;
use crate::layout::{Layout, READOUT_HEIGHT, STATUS_HEIGHT, TITLE_HEIGHT, TOOL_STRIP_HEIGHT};

/// The Zoom dropdown's entries, in order: what each means.
pub const ZOOM_LIST: [Zoom; 6] = [
	Zoom::Fit,
	Zoom::Fill,
	Zoom::Scale(0.5),
	Zoom::Scale(1.0),
	Zoom::Scale(2.0),
	Zoom::Scale(4.0),
];

/// The view the Zoom dropdown's entry `index` asks for, keeping the centre where it is.
pub fn view_for_pick(index: usize, current: View) -> View {
	View {
		zoom: ZOOM_LIST.get(index).copied().unwrap_or(Zoom::Fit),
		centre: if matches!(ZOOM_LIST.get(index), Some(Zoom::Fit | Zoom::Fill)) {
			None
		} else {
			current.centre
		},
	}
}

/// The dropdown entry that shows `zoom`, when it is one of the list.
pub fn pick_for(zoom: Zoom) -> Option<usize> {
	ZOOM_LIST.iter().position(|entry| match (entry, zoom) {
		(Zoom::Scale(a), Zoom::Scale(b)) => (a - b).abs() < 0.005,
		(a, b) => *a == b,
	})
}

/// The percent a scale shows as, for a zoom that is not on the list.
pub fn percent(scale: f64) -> u32 {
	(scale * 100.0).round() as u32
}

/// About how large the viewer is in logical pixels: the pane under the title bar and above the status bar, less the tool
/// strip (one row) and the readout. Exact enough to step a zoom about the middle; the viewer itself uses its real box.
pub fn viewport(app: &Platen) -> Size {
	let width = match app.column_px() {
		Some(column) => app.width - column,
		None => app.width,
	};
	let mut chrome = TITLE_HEIGHT
		+ (STATUS_HEIGHT + TOOL_STRIP_HEIGHT + READOUT_HEIGHT + 8.0) * app.text_scale();
	if app.layout() == Layout::Stacked {
		// The tabs, and the footer pinned under the pane.
		chrome += 40.0 + 96.0;
	}
	Size::new(
		f64::from(width.max(120.0)),
		f64::from((app.height - chrome).max(120.0)),
	)
}

/// What the viewer's view resolves against.
pub fn geometry(app: &Platen) -> ViewGeometry {
	let (width, height) = app.glass_mm();
	ViewGeometry::new(viewport(app), Size::new(width, height))
		.pixels_per_unit(app.preview.pixels_per_mm())
}

#[cfg(test)]
mod tests {
	use super::*;
	use lintel_core::geometry::Point;

	#[test]
	fn the_list_round_trips() {
		for (index, zoom) in ZOOM_LIST.iter().enumerate() {
			assert_eq!(pick_for(*zoom), Some(index));
		}
		assert_eq!(pick_for(Zoom::Scale(1.25)), None);
	}

	/// Zooming about a point keeps the content under that point where it is.
	#[test]
	fn zoom_about_a_point_keeps_the_point_fixed() {
		let geometry = ViewGeometry::new(Size::new(600.0, 400.0), Size::new(215.9, 296.9))
			.pixels_per_unit(75.0 / 25.4);
		let start = View {
			zoom: Zoom::Scale(2.0),
			centre: Some(Point::new(100.0, 140.0)),
		};
		let anchor = Point::new(60.0, 90.0);
		let before = start.resolve(&geometry);
		let screen = before.to_screen(anchor);
		for steps in [1, -1, -2] {
			let moved = start.step(steps, Some(anchor), &geometry);
			let after = moved.resolve(&geometry);
			let again = after.to_screen(anchor);
			assert!(
				(again.x - screen.x).abs() < 0.01 && (again.y - screen.y).abs() < 0.01,
				"{steps} steps moved the anchor from {screen:?} to {again:?}"
			);
		}
	}
}
