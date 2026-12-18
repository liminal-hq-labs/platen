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
use lintel_core::layout::{Align, Dim, Justify, Padding, Space, Track, column, grid, row, stack};
use lintel_core::reference::{Label, LabelTone};
use lintel_i18n::UiText;
use lintel_widgets::badge::{Badge as Chip, BadgeTone};
use lintel_widgets::button::{Button, ButtonVariant};
use lintel_widgets::number_field::NumberField;
use lintel_widgets::ribbon::RibbonIcon;
use lintel_widgets::slider::Slider;
use lintel_widgets::switch::Switch;
use lintel_widgets::tooltip::{TooltipContent, tooltip};
use platen_core::ColourMode;

use super::{dropdown, hint};
use crate::app::Platen;
use crate::backend::State;
use crate::i18n::{Key, keys, t, ui};
use crate::msg::{Detail, Kind, Msg, Pick};
use crate::render::{AdjustField, AdjustMsg, AdjustTarget, Counts};
use crate::settings::Scope;
use crate::settings::adjust::{Badge, LevelsSource, levels_shown, manual_count};
use crate::widgets::levels_strip::{Levels, LevelsStrip, Marker};
use crate::widgets::section::fold;
use crate::widgets::wash::Wash;

/// The slider rows (PLT-350): the label takes this many pixels before the track, and a label wider than that goes above it.
const LABEL_WIDTH: f64 = 88.0;
/// The number beside a slider.
const NUMBER_WIDTH: f32 = 52.0;
/// The reset glyph at the end of a row, a square this many pixels on a side.
const GLYPH: f32 = 20.0;
/// A slider's row.
const ROW_HEIGHT: f32 = 32.0;
/// The number beside a slider is as tall as the track's row, so a row is not taller than its slider.
const FIELD_HEIGHT: f32 = 28.0;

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

/// The eye at the end of the heading (J0, P8): a toggle that shows or hides the adjustments in the preview.
pub fn show_toggle(app: &Platen) -> Element<Msg> {
	let on = app.render_state().shown();
	let button: Element<Msg> = Button::new(ui(keys::PLATEN_ADJUST_SHOW_TIP))
		.variant(ButtonVariant::Ghost)
		.icon_only(EYE)
		.toggled(Some(on))
		.on_press(Msg::Adjust(AdjustMsg::Show(!on)))
		.into();
	tooltip(
		button,
		TooltipContent::new(ui(keys::PLATEN_ADJUST_SHOW_TIP)),
	)
}

/// The glyph of the eye toggle. Lintel has no eye, so the magnifier stands in (`docs/lintel-gaps.md`, "Eye icon").
const EYE: RibbonIcon = RibbonIcon::Scale;

/// The section's body (PLT-353): the scope row, Auto, the levels strip and its numbers (Advanced), the sliders, then the
/// corrections under their own fold.
pub fn body(app: &Platen) -> Vec<Element<Msg>> {
	let advanced = app.detail == Detail::Advanced;
	let mode = app.form.settings.mode.clone();
	let mut rows = vec![scope_row(app)];
	if app.open_pick == Some(Pick::More) {
		rows.push(more_list(app));
	}
	if !app.render_state().shown() {
		rows.push(hint(ui(keys::PLATEN_ADJUST_HIDDEN)));
	}
	rows.push(auto_row(app));
	if advanced {
		rows.extend(levels_block(app));
	}
	let mut tone: Vec<Element<Msg>> = Vec::new();
	tone.push(slider(
		app,
		AdjustField::Brightness,
		keys::PLATEN_ADJUST_SLIDER_BRIGHTNESS,
		(-100.0, 100.0),
		(1.0, 0),
		0.0,
	));
	tone.push(slider(
		app,
		AdjustField::Contrast,
		keys::PLATEN_ADJUST_SLIDER_CONTRAST,
		(-100.0, 100.0),
		(1.0, 0),
		0.0,
	));
	if advanced && mode != ColourMode::Grey && mode != ColourMode::Lineart {
		tone.push(slider(
			app,
			AdjustField::Saturation,
			keys::PLATEN_ADJUST_SLIDER_SATURATION,
			(-100.0, 100.0),
			(1.0, 0),
			0.0,
		));
	}
	if advanced {
		tone.push(slider(
			app,
			AdjustField::Gamma,
			keys::PLATEN_ADJUST_SLIDER_GAMMA,
			(0.5, 3.0),
			(0.1, 1),
			1.0,
		));
	}
	if mode == ColourMode::Lineart {
		tone.push(threshold_row(app));
	}
	// The rows are 32 px each and touch: a slider's own row has the room round it.
	rows.push(column(tone).gap(Space::None).align(Align::Stretch).into());
	rows.push(corrections(app));
	rows
}

