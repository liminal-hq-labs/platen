// WP-PLT-16: the render worker and each selection drawn through its own adjustments, live.
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The preview of the mock's glass is played into the headless window; selections are made with the viewer's own `Create`
//! event; values are changed with `Msg::Adjust` (what WP-PLT-24's controls will send); and the worker's answers come back
//! through the runtime's proxy, as they do in the shell. Every expected picture is made by calling `platen_imaging::adjust`
//! here, so the app is checked against the one pipeline and not against itself.
//!
//! The latency tests print the numbers the report quotes (`cargo test --release --test live_preview latency -- --nocapture`).
//! They assert the budgets only in a release build: the app crate is not optimised in the dev profile.
//!
//! The frame log and the process's memory are shared by every test of this file, so each takes `serial()` first.

mod common;

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use common::{app_with, assert_shown};
use lintel_core::geometry::{Point, Size};
use lintel_drive::log;
use lintel_test::Harness;
use lintel_tokens::ThemeId;
use lintel_widgets::image_view::MarqueeEvent;
use lintel_widgets::marquee::{MarqueeId, MarqueeRect};
use platen_app::Platen;
use platen_app::history::HistoryMsg;
use platen_app::msg::{Detail, Msg, View};
use platen_app::preview::CanvasMsg;
use platen_app::render::{
	AdjustField, AdjustMsg, AdjustTarget, RenderEvent, Stage, TileData, TileKind,
};
use platen_backend::{Backend, BackendEvent, JobKind, MOCK_FLATBED, MockBackend};
use platen_core::{ColourMode, PageParams, Raster, resolve};
use platen_imaging::adjust::{Cancel, Geometry, render, render_in_place};
use platen_imaging::geometry::Edge;
use serde_json::json;

static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
	SERIAL.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The whole mock preview: the page's parameters and every row.
fn mock_scan(app: &Platen) -> (PageParams, Vec<u8>) {
	let mut backend = MockBackend::new();
	let info = backend
		.discover()
		.unwrap()
		.into_iter()
		.find(|device| device.id.0 == MOCK_FLATBED)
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

/// A window with a finished preview of the mock's glass and no selections.
struct Live {
	ui: Harness<Platen>,
	params: PageParams,
	data: Vec<u8>,
}

impl Live {
	fn new(render_frames: bool) -> Live {
		// Detection is WP-PLT-14's: its answer is dropped, so the selections are the ones the test makes.
		let source = app_with(MOCK_FLATBED, Detail::Advanced, 720.0).with_detection_held(true);
		let (params, data) = mock_scan(&source);
		let mut ui = Harness::builder()
			.size(1120.0, 720.0)
			.theme(ThemeId::AfterglowDark)
			.locale("en-CA")
			.render_frames(render_frames)
			.build(source);
		platen_app::i18n::set_locale("en-CA");
		ui.pump();
		let mut live = Live { ui, params, data };
		live.play();
		live
	}

	/// The same preview again (a new preview).
	fn play(&mut self) {
		let params = self.params;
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
			data: self.data.clone(),
		}));
		self.send(Msg::Backend(BackendEvent::PageDone {
			page: 0,
			rows: height,
		}));
		self.send(Msg::Backend(BackendEvent::JobDone { pages: 1 }));
	}

	fn send(&mut self, message: Msg) {
		self.ui.dispatch(message);
		self.ui.pump();
	}

	fn app(&self) -> &Platen {
		self.ui.app()
	}

	fn raster(&self) -> Raster {
		Raster::from_data(self.params, self.params.height.unwrap(), self.data.clone()).unwrap()
	}

	/// Draws a selection the way the viewer reports one; it becomes the active selection.
	fn add(&mut self, x: f64, y: f64, w: f64, h: f64) -> u64 {
		let rect = MarqueeRect {
			centre: Point::new(x + w / 2.0, y + h / 2.0),
			size: Size::new(w, h),
			angle: 0.0,
		};
		self.send(Msg::Canvas(CanvasMsg::Marquee(MarqueeEvent::Create(rect))));
		self.app().preview_state().selections().active_id().unwrap()
	}

	/// Sets a manual value of the selection at `position`.
	fn set(&mut self, position: usize, field: AdjustField, value: f64) {
		self.send(Msg::Adjust(AdjustMsg::Set {
			target: AdjustTarget::Position(position),
			field,
			value,
		}));
	}

	/// Pumps until every picture asked for is shown.
	fn settle(&mut self) {
		self.ui.run_until_idle();
		assert!(
			self.app().render_state().idle(),
			"the render pool left a picture unshown"
		);
	}

	/// What the selection's Glass picture must be: the one pipeline, on this preview's pixels, with the values the model holds.
	fn expected(&self, id: u64) -> TileData {
		let app = self.app();
		let item = app.preview_state().selections().get(id).unwrap();
		let defaults = app.form().settings.adjust_defaults;
		let measured = app.measured_for(id);
		let resolved = resolve(
			&defaults,
			&item.sel.adjust,
			measured.as_ref(),
			&ColourMode::Colour,
		);
		let tile = render_in_place(
			&self.raster(),
			&item.sel,
			(0.0, 0.0),
			&resolved,
			&Cancel::Never,
		)
		.unwrap();
		TileData::new(tile.x, tile.y, tile.width, tile.height, 1, tile.rgba)
	}

	/// The checksum of the Glass picture shown for `id`.
	fn shown(&self, id: u64) -> Option<u64> {
		self.app()
			.render_state()
			.tile(id, TileKind::Glass)
			.map(|tile| tile.checksum)
	}
}

