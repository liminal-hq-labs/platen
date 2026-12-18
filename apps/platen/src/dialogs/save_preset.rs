// The Save preset dialog: a name, whether to keep the destination, and the validation of the name.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The Save… dialog (`docs/ui.md`, "Presets"; WP-PLT-20). A window of its own with its own runtime, like Preferences: it holds
//! the names already in use (a copy, taken when it opened), checks what is typed as it is typed, and on Save tells the main
//! window the name and the choices through a sink. An empty name is an error shown when Save is pressed; a name already in
//! use is shown at once and turns the Save button into Replace (PLT-303); a name the dropdown keeps for itself ("Last
//! used") is an error.

use std::sync::Arc;

use lintel_core::app::App;
use lintel_core::appearance::Appearance;
use lintel_core::element::Element;
use lintel_core::layout::{Align, Dim, Space, column};
use lintel_core::reference::{Label, LabelTone};
use lintel_core::task::{Command, Task};
use lintel_core::window_controls::WindowAction;
use lintel_i18n::UiText;
use lintel_widgets::button::ButtonVariant;
use lintel_widgets::checkbox::Checkbox;
use lintel_widgets::dialog::{CANCEL, Dialog, DialogAnswer, DialogButton, DialogSpec, OK};
use lintel_widgets::text_field::TextField;
use lintel_widgets::window_buttons::ControlsStyle;

use crate::i18n::{keys, t, ui};
use crate::presets::store::{self, Check};

/// The window's logical size.
pub const SIZE: (f64, f64) = (460.0, 330.0);

/// What the dialog asks the main window to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
	/// The name, trimmed.
	pub name: String,
	/// Keep the destination folder in the preset.
	pub destination: bool,
	/// Replace the preset that has the name.
	pub replace: bool,
}

/// Where the dialog tells the main window what to save.
pub type Sink = Arc<dyn Fn(Request) + Send + Sync>;

/// A message to the dialog.
#[derive(Clone, Debug)]
pub enum Msg {
	/// The name was edited.
	Name(String),
	/// The destination box was ticked or cleared.
	Destination(bool),
	/// A button or the window's Close.
	Answer(DialogAnswer),
}

/// The dialog's app.
pub struct SavePresetDialog {
	names: Vec<String>,
	name: String,
	destination: bool,
	/// Save was pressed with a problem: the problem shows even when it is only that nothing was typed.
	attempted: bool,
	style: ControlsStyle,
	sink: Sink,
	/// The system's text scale, which sizes the content to the window.
	scale: f32,
}

impl SavePresetDialog {
	/// A dialog that knows the names in use.
	pub fn new(names: Vec<String>, style: ControlsStyle, sink: Sink) -> SavePresetDialog {
		SavePresetDialog {
			names,
			name: String::new(),
			destination: false,
			attempted: false,
			style,
			sink,
			scale: 1.0,
		}
	}

	/// What is typed now, for the tests.
	pub fn name(&self) -> &str {
		&self.name
	}

	/// What is wrong with the name.
	pub fn problem(&self) -> Check {
		store::check(&self.name, &self.names, None)
	}

	/// The dialog's frame: title, Cancel, and Save (Replace for a name in use).
	pub fn spec(replace: bool) -> DialogSpec {
		DialogSpec::custom(ui(keys::PLATEN_PRESETS_SAVE_TITLE))
			.button(DialogButton::new(
				CANCEL,
				ui(keys::PLATEN_PRESETS_SAVE_CANCEL),
			))
			.button(
				DialogButton::new(
					OK,
					ui(if replace {
						keys::PLATEN_PRESETS_SAVE_REPLACE
					} else {
						keys::PLATEN_PRESETS_SAVE_SAVE
					}),
				)
				.variant(ButtonVariant::Primary),
			)
			.default_button(OK)
			.size(SIZE)
	}

