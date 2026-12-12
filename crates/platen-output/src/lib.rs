// The `platen-output` crate.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Output: naming, destinations and the JPEG, PNG, TIFF and PDF encoders. No UI, no scanner dependency.

/// The crate's name, which the smoke test checks.
pub const CRATE_NAME: &str = "platen-output";

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn crate_is_wired_into_the_workspace() {
		assert_eq!(CRATE_NAME, env!("CARGO_PKG_NAME"));
	}
}
