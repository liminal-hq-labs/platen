// WP-PLT-24: the Adjustments section, driven through its real controls in the headless harness.
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A preview of the mock's glass is played into the window, selections are drawn with the viewer's own `Create` event,
//! and the section is then used by pointer and keyboard: slider thumbs dragged, numbers typed, glyphs and switches
//! clicked, "Before" held. Expected pictures are made by calling `platen_imaging::adjust` here, so the app is checked
//! against the one pipeline and not against itself. The goldens are looked at by whoever regenerates them
//! (`LINTEL_UPDATE_GOLDEN=1`).

mod common;

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use common::{app_with, assert_shown};
use lintel_core::geometry::{Point, Rect, Size};
use lintel_drive::log;
use lintel_test::Harness;
use lintel_tokens::ThemeId;
use lintel_widgets::image_view::MarqueeEvent;
use lintel_widgets::marquee::MarqueeRect;
use platen_app::Platen;
use platen_app::history::HistoryMsg;
use platen_app::msg::{Detail, Kind, Msg, Pick, Section, View};
use platen_app::preview::CanvasMsg;
use platen_app::render::{AdjustField, AdjustMsg, AdjustTarget, Stage, TileData, TileKind};
use platen_backend::{Backend, BackendEvent, JobKind, MOCK_FLATBED, MockBackend};
use platen_core::{ColourMode, PageParams, Raster, resolve};
use platen_imaging::adjust::{Cancel, render_in_place};
use serde_json::json;