/// The corrections' cells, in grid order: the controls Basic and Advanced show for the kind (J7, J8, J12, J13, J9, J10,
/// then J11, Restore faded colour, as a switch in the last cell).
fn correction_cells(app: &Platen) -> Vec<(AdjustField, Key)> {
	let advanced = app.detail == Detail::Advanced;
	let photo = app.form.kind == Kind::Photo;
	let mut cells = vec![
		(AdjustField::Sharpen, keys::PLATEN_ADJUST_SHARPEN_LABEL),
		(AdjustField::PrintPattern, keys::PLATEN_ADJUST_PATTERN_LABEL),
	];
	if advanced || photo {
		cells.push((AdjustField::Dust, keys::PLATEN_ADJUST_DUST_LABEL));
		cells.push((AdjustField::Backlight, keys::PLATEN_ADJUST_BACKLIGHT_LABEL));
	}
	if advanced || !photo {
		cells.push((
			AdjustField::Background,
			keys::PLATEN_ADJUST_BACKGROUND_LABEL,
		));
	}
	// Enhance text wrecks a colour photograph, so only a document is offered it (WP-PLT-23).
	if !photo {
		cells.push((AdjustField::Text, keys::PLATEN_ADJUST_TEXT_LABEL));
	}
	if app.form.settings.mode == ColourMode::Colour && (advanced || photo) {
		cells.push((
			AdjustField::RestoreColour,
			keys::PLATEN_ADJUST_RESTORE_LABEL,
		));
	}
	cells
}

/// The dropdown that belongs to a correction field.
fn pick_of(field: AdjustField) -> Option<Pick> {
	Some(match field {
		AdjustField::Sharpen => Pick::Sharpen,
		AdjustField::PrintPattern => Pick::PrintPattern,
		AdjustField::Dust => Pick::Dust,
		AdjustField::Backlight => Pick::Backlight,
		AdjustField::Background => Pick::Background,
		AdjustField::Text => Pick::Text,
		_ => return None,
	})
}

/// What a folded Corrections heading says: each correction that is not Off, as "Sharpen Low" (PLT-355).
fn corrections_summary(app: &Platen) -> UiText {
	let mut parts: Vec<String> = Vec::new();
	for (field, name) in correction_cells(app) {
		let value = app.adjust_value(field);
		if value < 0.5 {
			continue;
		}
		let name = ui(name).resolve();
		match pick_of(field) {
			Some(pick) => {
				let level = crate::view::options::options(app, pick)
					.get(value.round() as usize)
					.map(UiText::resolve)
					.unwrap_or_default();
				parts.push(
					t(keys::PLATEN_ADJUST_CORRECTIONS_ITEM)
						.arg("name", name)
						.arg("level", level)
						.resolve(),
				);
			}
			None => parts.push(name),
		}
	}
	if parts.is_empty() {
		ui(keys::PLATEN_ADJUST_CORRECTIONS_NONE)
	} else {
		UiText::data(parts.join(", "))
	}
}

/// The corrections as a two-column grid under a foldable sub-heading (P5): every cell the same width, each dropdown filling it.
fn corrections(app: &Platen) -> Element<Msg> {
	let cells: Vec<Element<Msg>> = correction_cells(app)
		.into_iter()
		.map(|(field, name)| match pick_of(field) {
			Some(pick) => correction(app, pick, field, name, approximate(pick)),
			None => restore_cell(app),
		})
		.collect();
	let body = grid([Track::Fr(1.0), Track::Fr(1.0)], cells)
		.gap(Space::S2)
		.align(Align::Stretch);
	fold(
		ui(keys::PLATEN_ADJUST_CORRECTIONS),
		app.corrections_open(),
		|_| Msg::Corrections,
		body,
	)
	.sub(true)
	.summary(corrections_summary(app))
	.into()
}

