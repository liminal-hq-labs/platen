// The generated column: capabilities to controls, edits, kinds, persistence and the thread round trip.
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! WP-PLT-5. The form is pure, so most of this runs without a window; the last tests start the real backend thread over a
//! channel and feed its events back, as the shell does.

mod common;

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

use common::{app_with, goldens, shown_at};
use lintel_core::app::App;
use lintel_tokens::ThemeId;
use platen_app::Platen;
use platen_app::backend::Handoff;
use platen_app::msg::{Detail, Kind, Msg, Pick};
use platen_app::settings::form::Format;
use platen_app::settings::{Form, Notice, SizeChoice, controls, persist};
use platen_backend::{
	Backend, BackendEvent, BackendThread, MOCK_FILM, MOCK_FLATBED, MOCK_OFFICE, MockBackend,
};
use platen_core::{OptionId, OptionValue, SourceKind};

fn form_of(device: &str) -> Form {
	let mut backend = MockBackend::new();
	let id = platen_core::DeviceId::from(device);
	let caps = backend
		.open(&id)
		.unwrap()
		.capabilities()
		.unwrap()
		.normalised();
	let mut form = Form::new();
	form.date = "2026-12-12".into();
	form.open(caps);
	form
}

fn ids(form: &Form, detail: Detail) -> BTreeSet<String> {
	controls(form, detail).iter().map(|c| c.id()).collect()
}

fn set(items: &[&str]) -> BTreeSet<String> {
	items.iter().map(|s| (*s).to_string()).collect()
}

const OUTPUT_BASIC: [&str; 5] = [
	"output.format",
	"output.quality",
	"output.name",
	"output.folder",
	"output.open-after",
];

#[test]
fn capabilities_map_to_the_visible_controls() {
	let mut table: Vec<(&str, Detail, Vec<&str>)> = vec![
		(
			MOCK_FLATBED,
			Detail::Basic,
			vec![
				"scan.kind",
				"scan.colour",
				"scan.resolution",
				"area.size",
				"area.rotate",
				"area.straighten",
			],
		),
		(
			MOCK_FLATBED,
			Detail::Advanced,
			vec![
				"scan.kind",
				"scan.colour",
				"scan.depth",
				"scan.resolution",
				"area.size",
				"area.position",
				"area.lock",
				"area.rotate",
				"area.straighten",
				"output.profile",
				"output.counter",
			],
		),
		(
			MOCK_OFFICE,
			Detail::Basic,
			vec![
				"scan.kind",
				"scan.source",
				"scan.colour",
				"scan.resolution",
				"area.size",
				"area.rotate",
				"area.straighten",
			],
		),
		(
			MOCK_OFFICE,
			Detail::Advanced,
			vec![
				"scan.kind",
				"scan.source",
				"scan.colour",
				"scan.resolution",
				"area.size",
				"area.position",
				"area.lock",
				"area.rotate",
				"area.straighten",
				"output.profile",
				"output.counter",
				// Opened without a thread, the Office still reports its Lineart-mode threshold; the thread
				// test below shows it go once Colour is sent.
				"device.threshold",
			],
		),
	];
	for (device, detail, expected) in table.drain(..) {
		let form = form_of(device);
		let mut want = set(&expected);
		want.extend(OUTPUT_BASIC.iter().map(|s| (*s).to_string()));
		if detail == Detail::Advanced {
			// A photo's JPEG has no compression choice, so Advanced adds no more here.
		}
		assert_eq!(ids(&form, detail), want, "{device} {detail:?}");
	}
}

#[test]
fn the_film_scanner_shows_every_option_it_reports_in_advanced_and_none_in_basic() {
	let form = form_of(MOCK_FILM);
	let basic = ids(&form, Detail::Basic);
	assert!(basic.iter().all(|id| !id.starts_with("device.")));
	let advanced = ids(&form, Detail::Advanced);
	let device: BTreeSet<String> = advanced
		.iter()
		.filter(|id| id.starts_with("device."))
		.cloned()
		.collect();
	let caps = form.caps.as_ref().unwrap();
	let active: BTreeSet<String> = caps
		.device_options
		.iter()
		.filter(|o| o.active)
		.map(|o| format!("device.{}", o.id))
		.collect();
	assert_eq!(device, active);
	// The garbage-range option is reachable as a plain field; the inactive one is not offered.
	assert!(device.contains("device.gain"));
	assert!(!device.contains("device.lamp-warm"));
	assert!(device.len() >= 10);
}

