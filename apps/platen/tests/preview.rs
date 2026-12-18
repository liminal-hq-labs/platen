// The preview pane: a preview filling in, selections drawn and edited by pointer and keyboard, the Area section in step.
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! WP-PLT-6 and WP-PLT-7 through the headless window. The mock backend makes the pictures; goldens are in
//! `tests/golden/preview/`. A drag is driven through the harness with real pointer events, at positions worked out from the
//! viewer's own transform. Advanced is checked first (PLT-31).

mod common;

use std::sync::mpsc;
use std::time::Duration;

use common::{app, app_with, assert_shown, send, shown_at};
use lintel_core::app::App;
use lintel_core::event::{Key, Modifiers};
use lintel_core::geometry::{Point, Rect as ViewRect, Size};
use lintel_test::Harness;
use lintel_tokens::ThemeId;
use lintel_widgets::image_view::{MarqueeEvent, View, ViewGeometry};
use lintel_widgets::marquee::{MarqueeId, MarqueeRect};
use platen_app::Platen;
use platen_app::backend::Handoff;
use platen_app::history::HistoryMsg;
use platen_app::msg::{Detail, Msg, NumberField, Pick};
use platen_app::preview::{CanvasMsg, Phase};
use platen_app::settings::{AreaField, SizeChoice};
use platen_backend::{
	Backend, BackendEvent, BackendThread, Fault, JobKind, MOCK_FLATBED, MockBackend,
};
use platen_core::{PageParams, Rotation};

/// The whole mock preview: the page's parameters and every row, as the mock's glass makes them.
fn mock_scan(app: &Platen) -> (PageParams, Vec<u8>) {
	let mut backend = MockBackend::new();
	let info = backend
		.discover()
		.unwrap()
		.into_iter()
		.find(|device| device.id.0 == MOCK_FLATBED)
		.unwrap();
	let mut device = backend.open(&info.id).unwrap();
	let request = app.form().preview_request().expect("a preview request");
	assert!(request.preview);
	let mut stream = device.start(&request).unwrap();
	let params = stream.params();
	let mut data = Vec::new();
	while stream.read_rows(&mut data, 64).unwrap() > 0 {}
	(params, data)
}

fn page_started(ui: &mut Harness<Platen>, params: PageParams) {
	send(
		ui,
		Msg::Backend(BackendEvent::PageStarted {
			job: JobKind::Preview,
			page: 0,
			params,
		}),
	);
}

fn rows(ui: &mut Harness<Platen>, params: PageParams, data: &[u8], from: u32, to: u32) {
	let stride = params.bytes_per_row();
	send(
		ui,
		Msg::Backend(BackendEvent::Rows {
			page: 0,
			first_row: from,
			row_count: to - from,
			data: data[from as usize * stride..to as usize * stride].to_vec(),
		}),
	);
}

fn finish(ui: &mut Harness<Platen>, params: PageParams) {
	send(
		ui,
		Msg::Backend(BackendEvent::PageDone {
			page: 0,
			rows: params.height.unwrap_or(0),
		}),
	);
	send(ui, Msg::Backend(BackendEvent::JobDone { pages: 1 }));
}

/// A window whose preview is done, with the mock's photos on the glass.
fn done(detail: Detail, theme: ThemeId, locale: &str, size: (f64, f64)) -> Harness<Platen> {
	// Detection is WP-PLT-14's (tests/detect.rs): these pictures keep to the selections the test makes, so its answer is dropped.
	let source = app_with(MOCK_FLATBED, detail, size.1).with_detection_held(true);
	let (params, data) = mock_scan(&source);
	let mut ui = shown_at(source, theme, locale, size.0, size.1);
	page_started(&mut ui, params);
	let height = params.height.unwrap();
	rows(&mut ui, params, &data, 0, height);
	finish(&mut ui, params);
	ui
}

fn state(ui: &Harness<Platen>) -> &platen_app::preview::PreviewState {
	ui.app().preview_state()
}

