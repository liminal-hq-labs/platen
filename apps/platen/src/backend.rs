// The app's end of the backend thread: the stream sink, the hand-off of the started thread and the error mapping.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Starting the [`BackendThread`] and listening to it (PLT-6, PLT-400). The thread belongs to the app's model; `App::started`
//! builds the backend on a pool thread and hands the started thread back as a message. Its events come back as [`Msg`]s on
//! the UI thread through a Lintel stream. Nothing here names a SANE type: the app sees only `platen-backend`'s traits (PLT-4).

use std::sync::{Arc, Mutex, PoisonError};

use lintel_core::exec::{Busy, Sender};
use lintel_core::task::Task;
use platen_backend::{Backend, BackendEvent, BackendThread, DeviceInfo, EventSink};
use platen_core::ScanError;

use crate::job::route::Router;
use crate::msg::Msg;
use crate::settings::Notice;

/// What makes the backend when the window opens. A function, because a backend is not `Clone` and must be built on the thread
/// that will own it.
pub type Factory = Box<dyn FnOnce() -> Box<dyn Backend> + Send>;

/// Sends the backend thread's events down a Lintel channel, which the app reads as a stream (PLT-400), and tells the runtime
/// when the thread has commands to work through: a guard is held from the moment a command is queued until its events are
/// all sent, so the runtime is not settled while a discovery, an open or a preview runs, and is while the thread waits.
pub struct StreamSink {
	events: Sender<Msg>,
	router: Router,
	held: Mutex<Vec<Busy>>,
}

impl StreamSink {
	/// A sink over `events`; `router` takes a running scan's rows before they reach the stream (PLT-430).
	pub fn new(events: Sender<Msg>, router: Router) -> StreamSink {
		StreamSink {
			events,
			router,
			held: Mutex::new(Vec::new()),
		}
	}
}

impl EventSink for StreamSink {
	fn send(&self, event: BackendEvent) {
		let _ = self.events.send(self.router.route(event));
	}

	fn busy(&self) {
		let guard = self.events.busy();
		self.held
			.lock()
			.unwrap_or_else(PoisonError::into_inner)
			.push(guard);
	}

	fn idle(&self) {
		let guard = self
			.held
			.lock()
			.unwrap_or_else(PoisonError::into_inner)
			.pop();
		drop(guard);
	}
}

/// A started [`BackendThread`] in transit from the task that made it to the app's model. A message must be `Clone`, so the
/// thread waits in a shared slot and the model takes it out.
#[derive(Clone)]
pub struct Handoff(Arc<Mutex<Option<BackendThread>>>);

impl Handoff {
	/// Wraps a started thread.
	pub fn new(thread: BackendThread) -> Handoff {
		Handoff(Arc::new(Mutex::new(Some(thread))))
	}

	/// Takes the thread out; `None` when it has already been taken.
	pub fn take(&self) -> Option<BackendThread> {
		self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
	}
}

impl std::fmt::Debug for Handoff {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.write_str("Handoff")
	}
}

/// The tasks that start the backend: a stream of its events, and a blocking job that builds the backend from `factory`,
/// starts the thread over the stream's channel and hands it to the model. Called from `App::started`.
pub fn start(factory: Factory, router: Router) -> Task<Msg> {
	let (events, stream) = lintel_core::exec::channel::<Msg>();
	let sink = StreamSink::new(events, router);
	let events = Task::stream(stream).label("backend events");
	let start = Task::blocking(move |_| {
		let thread = BackendThread::spawn(factory(), sink);
		Msg::BackendStarted(Handoff::new(thread))
	})
	.label("backend start");
	events.and(start)
}

/// Which backend the person asked for: `PLATEN_BACKEND` or `--backend` (PLT-190).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum Choice {
	/// The mock scanners, no hardware.
	Mock,
	/// SANE through libsane, whatever is configured in its `dll.conf`.
	Sane,
	/// SANE when libsane loads, otherwise the mock scanners, said so in the status bar.
	#[default]
	Auto,
}

