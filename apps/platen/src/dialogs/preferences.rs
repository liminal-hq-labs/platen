// The Preferences dialog: theme, default destination folder, units and default format.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The Preferences dialog (`docs/ui.md`, "Preferences"; WP-PLT-25). It is an app of its own in a modal window: it holds a
//! copy of the [`Preferences`], edits it, and tells the main window the whole value through a sink after each edit, so
//! every choice applies and is saved at once. There is no Cancel and no Apply; Close, Escape and the title bar's Close
//! all leave what was chosen in place (PLT-151). Its pages for presets, naming and the preview arrive with later packages.

use std::sync::Arc;

use lintel_core::app::App;
use lintel_core::element::Element;
use lintel_core::layout::{Align, Dim, Space, column};
use lintel_core::reference::{Label, LabelTone};
use lintel_core::task::{Command, Task};
use lintel_core::window_controls::WindowAction;
use lintel_i18n::UiText;
use lintel_shell::dialog_window::{FileDialogRequest, FileKind, pick_in_background};
use lintel_widgets::button::ButtonVariant;
use lintel_widgets::dialog::{Dialog, DialogAnswer, DialogButton, DialogSpec, OK};
use lintel_widgets::file_picker::FilePicker;
use lintel_widgets::radio::{RadioGroup, RadioOption};
use lintel_widgets::segmented::segmented;
use lintel_widgets::window_buttons::ControlsStyle;

use crate::i18n::{Key, keys, ui};
use crate::settings::prefs::Preferences;
use crate::settings::{Format, Units};
use crate::theme::{self, ThemeChoice};

/// The window's logical size.
pub const SIZE: (f64, f64) = (560.0, 640.0);

/// Where the dialog tells the main window what the preferences are now.
pub type Sink = Arc<dyn Fn(Preferences) + Send + Sync>;

/// A message to the dialog.
#[derive(Clone, Debug)]
pub enum Msg {
	/// A theme, by position in [`ThemeChoice::ALL`].
	Theme(usize),
	/// A unit, by position.
	Units(usize),
	/// A format, by position.
	Format(usize),
	/// The folder field was edited.
	Folder(String),
	/// Browse was pressed.
	Browse,
	/// The chooser answered: a folder, or nothing when it was cancelled.
	Picked(Option<String>),
	/// A button or the window's Close.
	Answer(DialogAnswer),
}

/// The dialog's app.
pub struct PreferencesDialog {
	prefs: Preferences,
	/// The text in the folder field: what was typed, which may be empty (the default folder).
	folder: String,
	style: ControlsStyle,
	sink: Sink,
}

impl PreferencesDialog {
	/// A dialog showing `prefs`, telling `sink` after each change.
	pub fn new(prefs: Preferences, style: ControlsStyle, sink: Sink) -> PreferencesDialog {
		let folder = prefs.folder.clone().unwrap_or_default();
		PreferencesDialog {
			prefs,
			folder,
			style,
			sink,
		}
	}

	/// What the dialog holds now.
	pub fn preferences(&self) -> &Preferences {
		&self.prefs
	}

	fn changed(&self) {
		(self.sink)(self.prefs.clone());
	}

	/// The dialog's frame: title and the Close button.
	pub fn spec() -> DialogSpec {
		DialogSpec::custom(ui(keys::PLATEN_PREFS_TITLE))
			.button(
				DialogButton::new(OK, ui(keys::PLATEN_PREFS_DONE)).variant(ButtonVariant::Primary),
			)
			.default_button(OK)
			.size(SIZE)
	}

	/// The default button's name, which has the focus when the window opens.
	pub fn default_label() -> Option<String> {
		PreferencesDialog::spec().default_label()
	}

	fn content(&self) -> Element<Msg> {
		let theme = RadioGroup::new(
			ui(keys::PLATEN_PREFS_THEME_LABEL),
			ThemeChoice::ALL.map(|choice| RadioOption::new(ui(theme_label(choice)))),
		)
		.selected(Some(self.prefs.theme.index()))
		.on_select(Msg::Theme);
		let folder = FilePicker::new(ui(keys::PLATEN_PREFS_FOLDER_LABEL), self.folder.clone())
			.placeholder(UiText::data(self.prefs.folder_or_default()))
			.description(ui(keys::PLATEN_PREFS_FOLDER_HINT))
			.on_change(Msg::Folder)
			.on_browse(Msg::Browse);
		let units = segmented(
			ui(keys::PLATEN_PREFS_UNITS_LABEL),
			[
				ui(keys::PLATEN_AREA_UNIT_MM),
				ui(keys::PLATEN_AREA_UNIT_IN),
				ui(keys::PLATEN_AREA_UNIT_PX),
			],
			self.prefs.units.index(),
			Msg::Units,
		);
		let format = segmented(
			ui(keys::PLATEN_PREFS_FORMAT_LABEL),
			Format::ALL.map(|format| ui(format_label(format))),
			self.prefs.format.index(),
			Msg::Format,
		);
		column([
			heading(keys::PLATEN_PREFS_SECTION_APPEARANCE),
			Element::from(theme),
			hint(keys::PLATEN_PREFS_THEME_HINT),
			heading(keys::PLATEN_PREFS_SECTION_SAVING),
			Element::from(folder).width(Dim::Percent(100.0)),
			caption(keys::PLATEN_PREFS_FORMAT_LABEL),
			format,
			hint(keys::PLATEN_PREFS_FORMAT_HINT),
			heading(keys::PLATEN_PREFS_SECTION_SCANNING),
			caption(keys::PLATEN_PREFS_UNITS_LABEL),
			units,
			hint(keys::PLATEN_PREFS_UNITS_HINT),
		])
		.gap(Space::S2)
		.align(Align::Stretch)
		// The dialog's body takes its width from its content, so the content is given the window's width less the padding.
		.width(Dim::Px((SIZE.0 - 40.0) as f32))
	}
}

