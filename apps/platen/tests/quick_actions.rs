// WP-PLT-37: the title bar's quick actions (New scan, Save, Undo, Redo), the instance title and the marquee chip.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The strip is built from one table, so a button and its menu row are one command: these tests check that, the enabled and
//! disabled looks (goldens in `tests/golden/quick-actions/`), the narrow window where the strip collapses, the keys and the
//! tooltips, and that the buttons are reached by real clicks. The window title follows Lintel's `instance_title`.

mod common;

use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use common::rig::Rig;
use common::{SIZE, app, assert_shown, locale_turn, shown_at};
use lintel_core::app::App;
use lintel_core::event::{Key, Modifiers};
use lintel_core::geometry::{Point, Size};
use lintel_test::Harness;
use lintel_tokens::ThemeId;
use lintel_widgets::image_view::MarqueeEvent;
use lintel_widgets::marquee::MarqueeRect;
use platen_app::Platen;
use platen_app::backend::Handoff;
use platen_app::job::Stage;
use platen_app::job::pipeline::JobMsg;
use platen_app::msg::{Detail, Msg, Pick};
use platen_app::preview::CanvasMsg;
use platen_app::quick_actions::{self, Command};
use platen_backend::{BackendEvent, BackendThread, MOCK_OFFICE, MockBackend, MockControl};
use platen_output::MemFs;

static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
	SERIAL.lock().unwrap_or_else(PoisonError::into_inner)
}

fn rig() -> Rig {
	Rig::new(
		Detail::Advanced,
		ThemeId::AfterglowDark,
		"en-CA",
		SIZE.0,
		SIZE.1,
	)
}

fn draw(rig: &mut Rig) {
	let rect = MarqueeRect {
		centre: Point::new(40.0, 40.0),
		size: Size::new(60.0, 50.0),
		angle: 0.0,
	};
	rig.send(Msg::Canvas(CanvasMsg::Marquee(MarqueeEvent::Create(rect))));
}

/// Which of the four commands are on, in the strip's order.
fn enabled(app: &Platen) -> [bool; 4] {
	Command::ALL.map(|command| command.enabled(app))
}

/// What the strip says, in order: id, accessible name and whether the button is dimmed.
fn strip(app: &Platen) -> Vec<(&'static str, String, bool)> {
	quick_actions::actions(app)
		.actions()
		.iter()
		.map(|action| (action.id, action.tooltip_text(), action.disabled))
		.collect()
}

// --- One table ---------------------------------------------------------------------------------

#[test]
fn the_strip_is_four_buttons_in_order_named_with_their_keys() {
	let _turn = locale_turn();
	let ui = shown_at(
		app(Detail::Advanced, SIZE.1),
		ThemeId::AfterglowDark,
		"en-CA",
		SIZE.0,
		SIZE.1,
	);
	let strip = strip(ui.app());
	let ids: Vec<_> = strip.iter().map(|(id, ..)| *id).collect();
	assert_eq!(ids, ["new-scan", "save", "undo", "redo"]);
	let names: Vec<_> = strip.iter().map(|(_, name, _)| name.as_str()).collect();
	assert_eq!(
		names,
		[
			"New scan (Ctrl+P)",
			"Save (Ctrl+S)",
			"Undo (Ctrl+Z)",
			"Redo (Ctrl+Shift+Z)"
		]
	);
}

#[test]
fn a_button_and_its_menu_row_are_one_command() {
	let _turn = locale_turn();
	let rig = rig();
	let app = rig.app();
	let actions = quick_actions::actions(app);
	for (action, command) in actions.actions().iter().zip(Command::ALL) {
		let item = command.item(app);
		let row = format!("{item:?}");
		// The row holds the button's label, key, availability and message: the button was made from it.
		assert!(
			row.contains(&format!("{:?}", action.on_select)),
			"{}: {row}",
			action.id
		);
		assert!(
			row.contains(&format!("{:?}", action.label)),
			"{}: {row}",
			action.id
		);
		assert_eq!(action.disabled, !command.enabled(app), "{}", action.id);
		assert_eq!(
			format!("{:?}", action.on_select),
			format!("{:?}", command.message()),
			"{}",
			action.id
		);
		assert_eq!(
			action.shortcut.map(|key| key.label()),
			Some(platen_app::shortcuts::text(shortcut_row(command))),
			"{}",
			action.id
		);
	}
}

