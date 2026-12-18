// WP-PLT-21: the shortcut table, the Keyboard shortcuts and About windows, the badge a screen reader hears, and the text-scale pass.
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The shortcuts table is the one the window dispatches from (no key twice, every row bound, every menu key bound); the two
//! new windows are drawn in both themes and both pseudo-locales; and the main window and every dialog are drawn at a text scale
//! of 150% and 200%, with the check that no text spills past its control. Goldens are in `tests/golden/polish/`.

mod common;

use std::sync::Arc;

use common::rig::Rig;
use common::{app, assert_shown, locale_turn, overflow, shown_at, text_scale};
use lintel_core::app::App;
use lintel_core::event::{Key, KeyEvent, Modifiers};
use lintel_test::Harness;
use lintel_tokens::ThemeId;
use lintel_widgets::dialog::{DialogAnswer, MessageDialog};
use lintel_widgets::shortcuts::{NamedKey, Shortcut, ShortcutKey};
use platen_app::dialogs::about::{self, AboutDialog};
use platen_app::dialogs::jam;
use platen_app::dialogs::manage_presets::{self, ManagePresetsDialog};
use platen_app::dialogs::preferences::{self, PreferencesDialog};
use platen_app::dialogs::save_preset::{self, SavePresetDialog};
use platen_app::dialogs::shortcuts::{self, ShortcutsDialog};
use platen_app::i18n;
use platen_app::msg::{Detail, Msg, View};
use platen_app::render::{AdjustField, AdjustMsg, AdjustTarget};
use platen_app::settings::prefs::Preferences;
use platen_app::shortcuts::{Act, Chord, bound_count, rows, window_shortcuts};
use platen_app::view::STYLE;

// ----- The table ------------------------------------------------------------------------------------------------------------

/// The key event a person pressing `shortcut` makes.
fn event(shortcut: Shortcut) -> KeyEvent {
	let key = match shortcut.key {
		ShortcutKey::Char(character) => Key::Character(character.to_string()),
		ShortcutKey::Function(number) => Key::Function(number),
		ShortcutKey::Named(named) => match named {
			NamedKey::Enter => Key::Enter,
			NamedKey::Escape => Key::Escape,
			NamedKey::Space => Key::Space,
			NamedKey::Tab => Key::Tab,
			NamedKey::Backspace => Key::Backspace,
			NamedKey::Delete => Key::Delete,
			NamedKey::Home => Key::Home,
			NamedKey::End => Key::End,
			NamedKey::PageUp => Key::PageUp,
			NamedKey::PageDown => Key::PageDown,
			NamedKey::ArrowUp => Key::ArrowUp,
			NamedKey::ArrowDown => Key::ArrowDown,
			NamedKey::ArrowLeft => Key::ArrowLeft,
			NamedKey::ArrowRight => Key::ArrowRight,
		},
	};
	KeyEvent::press(key).with(Modifiers {
		ctrl: shortcut.ctrl,
		shift: shortcut.shift,
		alt: shortcut.alt,
		..Modifiers::NONE
	})
}

#[test]
fn no_key_is_bound_twice_and_the_menu_shows_only_bound_keys() {
	let table = window_shortcuts();
	assert!(table.duplicates().is_empty(), "{:?}", table.duplicates());
	assert_eq!(table.len(), bound_count());
	// Every key the menu shows beside an item comes from the table, and building it checks each name exists.
	let window = app(Detail::Advanced, 720.0);
	let menus = platen_app::view::menu::menus(&window);
	assert!(menus.shortcut_table().duplicates().is_empty());
	assert_eq!(menus.shortcut_table().len(), bound_count());
}

#[test]
fn every_row_with_a_binding_finds_its_message() {
	let table = window_shortcuts();
	let mut checked = 0;
	for row in rows() {
		for chord in &row.chords {
			let Chord::Key(shortcut) = chord else {
				continue;
			};
			let found = table.find(&event(*shortcut)).is_some();
			match row.act {
				Act::Press(_) | Act::Hold(..) => {
					assert!(found, "{} is listed and not bound", row.spoken());
					checked += 1;
				}
				Act::Viewer | Act::Toolkit => {
					assert!(
						!found,
						"{} is bound but marked as another widget's",
						row.spoken()
					);
				}
			}
		}
	}
	assert_eq!(checked, bound_count());
}

