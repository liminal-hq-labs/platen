// Tests of the mock's synthetic glass, pixel formats and speed.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Tests of the mock's synthetic glass, pixel formats and speed, calling the traits directly.

use std::time::Instant;

use platen_backend::{Backend, MOCK_FLATBED, MockBackend, MockOptions};
use platen_core::{ColourMode, ColourSpace, Raster, Rect, ScanSettings};

fn page(opts: MockOptions, tweak: impl Fn(&mut ScanSettings), preview: bool) -> Raster {
	let mut backend = MockBackend::new().with_options(opts);
	let mut dev = backend.open(&MOCK_FLATBED.into()).unwrap();
	let caps = dev.capabilities().unwrap().normalised();
	let mut s = ScanSettings::defaults_for(&caps);
	tweak(&mut s);
	let (s, _) = s.validated(&caps);
	let req = s.request(&caps, preview).unwrap();
	let mut stream = dev.start(&req).unwrap();
	let params = stream.params();
	let mut data = Vec::new();
	while stream.read_rows(&mut data, 64).unwrap() > 0 {}
	let h = (data.len() / params.bytes_per_row()) as u32;
	Raster::from_data(params, h, data).unwrap()
}

#[test]
fn an_a4_preview_at_75_dpi_takes_under_50_ms() {
	// Best of three, so a busy machine does not fail a budget test.
	let mut took = std::time::Duration::MAX;
	let mut r = None;
	for _ in 0..3 {
		let t = Instant::now();
		r = Some(page(MockOptions::default(), |_| {}, true));
		took = took.min(t.elapsed());
	}
	let r = r.unwrap();
	assert_eq!((r.width(), r.height()), (638, 877));
	assert!(took.as_millis() < 50, "preview took {took:?}");
}

#[test]
fn the_glass_is_the_same_every_time_and_has_lid_photos_and_a_card() {
	let a = page(MockOptions::default(), |_| {}, true);
	let b = page(MockOptions::default(), |_| {}, true);
	assert_eq!(a, b, "deterministic");
	let px = |r: &Raster, x: u32, y: u32| {
		let i = x as usize * 3;
		[r.row(y)[i], r.row(y)[i + 1], r.row(y)[i + 2]]
	};
	assert_eq!(px(&a, 2, 2), [236, 236, 233], "a corner is the lid's tone");
	// The first photo is centred at 30% by 30% of the glass; the card at 25% by 80%.
	let photo = px(&a, (0.30 * 638.0) as u32, (0.30 * 877.0) as u32);
	assert_ne!(photo, [236, 236, 233]);
	let card = px(&a, (0.25 * 638.0) as u32, (0.80 * 877.0) as u32);
	assert_eq!(card, [200, 60, 50]);
}

#[test]
fn a_document_on_the_glass_has_text_like_lines() {
	let opts = MockOptions {
		document_on_glass: true,
		..MockOptions::default()
	};
	let r = page(opts, |s| s.resolution = 100, false);
	let dark = (0..r.height())
		.filter(|y| r.row(*y).chunks(3).any(|p| p[0] < 80))
		.count();
	let light = r.height() as usize - dark;
	assert!(
		dark > 100 && light > 100,
		"ink rows {dark}, paper rows {light}"
	);
}

#[test]
fn pixel_formats_follow_the_request() {
	let grey16 = page(
		MockOptions::default(),
		|s| {
			s.mode = ColourMode::Grey;
			s.depth = 16;
			s.resolution = 75;
			s.area = Rect::new(0.0, 0.0, 30.0, 20.0);
		},
		false,
	);
	assert_eq!(
		(grey16.params().space, grey16.params().depth),
		(ColourSpace::Grey, 16)
	);
	let lid = u16::from_le_bytes([grey16.row(0)[0], grey16.row(0)[1]]);
	assert_eq!(
		lid,
		235 * 257,
		"16-bit samples are the 8-bit value times 257, little-endian"
	);

	let rgb16 = page(
		MockOptions::default(),
		|s| {
			s.depth = 16;
			s.resolution = 75;
			s.area = Rect::new(0.0, 0.0, 30.0, 20.0);
		},
		false,
	);
	assert_eq!(rgb16.params().bytes_per_row(), rgb16.width() as usize * 6);

	let line = page(
		MockOptions::default(),
		|s| {
			s.mode = ColourMode::Lineart;
			s.resolution = 75;
			s.area = Rect::new(0.0, 0.0, 216.0, 100.0);
		},
		false,
	);
	assert_eq!(
		(line.params().space, line.params().depth),
		(ColourSpace::Grey, 1)
	);
	assert_eq!(line.params().bytes_per_row(), 80);
	let rgba = line.to_rgba8();
	assert!(
		rgba.chunks(4).any(|p| p[0] == 0) && rgba.chunks(4).any(|p| p[0] == 255),
		"both black and white appear"
	);
}

