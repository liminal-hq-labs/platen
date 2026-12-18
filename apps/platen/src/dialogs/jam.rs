// The jam dialog: a page is stuck in the feeder.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! "A page is stuck in the feeder." (`docs/ui.md`, error table, `FeederJam`). The job needs a decision, so it is a dialog and
//! not a toast: Continue (the default, once the jam is cleared), Save what is scanned, or Discard. Escape and the title bar's
//! Close stop scanning and keep the pages for Save or Discard in the strip, as Cancel does (PLT-285). It is Lintel's message
//! dialog with three buttons, in a window of its own that blocks the main window.

use std::sync::Arc;

use lintel_core::task::Task;
use lintel_widgets::button::ButtonVariant;
use lintel_widgets::dialog::{DialogAnswer, DialogButton, DialogSpec, MessageDialog};

use crate::app::Platen;
use crate::i18n::{keys, t, ui};
use crate::job::feeder::JamAnswer;
use crate::msg::Msg;

/// The id of the Continue button.
pub const CONTINUE: u32 = 10;
/// The id of the Save what is scanned button.
pub const SAVE: u32 = 11;
/// The id of the Discard button.
pub const DISCARD: u32 = 12;

/// The window's logical size.
pub const SIZE: (f64, f64) = (520.0, 230.0);

/// The dialog for a jam after `pages` pages were scanned.
pub fn spec(pages: u32) -> DialogSpec {
	spec_at(pages, 1.0)
}

/// The dialog at the system's text scale: the window grows with the text.
pub fn spec_at(pages: u32, scale: f32) -> DialogSpec {
	let detail = match pages {
		0 => ui(keys::PLATEN_DIALOG_JAM_DETAIL_NONE),
		1 => ui(keys::PLATEN_DIALOG_JAM_DETAIL_ONE),
		n => t(keys::PLATEN_DIALOG_JAM_DETAIL).arg("n", n).ui(),
	};
	DialogSpec::custom(ui(keys::PLATEN_DIALOG_JAM_TITLE))
		.message(ui(keys::PLATEN_DIALOG_JAM_MESSAGE))
		.detail(detail)
		.button(DialogButton::new(
			DISCARD,
			ui(keys::PLATEN_DIALOG_JAM_DISCARD),
		))
		.button(DialogButton::new(SAVE, ui(keys::PLATEN_DIALOG_JAM_SAVE)))
		.button(
			DialogButton::new(CONTINUE, ui(keys::PLATEN_DIALOG_JAM_CONTINUE))
				.variant(ButtonVariant::Primary),
		)
		.default_button(CONTINUE)
		.size(super::scaled(SIZE, scale))
}

/// What a dialog answer means to the job.
pub fn meaning(answer: DialogAnswer) -> JamAnswer {
	match answer {
		DialogAnswer::Button(CONTINUE) => JamAnswer::Continue,
		DialogAnswer::Button(SAVE) => JamAnswer::Save,
		DialogAnswer::Button(DISCARD) => JamAnswer::Discard,
		_ => JamAnswer::Dismissed,
	}
}

/// Opens the dialog in a window of its own, when the app has a shell to open it with. Without one (a headless session) the
/// question waits in the model and `Msg::Jam` answers it.
pub fn open(app: &Platen, pages: u32) -> Task<Msg> {
	let Some(shell) = app.shell.get().cloned() else {
		return Task::none();
	};
	let Ok(theme) = app.theme_now() else {
		return Task::none();
	};
	let spec = spec_at(pages, app.text_scale());
	Task::spawn(move |proxy| {
		use lintel_shell::dialog_window::{AnswerSlot, DialogWindow, open};
		let slot = AnswerSlot::new(move |answer: DialogAnswer| {
			proxy.send(Msg::Jam(meaning(answer)));
		});
		let window = DialogWindow::new(spec.window_size());
		open(
			&shell,
			window,
			theme,
			crate::text::ShellText::new,
			slot.clone(),
			DialogAnswer::Dismissed,
			move |slot| {
				MessageDialog::new(
					spec,
					crate::view::STYLE,
					Arc::new(move |answer| {
						slot.send(answer);
					}),
				)
			},
		);
	})
}
