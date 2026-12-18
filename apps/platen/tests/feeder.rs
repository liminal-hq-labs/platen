// The feeder (WP-PLT-17): scan until empty, duplex, blank pages, the page strip, the jam and cancel, on the mock Office device.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! End to end through the app's own `update`, with a real backend thread, the worker on a plain thread and the files on a real
//! disk (a temporary folder). Every PDF written is read back with `lopdf`, which is not the writer. Nothing here touches a
//! real scanner. Counts that depend on timing (a cancel part way) are bounded, not exact.

mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use lintel_core::app::App;
use lopdf::{Document, Object};
use platen_app::Platen;
use platen_app::backend::Handoff;
use platen_app::job::Stage;
use platen_app::job::feeder::{JamAnswer, PagesMsg, Side};
use platen_app::job::pipeline::JobMsg;
use platen_app::msg::{Detail, Msg, Pick};
use platen_app::settings::controls::{Control, controls};
use platen_backend::{BackendEvent, BackendThread, Fault, MOCK_OFFICE, MockBackend, MockControl};
use platen_output::RealFs;

const PDF: usize = 3;
const PNG: usize = 1;
const LOSSLESS: usize = 2;

struct Rig {
	app: Platen,
	events: Receiver<BackendEvent>,
	jobs: Receiver<JobMsg>,
	control: MockControl,
	dir: tempfile::TempDir,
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

	/// The job is over: nothing runs and nothing waits.
	fn finished(&mut self) {
		self.until("the job to finish", |app| {
			app.job().stage == Stage::Idle && app.job().last().is_some()
		});
	}

	/// The scan is over and the pages wait for Save or Discard.
	fn waiting(&mut self) {
		self.until("the pages to wait", |app| app.pages_waiting());
	}

	fn pages(&self) -> usize {
		self.app.feeder().map_or(0, |f| f.pages.len())
	}

	fn files(&self) -> Vec<PathBuf> {
		let mut found: Vec<PathBuf> = std::fs::read_dir(self.dir.path())
			.unwrap()
			.map(|e| e.unwrap().path())
			.collect();
		found.sort();
		found
	}
}

