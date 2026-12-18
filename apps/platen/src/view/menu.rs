// The app menu and the window's keys.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The app menu (`docs/ui.md`, "Window anatomy"): Choose scanner…, Refresh scanners, Presets, View, Preferences…, Keyboard
//! shortcuts, About Platen and Quit. There is no menu bar yet; "Show menu bar" arrives with the rest of the View menu.
//! Preferences opens its dialog (`dialogs/preferences.rs`); the shortcuts list and About are later packages' dialogs, so
//! they do nothing here.

use lintel_core::element::Element;
use lintel_i18n::UiText;
use lintel_widgets::app_menu::AppButtonMark;
use lintel_widgets::menu_model::{Menu, MenuEntry, MenuItem, MenuModel, Menus, MnemonicMode};
use lintel_widgets::ribbon::RibbonIcon;
use lintel_widgets::shortcuts::{NamedKey, Shortcut, Shortcuts};

use crate::app::Platen;
use crate::dialogs::preferences::theme_label;
use crate::i18n::{Key, keys, ui};
use crate::msg::{Detail, Msg, Pick, View};
use crate::presets::{Entry, PresetMsg};
use crate::theme::ThemeChoice;

/// Ctrl+P: Preview.
pub fn preview_key() -> Shortcut {
	Shortcut::ctrl('p')
}

/// Ctrl+Enter: Scan.
pub fn scan_key() -> Shortcut {
	Shortcut::named(NamedKey::Enter).with_ctrl()
}

/// Ctrl+Shift+A: switch between Basic and Advanced.
pub fn detail_key() -> Shortcut {
	Shortcut::ctrl('a').with_shift()
}

/// Ctrl+G: switch between Glass and Items.
pub fn view_key() -> Shortcut {
	Shortcut::ctrl('g')
}

/// Ctrl+,: Preferences.
pub fn preferences_key() -> Shortcut {
	Shortcut::ctrl(',')
}

/// Ctrl+Q: quit.
pub fn quit_key() -> Shortcut {
	Shortcut::ctrl('q')
}

/// The keys the window answers wherever the focus is.
fn base_shortcuts() -> Shortcuts<Msg> {
	Shortcuts::new()
		.bind(preview_key(), Msg::Preview)
		.bind(scan_key(), Msg::Scan)
		.bind(detail_key(), Msg::ToggleDetail)
		.bind(view_key(), Msg::ToggleView)
		.bind(preferences_key(), Msg::Preferences)
		.bind(quit_key(), Msg::Quit)
}

/// The keys the window answers wherever the focus is.
pub fn window_shortcuts() -> Shortcuts<Msg> {
	crate::preview::keys::with_preview_keys(base_shortcuts())
}

/// The menus: no menu bar yet, so the model holds nothing and the app menu carries the commands.
pub fn menus(app: &Platen) -> Menus<Msg> {
	Menus::new(MenuModel::new([]), &app.menus, Msg::Menu)
		.bar_visible(false)
		.mnemonics(MnemonicMode::OnAlt)
		.app_entries(app_entries(app))
		.with_shortcuts(window_shortcuts())
}

/// The app menu button: the app's icon and name, as GNOME and Windows apps show their menu.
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
			.shortcut(detail_key())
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
			.shortcut(view_key())
			.into(),
			MenuEntry::Separator,
			zoom.into(),
			theme.into(),
			units.into(),
		],
	);
	vec![
		MenuItem::new(ui(keys::PLATEN_APP_MENU_CHOOSE_SCANNER), Msg::ChooseScanner)
			.shortcut(Shortcut::ctrl('s').with_shift())
			.into(),
		MenuItem::new(ui(keys::PLATEN_APP_MENU_REFRESH), Msg::Refresh)
			.shortcut(Shortcut::function(5))
			.into(),
		presets.into(),
		view.into(),
		MenuEntry::Separator,
		MenuItem::new(ui(keys::PLATEN_APP_MENU_PREFERENCES), Msg::Preferences)
			.icon(RibbonIcon::Preferences)
			.shortcut(preferences_key())
			.into(),
		MenuItem::new(ui(keys::PLATEN_APP_MENU_SHORTCUTS), Msg::Noop)
			.icon(RibbonIcon::Keyboard)
			.into(),
		MenuItem::new(ui(keys::PLATEN_APP_MENU_ABOUT), Msg::Noop)
			.icon(RibbonIcon::About)
			.into(),
		MenuEntry::Separator,
		MenuItem::new(ui(keys::PLATEN_APP_MENU_QUIT), Msg::Quit)
			.icon(RibbonIcon::Quit)
			.shortcut(quit_key())
			.into(),
	]
}
