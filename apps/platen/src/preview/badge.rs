// The adjustment badge on a selection's chip and on its Items tile.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! `A` (Auto on, nothing changed by hand), `A+` (Auto on, with changes by hand), `M` (Auto off, values set by hand) and
//! nothing when the selection only follows the defaults (PLT-66). The badge is text, never colour alone, and is part of the
//! selection's accessible description. While "Before" is held the active selection's chip says so instead.

use lintel_core::element::Element;
use lintel_core::geometry::Size;
use lintel_core::widget::{Access, AccessCx, Bounds, MeasureCx, PaintCx, TextAlign, Widget};
use lintel_i18n::UiText;
use lintel_scene::Shape;
use platen_core::SelectionAdjust;

use crate::app::Platen;
use crate::i18n::{keys, t, ui};
use crate::msg::Msg;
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

/// The adjustment badge in words, for a tile's caption and a tooltip: "Auto", "Auto, 1 change", "Manual", or `None` when the
/// item only follows the defaults (P12).
pub fn words(adjust: &SelectionAdjust) -> Option<UiText> {
	Some(match Badge::of(adjust) {
		Badge::None => return None,
		Badge::Auto => ui(keys::PLATEN_PREVIEW_BADGE_AUTO),
		Badge::AutoPlus => match manual_count(&adjust.manual) {
			1 => ui(keys::PLATEN_PREVIEW_BADGE_AUTO_ONE),
			count => t(keys::PLATEN_PREVIEW_BADGE_AUTO_MANY)
				.arg("count", count)
				.ui(),
		},
		Badge::Manual => ui(keys::PLATEN_PREVIEW_BADGE_MANUAL),
	})
}

/// A tile's caption: "Item 2 · Auto", "Item 2 · Auto, 1 change", "Item 2 · Manual", or "Item 2".
pub fn tile_caption(position: usize, adjust: &SelectionAdjust) -> UiText {
	match words(adjust) {
		Some(tag) => t(keys::PLATEN_PREVIEW_TILE_CAPTION_TAGGED)
			.arg("index", position)
			.arg("tag", tag.resolve())
			.ui(),
		None => t(keys::PLATEN_ITEMS_CAPTION).arg("index", position).ui(),
	}
}

/// The one chip (P11): a small rounded tag with a number or a short word in digits. It is accent-filled when `active` and
/// neutral when not. The Glass view's marquee chip is drawn by Lintel's viewer, so only this component is Platen's; the
/// section headings adopt it with the settings column (`docs/ui.md`, "The chip").
pub fn chip(text: UiText, active: bool) -> Element<Msg> {
	Element::new(Chip { text, active }).shrink(0.0)
}

/// The chip's corner radius, in logical pixels.
pub const CHIP_RADIUS: f64 = 4.0;

struct Chip {
	text: UiText,
	active: bool,
}

impl<Msg: 'static> Widget<Msg> for Chip {
	fn measure(&self, cx: &MeasureCx<'_>, _bounds: Bounds) -> Size {
		let style = cx.text_style("code-inline");
		let text = cx.measure_text(&self.text.resolve(), &style, None);
		Size::new(text.width.max(8.0) + 12.0, 20.0)
	}

	fn paint(&self, cx: &mut PaintCx<'_>) {
		let rect = cx.rect();
		let theme = cx.theme();
		let (fill, ink, edge) = if self.active {
			(
				theme.chrome.accent,
				theme.chrome.accent_contrast,
				theme.chrome.accent,
			)
		} else {
			(
				theme.chrome.field_bg,
				theme.text.secondary,
				theme.border.default,
			)
		};
		cx.fill(Shape::rounded(rect, CHIP_RADIUS), fill);
		cx.stroke(
			Shape::rounded(rect.inflate(-0.5, -0.5), CHIP_RADIUS),
			1.0,
			edge,
		);
		let style = cx.text_style("code-inline");
		cx.draw_text(&self.text.resolve(), &style, rect, ink, TextAlign::Center);
	}

	fn access(&self, _cx: &AccessCx<'_>) -> Option<Access> {
		let mut node = accesskit::Node::new(accesskit::Role::Label);
		node.set_label(self.text.resolve());
		Some(Access::new(node))
	}
}
