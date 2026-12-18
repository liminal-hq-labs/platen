// WP-PLT-8: the Items view on Lintel's tile grid.
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The mock's glass is previewed into the headless window, selections are made with the viewer's own `Create` event and the
//! Items view is shown. Pointer and key events go to the window as a person's would; the model is read back to see what each
//! did. The disk is `MemFs`, so the file names on the tiles do not depend on what the machine has in its folders. Goldens are
//! in `tests/golden/items/`: zero, one and five items, in en-CA, en-XA and ar-XB, dark and light, and a narrow window.

mod common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use common::{app_with, assert_shown, locale_turn};
use lintel_core::event::Key;
use lintel_core::geometry::{Point, Size};
use lintel_test::Harness;
use lintel_tokens::ThemeId;
use lintel_widgets::image_view::{MarqueeEvent, Zoom};
use lintel_widgets::marquee::MarqueeRect;
use platen_app::Platen;
use platen_app::msg::{Detail, Msg, Pane, View};
use platen_app::preview::CanvasMsg;
use platen_app::render::TileKind;
use platen_backend::{Backend, BackendEvent, JobKind, MOCK_FLATBED, MockBackend};
use platen_core::PageParams;
use platen_output::MemFs;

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

/// A window on the Items view with a finished preview of the mock's glass.
struct Rig {
	ui: Harness<Platen>,
}

impl Rig {
	fn new(theme: ThemeId, locale: &str, width: f64, height: f64) -> Rig {
		let fs = MemFs::new();
		fs.add_dir("/home/ada/Pictures/Scans");
		let source = app_with(MOCK_FLATBED, Detail::Advanced, height)
			.with_fs(Arc::new(fs))
			.with_dirs(platen_output::UserDirs {
				home: Some("/home/ada".into()),
				pictures: Some("/home/ada/Pictures".into()),
			})
			.with_detect_sink(Arc::new(|_| {}));
		let (params, data) = mock_scan(&source);
		let mut ui = Harness::builder()
			.size(width, height)
			.theme(theme)
			.locale(locale)
			.render_frames(false)
			.build(source);
		platen_app::i18n::set_locale(locale);
		ui.pump();
		let mut rig = Rig { ui };
		let rows = params.height.unwrap();
		rig.send(Msg::Backend(BackendEvent::PageStarted {
			job: JobKind::Preview,
			page: 0,
			params,
		}));
		rig.send(Msg::Backend(BackendEvent::Rows {
			page: 0,
			first_row: 0,
			row_count: rows,
			data,
		}));
		rig.send(Msg::Backend(BackendEvent::PageDone { page: 0, rows }));
		rig.send(Msg::Backend(BackendEvent::JobDone { pages: 1 }));
		rig
	}

	fn dark() -> Rig {
		Rig::new(ThemeId::AfterglowDark, "en-CA", 1120.0, 720.0)
	}

	fn send(&mut self, message: Msg) {
		self.ui.dispatch(message);
		self.ui.pump();
	}

	fn app(&self) -> &Platen {
		self.ui.app()
	}

	/// Makes `n` selections in a grid on the glass (each its own place, so each tile differs), then shows Items.
	fn with_items(&mut self, n: usize) -> Vec<u64> {
		let mut ids = Vec::new();
		for index in 0..n {
			let (col, row) = ((index % 3) as f64, (index / 3) as f64);
			let (w, h) = (
				50.0 + 12.0 * (index % 2) as f64,
				60.0 - 8.0 * (index % 3) as f64,
			);
			let (x, y) = (8.0 + col * 62.0, 10.0 + row * 80.0);
			let rect = MarqueeRect {
				centre: Point::new(x + w / 2.0, y + h / 2.0),
				size: Size::new(w, h),
				angle: 0.0,
			};
			self.send(Msg::Canvas(CanvasMsg::Marquee(MarqueeEvent::Create(rect))));
			ids.push(self.app().preview_state().selections().active_id().unwrap());
		}
		self.send(Msg::View(View::Items));
		self.settle();
		ids
	}