impl Choice {
	/// Reads `mock`, `sane` or `auto` (any case, spaces around ignored).
	pub fn parse(text: &str) -> Result<Choice, String> {
		match text.trim().to_ascii_lowercase().as_str() {
			"mock" => Ok(Choice::Mock),
			"sane" => Ok(Choice::Sane),
			"auto" | "" => Ok(Choice::Auto),
			other => Err(format!(
				"{other:?} is not a backend; use mock, sane or auto"
			)),
		}
	}
}

/// The backend a [`Choice`] comes to once it is known whether libsane loads.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Kind {
	/// The mock scanners; `demo` when they stand in for a scanning system that is not installed.
	Mock {
		/// `auto` found no libsane.
		demo: bool,
	},
	/// SANE; a missing libsane then shows as the "No scanning system" state, as the person asked for it by name.
	Sane,
}

/// What `choice` comes to. `sane_present` is only asked for by `auto`.
pub fn resolve(choice: Choice, sane_present: impl FnOnce() -> bool) -> Kind {
	match choice {
		Choice::Mock => Kind::Mock { demo: false },
		Choice::Sane => Kind::Sane,
		Choice::Auto if sane_present() => Kind::Sane,
		Choice::Auto => Kind::Mock { demo: true },
	}
}

/// A scanner's name as the dropdown shows it: the maker and the model, unless the model already starts with the maker.
pub fn display_name(info: &DeviceInfo) -> String {
	let (vendor, model) = (info.vendor.trim(), info.model.trim());
	if vendor.is_empty() || model.to_lowercase().starts_with(&vendor.to_lowercase()) {
		model.to_string()
	} else {
		format!("{vendor} {model}")
	}
}

/// What the scanner's state is, for the dot, the word beside it and the preview pane's panel (PLT-170).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum State {
	/// No scanner is open and none was found (or the search has not started).
	None,
	/// A search for scanners is running and nothing is open.
	Searching,
	/// A scanner is being opened.
	Opening,
	/// A scanner is open and ready.
	Ready,
	/// Another program has it.
	Busy,
	/// It did not answer when opened.
	Offline,
	/// It answered before and does not now, or it left the list: unplugged, switched off.
	Lost,
	/// The system did not let Platen use it.
	Denied,
	/// Opening it failed in some other way.
	Failed,
	/// The scanning system (libsane) is not installed.
	NoSystem,
}

/// The notice and the state an error from the backend leads to, given the state it arrived in. A state of `None` in the
/// answer means the state stays as it was (a refused value is not a lost scanner).
pub fn explain(error: &ScanError, now: State) -> (Notice, Option<State>) {
	let settling = matches!(now, State::Opening | State::Searching);
	match error {
		ScanError::NoBackend { .. } => (Notice::Problem, Some(State::NoSystem)),
		ScanError::Busy if now != State::Ready => (Notice::Busy, Some(State::Busy)),
		ScanError::Busy => (Notice::Busy, None),
		// A scanner that was ready and now says nothing was lost mid-use; one that never opened is not responding.
		// SANE has no "unplugged" status: a scanner pulled from its port answers `IO_ERROR` to the next call, which the
		// backend maps to `Io` once it has been read from (PLT-93), so an I/O error while Ready is a lost scanner too (PLT-192).
		ScanError::Offline | ScanError::NoDevices | ScanError::Io { .. } if now == State::Ready => {
			(Notice::Offline, Some(State::Lost))
		}
		ScanError::Offline | ScanError::NoDevices if settling => {
			(Notice::Offline, Some(State::Offline))
		}
		ScanError::AccessDenied if now != State::Ready => {
			(Notice::AccessDenied, Some(State::Denied))
		}
		ScanError::AccessDenied => (Notice::AccessDenied, None),
		ScanError::InvalidValue { .. } | ScanError::Unsupported { .. } => (Notice::Rejected, None),
		_ if settling => (Notice::Problem, Some(State::Failed)),
		_ => (Notice::Problem, None),
	}
}
