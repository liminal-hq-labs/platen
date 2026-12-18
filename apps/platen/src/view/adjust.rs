// The Adjustments section of the settings column: the scope row, Auto, the levels strip, the sliders and the corrections.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The section of `docs/ui.md` ("Section Adjustments", J0 to J18), WP-PLT-24. It edits the active selection, or the default
//! when none is active (the scope row and the canvas selection are one state, `App::scope`). Every control writes a manual
//! value through `Msg::Adjust`; Auto's values are only ever shown, never written (PLT-61). A slider's drag sends a draft
//! for each step and the release commits it, so a drag is one Undo.
//!
//! Advanced draws everything on a few dense rows (sliders as label, track, number and reset on one row; the corrections in
//! two columns); Basic draws the short list marked B. Both are the same controls in the same order (PLT-31).

use lintel_core::element::Element;
use lintel_core::layout::{Align, Dim, Space, column, row};
use lintel_core::reference::{Label, LabelTone};
use lintel_i18n::UiText;
use lintel_widgets::badge::{Badge as Chip, BadgeTone};
use lintel_widgets::button::{Button, ButtonVariant};
use lintel_widgets::number_field::NumberField;
use lintel_widgets::slider::{Slider, slider_with_field};
use lintel_widgets::switch::Switch;
use lintel_widgets::tooltip::{TooltipContent, tooltip};
use platen_core::ColourMode;

use super::{caption, dropdown, hint};
use crate::app::Platen;
use crate::backend::State;
use crate::i18n::{Key, keys, t, ui};
use crate::msg::{Detail, Kind, Msg, Pick};
use crate::render::{AdjustField, AdjustMsg, AdjustTarget, Counts};
use crate::settings::Scope;
use crate::settings::adjust::{Badge, LevelsSource, levels_shown, manual_count};
use crate::widgets::levels_strip::{Levels, LevelsStrip, Marker};

/// The slider rows: label, track and number on one row while the label fits in this many pixels.
const LABEL_WIDTH: f64 = 96.0;

/// The selection's chip: its number in the accent, or the hollow chip of the default scope.
pub fn chip(app: &Platen) -> Element<Msg> {
	match app.scope() {
		Scope::Selection(position) => Chip::new(UiText::data((position + 1).to_string()))
			.tone(BadgeTone::Accent)
			.into(),
		Scope::Default => Chip::new(UiText::data("\u{25cb}".to_string()))
			.tone(BadgeTone::Neutral)
			.into(),
	}
}

/// What the scope row says in words: "Selection 2", or "Default for every selection".
pub fn scope_text(app: &Platen) -> UiText {
	match app.scope() {
		Scope::Selection(position) => t(keys::PLATEN_ADJUST_SCOPE_SELECTION)
			.arg("index", position + 1)
			.ui(),
		Scope::Default if app.preview.selections().is_empty() => {
			ui(keys::PLATEN_ADJUST_SCOPE_WHOLE)
		}
		Scope::Default => ui(keys::PLATEN_ADJUST_SCOPE_DEFAULT_ROW),
	}
}

/// The line under the heading while the section is closed.
pub fn summary(app: &Platen) -> UiText {
	if !app.render_state().shown() {
		return ui(keys::PLATEN_ADJUST_HIDDEN);
	}
	match app.scope() {
		Scope::Default => ui(keys::PLATEN_ADJUST_SUMMARY_DEFAULT),
		Scope::Selection(position) => {
			let Some(item) = app.preview.selections().items().get(position) else {
				return ui(keys::PLATEN_ADJUST_SUMMARY_DEFAULT);
			};
			let adjust = &item.sel.adjust;
			let count = manual_count(&adjust.manual);
			let state = match Badge::of(adjust) {
				Badge::None => ui(keys::PLATEN_ADJUST_SUMMARY_STATE_NONE),
				Badge::Auto => ui(keys::PLATEN_ADJUST_SUMMARY_STATE_AUTO),
				Badge::AutoPlus => t(keys::PLATEN_ADJUST_SUMMARY_STATE_AUTO_PLUS)
					.arg("count", count)
					.ui(),
				Badge::Manual => ui(keys::PLATEN_ADJUST_SUMMARY_STATE_MANUAL),
			};
			t(keys::PLATEN_ADJUST_SUMMARY_SELECTION)
				.arg("index", position + 1)
				.arg("state", state.resolve())
				.ui()
		}
	}
}

