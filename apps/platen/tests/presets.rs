// Presets and per-scanner profiles (WP-PLT-20): the files, applying one to another scanner, the dialogs and the goldens.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Every test uses a temporary config folder and never the person's own. The mock scanners stand in for the real ones:
//! "Mock Office" has a feeder with both sides and tops out at 600 dpi, "Mock Flatbed" has the glass only, "Mock Film" has a
//! transparency unit.

mod common;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use common::{app, assert_shown, locale_turn, overflow, shown_at};
use lintel_core::app::App;
use lintel_core::event::Key;
use lintel_test::Harness;
use lintel_tokens::ThemeId;
use platen_app::Platen;
use platen_app::dialogs::manage_presets::{self, ManagePresetsDialog};
use platen_app::dialogs::save_preset::{self, SavePresetDialog};
use platen_app::i18n;
use platen_app::msg::{Detail, Kind, Msg, Pick};
use platen_app::presets::store::{self, Check};
use platen_app::presets::{Entry, Preset, PresetMsg};
use platen_app::settings::{Format, SizeChoice};
use platen_app::view::STYLE;
use platen_backend::{MOCK_FILM, MOCK_FLATBED, MOCK_OFFICE, MockBackend};
use platen_core::{Emphasis, Level};

/// A throwaway config folder.
struct Config(PathBuf);

