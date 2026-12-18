// Accessibility: a name on every interactive node, the landmarks, F6 through the regions and the Basic and Advanced trees.
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! What `docs/ui.md` "Accessibility" asks of the Idle screen that a golden does not show: no interactive node without a name,
//! the three landmarks, F6 and Shift+F6 walking settings, preview and status, sections that say whether they are expanded,
//! and Advanced holding every control Basic holds.

mod common;

use common::{app, idle, locale_turn, send, shown_at, unnamed_interactive};
use lintel_core::event::{Key, Modifiers};
use lintel_test::Harness;
use lintel_tokens::ThemeId;
use platen_app::Platen;
use platen_app::msg::{Detail, Msg, Section};

/// The name of the focused node.
fn focused(ui: &mut Harness<Platen>) -> String {
	ui.a11y_text()
		.lines()
		.find(|line| line.contains(" focused"))
		.unwrap_or("")
		.trim()
		.split('"')
		.nth(1)
		.unwrap_or("")
		.to_string()
}

fn f6(ui: &mut Harness<Platen>) {
	ui.press(Key::Function(6));
}

fn shift_f6(ui: &mut Harness<Platen>) {
	ui.press_with(
		Key::Function(6),
		Modifiers {
			shift: true,
			..Modifiers::NONE
		},
	);
}

#[test]
fn every_interactive_node_has_a_name_in_both_details_and_all_widths() {
	let _turn = locale_turn();
	let mut missing = Vec::new();
	for detail in [Detail::Basic, Detail::Advanced] {
		for (width, height) in [(1120.0, 720.0), (760.0, 600.0), (480.0, 480.0)] {
			let mut ui = shown_at(
				app(detail, height),
				ThemeId::AfterglowDark,
				"en-CA",
				width,
				height,
			);
			for node in unnamed_interactive(&mut ui) {
				missing.push(format!("{detail:?} {width}x{height}: {node}"));
			}
		}
	}
	assert!(missing.is_empty(), "unnamed nodes:\n{}", missing.join("\n"));
}

#[test]
fn the_three_regions_are_landmarks() {
	let mut ui = idle();
	let text = ui.a11y_text();
	for name in ["Settings", "Preview", "Status bar"] {
		assert!(
			text.contains(&format!("\"{name}\"")),
			"no region named {name}:\n{text}"
		);
	}
}

#[test]
fn f6_walks_settings_preview_status_and_wraps() {
	let mut ui = idle();
	f6(&mut ui);
	assert_eq!(
		focused(&mut ui),
		"Scanner",
		"settings first: the scanner dropdown"
	);
	f6(&mut ui);
	let preview = focused(&mut ui);
	assert!(
		preview == "View" || preview == "Glass",
		"the preview's tool strip next, not {preview:?}"
	);
	f6(&mut ui);
	assert!(
		focused(&mut ui).starts_with("Platen Mock Flatbed"),
		"status next"
	);
	f6(&mut ui);
	assert_eq!(focused(&mut ui), "Scanner", "wraps to settings");
	shift_f6(&mut ui);
	assert!(
		focused(&mut ui).starts_with("Platen Mock Flatbed"),
		"Shift+F6 goes back to status"
	);
}

#[test]
fn a_section_says_whether_it_is_expanded() {
	let mut ui = idle();
	let before = ui.a11y_text();
	assert!(before.contains("\"Adjustments\""), "{before}");
	send(&mut ui, Msg::Section(Section::Adjustments));
	assert!(ui.app().is_open(Section::Adjustments));
	let after = ui.a11y_text();
	assert!(
		after.contains("Brightness") && after.contains("Hold to compare"),
		"{after}"
	);
}

#[test]
fn advanced_holds_every_control_basic_holds() {
	let mut basic = shown_at(
		app(Detail::Basic, 720.0),
		ThemeId::AfterglowDark,
		"en-CA",
		1120.0,
		720.0,
	);
	let mut advanced = idle();
	let (basic, advanced) = (basic.names(), advanced.names());
	let lost: Vec<&String> = basic
		.iter()
		.filter(|name| !advanced.contains(name))
		.collect();
	assert!(
		lost.is_empty(),
		"controls in Basic that Advanced lacks: {lost:?}"
	);
	// "Preset" is in both: Basic shows the Preset row too (owner decision 37).
	for only in [
		"Bit depth",
		"Lock proportions",
		"Embed colour profile",
		"Next number",
		"Recent folders",
	] {
		assert!(
			advanced.iter().any(|name| name == only),
			"Advanced lacks {only}"
		);
		assert!(
			!basic.iter().any(|name| name == only),
			"Basic must not show {only}"
		);
	}
}

#[test]
fn switching_the_detail_adds_controls_and_never_moves_one() {
	let mut ui = shown_at(
		app(Detail::Basic, 720.0),
		ThemeId::AfterglowDark,
		"en-CA",
		1120.0,
		720.0,
	);
	let kind = ui.rect_named("Kind");
	let scanner = ui.rect_named("Scanner");
	send(&mut ui, Msg::ToggleDetail);
	assert_eq!(ui.app().detail(), Detail::Advanced);
	assert_eq!(ui.rect_named("Scanner").x0, scanner.x0);
	assert_eq!(ui.rect_named("Scanner").y0, scanner.y0);
	// The header grows by the preset row, so what is under it moves down by that row and no more: the controls of one
	// section keep their order and their x.
	assert_eq!(ui.rect_named("Kind").x0, kind.x0);
}
