// The three width layouts and the height rule.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The layouts `App::width_changed` drives (`docs/ui.md`, "Narrow windows"). The width is logical, so a larger text scale
//! reaches the narrow rules sooner.

/// The window's default logical size.
pub const DEFAULT_SIZE: (f64, f64) = (1120.0, 720.0);
/// The window's smallest logical size.
pub const MIN_SIZE: (f64, f64) = (480.0, 480.0);
/// The title bar's height.
pub const TITLE_HEIGHT: f32 = 40.0;
/// The status bar's height.
pub const STATUS_HEIGHT: f32 = 28.0;
/// The preview tool strip's height.
pub const TOOL_STRIP_HEIGHT: f32 = 36.0;
/// The readout row's height.
pub const READOUT_HEIGHT: f32 = 28.0;
/// The window's width at and above which the column and the preview sit side by side as drawn.
pub const WIDE_FROM: f32 = 900.0;
/// The window's width at and above which the column and the preview sit side by side at all.
pub const MEDIUM_FROM: f32 = 640.0;
/// The window's width above which the tool strip's groups carry labels.
pub const LABELS_ABOVE: f32 = 1200.0;
/// The window's height below which the column's header loses the preset row and the footer its summary line.
pub const COMPACT_BELOW: f32 = 560.0;
/// The window height from which the Corrections fold starts open (shorter windows start it folded).
pub const CORRECTIONS_OPEN_FROM: f32 = 800.0;

/// How the window is laid out for its width.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Layout {
	/// 900 px and up: side by side, the column 340 px wide.
	Wide,
	/// 640 to 899 px: side by side, the column 300 px wide, the tool strip's labels gone.
	Medium,
	/// 480 to 639 px: stacked under tabs, with the footer pinned at the bottom of the window.
	Stacked,
}

impl Layout {
	/// The layout for a window `width` logical pixels wide.
	pub fn for_width(width: f32) -> Layout {
		if width >= WIDE_FROM {
			Layout::Wide
		} else if width >= MEDIUM_FROM {
			Layout::Medium
		} else {
			Layout::Stacked
		}
	}

	/// The settings column's width, or `None` when it fills the window.
	pub fn column_width(self) -> Option<f32> {
		match self {
			Layout::Wide => Some(340.0),
			Layout::Medium => Some(300.0),
			Layout::Stacked => None,
		}
	}
}
