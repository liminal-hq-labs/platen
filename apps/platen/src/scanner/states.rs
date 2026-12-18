// What each scanner state says and offers.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! One table for the scanner's states (PLT-170): the word in the status bar, the dot, the title and help the preview pane
//! shows when there is no scanner to preview with, the actions that go with it, and what a screen reader is told when the
//! state arrives. The views only draw what this says.

use std::time::Duration;

use lintel_core::exec::AbortOnDrop;
use lintel_core::task::Task;
use lintel_i18n::UiText;

use crate::app::Platen;

use crate::backend::State;
use crate::i18n::{Key, keys, t, ui};
use crate::msg::Msg;
use crate::view::parts::Dot;

/// A button on a state's panel.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Action {
	/// Open the scanner again, or search again when none is chosen.
	TryAgain,
	/// Search for scanners.
	SearchAgain,
	/// Open the Choose Scanner dialog.
	Choose,
}

impl Action {
	/// The button's text.
	pub fn label(self) -> UiText {
		ui(match self {
			Action::TryAgain => keys::PLATEN_STATE_ACTION_TRY_AGAIN,
			Action::SearchAgain => keys::PLATEN_STATE_ACTION_SEARCH_AGAIN,
			Action::Choose => keys::PLATEN_SCANNER_CHOOSE,
		})
	}

	/// What pressing it sends.
	pub fn message(self) -> Msg {
		match self {
			Action::TryAgain => Msg::Retry,
			Action::SearchAgain => Msg::Refresh,
			Action::Choose => Msg::ChooseScanner,
		}
	}
}

/// What the preview pane says in a state with no scanner to use.
#[derive(Copy, Clone, Debug)]
pub struct Panel {
	/// The headline; it names the scanner where it takes `{scanner}`.
	pub title: Key,
	/// The line of help under it.
	pub body: Option<Key>,
	/// The buttons, in order.
	pub actions: &'static [Action],
}

/// The panel for `state`, or `None` when the scanner is ready and the preview shows.
pub fn panel(state: State) -> Option<Panel> {
	let panel = |title, body, actions| Panel {
		title,
		body: Some(body),
		actions,
	};
	Some(match state {
		State::Ready => return None,
		State::Searching => Panel {
			title: keys::PLATEN_STATE_SEARCHING_TITLE,
			body: Some(keys::PLATEN_STATE_SEARCHING_BODY),
			actions: &[],
		},
		State::Opening => Panel {
			title: keys::PLATEN_STATE_OPENING_TITLE,
			body: None,
			actions: &[],
		},
		State::None => panel(
			keys::PLATEN_STATE_NONE_TITLE,
			keys::PLATEN_STATE_NONE_BODY,
			&[Action::SearchAgain, Action::Choose],
		),
		State::NoSystem => panel(
			keys::PLATEN_STATE_NO_SYSTEM_TITLE,
			keys::PLATEN_STATE_NO_SYSTEM_BODY,
			&[Action::TryAgain],
		),
		State::Busy => panel(
			keys::PLATEN_STATE_BUSY_TITLE,
			keys::PLATEN_STATE_BUSY_BODY,
			&[Action::TryAgain, Action::Choose],
		),
		State::Offline => panel(
			keys::PLATEN_STATE_OFFLINE_TITLE,
			keys::PLATEN_STATE_OFFLINE_BODY,
			&[Action::TryAgain, Action::Choose],
		),
		State::Lost => panel(
			keys::PLATEN_STATE_LOST_TITLE,
			keys::PLATEN_STATE_LOST_BODY,
			&[Action::TryAgain, Action::Choose],
		),
		State::Denied => panel(
			keys::PLATEN_STATE_DENIED_TITLE,
			keys::PLATEN_STATE_DENIED_BODY,
			&[Action::TryAgain, Action::Choose],
		),
		State::Failed => panel(
			keys::PLATEN_STATE_FAILED_TITLE,
			keys::PLATEN_STATE_FAILED_BODY,
			&[Action::TryAgain, Action::Choose],
		),
	})
}