#[test]
fn advanced_holds_basic_in_the_same_order_for_every_device() {
	for device in [MOCK_FLATBED, MOCK_OFFICE, MOCK_FILM] {
		let form = form_of(device);
		let basic: Vec<String> = controls(&form, Detail::Basic)
			.iter()
			.map(|c| c.id())
			.collect();
		let advanced: Vec<String> = controls(&form, Detail::Advanced)
			.iter()
			.map(|c| c.id())
			.collect();
		let kept: Vec<String> = advanced
			.iter()
			.filter(|id| basic.contains(id))
			.cloned()
			.collect();
		assert_eq!(kept, basic, "{device}");
	}
}

#[test]
fn the_office_source_groups_a_feeders_two_sides_and_clamps_the_area() {
	let mut form = form_of(MOCK_OFFICE);
	let entries = form.source_entries();
	assert_eq!(entries.len(), 2, "flatbed and one feeder entry");
	assert!(!form.duplex_choice());
	form.select_source_entry(1);
	assert!(form.feeder());
	assert!(form.duplex_choice());
	assert!(ids(&form, Detail::Basic).contains("scan.duplex"));
	assert!(!ids(&form, Detail::Advanced).contains("area.position"));
	form.set_duplex(true);
	assert_eq!(form.source().unwrap().kind, SourceKind::FeederDuplex);
	assert_eq!(form.source_entry(), 1);
}

#[test]
fn depth_16_leaves_only_formats_that_can_hold_it() {
	let mut form = form_of(MOCK_FLATBED);
	assert_eq!(form.format, Format::Jpeg);
	form.select_depth(1);
	assert_eq!(form.settings.depth, 16);
	assert_eq!(form.format, Format::Tiff, "JPEG cannot hold 16 bits");
	assert!(!form.format_enabled(Format::Jpeg) && !form.format_enabled(Format::Pdf));
	form.select_format(Format::Jpeg.index());
	assert_eq!(form.format, Format::Tiff);
}

#[test]
fn a_kind_supplies_defaults_but_never_discards_what_was_set_by_hand() {
	let mut form = form_of(MOCK_FLATBED);
	assert_eq!(form.settings.resolution, 300);
	form.apply_kind(Kind::Document);
	assert_eq!(form.settings.resolution, 200);
	assert_eq!(form.format, Format::Pdf);
	assert_eq!(form.size, SizeChoice::Paper("letter".into()));
	form.select_resolution(form.resolutions().iter().position(|d| *d == 600).unwrap());
	form.apply_kind(Kind::Photo);
	assert_eq!(form.settings.resolution, 600, "set by hand, kept");
	assert_eq!(form.format, Format::Jpeg);
	assert_eq!(form.size, SizeChoice::Automatic);
}

#[test]
fn a_range_resolution_offers_custom_and_fits_what_is_typed() {
	let mut form = form_of(MOCK_FILM);
	form.select_source(1);
	assert!(form.resolution_is_range());
	form.select_resolution(form.resolutions().len());
	assert!(
		controls(&form, Detail::Basic)
			.iter()
			.any(|c| c.id() == "scan.resolution-custom")
	);
	form.set_resolution(77);
	assert_eq!(form.settings.resolution, 75, "snapped to the 25 dpi grid");
	form.set_resolution(99_999);
	assert_eq!(form.settings.resolution, 6400);
}

#[test]
fn typing_in_the_area_makes_the_size_custom_and_clamps() {
	let mut form = form_of(MOCK_FLATBED);
	form.set_area(platen_app::settings::AreaField::Width, 5000.0);
	assert_eq!(form.size, SizeChoice::Custom);
	assert!(form.settings.area.w <= 216.0 + 1e-9);
}

// ----- Persistence -----------------------------------------------------------------------------------------------------

fn temp(name: &str) -> PathBuf {
	let dir = std::env::temp_dir().join(format!("platen-test-{}-{name}", std::process::id()));
	let _ = std::fs::remove_dir_all(&dir);
	dir
}

fn app_in(dir: &std::path::Path, device: &str) -> Platen {
	Platen::new()
		.with_date("2026-12-12".into())
		.with_config_dir(dir.to_path_buf())
		.with_scanner(&mut MockBackend::new(), device)
}