/// The app in a window that never paints, fed one message after the other without a pump between.
struct Bare {
	ui: Harness<Platen>,
}

impl Bare {
	fn new() -> Bare {
		let source = app_with(MOCK_FLATBED, Detail::Advanced, 720.0).with_detection_held(true);
		let (params, data) = mock_scan(&source);
		let ui = Harness::builder()
			.size(1120.0, 720.0)
			.theme(ThemeId::AfterglowDark)
			.locale("en-CA")
			.render_frames(false)
			.build(source);
		platen_app::i18n::set_locale("en-CA");
		let mut bare = Bare { ui };
		let height = params.height.unwrap();
		for event in [
			BackendEvent::PageStarted {
				job: JobKind::Preview,
				page: 0,
				params,
			},
			BackendEvent::Rows {
				page: 0,
				first_row: 0,
				row_count: height,
				data,
			},
			BackendEvent::PageDone {
				page: 0,
				rows: height,
			},
			BackendEvent::JobDone { pages: 1 },
		] {
			bare.send(Msg::Backend(event));
		}
		bare
	}

	fn app(&self) -> &Platen {
		self.ui.app()
	}

	/// Delivers the message and nothing else: the tasks it returned start at the next pump, so a burst is faster than the
	/// runtime, as the fastest drag is.
	fn send(&mut self, message: Msg) {
		self.ui.dispatch(message);
	}

	fn settle(&mut self) {
		self.ui.run_until_idle();
	}
}

// ----- What is drawn ---------------------------------------------------------------------------------------------------

#[test]
fn a_selection_is_drawn_through_its_own_values_and_only_it_changes() {
	let _serial = serial();
	let mut live = Live::new(false);
	let a = live.add(10.0, 10.0, 80.0, 60.0);
	let b = live.add(120.0, 120.0, 60.0, 80.0);
	live.settle();
	let (a0, b0) = (live.shown(a).unwrap(), live.shown(b).unwrap());
	assert_eq!(
		a0,
		live.expected(a).checksum,
		"neutral values draw the picture as scanned"
	);
	let generation_b = live.app().render_state().generation(b);
	live.set(0, AdjustField::Brightness, 40.0);
	live.set(0, AdjustField::Contrast, 25.0);
	live.settle();
	assert_ne!(live.shown(a), Some(a0), "its own picture changed");
	assert_eq!(live.shown(a), Some(live.expected(a).checksum));
	assert_eq!(
		live.shown(b),
		Some(b0),
		"the other selection's picture did not"
	);
	assert_eq!(
		live.app().render_state().generation(b),
		generation_b,
		"and was not even asked for again"
	);
}

#[test]
fn undo_returns_the_picture_to_what_it_was() {
	let _serial = serial();
	let mut live = Live::new(false);
	let a = live.add(10.0, 10.0, 80.0, 60.0);
	live.settle();
	let before = live.shown(a);
	live.set(0, AdjustField::Brightness, 40.0);
	live.settle();
	assert_ne!(live.shown(a), before);
	live.send(Msg::History(HistoryMsg::Undo));
	live.settle();
	assert_eq!(live.shown(a), before);
}

#[test]
fn a_burst_of_fifty_changes_ends_on_the_last_value_with_a_handful_of_renders() {
	let _serial = serial();
	let mut bare = Bare::new();
	// A selection over the whole glass, so that one render takes a while (the draft first, then the full picture).
	let area = bare.app().form().glass();
	let rect = MarqueeRect {
		centre: Point::new(area.width / 2.0, area.height / 2.0),
		size: Size::new(area.width, area.height),
		angle: 0.0,
	};
	bare.send(Msg::Canvas(CanvasMsg::Marquee(MarqueeEvent::Create(rect))));
	bare.settle();
	let a = bare.app().preview_state().selections().active_id().unwrap();
	let (started0, finished0, cancelled0, _) = bare.app().render_state().counters();
	// Fifty messages one straight after the other, as the fastest drag makes them.
	for step in 0..50 {
		bare.send(Msg::Adjust(AdjustMsg::Set {
			target: AdjustTarget::Active,
			field: AdjustField::Brightness,
			value: f64::from(step) - 25.0,
		}));
	}
	bare.settle();
	let item = bare.app().preview_state().selections().get(a).unwrap();
	assert_eq!(item.sel.adjust.manual.brightness, Some(24));
	let defaults = bare.app().form().settings.adjust_defaults;
	let resolved = resolve(
		&defaults,
		&item.sel.adjust,
		bare.app().measured_for(a).as_ref(),
		&ColourMode::Colour,
	);
	let (params, data) = mock_scan(bare.app());
	let raster = Raster::from_data(params, params.height.unwrap(), data).unwrap();
	let wanted =
		render_in_place(&raster, &item.sel, (0.0, 0.0), &resolved, &Cancel::Never).unwrap();
	let wanted = TileData::new(
		wanted.x,
		wanted.y,
		wanted.width,
		wanted.height,
		1,
		wanted.rgba,
	);
	assert_eq!(
		bare.app()
			.render_state()
			.tile(a, TileKind::Glass)
			.unwrap()
			.checksum,
		wanted.checksum,
		"exactly the last value is on screen"
	);
	let (started, finished, cancelled, _) = bare.app().render_state().counters();
	eprintln!(
		"burst of 50: {} renders started, {} finished, {} cancelled",
		started - started0,
		finished - finished0,
		cancelled - cancelled0
	);
	// The harness runs each message's tasks as it is dispatched, so every render starts and is stopped at its first check by
	// the next one (a window delivers input in batches, and starts fewer). What matters is the work done: a burst of 50 may
	// finish a handful of renders, never one per message, and every superseded one is counted as cancelled. How many finish
	// depends on how busy the machine is (9 were started once under a full test run), so the bound is generous: 50 queued
	// renders would be more than twice it.
	assert!(
		finished - finished0 <= 20,
		"superseded renders were replaced, not queued"
	);
	assert!(
		cancelled - cancelled0 >= (started - started0).saturating_sub(finished - finished0 + 1),
		"every render that did not finish was stopped"
	);
}

