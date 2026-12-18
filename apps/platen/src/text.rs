// Text for the app's window: `lintel-text` behind core's `TextMeasure`, copied from Lintel's gallery.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Text for the app's window: `lintel-text` behind core's `TextMeasure`.
//!
//! `lintel-text`'s own `Measurer` implements only `measure` and binds one style, and draws no
//! glyphs, so the shell needs an adapter that implements `measure_styled` and `glyph_runs` as well.
//! A copy of Lintel's gallery `ShellText` (`apps/gallery/src/text.rs`), because Lintel has no crate that
//! exports one yet: the test harness's copy carries the GPU backend and the PNG encoder (Lintel UIK-186).
//! It goes when `lintel-text` has an adapter of its own (`docs/lintel-gaps.md`).

use std::sync::Arc;

use lintel_core::text_measure::{TextFamily, TextMeasure, TextStyle};
use lintel_scene::paint::rgba8;
use lintel_scene::{Glyph, GlyphRun, Point};
use lintel_text::{Direction, Face, FontOptions, TextSystem};

/// A shaping system shared by the harness and the runtime it drives. Cloning shares the cache.
#[derive(Clone)]
pub struct ShellText {
	system: Arc<TextSystem>,
}

impl ShellText {
	/// A shaping system with the bundled fonts only, so output never depends on the host's fonts.
	pub fn new() -> ShellText {
		ShellText {
			system: Arc::new(TextSystem::new(FontOptions::bundled_only())),
		}
	}

	fn style(style: &TextStyle) -> lintel_text::TextStyle {
		let face = match style.family {
			TextFamily::Body => Face::Body,
			TextFamily::Heading => Face::Heading,
			TextFamily::Mono => Face::Mono,
		};
		let mut out = lintel_text::TextStyle::new(face, style.size);
		out.line_height = (style.size > 0.0).then(|| style.line_height / style.size);
		out.direction = if style.rtl {
			Direction::Rtl
		} else {
			Direction::Ltr
		};
		out
	}
}

/// The mark an app puts before a run that must read left to right in any locale (the keys of a shortcut, a path).
pub const LTR_ISOLATE: char = '\u{2066}';

impl ShellText {
	/// The shaper does not apply Unicode isolates, so a paragraph that starts with [`LTR_ISOLATE`] is shaped as a
	/// left-to-right paragraph even in a right-to-left locale (G-PLT-S8).
	fn run_style(text: &str, style: &TextStyle) -> TextStyle {
		let mut style = style.clone();
		if style.rtl && text.starts_with(LTR_ISOLATE) {
			style.rtl = false;
		}
		style
	}
}

impl Default for ShellText {
	fn default() -> Self {
		ShellText::new()
	}
}

impl TextMeasure for ShellText {
	fn measure(&self, text: &str, max_width: Option<f32>) -> (f32, f32) {
		self.system
			.measure(text, &lintel_text::TextStyle::body(), max_width)
	}

	fn measure_styled(&self, text: &str, style: &TextStyle, max_width: Option<f32>) -> (f32, f32) {
		let style = &ShellText::run_style(text, style);
		self.system
			.measure(text, &ShellText::style(style), max_width)
	}

	fn glyph_runs(&self, text: &str, style: &TextStyle, max_width: Option<f32>) -> Vec<GlyphRun> {
		let style = &ShellText::run_style(text, style);
		let lintel_style = ShellText::style(style);
		let shaped = self.system.shape(text, &lintel_style, max_width);
		// A right-to-left paragraph with a wrap width is shaped flush right inside that width.
		// Core places the block itself, by its measured width, so move the glyphs from the right
		// edge of the wrap width to the right edge of the block.
		let shift = match max_width {
			Some(max) if style.rtl => self.system.measure(text, &lintel_style, Some(max)).0 - max,
			_ => 0.0,
		};
		shaped
			.glyph_runs()
			.into_iter()
			.filter(|run| !run.glyphs.is_empty())
			.map(|run| {
				// The shaper positions glyphs from the block's top left; core wants each run's
				// origin on its baseline, with glyphs relative to it.
				let baseline = run.glyphs[0].y;
				GlyphRun {
					font: run.font,
					size: run.size,
					origin: Point::new(0.0, f64::from(baseline)),
					glyphs: run
						.glyphs
						.iter()
						.map(|glyph| Glyph {
							id: glyph.id,
							x: glyph.x + shift,
							y: glyph.y - baseline,
						})
						.collect(),
					brush: rgba8(0, 0, 0, 0),
					is_rtl: run.is_rtl,
					text_range: run.text_range,
				}
			})
			.collect()
	}
}