/// The "Show" switch at the end of the heading (J0).
pub fn show_switch(app: &Platen) -> Element<Msg> {
	let on = app.render_state().shown();
	let switch: Element<Msg> = Switch::new(ui(keys::PLATEN_ADJUST_SHOW_LABEL), on)
		.on_change(|on| Msg::Adjust(AdjustMsg::Show(on)))
		.into();
	tooltip(
		switch,
		TooltipContent::new(ui(keys::PLATEN_ADJUST_SHOW_TIP)),
	)
}

/// The section's body.
pub fn body(app: &Platen) -> Vec<Element<Msg>> {
	let advanced = app.detail == Detail::Advanced;
	let photo = app.form.kind == Kind::Photo;
	let mode = app.form.settings.mode.clone();
	let mut rows = vec![scope_row(app)];
	if !app.render_state().shown() {
		rows.push(hint(ui(keys::PLATEN_ADJUST_HIDDEN)));
	}
	if advanced {
		rows.extend(levels_block(app));
	}
	rows.push(auto_row(app));
	rows.push(slider(
		app,
		AdjustField::Brightness,
		keys::PLATEN_ADJUST_SLIDER_BRIGHTNESS,
		(-100.0, 100.0),
		(1.0, 0),
		0.0,
	));
	rows.push(slider(
		app,
		AdjustField::Contrast,
		keys::PLATEN_ADJUST_SLIDER_CONTRAST,
		(-100.0, 100.0),
		(1.0, 0),
		0.0,
	));
	if advanced && mode != ColourMode::Grey && mode != ColourMode::Lineart {
		rows.push(slider(
			app,
			AdjustField::Saturation,
			keys::PLATEN_ADJUST_SLIDER_SATURATION,
			(-100.0, 100.0),
			(1.0, 0),
			0.0,
		));
	}
	if advanced {
		rows.push(slider(
			app,
			AdjustField::Gamma,
			keys::PLATEN_ADJUST_SLIDER_GAMMA,
			(0.5, 3.0),
			(0.1, 1),
			1.0,
		));
	}
	if mode == ColourMode::Lineart {
		rows.push(threshold_row(app));
	}
	// The corrections, two to a row (J7, J8, J13, J12, J9, J10). Basic shows the ones marked B for the kind.
	let mut cells: Vec<Element<Msg>> = vec![
		correction(
			app,
			Pick::Sharpen,
			AdjustField::Sharpen,
			keys::PLATEN_ADJUST_SHARPEN_LABEL,
			true,
		),
		correction(
			app,
			Pick::PrintPattern,
			AdjustField::PrintPattern,
			keys::PLATEN_ADJUST_PATTERN_LABEL,
			true,
		),
	];
	if advanced || photo {
		cells.push(correction(
			app,
			Pick::Dust,
			AdjustField::Dust,
			keys::PLATEN_ADJUST_DUST_LABEL,
			true,
		));
		cells.push(correction(
			app,
			Pick::Backlight,
			AdjustField::Backlight,
			keys::PLATEN_ADJUST_BACKLIGHT_LABEL,
			false,
		));
	}
	if advanced || !photo {
		cells.push(correction(
			app,
			Pick::Background,
			AdjustField::Background,
			keys::PLATEN_ADJUST_BACKGROUND_LABEL,
			false,
		));
	}
	// Enhance text wrecks a colour photograph, so only a document is offered it (WP-PLT-23).
	if !photo {
		cells.push(correction(
			app,
			Pick::Text,
			AdjustField::Text,
			keys::PLATEN_ADJUST_TEXT_LABEL,
			false,
		));
	}
	let mut cells = cells.into_iter();
	while let Some(first) = cells.next() {
		let mut pair = vec![first.grow(1.0).min_width(Dim::Px(0.0))];
		pair.push(match cells.next() {
			Some(second) => second.grow(1.0).min_width(Dim::Px(0.0)),
			None => row([]).grow(1.0),
		});
		rows.push(row(pair).gap(Space::S3).align(Align::Start));
	}
	if mode == ColourMode::Colour && (advanced || photo) {
		rows.push(restore_row(app));
	}
	rows.extend(reset_all_row(app));
	rows
}

