// The SANE backend against a fake libsane: no library, no scanner.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The SANE backend against a fake libsane, no library and no scanner.

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use common::{Quirks, State, brother_fake, expected_row};
use platen_backend::{Backend, Device, DeviceKind, ScanStream, contract};
use platen_core::{
	ColourMode, ColourSpace, Constraint, OptionId, OptionKind, OptionValue, Rect, ScanError,
	ScanRequest, ScanSettings, SourceKind,
};
use platen_sane::SaneBackend;
use platen_sane::api::{RawValue, Status, cap};
use platen_sane::fixtures::{self, SOFT, entry, opt};

const BROTHER: &str = "escl:http://192.168.1.184:80";

fn open(quirks: Quirks) -> (SaneBackend, Box<dyn Device>, Arc<Mutex<State>>) {
	let (lib, state) = brother_fake(quirks);
	let mut backend = SaneBackend::with_lib(Box::new(lib));
	let device = backend.open(&BROTHER.into()).expect("open");
	(backend, device, state)
}

fn request(device: &mut dyn Device, edit: impl FnOnce(&mut ScanSettings)) -> ScanRequest {
	let caps = device.capabilities().unwrap();
	let mut settings = ScanSettings::defaults_for(&caps);
	edit(&mut settings);
	let (settings, _) = settings.validated(&caps);
	settings.request(&caps, false).unwrap()
}

/// Reads a page in small steps so partial rows are exercised.
fn read_page(stream: &mut dyn ScanStream) -> Vec<u8> {
	let mut data = Vec::new();
	while stream.read_rows(&mut data, 7).unwrap() > 0 {}
	data
}

#[test]
fn a_missing_library_is_a_typed_state_not_a_crash() {
	let mut backend = SaneBackend::with_library_names(&["libsane-that-is-not-installed.so.99"]);
	let err = backend.discover().unwrap_err();
	assert!(
		matches!(&err, ScanError::NoBackend { backend: "sane", detail } if !detail.is_empty()),
		"{err:?}"
	);
	assert!(matches!(
		backend.open(&"x".into()),
		Err(ScanError::NoBackend { .. })
	));
	assert_eq!(backend.open_handles(), 0);
}

#[test]
fn a_library_that_will_not_initialise_is_also_no_backend() {
	let (lib, _) = brother_fake(Quirks {
		init_status: Some(Status::IoError),
		..Quirks::default()
	});
	let mut backend = SaneBackend::with_lib(Box::new(lib));
	assert!(matches!(
		backend.discover(),
		Err(ScanError::NoBackend { .. })
	));
}

#[test]
fn the_real_libsane_name_is_looked_up_when_asked_and_a_missing_one_never_panics() {
	// Whatever this machine has, the answer is a list or a typed error; nothing is opened or set.
	let mut backend = SaneBackend::with_library_names(&["libsane.so.1"]);
	match backend.discover() {
		Ok(_) | Err(ScanError::NoBackend { .. }) => {}
		Err(other) => panic!("{other:?}"),
	}
}

#[test]
fn the_fake_passes_the_backend_contract() {
	let (lib, state) = brother_fake(Quirks {
		strict_geometry: true,
		..Quirks::default()
	});
	let cell = Mutex::new(Some(lib));
	contract::run(|| SaneBackend::with_lib(Box::new(cell.lock().unwrap().take().unwrap())));
	let s = state.lock().unwrap();
	assert_eq!(s.open_handles, 0, "every handle closed");
	assert_eq!(s.exits, 1, "sane_exit once, at the end");
	assert!(
		!s.log.iter().any(|l| l == "REJECTED"),
		"no write left an invalid area"
	);
}

#[test]
fn opening_and_reading_capabilities_never_writes_or_scans() {
	let (_backend, mut device, state) = open(Quirks::default());
	device.capabilities().unwrap();
	device.capabilities().unwrap();
	let s = state.lock().unwrap();
	let moved: Vec<_> = s
		.log
		.iter()
		.filter(|l| {
			l.starts_with("set")
				|| l.starts_with("start")
				|| l.starts_with("press")
				|| l.starts_with("read")
		})
		.collect();
	assert!(moved.is_empty(), "{moved:?}");
}

