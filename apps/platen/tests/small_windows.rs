// Small windows: the three width layouts and the height rule, with nothing cut off.
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! `App::width_changed` drives three layouts (`docs/ui.md`, "Narrow windows"): side by side with a 340 px column from
//! 900 px, a 300 px column from 640 px, and stacked tabs below that with the footer pinned at the bottom. Under 560 px high
//! the header loses the preset row and the footer its summary line. Goldens for the sizes are in `screens.rs`.

mod common;

use common::{app, overflow, send, shown_at};
use lintel_tokens::ThemeId;
use platen_app::layout::Layout;
use platen_app::msg::{Detail, Msg, Pane};

fn at(width: f64, height: f64) -> lintel_test::Harness<platen_app::Platen> {
	shown_at(
		app(Detail::Advanced, height),
		ThemeId::AfterglowDark,
		"en-CA",
		width,
		height,
	)
}

#[test]
fn the_width_picks_the_layout() {
	for (width, layout) in [
		(1600.0, Layout::Wide),
		(1120.0, Layout::Wide),
		(900.0, Layout::Wide),
		(899.0, Layout::Medium),
		(640.0, Layout::Medium),
		(639.0, Layout::Stacked),
		(480.0, Layout::Stacked),
	] {
		let ui = at(width, 720.0);
		assert_eq!(ui.app().layout(), layout, "at {width}");
	}
}

#[test]
fn the_column_is_340_wide_then_300_then_fills_the_window() {
	let mut wide = at(1120.0, 720.0);
	assert_eq!(
		rect_of_node(&mut wide, accesskit::Role::Navigation, "Settings")
			.width()
			.round(),
		340.0
	);
	let mut medium = at(760.0, 720.0);
	assert_eq!(
		rect_of_node(&mut medium, accesskit::Role::Navigation, "Settings")
			.width()
			.round(),
		300.0
	);
	let mut stacked = at(560.0, 720.0);
	assert_eq!(
		rect_of_node(&mut stacked, accesskit::Role::Navigation, "Settings")
			.width()
			.round(),
		560.0
	);
}

#[test]
fn the_stacked_layout_has_tabs_and_pins_the_footer_in_both() {
	let mut ui = at(520.0, 640.0);
	let names = ui.names();
	assert!(names.iter().any(|name| name == "Panes"), "tabs: {names:?}");
	let scan = button(&mut ui, "Scan");
	assert!(
		scan.y1 > 640.0 - 28.0 - 60.0,
		"the footer is at the bottom: {scan:?}"
	);
	send(&mut ui, Msg::Pane(Pane::Preview));
	let names = ui.names();
	assert!(
		names.iter().any(|name| name == "Detect items"),
		"the Preview tab: {names:?}"
	);
	assert_eq!(
		button(&mut ui, "Scan").y1.round(),
		scan.y1.round(),
		"the footer does not move"
	);
}

#[test]
fn starting_a_preview_switches_to_the_preview_tab() {
	let mut ui = at(520.0, 640.0);
	assert_eq!(ui.app().pane(), Pane::Settings);
	send(&mut ui, Msg::Preview);
	assert_eq!(ui.app().pane(), Pane::Preview);
	// Side by side the tabs do not exist, so the pane does not change.
	let mut wide = at(1120.0, 720.0);
	send(&mut wide, Msg::Preview);
	assert_eq!(wide.app().pane(), Pane::Settings);
}

#[test]
fn a_short_window_drops_the_preset_row_and_the_footer_summary() {
	let mut tall = at(1120.0, 720.0);
	let names = tall.names();
	assert!(names.iter().any(|name| name == "Preset"));
	let text = tall.a11y_text();
	assert!(text.contains("Scan the whole glass to Scans"));
	let mut short = at(1120.0, 540.0);
	let names = short.names();
	assert!(!names.iter().any(|name| name == "Preset"), "{names:?}");
	let text = short.a11y_text();
	assert!(!text.contains("Scan the whole glass to Scans"));
	let mut edge = at(1120.0, 560.0);
	assert!(
		edge.names().iter().any(|name| name == "Preset"),
		"560 is not under 560"
	);
}

#[test]
fn the_tool_strip_keeps_every_tool_in_a_narrow_pane() {
	for width in [1120.0, 800.0, 640.0, 480.0] {
		let mut ui = at(width, 720.0);
		if ui.app().layout() == Layout::Stacked {
			send(&mut ui, Msg::Pane(Pane::Preview));
		}
		// What does not fit on the strip is in the "⋯" list (PLT-420): open it.
		if ui.names().iter().any(|name| name == "More tools") {
			ui.click_named("More tools");
			ui.run_until_idle();
		}
		let names = ui.names();
		for tool in [
			"Detect items",
			"Add item",
			"Rotate left",
			"Rotate right",
			"Zoom level",
		] {
			assert!(
				names.iter().any(|name| name == tool),
				"{tool} missing at {width}"
			);
		}
	}
}

#[test]
fn nothing_reaches_past_the_window_at_any_size() {
	let mut failures = Vec::new();
	for (width, height) in [
		(480.0, 480.0),
		(560.0, 560.0),
		(640.0, 560.0),
		(720.0, 560.0),
		(899.0, 600.0),
		(900.0, 720.0),
		(1120.0, 720.0),
		(1600.0, 1000.0),
	] {
		for detail in [Detail::Basic, Detail::Advanced] {
			for pane in [Pane::Settings, Pane::Preview] {
				let mut ui = shown_at(
					app(detail, height),
					ThemeId::AfterglowDark,
					"en-CA",
					width,
					height,
				);
				send(&mut ui, Msg::Pane(pane));
				for line in overflow(&mut ui) {
					failures.push(format!("{width}x{height} {detail:?} {pane:?}: {line}"));
				}
			}
		}
	}
	assert!(
		failures.is_empty(),
		"{} spills:\n{}",
		failures.len(),
		failures.join("\n")
	);
}

/// The box of the node with `role` named `name`.
fn rect_of_node(
	ui: &mut lintel_test::Harness<platen_app::Platen>,
	role: accesskit::Role,
	name: &str,
) -> lintel_core::geometry::Rect {
	ui.runtime()
		.accessibility()
		.nodes
		.iter()
		.find(|(_, node)| node.role() == role && node.label() == Some(name))
		.and_then(|(_, node)| node.bounds())
		.map(|b| lintel_core::geometry::Rect::new(b.x0, b.y0, b.x1, b.y1))
		.expect("a node with that role and name")
}

/// The box of the button named `name` (a section heading can share a name with it).
fn button(
	ui: &mut lintel_test::Harness<platen_app::Platen>,
	name: &str,
) -> lintel_core::geometry::Rect {
	ui.runtime()
		.accessibility()
		.nodes
		.iter()
		.rfind(|(_, node)| node.role() == accesskit::Role::Button && node.label() == Some(name))
		.and_then(|(_, node)| node.bounds())
		.map(|b| lintel_core::geometry::Rect::new(b.x0, b.y0, b.x1, b.y1))
		.expect("a button with that name")
}
