// The Keyboard shortcuts window: every shortcut, grouped, from the one table the window dispatches from.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Help ▸ Keyboard shortcuts, F1 or Ctrl+/ (`docs/ui.md`, "Keyboard"; PLT-340, PLT-341). A window of its own with one Close
//! button, as Preferences has. The list is a scroll view of groups (Scan, Selection, View, Adjustments, Presets, Window and
//! app), each row the action and its keys, built from [`crate::shortcuts::rows`] so it cannot disagree with what the
//! window does. A long list in a window of a fixed size is why it scrolls: at 200% text it is the list that grows.

use lintel_core::app::App;
use lintel_core::appearance::Appearance;
use lintel_core::element::Element;
use lintel_core::layout::{Align, Dim, Padding, Space, column, row};
use lintel_core::reference::{Label, LabelTone};
use lintel_core::task::{Command, Task};
use lintel_core::window_controls::WindowAction;
use lintel_i18n::UiText;
use lintel_widgets::button::ButtonVariant;
use lintel_widgets::dialog::{Dialog, DialogAnswer, DialogButton, DialogSpec, OK};
use lintel_widgets::scroll::scroll_view;
use lintel_widgets::window_buttons::ControlsStyle;

use crate::app::Platen;
use crate::i18n::{keys, ui};
use crate::msg::Msg as AppMsg;
use crate::shortcuts::{Group, rows};

/// The window's logical size.
pub const SIZE: (f64, f64) = (640.0, 680.0);

/// The room the title bar, the button row and the padding take from the window; the list gets the rest.
const CHROME: f64 = 150.0;

/// A message to the window.
#[derive(Clone, Debug)]
pub enum Msg {
	/// The Close button or the window's Close.
	Answer(DialogAnswer),
}

/// The window's app.
pub struct ShortcutsDialog {
	style: ControlsStyle,
	/// The system's text scale, which sizes the content to the window.
	scale: f32,
}

impl ShortcutsDialog {
	/// The window as it opens.
	pub fn new(style: ControlsStyle) -> ShortcutsDialog {
		ShortcutsDialog { style, scale: 1.0 }
	}

	/// The window's frame: title and the Close button.
	pub fn spec() -> DialogSpec {
		DialogSpec::custom(ui(keys::PLATEN_SHORTCUTS_TITLE))
			.button(
				DialogButton::new(OK, ui(keys::PLATEN_SHORTCUTS_CLOSE))
					.variant(ButtonVariant::Primary),
			)
			.default_button(OK)
			.size(SIZE)
	}

	/// The default button's name, which has the focus when the window opens.
	pub fn default_label() -> Option<String> {
		ShortcutsDialog::spec().default_label()
	}

	fn content(&self) -> Element<Msg> {
		let mut body: Vec<Element<Msg>> = Vec::new();
		for group in Group::ALL {
			body.push(
				Element::from(
					Label::new(ui(group.title()))
						.style("app-subheading")
						.tone(LabelTone::Bright)
						.wrap(true),
				)
				.width(Dim::Percent(100.0)),
			);
			for entry in rows().into_iter().filter(|entry| entry.group == group) {
				let action = Element::from(
					Label::new(ui(entry.label))
						.style("ui-sm")
						.tone(LabelTone::Secondary)
						.wrap(true),
				)
				.grow(1.0)
				.shrink(1.0)
				.min_width(Dim::Px(0.0));
				let keys = Element::from(
					Label::new(UiText::data(isolate_ltr(&entry.keys_text())))
						.style("code-inline")
						.tone(LabelTone::Bright)
						.wrap(true),
				)
				.width(Dim::Px(200.0))
				.shrink(0.0);
				body.push(
					row([action, keys])
						.gap(Space::S3)
						.align(Align::Start)
						.width(Dim::Percent(100.0)),
				);
			}
		}
		// The scroll view keeps 16 px along its end edge for its bar, and the column has its own padding.
		let list = column(body)
			.gap(Space::S2)
			.align(Align::Stretch)
			.padding(Padding::all(Space::S1))
			.width(Dim::Px(super::body_width(SIZE, self.scale) - 24.0));
		scroll_view(ui(keys::PLATEN_SHORTCUTS_LIST), list)
			.width(Dim::Px(super::body_width(SIZE, self.scale)))
			.height(Dim::Px((super::scaled(SIZE, self.scale).1 - CHROME) as f32))
	}
}

/// Keys are Latin text and punctuation, so in a right-to-left locale the paragraph's direction would reorder them
/// ("+CtrlP"), and the toolkit's own key names arrive wrapped in right-to-left embeddings (U+202B ... U+202C) that
/// reverse "Ctrl+" on its own. The embeddings are removed and the run starts with a left-to-right isolate (U+2066), which
/// Platen's text shaper reads as "shape this paragraph left to right" (`text.rs`; G-PLT-S8 in `docs/lintel-gaps.md`).
fn isolate_ltr(text: &str) -> String {
	let bare: String = text
		.chars()
		.filter(|c| !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
		.collect();
	format!("{}{bare}\u{2069}", crate::text::LTR_ISOLATE)
}

impl App for ShortcutsDialog {
	type Msg = Msg;

	fn update(&mut self, message: Msg) -> Task<Msg> {
		let Msg::Answer(_) = message;
		Task::command(Command::Window(WindowAction::Close))
	}

	fn view(&self) -> Element<Msg> {
		Dialog::new(ShortcutsDialog::spec(), Msg::Answer)
			.controls_style(self.style)
			.content(self.content())
			.into()
	}

	fn title(&self) -> UiText {
		ui(keys::PLATEN_SHORTCUTS_TITLE)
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
		ShortcutsDialog::default_label(),
		|| ShortcutsDialog::new(crate::view::STYLE),
	)
}
