// The scan job on screen: a scan with progress, the results strip with the saved toast, and the cancelled and error states.
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! WP-PLT-12's goldens (`tests/golden/scan/`). The disk is `MemFs` so the folder in the column and the status bar is the
//! same on every machine; the picture is the mock's. The progress frame is made with the backend's events written by hand,
//! so the percent does not depend on how fast a thread ran. Advanced, dark, 1120 by 720, first.

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::gate::{Gate, Gated};
use common::{SIZE, assert_shown, until};
use lintel_test::Harness;
use lintel_tokens::ThemeId;
use platen_app::Platen;
use platen_app::job::pipeline::JobMsg;
use platen_app::msg::{Detail, Msg, NumberField, Pick};
use platen_app::preview::{CanvasMsg, Phase};
use platen_backend::{BackendEvent, JobKind, MockBackend};
use platen_core::{ColourSpace, PageParams, Rect};
use platen_output::MemFs;

const PX: f64 = 25.4 / 75.0;

struct Rig {
	ui: Harness<Platen>,
	fs: MemFs,
	gate: Gate,
}

impl Rig {
	fn app(&self) -> &Platen {
		self.ui.app()
	}

	fn until(&mut self, done: impl Fn(&Platen) -> bool) {
		until(&mut self.ui, "the app never got there", done);
	}

	fn send(&mut self, message: Msg) {
		self.ui.dispatch(message);
	}

	fn select(&mut self, px: (u32, u32, u32, u32)) {
		let rect = Rect::new(
			f64::from(px.0) * PX,
			f64::from(px.1) * PX,
			f64::from(px.2) * PX,
			f64::from(px.3) * PX,
		);
		self.ui
			.runtime()
			.app_mut_for_tests()
			.preview_state_mut()
			.selections_mut()
			.add(rect)
			.unwrap();
	}

	/// Every task has answered, so a frame never catches a picture between its draft and its full version.
	fn settle(&mut self) {
		self.ui.run_until_idle();
		self.shown();
	}

	/// The window as a reader would have it now: the announcements the set-up made (Connecting…) are said and gone.
	fn shown(&mut self) {
		self.ui.drain_announcements();
	}
}

/// A window with a finished preview on the mock flatbed, writing to `/home/ada/Pictures/Scans` on a disk in memory.
fn rig() -> Rig {
	rig_at(None, SIZE.1)
}

/// The same, with every row taking `slow_ms` to arrive, so a job can be stopped part way.
fn rig_slow(slow_ms: Option<u64>) -> Rig {
	rig_at(slow_ms, SIZE.1)
}

/// The same in a window `height` tall, with the Scan and Area sections folded so the Output section is in view.
fn rig_at(slow_ms: Option<u64>, height: f64) -> Rig {
	let fs = MemFs::new();
	fs.add_dir("/home/ada/Pictures/Scans");
	let mut backend = MockBackend::new();
	if let Some(ms) = slow_ms {
		backend = backend.with_fault(
			platen_backend::MOCK_FLATBED,
			platen_backend::Fault::SlowRows(Duration::from_millis(ms)),
		);
	}
	let gate = Gate::new();
	let wrapped = Gated(backend, gate.clone());
	let app = Platen::new()
		.with_detail(Detail::Advanced)
		.with_height(height as f32)
		.with_detection_held(true)
		.with_date("2026-12-12".to_string())
		.with_fs(Arc::new(fs.clone()))
		.with_dirs(platen_output::UserDirs {
			home: Some("/home/ada".into()),
			pictures: Some("/home/ada/Pictures".into()),
		})
		.with_backend_factory(move || Box::new(wrapped));
	let ui = Harness::builder()
		.size(SIZE.0, height)
		.theme(ThemeId::AfterglowDark)
		.locale("en-CA")
		.render_frames(false)
		.build(app);
	platen_app::i18n::set_locale("en-CA");
	let mut rig = Rig { ui, fs, gate };
	rig.until(|app| app.form().caps.is_some());
	rig.send(Msg::Folder("~/Pictures/Scans".into()));
	let dpi = rig.app().form().preview_request().unwrap().resolution;
	rig.send(Msg::Number(NumberField::Resolution, dpi.to_string()));
	rig.send(Msg::Pick(Pick::Format, 1));
	rig.send(Msg::Preview);
	rig.until(|app| app.preview_state().phase() == Phase::Done);
	rig
}

/// Folds the Scan and Area sections, so the Output section is in view.
fn fold(rig: &mut Rig) {
	for section in [
		platen_app::msg::Section::Scan,
		platen_app::msg::Section::Area,
	] {
		rig.send(Msg::Section(section));
	}
}

#[test]
fn golden_scanning_with_progress() {
	let mut rig = rig();
	rig.select((40, 30, 90, 60));
	rig.select((200, 120, 60, 90));
	// The scanner is held before it says anything, so the picture is of 41% by the events written here, not by a thread's speed.
	let _hold = rig.gate.close();
	rig.send(Msg::Scan);
	assert!(rig.app().job().busy());
	// The first pass is 41% in: the page's start as the backend sends it, and the rows as the router reports them.
	let params = PageParams {
		width: 90,
		height: Some(100),
		space: ColourSpace::Rgb,
		depth: 8,
		dpi: 75,
	};
	rig.send(Msg::Backend(BackendEvent::PageStarted {
		job: JobKind::Scan,
		page: 0,
		params,
	}));
	rig.send(Msg::Job(JobMsg::Progress { rows: 41 }));
	assert_eq!(
		rig.app().job().percent(),
		20,
		"41% of the first of two passes"
	);
	fold(&mut rig);
	rig.shown();
	assert_shown(&mut rig.ui, "scan/scanning", &[1.0]);
}

#[test]
fn golden_saved_with_the_results_strip_and_toast() {
	let mut rig = rig();
	rig.select((40, 30, 90, 60));
	rig.select((200, 120, 60, 90));
	rig.send(Msg::Scan);
	rig.until(|app| app.job().last().is_some());
	assert_eq!(rig.fs.files().len(), 2);
	fold(&mut rig);
	rig.settle();
	assert_shown(&mut rig.ui, "scan/saved", &[1.0, 2.0]);
}

#[test]
fn golden_cancelled_with_some_saved() {
	let mut rig = rig_slow(Some(2));
	rig.select((40, 30, 90, 60));
	rig.select((200, 220, 60, 50));
	rig.send(Msg::Scan);
	rig.until(|app| !app.job().results().is_empty());
	rig.send(Msg::Canvas(CanvasMsg::Cancel));
	rig.until(|app| app.job().last().is_some());
	let last = rig.app().job().last().unwrap();
	assert_eq!((last.saved, last.cancelled), (1, true));
	fold(&mut rig);
	rig.settle();
	assert_shown(&mut rig.ui, "scan/cancelled", &[1.0]);
}

#[test]
fn golden_destination_missing_is_inline_at_save_to() {
	let mut rig = rig_at(None, 1100.0);
	rig.send(Msg::Folder("~/Pictures/Scans-2026".into()));
	rig.send(Msg::Scan);
	fold(&mut rig);
	rig.settle();
	assert_shown(&mut rig.ui, "scan/folder-missing", &[1.0]);
}

#[test]
fn golden_invalid_template_marks_the_field() {
	let mut rig = rig_at(None, 1100.0);
	rig.send(Msg::Template("scan_{foo}".into()));
	fold(&mut rig);
	rig.settle();
	assert_shown(&mut rig.ui, "scan/template-invalid", &[1.0]);
}
