// The scan job (WP-PLT-12): Scan on the mock backend into a temporary folder, Cancel, the checks before it, and the rule
// that a scan is the picture the preview showed.
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! End to end through the app's own `update`, with a real backend thread, the pipeline worker on a plain thread and the
//! files on a real disk (a temporary folder) or in `MemFs` when the disk must break. Nothing here touches a real scanner or
//! the person's folders.

mod common;

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use lintel_core::app::App;
use platen_app::Platen;
use platen_app::backend::Handoff;
use platen_app::job::pipeline::JobMsg;
use platen_app::job::{Problem, Stage};
use platen_app::msg::{Msg, NumberField, Pick};
use platen_app::preview::CanvasMsg;
use platen_backend::{Backend, BackendEvent, BackendThread, Fault, MOCK_FLATBED, MockBackend};
use platen_core::{ColourMode, Measured, Rect, ResolvedAdjustments, resolve};
use platen_imaging::adjust::{Cancel, Geometry, measure, render};
use platen_imaging::geometry::Edge;
use platen_output::{MemFs, RealFs, UserDirs};

/// One pixel of the 75 dpi preview, in millimetres.
const PX: f64 = 25.4 / 75.0;

struct Rig {
	app: Platen,
	events: Receiver<BackendEvent>,
	jobs: Receiver<JobMsg>,
}

impl Rig {
	/// Feeds the app what the threads say until `done` holds (at most 30 seconds).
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

	fn idle(&mut self) {
		self.until(|app| !app.job().busy() && app.job().last().is_some());
	}

	fn send(&mut self, message: Msg) {
		let _ = self.app.update(message);
	}

	/// A selection over a rectangle of whole preview pixels (x, y, width, height), so a preview and a scan sample the same
	/// places.
	fn select(&mut self, px: (u32, u32, u32, u32)) -> u64 {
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
			.expect("room for a selection")
	}
}

fn rig(configure: impl FnOnce(Platen) -> Platen, slow_ms: Option<u64>) -> Rig {
	let (tx, events) = mpsc::channel();
	let (jtx, jobs) = mpsc::channel();
	let mut backend = MockBackend::new();
	if let Some(ms) = slow_ms {
		backend = backend.with_fault(MOCK_FLATBED, Fault::SlowRows(Duration::from_millis(ms)));
	}
	let thread = BackendThread::spawn(Box::new(backend), tx);
	let app = configure(
		Platen::new()
			.with_date("2026-12-12".to_string())
			.with_job_sink(Arc::new(move |message| {
				let _ = jtx.send(message);
			})),
	);
	let mut rig = Rig { app, events, jobs };
	rig.send(Msg::BackendStarted(Handoff::new(thread)));
	rig.until(|app| app.form().caps.is_some());
	rig
}

/// A rig that writes to a fresh folder on the real disk, at the preview's own resolution as PNG (lossless).
fn real_rig(slow_ms: Option<u64>) -> (Rig, tempfile::TempDir) {
	let dir = tempfile::tempdir().unwrap();
	let folder = dir.path().to_string_lossy().into_owned();
	let mut rig = rig(|app| app.with_fs(Arc::new(RealFs)), slow_ms);
	rig.send(Msg::Folder(folder));
	rig.send(Msg::Pick(Pick::Format, 1));
	let dpi = rig.app.form().preview_request().unwrap().resolution;
	rig.send(Msg::Number(NumberField::Resolution, dpi.to_string()));
	(rig, dir)
}

fn decode_png(path: &std::path::Path) -> (u32, u32, Vec<u8>) {
	let decoder = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).unwrap()));
	let mut reader = decoder.read_info().unwrap();
	let mut buf = vec![0; reader.output_buffer_size().unwrap()];
	let info = reader.next_frame(&mut buf).unwrap();
	buf.truncate(info.buffer_size());
	(info.width, info.height, buf)
}

fn names(dir: &std::path::Path) -> Vec<String> {
	let mut found: Vec<String> = std::fs::read_dir(dir)
		.unwrap()
		.map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
		.collect();
	found.sort();
	found
}