#[test]
fn discovery_orders_hides_and_classifies() {
	let (lib, state) = brother_fake(Quirks::default());
	{
		let mut s = state.lock().unwrap();
		let mk = |n: &str, v: &str, m: &str, k: &str| platen_sane::api::RawDevice {
			name: n.into(),
			vendor: v.into(),
			model: m.into(),
			kind: k.into(),
		};
		s.devices = vec![
			mk(
				"v4l:/dev/video0",
				"Noname",
				"HD Pro Webcam C920",
				"virtual device",
			),
			mk(BROTHER, "Brother", "MFC-L8610CDW series", "flatbed scanner"),
			mk(
				"airscan:e0:Brother MFC-L8610CDW series",
				"Brother",
				"MFC-L8610CDW series",
				"scanner",
			),
		];
	}
	let mut backend = SaneBackend::with_lib(Box::new(lib));
	let list = backend.discover().unwrap();
	let ids: Vec<_> = list
		.iter()
		.map(|d| (d.connection.as_str(), d.kind))
		.collect();
	assert_eq!(
		ids,
		[
			("airscan", DeviceKind::Scanner),
			("escl", DeviceKind::Scanner),
			("v4l", DeviceKind::Camera)
		]
	);
	let groups = platen_sane::group::group_devices(&list);
	assert_eq!(groups.len(), 1);
	assert_eq!(groups[0].primary.connection, "airscan");
	assert_eq!(groups[0].others.len(), 1);
}

#[test]
fn an_empty_discovery_is_a_state_not_an_error() {
	let (lib, state) = brother_fake(Quirks::default());
	state.lock().unwrap().devices.clear();
	let mut backend = SaneBackend::with_lib(Box::new(lib));
	assert_eq!(backend.discover().unwrap(), vec![]);
	assert_eq!(
		backend.open(&"nope".into()).err(),
		Some(ScanError::NoDevices)
	);
}

#[test]
fn the_capability_model_of_the_recorded_brother() {
	let (_b, mut device, _s) = open(Quirks::default());
	let caps = device.capabilities().unwrap();
	assert_eq!(caps.sources.len(), 3);
	assert_eq!(caps.sources[2].kind, SourceKind::FeederDuplex);
	assert_eq!(caps.current().depths, vec![8]);
	assert_eq!(caps.device_options.len(), 4);
	assert!(
		caps.device_options
			.iter()
			.all(|o| !o.active && o.constraint == Constraint::None)
	);
}

#[test]
fn a_source_change_reloads_and_the_feeder_reports_its_own_area() {
	let (_b, mut device, _s) = open(Quirks::default());
	let out = device
		.set(&"source".into(), OptionValue::Text("ADF".into()))
		.unwrap();
	assert!(out.reload);
	let caps = device.capabilities().unwrap();
	assert_eq!(caps.current().kind, SourceKind::Feeder);
	assert!((caps.current().area.height - 355.6).abs() < 1e-3);
	// The glass remembers what it reported.
	assert!(caps.sources[0].known);
	assert!((caps.sources[0].area.height - 296.926).abs() < 1e-3);
}

#[test]
fn a_refused_value_names_its_option() {
	let (_b, mut device, _s) = open(Quirks::default());
	assert_eq!(
		device
			.set(&"mode".into(), OptionValue::Text("Nonsense".into()))
			.unwrap_err(),
		ScanError::InvalidValue {
			option: "mode".into()
		}
	);
	// An inactive option is refused before it reaches the device.
	assert_eq!(
		device
			.set(&"threshold".into(), OptionValue::Int(3))
			.unwrap_err(),
		ScanError::InvalidValue {
			option: "threshold".into()
		}
	);
	assert!(matches!(
		device.set(&"no-such".into(), OptionValue::Int(3)),
		Err(ScanError::InvalidValue { .. })
	));
}

#[test]
fn a_rounded_geometry_value_is_reported_in_millimetres() {
	let (_b, mut device, _s) = open(Quirks::default());
	let out = device
		.set(&"br-x".into(), OptionValue::Number(900.0))
		.unwrap();
	match out.rounded {
		Some(OptionValue::Number(v)) => assert!((v - 215.9).abs() < 1e-3, "{v}"),
		other => panic!("{other:?}"),
	}
	let out = device
		.set(&"resolution".into(), OptionValue::Int(250))
		.unwrap();
	assert_eq!(out.rounded, Some(OptionValue::Int(200)));
}

