// Quitting while a scan runs: ask, cancel, wait a little, then go.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! PLT-436 to PLT-438 (owner decision 52). Closing the window or choosing Quit during a job asks "Stop scanning and quit?"
//! first. On yes the job and the scanner are cancelled and the app waits at most [`QUIT_GRACE`] for the job to report; it then
//! quits whether or not it did, because a SANE call that never returns must not keep the process alive. The wait is a
//! `Task::after`, so the test harness moves it with `advance` and nothing sleeps.

use std::sync::Arc;
use std::time::Duration;

use lintel_core::task::{Command, Task};

use crate::app::Platen;
use crate::i18n::{keys, ui};
use crate::msg::Msg;

/// How long a quit waits for a cancelled job (owner decision 52).
pub const QUIT_GRACE: Duration = Duration::from_secs(2);

impl Platen {
	/// Quit was chosen, or the window's close button was pressed.
	pub(crate) fn request_quit(&mut self) -> Task<Msg> {
		if !self.job.busy() {
			self.quit = true;
			return Task::command(Command::Quit);
		}
		if self.quit_asking || self.quitting {
			return Task::none();
		}
		self.quit_asking = true;
		self.ask_about_quit()
	}

	/// The answer to the question: stop and quit, or carry on scanning.
	pub(crate) fn quit_answer(&mut self, yes: bool) -> Task<Msg> {
		if !std::mem::take(&mut self.quit_asking) || !yes {
			return Task::none();
		}
		if !self.job.busy() {
			// The job finished while the question was open.
			self.quit = true;
			return Task::command(Command::Quit);
		}
		self.quitting = true;
		self.cancel_job();
		if !self.job.busy() {
			// A jammed feeder that is told to stop holds its pages and has nothing running.
			self.quit = true;
			return Task::command(Command::Quit);
		}
		Task::after(QUIT_GRACE, Msg::QuitNow).keyed("quit-grace")
	}

	/// The grace ran out, or the job reported: go. A backend thread still inside a SANE call is let go of, since joining it
	/// would hold the process.
	pub(crate) fn quit_now(&mut self) -> Task<Msg> {
		if !self.quitting {
			return Task::none();
		}
		self.quit = true;
		if self.job.busy()
			&& let Some(thread) = self.thread.take()
		{
			std::mem::forget(thread);
		}
		Task::command(Command::Quit)
	}

	/// Opens the question in a window of its own, when there is a shell to open it with. Without one (a headless session) it
	/// waits in the model and `Msg::QuitAnswer` answers it.
	fn ask_about_quit(&self) -> Task<Msg> {
		use lintel_widgets::dialog::{DialogAnswer, DialogSpec, MessageDialog};
		let Some(shell) = self.shell.get().cloned() else {
			return Task::none();
		};
		let Ok(theme) = self.theme_now() else {
			return Task::none();
		};
		let spec = DialogSpec::confirm(
			ui(keys::PLATEN_JOB_QUIT_TITLE),
			ui(keys::PLATEN_JOB_QUIT_MESSAGE),
			ui(keys::PLATEN_JOB_QUIT_ACTION),
		);
		Task::spawn(move |proxy| {
			use lintel_shell::dialog_window::{AnswerSlot, DialogWindow, open};
			let slot = AnswerSlot::new(move |answer: DialogAnswer| {
				proxy.send(Msg::QuitAnswer(answer.confirmed()));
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
}