	/// The default button's name, which has the focus when the window opens.
	pub fn default_label() -> Option<String> {
		SavePresetDialog::spec(false).default_label()
	}

	fn content(&self) -> Element<Msg> {
		let problem = self.problem();
		let shown = match &problem {
			Check::Empty if self.attempted => Some(ui(keys::PLATEN_PRESETS_SAVE_ERROR_EMPTY)),
			Check::Reserved => Some(
				t(keys::PLATEN_PRESETS_SAVE_ERROR_RESERVED)
					.arg("name", self.name.trim())
					.ui(),
			),
			_ => None,
		};
		let mut field = TextField::new(ui(keys::PLATEN_PRESETS_SAVE_NAME), self.name.clone())
			.placeholder(ui(keys::PLATEN_PRESETS_SAVE_PLACEHOLDER))
			.on_change(Msg::Name)
			.on_submit(Msg::Answer(DialogAnswer::Button(OK)));
		if let Some(error) = shown {
			field = field.invalid(true).error(error);
		}
		let mut body = vec![
			// The label sits above the field, where a person looks for it (P33).
			column([
				Element::from(
					Label::new(ui(keys::PLATEN_PRESETS_SAVE_NAME))
						.style("ui-sm")
						.tone(LabelTone::Secondary),
				)
				.width(Dim::Percent(100.0)),
				Element::from(field).width(Dim::Percent(100.0)),
			])
			.gap(Space::S1)
			.align(Align::Stretch),
			Element::from(
				Checkbox::new(ui(keys::PLATEN_PRESETS_SAVE_DESTINATION), self.destination)
					.on_change(Msg::Destination),
			),
			Element::from(
				Label::new(ui(keys::PLATEN_PRESETS_SAVE_DESTINATION_HINT))
					.style("ui-sm")
					.tone(LabelTone::Muted),
			)
			.width(Dim::Percent(100.0)),
		];
		if let Check::Taken(have) = &problem {
			body.push(
				Element::from(
					Label::new(t(keys::PLATEN_PRESETS_SAVE_TAKEN).arg("name", have).ui())
						.style("ui-sm")
						.tone(LabelTone::Secondary),
				)
				.width(Dim::Percent(100.0)),
			);
		}
		column(body)
			.gap(Space::S3)
			.align(Align::Stretch)
			.width(Dim::Px(super::body_width(SIZE, self.scale)))
	}

	fn answer(&mut self, answer: DialogAnswer) -> Task<Msg> {
		if answer != DialogAnswer::Button(OK) {
			return Task::command(Command::Window(WindowAction::Close));
		}
		match self.problem() {
			Check::Ok | Check::Taken(_) => {
				let replace = matches!(self.problem(), Check::Taken(_));
				(self.sink)(Request {
					name: self.name.trim().to_string(),
					destination: self.destination,
					replace,
				});
				Task::command(Command::Window(WindowAction::Close))
			}
			Check::Empty | Check::Reserved => {
				self.attempted = true;
				Task::none()
			}
		}
	}
}

impl App for SavePresetDialog {
	type Msg = Msg;

	fn update(&mut self, message: Msg) -> Task<Msg> {
		match message {
			Msg::Name(text) => {
				self.name = text;
				Task::none()
			}
			Msg::Destination(on) => {
				self.destination = on;
				Task::none()
			}
			Msg::Answer(answer) => self.answer(answer),
		}
	}

	fn view(&self) -> Element<Msg> {
		let replace = matches!(self.problem(), Check::Taken(_));
		Dialog::new(SavePresetDialog::spec(replace), Msg::Answer)
			.controls_style(self.style)
			.content(self.content())
			.into()
	}

	fn title(&self) -> UiText {
		ui(keys::PLATEN_PRESETS_SAVE_TITLE)
	}

	fn appearance_changed(&mut self, appearance: &Appearance) -> Task<Msg> {
		self.scale = super::text_scale_of(appearance);
		Task::none()
	}
}
