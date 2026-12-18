// What the window remembers about presets: the list, which one is applied, and the note about how it fitted.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The model behind the Preset dropdown (`docs/ui.md`, "Presets"). The dropdown's entries are `Last used`, `Photo defaults`,
//! `Document defaults`, the saved presets in name order, and `Manage presets…` last (the Lintel dropdown has no divider,
//! PLT-304).

use lintel_widgets::toast::ToastId;

use super::preset::Preset;
use crate::msg::Kind;
use crate::settings::form::Form;

/// What the dropdown's position means.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
	/// The settings before the last preset was applied, or as they are.
	LastUsed,
	/// The built-in Photo settings.
	Photo,
	/// The built-in Document settings.
	Document,
	/// A saved preset, by name.
	Named(String),
	/// The Manage presets… entry.
	Manage,
}

/// A message about presets, from the column, the menu, a dialog or a driven scenario.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PresetMsg {
	/// Apply this entry.
	Apply(Entry),
	/// The Save… button: the dialog opens.
	OpenSave,
	/// Manage presets…: the dialog opens.
	OpenManage,
	/// The Save dialog's answer: save the form's settings under `name`.
	Save {
		/// The name.
		name: String,
		/// Keep the destination folder in the preset.
		destination: bool,
		/// Replace a preset of that name.
		replace: bool,
	},
	/// Update the applied preset with the form's settings.
	Update,
	/// Give a preset a new name.
	Rename {
		/// The name it has.
		from: String,
		/// The name it gets.
		to: String,
	},
	/// Make a copy of a preset under a new name.
	Duplicate {
		/// The preset copied.
		from: String,
		/// The copy's name.
		to: String,
	},
	/// Delete a preset (Undo brings it back).
	Delete(String),
	/// Put back the preset just deleted.
	UndoDelete,
}

/// The first position of a saved preset in the dropdown.
pub const FIRST_NAMED: usize = 3;

/// Which entry is applied, and the settings it left in the form (so a later edit shows as "changed").
#[derive(Clone, Debug)]
pub struct Applied {
	/// The entry.
	pub entry: Entry,
	/// The settings as applying it left them, after the scanner fitted what it could.
	pub snapshot: Preset,
	/// Whether the destination is part of what it set.
	pub with_destination: bool,
}

/// The presets of the window.
#[derive(Debug, Default)]
pub struct PresetState {
	/// The saved presets, in name order.
	pub list: Vec<Preset>,
	/// The entry applied now; `None` is "Last used".
	pub applied: Option<Applied>,
	/// The settings before the last apply, which "Last used" puts back.
	pub before: Option<Preset>,
	/// How the last apply fitted, until the next edit: what the note under the Preset row says.
	pub note: Option<String>,
	/// The preset just deleted, for Undo.
	pub deleted: Option<Preset>,
	/// The toast offering that Undo.
	pub deleted_toast: Option<ToastId>,
	/// Files that could not be read at start (each was set aside).
	pub unreadable: usize,
}

impl PresetState {
	/// The names, in order.
	pub fn names(&self) -> Vec<String> {
		self.list.iter().map(|preset| preset.name.clone()).collect()
	}

	/// The preset with this name.
	pub fn get(&self, name: &str) -> Option<&Preset> {
		self.list
			.iter()
			.find(|preset| super::store::same(&preset.name, name))
	}

	/// What a dropdown position means.
	pub fn entry(&self, index: usize) -> Entry {
		match index {
			0 => Entry::LastUsed,
			1 => Entry::Photo,
			2 => Entry::Document,
			n => match self.list.get(n - FIRST_NAMED) {
				Some(preset) => Entry::Named(preset.name.clone()),
				None => Entry::Manage,
			},
		}
	}

	/// The dropdown position of the applied entry.
	pub fn selected(&self) -> usize {
		match self.applied.as_ref().map(|applied| &applied.entry) {
			None | Some(Entry::LastUsed | Entry::Manage) => 0,
			Some(Entry::Photo) => 1,
			Some(Entry::Document) => 2,
			Some(Entry::Named(name)) => self
				.list
				.iter()
				.position(|preset| super::store::same(&preset.name, name))
				.map_or(0, |at| at + FIRST_NAMED),
		}
	}

	/// How many positions the dropdown has.
	pub fn positions(&self) -> usize {
		FIRST_NAMED + self.list.len() + 1
	}

	/// Whether the form differs from what the applied entry left.
	pub fn changed(&self, form: &Form) -> bool {
		self.applied.as_ref().is_some_and(|applied| {
			!Preset::from_form(form, "", applied.with_destination).same_settings(&applied.snapshot)
		})
	}

	/// The name of the applied saved preset when the form has moved from it: what Update would rewrite.
	pub fn updatable(&self, form: &Form) -> Option<&str> {
		match self.applied.as_ref().map(|applied| &applied.entry) {
			Some(Entry::Named(name)) if self.changed(form) => Some(name.as_str()),
			_ => None,
		}
	}

	/// The kind a built-in entry stands for.
	pub fn built_in(entry: &Entry) -> Option<Kind> {
		match entry {
			Entry::Photo => Some(Kind::Photo),
			Entry::Document => Some(Kind::Document),
			_ => None,
		}
	}
}