#[test]
fn geometry_is_written_top_left_first_when_shrinking_and_never_leaves_a_bad_box() {
	let (_b, mut device, state) = open(Quirks {
		strict_geometry: true,
		..Quirks::default()
	});
	let big = request(device.as_mut(), |s| {
		s.area = Rect::new(80.0, 100.0, 30.0, 20.0)
	});
	drop(device.start(&big).unwrap());
	let small = request(device.as_mut(), |s| {
		s.area = Rect::new(90.0, 100.0, 5.0, 5.0)
	});
	state.lock().unwrap().log.clear();
	drop(device.start(&small).unwrap());
	let s = state.lock().unwrap();
	assert!(!s.log.iter().any(|l| l == "REJECTED"));
	let sets: Vec<_> = s
		.calls("set tl-x")
		.into_iter()
		.chain(s.calls("set br-x"))
		.collect();
	assert_eq!(sets.len(), 3, "{sets:?}");
	let order: Vec<_> = s
		.log
		.iter()
		.filter(|l| l.starts_with("set") && l.contains("-x"))
		.collect();
	assert!(
		order[0].starts_with("set tl-x")
			&& order[1].starts_with("set br-x")
			&& order[2].starts_with("set tl-x")
	);
	assert!((s.number("br-x").unwrap() - 95.0).abs() < 1e-3);
	assert!((s.number("tl-x").unwrap() - 90.0).abs() < 1e-3);
}

#[test]
fn pages_in_every_format_arrive_as_whole_rows_in_platens_layout() {
	// (mode, depth wanted, space, depth held, channels)
	for (mode, depth, space, held, channels) in [
		("Gray", 8, ColourSpace::Grey, 8u8, 1u32),
		("Color", 8, ColourSpace::Rgb, 8, 3),
		("Lineart", 8, ColourSpace::Grey, 1, 1),
	] {
		let (_b, mut device, _s) = open(Quirks {
			pad: 3,
			chunk: 101,
			..Quirks::default()
		});
		let req = request(device.as_mut(), |s| {
			s.mode = match mode {
				"Gray" => ColourMode::Grey,
				"Color" => ColourMode::Colour,
				_ => ColourMode::Lineart,
			};
			s.depth = depth;
			s.resolution = 100;
			s.area = Rect::new(0.0, 0.0, 30.0, 20.0);
		});
		let mut stream = device.start(&req).unwrap();
		let params = stream.params();
		assert_eq!((params.space, params.depth), (space, held), "{mode}");
		let h = params.height.unwrap();
		let data = read_page(stream.as_mut());
		let bpr = params.bytes_per_row();
		assert_eq!(data.len(), bpr * h as usize, "{mode}");
		for y in 0..h {
			let want = expected_row(params.width, y, channels, held);
			assert_eq!(
				&data[y as usize * bpr..][..bpr],
				&want[..],
				"{mode} row {y}"
			);
		}
	}
}

#[test]
fn sixteen_bit_pages_are_little_endian_whatever_the_host() {
	let (lib, state) = FakeFor::film();
	let mut backend = SaneBackend::with_lib(Box::new(lib));
	let mut device = backend.open(&"fake:0".into()).unwrap();
	let caps = device.capabilities().unwrap();
	let mut s = ScanSettings::defaults_for(&caps);
	s.depth = 16;
	s.mode = ColourMode::Colour;
	s.resolution = 300;
	s.area = Rect::new(0.0, 0.0, 8.0, 4.0);
	let (s, _) = s.validated(&caps);
	assert_eq!(s.depth, 16);
	let req = s.request(&caps, false).unwrap();
	let mut stream = device.start(&req).unwrap();
	let p = stream.params();
	assert_eq!((p.space, p.depth), (ColourSpace::Rgb, 16));
	let data = read_page(stream.as_mut());
	drop(stream);
	let bpr = p.bytes_per_row();
	for y in 0..p.height.unwrap() {
		// The film table's depth word is 16 here; the fake sends 16-bit words in host order.
		let want = expected_row(p.width, y, 3, 16);
		assert_eq!(&data[y as usize * bpr..][..bpr], &want[..], "row {y}");
	}
	// The film table's geometry is in pixels at 300 dpi: 8 x 4 mm is 94 x 47 pixels.
	assert_eq!((p.width, p.height), (94, Some(47)));
	assert_eq!(state.lock().unwrap().number("br-x"), Some(94.0));
}

