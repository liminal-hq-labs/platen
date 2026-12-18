// The keyboard shortcuts: one table that the window dispatches from, the menu shows from and the shortcuts window lists.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Every shortcut Platen answers (`docs/ui.md`, "Keyboard"), in one table of [`Row`]s (PLT-340). Three things read it:
//!
//! - **The window** binds each [`Act::Press`] and [`Act::Hold`] row's keys through [`window_shortcuts`], so a shortcut
//!   cannot be listed without working or work without being listed.
//! - **The app menu** shows a key beside an item by asking for it by name with [`key`], so what it shows is what is bound.
//!   (A menu given as a flat list shows its items' keys without binding them, which left Ctrl+Shift+S and F5 shown and
//!   dead before this table.)
//! - **The Keyboard shortcuts window** (`dialogs/shortcuts.rs`) lists the rows, grouped.
//!
//! Some keys belong to a widget that has the focus (the viewer's arrows, Tab and Space) or to the toolkit (F6); they are
//! listed with [`Act::Viewer`] and [`Act::Toolkit`] and bound by nobody here.

use lintel_widgets::shortcuts::{NamedKey, Shortcut, ShortcutKey, Shortcuts};

use crate::history::HistoryMsg;
use crate::i18n::{Key, keys, ui};
use crate::job::feeder::PagesMsg;
use crate::msg::{Msg, Section};
use crate::presets::PresetMsg;
use crate::preview::CanvasMsg;
use crate::preview::detect::DetectMsg;
use crate::render::{AdjustMsg, AdjustTarget};

/// The groups of the shortcuts window, in the order they are shown.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Group {
	/// Preview, Scan, Escape, Detect items.
	Scan,
	/// Making, moving and removing selections.
	Selection,
	/// Zoom, the two views and the two details.
	View,
	/// Before, Auto, copy and paste.
	Adjustments,
	/// Saving a preset.
	Presets,
	/// The scanner, Preferences, help and Quit.
	General,
}

impl Group {
	/// Every group, in the order they are shown.
	pub const ALL: [Group; 6] = [
		Group::Scan,
		Group::Selection,
		Group::View,
		Group::Adjustments,
		Group::Presets,
		Group::General,
	];

	/// The group's heading.
	pub fn title(self) -> Key {
		match self {
			Group::Scan => keys::PLATEN_SHORTCUTS_GROUP_SCAN,
			Group::Selection => keys::PLATEN_SHORTCUTS_GROUP_SELECTION,
			Group::View => keys::PLATEN_SHORTCUTS_GROUP_VIEW,
			Group::Adjustments => keys::PLATEN_SHORTCUTS_GROUP_ADJUSTMENTS,
			Group::Presets => keys::PLATEN_SHORTCUTS_GROUP_PRESETS,
			Group::General => keys::PLATEN_SHORTCUTS_GROUP_GENERAL,
		}
	}
}

/// One way to press a shortcut, as the window shows it.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Chord {
	/// A key and its modifiers; the toolkit writes it in the active language (`Ctrl+Shift+S`).
	Key(Shortcut),
	/// A family of keys named by a catalogue string ("Arrow keys").
	Text(Key),
}

impl Chord {
	/// The chord as text.
	pub fn text(self) -> String {
		match self {
			Chord::Key(shortcut) => shortcut.label(),
			Chord::Text(key) => ui(key).resolve(),
		}
	}
}

/// What a row does when its keys are pressed.
#[derive(Clone, Debug)]
pub enum Act {
	/// Sends the message wherever the focus is.
	Press(Msg),
	/// Sends the first message when the key goes down and the second when it comes up.
	Hold(Msg, Msg),
	/// Belongs to the widget that has the focus (the viewer, a field): listed, not bound here.
	Viewer,
	/// Belongs to the toolkit (F6): listed, not bound here.
	Toolkit,
}

