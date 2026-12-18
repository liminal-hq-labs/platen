// Where the app's name and the instance name go (owner decision 42).
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The app menu button holds the app's name. The title bar's centre and the window's own title (the task bar, Alt+Tab) are for
//! the document or instance name, which for Platen is the open scanner; with none, the title bar's centre stays empty and
//! the window's title falls back to the app's name.

mod common;

use common::{app, idle, locale_turn, shown_at};
use lintel_core::app::App;
use lintel_tokens::ThemeId;
use platen_app::Platen;
use platen_app::msg::Detail;

/// What the task bar and Alt+Tab show: the instance, else the app's name (Lintel's `window_title`).
fn resolved(app: &Platen) -> String {
	app.window_title().resolve()
}

#[test]
fn the_window_title_is_the_open_scanner() {
	let _turn = locale_turn();
	let ui = idle();
	let name = ui
		.app()
		.instance_name()
		.expect("the mock flatbed is open in the idle window");
	assert!(name.contains("Flatbed"), "{name}");
	assert_eq!(resolved(ui.app()), name);
}

#[test]
fn with_no_scanner_the_window_title_falls_back_to_the_app_name() {
	let _turn = locale_turn();
	let ui = shown_at(
		Platen::new(),
		ThemeId::AfterglowDark,
		"en-CA",
		1120.0,
		720.0,
	);
	assert_eq!(ui.app().instance_name(), None);
	assert_eq!(resolved(ui.app()), "Platen");
}

/// The width in pixels of the app menu button, read from the tree (`bounds=(x,y WxH)`).
fn menu_button_width(text: &str) -> u32 {
	let line = text
		.lines()
		.find(|l| l.contains("Button name=\"Menu\""))
		.expect("the app menu button");
	let size = line.rsplit(' ').next().unwrap().trim_end_matches(')');
	size.split('x').next().unwrap().parse().unwrap()
}

#[test]
fn the_app_menu_button_holds_the_app_name_and_the_bar_centre_does_not() {
	let _turn = locale_turn();
	// No scanner: the centre of the bar is empty (the name is not said twice), and the app menu button is wide enough to
	// carry its icon and its name (an icon alone is about 40 px).
	let mut ui = shown_at(
		Platen::new(),
		ThemeId::AfterglowDark,
		"en-CA",
		1120.0,
		720.0,
	);
	let text = ui.a11y_text();
	assert!(!text.contains("Label value=\"Platen\""), "{text}");
	assert!(!text.contains("Mock Flatbed"), "{text}");
	assert!(menu_button_width(&text) >= 70, "{text}");
	// With a scanner open the centre shows its name.
	let mut ui = shown_at(
		app(Detail::Advanced, 720.0),
		ThemeId::AfterglowDark,
		"en-CA",
		1120.0,
		720.0,
	);
	let text = ui.a11y_text();
	assert!(
		// The scanner's name is a data run read left to right in any locale, so it sits in a left-to-right isolate.
		text.contains("Label value=\"\\u{2066}Platen Mock Flatbed\\u{2069}\""),
		"{text}"
	);
	assert!(!text.contains("Label value=\"Platen\""), "{text}");
	assert!(menu_button_width(&text) >= 70, "{text}");
}