#[test]
fn a_stale_result_is_never_shown() {
	let _serial = serial();
	let mut live = Live::new(false);
	let a = live.add(10.0, 10.0, 80.0, 60.0);
	live.settle();
	live.set(0, AdjustField::Brightness, 30.0);
	live.settle();
	let shown = live.shown(a).unwrap();
	let generation = live.app().render_state().generation(a);
	let epoch = live.app().render_state().epoch();
	let forged = |generation: u64, epoch: u64| {
		Msg::Render(RenderEvent::Tile {
			id: a,
			epoch,
			generation,
			kind: TileKind::Glass,
			stage: Stage::Full,
			tile: Arc::new(TileData::new(0, 0, 2, 2, 1, vec![9; 16])),
		})
	};
	let dropped = live.app().render_state().dropped();
	live.send(forged(generation - 1, epoch));
	live.send(forged(generation + 7, epoch));
	live.send(forged(generation, epoch + 1));
	assert_eq!(live.shown(a), Some(shown));
	assert_eq!(live.app().render_state().dropped(), dropped + 3);
}

#[test]
fn only_the_selection_that_changed_is_asked_for_again_when_the_defaults_do_not_move() {
	let _serial = serial();
	let mut live = Live::new(false);
	for index in 0..4 {
		live.add(10.0 + f64::from(index) * 40.0, 10.0, 30.0, 30.0);
	}
	live.settle();
	let before: Vec<u64> = (1..=4)
		.map(|id| live.app().render_state().generation(id))
		.collect();
	live.set(2, AdjustField::Gamma, 1.8);
	live.settle();
	let after: Vec<u64> = (1..=4)
		.map(|id| live.app().render_state().generation(id))
		.collect();
	assert_eq!(after[2], before[2] + 1);
	assert_eq!(
		(after[0], after[1], after[3]),
		(before[0], before[1], before[3])
	);
}

// ----- Auto and geometry -------------------------------------------------------------------------------------------------

fn drag(live: &mut Live, id: u64, dx: f64) {
	let sel = live.app().preview_state().selections().get(id).unwrap().sel;
	let (cx, cy) = sel.rect.centre();
	live.send(Msg::Canvas(CanvasMsg::Marquee(MarqueeEvent::Changing(
		vec![(
			MarqueeId(id),
			MarqueeRect {
				centre: Point::new(cx + dx, cy),
				size: Size::new(sel.rect.w, sel.rect.h),
				angle: 0.0,
			},
		)],
	))));
}

fn release(live: &mut Live, id: u64, dx: f64) {
	let sel = live.app().preview_state().selections().get(id).unwrap().sel;
	let (cx, cy) = sel.rect.centre();
	live.send(Msg::Canvas(CanvasMsg::Marquee(MarqueeEvent::Changed(
		vec![(
			MarqueeId(id),
			MarqueeRect {
				centre: Point::new(cx + dx, cy),
				size: Size::new(sel.rect.w, sel.rect.h),
				angle: 0.0,
			},
		)],
	))));
}

#[test]
fn moving_a_selection_measures_once_after_it_settles_and_never_during_the_drag() {
	let _serial = serial();
	let mut live = Live::new(false);
	let a = live.add(20.0, 20.0, 100.0, 80.0);
	live.send(Msg::Adjust(AdjustMsg::Auto {
		target: AdjustTarget::Active,
		on: true,
	}));
	live.settle();
	let measures = |live: &Live| live.app().render_state().counters().3;
	let first = measures(&live);
	assert_eq!(first, 1, "Auto measured the selection's own pixels once");
	let at = live.app().measured_for(a).expect("measured");
	// A drag: many steps, quicker than the 150 ms rest. Nothing is measured, nothing is rendered.
	let requests = live.app().render_state().submitted().len();
	for step in 1..=30 {
		drag(&mut live, a, f64::from(step));
	}
	assert_eq!(measures(&live), first, "never during the drag");
	assert_eq!(
		live.app().render_state().submitted().len(),
		requests,
		"and no picture is asked for"
	);
	// The release is the settled change: one measurement, at the new place.
	release(&mut live, a, 30.0);
	live.settle();
	assert_eq!(measures(&live), first + 1, "once after it settled");
	let moved = live.app().measured_for(a).expect("measured again");
	assert_ne!(moved, at, "from the new pixels");
	assert_eq!(live.shown(a), Some(live.expected(a).checksum));
}

#[test]
fn a_drag_that_rests_measures_where_it_has_got_to_and_the_release_adds_nothing() {
	let _serial = serial();
	let mut live = Live::new(false);
	let a = live.add(20.0, 20.0, 100.0, 80.0);
	live.send(Msg::Adjust(AdjustMsg::Auto {
		target: AdjustTarget::Active,
		on: true,
	}));
	live.settle();
	let first = live.app().render_state().counters().3;
	drag(&mut live, a, 25.0);
	// The rest: 150 ms of the runtime's clock later the settle timer says so and the picture is made where the drag reached.
	live.ui.advance(149);
	assert_eq!(
		live.app().render_state().counters().3,
		first,
		"nothing at 149 ms"
	);
	live.ui.advance(1);
	live.settle();
	assert_eq!(live.app().render_state().counters().3, first + 1);
	release(&mut live, a, 25.0);
	live.settle();
	assert_eq!(
		live.app().render_state().counters().3,
		first + 1,
		"the release at the same place measures nothing more"
	);
	assert_eq!(live.shown(a), Some(live.expected(a).checksum));
}

