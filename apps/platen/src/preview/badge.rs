// The adjustment badge on a selection's chip and on its Items tile.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! `A` (Auto on, nothing changed by hand), `A+` (Auto on, with changes by hand), `M` (Auto off, values set by hand) and
//! nothing when the selection only follows the defaults (PLT-66). The badge is text, never colour alone, and is part of the
//! selection's accessible description. While "Before" is held the active selection's chip says so instead.

use lintel_i18n::UiText;
use platen_core::SelectionAdjust;

use crate::app::Platen;
use crate::i18n::{keys, t, ui};
use crate::settings::adjust::{Badge, manual_count};

/// What goes on the chip after the number: the badge, or "Before" while the selection is shown unadjusted.
pub fn chip_tag(app: &Platen, id: u64, adjust: &SelectionAdjust) -> String {
	let render = app.render_state();
	if render.before_held() && app.preview.selections().active_id() == Some(id) {
		return ui(keys::PLATEN_ADJUST_BEFORE_TAG).resolve();
	}
	Badge::of(adjust).text().to_string()
}

/// The chip: "2", "2 A+", "2 Before".
pub fn chip_text(app: &Platen, position: usize, id: u64, adjust: &SelectionAdjust) -> String {
	let tag = chip_tag(app, id, adjust);
	if tag.is_empty() {
		position.to_string()
	} else {
		format!("{position} {tag}")
	}
}

/// What assistive technology hears about the adjustments: "auto adjusted, 2 changed by hand", or nothing.
pub fn describe(adjust: &SelectionAdjust) -> Option<UiText> {
	Some(match Badge::of(adjust) {
		Badge::None => return None,
		Badge::Auto => ui(keys::PLATEN_ADJUST_BADGE_AUTO_A11Y),
		Badge::AutoPlus => t(keys::PLATEN_ADJUST_BADGE_AUTO_PLUS_A11Y)
			.arg("count", manual_count(&adjust.manual))
			.ui(),
		Badge::Manual => ui(keys::PLATEN_ADJUST_BADGE_MANUAL_A11Y),
	})
}