/// One shortcut of the window.
#[derive(Clone, Debug)]
pub struct Row {
	/// The group it is shown under.
	pub group: Group,
	/// What it does; also the name [`key`] finds it by.
	pub label: Key,
	/// The keys that do it.
	pub chords: Vec<Chord>,
	/// What pressing them does.
	pub act: Act,
}

impl Row {
	/// The keys as one line: "Ctrl+N" or "Delete, Backspace".
	pub fn keys_text(&self) -> String {
		let separator = ui(keys::PLATEN_SHORTCUTS_KEYS_SEPARATOR).resolve();
		self.chords
			.iter()
			.map(|chord| chord.text())
			.collect::<Vec<_>>()
			.join(&separator)
	}

	/// What a screen reader hears for the row: "Preview: Ctrl+P".
	pub fn spoken(&self) -> String {
		crate::i18n::t(keys::PLATEN_SHORTCUTS_ROW)
			.arg("action", ui(self.label).resolve())
			.arg("keys", self.keys_text())
			.ui()
			.resolve()
	}
}

fn row(group: Group, label: Key, chords: &[Shortcut], act: Act) -> Row {
	Row {
		group,
		label,
		chords: chords.iter().copied().map(Chord::Key).collect(),
		act,
	}
}

fn text_row(group: Group, label: Key, chords: Vec<Chord>) -> Row {
	Row {
		group,
		label,
		chords,
		act: Act::Viewer,
	}
}

fn pane(message: CanvasMsg) -> Msg {
	Msg::Canvas(message)
}

fn adjust(message: AdjustMsg) -> Msg {
	Msg::Adjust(message)
}

fn plain(key: NamedKey) -> Shortcut {
	Shortcut::named(key)
}

