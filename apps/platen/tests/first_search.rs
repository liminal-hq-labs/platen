// The first scanner search after the window opens (WP-PLT-31).
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! In a clean container the first search showed "No scanner was found." until Search again was pressed. Cause: the backend
//! starts in `App::appearance_changed`, and Lintel's runtime tells the app the appearance only when it differs from
//! `Appearance::default()`; a desktop with no settings portal reports exactly the default, so the hook never ran, the app
//! stayed in its "none" state and no search began. Search again worked because `Msg::Refresh` starts the backend itself.
//! These tests start the app the way the shell does (a factory, no thread) with a deliberately slow backend start.

mod common;

use std::time::{Duration, Instant};

use common::shown_at;
use lintel_core::appearance::Appearance;
use lintel_core::event::Event;
use lintel_test::Harness;
use lintel_tokens::ThemeId;
use platen_app::Platen;
use platen_app::app::startup_appearance;
use platen_app::backend::State;
use platen_backend::MockBackend;

fn started(delay: Duration) -> Harness<Platen> {
	let app = Platen::new().with_backend_factory(move || {
		std::thread::sleep(delay);
		Box::new(MockBackend::new())
	});
	shown_at(app, ThemeId::AfterglowDark, "en-CA", 1120.0, 720.0)
}

/// Pumps until `done`, for a few seconds at most; true when it was reached.
fn until(ui: &mut Harness<Platen>, done: impl Fn(&Platen) -> bool) -> bool {
	let end = Instant::now() + Duration::from_secs(10);
	while Instant::now() < end {
		ui.pump();
		if done(ui.app()) {
			return true;
		}
		std::thread::sleep(Duration::from_millis(5));
	}
	false
}

#[test]
fn a_slow_backend_start_says_searching_never_no_scanner() {
	let mut ui = started(Duration::from_millis(400));
	for _ in 0..5 {
		ui.pump();
		assert_ne!(
			ui.app().state(),
			State::None,
			"the window gave the verdict of a search that had not begun"
		);
	}
	assert_eq!(ui.app().state(), State::Searching);
}

#[test]
fn a_default_appearance_never_starts_the_backend_which_is_why_the_window_nudges() {
	// The cause, as the runtime behaves: the default appearance is not news.
	let mut ui = started(Duration::from_millis(0));
	ui.event(Event::Appearance(Appearance::default()));
	for _ in 0..20 {
		ui.pump();
		std::thread::sleep(Duration::from_millis(5));
	}
	assert_eq!(ui.app().state(), State::Searching);
	assert!(ui.app().devices().is_empty(), "nothing was searched for");
}

#[test]
fn the_first_search_finds_the_scanners_with_no_second_search() {
	for delay in [0, 50, 400] {
		let mut ui = started(Duration::from_millis(delay));
		// What the window's first layout does when no appearance was reported.
		ui.event(Event::Appearance(
			startup_appearance(&Appearance::default()),
		));
		assert!(
			until(&mut ui, |app| app.state() == State::Ready),
			"after {delay} ms the state was {:?}",
			ui.app().state()
		);
		assert_eq!(ui.app().devices().len(), 3);
		assert_eq!(
			ui.app().chooser_rows(),
			3,
			"the chooser lists the scanners the first search found"
		);
	}
}

#[test]
fn the_nudge_differs_to_the_runtime_and_not_to_the_eye() {
	let seen = Appearance::default();
	let nudged = startup_appearance(&seen);
	assert_ne!(nudged, seen);
	assert!((nudged.text_scale - seen.text_scale).abs() < 1.0e-5);
	assert_eq!(nudged.scheme, seen.scheme);
}