#[test]
fn values_persist_per_scanner_and_round_trip() {
	let dir = temp("round-trip");
	let mut app = app_in(&dir, MOCK_FILM);
	let id = OptionId::from("lamp-intensity");
	let _ = app.update(Msg::Option(id.clone(), OptionValue::Int(40)));
	let _ = app.update(Msg::Option(
		OptionId::from("film-type"),
		OptionValue::Text("Slide".into()),
	));
	let _ = app.update(Msg::Template("film_{n}".into()));
	let _ = app.update(Msg::Pick(Pick::Format, Format::Tiff.index()));
	let file = dir.join("scanners/platen-mock-film.toml");
	assert!(file.exists(), "one file per scanner");
	let again = app_in(&dir, MOCK_FILM);
	let form = again.form();
	assert_eq!(form.template, "film_{n}");
	assert_eq!(form.format, Format::Tiff);
	assert_eq!(form.option_value(&id), Some(OptionValue::Int(40)));
	assert_eq!(
		form.option_value(&OptionId::from("film-type")),
		Some(OptionValue::Text("Slide".into()))
	);
	// Another scanner has no file of its own, so it starts from the last settings used on any scanner (PLT-305) and takes
	// none of the Film scanner's own device options.
	let other = app_in(&dir, MOCK_FLATBED);
	assert_eq!(other.form().template, "film_{n}");
	assert_eq!(other.form().format, Format::Tiff);
	assert_eq!(other.form().option_value(&id), None);
	let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_saved_value_that_does_not_fit_a_new_device_is_fitted_and_reported() {
	let dir = temp("refit");
	let mut app = app_in(&dir, MOCK_FLATBED);
	let _ = app.update(Msg::Pick(
		Pick::Resolution,
		app.form()
			.resolutions()
			.iter()
			.position(|d| *d == 1200)
			.unwrap(),
	));
	// The same file read as the Office scanner (which tops out at 600 dpi).
	let flat = dir.join("scanners/platen-mock-flatbed.toml");
	let office = dir.join("scanners/platen-mock-office.toml");
	std::fs::copy(&flat, &office).unwrap();
	let app = app_in(&dir, MOCK_OFFICE);
	assert_eq!(app.form().settings.resolution, 600);
	assert_eq!(app.form().notice, Some(Notice::SavedAdjusted));
	let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_corrupt_file_is_set_aside_and_the_defaults_are_used() {
	let dir = temp("corrupt");
	std::fs::create_dir_all(dir.join("scanners")).unwrap();
	let file = dir.join("scanners/platen-mock-flatbed.toml");
	std::fs::write(&file, "this = is [not toml").unwrap();
	let app = app_in(&dir, MOCK_FLATBED);
	assert_eq!(app.form().notice, Some(Notice::SavedNotRead));
	assert_eq!(app.form().settings.resolution, 300);
	assert!(dir.join("scanners/platen-mock-flatbed.toml.bad").exists());
	assert!(!file.exists());
	let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn slugs_use_the_make_and_model_only() {
	let mut backend = MockBackend::new();
	let list = backend.discover().unwrap();
	let slugs: Vec<String> = list.iter().map(persist::slug).collect();
	assert_eq!(
		slugs,
		[
			"platen-mock-flatbed",
			"platen-mock-office",
			"platen-mock-film"
		]
	);
}

// ----- The whole flow through the backend thread -----------------------------------------------------------------------

/// Feeds every event the thread has sent into the app.
fn drain(app: &mut Platen, events: &mpsc::Receiver<BackendEvent>) {
	while let Ok(event) = events.recv_timeout(Duration::from_millis(300)) {
		let _ = app.update(Msg::Backend(event));
	}
}

#[test]
fn discovery_opens_a_scanner_and_a_source_change_reloads_and_clamps() {
	let (tx, rx) = mpsc::channel();
	let thread = BackendThread::spawn(Box::new(MockBackend::new()), tx);
	let mut app = Platen::new();
	let _ = app.update(Msg::BackendStarted(Handoff::new(thread)));
	drain(&mut app, &rx);
	assert_eq!(app.devices().len(), 3);
	assert!(app.form().caps.is_some(), "the first scanner opened");
	// Open the Office scanner, which hides what its feeder offers until the source is chosen.
	let _ = app.update(Msg::Pick(Pick::Scanner, 1));
	drain(&mut app, &rx);
	assert_eq!(app.form().source().unwrap().kind, SourceKind::Flatbed);
	assert_eq!(app.form().settings.mode, platen_core::ColourMode::Colour);
	assert!(
		!ids(app.form(), Detail::Advanced).contains("device.threshold"),
		"the threshold follows Lineart, and the mode sent was Colour"
	);
	let before = app.form().glass().height;
	let _ = app.update(Msg::Pick(Pick::Source, 1));
	drain(&mut app, &rx);
	assert!(app.form().feeder());
	assert!(
		app.form().glass().height > before,
		"the feeder's own, longer area arrived with the report: {} > {before}",
		app.form().glass().height
	);
	assert_eq!(app.form().settings.area.h, app.form().glass().height);
}

// ----- Pictures --------------------------------------------------------------------------------------------------------

#[test]
fn the_column_of_each_device_in_basic_and_advanced() {
	for (device, name) in [
		(MOCK_FLATBED, "flatbed"),
		(MOCK_OFFICE, "office"),
		(MOCK_FILM, "film"),
	] {
		for (detail, label) in [(Detail::Basic, "basic"), (Detail::Advanced, "advanced")] {
			let mut ui = shown_at(
				app_with(device, detail, 1000.0),
				ThemeId::AfterglowDark,
				"en-CA",
				1120.0,
				1000.0,
			);
			let _ = goldens();
			common::assert_shown(&mut ui, &format!("column/{name}-{label}"), &[1.0]);
		}
	}
}

/// WP-PLT-30 (P10): the Output section with Quality as a slider row, both labels of the counter on one line, and the
/// recent folders and the reset as icon buttons at the end of the path row, the reset only once the folder is not the default.
#[test]
fn goldens_of_the_output_section() {
	let _locale = common::locale_turn();
	for (theme, name) in [
		(ThemeId::AfterglowDark, "dark"),
		(ThemeId::AfterglowLight, "light"),
	] {
		for (state, label) in [
			("default", "default-folder"),
			("changed", "other-folder"),
			("recent", "recent-open"),
		] {
			let mut ui = shown_at(
				app_with(MOCK_FLATBED, Detail::Advanced, 1000.0),
				theme,
				"en-CA",
				1120.0,
				1000.0,
			);
			for section in [
				platen_app::msg::Section::Scan,
				platen_app::msg::Section::Area,
				platen_app::msg::Section::Device,
			] {
				ui.dispatch(Msg::Section(section));
			}
			if state != "default" {
				ui.dispatch(Msg::Folder("/home/someone/Documents/Taxes".to_string()));
				ui.dispatch(Msg::FolderDone);
			}
			if state == "recent" {
				ui.dispatch(Msg::Open(Pick::Recent, true));
			}
			ui.pump();
			common::assert_shown(&mut ui, &format!("column/output-{label}-{name}"), &[1.0]);
		}
	}
}

#[test]
fn the_folder_reset_shows_only_for_a_folder_that_is_not_the_default() {
	let mut ui = shown_at(
		app_with(MOCK_FLATBED, Detail::Advanced, 1000.0),
		ThemeId::AfterglowDark,
		"en-CA",
		1120.0,
		1000.0,
	);
	// Fold Scan and Area so the Output section is in view.
	for section in [
		platen_app::msg::Section::Scan,
		platen_app::msg::Section::Area,
	] {
		ui.dispatch(Msg::Section(section));
	}
	ui.pump();
	assert!(
		!ui.names()
			.iter()
			.any(|name| name == "Reset to the default folder")
	);
	assert!(ui.names().iter().any(|name| name == "Recent folders"));
	ui.dispatch(Msg::Folder("/home/someone/Documents/Taxes".to_string()));
	ui.pump();
	assert!(
		ui.names()
			.iter()
			.any(|name| name == "Reset to the default folder")
	);
	ui.click_named("Reset to the default folder");
	ui.pump();
	assert!(
		!ui.names()
			.iter()
			.any(|name| name == "Reset to the default folder")
	);
}

/// Writes the whole column of each device, tall enough that nothing scrolls, to `PLATEN_EVIDENCE_DIR`. Not a gate:
/// `PLATEN_EVIDENCE_DIR=... cargo test --test settings -- --ignored evidence`.
#[test]
#[ignore = "writes pictures"]
fn evidence_whole_columns() {
	let Some(dir) = std::env::var_os("PLATEN_EVIDENCE_DIR") else {
		return;
	};
	let goldens = lintel_test::golden::Goldens {
		dir: PathBuf::from(&dir),
		failures: PathBuf::from(&dir).join("failures"),
		update: true,
	};
	for (device, name) in [
		(MOCK_FLATBED, "flatbed"),
		(MOCK_OFFICE, "office"),
		(MOCK_FILM, "film"),
	] {
		for (detail, label) in [(Detail::Basic, "basic"), (Detail::Advanced, "advanced")] {
			let mut ui = shown_at(
				app_with(device, detail, 3300.0),
				ThemeId::AfterglowDark,
				"en-CA",
				1120.0,
				3300.0,
			);
			let frame = ui.frame(1.0);
			goldens.assert_frame(&format!("whole-{name}-{label}"), 1.0, &frame);
		}
	}
}
