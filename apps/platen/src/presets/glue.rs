// The window's side of presets: applying, saving, managing, and the two dialog windows.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! `impl Platen` for presets. Every change goes through [`Platen::preset_update`] so the toast, the note under the Preset
//! row, the per-scanner file and the files in `presets/` agree. With no config folder (a test with no disk) the list lives in
//! memory only.

use std::sync::Arc;

use lintel_core::task::Task;
use lintel_i18n::UiText;
use lintel_widgets::toast::{Toast, ToastTone};

use super::preset::Preset;
use super::state::{Applied, Entry, PresetMsg, PresetState};
use super::store::{self, Check};
use crate::app::Platen;
use crate::backend::State;
use crate::i18n::{keys, t, ui};
use crate::msg::Msg;
use crate::preview::FormEdit;
use crate::settings::Notice;

impl Platen {
	/// The presets, for the dropdown, the dialogs and the tests.
	pub fn presets(&self) -> &PresetState {
		&self.presets
	}

	/// Reads the saved presets from the config folder (a first run has none).
	pub(crate) fn load_presets(&mut self) {
		if let Some(dir) = self.config_dir.clone() {
			let (list, unreadable) = store::load_all(&dir);
			self.presets.list = list;
			self.presets.unreadable = unreadable;
		}
	}

	/// Writes the global last-used settings, which a scanner with no file of its own starts from (PLT-305).
	pub(crate) fn save_last_used(&self) {
		if let Some(dir) = self.config_dir.clone() {
			let _ = store::save_last_used(&dir, &Preset::from_form(&self.form, "", true));
		}
	}

	/// A scanner with no file of its own opened: it starts from the last settings used on any scanner, fitted to it.
	pub(crate) fn start_from_last_used(&mut self) {
		if let Some(dir) = self.config_dir.clone()
			&& let Some(last) = store::load_last_used(&dir)
		{
			let _ = last.apply(&mut self.form);
		}
	}

	/// A dropdown position was chosen.
	pub(crate) fn preset_pick(&mut self, index: usize) -> Task<Msg> {
		match self.presets.entry(index) {
			Entry::Manage => self.preset_update(PresetMsg::OpenManage),
			entry => self.preset_update(PresetMsg::Apply(entry)),
		}
	}

	fn push_toast(&mut self, tone: ToastTone, text: UiText) -> Task<Msg> {
		let (_, announce) = self.toasts.push(Toast::new(tone, text));
		announce
	}

	fn preset_problem(&mut self) {
		self.form.notice = Some(Notice::Problem);
	}

	/// One message about presets.
	pub(crate) fn preset_update(&mut self, message: PresetMsg) -> Task<Msg> {
		match message {
			PresetMsg::Apply(entry) => self.preset_apply(entry),
			PresetMsg::OpenSave => self.open_save_dialog(),
			PresetMsg::OpenManage => self.open_manage_dialog(),
			PresetMsg::Save {
				name,
				destination,
				replace,
			} => self.preset_save(&name, destination, replace),
			PresetMsg::Update => self.preset_refresh(),
			PresetMsg::Rename { from, to } => self.preset_rename(&from, &to),
			PresetMsg::Duplicate { from, to } => self.preset_duplicate(&from, &to),
			PresetMsg::Delete(name) => self.preset_delete(&name),
			PresetMsg::UndoDelete => self.preset_undelete(),
		}
	}

	fn preset_apply(&mut self, entry: Entry) -> Task<Msg> {
		self.open_pick = None;
		if self.form.caps.is_none() || self.state != State::Ready {
			return Task::none();
		}
		let size_before = (self.form.size.clone(), self.form.landscape);
		let straighten_before = self.form.straighten;
		// "Last used" puts back what the settings were before presets were applied.
		let moved = self.presets.applied.is_none() || self.presets.changed(&self.form);
		if (moved || self.presets.before.is_none()) && entry != Entry::LastUsed {
			self.presets.before = Some(Preset::from_form(&self.form, "", true));
		}
		let (outcome, name, applied) = match &entry {
			Entry::LastUsed => {
				let name = t(keys::PLATEN_SCANNER_PRESET_LAST_USED).resolve();
				match self.presets.before.take() {
					Some(before) => (before.apply(&mut self.form), name, None),
					None => (Default::default(), name, None),
				}
			}
			Entry::Photo | Entry::Document => {
				let kind = PresetState::built_in(&entry).unwrap_or(crate::msg::Kind::Photo);
				let name = t(if kind == crate::msg::Kind::Photo {
					keys::PLATEN_SCANNER_PRESET_PHOTO
				} else {
					keys::PLATEN_SCANNER_PRESET_DOCUMENT
				})
				.resolve();
				let outcome = super::apply::Outcome {
					commands: super::apply::apply_defaults(&mut self.form, kind),
					..Default::default()
				};
				self.form.refit();
				let snapshot = Preset::from_form(&self.form, "", false);
				let applied = Applied {
					entry: entry.clone(),
					snapshot,
					with_destination: false,
				};
				(outcome, name, Some(applied))
			}
			Entry::Named(name) => {
				let Some(preset) = self.presets.get(name).cloned() else {
					return Task::none();
				};
				let outcome = preset.apply(&mut self.form);
				let with_destination = preset.destination.is_some();
				let snapshot = Preset::from_form(&self.form, "", with_destination);
				let applied = Applied {
					entry: Entry::Named(preset.name.clone()),
					snapshot,
					with_destination,
				};
				(outcome, preset.name, Some(applied))
			}
			Entry::Manage => return Task::none(),
		};
		self.presets.applied = applied;
		self.send(outcome.commands.clone());
		if (self.form.size.clone(), self.form.landscape) != size_before {
			self.after_form_edit(FormEdit::Size);
		}
		if self.form.straighten != straighten_before {
			self.after_form_edit(FormEdit::Straighten);
		}
		let text = outcome.message(&name);
		self.presets.note = (!outcome.exact()).then(|| text.clone());
		self.save();
		self.push_toast(ToastTone::Info, UiText::data(text))
	}

