// The theme ladder's names and mapping, and the optional `theme-override.toml` (WP-PLT-27): read at start, every problem
// reported, Reset sets the file aside.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The theme ladder (Light, Charcoal, Dark, Afterglow, then Classic), "Follow the system" mapping to Afterglow Dark or Light,
//! and the colour override file: a valid one, an unknown role, a bad colour, one that breaks contrast, and Reset.

mod common;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use common::{app, assert_shown, locale_turn, shown_at};
use lintel_test::Harness;
use lintel_tokens::{Scheme, ThemeId};
use platen_app::dialogs::preferences::{PreferencesDialog, theme_label};
use platen_app::i18n;
use platen_app::msg::Detail;
use platen_app::settings::prefs::{self, Preferences};
use platen_app::theme::{
	self, OVERRIDE_FILE, OVERRIDE_OFF, OverrideState, Report, Reset, ThemeChoice,
};
use platen_app::view::STYLE;

/// A throwaway config folder, holding `theme-override.toml` when given text.
struct Config(PathBuf);

impl Config {
	fn new(name: &str, file: Option<&str>) -> Config {
		let dir = std::env::temp_dir().join(format!("platen-over-{name}-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		std::fs::create_dir_all(&dir).unwrap();
		if let Some(text) = file {
			std::fs::write(dir.join(OVERRIDE_FILE), text).unwrap();
		}
		Config(dir)
	}
}

impl Drop for Config {
	fn drop(&mut self) {
		let _ = std::fs::remove_dir_all(&self.0);
	}
}

#[test]
fn the_choices_are_the_ladder_lightest_to_darkest_between_follow_the_system_and_classic() {
	assert_eq!(
		ThemeChoice::ALL.map(|choice| theme::resolved(choice, Some(Scheme::Dark))),
		[
			ThemeId::AfterglowDark,
			ThemeId::AfterglowLight,
			ThemeId::AfterglowCharcoal,
			ThemeId::AfterglowDark,
			ThemeId::Afterglow,
			ThemeId::AfterglowClassic,
		]
	);
	let ladder: Vec<ThemeId> = ThemeChoice::ALL[1..5]
		.iter()
		.map(|choice| theme::resolved(*choice, None))
		.collect();
	assert_eq!(ladder, ThemeId::LADDER);
	for choice in &ThemeChoice::ALL[1..] {
		assert_eq!(ThemeChoice::of(theme::resolved(*choice, None)), *choice);
	}
}

#[test]
fn the_system_mapping_is_lintels() {
	assert_eq!(
		theme::resolved(ThemeChoice::System, Some(Scheme::Dark)),
		ThemeId::AfterglowDark
	);
	assert_eq!(
		theme::resolved(ThemeChoice::System, Some(Scheme::Light)),
		ThemeId::AfterglowLight
	);
	assert_eq!(
		theme::resolved(ThemeChoice::System, None),
		ThemeId::AfterglowDark
	);
}

#[test]
fn only_follow_the_system_follows_the_desktop_from_the_start() {
	for choice in ThemeChoice::ALL {
		assert_eq!(
			theme::follows_system(choice),
			choice == ThemeChoice::System,
			"{choice:?}"
		);
	}
}

#[test]
fn the_labels_carry_their_hints() {
	let _turn = locale_turn();
	i18n::set_locale("en-CA");
	let labels: Vec<String> = ThemeChoice::ALL
		.iter()
		.map(|choice| theme_label(*choice).resolve())
		.collect();
	assert_eq!(
		labels,
		[
			"Follow the system",
			"Light (warm paper)",
			"Charcoal (neutral grey)",
			"Dark (indigo)",
			"Afterglow (near black)",
			"Classic (navy and gold)",
		]
	);
}

#[test]
fn an_old_preferences_file_keeps_the_look_it_named() {
	let dir = Config::new("migrate", None);
	for (old, now) in [
		("dark", ThemeChoice::Afterglow),
		("violet", ThemeChoice::Dark),
		("light", ThemeChoice::Light),
	] {
		std::fs::write(
			prefs::file(&dir.0),
			format!("version = 1\ntheme = \"{old}\"\n"),
		)
		.unwrap();
		let (read, problem) = prefs::load(&dir.0);
		assert!(problem.is_none());
		assert_eq!(read.theme, now, "version 1 {old}");
	}
	std::fs::write(prefs::file(&dir.0), "version = 2\ntheme = \"dark\"\n").unwrap();
	assert_eq!(prefs::load(&dir.0).0.theme, ThemeChoice::Dark);
}

// ----- The override file ---------------------------------------------------------------------------------------------

const VALID: &str = "surface.app = \"#000000\"\naccent.accent = \"#ff8800\"\n";

#[test]
fn a_valid_file_is_applied() {
	let dir = Config::new("valid", Some(VALID));
	let mut state = OverrideState::read(&dir.0);
	assert_eq!(state.verify(ThemeId::AfterglowDark), None);
	assert_eq!(
		state.report(ThemeId::AfterglowDark),
		Report::Applied(2),
		"{state:?}"
	);
	let themed = state.theme(ThemeId::AfterglowDark).unwrap();
	assert!(themed.override_applied());
	assert_eq!(
		themed.ground(),
		lintel_tokens::Rgba::parse("#000000").unwrap()
	);
}

#[test]
fn tables_work_as_well_as_dotted_names() {
	let dir = Config::new("tables", Some("[surface]\napp = \"#000000\"\n"));
	let state = OverrideState::read(&dir.0);
	assert!(state.error.is_none(), "{state:?}");
	assert_eq!(state.active.as_ref().map(|over| over.len()), Some(1));
}

#[test]
fn no_file_is_no_override() {
	let dir = Config::new("none", None);
	let state = OverrideState::read(&dir.0);
	assert_eq!(state.report(ThemeId::AfterglowDark), Report::NoFile);
	assert!(!state.resettable());
}

#[test]
fn an_unknown_role_is_reported_and_nothing_is_applied() {
	let dir = Config::new(
		"role",
		Some("surface.appp = \"#000000\"\nsurface.app = \"#101010\"\n"),
	);
	let state = OverrideState::read(&dir.0);
	assert!(state.active.is_none());
	let Report::NotApplied(why) = state.report(ThemeId::AfterglowDark) else {
		panic!("{state:?}");
	};
	assert!(why.contains("surface.appp"), "{why}");
	assert!(state.resettable());
}

#[test]
fn every_bad_colour_is_listed() {
	let dir = Config::new(
		"colour",
		Some("surface.app = \"not a colour\"\ntext.primary = 5\n"),
	);
	let state = OverrideState::read(&dir.0);
	let why = state.error.expect("reported");
	assert!(why.contains("surface.app"), "{why}");
	assert!(why.contains("text.primary"), "{why}");
	assert_eq!(why.lines().count(), 2, "{why}");
}

#[test]
fn a_file_that_is_not_toml_is_reported() {
	let dir = Config::new("syntax", Some("this is = = not toml\n"));
	let state = OverrideState::read(&dir.0);
	assert!(state.error.expect("reported").contains("not valid TOML"));
}

#[test]
fn a_file_that_breaks_contrast_is_reported_and_dropped() {
	// Dark text on a dark ground.
	let dir = Config::new(
		"contrast",
		Some("text.primary = \"#202030\"\ntext.secondary = \"#202030\"\n"),
	);
	let mut state = OverrideState::read(&dir.0);
	assert!(state.active.is_some(), "it reads");
	let problem = state
		.verify(ThemeId::AfterglowDark)
		.expect("breaks contrast");
	assert!(problem.contains("contrast"), "{problem}");
	assert!(state.active.is_none(), "the window starts without it");
	let Report::NotApplied(short) = state.report(ThemeId::Afterglow) else {
		panic!("{state:?}");
	};
	assert!(short.contains("and ") && short.contains("more"), "{short}");
	assert!(
		short.len() < problem.len(),
		"Preferences lists the first few; standard error has them all"
	);
	assert!(
		!state
			.theme(ThemeId::AfterglowDark)
			.unwrap()
			.override_applied(),
		"drawn plain"
	);
}

#[test]
fn reset_sets_the_file_aside_and_keeps_it() {
	let dir = Config::new("reset", Some(VALID));
	let mut state = OverrideState::read(&dir.0);
	let outcome = state.reset().expect("there was a file");
	assert_eq!(outcome, Reset::Renamed(dir.0.join(OVERRIDE_OFF)));
	assert!(!dir.0.join(OVERRIDE_FILE).exists());
	assert_eq!(
		std::fs::read_to_string(dir.0.join(OVERRIDE_OFF)).unwrap(),
		VALID,
		"the owner's file is kept as it was"
	);
	assert!(state.active.is_none());
	assert!(!state.resettable());
	assert!(matches!(
		state.report(ThemeId::AfterglowDark),
		Report::Off(_)
	));
}

#[test]
fn the_app_reads_the_file_with_its_config_folder() {
	let dir = Config::new("app", Some(VALID));
	let mut platen = app(Detail::Advanced, 720.0).with_config_dir(dir.0.clone());
	assert_eq!(platen.verify_override(Some(Scheme::Dark)), None);
	assert_eq!(platen.theme_override().map(|over| over.len()), Some(2));
	let bad = Config::new("app-bad", Some("nope.nope = \"#fff\"\n"));
	let platen = app(Detail::Advanced, 720.0).with_config_dir(bad.0.clone());
	assert!(platen.theme_override().is_none());
	assert!(platen.override_state().error.is_some());
}

// ----- The dialog ----------------------------------------------------------------------------------------------------

type Heard = Arc<Mutex<Vec<Reset>>>;

fn dialog(state: OverrideState, theme: ThemeId) -> (Harness<PreferencesDialog>, Heard) {
	dialog_with(Preferences::default(), state, theme)
}

fn dialog_with(
	prefs: Preferences,
	state: OverrideState,
	theme: ThemeId,
) -> (Harness<PreferencesDialog>, Heard) {
	let heard: Heard = Arc::default();
	let sink = Arc::clone(&heard);
	let dialog = PreferencesDialog::new(prefs, STYLE, Arc::new(|_| {})).with_override(
		state,
		Some(Scheme::Dark),
		Arc::new(move |outcome| sink.lock().unwrap().push(outcome)),
	);
	let (width, height) = platen_app::dialogs::preferences::SIZE;
	let mut ui = Harness::builder()
		.size(width, height)
		.theme(theme)
		.locale("en-CA")
		.build(dialog);
	i18n::set_locale("en-CA");
	ui.pump();
	(ui, heard)
}

fn contains(ui: &mut Harness<PreferencesDialog>, part: &str) -> bool {
	ui.a11y_text().contains(part)
}

#[test]
fn preferences_names_the_active_theme_and_the_override() {
	let _turn = locale_turn();
	let dir = Config::new("dialog", Some(VALID));
	let (mut ui, _) = dialog(OverrideState::read(&dir.0), ThemeId::AfterglowDark);
	assert!(
		contains(&mut ui, "Active theme: Dark"),
		"{}",
		ui.a11y_text()
	);
	assert!(contains(
		&mut ui,
		"Applied: 2 colours from theme-override.toml"
	));
	assert!(contains(&mut ui, "Reset override"));
	let none = Config::new("dialog-none", None);
	let (mut ui, _) = dialog(OverrideState::read(&none.0), ThemeId::AfterglowDark);
	assert!(contains(&mut ui, "No colour override."));
	assert!(!contains(&mut ui, "Reset override"));
}

#[test]
fn preferences_reports_a_rejected_file_and_resets_it() {
	let _turn = locale_turn();
	let dir = Config::new("dialog-bad", Some("surface.nowhere = \"#000000\"\n"));
	let (mut ui, heard) = dialog(OverrideState::read(&dir.0), ThemeId::AfterglowDark);
	assert!(contains(&mut ui, "theme-override.toml is not applied"));
	assert!(contains(&mut ui, "surface.nowhere"));
	ui.click_named("Reset override");
	ui.pump();
	assert_eq!(
		heard.lock().unwrap().clone(),
		[Reset::Renamed(dir.0.join(OVERRIDE_OFF))]
	);
	assert!(dir.0.join(OVERRIDE_OFF).exists());
	assert!(!dir.0.join(OVERRIDE_FILE).exists());
	assert!(contains(
		&mut ui,
		"The override is off. The file was kept as theme-override.toml.off"
	));
	assert!(
		!contains(&mut ui, "Reset override"),
		"nothing left to reset"
	);
}

// ----- Goldens: every theme ------------------------------------------------------------------------------------------

#[test]
fn every_theme_has_a_golden_of_the_window_and_of_preferences() {
	let _turn = locale_turn();
	for id in [
		ThemeId::AfterglowLight,
		ThemeId::AfterglowCharcoal,
		ThemeId::AfterglowDark,
		ThemeId::Afterglow,
		ThemeId::AfterglowClassic,
	] {
		let mut ui = shown_at(app(Detail::Advanced, 720.0), id, "en-CA", 1120.0, 720.0);
		assert_shown(&mut ui, &format!("themes/{}-window", id.as_str()), &[1.0]);
		let prefs = Preferences {
			theme: ThemeChoice::of(id),
			..Preferences::default()
		};
		let (mut ui, _) = dialog_with(prefs, OverrideState::default(), id);
		assert_shown(
			&mut ui,
			&format!("themes/{}-preferences", id.as_str()),
			&[1.0],
		);
	}
}

#[test]
fn preferences_goldens_with_an_override_applied_and_rejected() {
	let _turn = locale_turn();
	let good = Config::new("golden-good", Some(VALID));
	let (mut ui, _) = dialog(OverrideState::read(&good.0), ThemeId::AfterglowDark);
	assert_shown(&mut ui, "themes/preferences-override-applied", &[1.0]);
	let bad = Config::new("golden-bad", Some("surface.nowhere = \"#000000\"\n"));
	let (mut ui, _) = dialog(OverrideState::read(&bad.0), ThemeId::AfterglowDark);
	assert_shown(&mut ui, "themes/preferences-override-rejected", &[1.0]);
	let contrast = Config::new(
		"golden-contrast",
		Some("text.primary = \"#202030\"\ntext.secondary = \"#202030\"\n"),
	);
	let mut state = OverrideState::read(&contrast.0);
	assert!(state.verify(ThemeId::AfterglowDark).is_some());
	let (mut ui, _) = dialog(state, ThemeId::AfterglowDark);
	assert_shown(&mut ui, "themes/preferences-override-contrast", &[1.0]);
}