/// The synthetic film table on the fake.
struct FakeFor;
impl FakeFor {
	fn film() -> (common::FakeLib, Arc<Mutex<State>>) {
		let mut entries = fixtures::synthetic_film();
		// Depth in range of the fake's three words; the current source is the positive film.
		entries[3].raw.constraint = platen_sane::api::RawConstraint::WordList(vec![8, 16]);
		let (lib, state) = common::FakeLib::new(entries, Quirks::default());
		{
			let mut s = state.lock().unwrap();
			s.devices[0].name = "fake:0".into();
		}
		(lib, state)
	}
}

#[test]
fn a_page_of_unknown_height_ends_at_eof() {
	let (_b, mut device, _s) = open(Quirks {
		lines_unknown: true,
		..Quirks::default()
	});
	let req = request(device.as_mut(), |s| {
		s.mode = ColourMode::Grey;
		s.resolution = 100;
		s.area = Rect::new(0.0, 0.0, 25.4, 25.4);
	});
	let mut stream = device.start(&req).unwrap();
	assert_eq!(stream.params().height, None);
	let data = read_page(stream.as_mut());
	assert_eq!(data.len(), 100 * 100);
}

#[test]
fn a_three_pass_page_is_interleaved() {
	let (_b, mut device, state) = open(Quirks {
		three_pass: true,
		..Quirks::default()
	});
	let req = request(device.as_mut(), |s| {
		s.mode = ColourMode::Colour;
		s.resolution = 100;
		s.area = Rect::new(0.0, 0.0, 25.4, 12.7);
	});
	let mut stream = device.start(&req).unwrap();
	let p = stream.params();
	assert_eq!(
		(p.space, p.depth, p.height),
		(ColourSpace::Rgb, 8, Some(50))
	);
	let data = read_page(stream.as_mut());
	drop(stream);
	let bpr = p.bytes_per_row();
	assert_eq!(data.len(), bpr * 50);
	for y in 0..50 {
		let want = expected_row(100, y, 3, 8);
		assert_eq!(&data[y as usize * bpr..][..bpr], &want[..], "row {y}");
	}
	assert_eq!(
		state.lock().unwrap().calls("start").len(),
		3,
		"three frames, three starts"
	);
}

#[test]
fn cancel_stops_the_device_between_reads_and_is_idempotent() {
	let (_b, mut device, state) = open(Quirks {
		chunk: 200,
		..Quirks::default()
	});
	let req = request(device.as_mut(), |s| s.resolution = 100);
	let mut stream = device.start(&req).unwrap();
	let mut buf = Vec::new();
	assert!(stream.read_rows(&mut buf, 3).unwrap() > 0);
	stream.cancel();
	stream.cancel();
	assert_eq!(
		stream.read_rows(&mut buf, 3).unwrap_err(),
		ScanError::Cancelled
	);
	drop(stream);
	assert_eq!(state.lock().unwrap().calls("cancel").len(), 1);
}

#[test]
fn an_unfinished_page_is_cancelled_when_dropped_and_a_finished_flatbed_page_once() {
	let (_b, mut device, state) = open(Quirks::default());
	let req = request(device.as_mut(), |s| {
		s.resolution = 100;
		s.area = Rect::new(0.0, 0.0, 25.4, 25.4);
	});
	let mut stream = device.start(&req).unwrap();
	let mut buf = Vec::new();
	stream.read_rows(&mut buf, 1).unwrap();
	drop(stream);
	assert_eq!(state.lock().unwrap().calls("cancel").len(), 1);
	let mut stream = device.start(&req).unwrap();
	read_page(stream.as_mut());
	stream.cancel();
	drop(stream);
	assert_eq!(
		state.lock().unwrap().calls("cancel").len(),
		2,
		"one more for the finished page"
	);
}

#[test]
fn the_feeder_runs_empty_and_a_feeder_page_is_not_cancelled_when_it_ends() {
	let (_b, mut device, state) = open(Quirks {
		feeder_pages: Some(2),
		..Quirks::default()
	});
	let req = request(device.as_mut(), |s| {
		s.source = SourceKind::Feeder;
		s.resolution = 100;
		s.area = Rect::new(0.0, 0.0, 25.4, 25.4);
	});
	assert_eq!(req.source, SourceKind::Feeder);
	for _ in 0..2 {
		let mut stream = device.start(&req).unwrap();
		read_page(stream.as_mut());
	}
	assert_eq!(state.lock().unwrap().calls("cancel").len(), 0);
	let third = device.start(&req).err();
	assert_eq!(third, Some(ScanError::FeederEmpty));
}

