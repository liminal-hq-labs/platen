// The About window: the name, the version, the licence and where the source is.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! About Platen (`docs/ui.md`, "Window anatomy"; PLT-342). The app's icon (the bytes the title bar already loads), its name,
//! the version from `Cargo.toml`, the licence, the repository as plain text (nothing opens a browser from here) and "Built
//! on Lintel". A window of its own with one Close button.

use lintel_core::app::App;
use lintel_core::appearance::Appearance;
use lintel_core::element::Element;
use lintel_core::layout::{Align, Dim, Space, column};
use lintel_core::reference::{Label, LabelTone};
use lintel_core::task::{Command, Task};
use lintel_core::widget::TextAlign;
use lintel_core::window_controls::WindowAction;
use lintel_i18n::UiText;
use lintel_widgets::button::ButtonVariant;
use lintel_widgets::dialog::{Dialog, DialogAnswer, DialogButton, DialogSpec, OK};
use lintel_widgets::picture::Picture;
use lintel_widgets::window_buttons::ControlsStyle;

use crate::app::Platen;
use crate::i18n::{keys, t, ui};
use crate::msg::Msg as AppMsg;

/// The window's logical size.
pub const SIZE: (f64, f64) = (460.0, 440.0);

/// Where the source is, written out for the person to copy.
pub const REPOSITORY: &str = "github.com/liminal-hq-labs/platen";

/// The version, from `Cargo.toml`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// A message to the window.
#[derive(Clone, Debug)]
pub enum Msg {
	/// The Close button or the window's Close.
	Answer(DialogAnswer),
}

/// The window's app.
pub struct AboutDialog {
	style: ControlsStyle,
	/// The system's text scale, which sizes the content to the window.
	scale: f32,
}

impl AboutDialog {
	/// The window as it opens.
	pub fn new(style: ControlsStyle) -> AboutDialog {
		AboutDialog { style, scale: 1.0 }
	}

	/// The window's frame: title and the Close button.
	pub fn spec() -> DialogSpec {
		DialogSpec::custom(ui(keys::PLATEN_ABOUT_TITLE))
			.button(
				DialogButton::new(OK, ui(keys::PLATEN_SHORTCUTS_CLOSE))
					.variant(ButtonVariant::Primary),
			)
			.default_button(OK)
			.size(SIZE)
	}

	/// The default button's name, which has the focus when the window opens.
	pub fn default_label() -> Option<String> {
		AboutDialog::spec().default_label()
	}

	fn line(text: UiText, style: &'static str, tone: LabelTone) -> Element<Msg> {
		Element::from(
			Label::new(text)
				.style(style)
				.tone(tone)
				.wrap(true)
				.align(TextAlign::Center),
		)
		.width(Dim::Percent(100.0))
	}

	fn content(&self) -> Element<Msg> {
		let mut body: Vec<Element<Msg>> = Vec::new();
		if let Some(icon) = crate::view::icon::title_icon() {
			body.push(
				Element::from(Picture::new(icon).label(ui(keys::PLATEN_ABOUT_ICON)))
					.width(Dim::Px(96.0))
					.height(Dim::Px(96.0))
					.shrink(0.0),
			);
		}
		body.extend([
			AboutDialog::line(ui(keys::PLATEN_APP_TITLE), "app-title", LabelTone::Bright),
			AboutDialog::line(
				t(keys::PLATEN_ABOUT_VERSION).arg("version", VERSION).ui(),
				"ui-base",
				LabelTone::Secondary,
			),
			AboutDialog::line(
				ui(keys::PLATEN_ABOUT_TAGLINE),
				"ui-base",
				LabelTone::Secondary,
			),
			AboutDialog::line(
				ui(keys::PLATEN_ABOUT_LICENCE),
				"ui-sm",
				LabelTone::Secondary,
			),
			AboutDialog::line(
				t(keys::PLATEN_ABOUT_REPOSITORY).arg("url", REPOSITORY).ui(),
				"code-inline",
				LabelTone::Secondary,
			),
			AboutDialog::line(ui(keys::PLATEN_ABOUT_BUILT_ON), "ui-sm", LabelTone::Muted),
		]);
		column(body)
			.gap(Space::S3)
			.align(Align::Center)
			.width(Dim::Px(super::body_width(SIZE, self.scale)))
	}
}

impl App for AboutDialog {
	type Msg = Msg;

	fn update(&mut self, message: Msg) -> Task<Msg> {
		let Msg::Answer(_) = message;
		Task::command(Command::Window(WindowAction::Close))
	}

	fn view(&self) -> Element<Msg> {
		Dialog::new(AboutDialog::spec(), Msg::Answer)
			.controls_style(self.style)
			.content(self.content())
			.into()
	}

	fn title(&self) -> UiText {
		ui(keys::PLATEN_ABOUT_TITLE)
	}

	fn appearance_changed(&mut self, appearance: &Appearance) -> Task<Msg> {
		self.scale = super::text_scale_of(appearance);
		Task::none()
	}
}

/// Opens the window over the main one, when the app has a shell to open it with.
pub fn open(app: &Platen) -> Task<AppMsg> {
	super::open_plain(
		app,
		super::scaled(SIZE, app.text_scale()),
		AboutDialog::default_label(),
		|| AboutDialog::new(crate::view::STYLE),
	)
}