	fn preset_save(&mut self, name: &str, destination: bool, replace: bool) -> Task<Msg> {
		let name = name.trim().to_string();
		let check = store::check(&name, &self.presets.names(), None);
		let replacing = match check {
			Check::Ok => false,
			Check::Taken(_) if replace => true,
			_ => return Task::none(),
		};
		let mut preset = Preset::from_form(&self.form, &name, destination);
		preset.made_on = self.scanner_name();
		if let Some(dir) = self.config_dir.clone()
			&& store::save(&dir, &preset).is_err()
		{
			self.preset_problem();
			return Task::none();
		}
		self.presets
			.list
			.retain(|have| !store::same(&have.name, &name));
		self.presets.list.push(preset.clone());
		store::sort(&mut self.presets.list);
		self.presets.applied = Some(Applied {
			entry: Entry::Named(name.clone()),
			snapshot: Preset::from_form(&self.form, "", destination),
			with_destination: destination,
		});
		self.presets.note = None;
		let key = if replacing {
			keys::PLATEN_PRESETS_TOAST_REPLACED
		} else {
			keys::PLATEN_PRESETS_TOAST_SAVED
		};
		let text = t(key).arg("name", &name).ui();
		self.push_toast(ToastTone::Success, text)
	}

	fn preset_refresh(&mut self) -> Task<Msg> {
		let Some(Entry::Named(name)) = self.presets.applied.as_ref().map(|a| a.entry.clone())
		else {
			return Task::none();
		};
		let Some(old) = self.presets.get(&name).cloned() else {
			return Task::none();
		};
		let destination = old.destination.is_some();
		let mut preset = Preset::from_form(&self.form, &old.name, destination);
		preset.made_on = self.scanner_name().or(old.made_on);
		if let Some(dir) = self.config_dir.clone()
			&& store::save(&dir, &preset).is_err()
		{
			self.preset_problem();
			return Task::none();
		}
		if let Some(slot) = self
			.presets
			.list
			.iter_mut()
			.find(|have| store::same(&have.name, &name))
		{
			*slot = preset;
		}
		self.presets.applied = Some(Applied {
			entry: Entry::Named(name.clone()),
			snapshot: Preset::from_form(&self.form, "", destination),
			with_destination: destination,
		});
		self.presets.note = None;
		let text = t(keys::PLATEN_PRESETS_TOAST_UPDATED)
			.arg("name", &name)
			.ui();
		self.push_toast(ToastTone::Success, text)
	}

	fn preset_rename(&mut self, from: &str, to: &str) -> Task<Msg> {
		let names = self.presets.names();
		if store::check(to, &names, Some(from)) != Check::Ok {
			return Task::none();
		}
		let Some(old) = self.presets.get(from).cloned() else {
			return Task::none();
		};
		let renamed = match self.config_dir.clone() {
			Some(dir) => match store::rename(&dir, &old, to) {
				Ok(renamed) => renamed,
				Err(_) => {
					self.preset_problem();
					return Task::none();
				}
			},
			None => Preset {
				name: to.trim().to_string(),
				..old.clone()
			},
		};
		self.presets
			.list
			.retain(|have| !store::same(&have.name, &old.name));
		self.presets.list.push(renamed.clone());
		store::sort(&mut self.presets.list);
		if let Some(applied) = &mut self.presets.applied
			&& matches!(&applied.entry, Entry::Named(name) if store::same(name, from))
		{
			applied.entry = Entry::Named(renamed.name);
		}
		Task::none()
	}

	fn preset_duplicate(&mut self, from: &str, to: &str) -> Task<Msg> {
		if store::check(to, &self.presets.names(), None) != Check::Ok {
			return Task::none();
		}
		let Some(source) = self.presets.get(from).cloned() else {
			return Task::none();
		};
		let copy = Preset {
			name: to.trim().to_string(),
			..source
		};
		if let Some(dir) = self.config_dir.clone()
			&& store::save(&dir, &copy).is_err()
		{
			self.preset_problem();
			return Task::none();
		}
		self.presets.list.push(copy);
		store::sort(&mut self.presets.list);
		Task::none()
	}