/// J16 to J18: the chip, the scope dropdown, Before and More.
fn scope_row(app: &Platen) -> Element<Msg> {
	let has_picture = app.preview.picture().is_some();
	let before = Element::from(
		Button::new(ui(keys::PLATEN_ADJUST_BEFORE))
			.variant(ButtonVariant::Ghost)
			.accessible_name(ui(keys::PLATEN_ADJUST_BEFORE_A11Y))
			.on_hold(
				Msg::Adjust(AdjustMsg::Before(true)),
				Msg::Adjust(AdjustMsg::Before(false)),
			),
	)
	.disabled(!has_picture)
	.shrink(0.0);
	let more = Element::from(more_dropdown(app))
		.width(Dim::Px(68.0))
		.shrink(0.0);
	row([
		dropdown(app, Pick::Scope, keys::PLATEN_ADJUST_SCOPE_LABEL)
			.grow(1.0)
			.min_width(Dim::Px(112.0)),
		before,
		more,
	])
	.gap(Space::S2)
	.align(Align::Center)
}

/// The "More" dropdown: a narrow list with no selection that reads "⋯".
fn more_dropdown(app: &Platen) -> lintel_widgets::dropdown::Dropdown<Msg> {
	use lintel_widgets::dropdown::{Dropdown, DropdownOption};
	Dropdown::new(
		ui(keys::PLATEN_ADJUST_MORE),
		crate::view::options::options(app, Pick::More)
			.into_iter()
			.map(DropdownOption::new),
	)
	.selected(None)
	.placeholder(ui(keys::PLATEN_ADJUST_MORE))
	.open(app.open_pick == Some(Pick::More))
	.on_open_change(|open| Msg::Open(Pick::More, open))
	.on_select(|index| Msg::Pick(Pick::More, index))
}

/// J14: the strip and its three numbers (Advanced).
fn levels_block(app: &Platen) -> Vec<Element<Msg>> {
	let active = app.preview.selections().active();
	let render = app.render_state();
	let counts = render.histogram(active.map(|item| item.id));
	let (before, after): (
		Option<std::sync::Arc<Counts>>,
		Option<std::sync::Arc<Counts>>,
	) = counts.map_or((None, None), |h| (Some(h.before.clone()), h.after.clone()));
	let defaults = &app.form.settings.adjust_defaults;
	let shown = active.map(|item| {
		levels_shown(
			&item.sel.adjust,
			defaults,
			app.measured_for(item.id).as_ref(),
		)
	});
	let strip = LevelsStrip::new(
		ui(keys::PLATEN_ADJUST_LEVELS_NAME),
		[
			ui(keys::PLATEN_ADJUST_LEVELS_BLACK_A11Y),
			ui(keys::PLATEN_ADJUST_LEVELS_MID_A11Y),
			ui(keys::PLATEN_ADJUST_LEVELS_WHITE_A11Y),
		],
		shown.map(|(levels, _)| Levels {
			black: levels.black,
			mid: levels.mid,
			white: levels.white,
		}),
		|marker, value| {
			let field = match marker {
				Marker::Black => AdjustField::LevelsBlack,
				Marker::Mid => AdjustField::LevelsMid,
				Marker::White => AdjustField::LevelsWhite,
			};
			Msg::Adjust(AdjustMsg::Draft {
				target: AdjustTarget::Active,
				field,
				value,
			})
		},
	)
	.counts(before, after)
	.auto(shown.is_some_and(|(_, source)| source == LevelsSource::Auto));
	let mut parts: Vec<Element<Msg>> = vec![Element::from(strip).width(Dim::Percent(100.0))];
	if let Some((levels, source)) = shown {
		let field = |name: Key, value: f64, min: f64, max: f64, step: f64, decimals: u8, which| {
			let field: Element<Msg> = NumberField::new(value_name(name), value)
				.range(min, max)
				.step(step)
				.decimals(decimals)
				.steppers(false)
				.on_commit(move |value| {
					Msg::Adjust(AdjustMsg::Set {
						target: AdjustTarget::Active,
						field: which,
						value,
					})
				})
				.into();
			let tag: Element<Msg> = if source == LevelsSource::Auto {
				Element::from(
					Label::new(ui(keys::PLATEN_ADJUST_LEVELS_AUTO_TAG))
						.style("ui-sm")
						.tone(LabelTone::Muted),
				)
			} else {
				Element::from(Label::new(UiText::data(" ".to_string())).style("ui-sm"))
			};
			column([field, tag])
				.gap(Space::S1)
				.align(Align::Center)
				.grow(1.0)
				.min_width(Dim::Px(0.0))
		};
		parts.push(
			row([
				field(
					keys::PLATEN_ADJUST_LEVELS_BLACK,
					f64::from(levels.black),
					0.0,
					254.0,
					1.0,
					0,
					AdjustField::LevelsBlack,
				),
				field(
					keys::PLATEN_ADJUST_LEVELS_MID,
					levels.mid,
					0.1,
					10.0,
					0.01,
					2,
					AdjustField::LevelsMid,
				),
				field(
					keys::PLATEN_ADJUST_LEVELS_WHITE,
					f64::from(levels.white),
					1.0,
					255.0,
					1.0,
					0,
					AdjustField::LevelsWhite,
				),
			])
			.gap(Space::S2)
			.align(Align::Start),
		);
	}
	vec![column(parts).gap(Space::S1).align(Align::Stretch).into()]
}