#[test]
fn manual_values_survive_a_move_a_resize_and_a_new_preview() {
	let _serial = serial();
	let mut live = Live::new(false);
	let a = live.add(20.0, 20.0, 100.0, 80.0);
	live.send(Msg::Adjust(AdjustMsg::Auto {
		target: AdjustTarget::Active,
		on: true,
	}));
	live.set(0, AdjustField::Brightness, 35.0);
	live.settle();
	let held = |live: &Live| {
		live.app()
			.preview_state()
			.selections()
			.get(a)
			.unwrap()
			.sel
			.adjust
			.manual
			.brightness
	};
	drag(&mut live, a, 10.0);
	release(&mut live, a, 10.0);
	live.settle();
	assert_eq!(held(&live), Some(35), "after a move");
	let sel = live.app().preview_state().selections().get(a).unwrap().sel;
	let (cx, cy) = sel.rect.centre();
	live.send(Msg::Canvas(CanvasMsg::Marquee(MarqueeEvent::Changed(
		vec![(
			MarqueeId(a),
			MarqueeRect {
				centre: Point::new(cx, cy),
				size: Size::new(sel.rect.w + 20.0, sel.rect.h - 10.0),
				angle: 0.0,
			},
		)],
	))));
	live.settle();
	assert_eq!(held(&live), Some(35), "after a resize");
	assert_eq!(
		live.shown(a),
		Some(live.expected(a).checksum),
		"and drawn with it"
	);
	let epoch = live.app().render_state().epoch();
	live.play();
	live.settle();
	assert!(
		live.app().render_state().epoch() > epoch,
		"a new preview is a new raster"
	);
	assert_eq!(held(&live), Some(35), "after a new preview");
	assert_eq!(live.shown(a), Some(live.expected(a).checksum));
	assert!(
		live.app().measured_for(a).is_some(),
		"Auto measured the new preview"
	);
}

// ----- Overlap, the views and what is drawn ---------------------------------------------------------------------------------

#[test]
fn two_overlapping_selections_each_use_all_of_their_own_pixels() {
	let _serial = serial();
	let mut live = Live::new(false);
	let a = live.add(20.0, 20.0, 100.0, 100.0);
	let b = live.add(70.0, 70.0, 100.0, 100.0);
	live.set(0, AdjustField::Brightness, 50.0);
	live.set(1, AdjustField::Contrast, -60.0);
	live.send(Msg::Adjust(AdjustMsg::Auto {
		target: AdjustTarget::Position(1),
		on: true,
	}));
	live.settle();
	for id in [a, b] {
		assert_eq!(
			live.shown(id),
			Some(live.expected(id).checksum),
			"selection {id}"
		);
	}
	// The overlap is drawn as the active selection (b, drawn last) renders it, and a's picture still holds every pixel of a.
	let tile_a = live.app().render_state().tile(a, TileKind::Glass).unwrap();
	assert_eq!(tile_a.pixels, (295, 295));
	let order: Vec<u64> = platen_app::preview::adjusted::overlays(live.app())
		.iter()
		.map(|overlay| overlay.clip.unwrap().0)
		.collect();
	assert_eq!(order, vec![a, b], "the active selection's overlay is last");
	live.send(Msg::Canvas(CanvasMsg::Marquee(MarqueeEvent::Activate(
		Some(MarqueeId(a)),
	))));
	let order: Vec<u64> = platen_app::preview::adjusted::overlays(live.app())
		.iter()
		.map(|overlay| overlay.clip.unwrap().0)
		.collect();
	assert_eq!(order, vec![b, a]);
}

#[test]
fn show_adjustments_off_and_before_held_draw_no_picture() {
	let _serial = serial();
	let mut live = Live::new(false);
	live.add(10.0, 10.0, 60.0, 60.0);
	live.set(0, AdjustField::Brightness, 30.0);
	live.settle();
	assert_eq!(platen_app::preview::adjusted::overlays(live.app()).len(), 1);
	live.send(Msg::Adjust(AdjustMsg::Show(false)));
	assert!(platen_app::preview::adjusted::overlays(live.app()).is_empty());
	live.send(Msg::Adjust(AdjustMsg::Show(true)));
	live.send(Msg::Adjust(AdjustMsg::Before(true)));
	assert!(platen_app::preview::adjusted::overlays(live.app()).is_empty());
	live.send(Msg::Adjust(AdjustMsg::Before(false)));
	assert_eq!(platen_app::preview::adjusted::overlays(live.app()).len(), 1);
}