/// Every shortcut, in the order the window shows them.
pub fn rows() -> Vec<Row> {
	use Group::{Adjustments, General, Presets, Scan, Selection, View};
	let ctrl = Shortcut::ctrl;
	vec![
		// Scan
		row(
			Scan,
			keys::PLATEN_SHORTCUTS_PREVIEW,
			&[ctrl('p')],
			Act::Press(Msg::Preview),
		),
		row(
			Scan,
			keys::PLATEN_SHORTCUTS_SCAN,
			&[plain(NamedKey::Enter).with_ctrl()],
			Act::Press(Msg::Scan),
		),
		row(
			Scan,
			keys::PLATEN_SHORTCUTS_SAVE_PAGES,
			&[ctrl('s')],
			Act::Press(Msg::Pages(PagesMsg::Save)),
		),
		row(
			Scan,
			keys::PLATEN_SHORTCUTS_ESCAPE,
			&[plain(NamedKey::Escape)],
			Act::Press(pane(CanvasMsg::Escape)),
		),
		row(
			Scan,
			keys::PLATEN_SHORTCUTS_DETECT,
			&[ctrl('d')],
			Act::Press(Msg::Detect(DetectMsg::Run)),
		),
		// Selection
		row(
			Selection,
			keys::PLATEN_SHORTCUTS_ADD,
			&[ctrl('n')],
			Act::Press(pane(CanvasMsg::Add)),
		),
		row(
			Selection,
			keys::PLATEN_SHORTCUTS_DUPLICATE,
			&[ctrl('d').with_shift()],
			Act::Press(pane(CanvasMsg::Duplicate)),
		),
		row(
			Selection,
			keys::PLATEN_SHORTCUTS_REMOVE,
			&[plain(NamedKey::Delete), plain(NamedKey::Backspace)],
			Act::Viewer,
		),
		row(
			Selection,
			keys::PLATEN_SHORTCUTS_SELECT_ALL,
			&[ctrl('a')],
			Act::Press(pane(CanvasMsg::SelectAll)),
		),
		row(
			Selection,
			keys::PLATEN_SHORTCUTS_UNDO,
			&[ctrl('z')],
			Act::Press(Msg::History(HistoryMsg::Undo)),
		),
		row(
			Selection,
			keys::PLATEN_SHORTCUTS_REDO,
			&[ctrl('z').with_shift(), ctrl('y')],
			Act::Press(Msg::History(HistoryMsg::Redo)),
		),
		row(
			Selection,
			keys::PLATEN_SHORTCUTS_ROTATE_LEFT,
			&[ctrl('[')],
			Act::Press(pane(CanvasMsg::Turn(false))),
		),
		row(
			Selection,
			keys::PLATEN_SHORTCUTS_ROTATE_RIGHT,
			&[ctrl(']')],
			Act::Press(pane(CanvasMsg::Turn(true))),
		),
		row(
			Selection,
			keys::PLATEN_SHORTCUTS_WALK,
			&[plain(NamedKey::Tab), plain(NamedKey::Tab).with_shift()],
			Act::Viewer,
		),
		text_row(
			Selection,
			keys::PLATEN_SHORTCUTS_MOVE,
			vec![Chord::Text(keys::PLATEN_SHORTCUTS_KEYS_ARROWS)],
		),
		text_row(
			Selection,
			keys::PLATEN_SHORTCUTS_RESIZE,
			vec![Chord::Text(keys::PLATEN_SHORTCUTS_KEYS_ALT_ARROWS)],
		),
		row(
			Selection,
			keys::PLATEN_SHORTCUTS_TICK,
			&[plain(NamedKey::Space)],
			Act::Viewer,
		),
		row(
			Selection,
			keys::PLATEN_SHORTCUTS_OPEN,
			&[plain(NamedKey::Enter)],
			Act::Viewer,
		),
		// View
		row(
			View,
			keys::PLATEN_SHORTCUTS_ZOOM_IN,
			&[ctrl('='), ctrl('+')],
			Act::Press(pane(CanvasMsg::ZoomIn)),
		),
		row(
			View,
			keys::PLATEN_SHORTCUTS_ZOOM_OUT,
			&[ctrl('-')],
			Act::Press(pane(CanvasMsg::ZoomOut)),
		),
		row(
			View,
			keys::PLATEN_SHORTCUTS_ZOOM_FIT,
			&[ctrl('0')],
			Act::Press(pane(CanvasMsg::ZoomFit)),
		),
		row(
			View,
			keys::PLATEN_SHORTCUTS_ZOOM_ACTUAL,
			&[ctrl('1')],
			Act::Press(pane(CanvasMsg::ZoomActual)),
		),
		row(
			View,
			keys::PLATEN_SHORTCUTS_ZOOM_SELECTION,
			&[ctrl('2')],
			Act::Press(pane(CanvasMsg::ZoomSelection)),
		),
		row(
			View,
			keys::PLATEN_SHORTCUTS_VIEW,
			&[ctrl('g')],
			Act::Press(Msg::ToggleView),
		),
		row(
			View,
			keys::PLATEN_SHORTCUTS_DETAIL,
			&[ctrl('a').with_shift()],
			Act::Press(Msg::ToggleDetail),
		),
		row(
			View,
			keys::PLATEN_SHORTCUTS_REGION,
			&[Shortcut::function(6), Shortcut::function(6).with_shift()],
			Act::Toolkit,
		),
		// Adjustments
		row(
			Adjustments,
			keys::PLATEN_SHORTCUTS_BEFORE,
			&[Shortcut::plain(ShortcutKey::Char('\\'))],
			Act::Hold(
				adjust(AdjustMsg::Before(true)),
				adjust(AdjustMsg::Before(false)),
			),
		),
		row(
			Adjustments,
			keys::PLATEN_SHORTCUTS_AUTO,
			&[ctrl('u')],
			Act::Press(adjust(AdjustMsg::ToggleAuto(AdjustTarget::Active))),
		),
		row(
			Adjustments,
			keys::PLATEN_SHORTCUTS_RESET_AUTO,
			&[ctrl('u').with_shift()],
			Act::Press(adjust(AdjustMsg::ResetToAuto(AdjustTarget::Active))),
		),
		row(
			Adjustments,
			keys::PLATEN_SHORTCUTS_COPY_ADJUST,
			&[ctrl('c').with_alt()],
			Act::Press(adjust(AdjustMsg::Copy)),
		),
		row(
			Adjustments,
			keys::PLATEN_SHORTCUTS_PASTE_ADJUST,
			&[ctrl('v').with_alt()],
			Act::Press(adjust(AdjustMsg::Paste)),
		),
		row(
			Adjustments,
			keys::PLATEN_SHORTCUTS_COPY_ALL,
			&[ctrl('l').with_shift()],
			Act::Press(adjust(AdjustMsg::CopyToAll)),
		),
		row(
			Adjustments,
			keys::PLATEN_SHORTCUTS_SECTION,
			&[ctrl('j')],
			Act::Press(Msg::OpenSection(Section::Adjustments)),
		),
		// Presets
		row(
			Presets,
			keys::PLATEN_SHORTCUTS_SAVE_PRESET,
			&[ctrl('p').with_shift()],
			Act::Press(Msg::Preset(PresetMsg::OpenSave)),
		),
		// Window and app
		row(
			General,
			keys::PLATEN_SHORTCUTS_CHOOSE,
			&[ctrl('s').with_shift()],
			Act::Press(Msg::ChooseScanner),
		),
		row(
			General,
			keys::PLATEN_SHORTCUTS_REFRESH,
			&[Shortcut::function(5)],
			Act::Press(Msg::Refresh),
		),
		row(
			General,
			keys::PLATEN_SHORTCUTS_PREFS,
			&[ctrl(',')],
			Act::Press(Msg::Preferences),
		),
		row(
			General,
			keys::PLATEN_SHORTCUTS_HELP,
			&[Shortcut::function(1), ctrl('/')],
			Act::Press(Msg::Shortcuts),
		),
		row(
			General,
			keys::PLATEN_SHORTCUTS_QUIT,
			&[ctrl('q')],
			Act::Press(Msg::Quit),
		),
	]
}

