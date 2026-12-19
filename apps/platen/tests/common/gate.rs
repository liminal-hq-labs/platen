// A backend whose scans can be held at the gate, so a test can look at a job that has begun and has no rows yet.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Wraps the mock backend. While the [`Gate`] is closed, a device's `start` waits (on a condition variable, never a sleep), so
//! the scanner has been asked to scan and has said nothing yet. Open the gate, or drop its [`Hold`], to let it go. Nothing here
//! touches a real scanner.

use std::sync::{Arc, Condvar, Mutex, PoisonError};

use platen_backend::{Backend, Device, DeviceInfo, MockBackend, ScanStream, SetOutcome};
use platen_core::{Capabilities, DeviceId, OptionId, OptionValue, ScanError, ScanRequest};

/// Shared between the test and the wrapped backend's thread.
#[derive(Clone, Default)]
pub struct Gate(Arc<(Mutex<bool>, Condvar)>);

impl Gate {
	/// An open gate.
	pub fn new() -> Gate {
		Gate::default()
	}

	/// From now on a `start` waits. The returned guard opens the gate when dropped, so a failing test never leaves the
	/// backend thread waiting (the window's drop joins it).
	pub fn close(&self) -> Hold {
		*self.0.0.lock().unwrap_or_else(PoisonError::into_inner) = true;
		Hold(self.clone())
	}

	/// Lets every waiting `start` go.
	pub fn open(&self) {
		*self.0.0.lock().unwrap_or_else(PoisonError::into_inner) = false;
		self.0.1.notify_all();
	}

	fn wait(&self) {
		let mut closed = self.0.0.lock().unwrap_or_else(PoisonError::into_inner);
		while *closed {
			closed = self
				.0
				.1
				.wait(closed)
				.unwrap_or_else(PoisonError::into_inner);
		}
	}
}

/// Opens its gate when dropped.
pub struct Hold(Gate);

impl Drop for Hold {
	fn drop(&mut self) {
		self.0.open();
	}
}

/// The mock backend behind a gate.
pub struct Gated(pub MockBackend, pub Gate);

impl Backend for Gated {
	fn id(&self) -> &'static str {
		self.0.id()
	}

	fn discover(&mut self) -> Result<Vec<DeviceInfo>, ScanError> {
		self.0.discover()
	}

	fn open(&mut self, device: &DeviceId) -> Result<Box<dyn Device>, ScanError> {
		Ok(Box::new(GatedDevice(self.0.open(device)?, self.1.clone())))
	}
}

struct GatedDevice(Box<dyn Device>, Gate);

impl Device for GatedDevice {
	fn capabilities(&mut self) -> Result<Capabilities, ScanError> {
		self.0.capabilities()
	}

	fn set(&mut self, option: &OptionId, value: OptionValue) -> Result<SetOutcome, ScanError> {
		self.0.set(option, value)
	}

	fn set_auto(&mut self, option: &OptionId) -> Result<SetOutcome, ScanError> {
		self.0.set_auto(option)
	}

	fn start<'a>(
		&'a mut self,
		request: &ScanRequest,
	) -> Result<Box<dyn ScanStream + 'a>, ScanError> {
		self.1.wait();
		self.0.start(request)
	}
}
