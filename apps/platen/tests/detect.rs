// WP-PLT-14: item detection in the app, on the mock glass and on synthetic glasses, through the headless window.
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Detection runs on a worker thread; the test collects its answer from a channel and dispatches it, as the shell's proxy
//! would. Goldens are in `tests/golden/detect/`. The mock's glass has a tilted blue-and-sand photo (7 degrees), a tilted green
//! photo (-12 degrees) and a red card.

mod common;

use std::sync::{Arc, mpsc};
use std::time::Duration;

use common::{app_with, assert_shown, shown_at};
use lintel_core::app::App;
use lintel_tokens::ThemeId;
use platen_app::Platen;
use platen_app::history::HistoryMsg;
use platen_app::msg::{Detail, Msg, Pick};
use platen_app::preview::detect::DetectMsg;
use platen_app::preview::{CanvasMsg, Phase};
use platen_backend::{Backend, BackendEvent, JobKind, MOCK_FLATBED, MockBackend};
use platen_core::{PageParams, Rect};
use platen_imaging::detect::tilted_iou;

/// The app on its own (no window), so a test can reach into its model, with the channel its detection answers on.
struct Rig {
	app: Platen,
	answers: mpsc::Receiver<DetectMsg>,
}

fn mock_scan(app: &Platen) -> (PageParams, Vec<u8>) {
	let mut backend = MockBackend::new();
	let info = backend
		.discover()
		.unwrap()
		.into_iter()
		.find(|d| d.id.0 == MOCK_FLATBED)
		.unwrap();
	let mut device = backend.open(&info.id).unwrap();
	let mut stream = device
		.start(&app.form().preview_request().unwrap())
		.unwrap();
	let params = stream.params();
	let mut data = Vec::new();
	while stream.read_rows(&mut data, 64).unwrap() > 0 {}
	(params, data)
}

fn bare() -> (Rig, PageParams, Vec<u8>) {
	let (tx, answers) = mpsc::channel();
	let app =
		app_with(MOCK_FLATBED, Detail::Advanced, 720.0).with_detect_sink(Arc::new(move |m| {
			let _ = tx.send(m);
		}));
	let (params, data) = mock_scan(&app);
	(Rig { app, answers }, params, data)
}

/// The mock's glass previewed, with the detection it starts finished.
fn rig() -> Rig {
	let (mut rig, params, data) = bare();
	rig.play(params, &data);
	rig.answer();
	rig
}

/// The same app in the headless window, for a golden.
fn shown(rig: Rig) -> lintel_test::Harness<Platen> {
	let mut ui = shown_at(rig.app, ThemeId::AfterglowDark, "en-CA", 1120.0, 720.0);
	ui.pump();
	ui
}

impl Rig {
	fn send(&mut self, message: Msg) {
		let _ = self.app.update(message);
	}

	/// Plays a whole preview into the app.
	fn play(&mut self, params: PageParams, data: &[u8]) {
		let height = params.height.unwrap();
		self.send(Msg::Backend(BackendEvent::PageStarted {
			job: JobKind::Preview,
			page: 0,
			params,
		}));
		self.send(Msg::Backend(BackendEvent::Rows {
			page: 0,
			first_row: 0,
			row_count: height,
			data: data.to_vec(),
		}));
		self.send(Msg::Backend(BackendEvent::PageDone {
			page: 0,
			rows: height,
		}));
		self.send(Msg::Backend(BackendEvent::JobDone { pages: 1 }));
	}

	/// Delivers the worker's answer.
	fn answer(&mut self) {
		let message = self
			.answers
			.recv_timeout(Duration::from_secs(20))
			.expect("detection answered");
		self.send(Msg::Detect(message));
	}

	fn run(&mut self) {
		self.send(Msg::Detect(DetectMsg::Run));
		self.answer();
	}

	fn app(&self) -> &Platen {
		&self.app
	}

