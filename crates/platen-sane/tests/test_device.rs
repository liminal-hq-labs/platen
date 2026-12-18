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

/// One page of the `test` device: everything the app needs of a page, as plain numbers.
fn page(
	device: &mut dyn platen_backend::Device,
	settings: &ScanSettings,
	caps: &platen_core::Capabilities,
) -> Result<(platen_core::PageParams, usize), platen_core::ScanError> {
	let request = settings.request(caps, false).expect("a valid request");
	let mut stream = device.start(&request)?;
	let params = stream.params();
	let mut data = Vec::new();
	while stream.read_rows(&mut data, 50)? > 0 {}
	assert_eq!(data.len() % params.bytes_per_row(), 0);
	Ok((params, data.len() / params.bytes_per_row()))
}

#[test]
fn the_test_devices_read_failures_map_to_the_errors_the_app_has_states_for() {
	use platen_core::ScanError;
	if !enabled() {
		return;
	}
	let mut backend = SaneBackend::new();
	let id = backend.discover().unwrap().remove(0).id;
	let mut device = backend.open(&id).unwrap();
	let caps = device.capabilities().unwrap();
	let mut settings = ScanSettings::defaults_for(&caps);
	settings.resolution = 50;
	let (settings, _) = settings.validated(&caps);
	type Expected = fn(&ScanError) -> bool;
	let cases: [(&str, Expected); 7] = [
		("SANE_STATUS_IO_ERROR", |e| {
			matches!(e, ScanError::Io { .. })
		}),
		("SANE_STATUS_DEVICE_BUSY", |e| matches!(e, ScanError::Busy)),
		("SANE_STATUS_COVER_OPEN", |e| {
			matches!(e, ScanError::CoverOpen)
		}),
		("SANE_STATUS_JAMMED", |e| matches!(e, ScanError::FeederJam)),
		("SANE_STATUS_NO_DOCS", |e| {
			matches!(e, ScanError::FeederEmpty)
		}),
		("SANE_STATUS_ACCESS_DENIED", |e| {
			matches!(e, ScanError::AccessDenied)
		}),
		("SANE_STATUS_NO_MEM", |e| {
			matches!(e, ScanError::OutOfMemory)
		}),
	];
	for (status, expected) in cases {
		device
			.set(
				&"read-return-value".into(),
				OptionValue::Text(status.into()),
			)
			.unwrap();
		let error = page(device.as_mut(), &settings, &caps).expect_err(status);
		assert!(expected(&error), "{status} came out as {error:?}");
	}
	// Cancelled mid-page is `Cancelled`, which the app treats as the person's own cancel.
	device
		.set(
			&"read-return-value".into(),
			OptionValue::Text("SANE_STATUS_CANCELLED".into()),
		)
		.unwrap();
	assert_eq!(
		page(device.as_mut(), &settings, &caps).unwrap_err(),
		ScanError::Cancelled
	);
	// After every failure the device is still usable: put the value back and read a whole page.
	device
		.set(
			&"read-return-value".into(),
			OptionValue::Text("Default".into()),
		)
		.unwrap();
	let (params, rows) = page(device.as_mut(), &settings, &caps).unwrap();
	assert_eq!(Some(rows as u32), params.height);
	assert_eq!(backend.open_handles(), 1);
}

#[test]
fn switching_on_the_test_options_reloads_and_every_option_kind_reads_back() {
	if !enabled() {
		return;
	}
	let mut backend = SaneBackend::new();
	let id = backend.discover().unwrap().remove(0).id;
	let mut device = backend.open(&id).unwrap();
	let before = device.capabilities().unwrap();
	let active =
		|caps: &platen_core::Capabilities| caps.device_options.iter().filter(|o| o.active).count();
	let outcome = device
		.set(&"enable-test-options".into(), OptionValue::Bool(true))
		.unwrap();
	assert!(outcome.reload, "the device says the option list changed");
	let after = device.capabilities().unwrap();
	assert!(
		active(&after) > active(&before) + 10,
		"{} then {}",
		active(&before),
		active(&after)
	);
	// A range with a step: the device takes the nearest value it can and says so.
	let rounded = device
		.set(&"int-constraint-range".into(), OptionValue::Int(5))
		.unwrap();
	assert!(
		matches!(rounded.rounded, Some(OptionValue::Int(4 | 6))),
		"{rounded:?}"
	);
	// A word list picks from the list.
	let listed = device
		.set(&"int-constraint-word-list".into(), OptionValue::Int(40))
		.unwrap();
	assert!(
		matches!(listed.rounded, None | Some(OptionValue::Int(42))),
		"{listed:?}"
	);
	// A string from the list, and a refused one names its option.
	device
		.set(
			&"string-constraint-string-list".into(),
			OptionValue::Text("Second entry".into()),
		)
		.unwrap();
	match device.set(
		&"string-constraint-string-list".into(),
		OptionValue::Text("No such entry".into()),
	) {
		Err(platen_core::ScanError::InvalidValue { option }) => {
			assert_eq!(option.as_str(), "string-constraint-string-list")
		}
		other => panic!("a refused string should name its option: {other:?}"),
	}
	// The odd fixed range (-42.17 to 32768) is read as the device gives it.
	let fixed = after
		.device_options
		.iter()
		.find(|o| o.id.as_str() == "fixed-constraint-range")
		.unwrap();
	assert!(fixed.active && fixed.value.is_some(), "{fixed:?}");
	// A button is pressed with `true`.
	device
		.set(&"button".into(), OptionValue::Bool(true))
		.unwrap();
}

#[test]
fn the_test_device_sends_three_pass_colour_and_sixteen_bit_pages_whole() {
	if !enabled() {
		return;
	}
	let mut backend = SaneBackend::new();
	let id = backend.discover().unwrap().remove(0).id;
	let mut device = backend.open(&id).unwrap();
	// `three-pass` is inactive until the device is in a colour mode, and the app finds that out the same way: by setting the
	// mode (which re-reads the options) and then offering the option.
	device
		.set(&"mode".into(), OptionValue::Text("Color".into()))
		.unwrap();
	device
		.set(&"three-pass".into(), OptionValue::Bool(true))
		.unwrap();
	let caps = device.capabilities().unwrap();
	let mut settings = ScanSettings::defaults_for(&caps);
	settings.mode = ColourMode::Colour;
	settings.resolution = 50;
	let (settings, _) = settings.validated(&caps);
	let (params, rows) = page(device.as_mut(), &settings, &caps).unwrap();
	assert_eq!(
		Some(rows as u32),
		params.height,
		"three frames became one interleaved page"
	);
	assert_eq!(params.space.channels(), 3);
	if caps.sources[0].depths.contains(&16) {
		let mut deep = settings.clone();
		deep.depth = 16;
		let (deep, _) = deep.validated(&caps);
		let (params, _) = page(device.as_mut(), &deep, &caps).unwrap();
		assert_eq!(params.depth, 16);
	}
}