#[test]
fn the_items_view_shows_each_selection_through_the_one_render_the_scan_calls() {
	let _serial = serial();
	let mut live = Live::new(false);
	let a = live.add(10.0, 10.0, 80.0, 60.0);
	let b = live.add(120.0, 120.0, 60.0, 80.0);
	live.set(0, AdjustField::Brightness, 40.0);
	live.set(1, AdjustField::Gamma, 1.7);
	live.settle();
	assert!(
		live.app().render_state().tile(a, TileKind::Item).is_none(),
		"not asked for while Glass is shown"
	);
	live.send(Msg::View(View::Items));
	live.settle();
	let raster = live.raster();
	for id in [a, b] {
		let item = live.app().preview_state().selections().get(id).unwrap();
		let resolved = resolve(
			&live.app().form().settings.adjust_defaults,
			&item.sel.adjust,
			live.app().measured_for(id).as_ref(),
			&ColourMode::Colour,
		);
		let wanted = render(
			&raster,
			&Geometry::Selection {
				selection: &item.sel,
				origin_mm: (0.0, 0.0),
				edge: Edge::WHITE,
			},
			&resolved,
			&Cancel::Never,
		)
		.unwrap();
		let tile = live
			.app()
			.render_state()
			.tile(id, TileKind::Item)
			.expect("an Items picture");
		let straight: Vec<u8> = wanted.to_rgba8();
		assert_eq!(
			tile.checksum,
			TileData::new(0, 0, wanted.width(), wanted.height(), 1, straight).checksum
		);
	}
	// Changing a value while Items is shown changes that selection's Items picture and its Glass picture together.
	let item_before = live
		.app()
		.render_state()
		.tile(a, TileKind::Item)
		.unwrap()
		.checksum;
	live.set(0, AdjustField::Contrast, 50.0);
	live.settle();
	assert_ne!(
		live.app()
			.render_state()
			.tile(a, TileKind::Item)
			.unwrap()
			.checksum,
		item_before
	);
	assert_eq!(live.shown(a), Some(live.expected(a).checksum));
}

#[test]
fn a_removed_selection_takes_its_pictures_with_it_and_undo_brings_them_back() {
	let _serial = serial();
	let mut live = Live::new(false);
	let a = live.add(10.0, 10.0, 80.0, 60.0);
	live.set(0, AdjustField::Brightness, 40.0);
	live.settle();
	let shown = live.shown(a);
	live.send(Msg::Canvas(CanvasMsg::Remove));
	assert!(live.shown(a).is_none());
	live.send(Msg::History(HistoryMsg::Undo));
	live.settle();
	assert_eq!(live.shown(a), shown);
}

// ----- Goldens ------------------------------------------------------------------------------------------------------------

fn two_looks(live: &mut Live) {
	live.add(10.0, 18.0, 80.0, 70.0);
	live.add(104.0, 130.0, 90.0, 120.0);
	live.set(0, AdjustField::Brightness, 55.0);
	live.set(0, AdjustField::Contrast, 30.0);
	live.set(1, AdjustField::Brightness, -45.0);
	live.set(1, AdjustField::Saturation, -100.0);
	live.settle();
}

#[test]
fn golden_the_glass_view_with_two_selections_through_their_own_values() {
	let _serial = serial();
	let mut live = Live::new(false);
	two_looks(&mut live);
	assert_shown(&mut live.ui, "live/glass-two-selections", &[1.0]);
}

#[test]
fn golden_the_items_view_with_two_selections_through_their_own_values() {
	let _serial = serial();
	let mut live = Live::new(false);
	two_looks(&mut live);
	live.send(Msg::View(View::Items));
	live.settle();
	assert_shown(&mut live.ui, "live/items-two-selections", &[1.0]);
}

// ----- The worker's own budgets --------------------------------------------------------------------------------------------

#[test]
fn a_superseded_render_stops_within_five_milliseconds() {
	let _serial = serial();
	// A selection over the whole glass, the largest the preview makes. Each round starts a render, lets it run for a
	// different time, then changes a value: the keyed job is replaced and the old one sees its token at its next 32 rows.
	let mut live = Live::new(false);
	let area = live.app().form().glass();
	live.add(0.0, 0.0, area.width, area.height);
	live.settle();
	let counters = |live: &Live| live.app().render_state().counters();
	let (mut worst, mut samples) = (Duration::ZERO, 0);
	for round in 0..40_u64 {
		let (started, _, cancelled, _) = counters(&live);
		live.ui.dispatch(Msg::Adjust(AdjustMsg::Set {
			target: AdjustTarget::Active,
			field: AdjustField::Brightness,
			value: f64::from(round as u32 * 2) - 40.0,
		}));
		live.ui.step();
		while counters(&live).0 == started {
			std::hint::spin_loop();
		}
		// Supersede it at a different point of its run each round.
		let wait = Instant::now() + Duration::from_micros(100 + round * 60);
		while Instant::now() < wait {
			std::hint::spin_loop();
		}
		live.ui.dispatch(Msg::Adjust(AdjustMsg::Set {
			target: AdjustTarget::Active,
			field: AdjustField::Brightness,
			value: f64::from(round as u32 * 2) - 39.0,
		}));
		let at = Instant::now();
		live.ui.step();
		loop {
			if counters(&live).2 > cancelled {
				worst = worst.max(at.elapsed());
				samples += 1;
				break;
			}
			// It had finished before it was superseded: nothing to stop.
			if at.elapsed() > Duration::from_millis(50) {
				break;
			}
			std::hint::spin_loop();
		}
		live.settle();
	}
	eprintln!(
		"a superseded render of a {} x {} pixel selection: {samples} caught mid-run, the slowest stopped within {worst:?}",
		live.app()
			.render_state()
			.tile(1, TileKind::Glass)
			.map_or(0, |t| t.pixels.0),
		live.app()
			.render_state()
			.tile(1, TileKind::Glass)
			.map_or(0, |t| t.pixels.1),
	);
	assert!(samples >= 5, "only {samples} runs were caught mid-render");
	assert!(worst < Duration::from_millis(5), "{worst:?}");
}