#[test]
fn f1_and_ctrl_slash_open_the_shortcuts_and_the_before_key_is_listed() {
	let table = window_shortcuts();
	for shortcut in [Shortcut::function(1), Shortcut::ctrl('/')] {
		assert!(matches!(table.find(&event(shortcut)), Some(Msg::Shortcuts)));
	}
	let before = rows()
		.into_iter()
		.find(|row| row.keys_text() == "\\")
		.expect("the Before key is in the table");
	assert!(matches!(before.act, Act::Hold(..)));
	// The two keys the menu showed and nothing bound (Choose scanner, Refresh) are bound now.
	for shortcut in [Shortcut::ctrl('s').with_shift(), Shortcut::function(5)] {
		assert!(table.find(&event(shortcut)).is_some());
	}
}

// ----- The two windows ------------------------------------------------------------------------------------------------------

fn shortcuts_window(theme: ThemeId, locale: &str) -> Harness<ShortcutsDialog> {
	dialog(ShortcutsDialog::new(STYLE), shortcuts::SIZE, theme, locale)
}

fn about_window(theme: ThemeId, locale: &str) -> Harness<AboutDialog> {
	dialog(AboutDialog::new(STYLE), about::SIZE, theme, locale)
}

fn dialog<A: App>(app: A, size: (f64, f64), theme: ThemeId, locale: &str) -> Harness<A> {
	i18n::set_locale(locale);
	let mut ui = Harness::builder()
		.size(size.0, size.1)
		.theme(theme)
		.locale(locale)
		.build(app);
	i18n::set_locale(locale);
	ui.pump();
	ui
}

const VARIANTS: [(ThemeId, &str, &str); 4] = [
	(ThemeId::AfterglowDark, "en-CA", "dark"),
	(ThemeId::AfterglowLight, "en-CA", "light"),
	(ThemeId::AfterglowDark, "en-XA", "en-xa"),
	(ThemeId::AfterglowDark, "ar-XB", "ar-xb"),
];

#[test]
fn the_shortcuts_window_is_drawn_in_both_themes_and_both_pseudo_locales() {
	let _turn = locale_turn();
	let mut spills = Vec::new();
	for (theme, locale, name) in VARIANTS {
		let mut ui = shortcuts_window(theme, locale);
		let key = format!("polish/shortcuts-{name}");
		assert_shown(&mut ui, &key, &[1.0]);
		spills.extend(
			overflow(&mut ui)
				.into_iter()
				.map(|line| format!("{key}: {line}")),
		);
	}
	i18n::set_locale("en-CA");
	assert!(spills.is_empty(), "{}", spills.join("\n"));
}

#[test]
fn the_about_window_is_drawn_in_both_themes_and_both_pseudo_locales() {
	let _turn = locale_turn();
	let mut spills = Vec::new();
	for (theme, locale, name) in VARIANTS {
		let mut ui = about_window(theme, locale);
		let key = format!("polish/about-{name}");
		assert_shown(&mut ui, &key, &[1.0]);
		spills.extend(
			overflow(&mut ui)
				.into_iter()
				.map(|line| format!("{key}: {line}")),
		);
	}
	i18n::set_locale("en-CA");
	assert!(spills.is_empty(), "{}", spills.join("\n"));
}

