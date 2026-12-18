// The status bar spans the window at every size.
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The bar at the bottom is the window's full width and 28 px tall, at the three widths the layouts change at, in the dark
//! and the light theme. It was drawn only as wide as its text (the known bug of WP-PLT-26's evidence).

mod common;

use common::{app, assert_shown, shown_at};
use lintel_tokens::ThemeId;
use platen_app::msg::Detail;

/// The box of the first node with `role`, named `name` when one is given.
fn rect_of(
	ui: &mut lintel_test::Harness<platen_app::Platen>,
	role: accesskit::Role,
	name: Option<&str>,
) -> lintel_core::geometry::Rect {
	ui.runtime()
		.accessibility()
		.nodes
		.iter()
		.find(|(_, node)| node.role() == role && name.is_none_or(|n| node.label() == Some(n)))
		.and_then(|(_, node)| node.bounds())
		.map(|b| lintel_core::geometry::Rect::new(b.x0, b.y0, b.x1, b.y1))
		.expect("the node")
}

#[test]
fn the_status_bar_spans_the_window_at_every_width() {
	for (width, height) in [(480.0, 480.0), (720.0, 560.0), (1120.0, 720.0)] {
		for theme in [ThemeId::AfterglowDark, ThemeId::AfterglowLight] {
			let mut ui = shown_at(app(Detail::Advanced, height), theme, "en-CA", width, height);
			for (role, name) in [
				(accesskit::Role::Status, None),
				(accesskit::Role::Group, Some("Status bar")),
			] {
				let rect = rect_of(&mut ui, role, name);
				assert_eq!(
					(rect.x0.round(), rect.x1.round()),
					(0.0, width),
					"{role:?} at {width} in {theme:?}: {rect:?}"
				);
				assert_eq!(rect.height().round(), 28.0, "{role:?} height at {width}");
				assert_eq!(rect.y1.round(), height, "{role:?} sits at the bottom");
			}
		}
	}
}

#[test]
fn goldens_of_the_status_bar_in_the_light_theme() {
	for (width, height) in [(480.0, 480.0), (720.0, 560.0), (1120.0, 720.0)] {
		let mut ui = shown_at(
			app(Detail::Advanced, height),
			ThemeId::AfterglowLight,
			"en-CA",
			width,
			height,
		);
		assert_shown(&mut ui, &format!("status/{width}x{height}-light"), &[1.0]);
	}
}
