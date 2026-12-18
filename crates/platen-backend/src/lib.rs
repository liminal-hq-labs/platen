// The `platen-backend` crate.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The `Backend`, `Device` and `ScanStream` traits, the backend thread, and the mock backend.
//!
//! Nothing outside a backend crate names a SANE type: the app and the tests see only these
//! traits (`docs/architecture.md`).

pub mod contract;
mod mock;
mod thread;
mod traits;

pub use mock::{
	Fault, MOCK_FILM, MOCK_FLATBED, MOCK_OFFICE, MockBackend, MockControl, MockOptions,
};
pub use thread::{
	BackendCommand, BackendEvent, BackendThread, EventSink, JobKind, ROWS_PER_SECOND, ScanJob,
};
pub use traits::{Backend, Device, DeviceInfo, DeviceKind, MAX_READ_BYTES, ScanStream, SetOutcome};

/// The crate's name, which the smoke test checks.
pub const CRATE_NAME: &str = "platen-backend";

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn crate_is_wired_into_the_workspace() {
		assert_eq!(CRATE_NAME, env!("CARGO_PKG_NAME"));
	}
}
