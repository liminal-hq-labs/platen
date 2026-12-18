// The app menu and the window's keys.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The app menu (`docs/ui.md`, "Window anatomy"): Undo and Redo (disabled when there is nothing to do), Choose scanner…, Refresh scanners, Presets, View, Preferences…, Keyboard
//! shortcuts, About Platen and Quit. There is no menu bar yet; "Show menu bar" arrives with the rest of the View menu.
//! Each dialog opens in a window of its own (`dialogs/`). The keys beside the items come from `shortcuts.rs`, the table the
//! window dispatches from, so a key shown is a key bound.

use lintel_core::element::Element;
use lintel_i18n::UiText;
use lintel_widgets::app_menu::AppButtonMark;
use lintel_widgets::menu_model::{Menu, MenuEntry, MenuItem, MenuModel, Menus, MnemonicMode};
use lintel_widgets::ribbon::RibbonIcon;
use lintel_widgets::shortcuts::{Shortcut, Shortcuts};

use crate::app::Platen;
use crate::dialogs::preferences::theme_label;
use crate::i18n::{Key, keys, ui};
use crate::msg::{Detail, Msg, Pick, View};
use crate::presets::{Entry, PresetMsg};
use crate::quick_actions::Command;
use crate::shortcuts::key;
use crate::theme::ThemeChoice;

/// The keys the window answers wherever the focus is, which the app menu does not already bind: the one table in
/// `shortcuts.rs` less the keys the menu shows. Lintel binds a flat app menu's keys itself (UIK-409) and leaves one inert
/// while its item is off, so Platen no longer binds them a second time (PLT-396).
pub fn window_shortcuts() -> Shortcuts<Msg> {
	let shown: Vec<Shortcut> = SHOWN.into_iter().map(key).collect();
	crate::shortcuts::window_shortcuts_except(&shown)
}

/// The rows of the shortcuts table whose first key the app menu shows beside an item. `tests/polish.rs` builds the menu's
/// table and the window's together and checks no key is bound twice and none is lost, so a row missing here or listed
/// without an item is found by `cargo test`.
const SHOWN: [Key; 11] = [
	keys::PLATEN_SHORTCUTS_PREVIEW,
	keys::PLATEN_SHORTCUTS_SAVE_PAGES,
	keys::PLATEN_SHORTCUTS_UNDO,
	keys::PLATEN_SHORTCUTS_REDO,
	keys::PLATEN_SHORTCUTS_CHOOSE,
	keys::PLATEN_SHORTCUTS_REFRESH,
	keys::PLATEN_SHORTCUTS_DETAIL,
	keys::PLATEN_SHORTCUTS_VIEW,
	keys::PLATEN_SHORTCUTS_PREFS,
	keys::PLATEN_SHORTCUTS_HELP,
	keys::PLATEN_SHORTCUTS_QUIT,
];

/// The menus: no menu bar yet, so the model holds nothing and the app menu carries the commands.
pub fn menus(app: &Platen) -> Menus<Msg> {
	Menus::new(MenuModel::new([]), &app.menus, Msg::Menu)
		.bar_visible(false)
		.mnemonics(MnemonicMode::OnAlt)
		.app_entries(app_entries(app))
		.with_shortcuts(window_shortcuts())
}

/// The app menu button: the app's icon and name. The app menu is where the app's name lives; the title bar's centre is
/// for the document or instance name (owner decision 42).
pub fn app_button(menus: &Menus<Msg>) -> Element<Msg> {
	match crate::view::icon::title_icon() {
		Some(icon) => menus.app_button_branded(
			ui(keys::PLATEN_APP_MENU_BUTTON),
			AppButtonMark::Picture(icon),
			ui(keys::PLATEN_APP_TITLE),
		),
		None => menus.app_button(ui(keys::PLATEN_APP_MENU_BUTTON)),
	}
}

fn radio(label: Key, selected: bool, message: Msg) -> MenuEntry<Msg> {
	MenuItem::radio(ui(label), selected, message).into()
}

/// Follow the system, the ladder from lightest to darkest, then Classic, which is opt-in.
fn theme_entries(app: &Platen) -> Vec<MenuEntry<Msg>> {
	let mut entries = Vec::new();
	for choice in ThemeChoice::ALL {
		if matches!(choice, ThemeChoice::Light | ThemeChoice::Classic) {
			entries.push(MenuEntry::Separator);
		}
		entries.push(
			MenuItem::radio(
				theme_label(choice),
				app.choice == choice,
				Msg::Theme(choice),
			)
			.into(),
		);
	}
	entries
}

fn picks(app: &Platen, pick: Pick, labels: &[Key]) -> Vec<MenuEntry<Msg>> {
	labels
		.iter()
		.enumerate()
		.map(|(index, label)| radio(*label, app.pick(pick) == index, Msg::Pick(pick, index)))
		.collect()
}