#[test]
fn rotation_free_selection_regions_scan_the_same_pixels_as_the_full_page() {
	// Scanning a sub-area gives the pixels the full page has there (same scene, same grid).
	let full = page(MockOptions::default(), |s| s.resolution = 150, false);
	let sub = page(
		MockOptions::default(),
		|s| {
			s.resolution = 150;
			s.area = Rect::new(25.4, 25.4, 50.8, 25.4);
		},
		false,
	);
	// 25.4 mm at 150 dpi is 150 pixels.
	assert_eq!((sub.width(), sub.height()), (300, 150));
	for y in [0u32, 70, 149] {
		assert_eq!(&sub.row(y)[..300 * 3], &full.row(y + 150)[150 * 3..450 * 3]);
	}
}

#[test]
fn auto_and_buttons_are_accepted_where_the_device_offers_them() {
	use platen_backend::MOCK_FILM;
	use platen_core::{OptionId, OptionValue, ScanError};
	let mut backend = MockBackend::new();
	let mut dev = backend.open(&MOCK_FILM.into()).unwrap();
	// `focus` offers an automatic choice; `warmup-time` does not.
	assert!(dev.set_auto(&OptionId::from("focus")).is_ok());
	assert!(matches!(
		dev.set_auto(&OptionId::from("warmup-time")),
		Err(ScanError::Unsupported { .. })
	));
	assert!(matches!(
		dev.set_auto(&OptionId::from("ghost")),
		Err(ScanError::InvalidValue { .. })
	));
	// A button is pressed with `Bool(true)`.
	assert!(
		dev.set(&"calibrate".into(), OptionValue::Bool(true))
			.is_ok()
	);
	assert!(dev.set(&"calibrate".into(), OptionValue::Int(1)).is_err());
}

#[test]
fn an_unplugged_scanner_is_gone_from_discovery_and_fails_calls_until_plugged_in() {
	use platen_backend::{MOCK_FILM, MockControl};
	use platen_core::ScanError;
	let control = MockControl::new();
	let mut backend = MockBackend::new().with_control(control.clone());
	assert_eq!(backend.discover().unwrap().len(), 3);
	let mut open = backend.open(&MOCK_FLATBED.into()).unwrap();
	assert!(open.capabilities().is_ok());
	control.unplug(MOCK_FLATBED);
	assert_eq!(open.capabilities().unwrap_err(), ScanError::Offline);
	assert_eq!(backend.discover().unwrap().len(), 2);
	assert!(matches!(
		backend.open(&MOCK_FLATBED.into()),
		Err(ScanError::Offline)
	));
	control.plug(MOCK_FLATBED);
	assert!(open.capabilities().is_ok(), "the open handle works again");
	assert_eq!(backend.discover().unwrap().len(), 3);
	control.set_busy(MOCK_FILM, true);
	assert!(matches!(
		backend.open(&MOCK_FILM.into()),
		Err(ScanError::Busy)
	));
	control.set_busy(MOCK_FILM, false);
	assert!(backend.open(&MOCK_FILM.into()).is_ok());
}

#[test]
fn the_backs_of_duplex_sheets_can_be_made_blank() {
	use platen_backend::{MOCK_OFFICE, MockControl};
	use platen_core::{OptionId, OptionValue, SourceKind, ids};
	let control = MockControl::new();
	control.set_blank_backs(MOCK_OFFICE, true);
	let mut backend = MockBackend::new().with_control(control.clone());
	let mut dev = backend.open(&MOCK_OFFICE.into()).unwrap();
	dev.set(
		&OptionId::from(ids::SOURCE),
		OptionValue::Text("ADF Duplex".into()),
	)
	.unwrap();
	let caps = dev.capabilities().unwrap().normalised();
	assert_eq!(caps.current().kind, SourceKind::FeederDuplex);
	let mut s = ScanSettings::defaults_for(&caps);
	s.resolution = 100;
	let (s, _) = s.validated(&caps);
	let req = s.request(&caps, false).unwrap();
	let mut ink = Vec::new();
	for _ in 0..4 {
		let mut stream = dev.start(&req).unwrap();
		let params = stream.params();
		let mut data = Vec::new();
		while stream.read_rows(&mut data, 64).unwrap() > 0 {}
		let h = (data.len() / params.bytes_per_row()) as u32;
		let r = Raster::from_data(params, h, data).unwrap();
		ink.push((0..r.height()).any(|y| r.row(y) != r.row(0)));
	}
	assert_eq!(
		ink,
		[true, false, true, false],
		"fronts print, backs are empty"
	);
}