/// The resident set of this process, in kilobytes.
fn rss_kb() -> u64 {
	std::fs::read_to_string("/proc/self/status")
		.unwrap()
		.lines()
		.find_map(|line| line.strip_prefix("VmRSS:"))
		.and_then(|rest| rest.trim().trim_end_matches("kB").trim().parse().ok())
		.expect("VmRSS")
}

#[test]
fn fifty_selections_add_at_most_forty_eight_megabytes_over_the_plain_preview() {
	let _serial = serial();
	let mut live = Live::new(false);
	live.settle();
	let before = rss_kb();
	for index in 0..50 {
		// The size of a 10 x 15 cm print (295 x 443 pixels), laid over each other.
		live.add(
			f64::from(index % 5) * 20.0,
			f64::from(index % 3) * 20.0,
			100.0,
			150.0,
		);
		live.send(Msg::Adjust(AdjustMsg::Set {
			target: AdjustTarget::Active,
			field: AdjustField::Brightness,
			value: f64::from(index) - 25.0,
		}));
	}
	live.settle();
	// Each is changed once more, as a person working down the list would.
	for index in 0..50 {
		live.set(index, AdjustField::Contrast, f64::from(index as u32) - 20.0);
		live.settle();
	}
	let grown = rss_kb().saturating_sub(before);
	let bytes = live.app().render_state().bytes();
	eprintln!(
		"50 selections of 295 x 443: RSS grew {} MB, tiles hold {} MB",
		grown / 1024,
		bytes / (1024 * 1024)
	);
	assert!(grown <= 48 * 1024, "RSS grew {} kB", grown);
}

#[test]
fn the_tiles_stay_under_32_megabytes_and_the_active_one_is_never_let_go() {
	let _serial = serial();
	let mut live = Live::new(false);
	// Forty big selections: 40 x 443 x 590 x 4 bytes is more than the cap.
	for index in 0..40 {
		live.add(
			f64::from(index % 3) * 10.0,
			f64::from(index % 4) * 10.0,
			150.0,
			200.0,
		);
	}
	live.settle();
	let cap = 32 * 1024 * 1024;
	let active = live.app().preview_state().selections().active_id().unwrap();
	let held = live.app().render_state().bytes();
	let shown = (1..=40)
		.filter(|id| {
			live.app()
				.render_state()
				.tile(*id, TileKind::Glass)
				.is_some()
		})
		.count();
	eprintln!(
		"40 big selections: {} MB held, {shown} of 40 drawn through their values",
		held / (1024 * 1024)
	);
	assert!(
		held <= cap + 1024 * 1024,
		"capped at 32 MB (the active one's second buffer may stand over): {held}"
	);
	assert!(
		shown < 40 && shown > 10,
		"some are let go, most are kept: {shown}"
	);
	assert!(
		live.app()
			.render_state()
			.tile(active, TileKind::Glass)
			.is_some(),
		"never the active one"
	);
	// Making another selection active brings its picture back, and another goes.
	let other = (1..=40)
		.find(|id| {
			live.app()
				.render_state()
				.tile(*id, TileKind::Glass)
				.is_none()
		})
		.unwrap();
	live.send(Msg::Canvas(CanvasMsg::Marquee(MarqueeEvent::Activate(
		Some(MarqueeId(other)),
	))));
	live.settle();
	assert!(
		live.app()
			.render_state()
			.tile(other, TileKind::Glass)
			.is_some()
	);
	assert!(live.app().render_state().bytes() <= cap + 1024 * 1024);
}

// ----- Latency (WP-PLT-16 budget) --------------------------------------------------------------------------------------------

fn percentile(sorted: &[f64], p: f64) -> f64 {
	let at = ((sorted.len() as f64 - 1.0) * p).round() as usize;
	sorted[at]
}

fn summary(label: &str, mut values: Vec<f64>) -> (f64, f64, f64) {
	values.sort_by(f64::total_cmp);
	let (p50, p95, max) = (
		percentile(&values, 0.5),
		percentile(&values, 0.95),
		*values.last().unwrap(),
	);
	eprintln!(
		"{label}: {} samples, median {p50:.1} ms, 95th percentile {p95:.1} ms, max {max:.1} ms",
		values.len()
	);
	(p50, p95, max)
}

/// Every frame the window recorded, kept as they come (the log is a ring that forgets the early ones).
#[derive(Default)]
struct Frames {
	frames: Vec<log::FrameRecord>,
	last: u64,
}

impl Frames {
	fn collect(&mut self) {
		for frame in log::frames_since(self.last) {
			self.last = self.last.max(frame.frame);
			self.frames.push(frame);
		}
	}

	/// The time of the first frame that carries `stamp`, on the frame log's clock.
	fn time_of(&self, stamp: u64) -> u64 {
		self.frames
			.iter()
			.find(|f| f.stamp >= stamp)
			.expect("a frame carries the stamp")
			.t_us
	}
}

/// Waits until `until` the way a window does: messages from the worker run and frames are painted and recorded.
fn wait_pumping(live: &mut Live, rec: &mut Frames, until: Instant) {
	loop {
		let left = until.saturating_duration_since(Instant::now());
		if left.is_zero() {
			return;
		}
		let _ = live.ui.drive(json!({
			"method": "wait_for",
			"params": {"condition": {"stamp_at_least": u64::MAX}, "timeout_ms": left.as_millis().max(1) as u64},
		}));
		rec.collect();
	}
}