fn app_entries(app: &Platen) -> Vec<MenuEntry<Msg>> {
	let apply = |label: UiText, entry: Entry| -> MenuEntry<Msg> {
		MenuItem::new(label, Msg::Preset(PresetMsg::Apply(entry))).into()
	};
	let mut preset_items: Vec<MenuEntry<Msg>> = vec![
		apply(ui(keys::PLATEN_SCANNER_PRESET_LAST_USED), Entry::LastUsed),
		apply(ui(keys::PLATEN_SCANNER_PRESET_PHOTO), Entry::Photo),
		apply(ui(keys::PLATEN_SCANNER_PRESET_DOCUMENT), Entry::Document),
	];
	preset_items.extend(app.presets.list.iter().map(|preset| {
		apply(
			UiText::data(preset.name.clone()),
			Entry::Named(preset.name.clone()),
		)
	}));
	preset_items.extend([
		MenuEntry::Separator,
		MenuItem::new(
			ui(keys::PLATEN_SCANNER_PRESET_SAVE),
			Msg::Preset(PresetMsg::OpenSave),
		)
		.into(),
		MenuItem::new(
			ui(keys::PLATEN_SCANNER_PRESET_MANAGE),
			Msg::Preset(PresetMsg::OpenManage),
		)
		.into(),
	]);
	let presets = Menu::new(ui(keys::PLATEN_APP_MENU_PRESETS), preset_items);
	let zoom = Menu::new(
		ui(keys::PLATEN_APP_MENU_ZOOM),
		picks(
			app,
			Pick::Zoom,
			&[
				keys::PLATEN_PREVIEW_ZOOM_FIT,
				keys::PLATEN_PREVIEW_ZOOM_FILL,
				keys::PLATEN_PREVIEW_ZOOM_50,
				keys::PLATEN_PREVIEW_ZOOM_100,
				keys::PLATEN_PREVIEW_ZOOM_200,
				keys::PLATEN_PREVIEW_ZOOM_400,
			],
		),
	);
	let theme = Menu::new(ui(keys::PLATEN_APP_MENU_THEME), theme_entries(app));
	let units = Menu::new(
		ui(keys::PLATEN_APP_MENU_UNITS),
		picks(
			app,
			Pick::Units,
			&[
				keys::PLATEN_AREA_UNIT_MM,
				keys::PLATEN_AREA_UNIT_IN,
				keys::PLATEN_AREA_UNIT_PX,
			],
		),
	);
	let view = Menu::new(
		ui(keys::PLATEN_APP_MENU_VIEW),
		[
			radio(
				keys::PLATEN_APP_MENU_VIEW_BASIC,
				app.detail == Detail::Basic,
				Msg::Detail(Detail::Basic),
			),
			MenuItem::radio(
				ui(keys::PLATEN_APP_MENU_VIEW_ADVANCED),
				app.detail == Detail::Advanced,
				Msg::Detail(Detail::Advanced),
			)
			.shortcut(key(keys::PLATEN_SHORTCUTS_DETAIL))
			.into(),
			MenuEntry::Separator,
			radio(
				keys::PLATEN_APP_MENU_VIEW_GLASS,
				app.view == View::Glass,
				Msg::View(View::Glass),
			),
			MenuItem::radio(
				ui(keys::PLATEN_APP_MENU_VIEW_ITEMS),
				app.view == View::Items,
				Msg::View(View::Items),
			)
			.shortcut(key(keys::PLATEN_SHORTCUTS_VIEW))
			.into(),
			MenuEntry::Separator,
			zoom.into(),
			theme.into(),
			units.into(),
		],
	);
	// The first rows are the title bar's quick actions (`quick_actions.rs`): the strip's buttons are made from these rows.
	vec![
		Command::NewScan.item(app).into(),
		Command::Save.item(app).into(),
		MenuEntry::Separator,
		Command::Undo.item(app).into(),
		Command::Redo.item(app).into(),
		MenuEntry::Separator,
		MenuItem::new(ui(keys::PLATEN_APP_MENU_CHOOSE_SCANNER), Msg::ChooseScanner)
			.shortcut(key(keys::PLATEN_SHORTCUTS_CHOOSE))
			.into(),
		MenuItem::new(ui(keys::PLATEN_APP_MENU_REFRESH), Msg::Refresh)
			.shortcut(key(keys::PLATEN_SHORTCUTS_REFRESH))
			.into(),
		presets.into(),
		view.into(),
		MenuEntry::Separator,
		MenuItem::new(ui(keys::PLATEN_APP_MENU_PREFERENCES), Msg::Preferences)
			.icon(RibbonIcon::Preferences)
			.shortcut(key(keys::PLATEN_SHORTCUTS_PREFS))
			.into(),
		MenuItem::new(ui(keys::PLATEN_APP_MENU_SHORTCUTS), Msg::Shortcuts)
			.icon(RibbonIcon::Keyboard)
			.shortcut(key(keys::PLATEN_SHORTCUTS_HELP))
			.into(),
		MenuItem::new(ui(keys::PLATEN_APP_MENU_ABOUT), Msg::About)
			.icon(RibbonIcon::About)
			.into(),
		MenuEntry::Separator,
		MenuItem::new(ui(keys::PLATEN_APP_MENU_QUIT), Msg::Quit)
			.icon(RibbonIcon::Quit)
			.shortcut(key(keys::PLATEN_SHORTCUTS_QUIT))
			.into(),
	]
}
