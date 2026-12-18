// The pseudo-locales: the Idle screen in en-XA and ar-XB, drawn without text spilling past its control.
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! `en-XA` is about 30% longer and bracketed, to catch truncation; `ar-XB` is right to left and mirrored: the column is on the
//! right and the preview on the left, while the glass does not mirror (`docs/ui.md`, "Right to left"). Every case has a golden
//! (`tests/golden/locales/`) and an automated check that no text spills past its control, a clip or the window.

mod common;

use common::{app, assert_shown, locale_turn, overflow, shown_at};
use lintel_tokens::ThemeId;
use platen_app::msg::Detail;

#[test]
fn idle_draws_in_the_pseudo_locales_without_clipping() {
	let _turn = locale_turn();
	let mut failures = Vec::new();
	for (locale, tag) in [("en-XA", "en-xa"), ("ar-XB", "ar-xb")] {
		for (detail, name) in [(Detail::Advanced, "advanced"), (Detail::Basic, "basic")] {
			let mut ui = shown_at(
				app(detail, 720.0),
				ThemeId::AfterglowDark,
				locale,
				1120.0,
				720.0,
			);
			let key = format!("locales/{tag}/1120x720-{name}");
			assert_shown(&mut ui, &key, &[1.0]);
			for line in overflow(&mut ui) {
				failures.push(format!("{key}: {line}"));
			}
		}
	}
	platen_app::i18n::set_locale("en-CA");
	assert!(
		failures.is_empty(),
		"{} spills:\n{}",
		failures.len(),
		failures.join("\n")
	);
}

#[test]
fn idle_draws_in_the_light_theme_in_arabic_pseudo_locale() {
	let _turn = locale_turn();
	let mut ui = shown_at(
		app(Detail::Advanced, 720.0),
		ThemeId::AfterglowLight,
		"ar-XB",
		1120.0,
		720.0,
	);
	assert_shown(&mut ui, "locales/ar-xb/1120x720-advanced-light", &[1.0]);
	platen_app::i18n::set_locale("en-CA");
}