	fn preset_delete(&mut self, name: &str) -> Task<Msg> {
		let Some(old) = self.presets.get(name).cloned() else {
			return Task::none();
		};
		if let Some(dir) = self.config_dir.clone()
			&& store::delete(&dir, &old.name).is_err()
		{
			self.preset_problem();
			return Task::none();
		}
		self.presets
			.list
			.retain(|have| !store::same(&have.name, &old.name));
		if matches!(&self.presets.applied, Some(a) if matches!(&a.entry, Entry::Named(n) if store::same(n, name)))
		{
			self.presets.applied = None;
		}
		if let Some(id) = self.presets.deleted_toast.take() {
			self.toasts.dismiss(id);
		}
		let toast = Toast::new(
			ToastTone::Info,
			t(keys::PLATEN_PRESETS_TOAST_DELETED)
				.arg("name", &old.name)
				.ui(),
		)
		.action(
			ui(keys::PLATEN_PRESETS_UNDO),
			Msg::Preset(PresetMsg::UndoDelete),
		)
		.lasts(None);
		self.presets.deleted = Some(old);
		let (id, announce) = self.toasts.push(toast);
		self.presets.deleted_toast = Some(id);
		announce
	}

	fn preset_undelete(&mut self) -> Task<Msg> {
		let Some(old) = self.presets.deleted.take() else {
			return Task::none();
		};
		if let Some(id) = self.presets.deleted_toast.take() {
			self.toasts.dismiss(id);
		}
		// Someone made a new preset with the name meanwhile: the old one stays deleted rather than overwrite it.
		if store::check(&old.name, &self.presets.names(), None) != Check::Ok {
			return Task::none();
		}
		if let Some(dir) = self.config_dir.clone()
			&& store::save(&dir, &old).is_err()
		{
			self.preset_problem();
			return Task::none();
		}
		let text = t(keys::PLATEN_PRESETS_TOAST_RESTORED)
			.arg("name", &old.name)
			.ui();
		self.presets.list.push(old);
		store::sort(&mut self.presets.list);
		self.push_toast(ToastTone::Success, text)
	}

	// ----- The two windows --------------------------------------------------------------------------------------------

	/// Opens the Save dialog over this window. It tells the app what was chosen as `Msg::Preset(PresetMsg::Save{..})`.
	fn open_save_dialog(&self) -> Task<Msg> {
		use crate::dialogs::save_preset::{self, SavePresetDialog};
		let Some(shell) = self.shell.get().cloned() else {
			return Task::none();
		};
		let Ok(theme) = self.theme_now() else {
			return Task::none();
		};
		let scale = self.text_scale();
		let names = self.presets.names();
		Task::spawn(move |proxy| {
			use lintel_shell::dialog_window::{AnswerSlot, DialogWindow, open};
			use lintel_widgets::dialog::DialogAnswer;
			let window = DialogWindow::new(crate::dialogs::scaled(save_preset::SIZE, scale))
				.focus_on(SavePresetDialog::default_label());
			let slot = AnswerSlot::new(|_: DialogAnswer| {});
			let sink: save_preset::Sink = Arc::new(move |request| {
				proxy.send(Msg::Preset(PresetMsg::Save {
					name: request.name,
					destination: request.destination,
					replace: request.replace,
				}));
			});
			open(
				&shell,
				window,
				theme,
				crate::text::ShellText::new,
				slot.clone(),
				DialogAnswer::Dismissed,
				move |_slot| SavePresetDialog::new(names, crate::view::STYLE, sink),
			);
		})
	}

	/// Opens the Manage presets dialog over this window.
	pub(crate) fn open_manage_dialog(&self) -> Task<Msg> {
		use crate::dialogs::manage_presets::{self, ManagePresetsDialog};
		let Some(shell) = self.shell.get().cloned() else {
			return Task::none();
		};
		let Ok(theme) = self.theme_now() else {
			return Task::none();
		};
		let scale = self.text_scale();
		let names = self.presets.names();
		Task::spawn(move |proxy| {
			use lintel_shell::dialog_window::{AnswerSlot, DialogWindow, open};
			use lintel_widgets::dialog::DialogAnswer;
			let window = DialogWindow::new(crate::dialogs::scaled(manage_presets::SIZE, scale))
				.focus_on(ManagePresetsDialog::default_label());
			let slot = AnswerSlot::new(|_: DialogAnswer| {});
			let sink: manage_presets::Sink = Arc::new(move |message| {
				proxy.send(Msg::Preset(message));
			});
			open(
				&shell,
				window,
				theme,
				crate::text::ShellText::new,
				slot.clone(),
				DialogAnswer::Dismissed,
				move |_slot| ManagePresetsDialog::new(names, crate::view::STYLE, sink),
			);
		})
	}
}