/// The word beside the status dot.
pub fn word(state: State) -> Key {
	match state {
		State::Ready => keys::PLATEN_SCANNER_STATUS_READY,
		State::Busy => keys::PLATEN_SCANNER_STATUS_BUSY,
		State::Offline => keys::PLATEN_SCANNER_STATUS_OFFLINE,
		State::Opening => keys::PLATEN_SCANNER_STATUS_OPENING,
		State::None => keys::PLATEN_SCANNER_STATUS_NONE,
		State::Searching => keys::PLATEN_SCANNER_STATUS_SEARCHING,
		State::NoSystem => keys::PLATEN_SCANNER_STATUS_NO_SYSTEM,
		State::Denied => keys::PLATEN_SCANNER_STATUS_DENIED,
		State::Failed => keys::PLATEN_SCANNER_STATUS_FAILED,
		State::Lost => keys::PLATEN_SCANNER_STATUS_LOST,
	}
}

/// The dot: green for ready, amber while something is happening or the scanner is busy, red when it cannot be used, muted
/// when there is nothing to use. It is always drawn with its word.
pub fn dot(state: State) -> Dot {
	match state {
		State::Ready => Dot::Ready,
		State::Busy | State::Opening | State::Searching => Dot::Busy,
		State::Offline | State::Lost | State::Denied | State::Failed | State::NoSystem => {
			Dot::Offline
		}
		State::None => Dot::Idle,
	}
}

/// The panel's title with the scanner's name in it.
pub fn title(panel: &Panel, scanner: &str) -> UiText {
	t(panel.title).arg("scanner", scanner).ui()
}

/// What a screen reader is told when the state arrives (a polite announcement). Ready says so; every other state says its
/// own headline.
pub fn announcement(state: State, scanner: &str) -> Option<UiText> {
	if state == State::Ready {
		return Some(
			t(keys::PLATEN_STATE_ANNOUNCE_READY)
				.arg("scanner", scanner)
				.ui(),
		);
	}
	panel(state).map(|panel| title(&panel, scanner))
}

/// How long a scanner takes to open before the window says how long it has waited.
pub const WAITED_AFTER_SECS: u64 = 5;

/// How long the scanner being opened has been waited for, counted by a one-second timer that runs only while the state is
/// Opening (PLT-413). An `open` on a network scanner can hold the backend's one thread for half a minute and SANE cannot be
/// interrupted (PLT-6), so the window says so instead of showing the same words.
#[derive(Default)]
pub struct OpeningWait {
	/// Whole seconds waited so far.
	secs: u64,
	/// The running timer; dropping it stops it.
	timer: Option<AbortOnDrop>,
}

impl OpeningWait {
	/// Whole seconds waited so far (0 when no scanner is being opened).
	pub fn secs(&self) -> u64 {
		self.secs
	}

	fn tick() -> (Task<Msg>, AbortOnDrop) {
		let (task, handle) = Task::after(Duration::from_secs(1), Msg::OpeningTick)
			.keyed("opening")
			.label("opening")
			.with_handle();
		(task, handle.abort_on_drop())
	}
}

/// "Still connecting… 12 s" once the wait has passed [`WAITED_AFTER_SECS`] seconds.
pub fn waited(app: &Platen) -> Option<UiText> {
	(app.state == State::Opening && app.opening.secs >= WAITED_AFTER_SECS).then(|| {
		t(keys::PLATEN_STATE_OPENING_WAITED)
			.arg("seconds", app.opening.secs)
			.ui()
	})
}

impl Platen {
	/// Starts the one-second timer when a scanner begins to open and stops it when it no longer does. Called at the end of
	/// every `update`.
	pub(crate) fn opening_after_update(&mut self) -> Task<Msg> {
		if self.state != State::Opening {
			self.opening = OpeningWait::default();
			return Task::none();
		}
		if self.opening.timer.is_some() {
			return Task::none();
		}
		let (task, guard) = OpeningWait::tick();
		self.opening.timer = Some(guard);
		task
	}

	/// A second has passed.
	pub(crate) fn opening_tick(&mut self) -> Task<Msg> {
		if self.state != State::Opening {
			return Task::none();
		}
		self.opening.secs += 1;
		let (task, guard) = OpeningWait::tick();
		self.opening.timer = Some(guard);
		task
	}
}
