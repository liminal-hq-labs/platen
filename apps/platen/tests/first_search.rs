// The first scanner search after the window opens (WP-PLT-31).
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! In a clean container the first search showed "No scanner was found." until Search again was pressed. Cause: the backend
//! started in `App::appearance_changed`, and Lintel's runtime then told the app the appearance only when it differed from
//! `Appearance::default()`; a desktop with no settings portal reports exactly the default, so the hook never ran, the app
//! stayed in its "none" state and no search began. Platen worked round it with a nudged appearance (PLT-360); Lintel now calls
//! `App::started` once per window before its first frame, whatever the desktop reported (UIK-420), and the backend starts
//! there as a task (PLT-400): these tests hold the guarantee.
//! These tests start the app the way the shell does (a factory, no thread) with a backend whose start waits on a gate the test
//! opens, so a slow start is slow exactly as long as the test says, and nothing sleeps.

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use common::shown_at;
use lintel_core::appearance::Appearance;
use lintel_core::event::Event;
use lintel_test::Harness;
use lintel_tokens::ThemeId;
use platen_app::Platen;
use platen_app::backend::State;
use platen_app::msg::Msg;
use platen_backend::{Backend, Device, DeviceInfo, MockBackend};
use platen_core::{DeviceId, ScanError};

/// The window with a backend that starts when the returned sender is used (or dropped).
fn started() -> (Harness<Platen>, mpsc::Sender<()>) {
	let (open, gate) = mpsc::channel::<()>();
	let app = Platen::new().with_backend_factory(move || {
		// Released by a send or by the test dropping its end; the limit only stops a broken test from hanging.
		let _ = gate.recv_timeout(Duration::from_secs(30));
		Box::new(MockBackend::new())
	});
	(
		shown_at(app, ThemeId::AfterglowDark, "en-CA", 1120.0, 720.0),
		open,
	)
}

#[test]
fn a_slow_backend_start_says_searching_never_no_scanner() {
	let (mut ui, open) = started();
	for _ in 0..5 {
		ui.pump();
		assert_ne!(
			ui.app().state(),
			State::None,
			"the window gave the verdict of a search that had not begun"
		);
	}
	assert_eq!(ui.app().state(), State::Searching);
	open.send(()).unwrap();
	ui.run_until_idle();
	assert_eq!(ui.app().state(), State::Ready);
}

#[test]
fn the_default_appearance_starts_the_backend_because_lintel_always_starts_the_app() {
	// `started` runs whatever appearance the desktop reported, so the window no longer nudges the runtime (PLT-360 is
	// gone). A later default appearance says nothing new and changes nothing.
	let (mut ui, open) = started();
	open.send(()).unwrap();
	ui.event(Event::Appearance(Appearance::default()));
	ui.run_until_idle();
	assert!(!ui.app().devices().is_empty(), "nothing was searched for");
}

#[test]
fn the_first_search_finds_the_scanners_with_no_second_search() {
	// Once with the backend ready at the first frame, once with its start still going when the first frame is drawn.
	for slow in [false, true] {
		let (mut ui, open) = started();
		if !slow {
			open.send(()).unwrap();
		}
		// A desktop that reports no appearance: the runtime starts the app itself.
		ui.event(Event::Appearance(Appearance::default()));
		if slow {
			ui.pump();
			assert_eq!(ui.app().state(), State::Searching);
			open.send(()).unwrap();
		}
		ui.run_until_idle();
		assert_eq!(ui.app().state(), State::Ready, "slow start: {slow}");
		assert_eq!(ui.app().devices().len(), 3);
		assert_eq!(
			ui.app().chooser_rows(),
			3,
			"the chooser lists the scanners the first search found"
		);
	}
}

/// The mock backend, counting how many times it is asked to list scanners.
struct Counting(MockBackend, Arc<AtomicUsize>);

impl Backend for Counting {
	fn id(&self) -> &'static str {
		self.0.id()
	}

	fn discover(&mut self) -> Result<Vec<DeviceInfo>, ScanError> {
		self.1.fetch_add(1, Ordering::SeqCst);
		self.0.discover()
	}

	fn open(&mut self, device: &DeviceId) -> Result<Box<dyn Device>, ScanError> {
		self.0.open(device)
	}
}

#[test]
fn two_refresh_presses_run_one_discovery() {
	// The second press lands while the first is still being answered: only one list is asked for (PLT-402).
	let asked = Arc::new(AtomicUsize::new(0));
	let counter = Arc::clone(&asked);
	let app =
		Platen::new().with_backend_factory(move || Box::new(Counting(MockBackend::new(), counter)));
	let mut ui = shown_at(app, ThemeId::AfterglowDark, "en-CA", 1120.0, 720.0);
	ui.run_until_idle();
	assert_eq!(ui.app().state(), State::Ready);
	assert_eq!(asked.load(Ordering::SeqCst), 1, "the first search");
	ui.dispatch(Msg::Refresh);
	ui.dispatch(Msg::Refresh);
	ui.run_until_idle();
	assert_eq!(asked.load(Ordering::SeqCst), 2, "one more, not two");
	// Once it has been answered, a press searches again.
	ui.dispatch(Msg::Refresh);
	ui.run_until_idle();
	assert_eq!(asked.load(Ordering::SeqCst), 3);
}
