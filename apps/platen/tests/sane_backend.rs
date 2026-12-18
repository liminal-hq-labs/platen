// Choosing the backend, the SANE error mapping, the stable scanner key and the saved option values (WP-PLT-9b).
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! No SANE library is needed: these are the app's own decisions. The run against real libsane is
//! `scripts/e2e/11-sane-test-device.json` and `crates/platen-sane/tests/test_device.rs`.

mod common;

use common::{app, locale_turn, shown_at};
use lintel_tokens::ThemeId;
use platen_app::backend::{Choice, Kind, State, explain, resolve};
use platen_app::msg::Detail;
use platen_app::settings::form::{Form, Notice};
use platen_app::settings::persist;
use platen_backend::{BackendCommand, DeviceInfo, DeviceKind, MockBackend};
use platen_core::{DeviceId, DeviceOption, OptionId, OptionKind, OptionValue, ScanError};

#[test]
fn the_backend_choice_reads_three_words_in_any_case() {
	assert_eq!(Choice::parse("mock"), Ok(Choice::Mock));
	assert_eq!(Choice::parse(" SANE "), Ok(Choice::Sane));
	assert_eq!(Choice::parse("Auto"), Ok(Choice::Auto));
	assert_eq!(Choice::parse(""), Ok(Choice::Auto));
	assert!(
		Choice::parse("escl")
			.unwrap_err()
			.contains("mock, sane or auto")
	);
	assert_eq!(Choice::default(), Choice::Auto);
}

#[test]
fn auto_is_sane_when_libsane_loads_and_the_demo_scanners_when_it_does_not() {
	assert_eq!(resolve(Choice::Auto, || true), Kind::Sane);
	assert_eq!(resolve(Choice::Auto, || false), Kind::Mock { demo: true });
	// Named choices never ask, and a named SANE without libsane is the "No scanning system" state, not the mock.
	assert_eq!(
		resolve(Choice::Mock, || panic!("not asked")),
		Kind::Mock { demo: false }
	);
	assert_eq!(resolve(Choice::Sane, || panic!("not asked")), Kind::Sane);
}

#[test]
fn every_error_from_sane_lands_on_one_of_the_ten_states() {
	use State::{Busy, Denied, Failed, Lost, NoSystem, Offline, Opening, Ready, Searching};
	let io = || ScanError::Io { detail: "x".into() };
	let backend = || ScanError::Backend {
		code: 99,
		detail: "x".into(),
	};
	// (error, state it arrives in, state after: None = stays, and the notice)
	let table: Vec<(ScanError, State, Option<State>, Notice)> = vec![
		(
			ScanError::NoBackend {
				backend: "sane",
				detail: "x".into(),
			},
			Searching,
			Some(NoSystem),
			Notice::Problem,
		),
		(ScanError::Busy, Opening, Some(Busy), Notice::Busy),
		(ScanError::Busy, Ready, None, Notice::Busy),
		(ScanError::Offline, Opening, Some(Offline), Notice::Offline),
		(ScanError::Offline, Ready, Some(Lost), Notice::Offline),
		(
			ScanError::NoDevices,
			Opening,
			Some(Offline),
			Notice::Offline,
		),
		(ScanError::NoDevices, Ready, Some(Lost), Notice::Offline),
		// A scanner pulled from its port answers IO_ERROR to the next call (PLT-192).
		(io(), Ready, Some(Lost), Notice::Offline),
		(io(), Opening, Some(Failed), Notice::Problem),
		(
			ScanError::AccessDenied,
			Opening,
			Some(Denied),
			Notice::AccessDenied,
		),
		(ScanError::AccessDenied, Ready, None, Notice::AccessDenied),
		(
			ScanError::InvalidValue {
				option: OptionId::from("x"),
			},
			Ready,
			None,
			Notice::Rejected,
		),
		(
			ScanError::Unsupported { what: "x".into() },
			Ready,
			None,
			Notice::Rejected,
		),
		(ScanError::CoverOpen, Ready, None, Notice::Problem),
		(ScanError::FeederJam, Ready, None, Notice::Problem),
		(ScanError::FeederEmpty, Ready, None, Notice::Problem),
		(ScanError::OutOfMemory, Ready, None, Notice::Problem),
		(backend(), Ready, None, Notice::Problem),
		(backend(), Opening, Some(Failed), Notice::Problem),
	];
	for (error, now, after, notice) in table {
		assert_eq!(
			explain(&error, now),
			(notice, after),
			"{error:?} while {now:?}"
		);
	}
}

fn device(vendor: &str, model: &str, id: &str) -> DeviceInfo {
	DeviceInfo {
		id: DeviceId(id.into()),
		vendor: vendor.into(),
		model: model.into(),
		connection: "usb".into(),
		kind: DeviceKind::Scanner,
	}
}

