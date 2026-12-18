// The feeder on screen (WP-PLT-17): the page strip, the feeder's settings, the empty toast and the jam dialog.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Goldens in `tests/golden/feeder/`. The disk is `MemFs` and the spill is memory, so the folder in the column is the same on
//! every machine; the pages are the mock Office's own. Advanced, dark, 1120 by 720, `en-CA`, unless the name says otherwise.

mod common;

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use common::{SIZE, assert_shown, locale_turn, shown_at};
use lintel_core::app::App;
use lintel_test::Harness;
use lintel_tokens::ThemeId;
use platen_app::Platen;
use platen_app::backend::Handoff;
use platen_app::dialogs::jam;
use platen_app::i18n;
use platen_app::job::Stage;
use platen_app::job::pipeline::JobMsg;
use platen_app::msg::{Detail, Msg, Pick};
use platen_backend::{BackendEvent, BackendThread, MOCK_OFFICE, MockBackend, MockControl};
use platen_output::MemFs;

struct Rig {
	app: Platen,
	events: Receiver<BackendEvent>,
	jobs: Receiver<JobMsg>,
	control: MockControl,
}

impl Rig {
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

/// The Office's feeder with `sheets` sheets, both sides when asked, into a disk in memory.
fn rig(duplex: bool, sheets: u32) -> Rig {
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
	let mut rig = Rig {
		app,
		events,
		jobs,
		control,
	};
	rig.send(Msg::BackendStarted(Handoff::new(thread)));
	rig.until("a scanner", |app| app.form().caps.is_some());
	rig.send(Msg::Pick(Pick::Scanner, 1));
	rig.until("the Office", |app| {
		app.form()
			.caps
			.as_ref()
			.is_some_and(|c| c.sources.len() == 3)
	});
	rig.send(Msg::Pick(Pick::Source, 1));
	rig.until("the feeder", |app| app.form().feeder());
	rig.until("the feeder's sheet", |app| {
		app.form().glass().height > 350.0
	});
	if duplex {
		rig.send(Msg::Duplex(true));
		rig.until("both sides", |app| app.form().duplex());
		rig.until("the duplex sheet", |app| app.form().glass().height > 350.0);
	}
	rig.send(Msg::Colour(0));
	rig.send(Msg::Pick(Pick::Resolution, 0));
	rig.send(Msg::Folder("~/Pictures/Scans".into()));
	rig.send(Msg::Pick(Pick::Format, 3));
	rig.control.load_feeder(MOCK_OFFICE, sheets);
	rig
}

/// A scan whose pages wait for Save.
fn scanned(duplex: bool, sheets: u32) -> Rig {
	let mut rig = rig(duplex, sheets);
	rig.send(Msg::Scan);
	rig.until("the pages", |app| app.pages_waiting());
	rig
}

fn show(rig: Rig, theme: ThemeId, locale: &str) -> Harness<Platen> {
	shown_at(rig.app, theme, locale, SIZE.0, SIZE.1)
}

#[test]
fn golden_strip_with_no_page_yet() {
	let _turn = locale_turn();
	let mut rig = rig(false, 3);
	rig.send(Msg::Scan);
	assert_eq!(rig.app.job().stage, Stage::Scanning);
	let mut ui = show(rig, ThemeId::AfterglowDark, "en-CA");
	assert_shown(&mut ui, "feeder/strip-zero", &[1.0]);
}

#[test]
fn golden_strip_with_three_pages() {
	let _turn = locale_turn();
	let rig = scanned(false, 3);
	let mut ui = show(rig, ThemeId::AfterglowDark, "en-CA");
	assert_shown(&mut ui, "feeder/strip-three", &[1.0, 2.0]);
}

#[test]
fn golden_strip_with_nine_pages_scrolls() {
	let _turn = locale_turn();
	let rig = scanned(false, 9);
	assert_eq!(rig.app.feeder().unwrap().pages.len(), 9);
	let mut ui = show(rig, ThemeId::AfterglowDark, "en-CA");
	assert_shown(&mut ui, "feeder/strip-nine", &[1.0]);
}

#[test]
fn golden_strip_of_a_duplex_scan_marks_the_sides() {
	let _turn = locale_turn();
	for (theme, locale, name) in [
		(ThemeId::AfterglowDark, "en-CA", "strip-duplex"),
		(ThemeId::AfterglowLight, "en-CA", "strip-duplex-light"),
		(ThemeId::AfterglowDark, "en-XA", "strip-duplex-en-xa"),
		(ThemeId::AfterglowDark, "ar-XB", "strip-duplex-ar-xb"),
	] {
		let rig = scanned(true, 2);
		assert_eq!(rig.app.feeder().unwrap().pages.len(), 4);
		let mut ui = show(rig, theme, locale);
		assert_shown(&mut ui, &format!("feeder/{name}"), &[1.0]);
	}
	i18n::set_locale("en-CA");
}

#[test]
fn golden_strip_after_a_turn_a_removal_and_a_move() {
	let _turn = locale_turn();
	let mut rig = scanned(false, 3);
	let ids: Vec<u64> = rig
		.app
		.feeder()
		.unwrap()
		.pages
		.iter()
		.map(|p| u64::from(p.id.0))
		.collect();
	rig.send(Msg::Pages(platen_app::job::feeder::PagesMsg::Rotate(
		ids[0],
	)));
	rig.send(Msg::Pages(platen_app::job::feeder::PagesMsg::Move(
		ids[2], 0,
	)));
	rig.send(Msg::Pages(platen_app::job::feeder::PagesMsg::Tick(
		ids[1], false,
	)));
	let mut ui = show(rig, ThemeId::AfterglowDark, "en-CA");
	assert_shown(&mut ui, "feeder/strip-edited", &[1.0]);
}

#[test]
fn golden_the_feeders_settings() {
	let _turn = locale_turn();
	for (theme, name) in [
		(ThemeId::AfterglowDark, "settings"),
		(ThemeId::AfterglowLight, "settings-light"),
	] {
		let rig = rig(true, 3);
		let app = rig.app.with_height(1100.0);
		let mut ui = shown_at(app, theme, "en-CA", SIZE.0, 1100.0);
		assert_shown(&mut ui, &format!("feeder/{name}"), &[1.0]);
	}
}

#[test]
fn golden_the_empty_feeder_toast() {
	let _turn = locale_turn();
	let mut rig = rig(false, 0);
	rig.send(Msg::Scan);
	rig.until("the job to end", |app| {
		app.job().stage == Stage::Idle && app.job().last().is_some()
	});
	assert_eq!(rig.app.toast_count(), 1);
	let mut ui = show(rig, ThemeId::AfterglowDark, "en-CA");
	assert_shown(&mut ui, "feeder/empty", &[1.0]);
}

fn jam_dialog(
	pages: u32,
	theme: ThemeId,
	locale: &str,
) -> Harness<lintel_widgets::dialog::MessageDialog> {
	i18n::set_locale(locale);
	let dialog = lintel_widgets::dialog::MessageDialog::new(
		jam::spec(pages),
		platen_app::view::STYLE,
		Arc::new(|_| {}),
	);
	let (width, height) = jam::SIZE;
	let mut ui = Harness::builder()
		.size(width, height)
		.theme(theme)
		.locale(locale)
		.build(dialog);
	i18n::set_locale(locale);
	ui.pump();
	ui
}

#[test]
fn golden_the_jam_dialog() {
	let _turn = locale_turn();
	for (theme, locale, name) in [
		(ThemeId::AfterglowDark, "en-CA", "jam"),
		(ThemeId::AfterglowLight, "en-CA", "jam-light"),
		(ThemeId::AfterglowDark, "en-XA", "jam-en-xa"),
		(ThemeId::AfterglowDark, "ar-XB", "jam-ar-xb"),
	] {
		let mut ui = jam_dialog(3, theme, locale);
		assert_shown(&mut ui, &format!("feeder/{name}"), &[1.0]);
	}
	let mut ui = jam_dialog(1, ThemeId::AfterglowDark, "en-CA");
	assert_shown(&mut ui, "feeder/jam-one-page", &[1.0]);
	i18n::set_locale("en-CA");
}

#[test]
fn the_jam_dialogs_buttons_mean_what_they_say() {
	use lintel_widgets::dialog::DialogAnswer;
	use platen_app::job::feeder::JamAnswer;
	assert_eq!(
		jam::meaning(DialogAnswer::Button(jam::CONTINUE)),
		JamAnswer::Continue
	);
	assert_eq!(
		jam::meaning(DialogAnswer::Button(jam::SAVE)),
		JamAnswer::Save
	);
	assert_eq!(
		jam::meaning(DialogAnswer::Button(jam::DISCARD)),
		JamAnswer::Discard
	);
	assert_eq!(jam::meaning(DialogAnswer::Dismissed), JamAnswer::Dismissed);
	let spec = jam::spec(3);
	assert_eq!(spec.default_id(), Some(jam::CONTINUE));
	assert_eq!(spec.default_label().as_deref(), Some("Continue"));
	let labels: Vec<String> = spec.buttons().iter().map(|b| b.label.resolve()).collect();
	assert_eq!(labels, ["Discard", "Save what is scanned", "Continue"]);
}

#[test]
fn the_jam_dialog_says_what_the_table_says() {
	let _turn = locale_turn();
	let mut ui = jam_dialog(4, ThemeId::AfterglowDark, "en-CA");
	let tree = lintel_core::a11y::dump(&ui.runtime().accessibility());
	assert!(tree.contains("A page is stuck in the feeder."), "{tree}");
	assert!(
		tree.contains("Clear it, then continue. 4 pages are scanned so far."),
		"{tree}"
	);
}

#[test]
fn golden_the_pages_choice_in_the_output_section() {
	let _turn = locale_turn();
	let mut rig = rig(false, 3);
	for section in [
		platen_app::msg::Section::Scan,
		platen_app::msg::Section::Area,
	] {
		rig.send(Msg::Section(section));
	}
	rig.send(Msg::OneFile(true));
	let app = rig.app.with_height(1100.0);
	let mut ui = shown_at(app, ThemeId::AfterglowDark, "en-CA", SIZE.0, 1100.0);
	assert_shown(&mut ui, "feeder/output-pages", &[1.0]);
}
