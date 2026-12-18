// The preview's tool strip: one row at 1120 px, and a "⋯" list for what does not fit in a narrower window.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! WP-PLT-32 (PLT-420): the strip never wraps. At the default window the Sensitivity dropdown makes way for the "⋯" button;
//! below 900 px the zoom controls, Rotate, Duplicate and Remove all go as well, and "⋯" lists them under the strip with the
//! same names, tooltips and messages.

mod common;

use common::{app, assert_shown, shown_at};
use lintel_test::Harness;
use lintel_tokens::ThemeId;
use platen_app::Platen;
use platen_app::msg::Detail;

fn at(width: f64, locale: &str) -> Harness<Platen> {
	shown_at(
		app(Detail::Advanced, 720.0),
		ThemeId::AfterglowDark,
		locale,
		width,
		720.0,
	)
}

#[test]
fn the_strip_is_one_row_at_1120_with_the_zoom_controls_on_it() {
	let mut ui = at(1120.0, "en-CA");
	let zoom = ui.rect_named("Zoom in");
	let add = ui.rect_named("Add item");
	let glass = ui.rect_named("Glass");
	assert_eq!(zoom.y0, add.y0, "the zoom controls share the first row");
	assert!(add.y0 >= glass.y0 - 4.0 && add.y0 <= glass.y1);
	assert!(ui.names().iter().any(|name| name == "More tools"));
}

#[test]
fn the_strip_has_no_list_when_everything_fits() {
	let mut ui = at(1600.0, "en-CA");
	assert!(!ui.names().iter().any(|name| name == "More tools"));
	assert!(ui.names().iter().any(|name| name == "Sensitivity"));
}

#[test]
fn below_900_the_zoom_controls_are_in_the_list() {
	let mut ui = at(800.0, "en-CA");
	let names = ui.names();
	assert!(names.iter().any(|name| name == "More tools"));
	assert!(!names.iter().any(|name| name == "Zoom in"), "{names:?}");
	// The strip is still one row: Add and Remove stay beside Detect.
	assert!(names.iter().any(|name| name == "Add item"));
	let before = ui.app().preview_state().view();
	ui.click_named("More tools");
	ui.run_until_idle();
	let names = ui.names();
	for name in [
		"Zoom out",
		"Zoom in",
		"Zoom level",
		"Zoom to item",
		"Duplicate item",
		"Remove all items",
		"Rotate left",
	] {
		assert!(names.iter().any(|have| have == name), "{name}: {names:?}");
	}
	ui.click_named("Zoom in");
	ui.run_until_idle();
	assert_ne!(
		ui.app().preview_state().view(),
		before,
		"Zoom in works from the list"
	);
	ui.click_named("More tools");
	ui.run_until_idle();
	assert!(!ui.names().iter().any(|name| name == "Zoom in"));
}

#[test]
fn goldens_of_the_strip_at_800_closed_and_open_and_at_720() {
	let mut ui = at(800.0, "en-CA");
	assert_shown(&mut ui, "tool-strip/800-closed", &[1.0]);
	ui.click_named("More tools");
	send_idle(&mut ui);
	assert_shown(&mut ui, "tool-strip/800-open", &[1.0]);
	let mut narrow = at(720.0, "en-CA");
	assert!(!narrow.names().iter().any(|name| name == "Duplicate item"));
	narrow.click_named("More tools");
	send_idle(&mut narrow);
	assert_shown(&mut narrow, "tool-strip/720-open", &[1.0]);
}

#[test]
fn the_strip_in_the_right_to_left_pseudo_locale_is_mirrored() {
	let _turn = common::locale_turn();
	let mut ui = at(800.0, "ar-XB");
	ui.click_named("\u{202b}More tools\u{202c}");
	send_idle(&mut ui);
	assert_shown(&mut ui, "tool-strip/800-open-ar-xb", &[1.0]);
	platen_app::i18n::set_locale("en-CA");
}

fn send_idle(ui: &mut Harness<Platen>) {
	ui.run_until_idle();
}