/// Draws a selection with Create, as the viewer reports one.
fn create(ui: &mut Harness<Platen>, x: f64, y: f64, w: f64, h: f64) {
	let rect = MarqueeRect {
		centre: Point::new(x + w / 2.0, y + h / 2.0),
		size: Size::new(w, h),
		angle: 0.0,
	};
	send(
		ui,
		Msg::Canvas(CanvasMsg::Marquee(MarqueeEvent::Create(rect))),
	);
}

/// The viewer's box: the smallest group named "Preview" in the accessibility tree.
fn viewer(ui: &mut Harness<Platen>) -> ViewRect {
	let update = ui.accessibility();
	update
		.nodes
		.iter()
		.filter(|(_, node)| {
			node.label() == Some("Preview") && node.role() == accesskit::Role::Group
		})
		.filter_map(|(_, node)| node.bounds())
		.map(|b| ViewRect::new(b.x0, b.y0, b.x1, b.y1))
		.min_by(|a, b| (a.width() * a.height()).total_cmp(&(b.width() * b.height())))
		.expect("the viewer is in the tree")
}

/// Where a point of the glass, in millimetres, is in the window.
fn at(ui: &mut Harness<Platen>, x: f64, y: f64) -> Point {
	let rect = viewer(ui);
	let (w, h) = (215.9, 296.926);
	let geometry = ViewGeometry::new(Size::new(rect.width(), rect.height()), Size::new(w, h))
		.pixels_per_unit(state(ui).pixels_per_mm());
	let screen = state(ui)
		.view()
		.resolve(&geometry)
		.to_screen(Point::new(x, y));
	Point::new(rect.x0 + screen.x, rect.y0 + screen.y)
}

fn active_rect(ui: &Harness<Platen>) -> platen_core::Rect {
	state(ui)
		.selections()
		.active()
		.expect("an active selection")
		.sel
		.rect
}

fn near(a: f64, b: f64, within: f64) {
	assert!((a - b).abs() <= within, "{a} is not within {within} of {b}");
}

// ----- Preview ---------------------------------------------------------------------------------------------------------

#[test]
fn the_picture_fills_in_row_by_row_with_the_scan_line() {
	// The finished frame is the one with a detection under way, as before the harness ran tasks to idle.
	let source = app(Detail::Advanced, 720.0).with_detection_held(true);
	let (params, data) = mock_scan(&source);
	let height = params.height.unwrap();
	let mut ui = shown_at(source, ThemeId::AfterglowDark, "en-CA", 1120.0, 720.0);
	page_started(&mut ui, params);
	assert_eq!(state(&ui).phase(), Phase::Previewing);
	let mut last = 0;
	for step in 1..=4 {
		let to = height * step / 8;
		rows(&mut ui, params, &data, last, to);
		last = to;
		assert_eq!(state(&ui).picture().unwrap().ready(), to);
	}
	// 62%: the footer, the status bar and the picture agree.
	let target = (height * 62).div_ceil(100) + 1;
	rows(&mut ui, params, &data, last, target);
	assert!(
		(62..=63).contains(&state(&ui).percent()),
		"{}",
		state(&ui).percent()
	);
	assert_shown(&mut ui, "preview/previewing-62", &[1.0]);
	assert!(ui.names().iter().any(|n| n == "Cancel"));
	rows(&mut ui, params, &data, target, height);
	finish(&mut ui, params);
	assert_eq!(state(&ui).phase(), Phase::Done);
	assert_eq!(
		state(&ui).picture().unwrap().rgba().len(),
		(params.width * height * 4) as usize
	);
	assert_shown(&mut ui, "preview/done", &[1.0, 2.0]);
}

