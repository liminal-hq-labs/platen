// The contract suite against sane-backends' own `test` device, through the real libsane.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Gated: `PLATEN_SANE_TEST=1`, and the SANE configuration must name only the `test` backend, for
//! example `SANE_CONFIG_DIR=<a folder whose dll.conf holds the single line "test">`. The `test`
//! device is software; it moves nothing. As a second guard the suite stops before opening anything
//! if discovery shows a device that is not a `test:` one.

use std::time::Instant;

use platen_backend::{Backend, contract};
use platen_core::{ColourMode, OptionValue, ScanSettings};
use platen_sane::SaneBackend;

fn enabled() -> bool {
	if std::env::var("PLATEN_SANE_TEST").as_deref() != Ok("1") {
		eprintln!("skipped: set PLATEN_SANE_TEST=1 (and SANE_CONFIG_DIR to a test-only dll.conf)");
		return false;
	}
	let mut backend = SaneBackend::new();
	let list = backend
		.discover()
		.expect("libsane is installed and answers");
	assert!(
		!list.is_empty() && list.iter().all(|d| d.id.0.starts_with("test:")),
		"refusing to run: discovery found something other than the test device: {list:?}"
	);
	true
}

#[test]
fn the_test_device_passes_the_contract() {
	if !enabled() {
		return;
	}
	contract::run(SaneBackend::new);
}

#[test]
fn the_test_device_lists_options_quickly_and_leaks_no_handle() {
	if !enabled() {
		return;
	}
	let mut backend = SaneBackend::new();
	let id = backend.discover().unwrap().remove(0).id;
	let mut device = backend.open(&id).unwrap();
	let start = Instant::now();
	let caps = device.capabilities().unwrap();
	let took = start.elapsed();
	assert!(took.as_millis() < 200, "listing took {took:?}");
	assert!(
		caps.device_options.len() > 10,
		"the test device has many options"
	);
	drop(device);
	for _ in 0..100 {
		let mut d = backend.open(&id).unwrap();
		d.capabilities().unwrap();
	}
	assert_eq!(backend.open_handles(), 0);
}

#[test]
fn the_test_device_sends_a_hand_scanner_page_of_unknown_height_and_lineart() {
	if !enabled() {
		return;
	}
	let mut backend = SaneBackend::new();
	let id = backend.discover().unwrap().remove(0).id;
	let mut device = backend.open(&id).unwrap();
	device
		.set(&"hand-scanner".into(), OptionValue::Bool(true))
		.unwrap();
	let caps = device.capabilities().unwrap();
	let mut settings = ScanSettings::defaults_for(&caps);
	settings.mode = ColourMode::Grey;
	settings.resolution = 50;
	let (settings, _) = settings.validated(&caps);
	let request = settings.request(&caps, false).unwrap();
	let mut stream = device.start(&request).unwrap();
	assert_eq!(stream.params().height, None, "lines == -1");
	let mut data = Vec::new();
	while stream.read_rows(&mut data, 20).unwrap() > 0 {}
	assert!(!data.is_empty());
	assert_eq!(data.len() % stream.params().bytes_per_row(), 0);
}