/// Whether a correction's preview is an approximation of the scan (the tooltip says so).
fn approximate(pick: Pick) -> bool {
	matches!(pick, Pick::Sharpen | Pick::PrintPattern | Pick::Dust)
}

/// J16 to J18: the scope dropdown, Before and More.
fn scope_row(app: &Platen) -> Element<Msg> {
	let has_picture = app.preview.picture().is_some();
	let before = Element::from(
		Button::new(ui(keys::PLATEN_ADJUST_BEFORE))
			.accessible_name(ui(keys::PLATEN_ADJUST_BEFORE_A11Y))
			.on_hold(
				Msg::Adjust(AdjustMsg::Before(true)),
				Msg::Adjust(AdjustMsg::Before(false)),
			),
	)
	.disabled(!has_picture)
	.shrink(0.0);
	let more = Element::from(
		Button::new(ui(keys::PLATEN_ADJUST_MORE))
			.icon_only(RibbonIcon::More)
			.toggled(Some(app.open_pick == Some(Pick::More)))
			.on_press(Msg::Open(Pick::More, app.open_pick != Some(Pick::More))),
	)
	.shrink(0.0);
	row([
		dropdown(app, Pick::Scope, keys::PLATEN_ADJUST_SCOPE_LABEL)
			.grow(1.0)
			.min_width(Dim::Px(96.0)),
		before,
		more,
	])
	.gap(Space::S2)
	.align(Align::Center)
}

/// The commands More opens, listed under the scope row while it is open: each one is the message the old list sent.
fn more_list(app: &Platen) -> Element<Msg> {
	let commands = crate::view::options::options(app, Pick::More)
		.into_iter()
		.enumerate()
		.map(|(index, label)| {
			Element::from(
				Button::new(label)
					.variant(ButtonVariant::Ghost)
					.on_press(Msg::Pick(Pick::More, index)),
			)
			.width(Dim::Percent(100.0))
		});
	column(commands)
		.gap(Space::None)
		.align(Align::Stretch)
		.into()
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
			// A value Auto supplied is drawn quieter, until the person types one of their own (PLT-354).
			if source == LevelsSource::Auto {
				stack([field, Wash::element()])
					.height(Dim::Px(FIELD_HEIGHT))
					.grow(1.0)
					.min_width(Dim::Px(0.0))
			} else {
				field
					.height(Dim::Px(FIELD_HEIGHT))
					.grow(1.0)
					.min_width(Dim::Px(0.0))
			}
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
			.align(Align::Center),
		);
	}
	vec![column(parts).gap(Space::S1).align(Align::Stretch).into()]
}

/// The text next to the Auto switch: "Auto", with the measured numbers after it in Basic (Advanced has the strip and its
/// numbers instead, PLT-354), or why there are none.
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
			platen_core::MeasureQuality::Good if app.detail == Detail::Advanced => {
				ui(keys::PLATEN_ADJUST_AUTO_LABEL)
			}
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

/// J1: the Auto switch, with what it measured in Basic.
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

/// The glyph button that takes one manual value away (J2 to J13), or room where it will be: 20 px either way so a row does not
/// move when a value changes.
fn reset_glyph(
	name: UiText,
	field: AdjustField,
	changed: bool,
	default_layer: bool,
) -> Element<Msg> {
	if !changed {
		return row([])
			.width(Dim::Px(GLYPH))
			.height(Dim::Px(GLYPH))
			.shrink(0.0);
	}
	let layer = ui(if default_layer {
		keys::PLATEN_ADJUST_RESET_LAYER_DEFAULT
	} else {
		keys::PLATEN_ADJUST_RESET_LAYER_AUTO
	});
	Element::from(
		Button::new(
			t(keys::PLATEN_ADJUST_RESET_A11Y)
				.arg("name", name.resolve())
				.arg("layer", layer.resolve())
				.ui(),
		)
		.variant(ButtonVariant::Ghost)
		.icon_only(RibbonIcon::Reset)
		.on_press(Msg::Adjust(AdjustMsg::Clear {
			target: AdjustTarget::Active,
			field,
		})),
	)
	.width(Dim::Px(GLYPH))
	.height(Dim::Px(GLYPH))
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
	slider_row(
		track,
		number,
		reset_glyph(ui(name), field, changed, default_layer),
	)
}