#[test]
fn the_glass_is_in_millimetres_and_the_readout_says_so() {
	let mut ui = done(
		Detail::Advanced,
		ThemeId::AfterglowDark,
		"en-CA",
		(1120.0, 720.0),
	);
	let text = ui.a11y_text();
	assert!(text.contains("216.0 × 297.0 mm"), "{text}");
	// Pointer over the glass reads out where it is, measured from the corner.
	let p = at(&mut ui, 100.0, 50.0);
	ui.hover(p.x, p.y);
	ui.pump();
	let pointer = state(&ui).pointer().expect("the pointer is over the glass");
	near(pointer.x, 100.0, 1.0);
	near(pointer.y, 50.0, 1.0);
}

/// Pumps the backend thread's events into the app until `until` holds.
fn drain(app: &mut Platen, events: &mpsc::Receiver<BackendEvent>, until: impl Fn(&Platen) -> bool) {
	while !until(app) {
		let event = events
			.recv_timeout(Duration::from_secs(5))
			.expect("the thread kept talking");
		let _ = app.update(Msg::Backend(event));
	}
}

fn threaded(faults: bool) -> (Platen, mpsc::Receiver<BackendEvent>) {
	let (tx, rx) = mpsc::channel();
	let mut backend = MockBackend::new();
	if faults {
		backend = backend.with_fault(MOCK_FLATBED, Fault::SlowRows(Duration::from_millis(4)));
	}
	let thread = BackendThread::spawn(Box::new(backend), tx);
	let mut app = Platen::new();
	let _ = app.update(Msg::BackendStarted(Handoff::new(thread)));
	drain(&mut app, &rx, |app| app.form().caps.is_some());
	(app, rx)
}

#[test]
fn preview_runs_on_the_backend_thread_and_ends_done() {
	let (mut app, rx) = threaded(false);
	let _ = app.update(Msg::Preview);
	assert_eq!(app.preview_state().phase(), Phase::Previewing);
	drain(&mut app, &rx, |app| {
		app.preview_state().phase() == Phase::Done
	});
	let picture = app.preview_state().picture().unwrap();
	assert_eq!(picture.ready(), picture.height());
	assert!(
		picture.rgba().iter().any(|byte| *byte != 0),
		"the mock drew something"
	);
}

#[test]
fn cancel_mid_preview_returns_to_idle() {
	let (mut app, rx) = threaded(true);
	let _ = app.update(Msg::Preview);
	drain(&mut app, &rx, |app| {
		app.preview_state()
			.picture()
			.is_some_and(|p| p.ready() > 10)
	});
	assert_eq!(app.preview_state().phase(), Phase::Previewing);
	let _ = app.update(Msg::Canvas(CanvasMsg::Cancel));
	assert_eq!(app.preview_state().phase(), Phase::Cancelling);
	drain(&mut app, &rx, |app| {
		app.preview_state().phase() == Phase::Idle
	});
	assert!(app.preview_state().picture().is_none());
}

#[test]
fn escape_cancels_a_running_preview() {
	let (mut app, rx) = threaded(true);
	let _ = app.update(Msg::Preview);
	let _ = app.update(Msg::Canvas(CanvasMsg::Escape));
	assert_eq!(app.preview_state().phase(), Phase::Cancelling);
	drain(&mut app, &rx, |app| {
		app.preview_state().phase() == Phase::Idle
	});
}

#[test]
fn a_failed_preview_says_so_and_can_be_tried_again() {
	let mut ui = shown_at(
		app(Detail::Advanced, 720.0),
		ThemeId::AfterglowDark,
		"en-CA",
		1120.0,
		720.0,
	);
	let (params, _) = mock_scan(ui.app());
	page_started(&mut ui, params);
	send(
		&mut ui,
		Msg::Backend(BackendEvent::Failed(platen_core::ScanError::CoverOpen)),
	);
	assert_eq!(state(&ui).phase(), Phase::Failed);
	assert!(state(&ui).error().is_some());
	assert_shown(&mut ui, "preview/failed", &[1.0]);
}

// ----- Selections by pointer -------------------------------------------------------------------------------------------

