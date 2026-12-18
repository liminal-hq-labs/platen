// Preferences (WP-PLT-25): the stored values, their effect on the window, the View menu's Theme submenu and the dialog.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Preferences (WP-PLT-25): the stored values and their effect on the window, the View menu's Theme submenu, and the dialog
//! with goldens in both schemes and in `en-XA` and `ar-XB`.

mod common;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use common::{app, assert_shown, locale_turn, overflow, shown_at};
use lintel_core::event::Key;
use lintel_test::Harness;
use lintel_tokens::{Theme, ThemeId};
use platen_app::dialogs::preferences::{self, PreferencesDialog};
use platen_app::i18n;
use platen_app::msg::{Detail, Msg};
use platen_app::settings::prefs::{self, Preferences};
use platen_app::settings::{Format, Units};
use platen_app::theme::ThemeChoice;
use platen_app::view::STYLE;

/// A throwaway config folder.
struct Config(PathBuf);

impl Config {
	fn new(name: &str) -> Config {
		let dir = std::env::temp_dir().join(format!("platen-prefs-{name}-{}", std::process::id()));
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

fn ground(id: ThemeId) -> lintel_tokens::Rgba {
	Theme::load(id).expect("a shipped theme loads").ground()
}

fn window(dir: &Config) -> Harness<platen_app::Platen> {
	shown_at(
		app(Detail::Advanced, 720.0).with_config_dir(dir.0.clone()),
		ThemeId::AfterglowDark,
		"en-CA",
		1120.0,
		720.0,
	)
}

fn now(ui: &mut Harness<platen_app::Platen>) -> lintel_tokens::Rgba {
	ui.runtime().theme().ground()
}

// ----- The stored values -------------------------------------------------------------------------------------------

#[test]
fn the_values_round_trip_through_the_file() {
	let dir = Config::new("round");
	let wanted = Preferences {
		theme: ThemeChoice::Dark,
		folder: Some("/srv/scans".to_string()),
		units: Units::Px,
		format: Format::Tiff,
		..Preferences::default()
	};
	prefs::save(&dir.0, &wanted).unwrap();
	let (read, problem) = prefs::load(&dir.0);
	assert!(problem.is_none());
	assert_eq!(read, wanted);
	let text = std::fs::read_to_string(prefs::file(&dir.0)).unwrap();
	assert!(text.contains("theme = \"dark\""), "{text}");
	assert!(text.contains("units = \"px\""), "{text}");
}

#[test]
fn a_first_run_has_the_defaults_and_no_problem() {
	let dir = Config::new("first");
	let (read, problem) = prefs::load(&dir.0);
	assert!(problem.is_none());
	assert_eq!(read, Preferences::default());
	assert_eq!(read.theme, ThemeChoice::System);
	assert_eq!(read.units, Units::Mm);
	assert_eq!(read.format, Format::Jpeg);
	assert!(read.folder.is_none());
}

#[test]
fn an_unreadable_file_is_set_aside_and_the_defaults_are_used() {
	let dir = Config::new("bad");
	std::fs::write(prefs::file(&dir.0), "theme = \"plaid\"\n").unwrap();
	let (read, problem) = prefs::load(&dir.0);
	assert!(problem.is_some());
	assert_eq!(read, Preferences::default());
	assert!(!prefs::file(&dir.0).exists());
	assert!(dir.0.join("preferences.toml.bad").exists());
}

#[test]
fn a_file_with_missing_or_extra_fields_still_loads() {
	let dir = Config::new("partial");
	std::fs::write(prefs::file(&dir.0), "units = \"in\"\nfuture = 3\n").unwrap();
	let (read, problem) = prefs::load(&dir.0);
	assert!(problem.is_none());
	assert_eq!(read.units, Units::In);
	assert_eq!(read.theme, ThemeChoice::System);
}

#[test]
fn the_folder_falls_back_to_the_pictures_folder_when_empty() {
	let blank = Preferences {
		folder: Some("   ".to_string()),
		..Preferences::default()
	};
	assert_eq!(
		blank.folder_or_default(),
		Preferences::default().folder_or_default()
	);
	assert!(
		Preferences::default()
			.folder_or_default()
			.ends_with("Scans")
	);
}

// ----- Applied at start --------------------------------------------------------------------------------------------

#[test]
fn the_stored_values_are_read_at_start() {
	let dir = Config::new("start");
	prefs::save(
		&dir.0,
		&Preferences {
			theme: ThemeChoice::Light,
			folder: Some("/srv/scans".to_string()),
			units: Units::In,
			format: Format::Png,
			..Preferences::default()
		},
	)
	.unwrap();
	let mut ui = window(&dir);
	// The theme is requested by the window's first appearance report, as the shell sends it.
	ui.event(lintel_core::event::Event::Appearance(
		lintel_core::appearance::Appearance {
			scheme: Some(lintel_tokens::Scheme::Dark),
			..Default::default()
		},
	));
	ui.pump();
	let app = ui.app();
	assert_eq!(app.theme_choice(), ThemeChoice::Light);
	assert_eq!(app.form().units, Units::In);
	assert_eq!(app.form().format, Format::Png);
	assert_eq!(app.form().folder, "/srv/scans");
	assert_eq!(app.form().default_folder, "/srv/scans");
	assert_eq!(now(&mut ui), ground(ThemeId::AfterglowLight));
}

// ----- Live and saved ----------------------------------------------------------------------------------------------

#[test]
fn a_change_from_the_dialog_applies_at_once_and_is_saved() {
	let dir = Config::new("live");
	let mut ui = window(&dir);
	let prefs = Preferences {
		theme: ThemeChoice::Light,
		folder: Some("/srv/scans".to_string()),
		units: Units::Px,
		format: Format::Pdf,
		..Preferences::default()
	};
	ui.dispatch(Msg::Prefs(prefs.clone()));
	ui.pump();
	assert_eq!(now(&mut ui), ground(ThemeId::AfterglowLight));
	let form = ui.app().form();
	assert_eq!((form.units, form.format), (Units::Px, Format::Pdf));
	assert_eq!(
		form.folder, "/srv/scans",
		"the folder was the default, so it follows it"
	);
	assert_eq!(prefs::load(&dir.0).0, prefs);
	// A later start reads the same.
	let again = window(&dir);
	assert_eq!(again.app().preferences(), &prefs);
}

#[test]
fn a_folder_chosen_by_hand_is_not_replaced_by_a_new_default() {
	let dir = Config::new("hand");
	let mut ui = window(&dir);
	ui.dispatch(Msg::Folder("/home/me/special".to_string()));
	ui.dispatch(Msg::Prefs(Preferences {
		folder: Some("/srv/scans".to_string()),
		..Preferences::default()
	}));
	ui.pump();
	assert_eq!(ui.app().form().folder, "/home/me/special");
	assert_eq!(ui.app().form().default_folder, "/srv/scans");
}

#[test]
fn a_format_the_depth_cannot_hold_waits() {
	let dir = Config::new("depth");
	let mut ui = window(&dir);
	ui.dispatch(Msg::Pick(platen_app::msg::Pick::Depth, 1));
	ui.pump();
	assert!(
		ui.app().form().settings.depth > 8,
		"the mock flatbed offers 16 bits"
	);
	ui.dispatch(Msg::Prefs(Preferences {
		format: Format::Jpeg,
		..Preferences::default()
	}));
	ui.pump();
	assert_ne!(ui.app().form().format, Format::Jpeg);
}

// ----- View > Theme --------------------------------------------------------------------------------------------------

#[test]
fn each_theme_choice_changes_the_theme_and_is_remembered() {
	let expected = [
		(ThemeChoice::Afterglow, ThemeId::Afterglow),
		(ThemeChoice::Light, ThemeId::AfterglowLight),
		(ThemeChoice::Charcoal, ThemeId::AfterglowCharcoal),
		(ThemeChoice::Dark, ThemeId::AfterglowDark),
		(ThemeChoice::Classic, ThemeId::AfterglowClassic),
	];
	for (choice, id) in expected {
		let dir = Config::new(&format!("theme-{}", id.as_str()));
		let mut ui = window(&dir);
		ui.dispatch(Msg::Theme(choice));
		ui.pump();
		assert_eq!(now(&mut ui), ground(id), "{choice:?}");
		assert_eq!(prefs::load(&dir.0).0.theme, choice, "{choice:?} is saved");
		let again = window(&dir);
		assert_eq!(
			again.app().theme_choice(),
			choice,
			"{choice:?} is read back"
		);
	}
	assert_ne!(
		ground(ThemeId::Afterglow),
		ground(ThemeId::AfterglowClassic)
	);
}

#[test]
fn the_theme_submenu_is_driven_from_the_keyboard() {
	let dir = Config::new("menu");
	let mut ui = window(&dir);
	ui.click_named("Menu");
	ui.pump();
	// New scan, Choose scanner, Refresh, Presets, then View (Save, Undo and Redo are off and skipped); View's submenu: Basic,
	// Advanced, Glass, Items, Zoom, Theme.
	for _ in 0..5 {
		ui.press(Key::ArrowDown);
	}
	ui.press(Key::ArrowRight);
	for _ in 0..5 {
		ui.press(Key::ArrowDown);
	}
	ui.press(Key::ArrowRight);
	ui.pump();
	let names = ui.names();
	for label in [
		"Follow the system",
		"Light (warm paper)",
		"Charcoal (neutral grey)",
		"Dark (indigo)",
		"Afterglow (near black)",
		"Classic (navy and gold)",
	] {
		assert!(
			names.iter().any(|name| name == label),
			"{label} is in the submenu: {names:?}"
		);
	}
	assert_shown(&mut ui, "prefs/theme-menu", &[1.0]);
	// Follow the system is highlighted on opening; Light is next.
	ui.press(Key::ArrowDown);
	ui.press(Key::Enter);
	ui.pump();
	assert_eq!(ui.app().theme_choice(), ThemeChoice::Light);
	assert_eq!(now(&mut ui), ground(ThemeId::AfterglowLight));
}

#[test]
fn preferences_is_in_the_app_menu_and_does_not_panic_without_a_shell() {
	let dir = Config::new("open");
	let mut ui = window(&dir);
	ui.dispatch(Msg::Preferences);
	ui.pump();
	// A test has no shell to open a window with, so nothing happens and the window is as it was.
	assert_eq!(ui.app().theme_choice(), ThemeChoice::System);
	let mut ui = window(&dir);
	ui.press_with(
		Key::Character(",".into()),
		lintel_core::event::Modifiers::CTRL,
	);
	ui.pump();
}

// ----- The dialog -------------------------------------------------------------------------------------------------------

type Heard = Arc<Mutex<Vec<Preferences>>>;

fn dialog_with(
	prefs: Preferences,
	theme: ThemeId,
	locale: &str,
) -> (Harness<PreferencesDialog>, Heard) {
	let heard: Heard = Arc::default();
	let sink = Arc::clone(&heard);
	let dialog = PreferencesDialog::new(
		prefs,
		STYLE,
		Arc::new(move |prefs| sink.lock().unwrap().push(prefs)),
	);
	let (width, height) = preferences::SIZE;
	let mut ui = Harness::builder()
		.size(width, height)
		.theme(theme)
		.locale(locale)
		.build(dialog);
	i18n::set_locale(locale);
	ui.pump();
	(ui, heard)
}

fn dialog(theme: ThemeId, locale: &str) -> (Harness<PreferencesDialog>, Heard) {
	dialog_with(Preferences::default(), theme, locale)
}

#[test]
fn the_dialog_tells_the_window_after_each_choice() {
	let _turn = locale_turn();
	let (mut ui, heard) = dialog(ThemeId::AfterglowDark, "en-CA");
	ui.click_named("Light (warm paper)");
	// The body scrolls: Format and Units are below the fold.
	ui.wheel(280.0, 300.0, 0.0, 2000.0);
	ui.pump();
	ui.click_named("in");
	ui.click_named("PDF");
	let seen = heard.lock().unwrap().clone();
	assert_eq!(seen.len(), 3, "{seen:?}");
	assert_eq!(seen[0].theme, ThemeChoice::Light);
	assert_eq!(seen[1].units, Units::In);
	assert_eq!(seen[2].format, Format::Pdf);
	assert_eq!(
		seen[2].theme,
		ThemeChoice::Light,
		"each message carries everything"
	);
	assert_eq!(ui.app().preferences(), &seen[2]);
}

#[test]
fn the_dialog_follows_the_theme_it_sets() {
	let _turn = locale_turn();
	let (mut ui, _heard) = dialog(ThemeId::AfterglowDark, "en-CA");
	ui.click_named("Light (warm paper)");
	ui.pump();
	assert_eq!(
		ui.runtime().theme().ground(),
		ground(ThemeId::AfterglowLight)
	);
	ui.click_named("Classic (navy and gold)");
	ui.pump();
	assert_eq!(
		ui.runtime().theme().ground(),
		ground(ThemeId::AfterglowClassic)
	);
}

#[test]
fn typing_a_folder_is_heard_and_an_empty_field_means_the_default() {
	let _turn = locale_turn();
	let (mut ui, heard) = dialog(ThemeId::AfterglowDark, "en-CA");
	ui.click_named("Default folder");
	ui.type_text("/srv/scans");
	assert_eq!(
		heard.lock().unwrap().last().unwrap().folder.as_deref(),
		Some("/srv/scans")
	);
	for _ in 0.."/srv/scans".len() {
		ui.press(Key::Backspace);
	}
	assert_eq!(heard.lock().unwrap().last().unwrap().folder, None);
}

#[test]
fn the_dialog_opens_on_what_is_stored_and_closing_keeps_it() {
	let _turn = locale_turn();
	let stored = Preferences {
		theme: ThemeChoice::Dark,
		folder: Some("/srv/scans".to_string()),
		units: Units::Px,
		format: Format::Png,
		..Preferences::default()
	};
	let (mut ui, heard) = dialog_with(stored.clone(), ThemeId::AfterglowDark, "en-CA");
	assert_eq!(ui.app().preferences(), &stored);
	ui.click_named("Done");
	assert!(
		heard.lock().unwrap().is_empty(),
		"closing sends nothing new"
	);
	assert_eq!(ui.app().preferences(), &stored);
}

#[test]
fn the_dialog_draws_in_both_schemes_and_both_pseudo_locales() {
	let _turn = locale_turn();
	let mut failures = Vec::new();
	let cases = [
		(ThemeId::AfterglowDark, "en-CA", "dark"),
		(ThemeId::AfterglowLight, "en-CA", "light"),
		(ThemeId::AfterglowDark, "en-XA", "en-xa"),
		(ThemeId::AfterglowDark, "ar-XB", "ar-xb"),
	];
	for (theme, locale, name) in cases {
		let stored = Preferences {
			theme: ThemeChoice::Light,
			folder: Some("~/Pictures/Scans/Family".to_string()),
			units: Units::In,
			format: Format::Tiff,
			..Preferences::default()
		};
		let (mut ui, _heard) = dialog_with(stored, theme, locale);
		let key = format!("prefs/dialog-{name}");
		assert_shown(&mut ui, &key, &[1.0]);
		for line in overflow(&mut ui) {
			failures.push(format!("{key}: {line}"));
		}
	}
	i18n::set_locale("en-CA");
	assert!(
		failures.is_empty(),
		"{} spills:\n{}",
		failures.len(),
		failures.join("\n")
	);
}

#[test]
fn the_empty_folder_field_shows_the_default_folder() {
	let _turn = locale_turn();
	let (mut ui, _heard) = dialog(ThemeId::AfterglowDark, "en-CA");
	assert_shown(&mut ui, "prefs/dialog-default-folder", &[1.0]);
}
