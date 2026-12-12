// The `platen-core` crate.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The scan model: capabilities, settings, geometry and errors. No UI, no scanner dependency.

/// The crate's name, which the smoke test checks.
pub const CRATE_NAME: &str = "platen-core";

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn crate_is_wired_into_the_workspace() {
		assert_eq!(CRATE_NAME, env!("CARGO_PKG_NAME"));
	}
}
