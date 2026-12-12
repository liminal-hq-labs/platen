// The hardware test: options, one preview-resolution scan, one cancel. Gated, and NOT run by default.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! This test moves a real scanner. It does nothing unless `PLATEN_HW_TEST=1` and `PLATEN_HW_DEVICE`
//! (a SANE device name, for example `escl:http://192.168.1.184:80`) are both set, and it is also
//! `#[ignore]`, so it needs `--ignored` as well. Run it only when the owner says the glass is ready
//! (ORCH-8): it is compiled by every build and has never been run by the builder.

use platen_backend::Backend;
use platen_core::{ColourMode, ScanSettings};
use platen_sane::SaneBackend;

fn device_name() -> Option<String> {
	if std::env::var("PLATEN_HW_TEST").as_deref() != Ok("1") {
		return None;
	}
	std::env::var("PLATEN_HW_DEVICE")
		.ok()
		.filter(|d| !d.is_empty())
}

#[test]
#[ignore = "moves a real scanner: PLATEN_HW_TEST=1 PLATEN_HW_DEVICE=<name> cargo test -p platen-sane --test hardware -- --ignored"]
fn options_one_preview_scan_and_one_cancel() {
	let Some(name) = device_name() else {
		eprintln!("skipped: PLATEN_HW_TEST=1 and PLATEN_HW_DEVICE are not both set");
		return;
	};
	let mut backend = SaneBackend::new();
	let mut device = backend
		.open(&name.as_str().into())
		.expect("open the device");
	let caps = device.capabilities().expect("options").normalised();
	assert!(!caps.sources.is_empty());

	// One preview-resolution scan of the whole glass.
	let mut settings = ScanSettings::defaults_for(&caps);
	settings.mode = ColourMode::Colour;
	let (settings, _) = settings.validated(&caps);
	let request = settings.request(&caps, true).expect("a preview request");
	let mut stream = device.start(&request).expect("start");
	let params = stream.params();
	let mut data = Vec::new();
	while stream.read_rows(&mut data, 50).expect("read") > 0 {}
	assert_eq!(
		data.len(),
		params.bytes_per_row() * params.height.unwrap_or(0) as usize
	);
	drop(stream);

	// One cancel: start again, read one chunk, and stop.
	let mut stream = device.start(&request).expect("start again");
	let mut buf = Vec::new();
	stream.read_rows(&mut buf, 5).expect("first rows");
	stream.cancel();
	assert!(stream.read_rows(&mut buf, 5).is_err());
}
