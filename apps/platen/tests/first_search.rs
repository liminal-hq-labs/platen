// The first scanner search after the window opens (WP-PLT-31).
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! In a clean container the first search showed "No scanner was found." until Search again was pressed. Cause: the backend
//! starts in `App::appearance_changed`, and Lintel's runtime then told the app the appearance only when it differed from
//! `Appearance::default()`; a desktop with no settings portal reports exactly the default, so the hook never ran, the app
//! stayed in its "none" state and no search began. Search again worked because `Msg::Refresh` starts the backend itself.
//! Platen worked round it with a nudged appearance (PLT-360); Lintel now always tells the app the first one (UIK-408), the
//! nudge is gone and these tests hold the guarantee.
//! These tests start the app the way the shell does (a factory, no thread) with a deliberately slow backend start.

mod common;

use std::time::{Duration, Instant};

use common::shown_at;
use lintel_core::appearance::Appearance;
use lintel_core::event::Event;
use lintel_test::Harness;
use lintel_tokens::ThemeId;
use platen_app::Platen;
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
fn the_default_appearance_starts_the_backend_because_lintel_always_tells_the_first() {
	// Lintel tells the app the first appearance even when it is the default (UIK-408), so the window no longer nudges the
	// runtime (PLT-360 is gone). A later default appearance says nothing new and changes nothing.
	let mut ui = started(Duration::from_millis(0));
	ui.event(Event::Appearance(Appearance::default()));
	assert!(
		until(&mut ui, |app| !app.devices().is_empty()),
		"nothing was searched for"
	);
}

#[test]
fn the_first_search_finds_the_scanners_with_no_second_search() {
	for delay in [0, 50, 400] {
		let mut ui = started(Duration::from_millis(delay));
		// A desktop that reports no appearance: the runtime tells the app the default one itself.
		ui.event(Event::Appearance(Appearance::default()));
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