/// The text next to the Auto switch: the measured numbers, or why there are none.
fn auto_text(app: &Platen) -> UiText {
	let Some(item) = app.preview.selections().active() else {
		return if app.preview.selections().is_empty() {
			ui(keys::PLATEN_ADJUST_AUTO_LABEL)
		} else {
			ui(keys::PLATEN_ADJUST_AUTO_HINT_DEFAULT)
		};
	};
	if !item.sel.adjust.auto.enabled {
		return ui(keys::PLATEN_ADJUST_AUTO_LABEL);
	}
	match app.measured_for(item.id) {
		None if app.preview.picture().is_none() => ui(keys::PLATEN_ADJUST_AUTO_PENDING),
		None => ui(keys::PLATEN_ADJUST_AUTO_LABEL),
		Some(m) => match m.quality {
			platen_core::MeasureQuality::TooSmall => ui(keys::PLATEN_ADJUST_AUTO_TOO_SMALL),
			platen_core::MeasureQuality::Flat => ui(keys::PLATEN_ADJUST_AUTO_FLAT),
			platen_core::MeasureQuality::Good => {
				let (levels, _) = levels_shown(
					&item.sel.adjust,
					&app.form.settings.adjust_defaults,
					Some(&m),
				);
				t(keys::PLATEN_ADJUST_AUTO_HINT)
					.arg("black", levels.black)
					.arg("mid", format!("{:.2}", levels.mid))
					.arg("white", levels.white)
					.ui()
			}
		},
	}
}

/// J1: Auto, with what it measured; and Reset all at the end of the row when something was changed by hand.
fn auto_row(app: &Platen) -> Element<Msg> {
	let on = match app.preview.selections().active() {
		Some(item) => item.sel.adjust.auto.enabled,
		None => app.form.settings.adjust_defaults.auto,
	};
	let auto: Element<Msg> = Switch::new(auto_text(app), on)
		.on_change(|on| {
			Msg::Adjust(AdjustMsg::Auto {
				target: AdjustTarget::Active,
				on,
			})
		})
		.into();
	auto.grow(1.0).min_width(Dim::Px(0.0))
}

/// Reset all: drops every manual value of the selection (the defaults' own values in the Default scope), when there are any.
fn reset_all_row(app: &Platen) -> Option<Element<Msg>> {
	let changed = app
		.preview
		.selections()
		.active()
		.map_or(0, |item| manual_count(&item.sel.adjust.manual));
	let in_default = app.preview.selections().active().is_none();
	if changed == 0 && !in_default {
		return None;
	}
	let message = if in_default {
		AdjustMsg::ResetToDefault(AdjustTarget::Default)
	} else {
		AdjustMsg::Revert(AdjustTarget::Active)
	};
	Some(
		row([
			row([]).grow(1.0),
			Button::new(ui(keys::PLATEN_ADJUST_RESET_ALL))
				.variant(ButtonVariant::Ghost)
				.on_press(Msg::Adjust(message))
				.into(),
		])
		.align(Align::Center)
		.into(),
	)
}

