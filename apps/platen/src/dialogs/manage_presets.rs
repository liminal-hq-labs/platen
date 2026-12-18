// The Manage presets dialog: rename, duplicate and delete, with Undo for a delete.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The Manage presets dialog (`docs/ui.md`, "Presets"; WP-PLT-20). Like the others it is a window of its own: it keeps a copy
//! of the names, does each change to that copy with the same rules as the main window (`presets::store::check` and
//! `copy_name`) and tells the main window after each one, so the list here and the files there agree. A delete shows its own
//! Undo line, because the main window's toast cannot be reached while this dialog is open (PLT-306). Export and import are
//! left out (PLT-307).

use std::sync::Arc;

use lintel_core::app::App;
use lintel_core::appearance::Appearance;
use lintel_core::element::Element;
use lintel_core::layout::{Align, Dim, Space, column, row};
use lintel_core::reference::{Label, LabelTone};
use lintel_core::task::{Command, Task};
use lintel_core::window_controls::WindowAction;
use lintel_i18n::UiText;
use lintel_widgets::button::{Button, ButtonVariant};
use lintel_widgets::dialog::{Dialog, DialogAnswer, DialogButton, DialogSpec, OK};
use lintel_widgets::text_field::TextField;
use lintel_widgets::window_buttons::ControlsStyle;

use crate::i18n::{keys, t, ui};
use crate::presets::PresetMsg;
use crate::presets::store::{self, Check};

/// The window's logical size.
pub const SIZE: (f64, f64) = (520.0, 440.0);

/// Where the dialog tells the main window what it did.
pub type Sink = Arc<dyn Fn(PresetMsg) + Send + Sync>;

/// A message to the dialog.
#[derive(Clone, Debug)]
pub enum Msg {
	/// Rename was pressed on a row: its name becomes a field.
	StartRename(String),
	/// The rename field was edited.
	RenameText(String),
	/// The rename was confirmed.
	ConfirmRename,
	/// The rename was given up.
	CancelRename,
	/// Duplicate was pressed on a row.
	Duplicate(String),
	/// Delete was pressed on a row.
	Delete(String),
	/// Undo was pressed under a delete.
	Undo,
	/// A button or the window's Close.
	Answer(DialogAnswer),
}

/// The dialog's app.
pub struct ManagePresetsDialog {
	names: Vec<String>,
	/// The preset being renamed and what is typed for it.
	renaming: Option<(String, String)>,
	/// The preset just deleted, for Undo.
	deleted: Option<String>,
	style: ControlsStyle,
	sink: Sink,
	/// The system's text scale, which sizes the content to the window.
	scale: f32,
}

impl ManagePresetsDialog {
	/// A dialog over `names`, telling `sink` what it does.
	pub fn new(names: Vec<String>, style: ControlsStyle, sink: Sink) -> ManagePresetsDialog {
		ManagePresetsDialog {
			names,
			renaming: None,
			deleted: None,
			style,
			sink,
			scale: 1.0,
		}
	}

	/// The names as the dialog lists them.
	pub fn names(&self) -> &[String] {
		&self.names
	}

	fn sort(&mut self) {
		self.names.sort_by_key(|name| name.to_lowercase());
	}

	/// The dialog's frame: title and the Done button.
	pub fn spec() -> DialogSpec {
		DialogSpec::custom(ui(keys::PLATEN_PRESETS_MANAGE_TITLE))
			.button(
				DialogButton::new(OK, ui(keys::PLATEN_PRESETS_MANAGE_DONE))
					.variant(ButtonVariant::Primary),
			)
			.default_button(OK)
			.size(SIZE)
	}

	/// The default button's name, which has the focus when the window opens.
	pub fn default_label() -> Option<String> {
		ManagePresetsDialog::spec().default_label()
	}

	fn rename_problem(&self) -> Check {
		match &self.renaming {
			Some((from, text)) => store::check(text, &self.names, Some(from)),
			None => Check::Ok,
		}
	}

	fn rename_row(&self, from: &str, text: &str) -> Element<Msg> {
		let error = match self.rename_problem() {
			Check::Ok => None,
			Check::Empty => Some(ui(keys::PLATEN_PRESETS_SAVE_ERROR_EMPTY)),
			Check::Reserved => Some(
				t(keys::PLATEN_PRESETS_SAVE_ERROR_RESERVED)
					.arg("name", text.trim())
					.ui(),
			),
			Check::Taken(have) => Some(
				t(keys::PLATEN_PRESETS_MANAGE_ERROR_TAKEN)
					.arg("name", have)
					.ui(),
			),
		};
		let mut field = TextField::new(
			t(keys::PLATEN_PRESETS_MANAGE_RENAME_FIELD)
				.arg("name", from)
				.ui(),
			text.to_string(),
		)
		.on_change(Msg::RenameText)
		.on_submit(Msg::ConfirmRename);
		if let Some(error) = &error {
			field = field.invalid(true).error(error.clone());
		}
		let buttons = row([
			Element::from(
				Button::new(ui(keys::PLATEN_PRESETS_MANAGE_RENAME_OK))
					.variant(ButtonVariant::Primary)
					.on_press(Msg::ConfirmRename),
			)
			.shrink(0.0),
			Element::from(
				Button::new(ui(keys::PLATEN_PRESETS_SAVE_CANCEL)).on_press(Msg::CancelRename),
			)
			.shrink(0.0),
		])
		.gap(Space::S2);
		// The field takes the name's place in the row and the row's own buttons give way to Save and Cancel (P34).
		row([
			Element::from(field).grow(1.0).min_width(Dim::Px(0.0)),
			buttons,
		])
		.gap(Space::S2)
		.align(Align::Start)
	}