fn shortcut_row(command: Command) -> platen_app::i18n::Key {
	use platen_app::i18n::keys;
	match command {
		Command::NewScan => keys::PLATEN_SHORTCUTS_PREVIEW,
		Command::Save => keys::PLATEN_SHORTCUTS_SAVE_PAGES,
		Command::Undo => keys::PLATEN_SHORTCUTS_UNDO,
		Command::Redo => keys::PLATEN_SHORTCUTS_REDO,
	}
}

// --- When each is on ---------------------------------------------------------------------------

#[test]
fn undo_and_redo_follow_the_history_and_new_scan_follows_the_scanner() {
	let _serial = serial();
	let mut rig = rig();
	// A finished preview, nothing drawn: New scan is on, the rest are off.
	assert_eq!(enabled(rig.app()), [true, false, false, false]);
	draw(&mut rig);
	assert_eq!(enabled(rig.app()), [true, false, true, false]);
	rig.send(Msg::History(platen_app::history::HistoryMsg::Undo));
	assert_eq!(enabled(rig.app()), [true, false, false, true]);
	// With no scanner open nothing runs a scan.
	let none = Platen::new();
	assert_eq!(enabled(&none), [false; 4]);
}

#[test]
fn the_buttons_are_pressed_by_real_clicks() {
	let _serial = serial();
	let mut rig = rig();
	draw(&mut rig);
	assert_eq!(rig.app().preview_state().selections().len(), 1);
	rig.ui.click_named("Undo (Ctrl+Z)");
	rig.ui.pump();
	assert_eq!(rig.app().preview_state().selections().len(), 0);
	rig.ui.click_named("Redo (Ctrl+Shift+Z)");
	rig.ui.pump();
	assert_eq!(rig.app().preview_state().selections().len(), 1);
	// A dimmed button does nothing when pressed.
	rig.ui.click_named("Redo (Ctrl+Shift+Z)");
	rig.ui.pump();
	assert_eq!(rig.app().preview_state().selections().len(), 1);
	rig.ui.click_named("Save (Ctrl+S)");
	rig.ui.pump();
	assert_ne!(rig.app().job().stage, Stage::Saving);
}

#[test]
fn the_keys_of_the_strip_work_from_the_window() {
	let _serial = serial();
	let mut rig = rig();
	draw(&mut rig);
	let ctrl = Modifiers::CTRL;
	rig.ui.press_with(Key::Character("z".into()), ctrl);
	rig.ui.pump();
	assert_eq!(rig.app().preview_state().selections().len(), 0, "Ctrl+Z");
	rig.ui.press_with(Key::Character("y".into()), ctrl);
	rig.ui.pump();
	assert_eq!(rig.app().preview_state().selections().len(), 1, "Ctrl+Y");
	// Ctrl+S with no pages held does nothing, whatever the focus.
	rig.ui.press_with(Key::Character("s".into()), ctrl);
	rig.ui.pump();
	assert_ne!(rig.app().job().stage, Stage::Saving);
}

#[test]
fn the_window_title_is_the_scanner_and_the_bar_centre_is_the_same_name() {
	let _turn = locale_turn();
	let mut ui = shown_at(
		app(Detail::Advanced, SIZE.1),
		ThemeId::AfterglowDark,
		"en-CA",
		SIZE.0,
		SIZE.1,
	);
	assert_eq!(
		ui.app().window_title().resolve(),
		ui.app().instance_name().unwrap()
	);
	assert_eq!(ui.app().title().resolve(), "Platen");
	assert!(ui.a11y_text().contains("Platen Mock Flatbed"));
	let none = shown_at(
		Platen::new(),
		ThemeId::AfterglowDark,
		"en-CA",
		SIZE.0,
		SIZE.1,
	);
	assert_eq!(none.app().window_title().resolve(), "Platen");
}

// --- Goldens -----------------------------------------------------------------------------------