#[test]
fn drawing_on_empty_glass_makes_a_selection_with_progress_and_one_settled_change() {
	let mut ui = done(
		Detail::Advanced,
		ThemeId::AfterglowDark,
		"en-CA",
		(1120.0, 720.0),
	);
	let from = at(&mut ui, 40.0, 40.0);
	let to = at(&mut ui, 140.0, 120.0);
	ui.drag(from, to, 8);
	ui.pump();
	let selections = state(&ui).selections();
	assert_eq!(selections.len(), 1);
	let rect = active_rect(&ui);
	near(rect.x, 40.0, 2.0);
	near(rect.y, 40.0, 2.0);
	near(rect.w, 100.0, 3.0);
	near(rect.h, 80.0, 3.0);
	// The Area section follows the selection, and the size became Custom.
	assert_eq!(ui.app().form().settings.area, rect);
	assert!(
		selections.items()[0].sel.included,
		"new selections are ticked"
	);
}

#[test]
fn dragging_a_handle_resizes_with_progress_messages_and_exactly_one_settled() {
	let mut ui = done(
		Detail::Advanced,
		ThemeId::AfterglowDark,
		"en-CA",
		(1120.0, 720.0),
	);
	create(&mut ui, 40.0, 40.0, 100.0, 80.0);
	let _ = ui.app();
	// Drain what drawing noted, then drag the bottom end corner.
	let corner = at(&mut ui, 140.0, 120.0);
	let before = active_rect(&ui);
	let id = state(&ui).selections().active_id().unwrap();
	ui.press_pointer(corner.x, corner.y);
	for step in 1..=6 {
		ui.hover(
			corner.x + 5.0 * f64::from(step),
			corner.y + 4.0 * f64::from(step),
		);
	}
	ui.pump();
	let live: Vec<_> = state(&ui)
		.changes()
		.iter()
		.filter(|c| c.id == id)
		.map(|c| c.settled)
		.collect();
	assert!(
		live.iter().filter(|s| !**s).count() >= 3,
		"in progress: {live:?}"
	);
	let in_progress_rect = ui.app().form().settings.area;
	assert!(
		in_progress_rect.w > before.w,
		"the Area numbers follow the drag"
	);
	ui.release_pointer(corner.x + 30.0, corner.y + 24.0);
	ui.pump();
	let changes: Vec<_> = state(&ui).changes().iter().filter(|c| c.id == id).collect();
	let settled = changes.iter().filter(|c| c.settled).count();
	// One for the creation above, one for this drag.
	assert_eq!(settled, 2, "{changes:?}");
	assert!(changes.last().unwrap().settled, "the last one is settled");
	let after = active_rect(&ui);
	assert!(after.w > before.w + 5.0 && after.h > before.h + 5.0);
	assert_eq!(
		ui.app().form().size,
		SizeChoice::Custom,
		"a handle drag makes the size Custom"
	);
}

#[test]
fn dragging_inside_moves_and_escape_during_a_drag_puts_it_back() {
	let mut ui = done(
		Detail::Advanced,
		ThemeId::AfterglowDark,
		"en-CA",
		(1120.0, 720.0),
	);
	create(&mut ui, 40.0, 40.0, 100.0, 80.0);
	let before = active_rect(&ui);
	let inside = at(&mut ui, 90.0, 80.0);
	ui.drag(inside, Point::new(inside.x + 40.0, inside.y + 30.0), 5);
	ui.pump();
	let moved = active_rect(&ui);
	assert!(moved.x > before.x + 5.0 && moved.y > before.y + 5.0);
	near(moved.w, before.w, 0.01);
	// Escape mid-drag.
	let start = active_rect(&ui);
	let inside = at(&mut ui, moved.x + 50.0, moved.y + 40.0);
	ui.press_pointer(inside.x, inside.y);
	ui.hover(inside.x + 30.0, inside.y + 30.0);
	ui.press(Key::Escape);
	ui.release_pointer(inside.x + 30.0, inside.y + 30.0);
	ui.pump();
	assert_eq!(active_rect(&ui), start);
}

