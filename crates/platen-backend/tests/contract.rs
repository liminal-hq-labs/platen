// The backend contract run against the mock.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The backend contract, run against the mock.

use platen_backend::{MockBackend, contract};

#[test]
fn the_mock_passes_the_contract() {
	contract::run(MockBackend::new);
}