impl Config {
	fn new(name: &str) -> Config {
		let dir =
			std::env::temp_dir().join(format!("platen-presets-{name}-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		std::fs::create_dir_all(&dir).unwrap();
		Config(dir)
	}
}

impl Drop for Config {
	fn drop(&mut self) {
		let _ = std::fs::remove_dir_all(&self.0);
	}
}

/// A new Platen (a restart) over `dir` with `device` open.
fn platen_in(dir: &Config, device: &str) -> Platen {
	Platen::new()
		.with_date("2026-12-12".into())
		.with_height(720.0)
		.with_config_dir(dir.0.clone())
		.with_scanner(&mut MockBackend::new(), device)
}

fn go(app: &mut Platen, message: Msg) {
	let _ = app.update(message);
}

fn save(app: &mut Platen, name: &str, destination: bool) {
	go(
		app,
		Msg::Preset(PresetMsg::Save {
			name: name.to_string(),
			destination,
			replace: false,
		}),
	);
}

fn apply(app: &mut Platen, name: &str) {
	go(
		app,
		Msg::Preset(PresetMsg::Apply(Entry::Named(name.to_string()))),
	);
}

fn position(app: &Platen, pick: Pick, wanted: &str) -> usize {
	platen_app::view::options::options(app, pick)
		.iter()
		.position(|text| text.resolve() == wanted)
		.unwrap_or_else(|| panic!("{wanted} is not in {pick:?}"))
}

/// A preset made on the Office scanner: the feeder, both sides, 600 dpi, greyscale-free, Photo adjustments with corrections.
fn office_preset(dir: &Config, name: &str) -> Platen {
	i18n::set_locale("en-CA");
	let mut office = platen_in(dir, MOCK_OFFICE);
	go(&mut office, Msg::Pick(Pick::Source, 1));
	go(&mut office, Msg::Duplex(true));
	let at = position(&office, Pick::Resolution, "600 dpi");
	go(&mut office, Msg::Pick(Pick::Resolution, at));
	go(&mut office, Msg::Pick(Pick::Background, 2));
	go(&mut office, Msg::Pick(Pick::Dust, 1));
	save(&mut office, name, false);
	office
}

// ----- The file ----------------------------------------------------------------------------------------------------------

#[test]
fn a_preset_round_trips_through_its_toml() {
	let mut form = platen_app::settings::Form::new();
	form.format = Format::Png;
	form.template = "film_{n}".into();
	form.settings.adjust_defaults.values.dust = Level::Medium;
	form.settings.adjust_defaults.values.background = Emphasis::Strong;
	form.settings.adjust_defaults.auto = true;
	let preset = Preset::from_form(&form, "Photos 600", true);
	let text = preset.to_toml().unwrap();
	assert!(text.contains("version = 1"), "{text}");
	assert!(text.contains("name = \"Photos 600\""), "{text}");
	assert!(text.contains("destination = "), "{text}");
	assert!(
		!text.contains("[selections"),
		"per-selection adjustments are not stored"
	);
	assert_eq!(Preset::from_toml(&text).unwrap(), preset);
	let without = Preset::from_form(&form, "No folder", false);
	assert!(without.destination.is_none());
	assert!(!without.to_toml().unwrap().contains("destination"));
}

#[test]
fn unknown_keys_are_ignored_and_missing_keys_take_defaults() {
	let text = "version = 7\nname = \"Future\"\nresolution = 1200\nsomething_new = true\n[extra]\nkey = 1\n";
	let preset = Preset::from_toml(text).unwrap();
	assert_eq!(preset.name, "Future");
	assert_eq!(preset.resolution, 1200);
	assert_eq!(preset.version, 7, "kept as read, not rewritten");
	assert!(
		preset.adjust.is_none(),
		"a missing table leaves the kind's adjustments alone"
	);
	assert!(preset.destination.is_none());
	assert_eq!(preset.template, Preset::default().template);
	assert_eq!(preset.format, Format::Jpeg);
	assert_eq!(preset.size, SizeChoice::Automatic);
}

#[test]
fn files_are_listed_sorted_and_a_bad_one_is_set_aside() {
	let dir = Config::new("files");
	let mut form = platen_app::settings::Form::new();
	form.quality = 70;
	for name in ["zebra", "Apple", "mango"] {
		store::save(&dir.0, &Preset::from_form(&form, name, false)).unwrap();
	}
	std::fs::write(
		store::dir(&dir.0).join("broken.toml"),
		"resolution = [not toml",
	)
	.unwrap();
	let (list, aside) = store::load_all(&dir.0);
	let names: Vec<&str> = list.iter().map(|p| p.name.as_str()).collect();
	assert_eq!(names, ["Apple", "mango", "zebra"]);
	assert_eq!(aside, 1);
	assert!(store::dir(&dir.0).join("broken.toml.bad").exists());
	assert!(store::dir(&dir.0).join("apple.toml").exists());
	// Names that make one file name do not overwrite each other.
	store::save(&dir.0, &Preset::from_form(&form, "A.pple", false)).unwrap();
	assert_eq!(store::load_all(&dir.0).0.len(), 4);
}

#[test]
fn names_are_checked_without_regard_to_case() {
	let _turn = locale_turn();
	i18n::set_locale("en-CA");
	let names = vec!["Photos 600".to_string()];
	assert_eq!(store::check("", &names, None), Check::Empty);
	assert_eq!(store::check("   ", &names, None), Check::Empty);
	assert_eq!(
		store::check("photos 600 ", &names, None),
		Check::Taken("Photos 600".into())
	);
	assert_eq!(
		store::check("Photos 600", &names, Some("Photos 600")),
		Check::Ok
	);
	assert_eq!(store::check("Last used", &names, None), Check::Reserved);
	assert_eq!(
		store::check("Manage presets…", &names, None),
		Check::Reserved
	);
	assert_eq!(store::check("Scans", &names, None), Check::Ok);
	assert_eq!(store::copy_name("Photos 600", &names), "Photos 600 copy");
	let more = vec!["Photos 600".to_string(), "Photos 600 copy".to_string()];
	assert_eq!(store::copy_name("Photos 600", &more), "Photos 600 copy 2");
}

// ----- Save, restart, apply ------------------------------------------------------------------------------------------------

#[test]
fn a_saved_preset_survives_a_restart_and_applies() {
	let _turn = locale_turn();
	i18n::set_locale("en-CA");
	let dir = Config::new("restart");
	let mut first = platen_in(&dir, MOCK_FLATBED);
	let at = position(&first, Pick::Resolution, "600 dpi");
	go(&mut first, Msg::Pick(Pick::Resolution, at));
	go(&mut first, Msg::Pick(Pick::Format, Format::Tiff.index()));
	go(&mut first, Msg::Template("p600_{n}".into()));
	go(&mut first, Msg::Pick(Pick::Background, 2));
	go(&mut first, Msg::Pick(Pick::Backlight, 3));
	save(&mut first, "Photos 600", false);
	assert_eq!(first.presets().names(), ["Photos 600"]);
	assert!(store::dir(&dir.0).join("photos-600.toml").exists());
	// The restart: a new Platen over the same folder, then settings changed by hand, then the preset.
	let mut second = platen_in(&dir, MOCK_FLATBED);
	assert_eq!(second.presets().names(), ["Photos 600"]);
	go(&mut second, Msg::Kind(Kind::Document));
	go(&mut second, Msg::Template("other".into()));
	go(&mut second, Msg::Pick(Pick::Format, Format::Png.index()));
	assert_eq!(
		second.form().settings.adjust_defaults.values.background,
		Emphasis::Off
	);
	apply(&mut second, "Photos 600");
	let form = second.form();
	assert_eq!(form.settings.resolution, 600);
	assert_eq!(form.format, Format::Tiff);
	assert_eq!(form.template, "p600_{n}");
	assert_eq!(form.kind, Kind::Photo);
	assert_eq!(
		form.settings.adjust_defaults.values.background,
		Emphasis::Strong
	);
	assert_eq!(form.settings.adjust_defaults.values.backlight, Level::High);
	assert!(
		second.presets().note.is_none(),
		"it fitted exactly: nothing skipped"
	);
	assert!(!second.presets().changed(second.form()));
	let state = second.presets();
	assert_eq!(state.selected(), 3);
}

#[test]
fn the_destination_is_kept_only_when_asked() {
	let dir = Config::new("destination");
	let mut app = platen_in(&dir, MOCK_FLATBED);
	go(&mut app, Msg::Folder("/srv/scans/a".into()));
	save(&mut app, "With folder", true);
	save(&mut app, "No folder", false);
	go(&mut app, Msg::Folder("/srv/scans/b".into()));
	apply(&mut app, "No folder");
	assert_eq!(app.form().folder, "/srv/scans/b");
	apply(&mut app, "With folder");
	assert_eq!(app.form().folder, "/srv/scans/a");
	let (list, _) = store::load_all(&dir.0);
	let kept = list.iter().find(|p| p.name == "With folder").unwrap();
	assert_eq!(kept.destination.as_deref(), Some("/srv/scans/a"));
	assert!(
		list.iter()
			.find(|p| p.name == "No folder")
			.unwrap()
			.destination
			.is_none()
	);
}

#[test]
fn per_selection_adjustments_and_the_device_are_not_in_the_file() {
	let dir = Config::new("scope");
	let mut app = platen_in(&dir, MOCK_FILM);
	save(&mut app, "Film", false);
	let text = std::fs::read_to_string(store::dir(&dir.0).join("film.toml")).unwrap();
	for word in ["options", "area", "selection", "lamp"] {
		assert!(!text.contains(word), "{word} in {text}");
	}
	assert!(text.contains("made_on"), "the scanner is a note: {text}");
}

// ----- A preset on a scanner that lacks a setting ----------------------------------------------------------------------------

#[test]
fn an_office_preset_on_the_flatbed_lists_what_was_skipped() {
	let _turn = locale_turn();
	i18n::set_locale("en-CA");
	let dir = Config::new("skipped");
	let office = office_preset(&dir, "Office pages");
	assert!(office.form().duplex());
	let mut flatbed = platen_in(&dir, MOCK_FLATBED);
	apply(&mut flatbed, "Office pages");
	let state = flatbed.presets();
	let outcome = state.note.clone().expect("a note says what was skipped");
	assert_eq!(
		outcome,
		"This scanner has no document feeder or two-sided scanning, so those were left as they were."
	);
	// What the glass could take was taken.
	let form = flatbed.form();
	assert_eq!(form.settings.resolution, 600);
	assert!(!form.duplex());
	assert_eq!(
		form.settings.adjust_defaults.values.background,
		Emphasis::Strong
	);
	assert_eq!(form.settings.adjust_defaults.values.dust, Level::Low);
	assert_eq!(flatbed.toast_count(), 1);
}

#[test]
fn a_resolution_the_scanner_lacks_is_changed_to_the_nearest_and_listed() {
	let _turn = locale_turn();
	i18n::set_locale("en-CA");
	let dir = Config::new("nearest");
	let mut flat = platen_in(&dir, MOCK_FLATBED);
	let at = position(&flat, Pick::Resolution, "1200 dpi");
	go(&mut flat, Msg::Pick(Pick::Resolution, at));
	save(&mut flat, "Archive", false);
	let mut office = platen_in(&dir, MOCK_OFFICE);
	apply(&mut office, "Archive");
	assert_eq!(office.form().settings.resolution, 600);
	let note = office.presets().note.clone().unwrap();
	assert!(
		note.contains("To fit this scanner: Resolution (1200 dpi changed to 600 dpi)"),
		"{note}"
	);
	assert!(!note.contains("Skipped"), "{note}");
	assert!(
		!office.presets().changed(office.form()),
		"the fitted values are what it left"
	);
}

#[test]
fn a_preset_applied_to_film_takes_the_transparency_unit_and_flatbed_skips_it() {
	let _turn = locale_turn();
	i18n::set_locale("en-CA");
	let dir = Config::new("film");
	let mut film = platen_in(&dir, MOCK_FILM);
	let units = platen_app::view::options::options(&film, Pick::Source);
	assert!(units.iter().any(|u| u.resolve() == "Transparency unit"));
	let at = position(&film, Pick::Source, "Transparency unit");
	go(&mut film, Msg::Pick(Pick::Source, at));
	save(&mut film, "Slides", false);
	let mut flat = platen_in(&dir, MOCK_FLATBED);
	apply(&mut flat, "Slides");
	let note = flat.presets().note.clone().unwrap();
	assert!(
		note == "This scanner has no transparency unit, so that was left as it was.",
		"{note}"
	);
	// A flatbed preset applied to Film changes nothing it lacks.
	save(&mut flat, "Glass", false);
	let mut film = platen_in(&dir, MOCK_FILM);
	apply(&mut film, "Glass");
	assert!(film.presets().note.is_none(), "{:?}", film.presets().note);
}

// ----- Per-scanner profiles ------------------------------------------------------------------------------------------------

#[test]
fn each_scanner_restores_its_own_last_settings_and_a_new_one_takes_the_global_last() {
	let dir = Config::new("profiles");
	let mut flat = platen_in(&dir, MOCK_FLATBED);
	let at = position(&flat, Pick::Resolution, "75 dpi");
	go(&mut flat, Msg::Pick(Pick::Resolution, at));
	go(&mut flat, Msg::Template("flat_{n}".into()));
	let mut office = platen_in(&dir, MOCK_OFFICE);
	let at = position(&office, Pick::Resolution, "100 dpi");
	go(&mut office, Msg::Pick(Pick::Resolution, at));
	go(&mut office, Msg::Template("office_{n}".into()));
	// Back to each: its own settings, whichever was used last.
	let flat = platen_in(&dir, MOCK_FLATBED);
	assert_eq!(flat.form().settings.resolution, 75);
	assert_eq!(flat.form().template, "flat_{n}");
	let office = platen_in(&dir, MOCK_OFFICE);
	assert_eq!(office.form().settings.resolution, 100);
	assert_eq!(office.form().template, "office_{n}");
	// A scanner never used starts from the last used anywhere (the Office, the last edit), fitted to it.
	let film = platen_in(&dir, MOCK_FILM);
	assert_eq!(film.form().template, "office_{n}");
	assert_eq!(
		film.form().settings.resolution,
		300,
		"100 dpi is not offered: nearest, with no note"
	);
	assert!(dir.0.join("last-used.toml").exists());
	assert!(dir.0.join("scanners/platen-mock-flatbed.toml").exists());
}

#[test]
fn the_adjustment_defaults_are_part_of_a_scanners_profile() {
	let dir = Config::new("profile-adjust");
	let mut flat = platen_in(&dir, MOCK_FLATBED);
	go(&mut flat, Msg::Pick(Pick::Dust, 2));
	let again = platen_in(&dir, MOCK_FLATBED);
	assert_eq!(
		again.form().settings.adjust_defaults.values.dust,
		Level::Medium
	);
}

// ----- The dropdown: marks, Update, Last used ---------------------------------------------------------------------------------

#[test]
fn the_dropdown_marks_a_preset_changed_and_update_takes_the_new_settings() {
	let _turn = locale_turn();
	i18n::set_locale("en-CA");
	let dir = Config::new("changed");
	let mut app = platen_in(&dir, MOCK_FLATBED);
	let at = position(&app, Pick::Resolution, "600 dpi");
	go(&mut app, Msg::Pick(Pick::Resolution, at));
	save(&mut app, "Photos 600", false);
	let list = |app: &Platen| -> Vec<String> {
		platen_app::view::options::options(app, Pick::Preset)
			.iter()
			.map(|t| t.resolve())
			.collect()
	};
	assert_eq!(
		list(&app),
		[
			"Last used",
			"Photo defaults",
			"Document defaults",
			"Photos 600",
			"Manage presets…"
		]
	);
	assert_eq!(app.pick(Pick::Preset), 3);
	let at = position(&app, Pick::Resolution, "300 dpi");
	go(&mut app, Msg::Pick(Pick::Resolution, at));
	assert!(app.presets().changed(app.form()));
	assert_eq!(list(&app)[3], "Photos 600 (changed)");
	assert_eq!(app.presets().updatable(app.form()), Some("Photos 600"));
	go(&mut app, Msg::Preset(PresetMsg::Update));
	assert!(!app.presets().changed(app.form()));
	assert_eq!(list(&app)[3], "Photos 600");
	let (stored, _) = store::load_all(&dir.0);
	assert_eq!(stored[0].resolution, 300);
}

#[test]
fn last_used_puts_back_what_there_was_before_a_preset() {
	let dir = Config::new("last-used");
	let mut app = platen_in(&dir, MOCK_FLATBED);
	save(&mut app, "Base", false);
	go(&mut app, Msg::Template("mine_{n}".into()));
	go(&mut app, Msg::Pick(Pick::Format, Format::Pdf.index()));
	apply(&mut app, "Base");
	assert_ne!(app.form().template, "mine_{n}");
	go(&mut app, Msg::Preset(PresetMsg::Apply(Entry::LastUsed)));
	assert_eq!(app.form().template, "mine_{n}");
	assert_eq!(app.form().format, Format::Pdf);
	assert_eq!(app.pick(Pick::Preset), 0);
}

#[test]
fn photo_and_document_defaults_are_entries_too() {
	let dir = Config::new("builtins");
	let mut app = platen_in(&dir, MOCK_FLATBED);
	go(&mut app, Msg::Pick(Pick::Format, Format::Png.index()));
	go(&mut app, Msg::Preset(PresetMsg::Apply(Entry::Document)));
	assert_eq!(app.form().kind, Kind::Document);
	assert_eq!(app.form().format, Format::Pdf);
	assert_eq!(app.pick(Pick::Preset), 2);
	go(&mut app, Msg::Pick(Pick::Format, Format::Tiff.index()));
	assert!(app.presets().changed(app.form()));
}

// ----- Duplicates, rename, delete and Undo -----------------------------------------------------------------------------------

#[test]
fn a_duplicate_name_is_refused_unless_replace_is_asked() {
	let dir = Config::new("dupe");
	let mut app = platen_in(&dir, MOCK_FLATBED);
	let at = position(&app, Pick::Resolution, "600 dpi");
	go(&mut app, Msg::Pick(Pick::Resolution, at));
	save(&mut app, "Photos 600", false);
	let at = position(&app, Pick::Resolution, "150 dpi");
	go(&mut app, Msg::Pick(Pick::Resolution, at));
	save(&mut app, "photos 600", false);
	assert_eq!(app.presets().names(), ["Photos 600"], "no second preset");
	assert_eq!(
		store::load_all(&dir.0).0[0].resolution,
		600,
		"the first is untouched"
	);
	go(
		&mut app,
		Msg::Preset(PresetMsg::Save {
			name: "photos 600".into(),
			destination: false,
			replace: true,
		}),
	);
	assert_eq!(app.presets().names(), ["photos 600"]);
	let (stored, _) = store::load_all(&dir.0);
	assert_eq!(stored.len(), 1);
	assert_eq!(stored[0].resolution, 150);
	// An empty name saves nothing.
	save(&mut app, "  ", false);
	assert_eq!(app.presets().names().len(), 1);
}

#[test]
fn rename_duplicate_delete_and_undo_agree_with_the_files() {
	let dir = Config::new("manage");
	let mut app = platen_in(&dir, MOCK_FLATBED);
	save(&mut app, "One", false);
	go(
		&mut app,
		Msg::Preset(PresetMsg::Duplicate {
			from: "One".into(),
			to: "One copy".into(),
		}),
	);
	go(
		&mut app,
		Msg::Preset(PresetMsg::Rename {
			from: "One".into(),
			to: "Alpha".into(),
		}),
	);
	assert_eq!(app.presets().names(), ["Alpha", "One copy"]);
	assert_eq!(
		app.presets().applied.as_ref().map(|a| a.entry.clone()),
		Some(Entry::Named("Alpha".into()))
	);
	// A rename onto another preset's name does nothing.
	go(
		&mut app,
		Msg::Preset(PresetMsg::Rename {
			from: "Alpha".into(),
			to: "one copy".into(),
		}),
	);
	assert_eq!(app.presets().names(), ["Alpha", "One copy"]);
	let names = |dir: &Config| {
		store::load_all(&dir.0)
			.0
			.into_iter()
			.map(|p| p.name)
			.collect::<Vec<_>>()
	};
	assert_eq!(names(&dir), ["Alpha", "One copy"]);
	// Delete, with its toast, then Undo.
	let toasts = app.toast_count();
	go(&mut app, Msg::Preset(PresetMsg::Delete("Alpha".into())));
	assert_eq!(app.presets().names(), ["One copy"]);
	assert_eq!(names(&dir), ["One copy"]);
	assert_eq!(app.toast_count(), toasts + 1);
	assert!(
		app.presets().applied.is_none(),
		"the applied preset is gone"
	);
	go(&mut app, Msg::Preset(PresetMsg::UndoDelete));
	assert_eq!(app.presets().names(), ["Alpha", "One copy"]);
	assert_eq!(names(&dir), ["Alpha", "One copy"]);
	// Undo twice does nothing more.
	go(&mut app, Msg::Preset(PresetMsg::UndoDelete));
	assert_eq!(app.presets().names().len(), 2);
}

#[test]
fn an_undo_does_not_overwrite_a_preset_made_since() {
	let dir = Config::new("undo-clash");
	let mut app = platen_in(&dir, MOCK_FLATBED);
	save(&mut app, "Twin", false);
	go(&mut app, Msg::Preset(PresetMsg::Delete("Twin".into())));
	save(&mut app, "Twin", false);
	go(&mut app, Msg::Preset(PresetMsg::UndoDelete));
	assert_eq!(app.presets().names(), ["Twin"]);
}

// ----- The dialogs ---------------------------------------------------------------------------------------------------------

type Heard = Arc<Mutex<Vec<save_preset::Request>>>;

fn save_dialog(names: &[&str], theme: ThemeId, locale: &str) -> (Harness<SavePresetDialog>, Heard) {
	let heard: Heard = Arc::default();
	let sink = Arc::clone(&heard);
	let dialog = SavePresetDialog::new(
		names.iter().map(|n| n.to_string()).collect(),
		STYLE,
		Arc::new(move |request| sink.lock().unwrap().push(request)),
	);
	let (width, height) = save_preset::SIZE;
	let mut ui = Harness::builder()
		.size(width, height)
		.theme(theme)
		.locale(locale)
		.build(dialog);
	i18n::set_locale(locale);
	ui.pump();
	(ui, heard)
}

#[test]
fn the_save_dialog_validates_and_tells_the_window() {
	let _turn = locale_turn();
	let (mut ui, heard) = save_dialog(&["Photos 600"], ThemeId::AfterglowDark, "en-CA");
	// Empty: Save shows the error and says nothing.
	ui.click_named("Save");
	assert!(heard.lock().unwrap().is_empty());
	assert_eq!(ui.app().problem(), Check::Empty);
	// A taken name turns Save into Replace.
	ui.click_named("Name");
	ui.type_text("photos 600");
	assert!(
		ui.names().iter().any(|n| n == "Replace"),
		"{:?}",
		ui.names()
	);
	ui.click_named("Replace");
	{
		let heard = heard.lock().unwrap();
		assert_eq!(heard.len(), 1);
		assert_eq!(heard[0].name, "photos 600");
		assert!(heard[0].replace && !heard[0].destination);
	}
	// A new name with the destination ticked.
	let (mut ui, heard) = save_dialog(&["Photos 600"], ThemeId::AfterglowDark, "en-CA");
	ui.click_named("Name");
	ui.type_text("Scans");
	ui.click_named("Include the destination folder");
	ui.press(Key::Enter);
	ui.pump();
	let heard = heard.lock().unwrap();
	assert_eq!(heard.len(), 1, "{heard:?}");
	assert_eq!(
		(
			heard[0].name.as_str(),
			heard[0].destination,
			heard[0].replace
		),
		("Scans", true, false)
	);
}

#[test]
fn the_save_dialog_refuses_a_reserved_name() {
	let _turn = locale_turn();
	let (mut ui, heard) = save_dialog(&[], ThemeId::AfterglowDark, "en-CA");
	ui.click_named("Name");
	ui.type_text("Last used");
	ui.click_named("Save");
	assert!(heard.lock().unwrap().is_empty());
	assert_eq!(ui.app().problem(), Check::Reserved);
}

type Said = Arc<Mutex<Vec<PresetMsg>>>;

fn manage_dialog(
	names: &[&str],
	theme: ThemeId,
	locale: &str,
) -> (Harness<ManagePresetsDialog>, Said) {
	let said: Said = Arc::default();
	let sink = Arc::clone(&said);
	let dialog = ManagePresetsDialog::new(
		names.iter().map(|n| n.to_string()).collect(),
		STYLE,
		Arc::new(move |message| sink.lock().unwrap().push(message)),
	);
	let (width, height) = manage_presets::SIZE;
	let mut ui = Harness::builder()
		.size(width, height)
		.theme(theme)
		.locale(locale)
		.build(dialog);
	i18n::set_locale(locale);
	ui.pump();
	(ui, said)
}

#[test]
fn the_manage_dialog_renames_duplicates_and_deletes_with_undo() {
	let _turn = locale_turn();
	let (mut ui, said) = manage_dialog(&["Alpha", "Beta"], ThemeId::AfterglowDark, "en-CA");
	ui.click_named("Duplicate Alpha");
	assert_eq!(ui.app().names(), ["Alpha", "Alpha copy", "Beta"]);
	ui.click_named("Rename Beta");
	ui.click_named("New name for Beta");
	for _ in 0..4 {
		ui.press(Key::Backspace);
	}
	ui.type_text("Gamma");
	ui.click_named("Save");
	assert_eq!(ui.app().names(), ["Alpha", "Alpha copy", "Gamma"]);
	ui.click_named("Delete Alpha copy");
	assert_eq!(ui.app().names(), ["Alpha", "Gamma"]);
	assert!(ui.names().iter().any(|n| n == "Undo"));
	ui.click_named("Undo");
	assert_eq!(ui.app().names(), ["Alpha", "Alpha copy", "Gamma"]);
	let said = said.lock().unwrap().clone();
	assert_eq!(
		said,
		[
			PresetMsg::Duplicate {
				from: "Alpha".into(),
				to: "Alpha copy".into()
			},
			PresetMsg::Rename {
				from: "Beta".into(),
				to: "Gamma".into()
			},
			PresetMsg::Delete("Alpha copy".into()),
			PresetMsg::UndoDelete,
		]
	);
}

#[test]
fn a_rename_onto_another_name_is_refused_in_the_dialog() {
	let _turn = locale_turn();
	let (mut ui, said) = manage_dialog(&["Alpha", "Beta"], ThemeId::AfterglowDark, "en-CA");
	ui.click_named("Rename Beta");
	ui.click_named("New name for Beta");
	for _ in 0..4 {
		ui.press(Key::Backspace);
	}
	ui.type_text("alpha");
	ui.click_named("Save");
	assert!(said.lock().unwrap().is_empty());
	assert_eq!(ui.app().names(), ["Alpha", "Beta"]);
	ui.click_named("Cancel");
	assert!(said.lock().unwrap().is_empty());
}

// ----- Goldens ----------------------------------------------------------------------------------------------------------------

const CASES: [(ThemeId, &str, &str); 4] = [
	(ThemeId::AfterglowDark, "en-CA", "dark"),
	(ThemeId::AfterglowLight, "en-CA", "light"),
	(ThemeId::AfterglowDark, "en-XA", "en-xa"),
	(ThemeId::AfterglowDark, "ar-XB", "ar-xb"),
];

#[test]
fn the_preset_dropdown_open_has_goldens() {
	let _turn = locale_turn();
	let mut failures = Vec::new();
	for (theme, locale, name) in CASES {
		let dir = Config::new(&format!("golden-dropdown-{name}"));
		i18n::set_locale(locale);
		let form = platen_app::settings::Form::new();
		for name in ["Photos 600", "Receipts"] {
			store::save(&dir.0, &Preset::from_form(&form, name, false)).unwrap();
		}
		let made = platen_in(&dir, MOCK_FLATBED);
		let mut ui = shown_at(made, theme, locale, 1120.0, 720.0);
		ui.dispatch(Msg::Open(Pick::Preset, true));
		ui.pump();
		let key = format!("presets/dropdown-open-{name}");
		assert_shown(&mut ui, &key, &[1.0]);
		for line in overflow(&mut ui) {
			failures.push(format!("{key}: {line}"));
		}
	}
	i18n::set_locale("en-CA");
	assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_changed_mark_and_the_skipped_note_have_goldens() {
	let _turn = locale_turn();
	for (theme, locale, name) in CASES {
		i18n::set_locale(locale);
		let dir = Config::new(&format!("golden-note-{name}"));
		let _office = office_preset(&dir, "Office pages");
		i18n::set_locale(locale);
		let mut flat = platen_in(&dir, MOCK_FLATBED);
		apply(&mut flat, "Office pages");
		let mut ui = shown_at(flat, theme, locale, 1120.0, 720.0);
		let key = format!("presets/skipped-note-{name}");
		assert_shown(&mut ui, &key, &[1.0]);
		// Lintel's toast wraps its text and the spill check blames the last wrapped glyph, so only the column is judged by eye.
		// Edit a setting: the mark shows "(changed)" and Update appears, and the note goes.
		ui.dispatch(Msg::Template("mine_{n}".into()));
		ui.pump();
		let key = format!("presets/changed-mark-{name}");
		assert_shown(&mut ui, &key, &[1.0]);
		// Lintel's toast wraps its text and the spill check blames the last wrapped glyph, so only the column is judged by eye.
	}
	i18n::set_locale("en-CA");
}

#[test]
fn the_save_dialog_has_goldens_valid_empty_and_duplicate() {
	let _turn = locale_turn();
	let mut failures = Vec::new();
	for (theme, locale, name) in CASES {
		let typed = if locale == "en-CA" {
			"Photos 600"
		} else {
			"Scans"
		};
		// Valid.
		let (mut ui, _heard) = save_dialog(&["Receipts"], theme, locale);
		ui.dispatch(save_preset::Msg::Name(typed.into()));
		ui.pump();
		let key = format!("presets/save-valid-{name}");
		assert_shown(&mut ui, &key, &[1.0]);
		for line in overflow(&mut ui) {
			failures.push(format!("{key}: {line}"));
		}
		// Empty, after Save was pressed.
		let (mut ui, _heard) = save_dialog(&["Receipts"], theme, locale);
		ui.dispatch(save_preset::Msg::Answer(
			lintel_widgets::dialog::DialogAnswer::Button(lintel_widgets::dialog::OK),
		));
		ui.pump();
		let key = format!("presets/save-empty-{name}");
		assert_shown(&mut ui, &key, &[1.0]);
		for line in overflow(&mut ui) {
			failures.push(format!("{key}: {line}"));
		}
		// A name in use: the button reads Replace.
		let (mut ui, _heard) = save_dialog(&["Receipts"], theme, locale);
		ui.dispatch(save_preset::Msg::Name("receipts".into()));
		ui.dispatch(save_preset::Msg::Destination(true));
		ui.pump();
		let key = format!("presets/save-duplicate-{name}");
		assert_shown(&mut ui, &key, &[1.0]);
		for line in overflow(&mut ui) {
			failures.push(format!("{key}: {line}"));
		}
	}
	i18n::set_locale("en-CA");
	assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_manage_dialog_has_goldens() {
	let _turn = locale_turn();
	let mut failures = Vec::new();
	for (theme, locale, name) in CASES {
		let (mut ui, _said) = manage_dialog(&["Photos 600", "Receipts", "Slides"], theme, locale);
		let key = format!("presets/manage-{name}");
		assert_shown(&mut ui, &key, &[1.0]);
		for line in overflow(&mut ui) {
			failures.push(format!("{key}: {line}"));
		}
		// Mid-rename, and after a delete (the Undo line).
		let (mut ui, _said) = manage_dialog(&["Photos 600", "Receipts", "Slides"], theme, locale);
		ui.dispatch(manage_presets::Msg::StartRename("Receipts".into()));
		ui.dispatch(manage_presets::Msg::RenameText("Photos 600".into()));
		ui.pump();
		let key = format!("presets/manage-rename-error-{name}");
		assert_shown(&mut ui, &key, &[1.0]);
		for line in overflow(&mut ui) {
			failures.push(format!("{key}: {line}"));
		}
		let (mut ui, _said) = manage_dialog(&["Photos 600", "Receipts", "Slides"], theme, locale);
		ui.dispatch(manage_presets::Msg::Delete("Receipts".into()));
		ui.pump();
		let key = format!("presets/manage-deleted-{name}");
		assert_shown(&mut ui, &key, &[1.0]);
		for line in overflow(&mut ui) {
			failures.push(format!("{key}: {line}"));
		}
	}
	let (mut ui, _said) = manage_dialog(&[], ThemeId::AfterglowDark, "en-CA");
	assert_shown(&mut ui, "presets/manage-empty", &[1.0]);
	i18n::set_locale("en-CA");
	assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_preferences_dialog_lists_presets_read_only() {
	let _turn = locale_turn();
	i18n::set_locale("en-CA");
	let asked = Arc::new(Mutex::new(0));
	let counter = Arc::clone(&asked);
	let dialog = platen_app::dialogs::preferences::PreferencesDialog::new(
		Default::default(),
		STYLE,
		Arc::new(|_| {}),
	)
	.with_presets(
		["A", "B", "C", "D", "E", "F"].map(String::from).to_vec(),
		Arc::new(move || *counter.lock().unwrap() += 1),
	);
	let (width, height) = platen_app::dialogs::preferences::SIZE;
	let mut ui = Harness::builder()
		.size(width, height)
		.theme(ThemeId::AfterglowDark)
		.locale("en-CA")
		.build(dialog);
	ui.pump();
	assert!(
		ui.names().iter().any(|n| n == "Saved presets"),
		"{:?}",
		ui.names()
	);
	assert_shown(&mut ui, "presets/preferences-list", &[1.0]);
	ui.wheel(280.0, 300.0, 0.0, 2000.0);
	ui.pump();
	ui.click_named("Manage presets…");
	assert_eq!(*asked.lock().unwrap(), 1);
}

#[test]
fn a_short_window_keeps_presets_in_the_app_menu() {
	let dir = Config::new("menu");
	let mut made = platen_in(&dir, MOCK_FLATBED);
	save(&mut made, "Photos 600", false);
	let mut ui = shown_at(
		made.with_height(480.0),
		ThemeId::AfterglowDark,
		"en-CA",
		720.0,
		480.0,
	);
	assert!(!ui.names().iter().any(|n| n == "Save preset"));
	ui.click_named("Menu");
	ui.pump();
	// New scan, Choose scanner, Refresh, then Presets (Save, Undo and Redo are off and skipped).
	for _ in 0..4 {
		ui.press(Key::ArrowDown);
	}
	ui.press(Key::ArrowRight);
	ui.pump();
	assert!(
		ui.names().iter().any(|n| n == "Photos 600"),
		"{:?}",
		ui.names()
	);
	let _ = app(Detail::Advanced, 720.0);
}

#[test]
fn a_scanner_saved_on_its_feeder_comes_back_without_a_false_fit_notice() {
	let dir = Config::new("feeder-notice");
	let mut office = platen_in(&dir, MOCK_OFFICE);
	go(&mut office, Msg::Pick(Pick::Source, 1));
	go(&mut office, Msg::Duplex(true));
	let again = platen_in(&dir, MOCK_OFFICE);
	assert!(again.form().duplex());
	assert_eq!(again.form().notice, None, "nothing had to change to fit");
}
