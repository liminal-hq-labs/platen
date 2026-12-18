// The scan job on screen: a scan with progress, the results strip with the saved toast, and the cancelled and error states.
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! WP-PLT-12's goldens (`tests/golden/scan/`). The disk is `MemFs` so the folder in the column and the status bar is the
//! same on every machine; the picture is the mock's. The progress frame is made with the backend's events written by hand,
//! so the percent does not depend on how fast a thread ran. Advanced, dark, 1120 by 720, first.

mod common;

use std::sync::Arc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use common::{SIZE, assert_shown, shown_at};
use lintel_core::app::App;
use lintel_tokens::ThemeId;
use platen_app::Platen;
use platen_app::backend::Handoff;
use platen_app::job::pipeline::JobMsg;
use platen_app::msg::{Detail, Msg, NumberField, Pick};
use platen_app::preview::{CanvasMsg, Phase};
use platen_backend::{BackendEvent, BackendThread, JobKind, MockBackend};
use platen_core::{ColourSpace, PageParams, Rect};
use platen_output::MemFs;

const PX: f64 = 25.4 / 75.0;

struct Rig {
	app: Platen,
	events: mpsc::Receiver<BackendEvent>,
	jobs: mpsc::Receiver<JobMsg>,
	fs: MemFs,
}

impl Rig {
	fn until(&mut self, done: impl Fn(&Platen) -> bool) {
		let end = Instant::now() + Duration::from_secs(30);
		while !done(&self.app) {
			assert!(Instant::now() < end, "the app never got there");
			while let Ok(job) = self.jobs.try_recv() {
				let _ = self.app.update(Msg::Job(job));
			}
			if let Ok(event) = self.events.recv_timeout(Duration::from_millis(5)) {
				let _ = self.app.update(Msg::Backend(event));
			}
		}
	}

	fn select(&mut self, px: (u32, u32, u32, u32)) {
		let rect = Rect::new(
			f64::from(px.0) * PX,
			f64::from(px.1) * PX,
			f64::from(px.2) * PX,
			f64::from(px.3) * PX,
		);
		self.app
			.preview_state_mut()
			.selections_mut()
			.add(rect)
			.unwrap();
	}
}

/// A window with a finished preview on the mock flatbed, writing to `/home/ada/Pictures/Scans` on a disk in memory.
fn rig() -> Rig {
	rig_slow(None)
}

/// The same, with every row taking `slow_ms` to arrive, so a job can be stopped part way.
fn rig_slow(slow_ms: Option<u64>) -> Rig {
	let (tx, events) = mpsc::channel();
	let (jtx, jobs) = mpsc::channel();
	let fs = MemFs::new();
	fs.add_dir("/home/ada/Pictures/Scans");
	let mut backend = MockBackend::new();
	if let Some(ms) = slow_ms {
		backend = backend.with_fault(
			platen_backend::MOCK_FLATBED,
			platen_backend::Fault::SlowRows(Duration::from_millis(ms)),
		);
	}
	let thread = BackendThread::spawn(Box::new(backend), tx);
	let app = Platen::new()
		.with_detail(Detail::Advanced)
		.with_date("2026-12-12".to_string())
		.with_fs(Arc::new(fs.clone()))
		.with_dirs(platen_output::UserDirs {
			home: Some("/home/ada".into()),
			pictures: Some("/home/ada/Pictures".into()),
		})
		.with_job_sink(Arc::new(move |message| {
			let _ = jtx.send(message);
		}));
	let mut rig = Rig {
		app,
		events,
		jobs,
		fs,
	};
	let _ = rig.app.update(Msg::BackendStarted(Handoff::new(thread)));
	rig.until(|app| app.form().caps.is_some());
	let _ = rig.app.update(Msg::Folder("~/Pictures/Scans".into()));
	let dpi = rig.app.form().preview_request().unwrap().resolution;
	let _ = rig
		.app
		.update(Msg::Number(NumberField::Resolution, dpi.to_string()));
	let _ = rig.app.update(Msg::Pick(Pick::Format, 1));
	let _ = rig.app.update(Msg::Preview);
	rig.until(|app| app.preview_state().phase() == Phase::Done);
	rig
}