#[test]
fn golden_the_title_bar_with_the_strip_enabled() {
	let _serial = serial();
	let mut rig = rig();
	draw(&mut rig);
	rig.send(Msg::History(platen_app::history::HistoryMsg::Undo));
	rig.send(Msg::History(platen_app::history::HistoryMsg::Redo));
	draw(&mut rig);
	rig.send(Msg::History(platen_app::history::HistoryMsg::Undo));
	// New scan, Undo and Redo are on; Save is off (no feeder holds pages).
	assert_eq!(enabled(rig.app()), [true, false, true, true]);
	assert_shown(&mut rig.ui, "quick-actions/enabled", &[1.0, 2.0]);
}

#[test]
fn golden_the_title_bar_with_the_strip_disabled() {
	let _turn = locale_turn();
	let mut ui = shown_at(
		app(Detail::Advanced, SIZE.1),
		ThemeId::AfterglowDark,
		"en-CA",
		SIZE.0,
		SIZE.1,
	);
	assert_eq!(enabled(ui.app()), [true, false, false, false]);
	assert_shown(&mut ui, "quick-actions/disabled", &[1.0]);
}

#[test]
fn golden_the_title_bar_with_no_scanner() {
	let _turn = locale_turn();
	let mut ui = shown_at(
		Platen::new(),
		ThemeId::AfterglowDark,
		"en-CA",
		SIZE.0,
		SIZE.1,
	);
	assert_shown(&mut ui, "quick-actions/no-scanner", &[1.0]);
}

#[test]
fn golden_the_title_bar_in_the_light_theme_and_the_pseudo_locales() {
	let _turn = locale_turn();
	for (theme, locale, name) in [
		(ThemeId::AfterglowLight, "en-CA", "quick-actions/light"),
		(ThemeId::AfterglowDark, "en-XA", "quick-actions/en-xa"),
		(ThemeId::AfterglowDark, "ar-XB", "quick-actions/ar-xb"),
	] {
		let mut ui = shown_at(app(Detail::Advanced, SIZE.1), theme, locale, SIZE.0, SIZE.1);
		assert_shown(&mut ui, name, &[1.0]);
	}
	shown_at(
		Platen::new(),
		ThemeId::AfterglowDark,
		"en-CA",
		SIZE.0,
		SIZE.1,
	);
}

#[test]
fn a_narrow_window_collapses_the_strip_and_the_menu_keeps_the_commands() {
	let _turn = locale_turn();
	let mut ui = shown_at(
		app(Detail::Advanced, 720.0),
		ThemeId::AfterglowDark,
		"en-CA",
		520.0,
		720.0,
	);
	let names = ui.names();
	assert!(
		!names.iter().any(|name| name == "Undo (Ctrl+Z)"),
		"the strip is left out: {names:?}"
	);
	assert!(!names.iter().any(|name| name == "Quick actions"));
	assert_shown(&mut ui, "quick-actions/narrow", &[1.0]);
	// The menu holds the same four commands.
	ui.click_named("Menu");
	ui.pump();
	let names = ui.names();
	for label in ["New scan", "Save", "Undo", "Redo"] {
		assert!(names.iter().any(|name| name == label), "{label}: {names:?}");
	}
	// At the default width the strip is there.
	let mut wide = shown_at(
		app(Detail::Advanced, 720.0),
		ThemeId::AfterglowDark,
		"en-CA",
		SIZE.0,
		SIZE.1,
	);
	assert!(wide.names().iter().any(|name| name == "Quick actions"));
}

#[test]
fn golden_the_open_menu_starts_with_the_strip_commands() {
	let _serial = serial();
	let mut rig = rig();
	draw(&mut rig);
	rig.ui.click_named("Menu");
	rig.ui.pump();
	assert_shown(&mut rig.ui, "quick-actions/menu", &[1.0]);
}

#[test]
fn golden_a_tooltip_names_the_button_and_its_key() {
	let _serial = serial();
	let mut rig = rig();
	draw(&mut rig);
	rig.ui.hover_named("Undo (Ctrl+Z)");
	rig.ui.advance(1200);
	rig.ui.pump();
	assert_shown(&mut rig.ui, "quick-actions/tooltip", &[1.0]);
}

// --- The held pages of a feeder scan -----------------------------------------------------------