#[test]
fn statuses_map_one_to_one_through_the_backend() {
	for (status, want) in [
		(Status::NoDocs, ScanError::FeederEmpty),
		(Status::Jammed, ScanError::FeederJam),
		(Status::CoverOpen, ScanError::CoverOpen),
		(Status::DeviceBusy, ScanError::Busy),
		(Status::IoError, ScanError::Offline),
		(Status::AccessDenied, ScanError::AccessDenied),
		(Status::NoMem, ScanError::OutOfMemory),
	] {
		let (_b, mut device, _s) = open(Quirks {
			start_statuses: VecDeque::from([status]),
			..Quirks::default()
		});
		let req = request(device.as_mut(), |_| {});
		assert_eq!(device.start(&req).err(), Some(want), "{status:?}");
	}
	for (status, want) in [
		(Status::DeviceBusy, ScanError::Busy),
		(Status::IoError, ScanError::Offline),
		(Status::AccessDenied, ScanError::AccessDenied),
	] {
		let (lib, _) = brother_fake(Quirks {
			open_status: Some(status),
			..Quirks::default()
		});
		let mut backend = SaneBackend::with_lib(Box::new(lib));
		assert_eq!(
			backend.open(&BROTHER.into()).err(),
			Some(want),
			"open {status:?}"
		);
		assert_eq!(backend.open_handles(), 0);
	}
}

#[test]
fn a_read_failure_part_way_is_an_io_error_and_cancels() {
	let (_b, mut device, state) = open(Quirks {
		fail_read: Some((2000, Status::IoError)),
		chunk: 700,
		..Quirks::default()
	});
	let req = request(device.as_mut(), |s| s.resolution = 100);
	let mut stream = device.start(&req).unwrap();
	let mut buf = Vec::new();
	let err = loop {
		match stream.read_rows(&mut buf, 5) {
			Ok(0) => panic!("ended early"),
			Ok(_) => {}
			Err(e) => break e,
		}
	};
	assert!(matches!(err, ScanError::Io { .. }), "{err:?}");
	drop(stream);
	assert_eq!(state.lock().unwrap().calls("cancel").len(), 1);
}

#[test]
fn a_request_the_device_cannot_do_is_refused_before_anything_is_scanned() {
	let (_b, mut device, state) = open(Quirks::default());
	let mut req = request(device.as_mut(), |_| {});
	req.resolution = 250;
	assert_eq!(
		device.start(&req).err(),
		Some(ScanError::InvalidValue {
			option: "resolution".into()
		})
	);
	let mut req = request(device.as_mut(), |_| {});
	req.area.w = 500.0;
	assert!(matches!(
		device.start(&req).err(),
		Some(ScanError::InvalidValue { .. })
	));
	let mut req = request(device.as_mut(), |_| {});
	req.mode_value = "Sepia".into();
	assert!(matches!(
		device.start(&req).err(),
		Some(ScanError::InvalidValue { .. })
	));
	assert!(state.lock().unwrap().calls("start").is_empty());
}

#[test]
fn a_preview_sets_the_preview_option_and_a_scan_clears_it() {
	let (_b, mut device, state) = open(Quirks::default());
	let caps = device.capabilities().unwrap();
	let settings = ScanSettings::defaults_for(&caps);
	let preview = settings.request(&caps, true).unwrap();
	drop(device.start(&preview).unwrap());
	assert_eq!(
		state.lock().unwrap().value("preview"),
		Some(RawValue::Bool(true))
	);
	let scan = settings.request(&caps, false).unwrap();
	drop(device.start(&scan).unwrap());
	assert_eq!(
		state.lock().unwrap().value("preview"),
		Some(RawValue::Bool(false))
	);
}