	fn name_row(&self, name: &str) -> Element<Msg> {
		let button = |label, key, message: Msg| {
			Element::from(
				Button::new(ui(label))
					.variant(ButtonVariant::Ghost)
					.accessible_name(t(key).arg("name", name).ui())
					.on_press(message),
			)
			.shrink(0.0)
		};
		row([
			Element::from(Label::new(UiText::data(name.to_string())).style("ui-md"))
				.grow(1.0)
				.min_width(Dim::Px(0.0)),
			button(
				keys::PLATEN_PRESETS_MANAGE_RENAME,
				keys::PLATEN_PRESETS_MANAGE_RENAME_A11Y,
				Msg::StartRename(name.to_string()),
			),
			button(
				keys::PLATEN_PRESETS_MANAGE_DUPLICATE,
				keys::PLATEN_PRESETS_MANAGE_DUPLICATE_A11Y,
				Msg::Duplicate(name.to_string()),
			),
			button(
				keys::PLATEN_PRESETS_MANAGE_DELETE,
				keys::PLATEN_PRESETS_MANAGE_DELETE_A11Y,
				Msg::Delete(name.to_string()),
			),
		])
		.gap(Space::S2)
		.align(Align::Center)
	}

	fn content(&self) -> Element<Msg> {
		let mut rows: Vec<Element<Msg>> = Vec::new();
		if self.names.is_empty() {
			rows.push(
				Element::from(
					Label::new(ui(keys::PLATEN_PRESETS_MANAGE_EMPTY))
						.style("ui-sm")
						.tone(LabelTone::Muted),
				)
				.width(Dim::Percent(100.0)),
			);
		}
		for name in &self.names {
			match &self.renaming {
				Some((from, text)) if from == name => rows.push(self.rename_row(from, text)),
				_ => rows.push(self.name_row(name)),
			}
		}
		if let Some(name) = &self.deleted {
			rows.push(
				row([
					Element::from(
						Label::new(t(keys::PLATEN_PRESETS_TOAST_DELETED).arg("name", name).ui())
							.style("ui-sm")
							.tone(LabelTone::Secondary),
					)
					.grow(1.0)
					.min_width(Dim::Px(0.0)),
					Element::from(Button::new(ui(keys::PLATEN_PRESETS_UNDO)).on_press(Msg::Undo))
						.shrink(0.0),
				])
				.gap(Space::S2)
				.align(Align::Center),
			);
		}
		column(rows)
			.gap(Space::S3)
			.align(Align::Stretch)
			.width(Dim::Px(super::body_width(SIZE, self.scale)))
	}

	fn tell(&self, message: PresetMsg) {
		(self.sink)(message);
	}
}

impl App for ManagePresetsDialog {
	type Msg = Msg;

	fn update(&mut self, message: Msg) -> Task<Msg> {
		match message {
			Msg::StartRename(name) => {
				self.renaming = Some((name.clone(), name));
			}
			Msg::RenameText(text) => {
				if let Some((_, typed)) = &mut self.renaming {
					*typed = text;
				}
			}
			Msg::ConfirmRename => {
				if self.rename_problem() == Check::Ok
					&& let Some((from, to)) = self.renaming.take()
				{
					let to = to.trim().to_string();
					if !store::same(&from, &to) || from != to {
						if let Some(slot) = self.names.iter_mut().find(|name| **name == from) {
							slot.clone_from(&to);
						}
						self.sort();
						self.tell(PresetMsg::Rename { from, to });
					}
				}
			}
			Msg::CancelRename => self.renaming = None,
			Msg::Duplicate(from) => {
				let to = store::copy_name(&from, &self.names);
				self.names.push(to.clone());
				self.sort();
				self.tell(PresetMsg::Duplicate { from, to });
			}
			Msg::Delete(name) => {
				self.names.retain(|have| *have != name);
				self.renaming = None;
				self.deleted = Some(name.clone());
				self.tell(PresetMsg::Delete(name));
			}
			Msg::Undo => {
				if let Some(name) = self.deleted.take() {
					if store::check(&name, &self.names, None) == Check::Ok {
						self.names.push(name);
						self.sort();
					}
					self.tell(PresetMsg::UndoDelete);
				}
			}
			Msg::Answer(_) => return Task::command(Command::Window(WindowAction::Close)),
		}
		Task::none()
	}

	fn view(&self) -> Element<Msg> {
		Dialog::new(ManagePresetsDialog::spec(), Msg::Answer)
			.controls_style(self.style)
			.content(self.content())
			.into()
	}

	fn title(&self) -> UiText {
		ui(keys::PLATEN_PRESETS_MANAGE_TITLE)
	}

	fn appearance_changed(&mut self, appearance: &Appearance) -> Task<Msg> {
		self.scale = super::text_scale_of(appearance);
		Task::none()
	}
}