/// The theme's label, shared with the View menu.
pub fn theme_label(choice: ThemeChoice) -> Key {
	match choice {
		ThemeChoice::System => keys::PLATEN_APP_MENU_THEME_SYSTEM,
		ThemeChoice::Dark => keys::PLATEN_APP_MENU_THEME_DARK,
		ThemeChoice::Light => keys::PLATEN_APP_MENU_THEME_LIGHT,
		ThemeChoice::Violet => keys::PLATEN_APP_MENU_THEME_VIOLET,
		ThemeChoice::Classic => keys::PLATEN_APP_MENU_THEME_CLASSIC,
	}
}

fn format_label(format: Format) -> Key {
	match format {
		Format::Jpeg => keys::PLATEN_OUTPUT_FORMAT_JPEG,
		Format::Png => keys::PLATEN_OUTPUT_FORMAT_PNG,
		Format::Tiff => keys::PLATEN_OUTPUT_FORMAT_TIFF,
		Format::Pdf => keys::PLATEN_OUTPUT_FORMAT_PDF,
	}
}

fn heading(key: Key) -> Element<Msg> {
	Element::from(
		Label::new(ui(key))
			.style("app-subheading")
			.tone(LabelTone::Bright),
	)
	.width(Dim::Percent(100.0))
}

fn caption(key: Key) -> Element<Msg> {
	Element::from(
		Label::new(ui(key))
			.style("ui-sm")
			.tone(LabelTone::Secondary),
	)
	.width(Dim::Percent(100.0))
}

fn hint(key: Key) -> Element<Msg> {
	Element::from(Label::new(ui(key)).style("ui-sm").tone(LabelTone::Muted))
		.width(Dim::Percent(100.0))
}

impl App for PreferencesDialog {
	type Msg = Msg;

	fn update(&mut self, message: Msg) -> Task<Msg> {
		match message {
			Msg::Theme(index) => {
				self.prefs.theme = ThemeChoice::from_index(index);
				self.changed();
				// This window is a runtime of its own: it takes the theme as the main window does.
				return Task::command(Command::set_theme(theme::request(self.prefs.theme)));
			}
			Msg::Units(index) => {
				self.prefs.units = Units::from_index(index);
				self.changed();
			}
			Msg::Format(index) => {
				if let Some(format) = Format::ALL.get(index) {
					self.prefs.format = *format;
					self.changed();
				}
			}
			Msg::Folder(text) => {
				self.prefs.folder = Some(text.trim().to_string()).filter(|text| !text.is_empty());
				self.folder = text;
				self.changed();
			}
			Msg::Browse => {
				let request = FileDialogRequest {
					kind: FileKind::Folder,
					title: ui(keys::PLATEN_PREFS_FOLDER_CHOOSE).resolve(),
					directory: Some(std::path::PathBuf::from(expand(
						&self.prefs.folder_or_default(),
					)))
					.filter(|path| path.is_dir()),
					..FileDialogRequest::default()
				};
				return Task::spawn(|proxy| {
					pick_in_background(request, move |path| {
						proxy.send(Msg::Picked(
							path.map(|path| path.to_string_lossy().into_owned()),
						));
					});
				});
			}
			Msg::Picked(path) => {
				if let Some(path) = path {
					self.prefs.folder = Some(path.clone());
					self.folder = path;
					self.changed();
				}
			}
			Msg::Answer(_) => return Task::command(Command::Window(WindowAction::Close)),
		}
		Task::none()
	}

	fn view(&self) -> Element<Msg> {
		Dialog::new(PreferencesDialog::spec(), Msg::Answer)
			.controls_style(self.style)
			.content(self.content())
			.into()
	}

	fn title(&self) -> UiText {
		ui(keys::PLATEN_PREFS_TITLE)
	}
}

/// A path with `~` written out, for the chooser's starting folder.
fn expand(path: &str) -> String {
	match (path.strip_prefix('~'), std::env::var("HOME")) {
		(Some(rest), Ok(home)) => format!("{home}{rest}"),
		_ => path.to_string(),
	}
}