/// The glyph button that takes one manual value away (J2 to J13), or room where it will be.
fn reset_glyph(
	name: UiText,
	field: AdjustField,
	changed: bool,
	default_layer: bool,
) -> Element<Msg> {
	if !changed {
		return row([])
			.width(Dim::Px(28.0))
			.height(Dim::Px(28.0))
			.shrink(0.0);
	}
	let layer = ui(if default_layer {
		keys::PLATEN_ADJUST_RESET_LAYER_DEFAULT
	} else {
		keys::PLATEN_ADJUST_RESET_LAYER_AUTO
	});
	Element::from(
		Button::new(ui(keys::PLATEN_ADJUST_RESET_GLYPH))
			.variant(ButtonVariant::Ghost)
			.accessible_name(
				t(keys::PLATEN_ADJUST_RESET_A11Y)
					.arg("name", name.resolve())
					.arg("layer", layer.resolve())
					.ui(),
			)
			.on_press(Msg::Adjust(AdjustMsg::Clear {
				target: AdjustTarget::Active,
				field,
			})),
	)
	.width(Dim::Px(28.0))
	.shrink(0.0)
}

/// The name of the number beside a slider ("Brightness value"), so the slider and its number can be told apart by name.
fn value_name(name: Key) -> UiText {
	t(keys::PLATEN_ADJUST_VALUE_NAME)
		.arg("name", ui(name).resolve())
		.ui()
}

/// The label of a control, with the dot before it when this selection changed it by hand.
fn marked(name: Key, changed: bool) -> UiText {
	if changed {
		UiText::data(format!(
			"{} {}",
			ui(keys::PLATEN_ADJUST_DOT).resolve(),
			ui(name).resolve()
		))
	} else {
		ui(name)
	}
}

/// A slider with its number and reset glyph on one row (J2 to J5).
fn slider(
	app: &Platen,
	field: AdjustField,
	name: Key,
	range: (f64, f64),
	(step, decimals): (f64, u8),
	neutral: f64,
) -> Element<Msg> {
	let value = app.adjust_value(field);
	let changed = app.adjust_changed(field);
	let target = AdjustTarget::Active;
	let layer = platen_default(app, field).unwrap_or(neutral);
	let track = Slider::new(marked(name, changed), value, range.0, range.1)
		.step(step)
		.detent(neutral)
		.reset_to(layer)
		.label_inline(LABEL_WIDTH)
		.on_change(move |value| {
			Msg::Adjust(AdjustMsg::Draft {
				target,
				field,
				value,
			})
		})
		.on_commit(move |value| {
			Msg::Adjust(AdjustMsg::Set {
				target,
				field,
				value,
			})
		});
	let number = NumberField::new(value_name(name), value)
		.range(range.0, range.1)
		.step(step)
		.decimals(decimals)
		.steppers(false)
		.on_commit(move |value| {
			Msg::Adjust(AdjustMsg::Set {
				target,
				field,
				value,
			})
		});
	let default_layer = !matches!(app.scope(), Scope::Selection(_));
	slider_with_field(
		track,
		number,
		Some(reset_glyph(ui(name), field, changed, default_layer)),
	)
}

/// The value of `field` in the layer below the selection's manual value: the default (Auto adds levels only).
fn platen_default(app: &Platen, field: AdjustField) -> Option<f64> {
	Some(crate::settings::adjust::value_of(
		&app.form.settings.adjust_defaults.values,
		field,
	))
}

