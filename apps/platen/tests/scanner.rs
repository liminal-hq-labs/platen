// The scanner chooser and the device states (WP-PLT-10).
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Every state the scanner can be in is reached the way the app reaches it (events from the backend thread on the mock, or
//! the events themselves), drawn with a golden, and checked by name and by enabled state through the accessibility tree. The
//! chooser dialog is driven by keyboard and by pointer. Settings are kept per scanner across a switch.

mod common;

use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::{app, assert_shown, locale_turn, shown_at};
use lintel_core::app::App;
use lintel_core::event::Key;
use lintel_test::Harness;
use lintel_tokens::ThemeId;
use platen_app::Platen;
use platen_app::backend::{Handoff, State};
use platen_app::msg::{Detail, MockAction, Msg, Pick};
use platen_app::scanner::chooser::{self, ChooserDialog, Snapshot};
use platen_backend::{
	BackendEvent, BackendThread, MOCK_FILM, MOCK_FLATBED, MOCK_OFFICE, MockBackend, MockControl,
};
use platen_core::{OptionId, ScanError};

fn window(app: Platen) -> Harness<Platen> {
	shown_at(app, ThemeId::AfterglowDark, "en-CA", 1120.0, 720.0)
}

fn event(ui: &mut Harness<Platen>, event: BackendEvent) {
	ui.dispatch(Msg::Backend(event));
	ui.pump();
}

/// An app with the flatbed open and no thread, taken to `state` by the events that lead there.
fn reach(state: State) -> Harness<Platen> {
	let mut ui = window(app(Detail::Advanced, 720.0));
	match state {
		State::Ready => {}
		State::Searching => {
			let mut ui = window(Platen::new());
			ui.dispatch(Msg::Refresh);
			ui.pump();
			return ui;
		}
		State::None => {
			let mut ui = window(Platen::new());
			ui.dispatch(Msg::Refresh);
			event(&mut ui, BackendEvent::Devices(Vec::new()));
			return ui;
		}
		State::NoSystem => {
			let mut ui = window(Platen::new());
			ui.dispatch(Msg::Refresh);
			event(
				&mut ui,
				BackendEvent::Failed(ScanError::NoBackend {
					backend: "sane",
					detail: "libsane.so.1 was not found".into(),
				}),
			);
			return ui;
		}
		State::Opening => {
			ui.dispatch(Msg::Pick(Pick::Scanner, 1));
		}
		State::Busy => {
			ui.dispatch(Msg::Pick(Pick::Scanner, 1));
			event(&mut ui, BackendEvent::Failed(ScanError::Busy));
		}
		State::Offline => {
			ui.dispatch(Msg::Pick(Pick::Scanner, 1));
			event(&mut ui, BackendEvent::Failed(ScanError::Offline));
		}
		State::Denied => {
			ui.dispatch(Msg::Pick(Pick::Scanner, 1));
			event(&mut ui, BackendEvent::Failed(ScanError::AccessDenied));
		}
		State::Failed => {
			ui.dispatch(Msg::Pick(Pick::Scanner, 1));
			event(
				&mut ui,
				BackendEvent::Failed(ScanError::Io {
					detail: "read failed".into(),
				}),
			);
		}
		State::Lost => event(&mut ui, BackendEvent::Failed(ScanError::Offline)),
	}
	ui.pump();
	ui
}

/// Whether the button named `name` is on screen and enabled.
fn button(ui: &mut Harness<Platen>, name: &str) -> Option<bool> {
	ui.runtime()
		.accessibility()
		.nodes
		.iter()
		.find(|(_, node)| node.role() == accesskit::Role::Button && node.label() == Some(name))
		.map(|(_, node)| !node.is_disabled())
}

const STATES: [(State, &str, &str, &[&str]); 9] = [
	(State::Searching, "searching", "Looking for scanners…", &[]),
	(
		State::None,
		"none",
		"No scanner was found.",
		&["Search again", "Choose scanner…"],
	),
	(
		State::NoSystem,
		"no-system",
		"Scanning support is not installed.",
		&["Try again"],
	),
	(
		State::Opening,
		"opening",
		"Connecting to Platen Mock Office…",
		&[],
	),
	(
		State::Busy,
		"busy",
		"Platen Mock Office is busy.",
		&["Try again", "Choose scanner…"],
	),
	(
		State::Offline,
		"offline",
		"Platen Mock Office is not responding.",
		&["Try again", "Choose scanner…"],
	),
	(
		State::Lost,
		"lost",
		"Platen Mock Flatbed was disconnected.",
		&["Try again", "Choose scanner…"],
	),
	(
		State::Denied,
		"denied",
		"Platen is not allowed to use Platen Mock Office.",
		&["Try again", "Choose scanner…"],
	),
	(
		State::Failed,
		"failed",
		"Platen Mock Office could not be opened.",
		&["Try again", "Choose scanner…"],
	),
];

#[test]
fn every_state_has_its_words_its_buttons_and_a_golden() {
	let _turn = locale_turn();
	for (state, name, title, actions) in STATES {
		let mut ui = reach(state);
		assert_eq!(ui.app().state(), state, "{name}");
		// `Searching`, `None` and `NoSystem` have no scanner to name; the others do.
		let names = ui.names();
		assert!(
			names.iter().any(|n| n == title)
				|| state == State::Searching
				|| state == State::None
				|| state == State::NoSystem,
			"{name}: no group named {title:?} in {names:?}"
		);
		let text = ui.a11y_text();
		assert!(
			text.contains(title),
			"{name}: {title:?} not in the tree:\n{text}"
		);
		for action in actions {
			assert_eq!(button(&mut ui, action), Some(true), "{name}: {action}");
		}
		// Nothing to scan with: Preview and Scan are on screen and off, and the Scanner dropdown stays usable.
		assert_eq!(button(&mut ui, "Preview"), Some(false), "{name}: Preview");
		assert_eq!(button(&mut ui, "Scan"), Some(false), "{name}: Scan");
		assert_shown(&mut ui, &format!("scanner/{name}"), &[1.0]);
	}
}

#[test]
fn a_ready_scanner_has_its_controls_on_and_no_panel() {
	let mut ui = reach(State::Ready);
	assert_eq!(button(&mut ui, "Preview"), Some(true));
	assert_eq!(button(&mut ui, "Scan"), Some(true));
	assert_eq!(button(&mut ui, "Try again"), None);
}

#[test]
fn a_lost_scanner_comes_back_when_it_is_plugged_in_and_tried_again() {
	let mut ui = reach(State::Lost);
	ui.dispatch(Msg::Retry);
	ui.pump();
	assert_eq!(ui.app().state(), State::Opening, "Try again opens it again");
}

#[test]
fn the_status_bar_says_what_is_wrong() {
	let _turn = locale_turn();
	for (state, word) in [
		(State::Lost, "Platen Mock Flatbed · Disconnected"),
		(State::Busy, "Platen Mock Office · Busy"),
		(State::Denied, "Platen Mock Office · No permission"),
		(State::Searching, "Searching"),
		(State::NoSystem, "No scanning system"),
	] {
		let mut ui = reach(state);
		assert!(ui.a11y_text().contains(word), "{state:?}: {word}");
	}
}

// ----- With the backend thread --------------------------------------------------------------------------------------

fn drain(app: &mut Platen, rx: &mpsc::Receiver<BackendEvent>, until: impl Fn(&Platen) -> bool) {
	while !until(app) {
		let event = rx
			.recv_timeout(Duration::from_secs(5))
			.expect("the thread kept talking");
		let _ = app.update(Msg::Backend(event));
	}
}

/// The app over a running mock, opened on the first scanner (the flatbed), with the cable under the test's control.
fn threaded() -> (Platen, mpsc::Receiver<BackendEvent>, MockControl) {
	let (tx, rx) = mpsc::channel();
	let control = MockControl::new();
	let backend = MockBackend::new().with_control(control.clone());
	let thread = BackendThread::spawn(Box::new(backend), tx);
	let mut app = Platen::new().with_mock_control(control.clone());
	let _ = app.update(Msg::BackendStarted(Handoff::new(thread)));
	assert_eq!(app.state(), State::Searching);
	drain(&mut app, &rx, |app| app.state() == State::Ready);
	quiet(&mut app, &rx);
	(app, rx, control)
}

/// Takes in everything the thread has still to say (the settings sent on opening are answered after Ready), so a test
/// that then changes the scanner's world starts from a still one.
fn quiet(app: &mut Platen, rx: &mpsc::Receiver<BackendEvent>) {
	while let Ok(event) = rx.recv_timeout(Duration::from_millis(150)) {
		let _ = app.update(Msg::Backend(event));
	}
}

#[test]
fn unplugging_mid_use_is_noticed_at_the_next_call_and_replugging_recovers() {
	let (mut app, rx, control) = threaded();
	let _ = app.update(Msg::Mock(MockAction::Unplug(MOCK_FLATBED.into())));
	let _ = app.update(Msg::Preview);
	drain(&mut app, &rx, |app| app.state() != State::Ready);
	assert_eq!(app.state(), State::Lost);
	assert!(app.form().caps.is_none(), "its settings leave the form");
	// Try again with the cable still out: it does not respond, and says so.
	let _ = app.update(Msg::Retry);
	drain(&mut app, &rx, |app| app.state() != State::Opening);
	assert_eq!(app.state(), State::Offline);
	control.plug(MOCK_FLATBED);
	let _ = app.update(Msg::Retry);
	drain(&mut app, &rx, |app| app.state() == State::Ready);
	assert!(app.form().caps.is_some());
}

#[test]
fn a_scanner_missing_from_the_list_is_lost_and_found_again_by_a_refresh() {
	let (mut app, rx, control) = threaded();
	control.unplug(MOCK_FLATBED);
	let _ = app.update(Msg::Refresh);
	drain(&mut app, &rx, |app| app.state() == State::Lost);
	assert_eq!(app.devices().len(), 2, "the other two are still listed");
	assert!(
		app.scanner_name()
			.is_some_and(|name| name.contains("Flatbed"))
	);
	// Another scanner can be chosen meanwhile.
	let _ = app.update(Msg::Pick(Pick::Scanner, 0));
	drain(&mut app, &rx, |app| app.state() == State::Ready);
	control.plug(MOCK_FLATBED);
	let _ = app.update(Msg::Refresh);
	drain(&mut app, &rx, |app| app.devices().len() == 3);
}

#[test]
fn a_busy_scanner_says_so_and_opens_once_free() {
	let (mut app, rx, control) = threaded();
	control.set_busy(MOCK_OFFICE, true);
	let _ = app.update(Msg::Pick(Pick::Scanner, 1));
	drain(&mut app, &rx, |app| app.state() != State::Opening);
	assert_eq!(app.state(), State::Busy);
	control.set_busy(MOCK_OFFICE, false);
	let _ = app.update(Msg::Retry);
	drain(&mut app, &rx, |app| app.state() == State::Ready);
}

#[test]
fn each_scanner_keeps_its_own_settings_across_a_switch() {
	let dir = std::env::temp_dir().join(format!("platen-chooser-{}", std::process::id()));
	let _ = std::fs::remove_dir_all(&dir);
	let (tx, rx) = mpsc::channel();
	let thread = BackendThread::spawn(Box::new(MockBackend::new()), tx);
	let mut app = Platen::new().with_config_dir(dir.clone());
	let _ = app.update(Msg::BackendStarted(Handoff::new(thread)));
	drain(&mut app, &rx, |app| app.state() == State::Ready);
	let resolution = |app: &Platen| app.form().settings.resolution;
	let flatbed_default = resolution(&app);
	let _ = app.update(Msg::Pick(Pick::Resolution, 0));
	let flatbed_chosen = resolution(&app);
	assert_ne!(
		flatbed_chosen, flatbed_default,
		"the test changed something"
	);
	for (index, id) in [(1, MOCK_OFFICE), (2, MOCK_FILM)] {
		let _ = app.update(Msg::Pick(Pick::Scanner, index));
		drain(&mut app, &rx, |app| app.state() == State::Ready);
		assert_ne!(
			resolution(&app),
			flatbed_chosen,
			"{id} starts from its own settings"
		);
	}
	let _ = app.update(Msg::Pick(Pick::Scanner, 0));
	drain(&mut app, &rx, |app| app.state() == State::Ready);
	assert_eq!(resolution(&app), flatbed_chosen, "the flatbed remembers");
	let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_auto_box_asks_the_scanner_to_choose_instead_of_setting_a_value() {
	let (mut app, rx, _control) = threaded();
	let _ = app.update(Msg::Pick(Pick::Scanner, 2));
	drain(&mut app, &rx, |app| {
		app.state() == State::Ready
			&& app
				.form()
				.caps
				.as_ref()
				.is_some_and(|c| c.device_options.iter().any(|o| o.id.as_str() == "focus"))
	});
	quiet(&mut app, &rx);
	let _ = app.update(Msg::OptionAuto(OptionId::from("focus"), true));
	// SetAuto answers with the option and then the capabilities again; a plain Set of nothing answers with neither.
	let mut saw_option = false;
	loop {
		match rx.recv_timeout(Duration::from_secs(5)).expect("an answer") {
			BackendEvent::OptionSet { option, .. } if option.as_str() == "focus" => {
				saw_option = true
			}
			BackendEvent::Capabilities(_) => break,
			BackendEvent::Failed(error) => panic!("the scanner refused: {error}"),
			_ => {}
		}
	}
	assert!(saw_option);
}

// ----- The chooser dialog ---------------------------------------------------------------------------------------------

type Heard = Arc<Mutex<Vec<String>>>;

fn chooser_dialog(
	locale: &str,
) -> (
	Harness<ChooserDialog>,
	chooser::Shared,
	Heard,
	Arc<Mutex<u32>>,
) {
	let mut backend = MockBackend::new();
	let devices = platen_backend::Backend::discover(&mut backend).unwrap();
	let shared: chooser::Shared = Arc::default();
	shared.lock().unwrap().set(&devices, Some(0));
	let heard: Heard = Arc::default();
	let refreshes = Arc::new(Mutex::new(0));
	let (sink, count) = (Arc::clone(&heard), Arc::clone(&refreshes));
	let dialog = ChooserDialog::new(
		Arc::clone(&shared),
		platen_app::view::STYLE,
		Arc::new(move |id| sink.lock().unwrap().push(id)),
		Arc::new(move || *count.lock().unwrap() += 1),
	);
	let (width, height) = chooser::SIZE;
	let mut ui = Harness::builder()
		.size(width, height)
		.theme(ThemeId::AfterglowDark)
		.locale(locale)
		.build(dialog);
	platen_app::i18n::set_locale(locale);
	ui.pump();
	(ui, shared, heard, refreshes)
}

#[test]
fn the_chooser_lists_every_scanner_with_its_name_and_detail() {
	let _turn = locale_turn();
	let (mut ui, ..) = chooser_dialog("en-CA");
	let text = ui.a11y_text();
	for name in [
		"Platen Mock Flatbed",
		"Platen Mock Office",
		"Platen Mock Film",
	] {
		assert!(text.contains(name), "{name} in\n{text}");
	}
	// The detail line and the "In use now" mark are drawn (the golden shows them); the tree names the rows only.
	assert_shown(&mut ui, "scanner/chooser", &[1.0]);
}

#[test]
fn the_chooser_works_from_the_keyboard() {
	let _turn = locale_turn();
	let (mut ui, _shared, heard, _) = chooser_dialog("en-CA");
	// Tab: the title bar's Close, then the list; the arrow moves, Enter chooses.
	ui.tab();
	ui.tab();
	ui.press(Key::ArrowDown);
	let before = ui.a11y_text();
	ui.press(Key::Enter);
	ui.pump();
	let chosen = heard.lock().unwrap().clone();
	assert_eq!(
		chosen.len(),
		1,
		"Enter on a row chooses it: {chosen:?}\n{before}"
	);
	assert_eq!(chosen[0], MOCK_OFFICE, "the second row");
}

#[test]
fn the_use_button_chooses_the_selected_row_and_refresh_asks_for_a_search() {
	let _turn = locale_turn();
	let (mut ui, shared, heard, refreshes) = chooser_dialog("en-CA");
	ui.click_named("Refresh");
	assert_eq!(*refreshes.lock().unwrap(), 1);
	assert!(
		shared.lock().unwrap().searching,
		"the dialog shows the search"
	);
	assert!(ui.a11y_text().contains("Looking for scanners…"));
	// The main window answers with a new list; the dialog is told to redraw by the generation moving.
	let mut film_only = Snapshot::default();
	let devices: Vec<_> = platen_backend::Backend::discover(&mut MockBackend::new())
		.unwrap()
		.into_iter()
		.filter(|d| d.id.0 == MOCK_FILM)
		.collect();
	film_only.set(&devices, None);
	*shared.lock().unwrap() = Snapshot {
		generation: 99,
		..film_only
	};
	ui.dispatch(chooser::Msg::Changed);
	ui.pump();
	let text = ui.a11y_text();
	assert!(
		text.contains("Platen Mock Film") && !text.contains("Platen Mock Office"),
		"{text}"
	);
	ui.click_named("Platen Mock Film");
	ui.click_named("Use scanner");
	assert_eq!(heard.lock().unwrap().clone(), vec![MOCK_FILM.to_string()]);
}

#[test]
fn a_scanner_that_is_slow_to_open_says_how_long_it_has_waited_and_the_count_stops_when_it_opens() {
	let _turn = locale_turn();
	let mut ui = reach(State::Opening);
	for _ in 0..4 {
		ui.advance(1_000);
	}
	assert!(
		!ui.a11y_text().contains("Still connecting"),
		"nothing is said before 5 s"
	);
	ui.advance(1_000);
	assert!(
		ui.a11y_text().contains("Still connecting… 5 s"),
		"after 5 s the wait is shown: {}",
		ui.a11y_text()
	);
	for _ in 0..7 {
		ui.advance(1_000);
	}
	assert!(ui.a11y_text().contains("Still connecting… 12 s"));
	event(&mut ui, BackendEvent::Failed(ScanError::Busy));
	assert_ne!(ui.app().state(), State::Opening);
	assert!(
		ui.next_deadline().is_none(),
		"the timer stops with the state"
	);
	assert!(!ui.a11y_text().contains("Still connecting"));
}
