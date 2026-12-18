// The preview's keyboard shortcuts that work wherever the focus is.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The shortcuts of `docs/ui.md`, "Keyboard", that act on the preview and its selections. They are added to the window's
//! table. The keys that only make sense inside the viewer (arrows, Alt+arrows, Tab, Space, Delete, Backspace, Enter) are
//! the viewer's own and need no binding here, so they never reach a text field.

use lintel_widgets::shortcuts::{NamedKey, Shortcut, ShortcutKey, Shortcuts};

use super::CanvasMsg;
use crate::msg::{Msg, Section};
use crate::render::{AdjustMsg, AdjustTarget};

/// A message to the preview pane.
fn pane(message: CanvasMsg) -> Msg {
	Msg::Canvas(message)
}

/// Ctrl+N: add a selection.
pub fn add_key() -> Shortcut {
	Shortcut::ctrl('n')
}

/// Ctrl+Shift+D: duplicate the selection.
pub fn duplicate_key() -> Shortcut {
	Shortcut::ctrl('d').with_shift()
}

/// The key held to compare with the unadjusted picture.
pub fn before_key() -> Shortcut {
	Shortcut::plain(ShortcutKey::Char('\\'))
}

/// `table` with the preview's shortcuts added.
pub fn with_preview_keys(table: Shortcuts<Msg>) -> Shortcuts<Msg> {
	table
		.bind(add_key(), pane(CanvasMsg::Add))
		.bind(duplicate_key(), pane(CanvasMsg::Duplicate))
		.bind(
			Shortcut::ctrl('d'),
			Msg::Detect(super::detect::DetectMsg::Run),
		)
		.bind(Shortcut::ctrl('a'), pane(CanvasMsg::SelectAll))
		.bind(Shortcut::ctrl('z'), pane(CanvasMsg::Undo))
		.bind(Shortcut::ctrl('['), pane(CanvasMsg::Turn(false)))
		.bind(Shortcut::ctrl(']'), pane(CanvasMsg::Turn(true)))
		.bind(Shortcut::ctrl('='), pane(CanvasMsg::ZoomIn))
		.bind(Shortcut::ctrl('+'), pane(CanvasMsg::ZoomIn))
		.bind(Shortcut::ctrl('-'), pane(CanvasMsg::ZoomOut))
		.bind(Shortcut::ctrl('0'), pane(CanvasMsg::ZoomFit))
		.bind(Shortcut::ctrl('1'), pane(CanvasMsg::ZoomActual))
		.bind(Shortcut::ctrl('2'), pane(CanvasMsg::ZoomSelection))
		.bind(Shortcut::named(NamedKey::Escape), pane(CanvasMsg::Escape))
		.bind_hold(
			before_key(),
			Msg::Adjust(AdjustMsg::Before(true)),
			Msg::Adjust(AdjustMsg::Before(false)),
		)
		.bind(
			Shortcut::ctrl('u'),
			Msg::Adjust(AdjustMsg::ToggleAuto(AdjustTarget::Active)),
		)
		.bind(
			Shortcut::ctrl('u').with_shift(),
			Msg::Adjust(AdjustMsg::ResetToAuto(AdjustTarget::Active)),
		)
		.bind(Shortcut::ctrl('c').with_alt(), Msg::Adjust(AdjustMsg::Copy))
		.bind(
			Shortcut::ctrl('v').with_alt(),
			Msg::Adjust(AdjustMsg::Paste),
		)
		.bind(
			Shortcut::ctrl('l').with_shift(),
			Msg::Adjust(AdjustMsg::CopyToAll),
		)
		.bind(Shortcut::ctrl('j'), Msg::OpenSection(Section::Adjustments))
}