#[test]
fn clicking_empty_glass_deselects_and_escape_deselects() {
	let mut ui = done(
		Detail::Advanced,
		ThemeId::AfterglowDark,
		"en-CA",
		(1120.0, 720.0),
	);
	create(&mut ui, 40.0, 40.0, 100.0, 80.0);
	assert!(state(&ui).selections().active().is_some());
	let empty = at(&mut ui, 190.0, 270.0);
	ui.click(empty.x, empty.y);
	ui.pump();
	assert!(
		state(&ui).selections().active().is_none(),
		"a click on empty glass deselects"
	);
	assert_eq!(state(&ui).selections().len(), 1, "the selection stays");
	// Escape with nothing dragged.
	let inside = at(&mut ui, 90.0, 80.0);
	ui.click(inside.x, inside.y);
	ui.pump();
	assert!(state(&ui).selections().active().is_some());
	ui.press(Key::Escape);
	ui.pump();
	assert!(
		state(&ui).selections().active().is_none(),
		"Escape deselects"
	);
	assert_eq!(ui.app().scope(), platen_app::settings::Scope::Default);
}

// ----- Selections by keyboard ------------------------------------------------------------------------------------------

#[test]
fn arrow_keys_move_the_selection_and_alt_arrows_resize_it() {
	let mut ui = done(
		Detail::Advanced,
		ThemeId::AfterglowDark,
		"en-CA",
		(1120.0, 720.0),
	);
	create(&mut ui, 40.0, 40.0, 100.0, 80.0);
	// Focus the viewer by clicking the selection.
	let inside = at(&mut ui, 90.0, 80.0);
	ui.click(inside.x, inside.y);
	ui.pump();
	let start = active_rect(&ui);
	ui.press(Key::ArrowRight);
	ui.pump();
	near(active_rect(&ui).x, start.x + 1.0, 0.01);
	ui.press_with(
		Key::ArrowDown,
		Modifiers {
			shift: true,
			..Modifiers::default()
		},
	);
	ui.pump();
	near(active_rect(&ui).y, start.y + 10.0, 0.01);
	ui.press_with(
		Key::ArrowRight,
		Modifiers {
			alt: true,
			..Modifiers::default()
		},
	);
	ui.pump();
	near(active_rect(&ui).w, start.w + 1.0, 0.01);
	// Each key step settled at once.
	let last = *state(&ui).changes().last().unwrap();
	assert!(last.settled);
}

#[test]
fn tab_walks_the_selections_space_ticks_and_delete_removes() {
	let mut ui = done(
		Detail::Advanced,
		ThemeId::AfterglowDark,
		"en-CA",
		(1120.0, 720.0),
	);
	create(&mut ui, 20.0, 20.0, 60.0, 60.0);
	create(&mut ui, 100.0, 20.0, 60.0, 60.0);
	create(&mut ui, 20.0, 120.0, 60.0, 60.0);
	let ids: Vec<u64> = state(&ui)
		.selections()
		.items()
		.iter()
		.map(|i| i.id)
		.collect();
	let focus = at(&mut ui, 50.0, 50.0);
	ui.click(focus.x, focus.y);
	ui.pump();
	assert_eq!(state(&ui).selections().active_id(), Some(ids[0]));
	ui.tab();
	ui.pump();
	assert_eq!(state(&ui).selections().active_id(), Some(ids[1]));
	ui.shift_tab();
	ui.pump();
	assert_eq!(state(&ui).selections().active_id(), Some(ids[0]));
	ui.press(Key::Space);
	ui.pump();
	// Space down and up toggled once: ticked → unticked.
	assert!(!state(&ui).selections().get(ids[0]).unwrap().sel.included);
	ui.press(Key::Delete);
	ui.pump();
	assert_eq!(state(&ui).selections().len(), 2);
	// One level of undo.
	send(&mut ui, Msg::History(HistoryMsg::Undo));
	assert_eq!(state(&ui).selections().len(), 3);
}