#[test]
fn auto_and_buttons_reach_the_device() {
	let mut entries = fixtures::synthetic_film();
	entries[3].raw.constraint = platen_sane::api::RawConstraint::WordList(vec![8, 16]);
	let (lib, state) = common::FakeLib::new(entries, Quirks::default());
	state.lock().unwrap().devices[0].name = "fake:0".into();
	let mut backend = SaneBackend::with_lib(Box::new(lib));
	let mut device = backend.open(&"fake:0".into()).unwrap();
	let caps = device.capabilities().unwrap();
	let exposure = caps
		.device_options
		.iter()
		.find(|o| o.id.as_str() == "exposure")
		.unwrap();
	assert!(exposure.auto);
	device.set_auto(&OptionId::from("exposure")).unwrap();
	assert_eq!(state.lock().unwrap().auto_calls, ["exposure"]);
	// An option the device offers no automatic choice for is refused, and nothing is sent.
	assert!(matches!(
		device.set_auto(&OptionId::from("lamp-timeout")),
		Err(ScanError::Unsupported { .. })
	));
	assert_eq!(state.lock().unwrap().auto_calls.len(), 1);
	// A button is pressed with `Bool(true)` and with nothing else.
	let cal = caps
		.device_options
		.iter()
		.find(|o| o.id.as_str() == "calibrate")
		.unwrap();
	assert_eq!(cal.kind, OptionKind::Action);
	device
		.set(&"calibrate".into(), OptionValue::Bool(true))
		.unwrap();
	assert_eq!(state.lock().unwrap().pressed, ["calibrate"]);
	assert!(
		device
			.set(&"calibrate".into(), OptionValue::Int(1))
			.is_err()
	);
	assert_eq!(state.lock().unwrap().pressed.len(), 1);
}

#[test]
fn a_device_with_no_source_or_mode_option_still_scans() {
	let entries = vec![
		entry(
			opt(
				1,
				"resolution",
				platen_sane::api::RawType::Int,
				platen_sane::api::RawUnit::Dpi,
				SOFT,
				platen_sane::api::RawConstraint::WordList(vec![100, 200]),
			),
			Some(RawValue::Int(100)),
		),
		entry(
			opt(
				2,
				"tl-x",
				platen_sane::api::RawType::Fixed,
				platen_sane::api::RawUnit::Mm,
				SOFT,
				fixtures::mm((0.0, 50.0, 0.0)),
			),
			Some(RawValue::Fixed(0)),
		),
		entry(
			opt(
				3,
				"tl-y",
				platen_sane::api::RawType::Fixed,
				platen_sane::api::RawUnit::Mm,
				SOFT,
				fixtures::mm((0.0, 50.0, 0.0)),
			),
			Some(RawValue::Fixed(0)),
		),
		entry(
			opt(
				4,
				"br-x",
				platen_sane::api::RawType::Fixed,
				platen_sane::api::RawUnit::Mm,
				SOFT,
				fixtures::mm((1.0, 50.8, 0.0)),
			),
			Some(RawValue::Fixed(platen_sane::api::fix(50.8))),
		),
		entry(
			opt(
				5,
				"br-y",
				platen_sane::api::RawType::Fixed,
				platen_sane::api::RawUnit::Mm,
				SOFT,
				fixtures::mm((1.0, 50.8, 0.0)),
			),
			Some(RawValue::Fixed(platen_sane::api::fix(50.8))),
		),
	];
	let (lib, state) = common::FakeLib::new(entries, Quirks::default());
	state.lock().unwrap().devices[0].name = "fake:0".into();
	let mut backend = SaneBackend::with_lib(Box::new(lib));
	let mut device = backend.open(&"fake:0".into()).unwrap();
	let caps = device.capabilities().unwrap();
	let settings = ScanSettings::defaults_for(&caps);
	let req = settings.request(&caps, true).unwrap();
	let mut stream = device.start(&req).unwrap();
	let p = stream.params();
	assert_eq!((p.width, p.height), (200, Some(200)));
	assert_eq!(read_page(stream.as_mut()).len(), 200 * 200 * 3);
	let _ = cap::SOFT_SELECT;
}

#[test]
fn a_hundred_open_and_close_cycles_leave_no_handle_open() {
	let (lib, state) = brother_fake(Quirks::default());
	let mut backend = SaneBackend::with_lib(Box::new(lib));
	for _ in 0..100 {
		let mut d = backend.open(&BROTHER.into()).unwrap();
		d.capabilities().unwrap();
		assert_eq!(backend.open_handles(), 1);
	}
	assert_eq!(backend.open_handles(), 0);
	assert_eq!(state.lock().unwrap().open_handles, 0);
	assert_eq!(
		state.lock().unwrap().exits,
		0,
		"sane_exit waits for the backend"
	);
	drop(backend);
	assert_eq!(state.lock().unwrap().exits, 1);
}

#[test]
fn listing_options_is_fast() {
	let (_b, mut device, _s) = open(Quirks::default());
	let start = std::time::Instant::now();
	for _ in 0..10 {
		device.capabilities().unwrap();
	}
	assert!(start.elapsed().as_millis() < 2000, "{:?}", start.elapsed());
}