struct Feeder {
	app: Platen,
	events: Receiver<BackendEvent>,
	jobs: Receiver<JobMsg>,
	control: MockControl,
}

impl Feeder {
	fn until(&mut self, what: &str, done: impl Fn(&Platen) -> bool) {
		let end = Instant::now() + Duration::from_secs(60);
		while !done(&self.app) {
			assert!(Instant::now() < end, "the app never got there: {what}");
			while let Ok(job) = self.jobs.try_recv() {
				let _ = self.app.update(Msg::Job(job));
			}
			if let Ok(event) = self.events.recv_timeout(Duration::from_millis(5)) {
				let _ = self.app.update(Msg::Backend(event));
			}
		}
	}

	fn send(&mut self, message: Msg) {
		let _ = self.app.update(message);
	}
}

/// The Office's feeder with three sheets, scanned: the pages wait for Save.
fn held() -> Feeder {
	let (tx, events) = mpsc::channel();
	let (jtx, jobs) = mpsc::channel();
	let control = MockControl::new();
	let fs = MemFs::new();
	fs.add_dir("/home/ada/Pictures/Scans");
	let thread = BackendThread::spawn(
		Box::new(MockBackend::new().with_control(control.clone())),
		tx,
	);
	let app = Platen::new()
		.with_detail(Detail::Advanced)
		.with_date("2026-12-12".to_string())
		.with_fs(Arc::new(fs))
		.with_memory_spill()
		.with_dirs(platen_output::UserDirs {
			home: Some("/home/ada".into()),
			pictures: Some("/home/ada/Pictures".into()),
		})
		.with_mock_control(control.clone())
		.with_job_sink(Arc::new(move |message| {
			let _ = jtx.send(message);
		}));
	let mut feeder = Feeder {
		app,
		events,
		jobs,
		control,
	};
	feeder.send(Msg::BackendStarted(Handoff::new(thread)));
	feeder.until("a scanner", |app| app.form().caps.is_some());
	feeder.send(Msg::Pick(Pick::Scanner, 1));
	feeder.until("the Office", |app| {
		app.form()
			.caps
			.as_ref()
			.is_some_and(|c| c.sources.len() == 3)
	});
	feeder.send(Msg::Pick(Pick::Source, 1));
	feeder.until("the feeder", |app| app.form().feeder());
	feeder.until("the feeder's sheet", |app| {
		app.form().glass().height > 350.0
	});
	feeder.send(Msg::Colour(0));
	feeder.send(Msg::Pick(Pick::Resolution, 0));
	feeder.send(Msg::Folder("~/Pictures/Scans".into()));
	feeder.send(Msg::Pick(Pick::Format, 3));
	feeder.control.load_feeder(MOCK_OFFICE, 3);
	feeder.send(Msg::Scan);
	feeder.until("the pages", |app| app.pages_waiting());
	feeder
}

#[test]
fn save_is_on_while_a_feeder_scan_holds_pages_and_off_without_them() {
	let _turn = locale_turn();
	let feeder = held();
	// New scan is off for a feeder (it has no preview); Save is on.
	assert_eq!(enabled(&feeder.app)[..2], [false, true]);
	let mut ui: Harness<Platen> =
		shown_at(feeder.app, ThemeId::AfterglowDark, "en-CA", SIZE.0, SIZE.1);
	assert!(ui.names().iter().any(|name| name == "Save (Ctrl+S)"));
	assert_shown(&mut ui, "quick-actions/save-enabled", &[1.0]);
	// The strip's Save is the Save under the page strip: it writes the file.
	ui.click_named("Save (Ctrl+S)");
	ui.pump();
	assert_eq!(ui.app().job().stage, Stage::Saving);
	assert!(!quick_actions::can_save(ui.app()));
}

#[test]
fn ctrl_s_saves_the_held_pages_once() {
	let _turn = locale_turn();
	let feeder = held();
	let mut ui = shown_at(feeder.app, ThemeId::AfterglowDark, "en-CA", SIZE.0, SIZE.1);
	ui.press_with(Key::Character("s".into()), Modifiers::CTRL);
	ui.pump();
	assert_eq!(ui.app().job().stage, Stage::Saving);
}