/// A window tall enough to show the whole Adjustments section without scrolling the column.
const TALL: f64 = 1300.0;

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
		Live::sized(render_frames, TALL)
	}

	/// [`Live::new`] in a window `height` high.
	fn sized(render_frames: bool, height: f64) -> Live {
		Live::sized_in(render_frames, height, "en-CA")
	}

	/// [`Live::sized`] built in `locale`: the layout direction is set when the window is built, so a right-to-left locale is
	/// mirrored only if it is given here (P36).
	fn sized_in(render_frames: bool, height: f64, locale: &str) -> Live {
		// Detection is WP-PLT-14's: its answer is dropped, so the selections are the ones the test makes.
		let source = app_with(MOCK_FLATBED, Detail::Advanced, height).with_detection_held(true);
		let (params, data) = mock_scan(&source);
		let mut ui = Harness::builder()
			.size(1120.0, height)
			.theme(ThemeId::AfterglowDark)
			.locale(locale)
			.render_frames(render_frames)
			.build(source);
		platen_app::i18n::set_locale(locale);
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
		let end = Instant::now() + Duration::from_secs(20);
		loop {
			self.ui.pump();
			if self.app().render_state().idle() {
				// One more pump: an answer may be on its way for a request the model made while we looked.
				self.ui.pump();
				if self.app().render_state().idle() {
					return;
				}
			}
			assert!(Instant::now() < end, "the worker never finished");
			std::thread::sleep(Duration::from_millis(1));
		}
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

// ----- Helpers for driving the real controls ---------------------------------------------------------------------------------

impl Live {
	/// Folds Scan, Area and Output to their summaries, as the section's wireframe has them.
	fn fold_the_others(&mut self) {
		for section in [Section::Scan, Section::Area, Section::Output] {
			self.send(Msg::Section(section));
		}
	}

	/// The id of the selection at `position`.
	fn id(&self, position: usize) -> u64 {
		self.app().preview_state().selections().items()[position].id
	}

	fn adjust_of(&self, position: usize) -> platen_core::SelectionAdjust {
		self.app().preview_state().selections().items()[position]
			.sel
			.adjust
	}

	/// The first node whose name starts with `prefix` (a switch is named by its text, which carries Auto's numbers).
	fn named_like(&mut self, prefix: &str) -> Rect {
		let names = self.ui.names();
		let name = names
			.iter()
			.find(|name| name.starts_with(prefix))
			.unwrap_or_else(|| panic!("no node starts with {prefix:?}: {names:?}"))
			.clone();
		self.ui.rect_named(&name)
	}

	/// Presses the track of the slider named `name` at `share` of its width and releases there: a real pointer drag of the
	/// thumb from where it sat to that place.
	fn drag_slider(&mut self, name: &str, share: f64) {
		let rect = self.ui.rect_named(name);
		let y = (rect.y0 + rect.y1) / 2.0;
		let x = rect.x0 + (rect.x1 - rect.x0) * share;
		// The label takes the start of the node: the track is the last part of it.
		let from = Point::new(rect.x0 + (rect.x1 - rect.x0) * 0.8, y);
		self.ui.drag(from, Point::new(x, y), 6);
		self.ui.pump();
	}

	/// Types into the number field named `name` and presses Enter.
	fn type_number(&mut self, name: &str, text: &str) {
		self.ui.click_named(name);
		for _ in 0..8 {
			self.ui.press(lintel_core::event::Key::Backspace);
			self.ui.press(lintel_core::event::Key::Delete);
		}
		self.ui.type_text(text);
		self.ui.press(lintel_core::event::Key::Enter);
		self.ui.pump();
	}
}

fn two_selections() -> Live {
	let mut live = Live::new(false);
	live.add(10.0, 10.0, 80.0, 60.0);
	live.add(120.0, 120.0, 60.0, 80.0);
	live.settle();
	live.fold_the_others();
	live
}

fn adjust_state(live: &Live) -> &platen_app::render::RenderState {
	live.app().render_state()
}

// ----- The scope row and the canvas are one state --------------------------------------------------------------------------

#[test]
fn the_scope_row_follows_the_canvas_selection_and_drives_it() {
	let _serial = serial();
	let mut live = two_selections();
	// The second selection was drawn last, so it is active and the row says so.
	assert_eq!(
		live.app().scope(),
		platen_app::settings::Scope::Selection(1)
	);
	assert!(
		live.ui.a11y_text().contains("Item 2"),
		"the row names the item"
	);
	// Choosing "Item 1" in the row's list makes it the canvas's active selection.
	live.ui.click_named("Editing");
	live.ui.pump();
	live.ui.click_named("Item 1");
	live.ui.pump();
	assert_eq!(
		live.app().preview_state().selections().active_id(),
		Some(live.id(0))
	);
	assert_eq!(
		live.app().scope(),
		platen_app::settings::Scope::Selection(0)
	);
	// "Default" deselects: the section edits the default and the heading chip goes hollow.
	live.ui.click_named("Editing");
	live.ui.pump();
	live.ui.click_named("Default");
	live.ui.pump();
	assert_eq!(live.app().preview_state().selections().active_id(), None);
	assert_eq!(live.app().scope(), platen_app::settings::Scope::Default);
	assert!(live.ui.a11y_text().contains("Default"));
	// Escape on the canvas does the same, and clicking a selection on the canvas brings the row back to it.
	live.send(Msg::Canvas(CanvasMsg::Escape));
	assert_eq!(live.app().scope(), platen_app::settings::Scope::Default);
	live.send(Msg::Pick(Pick::Scope, 2));
	assert_eq!(
		live.app().scope(),
		platen_app::settings::Scope::Selection(1)
	);
}

// ----- Sliders, numbers, glyphs --------------------------------------------------------------------------------------------

#[test]
fn a_real_slider_drag_changes_only_the_active_selection_and_is_one_undo() {
	let _serial = serial();
	let mut live = two_selections();
	let (first, second) = (live.id(0), live.id(1));
	let (before_first, before_second) = (live.shown(first), live.shown(second));
	let generation_first = adjust_state(&live).generation(first);
	live.drag_slider("Brightness", 0.97);
	live.settle();
	let manual = live.adjust_of(1).manual.brightness;
	assert!(
		manual.is_some_and(|b| b > 20),
		"the thumb moved right: {manual:?}"
	);
	assert_eq!(
		live.adjust_of(0).manual.brightness,
		None,
		"the other selection kept its own"
	);
	assert_ne!(live.shown(second), before_second, "its picture changed");
	assert_eq!(live.shown(second), Some(live.expected(second).checksum));
	assert_eq!(live.shown(first), before_first, "the other picture did not");
	assert_eq!(
		adjust_state(&live).generation(first),
		generation_first,
		"and was not asked for again"
	);
	// Several steps went to the model, and one Undo takes the whole drag back.
	live.send(Msg::History(HistoryMsg::Undo));
	live.settle();
	assert_eq!(
		live.adjust_of(1).manual.brightness,
		None,
		"one Undo for the whole drag"
	);
	assert_eq!(live.shown(second), before_second);
}

#[test]
fn a_typed_number_sets_the_manual_value_and_the_glyph_resets_it() {
	let _serial = serial();
	let mut live = two_selections();
	live.type_number("Contrast value", "35");
	live.settle();
	assert_eq!(live.adjust_of(1).manual.contrast, Some(35));
	assert_eq!(live.adjust_of(0).manual.contrast, None);
	// The control is marked: a dot before its label, and a glyph named for what it does.
	let names = live.ui.names();
	assert!(names.iter().any(|n| n == "\u{2022} Contrast"), "{names:?}");
	let glyph = names
		.iter()
		.find(|n| n.starts_with("Reset Contrast"))
		.expect("the reset glyph")
		.clone();
	live.ui.click_named(&glyph);
	live.settle();
	assert_eq!(
		live.adjust_of(1).manual.contrast,
		None,
		"the glyph took the manual value away"
	);
	assert!(
		!live
			.ui
			.names()
			.iter()
			.any(|n| n.starts_with("Reset Contrast"))
	);
	// Auto stayed as it was: its levels are measured, never written.
	assert!(live.adjust_of(1).auto.enabled);
	assert!(live.adjust_of(1).manual.levels.is_none());
}

#[test]
fn more_resets_the_selection_to_auto_and_only_that_selection() {
	let _serial = serial();
	let mut live = two_selections();
	live.type_number("Contrast value", "35");
	live.type_number("Brightness value", "-10");
	live.send(Msg::Pick(Pick::Scope, 1));
	live.type_number("Gamma value", "1.4");
	live.send(Msg::Pick(Pick::Scope, 2));
	assert_eq!(live.adjust_of(1).manual.brightness, Some(-10));
	// "Reset all" left the section with P6; More has the command (the button opens its list under the scope row).
	live.ui.click_named("More");
	live.ui.pump();
	live.ui.click_named("Reset to auto");
	live.ui.pump();
	live.settle();
	assert!(live.adjust_of(1).manual.is_empty());
	assert_eq!(
		live.adjust_of(0).manual.gamma,
		Some(1.4),
		"selection 1 keeps its own"
	);
}

#[test]
fn the_auto_switch_is_per_selection_and_never_writes_manual_values() {
	let _serial = serial();
	let mut live = two_selections();
	let rect = live.named_like("Auto");
	live.ui
		.click((rect.x0 + rect.x1) / 2.0 - 40.0, (rect.y0 + rect.y1) / 2.0);
	live.ui.pump();
	live.settle();
	assert!(!live.adjust_of(1).auto.enabled);
	assert!(live.adjust_of(0).auto.enabled);
	assert!(live.adjust_of(1).manual.is_empty());
	let rect = live.named_like("Auto");
	live.ui
		.click((rect.x0 + rect.x1) / 2.0 - 40.0, (rect.y0 + rect.y1) / 2.0);
	live.ui.pump();
	assert!(live.adjust_of(1).auto.enabled);
}

#[test]
fn a_change_in_the_default_scope_reaches_selections_that_have_not_set_the_control() {
	let _serial = serial();
	let mut live = two_selections();
	// Selection 1 sets its own contrast; selection 2 sets nothing.
	live.set(0, AdjustField::Contrast, 20.0);
	live.send(Msg::Pick(Pick::Scope, 0));
	assert_eq!(live.app().scope(), platen_app::settings::Scope::Default);
	let (first, second) = (live.id(0), live.id(1));
	let (c1, c2) = (live.shown(first), live.shown(second));
	live.type_number("Brightness value", "30");
	live.type_number("Contrast value", "-30");
	live.settle();
	assert_eq!(
		live.app().form().settings.adjust_defaults.values.brightness,
		30
	);
	assert_eq!(
		live.adjust_of(0).manual.brightness,
		None,
		"defaults never become manual values"
	);
	assert_ne!(
		live.shown(second),
		c2,
		"the selection without a manual value follows"
	);
	assert_ne!(live.shown(first), c1, "brightness reached the first too");
	// The first one's own contrast is still 20; the default contrast reached only the second.
	let effective = |p: usize| {
		live.adjust_of(p)
			.effective(&live.app().form().settings.adjust_defaults)
	};
	assert_eq!(effective(0).contrast, 20);
	assert_eq!(effective(1).contrast, -30);
	assert_eq!(live.shown(second), Some(live.expected(second).checksum));
	// No dots in the Default scope.
	assert!(!live.ui.names().iter().any(|n| n.starts_with('\u{2022}')));
	// And it undoes.
	live.send(Msg::History(HistoryMsg::Undo));
	assert_eq!(
		live.app().form().settings.adjust_defaults.values.contrast,
		0
	);
}

// ----- Before --------------------------------------------------------------------------------------------------------------

#[test]
fn before_shows_the_unadjusted_selection_while_held_and_releases() {
	let _serial = serial();
	let mut live = two_selections();
	live.set(1, AdjustField::Brightness, 40.0);
	live.settle();
	let overlays = |live: &Live| platen_app::preview::adjusted::overlays(live.app()).len();
	assert_eq!(overlays(&live), 2);
	let rect = live
		.ui
		.rect_named("Hold to compare with the unadjusted picture");
	let (x, y) = ((rect.x0 + rect.x1) / 2.0, (rect.y0 + rect.y1) / 2.0);
	live.ui.press_pointer(x, y);
	live.ui.pump();
	assert!(live.app().render_state().before_held());
	assert_eq!(
		overlays(&live),
		1,
		"the active selection draws no tile; the other keeps its own"
	);
	assert!(live.app().preview_state().selections().active().is_some());
	let chip = live
		.app()
		.marquees()
		.into_iter()
		.find(|m| m.id.0 == live.id(1))
		.unwrap()
		.chip
		.unwrap()
		.resolve();
	assert!(chip.contains("Before"), "{chip}");
	live.ui.release_pointer(x, y);
	live.ui.pump();
	assert!(!live.app().render_state().before_held());
	assert_eq!(overlays(&live), 2);
	// A held key does the same, and losing the window's focus lets go (Lintel's held input).
	live.ui
		.press(lintel_core::event::Key::Character("\\".into()));
	live.ui.pump();
	live.ui.window_focus(false);
	live.ui.pump();
	assert!(!live.app().render_state().before_held());
}

// ----- Badges, kinds, Basic ------------------------------------------------------------------------------------------------

#[test]
fn badges_say_a_a_plus_m_or_nothing_on_chips_and_tiles() {
	let _serial = serial();
	let mut live = Live::new(false);
	for i in 0..4 {
		live.add(10.0 + 40.0 * f64::from(i), 10.0, 30.0, 30.0);
	}
	live.settle();
	live.set(1, AdjustField::Contrast, 10.0);
	live.send(Msg::Adjust(AdjustMsg::Auto {
		target: AdjustTarget::Position(2),
		on: false,
	}));
	live.set(2, AdjustField::Gamma, 1.3);
	live.send(Msg::Adjust(AdjustMsg::Auto {
		target: AdjustTarget::Position(3),
		on: false,
	}));
	let chips: Vec<String> = live
		.app()
		.marquees()
		.into_iter()
		.map(|m| m.chip.unwrap().resolve())
		.collect();
	assert_eq!(chips, ["1 A", "2 A+", "3 M", "4"]);
	let described = live.app().marquees()[1]
		.description
		.clone()
		.unwrap()
		.resolve();
	assert!(
		described.contains("auto adjusted, 1 changed by hand"),
		"{described}"
	);
	live.send(Msg::View(View::Items));
	live.settle();
	// The Items view shows the badge in the tile's own badge slot (WP-PLT-8), not as text under the picture.
	let second = live.app().preview_state().selections().items()[1].id;
	let badge = platen_app::preview::items::adjustment_badge(live.app(), second)
		.expect("an adjusted item has a badge")
		.resolve();
	assert_eq!(badge, "A+");
}

#[test]
fn enhance_text_is_offered_for_documents_only_and_basic_is_the_short_list() {
	let _serial = serial();
	let mut live = two_selections();
	let has = |live: &mut Live, name: &str| live.ui.names().iter().any(|n| n == name);
	assert!(
		!has(&mut live, "Enhance text"),
		"a colour photograph is not offered it"
	);
	assert!(has(&mut live, "Remove background") && has(&mut live, "Fix backlighting"));
	live.send(Msg::Kind(Kind::Document));
	assert!(has(&mut live, "Enhance text"));
	assert!(
		!live.app().form().settings.adjust_defaults.auto,
		"a document starts with Auto off"
	);
	live.send(Msg::Kind(Kind::Photo));
	// Basic: scope, Auto, brightness, contrast and the corrections for the kind; no levels strip, saturation or gamma.
	live.send(Msg::Detail(Detail::Basic));
	for gone in ["Levels", "Saturation", "Gamma", "Remove background"] {
		assert!(!has(&mut live, gone), "{gone} is Advanced");
	}
	for kept in [
		"Brightness",
		"Contrast",
		"Sharpen",
		"Remove dust",
		"Fix backlighting",
		"Restore faded colour",
	] {
		assert!(has(&mut live, kept), "{kept} is in Basic");
	}
	live.send(Msg::Detail(Detail::Advanced));
	assert!(has(&mut live, "Levels") && has(&mut live, "Gamma"));
}

#[test]
fn remove_background_and_enhance_text_are_mutually_exclusive() {
	let _serial = serial();
	let mut live = two_selections();
	live.send(Msg::Kind(Kind::Document));
	live.send(Msg::Pick(Pick::Background, 1));
	assert_eq!(
		live.adjust_of(1).manual.background,
		Some(platen_core::Emphasis::Standard)
	);
	live.send(Msg::Pick(Pick::Text, 2));
	assert_eq!(
		live.adjust_of(1).manual.text,
		Some(platen_core::Emphasis::Strong)
	);
	assert_eq!(
		live.adjust_of(1).manual.background,
		Some(platen_core::Emphasis::Off)
	);
}

// ----- The commands and their Undo -----------------------------------------------------------------------------------------

#[test]
fn each_command_changes_what_it_says_and_undoes() {
	let _serial = serial();
	let mut live = two_selections();
	live.set(1, AdjustField::Contrast, 25.0);
	live.send(Msg::Adjust(AdjustMsg::Auto {
		target: AdjustTarget::Position(0),
		on: false,
	}));
	let first = live.adjust_of(0);
	let second = live.adjust_of(1);
	// Copy to all selections, then Undo.
	live.send(Msg::Adjust(AdjustMsg::CopyToAll));
	assert_eq!(live.adjust_of(0).manual, second.manual);
	assert!(live.adjust_of(0).auto.enabled);
	assert!(live.app().toast_count() > 0, "a toast with its Undo");
	live.send(Msg::History(HistoryMsg::Undo));
	assert_eq!(live.adjust_of(0), first);
	// Copy and Paste.
	live.send(Msg::Adjust(AdjustMsg::Copy));
	live.send(Msg::Pick(Pick::Scope, 1));
	live.send(Msg::Adjust(AdjustMsg::Paste));
	assert_eq!(live.adjust_of(0).manual.contrast, Some(25));
	live.send(Msg::History(HistoryMsg::Undo));
	assert_eq!(live.adjust_of(0).manual.contrast, None);
	// Keep these values: Auto off, and its levels kept as manual numbers.
	live.send(Msg::Pick(Pick::Scope, 2));
	live.settle();
	live.send(Msg::Adjust(AdjustMsg::KeepValues(AdjustTarget::Active)));
	let kept = live.adjust_of(1);
	assert!(!kept.auto.enabled);
	let levels = kept.manual.levels.flatten().expect("levels kept");
	assert!(levels.black > 0 || levels.white < 255, "{levels:?}");
	live.send(Msg::History(HistoryMsg::Undo));
	assert!(live.adjust_of(1).auto.enabled && live.adjust_of(1).manual.levels.is_none());
	// Reset to auto: manual values go, Auto is on. Reset to default follows the default's Auto.
	live.send(Msg::Adjust(AdjustMsg::Auto {
		target: AdjustTarget::Active,
		on: false,
	}));
	live.send(Msg::Adjust(AdjustMsg::ResetToAuto(AdjustTarget::Active)));
	assert!(live.adjust_of(1).auto.enabled && live.adjust_of(1).manual.is_empty());
	live.send(Msg::History(HistoryMsg::Undo));
	assert!(!live.adjust_of(1).auto.enabled && live.adjust_of(1).manual.contrast == Some(25));
	live.send(Msg::Adjust(AdjustMsg::ResetToDefault(AdjustTarget::Active)));
	assert!(live.adjust_of(1).auto.enabled && live.adjust_of(1).manual.is_empty());
	// Apply to all (Default scope) drops every selection's manual values.
	live.set(0, AdjustField::Gamma, 1.5);
	live.set(1, AdjustField::Gamma, 1.5);
	live.send(Msg::Pick(Pick::Scope, 0));
	live.send(Msg::Adjust(AdjustMsg::ApplyToAll));
	assert!(live.adjust_of(0).manual.is_empty() && live.adjust_of(1).manual.is_empty());
	live.send(Msg::History(HistoryMsg::Undo));
	assert_eq!(live.adjust_of(0).manual.gamma, Some(1.5));
}

#[test]
fn the_keys_reach_the_commands() {
	use lintel_core::event::{Key, Modifiers};
	let _serial = serial();
	let mut live = two_selections();
	let ctrl = Modifiers::CTRL;
	live.ui.press_with(Key::Character("u".into()), ctrl);
	live.ui.pump();
	assert!(!live.adjust_of(1).auto.enabled, "Ctrl+U switches Auto");
	live.ui.press_with(
		Key::Character("u".into()),
		Modifiers {
			shift: true,
			..ctrl
		},
	);
	live.ui.pump();
	assert!(
		live.adjust_of(1).auto.enabled,
		"Ctrl+Shift+U resets to auto"
	);
	live.set(1, AdjustField::Contrast, 9.0);
	live.ui
		.press_with(Key::Character("c".into()), Modifiers { alt: true, ..ctrl });
	live.ui.press_with(
		Key::Character("l".into()),
		Modifiers {
			shift: true,
			..ctrl
		},
	);
	live.ui.pump();
	assert_eq!(
		live.adjust_of(0).manual.contrast,
		Some(9),
		"Ctrl+Shift+L copies to all"
	);
	live.send(Msg::Section(Section::Adjustments));
	assert!(!live.app().is_open(Section::Adjustments));
	live.ui.press_with(Key::Character("j".into()), ctrl);
	live.ui.pump();
	assert!(
		live.app().is_open(Section::Adjustments),
		"Ctrl+J opens the section"
	);
}

// ----- The levels strip ----------------------------------------------------------------------------------------------------

#[test]
fn the_levels_strip_counts_the_selections_pixels_and_its_markers_pin_values() {
	let _serial = serial();
	let mut live = two_selections();
	for _ in 0..200 {
		live.ui.pump();
		if adjust_state(&live).histogram(Some(live.id(1))).is_some() {
			break;
		}
		std::thread::sleep(Duration::from_millis(5));
	}
	let id = live.id(1);
	let h = adjust_state(&live)
		.histogram(Some(id))
		.expect("counts for the active selection")
		.clone();
	let pixels: u64 = h.before[0].iter().map(|c| u64::from(*c)).sum();
	assert!(pixels > 1000, "{pixels}");
	assert!(h.after.is_some());
	// Typing a black point pins the three levels at what was shown, with the one changed.
	let before = platen_app::settings::adjust::levels_shown(
		&live.adjust_of(1),
		&live.app().form().settings.adjust_defaults,
		live.app().measured_for(id).as_ref(),
	)
	.0;
	live.type_number("Black point value", "50");
	let pinned = live.adjust_of(1).manual.levels.flatten().expect("pinned");
	assert_eq!((pinned.black, pinned.white), (50, before.white));
	assert!((pinned.mid - before.mid).abs() < 0.011);
	// The strip is a group holding three sliders for assistive technology.
	let text = live.ui.a11y_text();
	for name in [
		"\"Black point\"",
		"\"Midtone\"",
		"\"White point\"",
		"\"Levels\"",
	] {
		assert!(text.contains(name), "{name} missing from {text}");
	}
	assert_eq!(live.ui.a11y_text().matches("Slider").count() >= 3, true);
	// In the Default scope there are no markers and so no pinned values.
	live.send(Msg::Pick(Pick::Scope, 0));
	assert!(!live.ui.names().iter().any(|n| n == "Black point value"));
}

// ----- Goldens -------------------------------------------------------------------------------------------------------------

fn shot(live: &mut Live, name: &str) {
	assert_shown(&mut live.ui, name, &[1.0]);
}

fn staged(theme: ThemeId, locale: &str) -> Live {
	staged_at(theme, locale, TALL)
}

fn staged_at(theme: ThemeId, locale: &str, height: f64) -> Live {
	let mut live = Live::sized_in(false, height, locale);
	live.ui.set_theme(theme);
	live.add(10.0, 10.0, 80.0, 60.0);
	live.add(120.0, 120.0, 60.0, 80.0);
	live.settle();
	live.set(1, AdjustField::Contrast, 12.0);
	live.fold_the_others();
	for _ in 0..100 {
		live.ui.pump();
		if adjust_state(&live).histogram(Some(live.id(1))).is_some() {
			break;
		}
		std::thread::sleep(Duration::from_millis(5));
	}
	live.settle();
	live
}

#[test]
fn goldens_of_the_section_in_advanced_a_selection_with_one_change() {
	let _serial = serial();
	let _locale = common::locale_turn();
	for (theme, name) in [
		(ThemeId::AfterglowDark, "dark"),
		(ThemeId::AfterglowLight, "light"),
	] {
		let mut live = staged(theme, "en-CA");
		shot(&mut live, &format!("adjust/advanced-selection-{name}"));
	}
}

#[test]
fn goldens_of_the_section_in_the_default_scope() {
	let _serial = serial();
	let _locale = common::locale_turn();
	for (theme, name) in [
		(ThemeId::AfterglowDark, "dark"),
		(ThemeId::AfterglowLight, "light"),
	] {
		let mut live = staged(theme, "en-CA");
		live.send(Msg::Pick(Pick::Scope, 0));
		live.settle();
		shot(&mut live, &format!("adjust/advanced-default-{name}"));
	}
}

#[test]
fn goldens_of_the_section_in_basic() {
	let _serial = serial();
	let _locale = common::locale_turn();
	for (theme, name) in [
		(ThemeId::AfterglowDark, "dark"),
		(ThemeId::AfterglowLight, "light"),
	] {
		let mut live = staged(theme, "en-CA");
		live.send(Msg::Detail(Detail::Basic));
		live.settle();
		shot(&mut live, &format!("adjust/basic-selection-{name}"));
	}
}

#[test]
fn goldens_of_the_section_in_the_pseudo_locales() {
	let _serial = serial();
	let _locale = common::locale_turn();
	for (locale, name) in [("en-XA", "en-xa"), ("ar-XB", "ar-xb")] {
		let mut live = staged(ThemeId::AfterglowDark, locale);
		shot(&mut live, &format!("adjust/advanced-selection-{name}"));
	}
	platen_app::i18n::set_locale("en-CA");
}

#[test]
fn golden_of_the_items_view_with_badges() {
	let _serial = serial();
	let _locale = common::locale_turn();
	let mut live = staged(ThemeId::AfterglowDark, "en-CA");
	live.send(Msg::View(View::Items));
	live.settle();
	shot(&mut live, "adjust/items-badges");
}

#[test]
fn golden_of_before_held() {
	let _serial = serial();
	let _locale = common::locale_turn();
	let mut live = staged(ThemeId::AfterglowDark, "en-CA");
	live.set(1, AdjustField::Brightness, 45.0);
	live.settle();
	live.send(Msg::Adjust(AdjustMsg::Before(true)));
	live.settle();
	shot(&mut live, "adjust/before-held");
	live.send(Msg::Adjust(AdjustMsg::Before(false)));
}

// ----- The settings column's layout (WP-PLT-30) ------------------------------------------------------------------------------

/// The window heights of the layout goldens: the default height, where the tone controls must fit, and a tall window.
const HEIGHTS: [(f64, &str); 2] = [(720.0, "1120x720"), (1300.0, "1120x1300")];

/// The Corrections fold set to `open` (it starts open from 800 px high, folded under).
fn corrections(live: &mut Live, open: bool) {
	if live.app().corrections_open() != open {
		live.send(Msg::Corrections);
	}
	live.settle();
}

#[test]
fn the_tone_controls_fit_in_the_default_window_without_scrolling() {
	let _serial = serial();
	let _locale = common::locale_turn();
	let mut live = staged_at(ThemeId::AfterglowDark, "en-CA", 720.0);
	assert!(
		!live.app().corrections_open(),
		"Corrections starts folded under 800 px"
	);
	let column = live.ui.rect_named("Settings");
	let heading = live.ui.rect_named("Adjustments");
	let gamma = live.ui.rect_named("Gamma");
	let corrections_heading = live.ui.rect_named("Corrections");
	println!(
		"column {:.0}..{:.0}, Adjustments heading {:.0}, Gamma slider bottom {:.0}, Corrections heading {:.0}..{:.0}",
		column.y0, column.y1, heading.y0, gamma.y1, corrections_heading.y0, corrections_heading.y1
	);
	assert!(
		heading.y0 >= column.y0,
		"the heading is under the column's top"
	);
	assert!(
		gamma.y1 <= column.y1,
		"the last slider ends at {} inside the column's visible bottom {}",
		gamma.y1,
		column.y1
	);
	assert!(
		corrections_heading.y1 <= column.y1,
		"the Corrections heading is one click away, in view"
	);
}

#[test]
fn the_corrections_fold_opens_by_height_and_by_click() {
	let _serial = serial();
	let _locale = common::locale_turn();
	let mut tall = staged_at(ThemeId::AfterglowDark, "en-CA", 1300.0);
	assert!(tall.app().corrections_open());
	assert!(tall.ui.names().iter().any(|name| name == "Sharpen"));
	tall.ui.click_named("Corrections");
	tall.ui.pump();
	assert!(!tall.app().corrections_open());
	assert!(!tall.ui.names().iter().any(|name| name == "Sharpen"));
	let mut short = staged_at(ThemeId::AfterglowDark, "en-CA", 720.0);
	assert!(!short.app().corrections_open());
	short.ui.click_named("Corrections");
	short.ui.pump();
	assert!(short.app().corrections_open());
	assert!(short.ui.names().iter().any(|name| name == "Sharpen"));
}

#[test]
fn the_sections_line_up_with_the_header_and_the_corrections_share_two_equal_columns() {
	let _serial = serial();
	let _locale = common::locale_turn();
	let mut live = staged_at(ThemeId::AfterglowDark, "en-CA", 1300.0);
	let scanner = live.ui.rect_named("Scanner");
	let scope = live.ui.rect_named("Editing");
	assert!(
		(scope.x0 - scanner.x0).abs() < 1.5 + 22.0,
		"section controls start at the header's edge (scope {} scanner {})",
		scope.x0,
		scanner.x0
	);
	let sharpen = live.ui.rect_named("Sharpen");
	let pattern = live.ui.rect_named("Reduce print pattern");
	assert!(
		(sharpen.width() - pattern.width()).abs() < 1.0,
		"the two columns are equal: {} and {}",
		sharpen.width(),
		pattern.width()
	);
	let dust = live.ui.rect_named("Remove dust");
	assert!(
		(dust.x0 - sharpen.x0).abs() < 1.0,
		"rows share the first column's edge"
	);
}

#[test]
fn goldens_of_the_column_layout() {
	let _serial = serial();
	let _locale = common::locale_turn();
	for (theme, name) in [
		(ThemeId::AfterglowDark, "dark"),
		(ThemeId::AfterglowLight, "light"),
	] {
		for (height, size) in HEIGHTS {
			for detail in [Detail::Advanced, Detail::Basic] {
				for open in [true, false] {
					let mut live = staged_at(theme, "en-CA", height);
					live.send(Msg::Detail(detail));
					corrections(&mut live, open);
					let detail = if detail == Detail::Basic {
						"basic"
					} else {
						"advanced"
					};
					let fold = if open { "open" } else { "folded" };
					shot(
						&mut live,
						&format!("column/layout-{size}-{detail}-{name}-corrections-{fold}"),
					);
				}
			}
		}
	}
}

#[test]
fn goldens_of_the_column_layout_in_the_pseudo_locales() {
	let _serial = serial();
	let _locale = common::locale_turn();
	for (locale, name) in [("en-XA", "en-xa"), ("ar-XB", "ar-xb")] {
		for (height, size) in HEIGHTS {
			for open in [true, false] {
				let mut live = staged_at(ThemeId::AfterglowDark, locale, height);
				corrections(&mut live, open);
				let fold = if open { "open" } else { "folded" };
				shot(
					&mut live,
					&format!("column/layout-{size}-advanced-{name}-corrections-{fold}"),
				);
			}
		}
	}
	platen_app::i18n::set_locale("en-CA");
}

// ----- Budgets (WP-PLT-24) ---------------------------------------------------------------------------------------------------
//
// The numbers print with `cargo test --release --test adjust budget -- --nocapture`; the limits are asserted in release
// builds only, because a debug build is several times slower than the budgets assume.

fn percentile(sorted: &[f64], p: f64) -> f64 {
	sorted[((sorted.len() as f64 - 1.0) * p).round() as usize]
}

fn summary(label: &str, mut values: Vec<f64>) -> (f64, f64, f64) {
	values.sort_by(f64::total_cmp);
	let (p50, p95, max) = (
		percentile(&values, 0.5),
		percentile(&values, 0.95),
		*values.last().unwrap(),
	);
	eprintln!(
		"{label}: {} samples, median {p50:.2} ms, 95th percentile {p95:.2} ms, max {max:.2} ms",
		values.len()
	);
	(p50, p95, max)
}

/// Waits until `until` the way a window does: worker messages run and frames are painted and recorded.
fn wait_pumping(
	live: &mut Live,
	frames: &mut Vec<log::FrameRecord>,
	last: &mut u64,
	until: Instant,
) {
	loop {
		let left = until.saturating_duration_since(Instant::now());
		if left.is_zero() {
			return;
		}
		let _ = live.ui.drive(json!({
			"method": "wait_for",
			"params": {"condition": {"stamp_at_least": u64::MAX}, "timeout_ms": left.as_millis().max(1) as u64},
		}));
		for frame in log::frames_since(*last) {
			*last = (*last).max(frame.frame);
			frames.push(frame);
		}
	}
}

#[test]
fn budget_a_slider_drag_to_adjusted_pixels_through_real_pointer_events() {
	let _serial = serial();
	let mut live = Live::new(true);
	live.add(10.0, 10.0, 100.0, 150.0);
	live.fold_the_others();
	live.settle();
	let id = live.id(0);
	let rect = live.ui.rect_named("Brightness");
	let y = (rect.y0 + rect.y1) / 2.0;
	let track = |share: f64| rect.x0 + (rect.x1 - rect.x0) * share;
	log::frame_summary(true);
	let (mut frames, mut last) = (Vec::new(), 0u64);
	live.ui.press_pointer(track(0.5), y);
	live.ui.pump();
	const STEPS: u32 = 200;
	let tick = Duration::from_micros(16_667);
	let start = Instant::now();
	let mut sent = Vec::new();
	let mut redraws = Vec::new();
	for step in 0..STEPS {
		wait_pumping(&mut live, &mut frames, &mut last, start + tick * step);
		let share = 0.2 + 0.7 * f64::from(step % 50) / 50.0;
		let t0 = log::now_us();
		live.ui.hover(track(share), y);
		redraws.push((log::now_us() - t0) as f64 / 1000.0);
		sent.push((t0, live.app().render_state().generation(id)));
	}
	live.ui.release_pointer(track(0.5), y);
	live.ui.pump();
	wait_pumping(
		&mut live,
		&mut frames,
		&mut last,
		Instant::now() + Duration::from_millis(300),
	);
	live.settle();
	wait_pumping(
		&mut live,
		&mut frames,
		&mut last,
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
			.expect("a picture was shown");
		let frame = frames
			.iter()
			.find(|f| f.stamp >= first.stamp)
			.expect("a frame carries the stamp");
		latencies.push(frame.t_us.saturating_sub(*t0) as f64 / 1000.0);
	}
	let (started, finished, cancelled, _) = live.app().render_state().counters();
	eprintln!(
		"renders: {started} started, {finished} finished, {cancelled} cancelled for {STEPS} steps"
	);
	assert!(
		live.adjust_of(0).manual.brightness.is_some(),
		"the drag set a value"
	);
	assert!(started >= 50, "the drag asked for pictures: {started}");
	let (p50, p95, _) = summary("slider drag, pointer event to frame", latencies);
	// The column's own redraw: view, layout and paint of a frame, which is what a slider step costs the UI thread.
	let column: Vec<f64> = frames
		.iter()
		.map(|f| (f.view_us + f.layout_us + f.paint_us) as f64 / 1000.0)
		.collect();
	let (_, column_p95, _) = summary("column redraw (view, layout, paint) per frame", column);
	let paint: Vec<f64> = frames.iter().map(|f| f.paint_us as f64 / 1000.0).collect();
	let (_, paint_p95, _) = summary(
		"whole-window paint per frame (an upper bound for the levels strip)",
		paint,
	);
	let (_, step_p95, _) = summary(
		"a slider step on the UI thread (event, update, view, layout)",
		redraws,
	);
	if !cfg!(debug_assertions) {
		assert!(p50 <= 33.0, "median {p50:.1} ms is over 33 ms");
		assert!(p95 <= 50.0, "95th percentile {p95:.1} ms is over 50 ms");
		assert!(
			column_p95.max(step_p95) <= 8.0,
			"column redraw {column_p95:.2} ms is over 8 ms"
		);
		assert!(paint_p95 <= 4.0, "paint {paint_p95:.2} ms is over 4 ms");
	}
}