#[test]
fn latency_a_slider_step_to_adjusted_pixels_on_screen_for_a_10_by_15_cm_selection() {
	let _serial = serial();
	let mut live = Live::new(true);
	// 10 x 15 cm at 75 dpi is 295 x 443 pixels. The Photo defaults: Auto on and Sharpen low (the area corrections run inside
	// `render` once WP-PLT-23 merges; until then Sharpen is a value the chain passes over).
	let id = live.add(10.0, 10.0, 100.0, 150.0);
	live.send(Msg::Adjust(AdjustMsg::Auto {
		target: AdjustTarget::Active,
		on: true,
	}));
	live.set(0, AdjustField::Sharpen, 1.0);
	live.settle();
	let size = live
		.app()
		.render_state()
		.tile(id, TileKind::Glass)
		.unwrap()
		.pixels;
	assert!(size.0 == 295 && (442..=443).contains(&size.1), "{size:?}");
	log::frame_summary(true);
	let mut rec = Frames::default();
	const STEPS: u32 = 200;
	let tick = Duration::from_micros(16_667);
	let start = Instant::now();
	let mut sent = Vec::new();
	for step in 0..STEPS {
		wait_pumping(&mut live, &mut rec, start + tick * step);
		let t0 = log::now_us();
		live.ui.dispatch(Msg::Adjust(AdjustMsg::Set {
			target: AdjustTarget::Active,
			field: AdjustField::Brightness,
			value: f64::from(step % 100) - 50.0,
		}));
		sent.push((t0, live.app().render_state().generation(id)));
	}
	wait_pumping(
		&mut live,
		&mut rec,
		Instant::now() + Duration::from_millis(300),
	);
	live.settle();
	wait_pumping(
		&mut live,
		&mut rec,
		Instant::now() + Duration::from_millis(50),
	);
	let installs: Vec<_> = live
		.app()
		.render_state()
		.installs()
		.iter()
		.filter(|i| i.id == id && i.kind == TileKind::Glass && i.stage == Stage::Full)
		.copied()
		.collect();
	let mut latencies = Vec::new();
	for (t0, generation) in &sent {
		let first = installs
			.iter()
			.find(|i| i.generation >= *generation)
			.expect("the step's picture or a newer one was shown");
		latencies.push((rec.time_of(first.stamp).saturating_sub(*t0)) as f64 / 1000.0);
	}
	eprintln!(
		"{} frames recorded; mean render of a frame {:.1} ms",
		rec.frames.len(),
		rec.frames.iter().map(|f| f.present_us).sum::<u64>() as f64
			/ rec.frames.len().max(1) as f64
			/ 1000.0
	);
	let (started, finished, cancelled, _) = live.app().render_state().counters();
	eprintln!(
		"renders: {started} started, {finished} finished, {cancelled} cancelled for {STEPS} steps"
	);
	let (p50, p95, _) = summary("10 x 15 cm selection, slider step to frame", latencies);
	if !cfg!(debug_assertions) {
		assert!(p50 <= 33.0, "median {p50:.1} ms is over 33 ms");
		assert!(p95 <= 50.0, "95th percentile {p95:.1} ms is over 50 ms");
	}
}

#[test]
fn latency_a_selection_over_the_whole_glass_shows_a_draft_then_the_full_picture() {
	let _serial = serial();
	let mut live = Live::new(true);
	let area = live.app().form().glass();
	let (w, h) = (area.width, area.height);
	let id = live.add(0.0, 0.0, w, h);
	live.send(Msg::Adjust(AdjustMsg::Auto {
		target: AdjustTarget::Active,
		on: true,
	}));
	live.set(0, AdjustField::Sharpen, 1.0);
	live.settle();
	let shown = live
		.app()
		.render_state()
		.tile(id, TileKind::Glass)
		.unwrap()
		.pixels;
	eprintln!(
		"whole glass: {} x {} pixels ({:.2} megapixels)",
		shown.0,
		shown.1,
		f64::from(shown.0) * f64::from(shown.1) / 1e6
	);
	log::frame_summary(true);
	let mut rec = Frames::default();
	let mut sent = Vec::new();
	for step in 0..30u32 {
		let until = Instant::now() + Duration::from_millis(400);
		let t0 = log::now_us();
		live.ui.dispatch(Msg::Adjust(AdjustMsg::Set {
			target: AdjustTarget::Active,
			field: AdjustField::Brightness,
			value: f64::from(step) * 3.0 - 45.0,
		}));
		sent.push((t0, live.app().render_state().generation(id)));
		wait_pumping(&mut live, &mut rec, until);
	}
	live.settle();
	wait_pumping(
		&mut live,
		&mut rec,
		Instant::now() + Duration::from_millis(100),
	);
	let installs: Vec<_> = live
		.app()
		.render_state()
		.installs()
		.iter()
		.filter(|i| i.id == id && i.kind == TileKind::Glass)
		.copied()
		.collect();
	let (mut draft, mut full) = (Vec::new(), Vec::new());
	for (t0, generation) in &sent {
		for install in installs.iter().filter(|i| i.generation == *generation) {
			let ms = (rec.time_of(install.stamp).saturating_sub(*t0)) as f64 / 1000.0;
			match install.stage {
				Stage::Draft => draft.push(ms),
				Stage::Full => full.push(ms),
			}
		}
	}
	assert_eq!(full.len(), sent.len(), "every step ends in a full picture");
	assert_eq!(draft.len(), sent.len(), "and began with a draft");
	let (_, _, draft_max) = summary("whole glass, change to the draft on screen", draft);
	let (_, _, full_max) = summary("whole glass, change to the full picture on screen", full);
	if !cfg!(debug_assertions) {
		assert!(draft_max <= 50.0, "the draft took {draft_max:.1} ms");
		assert!(full_max <= 250.0, "the full picture took {full_max:.1} ms");
	}
}

