// The Idle screen: goldens at 100% and 200%, Basic and Advanced, dark and light, and at the four other window sizes.
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The window of `docs/ui.md` "Idle" drawn headless, with goldens (`tests/golden/idle/`) and accessibility trees. Advanced is
//! checked first (PLT-31); Basic is the filtered view of the same set.

mod common;

use common::{app, assert_shown, shown_at};
use lintel_tokens::ThemeId;
use platen_app::msg::Detail;

#[test]
fn idle_in_advanced_at_both_scales_dark_and_light() {
	for (theme, tone) in [
		(ThemeId::AfterglowDark, "dark"),
		(ThemeId::AfterglowLight, "light"),
	] {
		let mut ui = shown_at(app(Detail::Advanced, 720.0), theme, "en-CA", 1120.0, 720.0);
		assert_shown(
			&mut ui,
			&format!("idle/1120x720-advanced-{tone}"),
			&[1.0, 2.0],
		);
	}
}

#[test]
fn idle_in_basic_at_both_scales_dark_and_light() {
	for (theme, tone) in [
		(ThemeId::AfterglowDark, "dark"),
		(ThemeId::AfterglowLight, "light"),
	] {
		let mut ui = shown_at(app(Detail::Basic, 720.0), theme, "en-CA", 1120.0, 720.0);
		assert_shown(&mut ui, &format!("idle/1120x720-basic-{tone}"), &[1.0, 2.0]);
	}
}

#[test]
fn idle_at_the_other_window_sizes() {
	for (width, height) in [(1600.0, 1000.0), (720.0, 560.0), (480.0, 480.0)] {
		let mut ui = shown_at(
			app(Detail::Advanced, height),
			ThemeId::AfterglowDark,
			"en-CA",
			width,
			height,
		);
		assert_shown(
			&mut ui,
			&format!("idle/{width}x{height}-advanced-dark"),
			&[1.0],
		);
	}
}

#[test]
fn the_narrow_window_shows_the_preview_tab() {
	let mut ui = shown_at(
		app(Detail::Advanced, 480.0),
		ThemeId::AfterglowDark,
		"en-CA",
		480.0,
		480.0,
	);
	common::send(&mut ui, platen_app::Msg::Preview);
	assert_shown(&mut ui, "idle/480x480-advanced-dark-preview-tab", &[1.0]);
}