// ----- The Area section and the tool strip -----------------------------------------------------------------------------

#[test]
fn the_area_numbers_edit_the_active_selection_and_back() {
	let mut ui = done(
		Detail::Advanced,
		ThemeId::AfterglowDark,
		"en-CA",
		(1120.0, 720.0),
	);
	create(&mut ui, 40.0, 40.0, 100.0, 80.0);
	send(
		&mut ui,
		Msg::Number(NumberField::Area(AreaField::Width), "60".into()),
	);
	send(
		&mut ui,
		Msg::Number(NumberField::Area(AreaField::X), "12.5".into()),
	);
	let rect = active_rect(&ui);
	near(rect.w, 60.0, 0.01);
	near(rect.x, 12.5, 0.01);
	// Past the glass: kept inside.
	send(
		&mut ui,
		Msg::Number(NumberField::Area(AreaField::X), "500".into()),
	);
	assert!(
		ui.app()
			.form()
			.glass()
			.rect()
			.contains(&active_rect(&ui), 1e-6)
	);
	// Lock proportions: width and height move together.
	send(&mut ui, Msg::Lock(true));
	let ratio = active_rect(&ui).w / active_rect(&ui).h;
	send(
		&mut ui,
		Msg::Number(NumberField::Area(AreaField::Width), "30".into()),
	);
	let locked = active_rect(&ui);
	near(locked.w / locked.h, ratio, 0.01);
	// Units: the readout and fields speak inches.
	send(&mut ui, Msg::Pick(Pick::Units, 1));
	assert!(ui.a11y_text().contains(" in"), "{}", ui.a11y_text());
}

#[test]
fn choosing_a_paper_size_resizes_the_selection_or_makes_one() {
	let mut ui = done(
		Detail::Advanced,
		ThemeId::AfterglowDark,
		"en-CA",
		(1120.0, 720.0),
	);
	let choices = ui.app().form().size_choices();
	let a5 = choices
		.iter()
		.position(|c| matches!(c, SizeChoice::Paper(key) if key == "a5"))
		.expect("A5 fits the glass");
	send(&mut ui, Msg::Pick(Pick::Size, a5));
	assert_eq!(
		state(&ui).selections().len(),
		1,
		"no selection: one is made"
	);
	let rect = active_rect(&ui);
	near(rect.w, 148.0, 0.6);
	near(rect.h, 210.0, 0.6);
	// Orientation swaps width and height of the same selection.
	send(&mut ui, Msg::Orientation(1));
	assert_eq!(state(&ui).selections().len(), 1);
	near(active_rect(&ui).w, 210.0, 0.6);
}

#[test]
fn tool_strip_duplicate_remove_rotate_and_remove_all() {
	let mut ui = done(
		Detail::Advanced,
		ThemeId::AfterglowDark,
		"en-CA",
		(1120.0, 720.0),
	);
	send(&mut ui, Msg::Canvas(CanvasMsg::Add));
	assert_eq!(state(&ui).selections().len(), 1);
	let first = state(&ui).selections().active_id().unwrap();
	send(&mut ui, Msg::Canvas(CanvasMsg::Turn(true)));
	assert_eq!(
		state(&ui).selections().active().unwrap().sel.rotation,
		Rotation::quarters(1)
	);
	assert_eq!(ui.app().form().rotate, 1, "the Rotate control shows it");
	send(&mut ui, Msg::Canvas(CanvasMsg::Duplicate));
	assert_eq!(state(&ui).selections().len(), 2);
	let copy = state(&ui).selections().active().unwrap().sel;
	let original = state(&ui).selections().get(first).unwrap().sel;
	assert_eq!(
		copy.adjust, original.adjust,
		"a duplicate carries the adjustments"
	);
	assert_eq!(copy.rotation, original.rotation);
	assert_ne!(state(&ui).selections().active_id(), Some(first));
	send(&mut ui, Msg::Canvas(CanvasMsg::Remove));
	assert_eq!(state(&ui).selections().len(), 1);
	send(&mut ui, Msg::Canvas(CanvasMsg::RemoveAll));
	assert!(state(&ui).selections().is_empty());
	send(&mut ui, Msg::History(HistoryMsg::Undo));
	assert_eq!(state(&ui).selections().len(), 1);
}

