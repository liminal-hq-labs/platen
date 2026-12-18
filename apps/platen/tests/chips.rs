// Chips, badges, state panels, the honest footer and the icons (WP-PLT-31).
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! What a person reads where the review found lies and clutter: the tile caption that spells out the badge, the footer line
//! that gives the reason Scan is off, the readout that is empty with no scanner, the feeder wording, the preview failure as a
//! panel with Details, and the toast that does not repeat the page strip.

mod common;

use common::rig::Rig;
use common::{app, locale_turn, send, shown_at};
use lintel_tokens::ThemeId;
use platen_app::Platen;
use platen_app::backend::State;
use platen_app::msg::{Detail, Msg, View};
use platen_app::preview::CanvasMsg;
use platen_app::render::{AdjustField, AdjustMsg, AdjustTarget};
use platen_backend::BackendEvent;
use platen_core::ScanError;

fn rig() -> Rig {
	Rig::new(
		Detail::Advanced,
		ThemeId::AfterglowDark,
		"en-CA",
		1120.0,
		720.0,
	)
}

#[test]
fn a_tile_spells_its_badge_out_in_its_caption() {
	let _turn = locale_turn();
	let mut rig = rig();
	rig.with_selections(2, View::Glass);
	rig.send(Msg::Adjust(AdjustMsg::Set {
		target: AdjustTarget::Position(1),
		field: AdjustField::Brightness,
		value: 12.0,
	}));
	rig.settle();
	rig.send(Msg::View(View::Items));
	rig.settle();
	// Auto on, nothing changed; Auto on with one value set by hand. The caption is drawn, not in the tree, so ask for it.
	let items = rig.app().preview_state().selections().items().to_vec();
	let caption = |index: usize| {
		platen_app::preview::badge::tile_caption(index + 1, &items[index].sel.adjust).resolve()
	};
	assert_eq!(caption(0), "Item 1 · Auto");
	assert_eq!(caption(1), "Item 2 · Auto, 1 change");
	let mut manual = items[0].sel.adjust.clone();
	manual.auto.enabled = false;
	manual.manual.brightness = Some(5);
	assert_eq!(
		platen_app::preview::badge::tile_caption(3, &manual).resolve(),
		"Item 3 · Manual"
	);
	manual.manual = Default::default();
	assert_eq!(
		platen_app::preview::badge::tile_caption(4, &manual).resolve(),
		"Item 4"
	);
}

#[test]
fn the_footer_says_why_scan_is_off() {
	let _turn = locale_turn();
	for (state, reason) in [
		(State::None, "Choose a scanner first"),
		(State::Offline, "The scanner is not responding"),
		(State::Busy, "Another program is using the scanner"),
	] {
		let mut ui = shown_at(
			Platen::new(),
			ThemeId::AfterglowDark,
			"en-CA",
			1120.0,
			720.0,
		);
		match state {
			State::None => {
				ui.dispatch(Msg::Refresh);
				ui.dispatch(Msg::Backend(BackendEvent::Devices(Vec::new())));
			}
			_ => {
				let mut ready = shown_at(
					app(Detail::Advanced, 720.0),
					ThemeId::AfterglowDark,
					"en-CA",
					1120.0,
					720.0,
				);
				let error = if state == State::Busy {
					ScanError::Busy
				} else {
					ScanError::Offline
				};
				send(&mut ready, Msg::Pick(platen_app::msg::Pick::Scanner, 1));
				send(&mut ready, Msg::Backend(BackendEvent::Failed(error)));
				ui = ready;
			}
		}
		ui.pump();
		assert_eq!(ui.app().state(), state);
		let text = ui.a11y_text();
		assert!(text.contains(reason), "{state:?}: {text}");
		assert!(
			!text.contains("Scan the whole glass"),
			"{state:?} still promises a scan: {text}"
		);
	}
}

#[test]
fn the_readout_is_empty_with_no_scanner() {
	let _turn = locale_turn();
	let mut ui = shown_at(
		Platen::new(),
		ThemeId::AfterglowDark,
		"en-CA",
		1120.0,
		720.0,
	);
	ui.dispatch(Msg::Refresh);
	ui.dispatch(Msg::Backend(BackendEvent::Devices(Vec::new())));
	ui.pump();
	assert!(platen_app::preview::readout::parts(ui.app()).is_empty());
	let mut ready = shown_at(
		app(Detail::Advanced, 720.0),
		ThemeId::AfterglowDark,
		"en-CA",
		1120.0,
		720.0,
	);
	ready.pump();
	assert!(!platen_app::preview::readout::parts(ready.app()).is_empty());
}

