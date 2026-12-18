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
use lintel_core::appearance::Appearance;
use lintel_core::element::Element;
use lintel_core::layout::{Align, Dim, Space, column, row};
use lintel_core::reference::{Label, LabelTone};
use lintel_core::task::{Command, Task};
use lintel_core::window_controls::WindowAction;
use lintel_i18n::UiText;
use lintel_shell::dialog_window::{FileDialogRequest, FileKind, pick_in_background};
use lintel_widgets::button::{Button, ButtonVariant};
use lintel_widgets::dialog::{Dialog, DialogAnswer, DialogButton, DialogSpec, OK};
use lintel_widgets::file_picker::FilePicker;
use lintel_widgets::radio::{RadioGroup, RadioOption};
use lintel_widgets::scroll::scroll_view;
use lintel_widgets::segmented::segmented;
use lintel_widgets::window_buttons::ControlsStyle;

use crate::i18n::{Key, keys, t, ui};
use crate::settings::prefs::Preferences;
use crate::settings::{Format, Units};
use crate::theme::{self, OverrideState, Report, Reset, ThemeChoice};

/// The window's logical size.
pub const SIZE: (f64, f64) = (560.0, 600.0);

/// The room the title bar, the button row and the padding take from the window; the scrolling body gets the rest.
const CHROME: f64 = 150.0;

/// Where the dialog tells the main window what the preferences are now.
pub type Sink = Arc<dyn Fn(Preferences) + Send + Sync>;

/// Where the dialog tells the main window that Reset renamed the override file (or could not).
pub type ResetSink = Arc<dyn Fn(Reset) + Send + Sync>;

/// Where the dialog asks the main window to open Manage presets.
pub type ManageSink = Arc<dyn Fn() + Send + Sync>;

/// A message to the dialog.
#[derive(Clone, Debug)]
pub enum Msg {
	/// The Manage presets… button.
	ManagePresets,
	/// A theme, by position in [`ThemeChoice::ALL`].
	Theme(usize),
	/// A unit, by position.
	Units(usize),
	/// A format, by position.
	Format(usize),
	/// Reset was pressed: the colour override goes off and its file is set aside.
	ResetOverride,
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
	/// The colour override and what became of it, with the desktop's scheme, for "Follow the system".
	over: OverrideState,
	scheme: Option<lintel_tokens::Scheme>,
	reset_sink: Option<ResetSink>,
	/// The saved presets' names, read-only here (WP-PLT-20), and where Manage presets… goes.
	presets: Vec<String>,
	manage: Option<ManageSink>,
	/// The system's text scale, which sizes the content to the window.
	scale: f32,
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
			over: OverrideState::default(),
			scheme: None,
			reset_sink: None,
			presets: Vec::new(),
			manage: None,
			scale: 1.0,
		}
	}

	/// The dialog also lists the saved presets and offers Manage presets…, which tells `manage`.
	#[must_use]
	pub fn with_presets(mut self, names: Vec<String>, manage: ManageSink) -> PreferencesDialog {
		self.presets = names;
		self.manage = Some(manage);
		self
	}

	/// The dialog also shows the colour override (`state`, with the desktop's `scheme`) and tells `reset` when Reset renamed
	/// its file.
	#[must_use]
	pub fn with_override(
		mut self,
		state: OverrideState,
		scheme: Option<lintel_tokens::Scheme>,
		reset: ResetSink,
	) -> PreferencesDialog {
		self.over = state;
		self.scheme = scheme;
		self.reset_sink = Some(reset);
		self
	}

	/// The override state the dialog shows.
	pub fn override_state(&self) -> &OverrideState {
		&self.over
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

	/// The control that has the focus when the window opens: none. The shell reaches a control by pressing Tab until it has
	/// the name, and a scroll view keeps each focused child in view, so walking past every control to Done left the body
	/// scrolled to its end. The first Tab then lands on the first control (PLT-421).
	pub fn first_focus_label() -> Option<String> {
		None
	}

	fn content(&self) -> Element<Msg> {
		let theme = RadioGroup::new(
			ui(keys::PLATEN_PREFS_THEME_LABEL),
			ThemeChoice::ALL.map(|choice| RadioOption::new(theme_label(choice))),
		)
		.selected(Some(self.prefs.theme.index()))
		.on_select(Msg::Theme);
		let folder = FilePicker::new(ui(keys::PLATEN_PREFS_FOLDER_LABEL), self.folder.clone())
			.placeholder(UiText::data_ltr(self.prefs.folder_or_default()))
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
		let showing = theme::resolved(self.prefs.theme, self.scheme);
		// Sections are 24 px apart and each heading sits 8 px above its content (P32).
		let appearance = vec![
			heading(keys::PLATEN_PREFS_SECTION_APPEARANCE),
			Element::from(theme),
			hint(keys::PLATEN_PREFS_THEME_HINT),
			line(
				t(keys::PLATEN_PREFS_THEME_ACTIVE)
					.arg("theme", theme_name(ThemeChoice::of(showing)))
					.ui(),
				LabelTone::Secondary,
			),
		];
		let saving = vec![
			heading(keys::PLATEN_PREFS_SECTION_SAVING),
			caption(keys::PLATEN_PREFS_FOLDER_LABEL),
			Element::from(folder).width(Dim::Percent(100.0)),
			caption(keys::PLATEN_PREFS_FORMAT_LABEL),
			format,
			hint(keys::PLATEN_PREFS_FORMAT_HINT),
		];
		let scanning = vec![
			heading(keys::PLATEN_PREFS_SECTION_SCANNING),
			caption(keys::PLATEN_PREFS_UNITS_LABEL),
			units,
			hint(keys::PLATEN_PREFS_UNITS_HINT),
		];
		let section = |items: Vec<Element<Msg>>| {
			column(items)
				.gap(Space::S2)
				.align(Align::Stretch)
				.width(Dim::Percent(100.0))
		};
		let width = super::body_width(SIZE, self.scale);
		let list = column([
			section(appearance),
			section(self.override_block(showing)),
			section(saving),
			section(scanning),
			section(self.presets_block()),
		])
		.gap(Space::S6)
		.align(Align::Stretch)
		// The dialog's body takes its width from its content, so the content is given the window's width less the padding.
		.width(Dim::Px(width - 24.0));
		// The body scrolls: the window is the height of a small screen, and larger text needs more room still (PLT-343).
		scroll_view(ui(keys::PLATEN_PREFS_LIST), list)
			.width(Dim::Px(width))
			.height(Dim::Px((super::scaled(SIZE, self.scale).1 - CHROME) as f32))
	}
}