/// J6: the threshold, with Automatic (line art only).
fn threshold_row(app: &Platen) -> Element<Msg> {
	let value = app.adjust_value(AdjustField::Threshold);
	let automatic = value < 0.0;
	let shown = if automatic {
		app.preview
			.selections()
			.active()
			.and_then(|item| app.measured_for(item.id))
			.map_or(128.0, |m| (f64::from(m.threshold) * 255.0).round())
	} else {
		value
	};
	let target = AdjustTarget::Active;
	let changed = app.adjust_changed(AdjustField::Threshold);
	let field = AdjustField::Threshold;
	let track = Slider::new(
		marked(keys::PLATEN_ADJUST_THRESHOLD_LABEL, changed),
		shown,
		0.0,
		255.0,
	)
	.step(1.0)
	.label_inline(LABEL_WIDTH)
	.on_change(move |value| {
		Msg::Adjust(AdjustMsg::Draft {
			target,
			field,
			value,
		})
	})
	.on_commit(move |value| {
		Msg::Adjust(AdjustMsg::Set {
			target,
			field,
			value,
		})
	});
	let number = NumberField::new(value_name(keys::PLATEN_ADJUST_THRESHOLD_LABEL), shown)
		.range(0.0, 255.0)
		.steppers(false)
		.decimals(0)
		.on_commit(move |value| {
			Msg::Adjust(AdjustMsg::Set {
				target,
				field,
				value,
			})
		});
	let auto =
		Switch::new(ui(keys::PLATEN_ADJUST_THRESHOLD_AUTO), automatic).on_change(move |on| {
			Msg::Adjust(if on {
				AdjustMsg::Set {
					target,
					field,
					value: -1.0,
				}
			} else {
				AdjustMsg::Set {
					target,
					field,
					value: shown,
				}
			})
		});
	column([
		slider_with_field(
			track,
			number,
			Some(reset_glyph(
				ui(keys::PLATEN_ADJUST_THRESHOLD_LABEL),
				field,
				changed,
				!matches!(app.scope(), Scope::Selection(_)),
			)),
		),
		auto.into(),
	])
	.gap(Space::S1)
	.align(Align::Stretch)
	.into()
}

/// J7, J8, J12, J13, J9, J10: a dropdown under its label, with the reset glyph after it when changed.
fn correction(
	app: &Platen,
	pick: Pick,
	field: AdjustField,
	name: Key,
	approximate: bool,
) -> Element<Msg> {
	let changed = app.adjust_changed(field);
	let default_layer = !matches!(app.scope(), Scope::Selection(_));
	let list: Element<Msg> = dropdown(app, pick, name).grow(1.0).min_width(Dim::Px(0.0));
	let list = if approximate {
		tooltip(
			list,
			TooltipContent::new(ui(keys::PLATEN_ADJUST_APPROXIMATE)),
		)
	} else {
		list
	};
	let control = row([
		list.grow(1.0).min_width(Dim::Px(0.0)),
		reset_glyph(ui(name), field, changed, default_layer),
	])
	.gap(Space::S1)
	.align(Align::Center);
	column([caption(marked(name, changed)), control.into()])
		.gap(Space::S1)
		.align(Align::Stretch)
		.into()
}

/// J11: Restore faded colour.
fn restore_row(app: &Platen) -> Element<Msg> {
	let on = app.adjust_value(AdjustField::RestoreColour) >= 0.5;
	let changed = app.adjust_changed(AdjustField::RestoreColour);
	let switch: Element<Msg> = Switch::new(marked(keys::PLATEN_ADJUST_RESTORE_LABEL, changed), on)
		.on_change(|on| {
			Msg::Adjust(AdjustMsg::Set {
				target: AdjustTarget::Active,
				field: AdjustField::RestoreColour,
				value: f64::from(u8::from(on)),
			})
		})
		.into();
	row([
		switch.grow(1.0).min_width(Dim::Px(0.0)),
		reset_glyph(
			ui(keys::PLATEN_ADJUST_RESTORE_LABEL),
			AdjustField::RestoreColour,
			changed,
			!matches!(app.scope(), Scope::Selection(_)),
		),
	])
	.gap(Space::S1)
	.align(Align::Center)
	.into()
}

/// Whether the column is disabled for this state (no scanner ready): kept here so a golden of the section matches.
pub fn enabled(app: &Platen) -> bool {
	app.state == State::Ready && !app.job.busy()
}
