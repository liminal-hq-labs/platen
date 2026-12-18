// The app's end of the backend thread: the proxy sink, the hand-off of the started thread and the error mapping.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Starting the [`BackendThread`] and listening to it (PLT-6). The thread belongs to the app's model; it is started from a
//! task so it can be given Lintel's [`Proxy`], which is how its events come back as [`Msg`]s on the UI thread. Nothing
//! here names a SANE type: the app sees only `platen-backend`'s traits (PLT-4).

use std::sync::{Arc, Mutex, PoisonError};

use lintel_core::proxy::Proxy;
use platen_backend::{Backend, BackendEvent, BackendThread, DeviceInfo, EventSink};
use platen_core::ScanError;

use crate::msg::Msg;
use crate::settings::Notice;

/// What makes the backend when the window opens. A function, because a backend is not `Clone` and must be built on the thread
/// that will own it.
pub type Factory = Box<dyn FnOnce() -> Box<dyn Backend> + Send>;

/// Sends the backend thread's events to the app through a proxy.
pub struct ProxySink(pub Proxy<Msg>);

impl EventSink for ProxySink {
	fn send(&self, event: BackendEvent) {
		self.0.send(Msg::Backend(event));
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

/// The task that starts the backend: it builds the backend, starts the thread over the proxy and hands it to the model.
pub fn start(factory: Factory, proxy: Proxy<Msg>) {
	let thread = BackendThread::spawn(factory(), ProxySink(proxy.clone()));
	proxy.send(Msg::BackendStarted(Handoff::new(thread)));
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
		ScanError::Offline | ScanError::NoDevices if now == State::Ready => {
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