impl PreferencesDialog {
	/// The Presets group: the saved names (the first few) and the button that manages them.
	fn presets_block(&self) -> Vec<Element<Msg>> {
		const SHOWN: usize = 4;
		let mut out = vec![heading(keys::PLATEN_PREFS_SECTION_PRESETS)];
		if self.presets.is_empty() {
			out.push(hint(keys::PLATEN_PREFS_PRESETS_EMPTY));
		} else {
			let mut lines: Vec<Element<Msg>> = self
				.presets
				.iter()
				.take(SHOWN)
				.map(|name| line(UiText::data(name.clone()), LabelTone::Secondary))
				.collect();
			if self.presets.len() > SHOWN {
				lines.push(line(
					t(keys::PLATEN_PREFS_PRESETS_MORE)
						.arg("count", self.presets.len() - SHOWN)
						.ui(),
					LabelTone::Muted,
				));
			}
			out.push(
				column(lines)
					.gap(Space::S1)
					.align(Align::Stretch)
					.width(Dim::Percent(100.0))
					.region(
						lintel_core::region::Region::new(
							"presets",
							ui(keys::PLATEN_PREFS_PRESETS_LIST),
						)
						.landmark(lintel_core::region::Landmark::Region),
					),
			);
		}
		if self.manage.is_some() {
			out.push(natural(
				Button::new(ui(keys::PLATEN_PREFS_PRESETS_MANAGE)).on_press(Msg::ManagePresets),
			));
		}
		out
	}

	/// The colour override's heading, its status line and the Reset button.
	fn override_block(&self, showing: lintel_tokens::ThemeId) -> Vec<Element<Msg>> {
		let mut out = vec![heading(keys::PLATEN_PREFS_OVERRIDE_HEADING)];
		let (text, tone) = match self.over.report(showing) {
			Report::NoFile => (ui(keys::PLATEN_PREFS_OVERRIDE_NONE), LabelTone::Muted),
			Report::Applied(count) => (
				t(keys::PLATEN_PREFS_OVERRIDE_APPLIED)
					.arg("count", count)
					.arg("file", theme::OVERRIDE_FILE)
					.ui(),
				LabelTone::Secondary,
			),
			Report::NotApplied(error) => (
				t(keys::PLATEN_PREFS_OVERRIDE_REJECTED)
					.arg("file", theme::OVERRIDE_FILE)
					.arg("error", error)
					.ui(),
				LabelTone::Secondary,
			),
			Report::Off(Reset::Renamed(path)) => (
				t(keys::PLATEN_PREFS_OVERRIDE_OFF)
					.arg("file", theme::OVERRIDE_OFF)
					.arg("folder", folder_of(&path))
					.ui(),
				LabelTone::Secondary,
			),
			Report::Off(Reset::Failed(error)) => (
				t(keys::PLATEN_PREFS_OVERRIDE_OFF_FAILED)
					.arg("file", theme::OVERRIDE_FILE)
					.arg("error", error)
					.ui(),
				LabelTone::Secondary,
			),
		};
		out.push(line(text, tone));
		if self.over.resettable() {
			out.push(natural(
				Button::new(ui(keys::PLATEN_PREFS_OVERRIDE_RESET)).on_press(Msg::ResetOverride),
			));
			out.push(hint(keys::PLATEN_PREFS_OVERRIDE_RESET_HINT));
		}
		out
	}
}

