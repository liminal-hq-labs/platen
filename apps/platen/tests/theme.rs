// The theme choice: the View menu's Theme submenu, and "Follow the system" reacting to a changed desktop scheme.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The theme choice: the View menu's Theme submenu, and "Follow the system" reacting to a changed desktop scheme.

mod common;

use common::{app, shown_at};
use lintel_core::appearance::Appearance;
use lintel_core::event::Event;
use lintel_test::Harness;
use lintel_tokens::{Scheme, Theme, ThemeId};
use platen_app::Platen;
use platen_app::msg::{Detail, Msg};
use platen_app::theme::ThemeChoice;

/// The window's ground colour under a theme.
fn ground(id: ThemeId) -> lintel_tokens::Rgba {
	Theme::load(id).expect("a shipped theme loads").ground()
}

/// The desktop says it is now `scheme`, as the shell's watcher would report it.
fn desktop(ui: &mut Harness<Platen>, scheme: Option<Scheme>) {
	ui.event(Event::Appearance(Appearance {
		scheme,
		..Appearance::default()
	}));
	ui.pump();
}

fn now(ui: &mut Harness<Platen>) -> lintel_tokens::Rgba {
	ui.runtime().theme().ground()
}

fn opened(choice: ThemeChoice) -> Harness<Platen> {
	shown_at(
		app(Detail::Advanced, 720.0).with_theme_choice(choice),
		ThemeId::AfterglowDark,
		"en-CA",
		1120.0,
		720.0,
	)
}

#[test]
fn follow_the_system_reacts_to_the_desktop_scheme_live() {
	let mut ui = opened(ThemeChoice::System);
	desktop(&mut ui, Some(Scheme::Dark));
	assert_eq!(now(&mut ui), ground(ThemeId::AfterglowDark));
	desktop(&mut ui, Some(Scheme::Light));
	assert_eq!(
		now(&mut ui),
		ground(ThemeId::AfterglowLight),
		"light desktop"
	);
	desktop(&mut ui, Some(Scheme::Dark));
	assert_eq!(
		now(&mut ui),
		ground(ThemeId::AfterglowDark),
		"and back to dark"
	);
}

#[test]
fn a_fixed_theme_ignores_the_desktop() {
	let mut ui = opened(ThemeChoice::Afterglow);
	desktop(&mut ui, Some(Scheme::Light));
	assert_eq!(now(&mut ui), ground(ThemeId::Afterglow));
	ui.dispatch(Msg::Theme(ThemeChoice::Light));
	ui.pump();
	assert_eq!(now(&mut ui), ground(ThemeId::AfterglowLight));
	desktop(&mut ui, Some(Scheme::Dark));
	assert_eq!(now(&mut ui), ground(ThemeId::AfterglowLight));
}

#[test]
fn choosing_follow_the_system_after_a_fixed_theme_takes_the_desktop_now() {
	let mut ui = opened(ThemeChoice::Afterglow);
	desktop(&mut ui, Some(Scheme::Light));
	ui.dispatch(Msg::Theme(ThemeChoice::System));
	ui.pump();
	assert_eq!(now(&mut ui), ground(ThemeId::AfterglowLight));
	desktop(&mut ui, Some(Scheme::Dark));
	assert_eq!(now(&mut ui), ground(ThemeId::AfterglowDark));
}

#[test]
fn a_desktop_that_does_not_say_means_dark() {
	let mut ui = opened(ThemeChoice::System);
	desktop(&mut ui, None);
	assert_eq!(now(&mut ui), ground(ThemeId::AfterglowDark));
}

/// The whole chain except the compositor: Lintel's real Linux watcher reads fake `gdbus` and `dbus-monitor` tools standing
/// in for the portal, a scheme flip makes it report, and the report is fed to the window as the shell would feed it.
#[cfg(target_os = "linux")]
#[test]
fn follow_the_system_through_lintels_linux_watcher() {
	use std::os::unix::fs::PermissionsExt;
	use std::sync::mpsc;
	use std::time::Duration;

	use lintel_shell::linux::appearance::{SystemEnv, read_with, watch};

	let dir = std::env::temp_dir().join(format!("platen-theme-watch-{}", std::process::id()));
	std::fs::create_dir_all(&dir).unwrap();
	let state = dir.join("scheme");
	std::fs::write(&state, "1").unwrap();
	let script = |name: &str, body: &str| {
		let path = dir.join(name);
		std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
		std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
	};
	script(
		"gdbus",
		&format!(
			"echo \"({{'org.freedesktop.appearance': {{'color-scheme': <uint32 $(cat {})>}}}},)\"",
			state.display()
		),
	);
	script(
		"dbus-monitor",
		&format!(
			"echo 'signal member=NameAcquired'; while [ \"$(cat {0})\" = 1 ]; do sleep 0.05; done; echo 'signal time=1 member=SettingChanged'; sleep 30",
			state.display()
		),
	);
	let env = SystemEnv {
		bin_dir: Some(dir.clone()),
		config_home: Some(dir.clone()),
		vars: vec![("XDG_CURRENT_DESKTOP".into(), "GNOME".into())],
	};
	let initial = read_with(&env);
	let (told, heard) = mpsc::channel();
	let watcher = watch(
		env,
		initial.clone(),
		Box::new(move |appearance| {
			let _ = told.send(appearance);
		}),
	);

	let mut ui = opened(ThemeChoice::System);
	ui.event(Event::Appearance(initial));
	ui.pump();
	assert_eq!(
		now(&mut ui),
		ground(ThemeId::AfterglowDark),
		"the desktop starts dark"
	);
	std::fs::write(&state, "2").unwrap();
	let changed = heard
		.recv_timeout(Duration::from_secs(5))
		.expect("the watcher reports the flip");
	ui.event(Event::Appearance(changed));
	ui.pump();
	assert_eq!(
		now(&mut ui),
		ground(ThemeId::AfterglowLight),
		"and light after the flip"
	);
	drop(watcher);
	let _ = std::fs::remove_dir_all(&dir);
}