/// A slider, its number and its reset glyph in one row (P1): the label takes 88 px before the track, the track flexes, the
/// number is 52 px and the glyph 20, in a 32 px row. A label wider than 88 px puts itself above the track (Lintel's inline
/// label does the fallback), and the number and the glyph stay on the track's line. `pub(crate)` for Quality in Output.
pub(crate) fn slider_row(
	track: Slider<Msg>,
	number: NumberField<Msg>,
	reset: Element<Msg>,
) -> Element<Msg> {
	row([
		Element::from(track).grow(1.0).min_width(Dim::Px(0.0)),
		Element::from(number)
			.width(Dim::Px(NUMBER_WIDTH))
			.height(Dim::Px(FIELD_HEIGHT))
			.shrink(0.0),
		column([reset]).padding(Padding {
			bottom: Space::S1,
			..Padding::default()
		}),
	])
	.gap(Space::S1)
	.align(Align::End)
	.min_height(Dim::Px(ROW_HEIGHT))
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
		slider_row(
			track,
			number,
			reset_glyph(
				ui(keys::PLATEN_ADJUST_THRESHOLD_LABEL),
				field,
				changed,
				!matches!(app.scope(), Scope::Selection(_)),
			),
		),
		auto.into(),
	])
	.gap(Space::S1)
	.align(Align::Stretch)
	.into()
}

/// J7, J8, J12, J13, J9, J10: one cell of the grid, a label with its reset glyph at the end of the line and the dropdown
/// under it, filling the cell.
fn correction(
	app: &Platen,
	pick: Pick,
	field: AdjustField,
	name: Key,
	approximate: bool,
) -> Element<Msg> {
	let changed = app.adjust_changed(field);
	let default_layer = !matches!(app.scope(), Scope::Selection(_));
	let list: Element<Msg> = dropdown(app, pick, name).width(Dim::Percent(100.0));
	let list = if approximate {
		tooltip(
			list,
			TooltipContent::new(ui(keys::PLATEN_ADJUST_APPROXIMATE)),
		)
	} else {
		list
	};
	let label = Element::from(
		Label::new(marked(name, changed))
			.style("ui-sm")
			.tone(LabelTone::Secondary),
	)
	.grow(1.0)
	.min_width(Dim::Px(0.0));
	let head = row([label, reset_glyph(ui(name), field, changed, default_layer)])
		.gap(Space::S1)
		.align(Align::Center);
	// Controls sit at the bottom of the cell, so a label that wraps pushes its own text up, not its neighbour's control down.
	column([head, list])
		.gap(Space::S1)
		.align(Align::Stretch)
		.justify(Justify::End)
		.min_width(Dim::Px(0.0))
		.into()
}

/// J11: Restore faded colour, as a labelled switch in the grid's last cell, level with the dropdowns beside it.
fn restore_cell(app: &Platen) -> Element<Msg> {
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
	let mut parts = vec![switch.grow(1.0).min_width(Dim::Px(0.0))];
	// The switch has the room of the placeholder until the value is changed, so its label wraps less.
	if changed {
		parts.push(reset_glyph(
			ui(keys::PLATEN_ADJUST_RESTORE_LABEL),
			AdjustField::RestoreColour,
			changed,
			!matches!(app.scope(), Scope::Selection(_)),
		));
	}
	let line = row(parts).gap(Space::S1).align(Align::Center);
	column([line])
		.justify(Justify::End)
		.min_width(Dim::Px(0.0))
		.into()
}

/// Whether the column is disabled for this state (no scanner ready): kept here so a golden of the section matches.
pub fn enabled(app: &Platen) -> bool {
	app.state == State::Ready && !app.job.busy()
}