/// The mock's preview, whole, as a raster: what the app's preview picture is made from.
fn preview_raster(app: &Platen) -> platen_core::Raster {
	let mut backend = MockBackend::new();
	let info = backend
		.discover()
		.unwrap()
		.into_iter()
		.find(|d| d.id.0 == MOCK_FLATBED)
		.unwrap();
	let mut device = backend.open(&info.id).unwrap();
	let request = app.form().preview_request().unwrap();
	let mut stream = device.start(&request).unwrap();
	let params = stream.params();
	let mut data = Vec::new();
	while stream.read_rows(&mut data, 64).unwrap() > 0 {}
	let height = params.height.unwrap();
	platen_core::Raster::from_data(params, height, data).unwrap()
}

#[test]
fn one_item_is_saved_under_the_name_the_line_predicted() {
	let (mut rig, dir) = real_rig(None);
	rig.select((40, 30, 90, 60));
	let predicted = rig.app.resulting_name().unwrap();
	assert_eq!(predicted, "scan_2026-12-12_001.png");
	rig.send(Msg::Scan);
	assert!(rig.app.job().busy());
	rig.idle();
	assert_eq!(names(dir.path()), [predicted]);
	let last = rig.app.job().last().unwrap();
	assert_eq!((last.saved, last.cancelled), (1, false));
	assert_eq!(last.next_counter, 2);
	assert_eq!(rig.app.form().counter, 2, "the counter moved on");
	let (w, h, _) = decode_png(&dir.path().join("scan_2026-12-12_001.png"));
	assert_eq!((w, h), (90, 60));
	assert_eq!(rig.app.job().results().len(), 1);
	assert_eq!(rig.app.toast_count(), 1, "the saved toast");
	assert_eq!(rig.app.resulting_name().unwrap(), "scan_2026-12-12_002.png");
}

#[test]
fn a_second_scan_takes_the_first_ones_toast_down() {
	let (mut rig, _dir) = real_rig(None);
	rig.select((40, 30, 90, 60));
	for _ in 0..3 {
		rig.send(Msg::Scan);
		rig.idle();
	}
	assert_eq!(rig.app.toast_count(), 1, "only the latest saved toast");
}

#[test]
fn three_items_are_named_in_order_and_each_has_its_own_size() {
	let (mut rig, dir) = real_rig(None);
	rig.select((10, 10, 40, 40));
	rig.select((200, 20, 50, 30));
	rig.select((20, 220, 60, 50));
	assert_eq!(
		rig.app.resulting_name().unwrap(),
		"scan_2026-12-12_001.png … 003.png (3 files)"
	);
	rig.send(Msg::Scan);
	rig.idle();
	assert_eq!(
		names(dir.path()),
		[
			"scan_2026-12-12_001.png",
			"scan_2026-12-12_002.png",
			"scan_2026-12-12_003.png"
		]
	);
	let sizes: Vec<(u32, u32)> = names(dir.path())
		.iter()
		.map(|n| {
			let (w, h, _) = decode_png(&dir.path().join(n));
			(w, h)
		})
		.collect();
	assert_eq!(sizes, [(40, 40), (50, 30), (60, 50)]);
	assert_eq!(rig.app.job().last().unwrap().saved, 3);
}

#[test]
fn cancel_after_the_first_keeps_the_finished_file() {
	let (mut rig, dir) = real_rig(Some(2));
	rig.select((10, 10, 40, 40));
	rig.select((200, 20, 50, 30));
	rig.select((20, 220, 60, 50));
	rig.send(Msg::Scan);
	rig.until(|app| !app.job().results().is_empty());
	rig.send(Msg::Canvas(CanvasMsg::Cancel));
	assert_eq!(rig.app.job().stage, Stage::Cancelling);
	rig.idle();
	let last = rig.app.job().last().unwrap().clone();
	assert!(last.cancelled);
	assert!(last.saved >= 1 && last.saved < 3, "saved {}", last.saved);
	assert_eq!(names(dir.path()).len() as u32, last.saved);
	assert!(
		names(dir.path())
			.iter()
			.all(|n| !n.starts_with('.') && n.ends_with(".png")),
		"no half-written file is left"
	);
	assert_eq!(rig.app.toast_count(), 1, "the cancelled toast");
	// The scanner is free again: a preview runs.
	rig.send(Msg::Preview);
	rig.until(|app| app.preview_state().phase() == platen_app::preview::Phase::Done);
}

#[test]
fn nothing_ticked_scans_the_whole_glass() {
	let (mut rig, dir) = real_rig(None);
	rig.send(Msg::Scan);
	rig.idle();
	let files = names(dir.path());
	assert_eq!(files.len(), 1);
	let (w, h, _) = decode_png(&dir.path().join(&files[0]));
	assert!(w > 600 && h > 800, "{w} x {h}");
}