#[test]
fn a_scanner_keeps_its_settings_file_across_ports_and_backends() {
	// The same scanner by two backends and two ports: one file.
	let by_vendor_driver = device("EPSON", "Perfection V600 Photo", "epsonds:libusb:001:004");
	let replugged = device("EPSON", "Perfection V600 Photo", "epsonds:libusb:001:009");
	let by_airscan = device(
		"Epson",
		"EPSON Perfection V600 Photo Series",
		"airscan:e0:EPSON V600",
	);
	assert_eq!(
		persist::slug(&by_vendor_driver),
		"epson-perfection-v600-photo"
	);
	assert_eq!(persist::slug(&replugged), persist::slug(&by_vendor_driver));
	assert_eq!(persist::slug(&by_airscan), persist::slug(&by_vendor_driver));
	// Another model is another file, and SANE's placeholder maker is not part of the key.
	assert_eq!(
		persist::slug(&device("Brother", "MFC-L2750DW series", "brother5:bus1")),
		"brother-mfc-l2750dw"
	);
	assert_eq!(
		persist::slug(&device("Noname", "frontend-tester", "test:0")),
		"frontend-tester"
	);
	assert_eq!(persist::slug(&device("", "", "x")), "scanner");
	// A model that only starts with the maker's letters keeps them.
	assert_eq!(
		persist::slug(&device("HP", "HPScan 3", "hpaio:/usb")),
		"hp-hpscan-3"
	);
	// The mock's names are unchanged by the key.
	let mock = MockBackend::new().discover_all();
	assert_eq!(
		mock.iter().map(persist::slug).collect::<Vec<_>>(),
		[
			"platen-mock-flatbed",
			"platen-mock-office",
			"platen-mock-film"
		]
	);
}

/// The mock's list, for the key test.
trait DiscoverAll {
	fn discover_all(self) -> Vec<DeviceInfo>;
}
impl DiscoverAll for MockBackend {
	fn discover_all(mut self) -> Vec<DeviceInfo> {
		use platen_backend::Backend;
		self.discover().unwrap()
	}
}

fn option(id: &str, kind: OptionKind, value: OptionValue) -> DeviceOption {
	let mut option = DeviceOption::new(id, id, kind);
	option.value = Some(value);
	option
}

#[test]
fn saved_option_values_are_handed_to_a_scanner_that_does_not_hold_them() {
	let mut caps = {
		use platen_backend::Backend;
		let mut backend = MockBackend::new();
		let mut flatbed = backend
			.open(&DeviceId(platen_backend::MOCK_FLATBED.into()))
			.unwrap();
		flatbed.capabilities().unwrap().normalised()
	};
	let mut inactive = option("dependent", OptionKind::Int, OptionValue::Int(1));
	inactive.active = false;
	let mut fixed = option("read-only", OptionKind::Bool, OptionValue::Bool(false));
	fixed.read_only = true;
	caps.device_options = vec![
		option(
			"enable-test-options",
			OptionKind::Bool,
			OptionValue::Bool(false),
		),
		option("same", OptionKind::Bool, OptionValue::Bool(true)),
		option(
			"picture",
			OptionKind::Text,
			OptionValue::Text("Grid".into()),
		),
		inactive,
		fixed,
	];
	let mut form = Form::new();
	form.open(caps);
	assert!(form.option_sync_commands().is_empty(), "nothing was set");
	for (id, value) in [
		("enable-test-options", OptionValue::Bool(true)),
		("same", OptionValue::Bool(true)),
		("picture", OptionValue::Text("Grid".into())),
	] {
		form.settings.options.insert(OptionId::from(id), value);
	}
	for id in ["dependent", "read-only", "gone"] {
		form.settings
			.options
			.insert(OptionId::from(id), OptionValue::Int(5));
	}
	// Only the one the scanner holds differently, that is active and writable, is sent.
	let sent = form.option_sync_commands();
	assert!(
		matches!(
			sent.as_slice(),
			[BackendCommand::Set(id, OptionValue::Bool(true))] if id.as_str() == "enable-test-options"
		),
		"{sent:?}"
	);
}

#[test]
fn the_status_bar_says_when_the_scanners_are_demo_ones() {
	let _turn = locale_turn();
	for (demo, words) in [(false, false), (true, true)] {
		let mut ui = shown_at(
			app(Detail::Advanced, 720.0).with_demo_scanners(demo),
			ThemeId::AfterglowDark,
			"en-CA",
			1120.0,
			720.0,
		);
		let said = ui
			.names()
			.iter()
			.any(|name| name.contains("Demo scanners (no scanning system)"));
		assert_eq!(said, words, "demo = {demo}");
	}
}