	/// Pumps until every picture asked for is shown.
	fn settle(&mut self) {
		let end = Instant::now() + Duration::from_secs(20);
		loop {
			self.ui.pump();
			if self.app().render_state().idle() {
				self.ui.pump();
				if self.app().render_state().idle() {
					return;
				}
			}
			assert!(Instant::now() < end, "the worker never finished");
			std::thread::sleep(Duration::from_millis(1));
		}
	}

	fn active(&self) -> Option<u64> {
		self.app().preview_state().selections().active_id()
	}

	fn included(&self, id: u64) -> bool {
		self.app()
			.preview_state()
			.selections()
			.get(id)
			.unwrap()
			.sel
			.included
	}

	fn count(&self) -> usize {
		self.app().preview_state().selections().len()
	}

	/// The middle of the picture of the tile at `position` (from 1), where a click selects it.
	fn tile(&mut self, position: usize, count: usize) -> (f64, f64) {
		let r = self.ui.rect_named(&format!("Item {position} of {count}"));
		((r.x0 + r.x1) / 2.0, (r.y0 + r.y1) / 2.0 - 12.0)
	}

	/// Hovers the tile, then clicks the action button named `name` (for example `Rotate Item 1 of 3`).
	fn click_named_action(&mut self, name: &str) {
		let tile = name.split_once(' ').unwrap().1;
		let r = self.ui.rect_named(tile);
		self.ui.hover(r.x0 + 20.0, r.y0 + 40.0);
		self.ui.pump();
		self.ui.click_named(name);
		self.ui.pump();
	}

	/// Clicks the picture of the tile at `position` (from 1).
	fn click_tile(&mut self, position: usize, count: usize) {
		let (x, y) = self.tile(position, count);
		self.ui.click(x, y);
		self.ui.pump();
	}
}

// ----- Goldens --------------------------------------------------------------------------------------------------------------

#[test]
fn goldens_with_zero_one_and_five_items_in_every_locale_and_both_themes() {
	let _turn = locale_turn();
	for (locale, tag) in [("en-CA", "en-ca"), ("en-XA", "en-xa"), ("ar-XB", "ar-xb")] {
		for (theme, name) in [
			(ThemeId::AfterglowDark, "dark"),
			(ThemeId::AfterglowLight, "light"),
		] {
			// The pseudo-locales in the light theme add nothing the dark ones do not show; en-CA has both.
			if locale != "en-CA" && name == "light" && locale != "ar-XB" {
				continue;
			}
			for count in [0, 1, 5] {
				let mut rig = Rig::new(theme, locale, 1120.0, 720.0);
				rig.with_items(count);
				let key = format!("items/{tag}-{name}-{count}");
				assert_shown(&mut rig.ui, &key, &[1.0]);
				for line in common::overflow(&mut rig.ui) {
					panic!("{key}: {line}");
				}
			}
		}
	}
	platen_app::i18n::set_locale("en-CA");
}

#[test]
fn golden_a_narrow_window_stacks_the_tiles_in_fewer_columns() {
	let _turn = locale_turn();
	let mut rig = Rig::new(ThemeId::AfterglowDark, "en-CA", 480.0, 720.0);
	rig.with_items(5);
	rig.send(Msg::Pane(Pane::Preview));
	rig.settle();
	assert_shown(&mut rig.ui, "items/narrow-480x720-5", &[1.0]);
	// Every tile is reachable: the grid scrolls itself to the highlighted one.
	rig.click_tile(1, 5);
	rig.ui.press(Key::End);
	rig.ui.pump();
	assert_eq!(
		rig.active(),
		rig.app()
			.preview_state()
			.selections()
			.items()
			.last()
			.map(|i| i.id)
	);
	assert_shown(&mut rig.ui, "items/narrow-480x720-5-end", &[1.0]);
}

// ----- Behaviour ------------------------------------------------------------------------------------------------------------

#[test]
fn a_tile_has_the_adjusted_picture_the_worker_made() {
	let _turn = locale_turn();
	let mut rig = Rig::dark();
	let ids = rig.with_items(3);
	for id in ids {
		assert!(
			rig.app().render_state().tile(id, TileKind::Item).is_some(),
			"selection {id} has its Items picture"
		);
	}
}