#[test]
fn a_missing_folder_is_offered_and_made_on_request() {
	let dir = tempfile::tempdir().unwrap();
	let gone = dir.path().join("Scans-2026");
	let (mut rig, _keep) = real_rig(None);
	rig.send(Msg::Folder(gone.to_string_lossy().into_owned()));
	rig.send(Msg::Scan);
	assert!(matches!(rig.app.job().problem(), Some(Problem::Missing(_))));
	assert!(!rig.app.job().busy());
	assert!(!gone.exists());
	rig.send(Msg::CreateFolder);
	assert!(rig.app.job().busy(), "Create it goes on to scan");
	rig.idle();
	assert_eq!(names(&gone).len(), 1);
}

#[test]
fn a_read_only_folder_and_a_full_disk_stop_before_the_scanner_moves() {
	let fs = MemFs::new();
	fs.add_dir("/scans");
	fs.add_dir("/ro");
	fs.set_read_only("/ro");
	let shared = fs.clone();
	let mut rig = rig(move |app| app.with_fs(Arc::new(shared)), None);
	rig.send(Msg::Folder("/ro".into()));
	rig.send(Msg::Scan);
	assert!(matches!(
		rig.app.job().problem(),
		Some(Problem::NotWritable(_))
	));
	assert!(!rig.app.job().busy());
	rig.send(Msg::Folder("/scans".into()));
	fs.set_free_space(Some(1000));
	rig.send(Msg::Scan);
	assert!(matches!(rig.app.job().problem(), Some(Problem::Full(_))));
	assert!(!rig.app.job().busy());
	// Typing in the folder field clears the problem.
	rig.send(Msg::Folder("/scans2".into()));
	assert!(rig.app.job().problem().is_none());
	assert!(fs.files().is_empty());
}

#[test]
fn the_disk_filling_mid_job_keeps_what_was_written_and_says_so() {
	let fs = MemFs::new();
	fs.add_dir("/scans");
	let shared = fs.clone();
	let mut rig = rig(move |app| app.with_fs(Arc::new(shared)), None);
	rig.send(Msg::Folder("/scans".into()));
	let dpi = rig.app.form().preview_request().unwrap().resolution;
	rig.send(Msg::Number(NumberField::Resolution, dpi.to_string()));
	rig.select((10, 10, 20, 20));
	rig.select((200, 20, 200, 300));
	fs.fail_writes_after(3000);
	rig.send(Msg::Scan);
	rig.idle();
	let last = rig.app.job().last().unwrap();
	assert!(last.failure.is_some());
	assert_eq!(fs.files().len() as u32, last.saved);
	assert_eq!(fs.temp_count(), 0);
}

#[test]
fn a_page_over_the_limit_asks_first() {
	let dir = tempfile::tempdir().unwrap();
	let folder = dir.path().to_string_lossy().into_owned();
	let mut rig = rig(
		|app| app.with_fs(Arc::new(RealFs)).with_large_scan_limit(1000),
		None,
	);
	rig.send(Msg::Folder(folder));
	rig.select((10, 10, 40, 40));
	rig.send(Msg::Scan);
	assert!(rig.app.job().confirm().is_some());
	assert!(!rig.app.job().busy());
	rig.send(Msg::ConfirmScan(false));
	assert!(rig.app.job().confirm().is_none() && !rig.app.job().busy());
	rig.send(Msg::Scan);
	rig.send(Msg::ConfirmScan(true));
	assert!(rig.app.job().busy());
	rig.idle();
	assert_eq!(names(dir.path()).len(), 1);
}

#[test]
fn an_invalid_template_stops_scan_and_says_why() {
	let (mut rig, dir) = real_rig(None);
	rig.send(Msg::Template("scan_{foo}".into()));
	assert_eq!(rig.app.resulting_name(), None);
	rig.send(Msg::Scan);
	assert!(matches!(
		rig.app.job().problem(),
		Some(Problem::Template(_))
	));
	assert!(names(dir.path()).is_empty());
}

#[test]
fn open_folder_after_scanning_asks_the_desktop() {
	let (mut rig, dir) = real_rig(None);
	rig.send(Msg::OpenAfter(true));
	rig.select((10, 10, 40, 40));
	rig.send(Msg::Scan);
	rig.idle();
	assert_eq!(rig.app.job().opened(), [dir.path().to_path_buf()]);
}

