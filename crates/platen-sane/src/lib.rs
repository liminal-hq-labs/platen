// The `platen-sane` crate.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The SANE backend: a thin FFI over `libsane.so.1`, loaded at run time. The only crate that may use `unsafe`.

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
