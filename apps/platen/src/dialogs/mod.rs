// The app's dialog windows.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The dialogs Platen opens as windows of their own (Lintel's dialog windows block the main window while they are open).
//! Each is a small app of its own that tells the main window what changed through a sink, so the change applies at once.

pub mod about;
pub mod jam;
pub mod manage_presets;
pub mod preferences;
pub mod save_preset;
pub mod shortcuts;

use lintel_core::app::App;
use lintel_core::appearance::Appearance;
use lintel_core::task::Task;
use lintel_widgets::dialog::DialogAnswer;

use crate::app::Platen;
use crate::msg::Msg;

/// Opens a dialog window that answers nothing (Keyboard shortcuts, About): `make` builds its app in the new window, which
/// starts with the focus on the button called `focus`. Without a shell (a headless session, the tests) nothing opens.
pub(crate) fn open_plain<A: App>(
	app: &Platen,
	size: (f64, f64),
	focus: Option<String>,
	make: impl FnOnce() -> A + Send + 'static,
) -> Task<Msg> {
	let Some(shell) = app.shell.get().cloned() else {
		return Task::none();
	};
	let Ok(theme) = app.theme_now() else {
		return Task::none();
	};
	Task::spawn(move |_proxy| {
		use lintel_shell::dialog_window::{AnswerSlot, DialogWindow, open};
		let window = DialogWindow::new(size).focus_on(focus);
		let slot = AnswerSlot::new(|_: DialogAnswer| {});
		open(
			&shell,
			window,
			theme,
			crate::text::ShellText::new,
			slot.clone(),
			DialogAnswer::Dismissed,
			move |_slot| make(),
		);
	})
}

/// The tallest a dialog window grows to with the text, in logical pixels (a dialog already taller keeps its own height).
const TALLEST: f64 = 860.0;

/// A dialog window's size at the system's text scale: its width and height grow with the text so the controls keep their
/// room, the height never past a screen's worth. A dialog that cannot show all it holds then scrolls (PLT-343).
pub fn scaled(size: (f64, f64), scale: f32) -> (f64, f64) {
	let scale = f64::from(scale.max(1.0));
	(size.0 * scale, (size.1 * scale).min(TALLEST.max(size.1)))
}

/// What a dialog needs of the system's appearance: the text scale, 1.0 and up.
pub fn text_scale_of(appearance: &Appearance) -> f32 {
	appearance.clamped_text_scale().max(1.0)
}

/// The width of a dialog's content: the window's less the dialog's own padding.
pub fn body_width(size: (f64, f64), scale: f32) -> f32 {
	(scaled(size, scale).0 - 40.0) as f32
}