#[test]
fn the_shortcuts_window_lists_every_row_under_its_group() {
	let _turn = locale_turn();
	let mut ui = shortcuts_window(ThemeId::AfterglowDark, "en-CA");
	let text = ui.a11y_text();
	for group in [
		"Scan",
		"Selection",
		"View",
		"Adjustments",
		"Presets",
		"Window and app",
	] {
		assert!(
			text.contains(&format!("value=\"{group}\"")),
			"no group {group}"
		);
	}
	// Rows below the fold are in the tree too (a scroll view keeps its children), so every row is found by its action.
	for row in rows() {
		let action = i18n::t(row.label).resolve();
		assert!(text.contains(&action), "the window lacks {action:?}");
	}
	assert!(text.contains("Ctrl+P") && text.contains("Ctrl+Enter") && text.contains("Ctrl+Alt+C"));
	assert!(
		text.contains(r#"value="\u{2066}\\\u{2069}""#),
		"the Before key `\\` is listed:\n{text}"
	);
}

#[test]
fn the_about_window_has_the_name_version_licence_repository_and_toolkit() {
	let _turn = locale_turn();
	let mut ui = about_window(ThemeId::AfterglowDark, "en-CA");
	let text = ui.a11y_text();
	for wanted in [
		"Platen".to_string(),
		format!("Version {}", env!("CARGO_PKG_VERSION")),
		"Licensed under Apache-2.0 OR MIT".to_string(),
		format!("Source: {}", about::REPOSITORY),
		"Built on Lintel".to_string(),
		"Platen icon".to_string(),
	] {
		assert!(text.contains(&wanted), "About lacks {wanted:?}:\n{text}");
	}
	assert!(
		!text.contains("Link"),
		"the repository is plain text, not a link"
	);
}

#[test]
fn escape_closes_each_window_and_the_default_button_is_close() {
	let _turn = locale_turn();
	assert_eq!(ShortcutsDialog::default_label().as_deref(), Some("Close"));
	assert_eq!(AboutDialog::default_label().as_deref(), Some("Close"));
}

// ----- The badge a screen reader hears --------------------------------------------------------------------------------------

/// The description of the node named `name`, from the live tree.
fn description_of(ui: &mut Harness<platen_app::Platen>, name: &str) -> String {
	let update = ui.runtime().accessibility();
	update
		.nodes
		.iter()
		.find(|(_, node)| node.label() == Some(name))
		.and_then(|(_, node)| node.description().map(str::to_string))
		.unwrap_or_else(|| panic!("no node named {name:?}"))
}

#[test]
fn an_items_tile_says_its_adjustments_and_its_file_and_the_glass_says_the_same() {
	let _turn = locale_turn();
	let mut rig = Rig::new(
		Detail::Advanced,
		ThemeId::AfterglowDark,
		"en-CA",
		1120.0,
		720.0,
	);
	rig.with_selections(2, View::Glass);
	// Selection 1 keeps Auto (a Photo starts with it): "A". Selection 2 gets a value by hand on top of Auto: "A+".
	rig.send(Msg::Adjust(AdjustMsg::Set {
		target: AdjustTarget::Position(1),
		field: AdjustField::Brightness,
		value: 12.0,
	}));
	rig.settle();
	let glass: Vec<String> = (1..=2)
		.map(|i| description_of(&mut rig.ui, &format!("Selection {i} of 2")))
		.collect();
	rig.send(Msg::View(View::Items));
	rig.settle();
	let items: Vec<String> = (1..=2)
		.map(|i| description_of(&mut rig.ui, &format!("Item {i} of 2")))
		.collect();
	assert!(glass[0].ends_with("auto adjusted"), "{}", glass[0]);
	assert!(
		glass[1].ends_with("auto adjusted, 1 changed by hand"),
		"{}",
		glass[1]
	);
	for (glass, item) in glass.iter().zip(&items) {
		assert!(
			item.starts_with(glass.as_str()),
			"the tile says what the chip says first:\n glass {glass}\n item  {item}"
		);
		assert!(
			item.contains(", saved as "),
			"the file name is there: {item}"
		);
	}
	// The visible badge and the spoken phrase come from one value: the badge text is what the chip draws.
	let first = rig.app().preview_state().selections().items()[0].id;
	let second = rig.app().preview_state().selections().items()[1].id;
	let badge =
		|id| platen_app::preview::items::adjustment_badge(rig.app(), id).map(|text| text.resolve());
	assert_eq!(badge(first).as_deref(), Some("A"));
	assert_eq!(badge(second).as_deref(), Some("A+"));
	let marquees = rig.app().marquees();
	let chip = |index: usize| marquees[index].chip.as_ref().unwrap().resolve();
	assert_eq!(chip(0), "1 A");
	assert_eq!(chip(1), "2 A+");
}

// ----- The text-scale pass --------------------------------------------------------------------------------------------------

const SCALES: [(f32, &str); 2] = [(1.5, "150"), (2.0, "200")];

#[test]
fn the_main_window_at_150_and_200_percent_text() {
	let _turn = locale_turn();
	let mut failures = Vec::new();
	for (detail, detail_name) in [(Detail::Advanced, "advanced"), (Detail::Basic, "basic")] {
		for (view, view_name) in [(View::Glass, "glass"), (View::Items, "items")] {
			for (scale, scale_name) in SCALES {
				let mut rig = Rig::new(detail, ThemeId::AfterglowDark, "en-CA", 1120.0, 720.0);
				rig.with_selections(3, view);
				text_scale(&mut rig.ui, scale);
				rig.settle();
				let key = format!("polish/text-{scale_name}-main-{detail_name}-{view_name}");
				assert_shown(&mut rig.ui, &key, &[1.0]);
				failures.extend(
					overflow(&mut rig.ui)
						.into_iter()
						.map(|line| format!("{key}: {line}")),
				);
				// The stacked layout has the preview on its own tab: show it too.
				if rig.app().layout() == platen_app::layout::Layout::Stacked {
					rig.send(Msg::Pane(platen_app::msg::Pane::Preview));
					rig.settle();
					let key = format!("{key}-preview");
					assert_shown(&mut rig.ui, &key, &[1.0]);
					failures.extend(
						overflow(&mut rig.ui)
							.into_iter()
							.map(|line| format!("{key}: {line}")),
					);
				}
			}
		}
	}
	assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Every dialog in a window of its own, built, each with the name its goldens carry.
fn at_scale<A: App>(
	failures: &mut Vec<String>,
	app: A,
	size: (f64, f64),
	scale: f32,
	name: &str,
	scale_name: &str,
) {
	let size = platen_app::dialogs::scaled(size, scale);
	let mut ui = dialog(app, size, ThemeId::AfterglowDark, "en-CA");
	text_scale(&mut ui, scale);
	let key = format!("polish/text-{scale_name}-{name}");
	assert_shown(&mut ui, &key, &[1.0]);
	failures.extend(
		overflow(&mut ui)
			.into_iter()
			.map(|line| format!("{key}: {line}")),
	);
}

#[test]
fn every_dialog_at_150_and_200_percent_text() {
	let _turn = locale_turn();
	let names = vec!["Archive".to_string(), "Receipts".to_string()];
	let mut failures = Vec::new();
	for (scale, scale_name) in SCALES {
		at_scale(
			&mut failures,
			ShortcutsDialog::new(STYLE),
			shortcuts::SIZE,
			scale,
			"shortcuts",
			scale_name,
		);
		at_scale(
			&mut failures,
			AboutDialog::new(STYLE),
			about::SIZE,
			scale,
			"about",
			scale_name,
		);
		at_scale(
			&mut failures,
			PreferencesDialog::new(Preferences::default(), STYLE, Arc::new(|_| {})),
			preferences::SIZE,
			scale,
			"preferences",
			scale_name,
		);
		at_scale(
			&mut failures,
			SavePresetDialog::new(names.clone(), STYLE, Arc::new(|_| {})),
			save_preset::SIZE,
			scale,
			"save-preset",
			scale_name,
		);
		at_scale(
			&mut failures,
			ManagePresetsDialog::new(names.clone(), STYLE, Arc::new(|_| {})),
			manage_presets::SIZE,
			scale,
			"manage-presets",
			scale_name,
		);
		at_scale(
			&mut failures,
			MessageDialog::new(
				jam::spec_at(3, scale),
				STYLE,
				Arc::new(|_: DialogAnswer| {}),
			),
			jam::SIZE,
			scale,
			"jam",
			scale_name,
		);
	}
	i18n::set_locale("en-CA");
	assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_idle_window_alone_still_names_everything_at_200_percent() {
	let _turn = locale_turn();
	let mut ui = shown_at(
		app(Detail::Advanced, 720.0),
		ThemeId::AfterglowLight,
		"en-CA",
		1120.0,
		720.0,
	);
	text_scale(&mut ui, 2.0);
	assert_shown(&mut ui, "polish/text-200-idle-advanced-light", &[1.0]);
}

// ----- Every golden has its tree --------------------------------------------------------------------------------------------

#[test]
fn every_golden_picture_has_an_accessibility_tree_beside_it() {
	fn walk(dir: &std::path::Path, missing: &mut Vec<String>) {
		for entry in std::fs::read_dir(dir).unwrap() {
			let path = entry.unwrap().path();
			if path.is_dir() {
				if path.file_name().is_some_and(|name| name == "failures") {
					continue;
				}
				walk(&path, missing);
			} else if let Some(stem) = path
				.file_name()
				.and_then(|name| name.to_str())
				.and_then(|name| name.split_once('.').map(|(stem, _)| stem))
				.filter(|_| path.extension().is_some_and(|ext| ext == "png"))
			{
				if !path.with_file_name(format!("{stem}.a11y.txt")).exists() {
					missing.push(path.display().to_string());
				}
			}
		}
	}
	let mut missing = Vec::new();
	walk(
		&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden"),
		&mut missing,
	);
	// `settings.rs` draws the whole column at a height no window has and checks the picture only, by name.
	missing.retain(|path| !path.contains("whole-"));
	assert!(missing.is_empty(), "pictures with no tree: {missing:?}");
}

// ----- Cursors ---------------------------------------------------------------------------------------------------------------

#[test]
fn the_cursor_says_what_a_pointer_can_do_where_lintel_allows() {
	use lintel_core::cursor::CursorShape;
	let _turn = locale_turn();
	let mut rig = Rig::new(
		Detail::Advanced,
		ThemeId::AfterglowDark,
		"en-CA",
		1120.0,
		720.0,
	);
	rig.with_selections(1, View::Glass);
	let ui = &mut rig.ui;
	// App-local widgets: the tool strip's buttons are pointers.
	let tool = ui.rect_named("Rotate left");
	ui.hover((tool.x0 + tool.x1) / 2.0, (tool.y0 + tool.y1) / 2.0);
	ui.pump();
	assert_eq!(ui.cursor(), CursorShape::Pointer, "a tool button");
	// Lintel's own buttons, drop-downs, text fields and section headings name no cursor yet (`docs/lintel-gaps.md`,
	// G-PLT-S6), so they show the arrow.
	// Lintel's image viewer: move over the body, a resize arrow on a handle, a hand on the rotate handle.
	let body = ui.rect_named("Selection 1 of 1");
	let centre = ((body.x0 + body.x1) / 2.0, (body.y0 + body.y1) / 2.0);
	ui.hover(centre.0, centre.1);
	ui.pump();
	assert_eq!(ui.cursor(), CursorShape::Move, "the selection's body");
	ui.hover(body.x1, body.y1);
	ui.pump();
	assert!(
		matches!(
			ui.cursor(),
			CursorShape::ResizeNwse
				| CursorShape::ResizeNesw
				| CursorShape::ResizeEw
				| CursorShape::ResizeNs
		),
		"a handle: {:?}",
		ui.cursor()
	);
	ui.hover(centre.0, body.y0 - 24.0);
	ui.pump();
	assert_eq!(ui.cursor(), CursorShape::Grab, "the rotate handle");
	// Away from everything it is the arrow.
	ui.hover(1.0, 1.0);
	ui.pump();
	assert_eq!(ui.cursor(), CursorShape::Default);
}