/// The window with the Scan and Area sections folded, so the Output section is in view.
fn show(mut rig: Rig) -> lintel_test::Harness<Platen> {
	for section in [
		platen_app::msg::Section::Scan,
		platen_app::msg::Section::Area,
	] {
		let _ = rig.app.update(Msg::Section(section));
	}
	shown_at(rig.app, ThemeId::AfterglowDark, "en-CA", SIZE.0, SIZE.1)
}

/// The same in a tall window, so the whole Output section is in view.
fn show_tall(mut rig: Rig) -> lintel_test::Harness<Platen> {
	for section in [
		platen_app::msg::Section::Scan,
		platen_app::msg::Section::Area,
	] {
		let _ = rig.app.update(Msg::Section(section));
	}
	shown_at(
		rig.app.with_height(1100.0),
		ThemeId::AfterglowDark,
		"en-CA",
		SIZE.0,
		1100.0,
	)
}

#[test]
fn golden_scanning_with_progress() {
	let mut rig = rig();
	rig.select((40, 30, 90, 60));
	rig.select((200, 120, 60, 90));
	let _ = rig.app.update(Msg::Scan);
	assert!(rig.app.job().busy());
	// The first pass is 41% in, by the events the backend would send.
	let params = PageParams {
		width: 90,
		height: Some(100),
		space: ColourSpace::Rgb,
		depth: 8,
		dpi: 75,
	};
	let _ = rig.app.update(Msg::Backend(BackendEvent::PageStarted {
		job: JobKind::Scan,
		page: 0,
		params,
	}));
	let _ = rig.app.update(Msg::Backend(BackendEvent::Rows {
		page: 0,
		first_row: 0,
		row_count: 41,
		data: vec![0; 41 * params.bytes_per_row()],
	}));
	assert_eq!(
		rig.app.job().percent(),
		20,
		"41% of the first of two passes"
	);
	let mut ui = show(rig);
	assert_shown(&mut ui, "scan/scanning", &[1.0]);
}

#[test]
fn golden_saved_with_the_results_strip_and_toast() {
	let mut rig = rig();
	rig.select((40, 30, 90, 60));
	rig.select((200, 120, 60, 90));
	let _ = rig.app.update(Msg::Scan);
	rig.until(|app| app.job().last().is_some());
	assert_eq!(rig.fs.files().len(), 2);
	let mut ui = show(rig);
	assert_shown(&mut ui, "scan/saved", &[1.0, 2.0]);
}

#[test]
fn golden_cancelled_with_some_saved() {
	let mut rig = rig_slow(Some(2));
	rig.select((40, 30, 90, 60));
	rig.select((200, 220, 60, 50));
	let _ = rig.app.update(Msg::Scan);
	rig.until(|app| !app.job().results().is_empty());
	let _ = rig.app.update(Msg::Canvas(CanvasMsg::Cancel));
	rig.until(|app| app.job().last().is_some());
	let last = rig.app.job().last().unwrap();
	assert_eq!((last.saved, last.cancelled), (1, true));
	let mut ui = show(rig);
	assert_shown(&mut ui, "scan/cancelled", &[1.0]);
}

#[test]
fn golden_destination_missing_is_inline_at_save_to() {
	let mut rig = rig();
	let _ = rig.app.update(Msg::Folder("~/Pictures/Scans-2026".into()));
	let _ = rig.app.update(Msg::Scan);
	let mut ui = show_tall(rig);
	assert_shown(&mut ui, "scan/folder-missing", &[1.0]);
}

#[test]
fn golden_invalid_template_marks_the_field() {
	let mut rig = rig();
	let _ = rig.app.update(Msg::Template("scan_{foo}".into()));
	let mut ui = show_tall(rig);
	assert_shown(&mut ui, "scan/template-invalid", &[1.0]);
}
