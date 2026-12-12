// The `platen-sane` crate.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The SANE backend: a thin FFI over `libsane.so.1`, loaded at run time with `libloading` (PLT-5)
//! and never bundled. The only crate that may use `unsafe`, and only in [`ffi`].
//!
//! [`SaneBackend`] implements `platen_backend::Backend`. Everything it knows about libsane goes
//! through the [`api::SaneLib`] trait, so tests run the whole backend against a fake with no
//! library and no scanner. [`mapping`] turns option descriptors into `platen_core::Capabilities`,
//! [`group`] applies the one-row-per-scanner rule (PLT-25), and [`geometry`] orders the writes of
//! the scan area.

pub mod api;
mod backend;
mod classify;
mod ffi;
pub mod fixtures;
pub mod geometry;
pub mod group;
pub mod mapping;
mod status;
mod stream;

pub use backend::{SaneBackend, page_params_text};
pub use classify::{classify_mode, classify_source};
pub use status::{Context, to_error};

/// The crate's name, which the smoke test checks.
pub const CRATE_NAME: &str = "platen-sane";

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn crate_is_wired_into_the_workspace() {
		assert_eq!(CRATE_NAME, env!("CARGO_PKG_NAME"));
	}
}