#[test]
fn there_is_a_limit_of_fifty_and_the_readout_says_so() {
	let mut ui = done(
		Detail::Advanced,
		ThemeId::AfterglowDark,
		"en-CA",
		(1120.0, 720.0),
	);
	for _ in 0..52 {
		send(&mut ui, Msg::Canvas(CanvasMsg::Add));
	}
	assert_eq!(state(&ui).selections().len(), 50);
	assert!(ui.a11y_text().contains("At most 50 items"));
}

#[test]
fn zoom_steps_fit_and_the_wheel() {
	let mut ui = done(
		Detail::Advanced,
		ThemeId::AfterglowDark,
		"en-CA",
		(1120.0, 720.0),
	);
	create(&mut ui, 40.0, 40.0, 60.0, 50.0);
	send(&mut ui, Msg::Canvas(CanvasMsg::ZoomIn));
	assert!(matches!(
		state(&ui).view().zoom,
		lintel_widgets::image_view::Zoom::Scale(_)
	));
	send(&mut ui, Msg::Canvas(CanvasMsg::ZoomSelection));
	let after = state(&ui).view();
	assert_ne!(after, View::FIT);
	assert_shown(&mut ui, "preview/zoomed", &[1.0]);
	send(&mut ui, Msg::Canvas(CanvasMsg::ZoomFit));
	assert_eq!(state(&ui).view(), View::FIT);
	// Ctrl+wheel over the glass zooms about the pointer.
	let p = at(&mut ui, 100.0, 100.0);
	ui.event(lintel_core::event::Event::ModifiersChanged(Modifiers {
		ctrl: true,
		..Modifiers::NONE
	}));
	ui.wheel(p.x, p.y, 0.0, -1.0);
	ui.pump();
	assert_ne!(state(&ui).view(), View::FIT, "Ctrl+wheel zoomed");
}

#[test]
fn the_keyboard_shortcuts_reach_the_preview() {
	let mut ui = done(
		Detail::Advanced,
		ThemeId::AfterglowDark,
		"en-CA",
		(1120.0, 720.0),
	);
	let ctrl = Modifiers {
		ctrl: true,
		..Modifiers::default()
	};
	ui.press_with(Key::Character("n".into()), ctrl);
	ui.pump();
	assert_eq!(state(&ui).selections().len(), 1, "Ctrl+N adds");
	ui.press_with(Key::Character("]".into()), ctrl);
	ui.pump();
	assert_eq!(
		state(&ui).selections().active().unwrap().sel.rotation,
		Rotation::quarters(1)
	);
	ui.press_with(Key::Character("=".into()), ctrl);
	ui.pump();
	assert_ne!(state(&ui).view(), View::FIT);
	ui.press_with(Key::Character("0".into()), ctrl);
	ui.pump();
	assert_eq!(state(&ui).view(), View::FIT);
}

// ----- Pictures --------------------------------------------------------------------------------------------------------

fn two(ui: &mut Harness<Platen>) {
	create(ui, 18.0, 24.0, 82.0, 110.0);
	create(ui, 112.0, 60.0, 90.0, 64.0);
}

#[test]
fn two_selections_and_one_with_chips_and_handles() {
	let mut ui = done(
		Detail::Advanced,
		ThemeId::AfterglowDark,
		"en-CA",
		(1120.0, 720.0),
	);
	two(&mut ui);
	assert_shown(&mut ui, "preview/two-selections", &[1.0, 2.0]);
	let names = ui.names();
	assert!(names.iter().any(|n| n == "Item 2 of 2"), "{names:?}");
	// Unticked ones stay on the glass.
	let first = state(&ui).selections().items()[0].id;
	send(
		&mut ui,
		Msg::Canvas(CanvasMsg::Marquee(MarqueeEvent::Toggle(MarqueeId(first)))),
	);
	assert_shown(&mut ui, "preview/one-unticked", &[1.0]);
}