// ----- Preview equals scan ---------------------------------------------------------------------------------------------------

#[test]
fn the_saved_file_equals_the_items_picture_after_one_selections_values_changed() {
	use platen_app::backend::Handoff;
	use platen_app::msg::{NumberField, Pick};
	use platen_backend::BackendThread;
	use platen_output::RealFs;
	use std::sync::mpsc;

	let _serial = serial();
	let dir = tempfile::tempdir().unwrap();
	let (etx, events) = mpsc::channel();
	let (jtx, jobs) = mpsc::channel();
	let thread = BackendThread::spawn(Box::new(MockBackend::new()), etx);
	let app = Platen::new()
		.with_date("2026-12-12".to_string())
		.with_fs(Arc::new(RealFs))
		.with_detection_held(true)
		.with_job_sink(Arc::new(move |m| {
			let _ = jtx.send(m);
		}));
	let mut ui = Harness::builder()
		.size(1120.0, 720.0)
		.theme(ThemeId::AfterglowDark)
		.locale("en-CA")
		.render_frames(false)
		.build(app);
	platen_app::i18n::set_locale("en-CA");
	ui.dispatch(Msg::BackendStarted(Handoff::new(thread)));
	// The backend and the job pipeline have threads of their own (WP-PLT-36 moves them onto tasks): what they post is
	// carried in, and the app's tasks (the render pool's pictures) run to idle after each message.
	let pump = |ui: &mut Harness<Platen>, done: &dyn Fn(&Platen) -> bool| {
		let end = Instant::now() + Duration::from_secs(30);
		loop {
			ui.run_until_idle();
			if done(ui.app()) {
				return;
			}
			assert!(Instant::now() < end, "the app never got there");
			while let Ok(m) = jobs.try_recv() {
				ui.dispatch(Msg::Job(m));
			}
			if let Ok(e) = events.recv_timeout(Duration::from_millis(2)) {
				ui.dispatch(Msg::Backend(e));
			}
		}
	};
	pump(&mut ui, &|a| a.form().caps.is_some());
	ui.dispatch(Msg::Folder(dir.path().to_string_lossy().into_owned()));
	ui.dispatch(Msg::Pick(Pick::Format, 1));
	let dpi = ui.app().form().preview_request().unwrap().resolution;
	ui.dispatch(Msg::Number(NumberField::Resolution, dpi.to_string()));
	ui.dispatch(Msg::Preview);
	pump(&mut ui, &|a| {
		a.preview_state().phase() == platen_app::preview::Phase::Done
	});
	// Two selections on whole preview pixels, so the scan samples the same places as the preview.
	let px = 25.4 / 75.0;
	for (x, y, w, h) in [(40.0, 30.0, 90.0, 60.0), (150.0, 40.0, 60.0, 90.0)] {
		let (x, y, w, h) = (x * px, y * px, w * px, h * px);
		let rect = MarqueeRect {
			centre: Point::new(x + w / 2.0, y + h / 2.0),
			size: Size::new(w, h),
			angle: 0.0,
		};
		ui.dispatch(Msg::Canvas(CanvasMsg::Marquee(MarqueeEvent::Create(rect))));
	}
	ui.dispatch(Msg::View(View::Items));
	ui.dispatch(Msg::Adjust(AdjustMsg::Set {
		target: AdjustTarget::Position(1),
		field: AdjustField::Brightness,
		value: 35.0,
	}));
	ui.dispatch(Msg::Adjust(AdjustMsg::Set {
		target: AdjustTarget::Position(1),
		field: AdjustField::Contrast,
		value: -30.0,
	}));
	pump(&mut ui, &|a| a.render_state().idle());
	ui.dispatch(Msg::Scan);
	pump(&mut ui, &|a| !a.job().busy() && a.job().last().is_some());
	let app = ui.app();
	assert_eq!(app.job().last().unwrap().saved, 2);
	let tiles: Vec<_> = app
		.preview_state()
		.selections()
		.items()
		.iter()
		.map(|item| {
			app.render_state()
				.tile(item.id, TileKind::Item)
				.unwrap()
				.image
				.clone()
		})
		.collect();
	let mut differ = 0;
	for (index, name) in ["scan_2026-12-12_001.png", "scan_2026-12-12_002.png"]
		.iter()
		.enumerate()
	{
		let decoder = png::Decoder::new(std::io::BufReader::new(
			std::fs::File::open(dir.path().join(name)).unwrap(),
		));
		let mut reader = decoder.read_info().unwrap();
		let mut buf = vec![0; reader.output_buffer_size().unwrap()];
		let info = reader.next_frame(&mut buf).unwrap();
		buf.truncate(info.buffer_size());
		let tile = &tiles[index];
		assert_eq!(
			(info.width, info.height),
			(tile.width, tile.height),
			"{name}"
		);
		let rgb: Vec<u8> = tile
			.pixels
			.chunks_exact(4)
			.flat_map(|p| [p[0], p[1], p[2]])
			.collect();
		assert!(buf == rgb, "{name} is not the Items picture byte for byte");
		differ += usize::from(
			index == 1
				&& buf
					!= tiles[0]
						.pixels
						.chunks_exact(4)
						.flat_map(|p| [p[0], p[1], p[2]])
						.collect::<Vec<u8>>(),
		);
	}
	assert_eq!(differ, 1);
}