/// A button at its own width, at the start of its line, not stretched across the column (P32).
fn natural(button: Button<Msg>) -> Element<Msg> {
	row([Element::from(button).shrink(0.0)])
}

fn folder_of(path: &std::path::Path) -> String {
	path.parent()
		.map(|parent| parent.display().to_string())
		.unwrap_or_default()
}

fn line(text: UiText, tone: LabelTone) -> Element<Msg> {
	Element::from(Label::new(text).style("ui-sm").tone(tone)).width(Dim::Percent(100.0))
}

/// The theme's name alone, for "Active theme".
pub fn theme_name(choice: ThemeChoice) -> String {
	t(match choice {
		ThemeChoice::System => keys::PLATEN_APP_MENU_THEME_SYSTEM,
		ThemeChoice::Light => keys::PLATEN_APP_MENU_THEME_LIGHT,
		ThemeChoice::Charcoal => keys::PLATEN_APP_MENU_THEME_CHARCOAL,
		ThemeChoice::Dark => keys::PLATEN_APP_MENU_THEME_DARK,
		ThemeChoice::Afterglow => keys::PLATEN_APP_MENU_THEME_AFTERGLOW,
		ThemeChoice::Classic => keys::PLATEN_APP_MENU_THEME_CLASSIC,
	})
	.resolve()
}

/// The theme's label with its short hint ("Dark (indigo)"), shared with the View menu. "Follow the system" has no hint.
pub fn theme_label(choice: ThemeChoice) -> UiText {
	let hint = match choice {
		ThemeChoice::System => return ui(keys::PLATEN_APP_MENU_THEME_SYSTEM),
		ThemeChoice::Light => keys::PLATEN_APP_MENU_THEME_LIGHT_HINT,
		ThemeChoice::Charcoal => keys::PLATEN_APP_MENU_THEME_CHARCOAL_HINT,
		ThemeChoice::Dark => keys::PLATEN_APP_MENU_THEME_DARK_HINT,
		ThemeChoice::Afterglow => keys::PLATEN_APP_MENU_THEME_AFTERGLOW_HINT,
		ThemeChoice::Classic => keys::PLATEN_APP_MENU_THEME_CLASSIC_HINT,
	};
	t(keys::PLATEN_APP_MENU_THEME_WITH_HINT)
		.arg("name", theme_name(choice))
		.arg("hint", t(hint))
		.ui()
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
			Msg::ManagePresets => {
				if let Some(manage) = &self.manage {
					manage();
				}
			}
			Msg::Theme(index) => {
				self.prefs.theme = ThemeChoice::from_index(index);
				self.changed();
				// This window is a runtime of its own: it takes the theme as the main window does.
				let mut commands = Vec::new();
				// The override is laid over the new theme: this window is a runtime of its own and holds its copy.
				if let Some(over) = self.over.active.clone() {
					commands.push(Task::command(Command::set_theme_override(over)));
				}
				commands.push(Task::command(Command::set_theme(theme::request(
					self.prefs.theme,
				))));
				return Task::batch(commands);
			}
			Msg::ResetOverride => {
				if let Some(outcome) = self.over.reset() {
					if let Some(sink) = &self.reset_sink {
						sink(outcome);
					}
					return Task::command(Command::clear_theme_override());
				}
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

	fn appearance_changed(&mut self, appearance: &Appearance) -> Task<Msg> {
		self.scale = super::text_scale_of(appearance);
		Task::none()
	}
}

/// A path with `~` written out, for the chooser's starting folder.
fn expand(path: &str) -> String {
	match (path.strip_prefix('~'), std::env::var("HOME")) {
		(Some(rest), Ok(home)) => format!("{home}{rest}"),
		_ => path.to_string(),
	}
}