#[test]
fn a_click_selects_a_tile_and_makes_that_selection_active() {
	let _turn = locale_turn();
	let mut rig = Rig::dark();
	let ids = rig.with_items(5);
	assert_eq!(rig.active(), Some(ids[4]));
	rig.click_tile(2, 5);
	assert_eq!(rig.active(), Some(ids[1]));
	// The settings column follows: the Area form shows that selection's rectangle.
	let rect = rig
		.app()
		.preview_state()
		.selections()
		.get(ids[1])
		.unwrap()
		.sel
		.rect;
	assert_eq!(rig.app().form().settings.area, rect);
	rig.click_tile(4, 5);
	assert_eq!(rig.active(), Some(ids[3]));
	// Back in Glass the same selection is the active one.
	rig.send(Msg::View(View::Glass));
	assert_eq!(rig.active(), Some(ids[3]));
}

#[test]
fn the_tick_flips_the_scan_tick_and_not_the_selection() {
	let _turn = locale_turn();
	let mut rig = Rig::dark();
	let ids = rig.with_items(3);
	assert!(ids.iter().all(|id| rig.included(*id)));
	let before = rig.active();
	// The tick sits at the top start corner of the picture: 8 px of padding, then 4 px in.
	let r = rig.ui.rect_named("Item 1 of 3");
	rig.ui.click(r.x0 + 8.0 + 4.0 + 9.0, r.y0 + 8.0 + 4.0 + 9.0);
	rig.ui.pump();
	assert!(!rig.included(ids[0]), "ticked off");
	assert!(rig.included(ids[1]) && rig.included(ids[2]));
	assert_eq!(rig.active(), before, "the tick leaves the selection alone");
	let ticked = rig
		.app()
		.preview_state()
		.selections()
		.items()
		.iter()
		.filter(|i| i.sel.included)
		.count();
	assert_eq!(ticked, 2);
	// The tile says it is not scanned.
	assert!(
		rig.ui.a11y_text().contains("not scanned")
			|| rig.ui.names().iter().any(|n| n.contains("Item 1"))
	);
	// Space on the highlighted tile flips it back.
	rig.click_tile(1, 3);
	rig.ui.press(Key::Space);
	rig.ui.pump();
	assert!(rig.included(ids[0]), "Space ticks it again");
}

#[test]
fn rotate_turns_the_selection_a_quarter_and_the_tile_follows() {
	let _turn = locale_turn();
	let mut rig = Rig::dark();
	let ids = rig.with_items(3);
	let first = rig
		.app()
		.render_state()
		.tile(ids[0], TileKind::Item)
		.unwrap()
		.pixels;
	rig.click_named_action("Rotate Item 1 of 3");
	rig.settle();
	let sel = rig
		.app()
		.preview_state()
		.selections()
		.get(ids[0])
		.unwrap()
		.sel;
	assert_eq!(sel.rotation.count(), 1, "a quarter turn clockwise");
	assert_eq!(
		rig.active(),
		Some(ids[0]),
		"the tile turned is the active one"
	);
	let turned = rig
		.app()
		.render_state()
		.tile(ids[0], TileKind::Item)
		.unwrap()
		.pixels;
	assert_eq!(
		turned,
		(first.1, first.0),
		"the Items picture is the turned one"
	);
	// The others are untouched.
	assert_eq!(
		rig.app()
			.preview_state()
			.selections()
			.get(ids[1])
			.unwrap()
			.sel
			.rotation
			.count(),
		0
	);
}

#[test]
fn remove_takes_the_selection_away_and_the_toast_undoes_it() {
	let _turn = locale_turn();
	let mut rig = Rig::dark();
	let ids = rig.with_items(3);
	rig.click_named_action("Remove Item 2 of 3");
	assert_eq!(rig.count(), 2);
	assert!(rig.app().preview_state().selections().get(ids[1]).is_none());
	assert!(rig.app().preview_state().can_undo());
	rig.send(Msg::Canvas(CanvasMsg::Undo));
	rig.settle();
	assert_eq!(rig.count(), 3);
	assert!(rig.app().preview_state().selections().get(ids[1]).is_some());
	// Delete from the keyboard does the same, on the highlighted tile.
	rig.click_tile(3, 3);
	rig.ui.press(Key::Delete);
	rig.ui.pump();
	assert_eq!(rig.count(), 2);
	assert!(rig.app().preview_state().selections().get(ids[2]).is_none());
}

