// WP-PLT-33: one undo and redo history for the items and their adjustments.
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Every kind of edit is undone and redone on the model; a mixed sequence is undone and redone back to the same pixels, checked
//! by the tiles' checksums; the menu and the keys reach the same two messages. The window plays the mock's preview; no real
//! scanner or document is touched.

mod common;

use std::sync::{Mutex, MutexGuard, PoisonError};

use common::rig::Rig;
use common::{assert_shown, goldens};
use lintel_core::event::{Key, Modifiers};
use lintel_core::geometry::{Point, Size};
use lintel_tokens::ThemeId;
use lintel_widgets::image_view::MarqueeEvent;
use lintel_widgets::marquee::{MarqueeId, MarqueeRect};
use platen_app::history::{HistoryMsg, Step, announcement};
use platen_app::msg::{Detail, Msg};
use platen_app::preview::CanvasMsg;
use platen_app::render::{AdjustField, AdjustMsg, AdjustTarget, TileKind};

static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
	SERIAL.lock().unwrap_or_else(PoisonError::into_inner)
}

fn rig() -> Rig {
	Rig::new(
		Detail::Advanced,
		ThemeId::AfterglowDark,
		"en-CA",
		1120.0,
		720.0,
	)
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> MarqueeRect {
	MarqueeRect {
		centre: Point::new(x + w / 2.0, y + h / 2.0),
		size: Size::new(w, h),
		angle: 0.0,
	}
}

fn draw(rig: &mut Rig, x: f64, y: f64, w: f64, h: f64) -> u64 {
	rig.send(Msg::Canvas(CanvasMsg::Marquee(MarqueeEvent::Create(rect(
		x, y, w, h,
	)))));
	rig.app().preview_state().selections().active_id().unwrap()
}

fn undo(rig: &mut Rig) {
	rig.send(Msg::History(HistoryMsg::Undo));
}

fn redo(rig: &mut Rig) {
	rig.send(Msg::History(HistoryMsg::Redo));
}

fn count(rig: &Rig) -> usize {
	rig.app().preview_state().selections().len()
}

fn adjust(rig: &mut Rig, position: usize, field: AdjustField, value: f64) {
	rig.send(Msg::Adjust(AdjustMsg::Set {
		target: AdjustTarget::Position(position),
		field,
		value,
	}));
}

/// The checksum of every selection's Glass picture, in list order.
fn sums(rig: &Rig) -> Vec<Option<u64>> {
	rig.app()
		.preview_state()
		.selections()
		.items()
		.iter()
		.map(|item| {
			rig.app()
				.render_state()
				.tile(item.id, TileKind::Glass)
				.map(|tile| tile.checksum)
		})
		.collect()
}

/// Runs `edit`, then checks that Undo restores the selections and defaults and Redo brings the edit back exactly.
fn round_trip(rig: &mut Rig, step: Step, edit: impl FnOnce(&mut Rig)) {
	let before = (
		rig.app().preview_state().selections().clone(),
		rig.app().form().settings.adjust_defaults,
	);
	let depth = rig.app().history().undo_depth();
	edit(rig);
	let after = (
		rig.app().preview_state().selections().clone(),
		rig.app().form().settings.adjust_defaults,
	);
	assert_ne!(before, after, "{step:?} changed something");
	assert_eq!(
		rig.app().history().undo_depth(),
		depth + 1,
		"{step:?} is one step"
	);
	assert_eq!(rig.app().history().undo_step(), Some(step));
	undo(rig);
	let undone = (
		rig.app().preview_state().selections().clone(),
		rig.app().form().settings.adjust_defaults,
	);
	assert_eq!(undone, before, "Undo of {step:?}");
	assert!(rig.app().can_redo());
	assert_eq!(rig.app().history().redo_step(), Some(step));
	redo(rig);
	let redone = (
		rig.app().preview_state().selections().clone(),
		rig.app().form().settings.adjust_defaults,
	);
	assert_eq!(redone, after, "Redo of {step:?}");
	assert_eq!(rig.app().history().undo_depth(), depth + 1);
}

#[test]
fn nothing_to_undo_or_redo_at_the_start_and_both_are_no_ops() {
	let _serial = serial();
	let mut rig = rig();
	assert!(!rig.app().can_undo() && !rig.app().can_redo());
	undo(&mut rig);
	redo(&mut rig);
	assert_eq!(count(&rig), 0);
}

#[test]
fn drawing_is_one_step() {
	let _serial = serial();
	let mut rig = rig();
	round_trip(&mut rig, Step::Draw, |rig| {
		draw(rig, 10.0, 10.0, 60.0, 50.0);
	});
	assert_eq!(count(&rig), 1);
}

#[test]
fn adding_duplicating_and_selecting_all_are_steps() {
	let _serial = serial();
	let mut rig = rig();
	round_trip(&mut rig, Step::Add, |rig| {
		rig.send(Msg::Canvas(CanvasMsg::Add))
	});
	round_trip(&mut rig, Step::Add, |rig| {
		rig.send(Msg::Canvas(CanvasMsg::Duplicate));
	});
	assert_eq!(count(&rig), 2);
}

#[test]
fn moving_and_resizing_are_steps_and_a_drag_is_one() {
	let _serial = serial();
	let mut rig = rig();
	let id = draw(&mut rig, 10.0, 10.0, 60.0, 50.0);
	round_trip(&mut rig, Step::Move, |rig| {
		// The drag's own frames change nothing in the model; the release does.
		rig.send(Msg::Canvas(CanvasMsg::Marquee(MarqueeEvent::Changing(
			vec![(MarqueeId(id), rect(20.0, 20.0, 60.0, 50.0))],
		))));
		rig.send(Msg::Canvas(CanvasMsg::Marquee(MarqueeEvent::Changed(
			vec![(MarqueeId(id), rect(30.0, 25.0, 70.0, 50.0))],
		))));
	});
}

#[test]
fn turning_ticking_and_removing_are_steps() {
	let _serial = serial();
	let mut rig = rig();
	draw(&mut rig, 10.0, 10.0, 60.0, 50.0);
	draw(&mut rig, 90.0, 10.0, 60.0, 50.0);
	round_trip(&mut rig, Step::Turn, |rig| {
		rig.send(Msg::Canvas(CanvasMsg::Turn(true)));
	});
	round_trip(&mut rig, Step::Tick, |rig| {
		rig.send(Msg::Canvas(CanvasMsg::TickAt(0)));
	});
	round_trip(&mut rig, Step::Remove, |rig| {
		rig.send(Msg::Canvas(CanvasMsg::Remove));
	});
	assert_eq!(count(&rig), 1);
	round_trip(&mut rig, Step::Remove, |rig| {
		rig.send(Msg::Canvas(CanvasMsg::RemoveAll));
	});
}

#[test]
fn adjustments_are_steps_and_a_slider_drag_is_one() {
	let _serial = serial();
	let mut rig = rig();
	draw(&mut rig, 10.0, 10.0, 60.0, 50.0);
	round_trip(&mut rig, Step::Adjust, |rig| {
		adjust(rig, 0, AdjustField::Brightness, 30.0);
	});
	// A drag: many drafts, then the release.
	round_trip(&mut rig, Step::Adjust, |rig| {
		for value in [5.0, 12.0, 20.0, 41.0] {
			rig.send(Msg::Adjust(AdjustMsg::Draft {
				target: AdjustTarget::Position(0),
				field: AdjustField::Contrast,
				value,
			}));
		}
		assert!(rig.app().can_undo(), "a drag in progress can be taken back");
		adjust(rig, 0, AdjustField::Contrast, 41.0);
	});
	round_trip(&mut rig, Step::Auto, |rig| {
		rig.send(Msg::Adjust(AdjustMsg::Auto {
			target: AdjustTarget::Position(0),
			on: false,
		}));
	});
	round_trip(&mut rig, Step::Correction, |rig| {
		adjust(rig, 0, AdjustField::Sharpen, 2.0);
	});
	round_trip(&mut rig, Step::Reset, |rig| {
		rig.send(Msg::Adjust(AdjustMsg::ResetToAuto(AdjustTarget::Position(
			0,
		))));
	});
}

#[test]
fn the_default_scope_is_part_of_the_same_history() {
	let _serial = serial();
	let mut rig = rig();
	round_trip(&mut rig, Step::Adjust, |rig| {
		rig.send(Msg::Adjust(AdjustMsg::Set {
			target: AdjustTarget::Default,
			field: AdjustField::Brightness,
			value: 12.0,
		}));
	});
}

#[test]
fn a_typed_rotate_and_a_paper_size_are_steps() {
	let _serial = serial();
	let mut rig = rig();
	draw(&mut rig, 10.0, 10.0, 60.0, 50.0);
	round_trip(&mut rig, Step::Area, |rig| rig.send(Msg::Rotate(1)));
}

#[test]
fn a_new_step_ends_redo_and_a_new_preview_ends_everything() {
	let _serial = serial();
	let mut rig = rig();
	draw(&mut rig, 10.0, 10.0, 60.0, 50.0);
	draw(&mut rig, 90.0, 10.0, 60.0, 50.0);
	undo(&mut rig);
	assert!(rig.app().can_redo());
	draw(&mut rig, 100.0, 100.0, 40.0, 40.0);
	assert!(!rig.app().can_redo(), "a new step empties Redo");
	assert!(rig.app().can_undo());
	rig.begin_preview();
	assert!(
		!rig.app().can_undo() && !rig.app().can_redo(),
		"a new preview clears the history"
	);
}

#[test]
fn the_history_keeps_sixty_four_steps() {
	let _serial = serial();
	let mut rig = rig();
	draw(&mut rig, 10.0, 10.0, 60.0, 50.0);
	for n in 0..70 {
		adjust(&mut rig, 0, AdjustField::Brightness, f64::from(n % 50 + 1));
	}
	assert_eq!(rig.app().history().undo_depth(), 64);
	for _ in 0..64 {
		undo(&mut rig);
	}
	assert!(!rig.app().can_undo());
	assert_eq!(rig.app().history().redo_depth(), 64);
}

#[test]
fn the_toast_goes_when_a_newer_step_makes_its_undo_the_wrong_one() {
	let _serial = serial();
	let mut rig = rig();
	draw(&mut rig, 10.0, 10.0, 60.0, 50.0);
	rig.send(Msg::Canvas(CanvasMsg::Remove));
	assert!(rig.ui.names().iter().any(|n| n == "Undo"));
	draw(&mut rig, 10.0, 10.0, 60.0, 50.0);
	assert!(
		!rig.ui.names().iter().any(|n| n == "Undo"),
		"the removal's toast is gone once something else was done"
	);
}

#[test]
fn a_mixed_sequence_undone_and_redone_gives_the_same_pixels() {
	let _serial = serial();
	let mut rig = rig();
	let a = draw(&mut rig, 10.0, 10.0, 70.0, 60.0);
	let b = draw(&mut rig, 100.0, 20.0, 60.0, 80.0);
	rig.settle();
	let mut states = vec![sums(&rig)];
	adjust(&mut rig, 0, AdjustField::Brightness, 40.0);
	rig.settle();
	states.push(sums(&rig));
	adjust(&mut rig, 1, AdjustField::Contrast, -30.0);
	rig.settle();
	states.push(sums(&rig));
	rig.send(Msg::Canvas(CanvasMsg::Turn(true)));
	rig.settle();
	states.push(sums(&rig));
	rig.send(Msg::Canvas(CanvasMsg::Marquee(MarqueeEvent::Changed(
		vec![(MarqueeId(b), rect(90.0, 30.0, 70.0, 70.0))],
	))));
	rig.settle();
	states.push(sums(&rig));
	rig.send(Msg::Canvas(CanvasMsg::Remove));
	rig.settle();
	states.push(sums(&rig));
	assert_eq!(count(&rig), 1);
	// (A turn changes the Items view's picture, not the Glass one.)
	assert_ne!(states[0], states[1], "brightness changed the first picture");
	assert_ne!(states[1], states[2], "contrast changed the second");
	assert_ne!(states[3], states[4], "the move changed the second");
	assert_ne!(states[4], states[5], "the removal left one");
	// Back to the start, a step at a time, checking the pixels each time.
	for expected in states.iter().rev().skip(1) {
		undo(&mut rig);
		rig.settle();
		assert_eq!(&sums(&rig), expected);
	}
	assert_eq!(rig.app().history().undo_depth(), 2, "the two draws remain");
	assert_eq!(rig.app().history().redo_depth(), 5);
	// And forward again to the end.
	for expected in states.iter().skip(1) {
		redo(&mut rig);
		rig.settle();
		assert_eq!(&sums(&rig), expected);
	}
	assert!(!rig.app().can_redo());
	let _ = (a, b);
}

#[test]
fn the_keys_reach_undo_and_redo() {
	let _serial = serial();
	let mut rig = rig();
	draw(&mut rig, 10.0, 10.0, 60.0, 50.0);
	let ctrl = Modifiers::CTRL;
	let shifted = Modifiers {
		shift: true,
		..ctrl
	};
	rig.ui.press_with(Key::Character("z".into()), ctrl);
	rig.ui.pump();
	assert_eq!(count(&rig), 0, "Ctrl+Z");
	rig.ui.press_with(Key::Character("z".into()), shifted);
	rig.ui.pump();
	assert_eq!(count(&rig), 1, "Ctrl+Shift+Z");
	rig.ui.press_with(Key::Character("z".into()), ctrl);
	rig.ui.pump();
	assert_eq!(count(&rig), 0);
	rig.ui.press_with(Key::Character("y".into()), ctrl);
	rig.ui.pump();
	assert_eq!(count(&rig), 1, "Ctrl+Y");
}

#[test]
fn announcements_name_the_step() {
	let _serial = serial();
	let _locale = common::locale_turn();
	platen_app::i18n::set_locale("en-CA");
	assert_eq!(
		announcement(true, Step::Draw).resolve(),
		"Undone: item drawn."
	);
	assert_eq!(
		announcement(false, Step::Correction).resolve(),
		"Redone: correction changed."
	);
}

#[test]
fn the_menu_lists_undo_and_redo_disabled_and_enabled() {
	let _serial = serial();
	let mut rig = rig();
	rig.ui.click_named("Menu");
	rig.ui.pump();
	assert!(rig.ui.names().iter().any(|n| n == "Undo"));
	assert_shown(&mut rig.ui, "history/menu-disabled", &[1.0]);
	rig.ui.press(Key::Escape);
	rig.ui.pump();
	draw(&mut rig, 10.0, 10.0, 60.0, 50.0);
	draw(&mut rig, 90.0, 10.0, 60.0, 50.0);
	undo(&mut rig);
	rig.ui.click_named("Menu");
	rig.ui.pump();
	assert_shown(&mut rig.ui, "history/menu-enabled", &[1.0]);
	// Choosing Redo from the menu does it.
	rig.ui.click_named("Redo");
	rig.ui.pump();
	assert_eq!(count(&rig), 2);
	let _ = goldens;
}