	fn rects(&self) -> Vec<(Rect, f64)> {
		self.app()
			.preview_state()
			.selections()
			.items()
			.iter()
			.map(|i| (i.sel.rect, i.sel.angle_deg))
			.collect()
	}
}

/// Where the mock puts its three items on a glass of `w` by `h` millimetres.
fn truth(w: f64, h: f64) -> Vec<(Rect, f64)> {
	let r = |cx: f64, cy: f64, iw: f64, ih: f64| Rect::new(cx - iw / 2.0, cy - ih / 2.0, iw, ih);
	vec![
		(r(0.30 * w, 0.30 * h, 0.36 * w, 0.25 * h), 7.0),
		(r(0.68 * w, 0.62 * h, 0.30 * w, 0.38 * h), -12.0),
		(r(0.25 * w, 0.80 * h, 85.6, 54.0), 0.0),
	]
}

#[test]
fn a_preview_with_size_automatic_proposes_one_selection_per_item() {
	let rig = rig();
	let (w, h) = {
		let a = rig.app().form().glass();
		(a.width, a.height)
	};
	let found = rig.rects();
	assert_eq!(found.len(), 3, "{found:?}");
	for (want, got) in truth(w, h).iter().zip(&found) {
		let iou = tilted_iou((&want.0, want.1), (&got.0, got.1));
		assert!(iou >= 0.9, "IoU {iou:.3}: {want:?} against {got:?}");
		assert!(
			(want.1 - got.1).abs() <= 1.0,
			"angle {} against {}",
			want.1,
			got.1
		);
	}
	let state = rig.app().preview_state();
	assert!(state.selections().active().is_some());
	assert_eq!(rig.app().toast_count(), 1, "the n items found toast");
	// Each is measured from its own pixels and they differ: the blue photo and the green one do not share a range.
	let measured: Vec<_> = state
		.selections()
		.items()
		.iter()
		.map(|i| {
			state
				.detect_state()
				.measured(i.id, &i.sel)
				.expect("measured")
		})
		.collect();
	assert_ne!(measured[0].white, measured[1].white);
	// Each starts from the default adjustments: Auto follows the default, which is on for the Photo kind (WP-PLT-24).
	assert!(
		state
			.selections()
			.items()
			.iter()
			.all(|i| i.sel.adjust.auto.enabled)
	);
}

#[test]
fn size_other_than_automatic_waits_for_the_button() {
	let (mut rig, params, data) = bare();
	// The whole glass (a selection of its own) instead of Automatic.
	rig.send(Msg::Pick(Pick::Size, 1));
	rig.play(params, &data);
	std::thread::sleep(Duration::from_millis(300));
	assert!(
		rig.answers.try_recv().is_err(),
		"nothing detected by itself"
	);
	assert_eq!(rig.rects().len(), 1);
	rig.run();
	assert_eq!(
		rig.rects().len(),
		4,
		"the button adds the three finds beside the selection made by hand"
	);
}

#[test]
fn undo_takes_the_proposals_away_and_the_toast_offers_it() {
	let mut rig = rig();
	rig.send(Msg::History(HistoryMsg::Undo));
	assert!(rig.rects().is_empty());
	assert_eq!(rig.app().toast_count(), 0);
}

#[test]
fn a_hand_made_selection_survives_a_re_detect() {
	let mut rig = rig();
	rig.send(Msg::Canvas(CanvasMsg::Add));
	let hand = rig.app().preview_state().selections().active_id().unwrap();
	assert_eq!(rig.rects().len(), 4);
	rig.run();
	let state = rig.app().preview_state();
	assert_eq!(state.selections().len(), 4);
	assert!(
		state.selections().get(hand).is_some(),
		"the hand-made one kept its id"
	);
}