#[test]
fn a_failed_preview_is_a_panel_with_try_again_and_details_and_no_line_in_the_column() {
	let _turn = locale_turn();
	let mut ui = shown_at(
		app(Detail::Advanced, 720.0),
		ThemeId::AfterglowDark,
		"en-CA",
		1120.0,
		720.0,
	);
	let (params, _) = {
		use platen_backend::{Backend, MOCK_FLATBED, MockBackend};
		let mut backend = MockBackend::new();
		let mut device = backend.open(&MOCK_FLATBED.into()).unwrap();
		let request = ui.app().form().preview_request().unwrap();
		let stream = device.start(&request).unwrap();
		(stream.params(), ())
	};
	send(
		&mut ui,
		Msg::Backend(BackendEvent::PageStarted {
			job: platen_backend::JobKind::Preview,
			page: 0,
			params,
		}),
	);
	send(
		&mut ui,
		Msg::Backend(BackendEvent::Failed(ScanError::Backend {
			code: 7,
			detail: "lamp error".into(),
		})),
	);
	let text = ui.a11y_text();
	assert!(
		text.contains("The preview could not be finished."),
		"{text}"
	);
	assert!(text.contains("The scanner reported a problem."), "{text}");
	// Said once: the panel, not the settings column as well.
	assert_eq!(text.matches("The scanner reported a problem.").count(), 1);
	assert!(ui.names().iter().any(|name| name == "Try again"));
	assert!(!text.contains("lamp error"), "details start hidden: {text}");
	send(&mut ui, Msg::Canvas(CanvasMsg::Details));
	assert!(ui.a11y_text().contains("lamp error"));
	send(&mut ui, Msg::Canvas(CanvasMsg::Details));
	assert!(!ui.a11y_text().contains("lamp error"));
}

#[test]
fn an_unticked_selection_is_dimmed_by_a_veil_over_it() {
	let _turn = locale_turn();
	let mut rig = rig();
	rig.with_selections(2, View::Glass);
	let before = platen_app::preview::adjusted::overlays(rig.app()).len();
	rig.send(Msg::Canvas(CanvasMsg::TickAt(0)));
	rig.settle();
	let after = platen_app::preview::adjusted::overlays(rig.app()).len();
	assert_eq!(after, before + 1, "one veil for the one unticked selection");
}

/// A window of nothing but chips: the component as the headings will use it, active and neutral.
struct Chips;

impl lintel_core::app::App for Chips {
	type Msg = Msg;

	fn update(&mut self, _message: Msg) -> lintel_core::task::Task<Msg> {
		lintel_core::task::Task::none()
	}

	fn view(&self) -> lintel_core::element::Element<Msg> {
		use lintel_core::layout::{Align, Padding, Space, column, row};
		use lintel_i18n::UiText;
		use platen_app::preview::badge::chip;
		column([
			row([
				chip(UiText::data("1"), true),
				chip(UiText::data("2 A+"), true),
				chip(UiText::data("12 M"), true),
			])
			.gap(Space::S2),
			row([
				chip(UiText::data("1"), false),
				chip(UiText::data("2 A+"), false),
				chip(UiText::data("12 M"), false),
			])
			.gap(Space::S2),
		])
		.gap(Space::S2)
		.align(Align::Start)
		.padding(Padding::all(Space::S4))
	}

	fn title(&self) -> lintel_i18n::UiText {
		lintel_i18n::UiText::data("Chips")
	}
}

#[test]
fn the_chip_is_one_component_with_an_active_and_a_neutral_look() {
	let _turn = locale_turn();
	for (theme, name) in [
		(ThemeId::AfterglowDark, "chips/component-dark"),
		(ThemeId::AfterglowLight, "chips/component-light"),
	] {
		let mut ui = lintel_test::Harness::builder()
			.size(200.0, 80.0)
			.theme(theme)
			.locale("en-CA")
			.build(Chips);
		ui.pump();
		common::assert_shown(&mut ui, name, &[1.0, 2.0]);
	}
}