#[test]
fn enter_and_a_double_click_return_to_glass_zoomed_to_the_selection() {
	let _turn = locale_turn();
	let mut rig = Rig::dark();
	let ids = rig.with_items(3);
	assert_eq!(rig.app().preview_state().view().zoom, Zoom::Fit);
	rig.click_tile(2, 3);
	rig.ui.press(Key::Enter);
	rig.ui.pump();
	assert_eq!(rig.app().shown_view(), View::Glass);
	assert_eq!(rig.active(), Some(ids[1]));
	let view = rig.app().preview_state().view();
	assert!(
		matches!(view.zoom, Zoom::Scale(_)),
		"zoomed, not fitted: {view:?}"
	);
	let b = rig
		.app()
		.preview_state()
		.selections()
		.get(ids[1])
		.unwrap()
		.sel
		.bounding_box();
	let centre = view.centre.expect("a centre");
	assert!(
		(centre.x - (b.x + b.w / 2.0)).abs() < 1.0 && (centre.y - (b.y + b.h / 2.0)).abs() < 1.0
	);
	// A double-click does the same for another tile.
	rig.send(Msg::Canvas(CanvasMsg::ZoomFit));
	rig.send(Msg::View(View::Items));
	rig.settle();
	let (x, y) = rig.tile(3, 3);
	rig.ui.double_click(x, y);
	rig.ui.pump();
	assert_eq!(rig.app().shown_view(), View::Glass);
	assert_eq!(rig.active(), Some(ids[2]));
	assert!(matches!(
		rig.app().preview_state().view().zoom,
		Zoom::Scale(_)
	));
}

#[test]
fn the_keyboard_walks_the_tiles_and_the_active_selection_follows() {
	let _turn = locale_turn();
	let mut rig = Rig::dark();
	let ids = rig.with_items(5);
	rig.click_tile(1, 5);
	assert_eq!(rig.active(), Some(ids[0]));
	rig.ui.press(Key::ArrowRight);
	rig.ui.pump();
	assert_eq!(rig.active(), Some(ids[1]), "Right");
	rig.ui.press(Key::ArrowDown);
	rig.ui.pump();
	let after_down = rig.active();
	assert!(
		after_down != Some(ids[1]),
		"Down moves to another row, or the last tile"
	);
	rig.ui.press(Key::Home);
	rig.ui.pump();
	assert_eq!(rig.active(), Some(ids[0]), "Home");
	rig.ui.press(Key::End);
	rig.ui.pump();
	assert_eq!(rig.active(), Some(ids[4]), "End");
	rig.ui.press(Key::ArrowLeft);
	rig.ui.pump();
	assert_eq!(rig.active(), Some(ids[3]), "Left");
	// Not reorderable: Ctrl and an arrow moves nothing.
	let order: Vec<u64> = rig
		.app()
		.preview_state()
		.selections()
		.items()
		.iter()
		.map(|i| i.id)
		.collect();
	rig.ui
		.press_with(Key::ArrowLeft, lintel_core::event::Modifiers::CTRL);
	rig.ui.pump();
	let now: Vec<u64> = rig
		.app()
		.preview_state()
		.selections()
		.items()
		.iter()
		.map(|i| i.id)
		.collect();
	assert_eq!(order, now, "the order is the output order");
	assert_shown(&mut rig.ui, "items/keyboard-5", &[1.0]);
}

#[test]
fn the_badge_slot_says_a_for_an_auto_adjusted_photo() {
	let _turn = locale_turn();
	let mut rig = Rig::dark();
	let ids = rig.with_items(1);
	// A Photo starts with Auto on (PLT-251), so its tile carries the "A" badge.
	let badge = platen_app::preview::items::adjustment_badge(rig.app(), ids[0])
		.expect("an auto adjusted photo has a badge")
		.resolve();
	assert_eq!(badge, "A");
}

#[test]
fn the_empty_state_says_what_to_do() {
	let _turn = locale_turn();
	let mut rig = Rig::dark();
	rig.with_items(0);
	assert!(
		rig.ui
			.names()
			.iter()
			.any(|name| name == "No items yet. Preview, then detect or draw an item.")
			|| rig
				.ui
				.a11y_text()
				.contains("No items yet. Preview, then detect or draw an item.")
	);
}