#[test]
fn manual_adjustments_survive_a_re_detect_of_the_same_item() {
	let mut rig = rig();
	let id = rig.app().preview_state().selections().items()[1].id;
	{
		let item = rig
			.app
			.preview_state_mut()
			.selections_mut()
			.get_mut(id)
			.unwrap();
		item.sel.adjust.manual.brightness = Some(25);
		item.sel.adjust.auto.enabled = false;
	}
	rig.run();
	let state = rig.app().preview_state();
	assert_eq!(state.selections().len(), 3);
	let heir = &state.selections().items()[1];
	assert_ne!(heir.id, id, "a new selection took over");
	assert_eq!(heir.sel.adjust.manual.brightness, Some(25));
	assert!(!heir.sel.adjust.auto.enabled);
	assert!(
		state.detect_state().measured(heir.id, &heir.sel).is_some(),
		"measured again"
	);
}

#[test]
fn the_sensitivity_looks_again() {
	let mut rig = rig();
	rig.send(Msg::Pick(Pick::Sensitivity, 0));
	rig.answer();
	assert_eq!(rig.rects().len(), 3);
	assert_eq!(
		rig.app().sensitivity(),
		platen_imaging::detect::Sensitivity::Low
	);
}

#[test]
fn straighten_off_makes_upright_boxes_and_on_brings_the_tilt_back() {
	let mut rig = rig();
	let tilted = rig.rects();
	rig.send(Msg::Straighten(false));
	let upright = rig.rects();
	assert!(upright.iter().all(|(_, a)| *a == 0.0), "{upright:?}");
	assert!(
		upright[0].0.w > tilted[0].0.w,
		"the box of a tilted photo is larger"
	);
	rig.send(Msg::Straighten(true));
	assert_eq!(rig.rects(), tilted);
}

#[test]
fn a_moved_proposal_is_the_persons_and_is_not_measured_stale() {
	let mut rig = rig();
	let id = rig.app().preview_state().selections().items()[0].id;
	rig.app
		.preview_state_mut()
		.selections_mut()
		.get_mut(id)
		.unwrap()
		.sel
		.rect
		.x += 4.0;
	let state = rig.app().preview_state();
	let sel = state.selections().get(id).unwrap().sel;
	assert!(state.detect_state().proposal(id, &sel).is_none());
	assert!(state.detect_state().measured(id, &sel).is_none());
}

#[test]
fn the_glass_with_three_detected_items() {
	let rig = rig();
	assert_eq!(rig.app().preview_state().phase(), Phase::Done);
	let mut ui = shown(rig);
	assert_shown(&mut ui, "detect/found-three", &[1.0]);
}

/// A glass of two photos that touch edge to edge (PLT-114): detection cannot tell them apart and proposes one rectangle.
#[test]
fn touching_photos_come_out_as_one_rectangle() {
	let (tx, answers) = mpsc::channel();
	let app =
		app_with(MOCK_FLATBED, Detail::Advanced, 720.0).with_detect_sink(Arc::new(move |m| {
			let _ = tx.send(m);
		}));
	let (params, mut data) = mock_scan(&app);
	// Wipe the glass to the lid, then lay two photos side by side with no gap.
	let (w, h) = (params.width as usize, params.height.unwrap() as usize);
	for px in data.as_chunks_mut::<3>().0 {
		*px = [236, 236, 233];
	}
	let mut paint = |x0: usize, x1: usize, colour: [u8; 3]| {
		for y in 120..320.min(h) {
			for x in x0..x1.min(w) {
				let at = (y * w + x) * 3;
				data[at..at + 3].copy_from_slice(&colour);
			}
		}
	};
	paint(100, 250, [60, 90, 150]);
	paint(250, 400, [150, 100, 60]);
	let mut rig = Rig { app, answers };
	rig.play(params, &data);
	rig.answer();
	let found = rig.rects();
	assert_eq!(
		found.len(),
		1,
		"touching photos are one component: {found:?}"
	);
	let px = 25.4 / f64::from(params.dpi);
	assert!(
		found[0].0.w > 280.0 * px,
		"the one rectangle spans both photos: {found:?}"
	);
	let mut ui = shown(rig);
	assert_shown(&mut ui, "detect/touching-photos", &[1.0]);
}