// ----- Preview equals scan -----------------------------------------------------------------------------------------

fn file_pixels(dir: &std::path::Path, name: &str) -> (u32, u32, Vec<u8>) {
	decode_png(&dir.join(name))
}

#[test]
fn each_saved_file_is_render_of_the_previews_pixels_with_its_own_values() {
	let (mut rig, dir) = real_rig(None);
	let preview = preview_raster(&rig.app);
	let a = rig.select((40, 30, 90, 60));
	let b = rig.select((150, 40, 60, 90));
	{
		let items = rig.app.preview_state_mut().selections_mut();
		items.get_mut(a).unwrap().sel.adjust.manual.brightness = Some(30);
		items.get_mut(b).unwrap().sel.adjust.manual.contrast = Some(-40);
		items.get_mut(b).unwrap().sel.adjust.manual.gamma = Some(1.6);
	}
	let wanted: Vec<_> = {
		let defaults = rig.app.form().settings.adjust_defaults;
		rig.app
			.preview_state()
			.selections()
			.items()
			.iter()
			.map(|item| {
				let resolved = resolve(&defaults, &item.sel.adjust, None, &ColourMode::Colour);
				render(
					&preview,
					&Geometry::Selection {
						selection: &item.sel,
						origin_mm: (0.0, 0.0),
						edge: Edge::WHITE,
					},
					&resolved,
					&Cancel::Never,
				)
				.unwrap()
			})
			.collect()
	};
	assert_ne!(wanted[0].data(), wanted[1].data());
	rig.send(Msg::Scan);
	rig.idle();
	assert_eq!(rig.app.job().last().unwrap().saved, 2);
	for (index, name) in ["scan_2026-12-12_001.png", "scan_2026-12-12_002.png"]
		.iter()
		.enumerate()
	{
		let (w, h, pixels) = file_pixels(dir.path(), name);
		assert_eq!((w, h), (wanted[index].width(), wanted[index].height()));
		assert!(
			pixels == wanted[index].data(),
			"{name} differs from render on the preview's pixels"
		);
	}
}

#[test]
fn an_auto_output_equals_measuring_the_same_pixels_by_hand() {
	let (mut rig, dir) = real_rig(None);
	let preview = preview_raster(&rig.app);
	// The first place on the mock's glass where Auto has something to measure (the picture is fixed by its seed).
	let spot = (0..6)
		.flat_map(|row| (0..4).map(move |col| (20 + col * 60, 20 + row * 40, 100, 80)))
		.find(|spot| {
			let sel = platen_core::Selection::new(Rect::new(
				f64::from(spot.0) * PX,
				f64::from(spot.1) * PX,
				f64::from(spot.2) * PX,
				f64::from(spot.3) * PX,
			));
			measure(&preview, &sel, (0.0, 0.0)).quality == platen_core::MeasureQuality::Good
		})
		.expect("somewhere on the glass has range");
	let id = rig.select(spot);
	rig.app
		.preview_state_mut()
		.selections_mut()
		.get_mut(id)
		.unwrap()
		.sel
		.adjust
		.auto
		.enabled = true;
	let item = rig
		.app
		.preview_state()
		.selections()
		.get(id)
		.unwrap()
		.clone();
	let measured: Measured = measure(&preview, &item.sel, (0.0, 0.0));
	let defaults = rig.app.form().settings.adjust_defaults;
	let resolved: ResolvedAdjustments = resolve(
		&defaults,
		&item.sel.adjust,
		Some(&measured),
		&ColourMode::Colour,
	);
	assert!(
		!resolved.tone_is_neutral(),
		"the mock's picture gives Auto something to do"
	);
	let wanted = render(
		&preview,
		&Geometry::Selection {
			selection: &item.sel,
			origin_mm: (0.0, 0.0),
			edge: Edge::WHITE,
		},
		&resolved,
		&Cancel::Never,
	)
	.unwrap();
	rig.send(Msg::Scan);
	rig.idle();
	let (_, _, pixels) = file_pixels(dir.path(), "scan_2026-12-12_001.png");
	assert!(pixels == wanted.data());
}

#[test]
fn the_user_dirs_are_injectable() {
	let dirs = UserDirs {
		home: Some("/home/ada".into()),
		pictures: Some("/home/ada/Pictures".into()),
	};
	let app = Platen::new().with_dirs(dirs);
	assert_eq!(
		app.job().results().len(),
		0,
		"a fresh window has no results"
	);
}
