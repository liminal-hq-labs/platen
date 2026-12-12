// The backend contract suite, public so every backend crate can run it.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The backend contract: one suite, generic over [`Backend`]. The mock passes it always;
//! `platen-sane` runs it against sane-backends' `test` device when asked (`PLATEN_SANE_TEST=1`).
//! It panics (with a message) on the first violation, like a test.

use crate::{Backend, Device};
use platen_core::{Capabilities, OptionId, OptionValue, ScanError, ScanSettings, ids};

/// Reads whole pages from a stream and checks the row arithmetic.
fn read_page(
	device: &mut dyn Device,
	caps: &Capabilities,
	settings: &ScanSettings,
	preview: bool,
) -> (platen_core::PageParams, Vec<u8>) {
	let request = settings.request(caps, preview).expect("request");
	let mut stream = device.start(&request).expect("start");
	let params = stream.params();
	assert!(params.is_valid(), "{params:?}");
	let mut data = Vec::new();
	loop {
		let n = stream.read_rows(&mut data, 50).expect("read");
		if n == 0 {
			break;
		}
		assert!(data.len() % params.bytes_per_row() == 0);
	}
	if let Some(h) = params.height {
		assert_eq!(
			data.len(),
			h as usize * params.bytes_per_row(),
			"rows delivered match the declared height"
		);
	}
	stream.cancel();
	stream.cancel(); // idempotent
	(params, data)
}

/// Runs the suite. `make` builds a fresh backend.
pub fn run<B: Backend>(make: impl Fn() -> B) {
	let mut backend = make();
	let devices = backend.discover().expect("discover");
	assert!(!devices.is_empty());
	assert!(!backend.id().is_empty());
	for info in &devices {
		let mut device = backend.open(&info.id).expect("open");
		let caps = device.capabilities().expect("caps").normalised();
		assert!(!caps.sources.is_empty());
		assert!(caps.current_source < caps.sources.len());
		for s in &caps.sources {
			assert!(s.area.is_valid(), "{}: {:?}", info.model, s.area);
			assert!(!s.modes.is_empty() && !s.depths.is_empty());
			assert!(s.resolutions.is_sane(), "{}", info.model);
		}
		// Every offered source can be selected, and the read-back agrees.
		for s in caps.sources.clone() {
			device
				.set(
					&OptionId::from(ids::SOURCE),
					OptionValue::Text(s.device_value.clone()),
				)
				.expect("select source");
			let again = device.capabilities().expect("caps").normalised();
			assert_eq!(again.current().kind, s.kind, "{}", info.model);
			assert!(again.current().known);
		}
		// A bogus value is refused with the option's name.
		let err = device
			.set(
				&OptionId::from(ids::SOURCE),
				OptionValue::Text("Nonsense".into()),
			)
			.unwrap_err();
		assert_eq!(
			err,
			ScanError::InvalidValue {
				option: OptionId::from(ids::SOURCE)
			}
		);
		// A preview of the first flatbed or transparency source delivers what it declares.
		let caps = device.capabilities().expect("caps").normalised();
		let pick = caps
			.sources
			.iter()
			.find(|s| !s.kind.is_feeder())
			.expect("a non-feeder source");
		device
			.set(
				&OptionId::from(ids::SOURCE),
				OptionValue::Text(pick.device_value.clone()),
			)
			.unwrap();
		let caps = device.capabilities().unwrap().normalised();
		let settings = ScanSettings::defaults_for(&caps);
		let (params, data) = read_page(device.as_mut(), &caps, &settings, true);
		assert_eq!(params.height.map(|_| ()), Some(()));
		assert!(!data.is_empty());
		// A request the device cannot satisfy is refused, not guessed at.
		let mut bad = settings.request(&caps, true).unwrap();
		// A value the source does not offer (a range may include 7, so look for one it does not).
		bad.resolution = (1..)
			.map(|n| n * 7 + 1)
			.find(|r| !caps.current().resolutions.contains(*r))
			.expect("an unoffered resolution");
		assert!(matches!(
			device.start(&bad),
			Err(ScanError::InvalidValue { .. })
		));
		let mut bad = settings.request(&caps, true).unwrap();
		bad.area.w += 10_000.0;
		assert!(matches!(
			device.start(&bad),
			Err(ScanError::InvalidValue { .. })
		));
	}
	// An unknown device is refused.
	assert!(backend.open(&"mock:nope".into()).is_err());
}