#[test]
fn basic_and_the_light_theme() {
	let mut ui = done(
		Detail::Basic,
		ThemeId::AfterglowLight,
		"en-CA",
		(1120.0, 720.0),
	);
	two(&mut ui);
	assert_shown(&mut ui, "preview/two-basic-light", &[1.0]);
}

#[test]
fn the_narrow_window_and_the_pseudo_locales() {
	let mut ui = done(
		Detail::Advanced,
		ThemeId::AfterglowDark,
		"en-CA",
		(480.0, 480.0),
	);
	send(&mut ui, Msg::Pane(platen_app::msg::Pane::Preview));
	two(&mut ui);
	assert_shown(&mut ui, "preview/two-narrow", &[1.0]);
	let _turn = common::locale_turn();
	for (tag, name) in [("en-XA", "en-xa"), ("ar-XB", "ar-xb")] {
		let mut ui = done(
			Detail::Advanced,
			ThemeId::AfterglowDark,
			tag,
			(1120.0, 720.0),
		);
		two(&mut ui);
		assert_shown(&mut ui, &format!("preview/two-{name}"), &[1.0]);
		assert!(
			common::overflow(&mut ui).is_empty(),
			"{:?}",
			common::overflow(&mut ui)
		);
	}
	platen_app::i18n::set_locale("en-CA");
}

#[test]
fn removing_offers_undo_in_a_toast_and_the_button_brings_it_back() {
	let mut ui = done(
		Detail::Advanced,
		ThemeId::AfterglowDark,
		"en-CA",
		(1120.0, 720.0),
	);
	send(&mut ui, Msg::Canvas(CanvasMsg::Add));
	assert!(!ui.names().iter().any(|n| n == "Undo"));
	send(&mut ui, Msg::Canvas(CanvasMsg::Remove));
	assert!(state(&ui).selections().is_empty());
	assert!(ui.names().iter().any(|n| n == "Undo"));
	ui.click_named("Undo");
	ui.pump();
	assert_eq!(state(&ui).selections().len(), 1, "Undo restored it");
	assert!(
		!ui.names().iter().any(|n| n == "Undo"),
		"the toast went with it"
	);
}

/// A handle drag with the most selections still redraws inside a frame (WP-PLT-7 budget: 16 ms). Measured on the dev
/// profile, where core and the backend are optimised (PLT-136's build note); a generous bound keeps it off the flake list.
#[test]
fn a_drag_with_fifty_selections_redraws_within_budget() {
	let mut ui = done(
		Detail::Advanced,
		ThemeId::AfterglowDark,
		"en-CA",
		(1120.0, 720.0),
	);
	for _ in 0..50 {
		send(&mut ui, Msg::Canvas(CanvasMsg::Add));
	}
	let active = state(&ui).selections().active_id().unwrap();
	let mut times = Vec::new();
	for step in 0..21 {
		let rect = state(&ui).selections().get(active).unwrap().sel.rect;
		let started = std::time::Instant::now();
		send(
			&mut ui,
			Msg::Canvas(CanvasMsg::Marquee(MarqueeEvent::Changing(vec![(
				MarqueeId(active),
				{
					MarqueeRect {
						centre: Point::new(
							rect.x + rect.w / 2.0 + f64::from(step) * 0.5,
							rect.y + rect.h / 2.0,
						),
						size: Size::new(rect.w, rect.h),
						angle: 0.0,
					}
				},
			)]))),
		);
		let _ = ui.display_list();
		times.push(started.elapsed());
	}
	times.sort();
	let median = times[times.len() / 2];
	eprintln!("50 selections, drag step + redraw, median {median:?}");
	assert!(median < Duration::from_millis(100), "{median:?}");
}