/// The Office with a feeder selected, writing into a fresh folder, at its lowest resolution in colour.
fn rig(format: usize, duplex: bool, slow_ms: Option<u64>, sheets: u32) -> Rig {
	let (tx, events) = mpsc::channel();
	let (jtx, jobs) = mpsc::channel();
	let control = MockControl::new();
	let mut backend = MockBackend::new().with_control(control.clone());
	if let Some(ms) = slow_ms {
		backend = backend.with_fault(MOCK_OFFICE, Fault::SlowRows(Duration::from_millis(ms)));
	}
	let thread = BackendThread::spawn(Box::new(backend), tx);
	let app = Platen::new()
		.with_detail(Detail::Advanced)
		.with_date("2026-12-12".to_string())
		.with_fs(Arc::new(RealFs))
		.with_mock_control(control.clone())
		.with_job_sink(Arc::new(move |message| {
			let _ = jtx.send(message);
		}));
	let dir = tempfile::tempdir().unwrap();
	let mut rig = Rig {
		app,
		events,
		jobs,
		control,
		dir,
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
	// The device describes the feeder's own sheet a moment after the source is chosen.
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
	rig.send(Msg::Folder(rig.dir.path().to_string_lossy().into_owned()));
	rig.send(Msg::Pick(Pick::Format, format));
	if format == PDF {
		rig.send(Msg::Pick(Pick::Compression, LOSSLESS));
	}
	rig.control.load_feeder(MOCK_OFFICE, sheets);
	rig
}

/// Every page of a PDF, as the raw bytes of its image (the file is lossless), with its media box.
fn read_pdf(path: &Path) -> Vec<(Vec<f32>, Vec<u8>)> {
	let doc = Document::load(path).unwrap();
	doc.get_pages()
		.values()
		.map(|&id| {
			let page = doc.get_dictionary(id).unwrap();
			let media = page
				.get(b"MediaBox")
				.unwrap()
				.as_array()
				.unwrap()
				.iter()
				.map(|o| o.as_float().unwrap())
				.collect();
			let resources = doc.get_page_resources(id).unwrap().0.unwrap();
			let im = resources
				.get(b"XObject")
				.and_then(Object::as_dict)
				.unwrap()
				.get(b"Im0")
				.and_then(Object::as_reference)
				.unwrap();
			let mut stream = doc.get_object(im).unwrap().as_stream().unwrap().clone();
			stream.decompress();
			(media, stream.content)
		})
		.collect()
}

fn pdf_in(rig: &Rig) -> PathBuf {
	let pdfs: Vec<PathBuf> = rig
		.files()
		.into_iter()
		.filter(|p| p.extension().is_some_and(|e| e == "pdf"))
		.collect();
	assert_eq!(pdfs.len(), 1, "one PDF, found {:?}", rig.files());
	pdfs.into_iter().next().unwrap()
}

#[test]
fn the_column_offers_the_feeder_only_what_the_device_reports() {
	let rig = rig(PDF, false, None, 3);
	let form = rig.app.form();
	for detail in [Detail::Basic, Detail::Advanced] {
		let shown = controls(form, detail);
		assert!(shown.contains(&Control::Source), "{detail:?}");
		assert!(shown.contains(&Control::Duplex), "{detail:?}");
		assert!(shown.contains(&Control::Pages), "{detail:?}");
		// The Area section keeps only the paper size and Straighten.
		assert!(shown.contains(&Control::Size));
		assert!(shown.contains(&Control::Straighten));
		for hidden in [
			Control::Orientation,
			Control::Position,
			Control::Lock,
			Control::Rotate,
		] {
			assert!(!shown.contains(&hidden), "{hidden:?} in {detail:?}");
		}
	}
	assert!(!controls(form, Detail::Basic).contains(&Control::SkipBlank));
	assert!(controls(form, Detail::Advanced).contains(&Control::SkipBlank));
	let png = {
		let mut r = rig;
		r.send(Msg::Pick(Pick::Format, PNG));
		controls(r.app.form(), Detail::Advanced)
	};
	assert!(
		!png.contains(&Control::Pages),
		"a format of one page has no choice"
	);
}

#[test]
fn the_flatbed_has_none_of_it() {
	let rig = {
		let mut r = rig(PDF, false, None, 3);
		r.send(Msg::Pick(Pick::Source, 0));
		r.until("the glass", |app| !app.form().feeder());
		r
	};
	let shown = controls(rig.app.form(), Detail::Advanced);
	assert!(!shown.contains(&Control::Duplex));
	assert!(!shown.contains(&Control::SkipBlank));
	assert!(!shown.contains(&Control::Pages));
	assert!(shown.contains(&Control::Position));
}

#[test]
fn a_feeder_scan_runs_until_the_feeder_is_empty_one_file_a_page() {
	let mut rig = rig(PNG, false, None, 3);
	rig.send(Msg::Scan);
	assert!(rig.app.job().busy());
	rig.finished();
	let files = rig.files();
	assert_eq!(files.len(), 3, "{files:?}");
	let last = rig.app.job().last().unwrap();
	assert_eq!(
		(last.saved, last.cancelled, last.failure.is_some()),
		(3, false, false)
	);
	assert_eq!(rig.app.job().results().len(), 3);
	assert_eq!(rig.app.toast_count(), 1, "the saved toast");
	// A job of unknown length numbers every file, even when it turns out to be one (PLT-132).
	let names: Vec<String> = files
		.iter()
		.map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
		.collect();
	assert!(names.iter().all(|n| n.ends_with(".png")), "{names:?}");
	assert_eq!(
		names
			.iter()
			.collect::<std::collections::BTreeSet<_>>()
			.len(),
		3
	);
	assert!(rig.app.feeder().unwrap().pages.is_empty());
}

#[test]
fn an_empty_feeder_at_the_start_says_so_and_writes_nothing() {
	let mut rig = rig(PDF, false, None, 0);
	rig.send(Msg::Scan);
	rig.finished();
	assert!(rig.files().is_empty());
	assert!(rig.app.feeder().unwrap().empty);
	assert_eq!(rig.app.job().last().unwrap().saved, 0);
	assert_eq!(rig.app.toast_count(), 1, "The feeder is empty.");
	assert!(!rig.app.pages_waiting());
}

#[test]
fn all_in_one_file_waits_for_save_then_writes_every_page() {
	let mut rig = rig(PDF, false, None, 3);
	rig.send(Msg::Scan);
	rig.waiting();
	assert_eq!(rig.pages(), 3);
	assert!(rig.files().is_empty(), "nothing is written before Save");
	assert!(
		!rig.app.job().busy(),
		"a waiting job does not lock the window"
	);
	rig.send(Msg::Scan);
	assert_eq!(rig.app.job().stage, Stage::Reviewing, "Scan waits too");
	rig.send(Msg::Pages(PagesMsg::Save));
	rig.finished();
	let pages = read_pdf(&pdf_in(&rig));
	assert_eq!(pages.len(), 3);
	assert!(pages.iter().all(|(media, _)| media == &pages[0].0));
	assert_ne!(pages[0].1, pages[1].1, "three different pages");
	assert!(
		rig.app.feeder().unwrap().pages.is_empty(),
		"the strip empties"
	);
	assert_eq!(rig.app.job().results().len(), 1);
}

#[test]
fn duplex_makes_two_pages_a_sheet_and_marks_the_sides() {
	let mut rig = rig(PDF, true, None, 3);
	rig.send(Msg::Scan);
	rig.waiting();
	let sides: Vec<Option<Side>> = rig
		.app
		.feeder()
		.unwrap()
		.pages
		.iter()
		.map(|p| p.side)
		.collect();
	assert_eq!(sides.len(), 6);
	assert_eq!(
		sides,
		[
			Side::Front,
			Side::Back,
			Side::Front,
			Side::Back,
			Side::Front,
			Side::Back
		]
		.map(Some)
	);
	rig.send(Msg::Pages(PagesMsg::Save));
	rig.finished();
	assert_eq!(read_pdf(&pdf_in(&rig)).len(), 6);
}

#[test]
fn skipping_blank_pages_leaves_out_the_empty_backs() {
	let mut rig = rig(PDF, true, None, 3);
	rig.control.set_blank_backs(MOCK_OFFICE, true);
	rig.send(Msg::SkipBlank(true));
	rig.send(Msg::Scan);
	rig.waiting();
	let feeder = rig.app.feeder().unwrap();
	assert_eq!(feeder.pages.len(), 3, "the three fronts");
	assert_eq!(feeder.blanks, 3);
	assert!(feeder.pages.iter().all(|p| p.side == Some(Side::Front)));
	rig.send(Msg::Pages(PagesMsg::Save));
	rig.finished();
	assert_eq!(read_pdf(&pdf_in(&rig)).len(), 3);
}

#[test]
fn without_the_switch_blank_pages_are_kept() {
	let mut rig = rig(PDF, true, None, 3);
	rig.control.set_blank_backs(MOCK_OFFICE, true);
	rig.send(Msg::Scan);
	rig.waiting();
	assert_eq!(rig.pages(), 6);
	assert_eq!(rig.app.feeder().unwrap().blanks, 0);
}

#[test]
fn the_strips_order_turns_ticks_and_removals_are_the_files() {
	// The scan in its own order, to know what each page looks like.
	let mut plain = rig(PDF, false, None, 3);
	plain.send(Msg::Scan);
	plain.waiting();
	plain.send(Msg::Pages(PagesMsg::Save));
	plain.finished();
	let first = read_pdf(&pdf_in(&plain));
	assert_eq!(first.len(), 3);

	// The same three pages, moved, turned and one left out.
	let mut edited = rig(PDF, false, None, 3);
	edited.send(Msg::Scan);
	edited.waiting();
	let ids: Vec<u64> = edited
		.app
		.feeder()
		.unwrap()
		.pages
		.iter()
		.map(|p| u64::from(p.id.0))
		.collect();
	// Page 3 to the front: 3, 1, 2. Then page 2 is turned, and page 1 is left out.
	edited.send(Msg::Pages(PagesMsg::Move(ids[2], 0)));
	let order: Vec<u64> = edited
		.app
		.feeder()
		.unwrap()
		.pages
		.iter()
		.map(|p| u64::from(p.id.0))
		.collect();
	assert_eq!(order, [ids[2], ids[0], ids[1]]);
	edited.send(Msg::Pages(PagesMsg::Rotate(ids[1])));
	edited.send(Msg::Pages(PagesMsg::Tick(ids[0], false)));
	edited.send(Msg::Pages(PagesMsg::Save));
	edited.finished();
	let second = read_pdf(&pdf_in(&edited));
	assert_eq!(second.len(), 2, "one page was unticked");
	assert_eq!(second[0].1, first[2].1, "page 3 comes first");
	assert_eq!(second[1].1, first[1].1, "then page 2");
	// The turn is the PDF's own: the picture is unchanged and the file says to turn it.
	let doc = Document::load(pdf_in(&edited)).unwrap();
	let rotates: Vec<i64> = doc
		.get_pages()
		.values()
		.map(|&id| {
			doc.get_dictionary(id)
				.unwrap()
				.get(b"Rotate")
				.ok()
				.map_or(0, |o| o.as_i64().unwrap())
		})
		.collect();
	assert_eq!(rotates, [0, 90]);
}

#[test]
fn removing_a_page_takes_it_out_for_good() {
	let mut rig = rig(PDF, false, None, 3);
	rig.send(Msg::Scan);
	rig.waiting();
	let id = u64::from(rig.app.feeder().unwrap().pages[1].id.0);
	rig.send(Msg::Pages(PagesMsg::Remove(id)));
	assert_eq!(rig.pages(), 2);
	rig.send(Msg::Pages(PagesMsg::Save));
	rig.finished();
	assert_eq!(read_pdf(&pdf_in(&rig)).len(), 2);
}

#[test]
fn discard_writes_nothing() {
	let mut rig = rig(PDF, false, None, 3);
	rig.send(Msg::Scan);
	rig.waiting();
	rig.send(Msg::Pages(PagesMsg::Discard));
	rig.finished();
	assert!(rig.files().is_empty());
	assert!(rig.app.job().last().unwrap().discarded);
	assert_eq!(rig.app.job().results().len(), 0);
}

// ----- The jam -------------------------------------------------------------------------------------------------------

fn jammed_after_three() -> Rig {
	let mut rig = rig(PDF, false, None, 6);
	rig.control.jam_after(MOCK_OFFICE, 3);
	rig.send(Msg::Scan);
	rig.until("the jam", |app| app.job().stage == Stage::Jammed);
	// The worker may be a page behind the scanner: the pages are the strip's once it has said so.
	rig.until("three pages", |app| {
		app.feeder().is_some_and(|f| f.pages.len() == 3)
	});
	rig
}

#[test]
fn a_jam_after_three_pages_stops_the_job_and_asks() {
	let rig = jammed_after_three();
	assert_eq!(rig.app.feeder().unwrap().jam, Some(3));
	assert_eq!(rig.pages(), 3);
	assert!(rig.app.job().busy(), "the job waits for the answer");
	assert!(rig.files().is_empty());
}

#[test]
fn continue_after_a_jam_scans_the_rest() {
	let mut rig = jammed_after_three();
	rig.control.clear_jam(MOCK_OFFICE);
	rig.send(Msg::Jam(JamAnswer::Continue));
	rig.waiting();
	assert_eq!(rig.pages(), 6, "the three before and the three after");
	rig.send(Msg::Pages(PagesMsg::Save));
	rig.finished();
	assert_eq!(read_pdf(&pdf_in(&rig)).len(), 6);
}

#[test]
fn continue_without_clearing_the_jam_asks_again() {
	let mut rig = jammed_after_three();
	rig.send(Msg::Jam(JamAnswer::Continue));
	rig.until("the jam again", |app| {
		app.job().stage == Stage::Jammed && app.feeder().is_some_and(|f| f.jam.is_some())
	});
	assert_eq!(rig.pages(), 3);
}

#[test]
fn save_what_is_scanned_writes_the_three_pages() {
	let mut rig = jammed_after_three();
	rig.send(Msg::Jam(JamAnswer::Save));
	rig.finished();
	assert_eq!(read_pdf(&pdf_in(&rig)).len(), 3);
	assert!(!rig.app.job().last().unwrap().cancelled);
}

#[test]
fn discard_after_a_jam_writes_nothing() {
	let mut rig = jammed_after_three();
	rig.send(Msg::Jam(JamAnswer::Discard));
	rig.finished();
	assert!(rig.files().is_empty());
	assert!(rig.app.job().last().unwrap().discarded);
}

#[test]
fn escape_on_the_jam_dialog_keeps_the_pages_for_the_strip() {
	let mut rig = jammed_after_three();
	rig.send(Msg::Jam(JamAnswer::Dismissed));
	rig.waiting();
	assert_eq!(rig.pages(), 3);
	assert!(rig.files().is_empty());
}

#[test]
fn a_jam_with_one_file_a_page_keeps_the_files_already_written() {
	let mut rig = rig(PNG, false, None, 6);
	rig.control.jam_after(MOCK_OFFICE, 3);
	rig.send(Msg::Scan);
	rig.until("the jam", |app| app.job().stage == Stage::Jammed);
	rig.until("three files", |app| app.job().results().len() == 3);
	assert_eq!(rig.app.feeder().unwrap().jam, Some(3));
	rig.send(Msg::Jam(JamAnswer::Discard));
	rig.finished();
	assert_eq!(rig.files().len(), 3, "a finished file is never taken back");
}

// ----- Cancel --------------------------------------------------------------------------------------------------------

#[test]
fn cancel_part_way_keeps_the_pages_scanned_so_far_for_the_strip() {
	let mut rig = rig(PDF, false, Some(1), 3);
	rig.send(Msg::Scan);
	rig.until("a page", |app| {
		app.feeder().is_some_and(|f| !f.pages.is_empty())
	});
	rig.send(Msg::Canvas(platen_app::preview::CanvasMsg::Cancel));
	rig.waiting();
	let kept = rig.pages();
	assert!((1..=3).contains(&kept), "{kept} pages kept");
	assert!(rig.files().is_empty(), "nothing is written until Save");
	rig.send(Msg::Pages(PagesMsg::Save));
	rig.finished();
	assert_eq!(read_pdf(&pdf_in(&rig)).len(), kept);
}

#[test]
fn cancel_with_one_file_a_page_keeps_the_files_written() {
	let mut rig = rig(PNG, false, Some(1), 3);
	rig.send(Msg::Scan);
	rig.until("a file", |app| !app.job().results().is_empty());
	rig.send(Msg::Canvas(platen_app::preview::CanvasMsg::Cancel));
	rig.finished();
	let files = rig.files().len();
	assert!((1..=3).contains(&files), "{files} files");
	assert_eq!(files, rig.app.job().last().unwrap().saved as usize);
}
