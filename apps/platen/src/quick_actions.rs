// The title bar's quick actions: New scan, Save, Undo and Redo, from one table.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The strip of icon buttons beside the app menu button (`docs/ui.md`, "Window anatomy"; owner decisions 44 and 45; PLT-390
//! to PLT-393). There is one table, [`Command`], and it makes both things that can run a command: the app menu's row
//! ([`Command::item`]) and the strip's button ([`actions`], which is [`QuickAction::from_item`] over the same row). A
//! button and its menu row therefore carry one label, one key, one availability and one message, and cannot drift.
//!
//! | Command | Menu row | Runs | On when | Icon |
//! |---|---|---|---|---|
//! | [`Command::NewScan`] | New scan, Ctrl+P | [`Msg::Preview`] | a scanner is ready, no job runs, and it is not a feeder | `Play` |
//! | [`Command::Save`] | Save, Ctrl+S | `PagesMsg::Save` | a feeder scan is holding pages and at least one is ticked | `Save` |
//! | [`Command::Undo`] | Undo, Ctrl+Z | `HistoryMsg::Undo` | [`Platen::can_undo`] | `Undo` |
//! | [`Command::Redo`] | Redo, Ctrl+Shift+Z | `HistoryMsg::Redo` | [`Platen::can_redo`] | `Redo` |

use lintel_widgets::menu_model::MenuItem;
use lintel_widgets::quick_actions::{QuickAction, QuickActions};
use lintel_widgets::ribbon::RibbonIcon;

use crate::app::Platen;
use crate::history::HistoryMsg;
use crate::i18n::{Key, keys, ui};
use crate::job::feeder::PagesMsg;
use crate::msg::Msg;
use crate::shortcuts::key;

/// A command that is both a row of the app menu and a button of the title bar's strip, in the strip's order.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Command {
	/// Runs Preview.
	NewScan,
	/// Saves the pages a feeder scan is holding.
	Save,
	/// Takes back the last step.
	Undo,
	/// Does the last undone step again.
	Redo,
}

impl Command {
	/// Every command, in the order the strip shows them.
	pub const ALL: [Command; 4] = [
		Command::NewScan,
		Command::Save,
		Command::Undo,
		Command::Redo,
	];

	/// A stable name for the drive interface and the tests.
	pub fn id(self) -> &'static str {
		match self {
			Command::NewScan => "new-scan",
			Command::Save => "save",
			Command::Undo => "undo",
			Command::Redo => "redo",
		}
	}

	/// The glyph from Lintel's ribbon set; the menu row draws none, so the button's is the only one.
	pub fn icon(self) -> RibbonIcon {
		match self {
			Command::NewScan => RibbonIcon::Play,
			Command::Save => RibbonIcon::Save,
			Command::Undo => RibbonIcon::Undo,
			Command::Redo => RibbonIcon::Redo,
		}
	}

	/// The label, from the catalogue.
	fn label(self) -> Key {
		match self {
			Command::NewScan => keys::PLATEN_APP_MENU_NEW_SCAN,
			Command::Save => keys::PLATEN_APP_MENU_SAVE,
			Command::Undo => keys::PLATEN_APP_MENU_UNDO,
			Command::Redo => keys::PLATEN_APP_MENU_REDO,
		}
	}

	/// The row of the shortcuts table whose keys the command shows.
	fn row(self) -> Key {
		match self {
			Command::NewScan => keys::PLATEN_SHORTCUTS_PREVIEW,
			Command::Save => keys::PLATEN_SHORTCUTS_SAVE_PAGES,
			Command::Undo => keys::PLATEN_SHORTCUTS_UNDO,
			Command::Redo => keys::PLATEN_SHORTCUTS_REDO,
		}
	}

	/// What running the command sends.
	pub fn message(self) -> Msg {
		match self {
			Command::NewScan => Msg::Preview,
			Command::Save => Msg::Pages(PagesMsg::Save),
			Command::Undo => Msg::History(HistoryMsg::Undo),
			Command::Redo => Msg::History(HistoryMsg::Redo),
		}
	}

	/// Whether the command can run now.
	pub fn enabled(self, app: &Platen) -> bool {
		match self {
			Command::NewScan => can_preview(app),
			Command::Save => can_save(app),
			Command::Undo => app.can_undo(),
			Command::Redo => app.can_redo(),
		}
	}

	/// The app menu's row for the command: the label, the key from the shortcuts table, the availability and the message.
	pub fn item(self, app: &Platen) -> MenuItem<Msg> {
		MenuItem::new(ui(self.label()), self.message())
			.shortcut(key(self.row()))
			.enabled(self.enabled(app))
	}
}

/// Whether a new preview can start: a scanner is ready, nothing runs and the source is not the feeder (which has no
/// preview). The footer's Preview button is off under the same conditions.
pub fn can_preview(app: &Platen) -> bool {
	app.state == crate::backend::State::Ready
		&& !app.form.feeder()
		&& !app.preview.busy()
		&& !app.job.busy()
}

/// Whether a feeder scan is holding pages with at least one ticked, which is when the Save under the page strip is on.
pub fn can_save(app: &Platen) -> bool {
	app.pages_waiting()
		&& app
			.job
			.feeder
			.as_ref()
			.is_some_and(|feeder| feeder.included() > 0)
}

/// The strip: one button per [`Command`], each made from the command's menu row.
pub fn actions(app: &Platen) -> QuickActions<Msg> {
	QuickActions::new(
		ui(keys::PLATEN_APP_QUICK_ACTIONS),
		Command::ALL
			.into_iter()
			.map(|command| QuickAction::from_item(command.id(), &command.item(app), command.icon()))
			.collect(),
	)
}