/// The first key of the row named `label`, which the menu shows beside its item. Panics for a name that is not a row with a
/// key: the menu's test builds every menu, so a wrong name is found by `cargo test`.
pub fn key(label: Key) -> Shortcut {
	rows()
		.into_iter()
		.find(|row| row.label == label)
		.and_then(|row| {
			row.chords.iter().find_map(|chord| match chord {
				Chord::Key(shortcut) => Some(*shortcut),
				Chord::Text(_) => None,
			})
		})
		.unwrap_or_else(|| panic!("no shortcut row named {}", label.key()))
}

/// The keys of the row named `label` as text, for a tooltip.
pub fn text(label: Key) -> String {
	key(label).label()
}

/// The table the window dispatches from: every pressed and held row's keys.
pub fn window_shortcuts() -> Shortcuts<Msg> {
	window_shortcuts_except(&[])
}

/// [`window_shortcuts`] without the keys in `shown`: the keys the app menu shows beside its items, which Lintel's `Menus`
/// binds itself (and leaves inert while the item is off), so they must not be bound a second time (PLT-396).
pub fn window_shortcuts_except(shown: &[Shortcut]) -> Shortcuts<Msg> {
	let mut table = Shortcuts::new();
	for row in rows() {
		for chord in &row.chords {
			let Chord::Key(shortcut) = chord else {
				continue;
			};
			if shown.contains(shortcut) {
				continue;
			}
			table = match &row.act {
				Act::Press(message) => table.bind(*shortcut, message.clone()),
				Act::Hold(start, end) => table.bind_hold(*shortcut, start.clone(), end.clone()),
				Act::Viewer | Act::Toolkit => table,
			};
		}
	}
	table
}

/// How many keys [`window_shortcuts`] binds, counted from the rows.
pub fn bound_count() -> usize {
	rows()
		.iter()
		.filter(|row| matches!(row.act, Act::Press(_) | Act::Hold(..)))
		.map(|row| row.chords.len())
		.sum()
}
