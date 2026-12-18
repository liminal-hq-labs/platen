// The Choose Scanner dialog.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The Choose Scanner dialog (`docs/ui.md`, "The scanner chooser"; PLT-171). Like Preferences it is a window of its own with
//! its own runtime, so it holds no part of the main model: it reads a [`Shared`] snapshot of the scanners that the main
//! window keeps up to date, and tells the main window what was chosen or that Refresh was pressed through two sinks. After
//! Refresh it waits (in a background task) for the snapshot's generation to change and redraws with the new list.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use lintel_core::app::App;
use lintel_core::element::Element;
use lintel_core::layout::{Align, Dim, Space, column, row};
use lintel_core::reference::{Label, LabelTone};
use lintel_core::task::{Command, Task};
use lintel_core::window_controls::WindowAction;
use lintel_i18n::UiText;
use lintel_widgets::button::{Button, ButtonVariant};
use lintel_widgets::dialog::{CANCEL, Dialog, DialogAnswer, DialogButton, DialogSpec, OK};
use lintel_widgets::list::{List, ListItem, SelectMode, Selection};
use lintel_widgets::progress::ProgressBar;
use lintel_widgets::window_buttons::ControlsStyle;
use platen_backend::DeviceInfo;

use crate::backend::display_name;
use crate::i18n::{keys, t, ui};

/// The window's logical size.
pub const SIZE: (f64, f64) = (560.0, 420.0);

/// How long the dialog waits for a search to finish before it stops showing the bar.
const SEARCH_LIMIT: Duration = Duration::from_secs(20);

/// One scanner in the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
	/// The id to open it with.
	pub id: String,
	/// The name as the dropdown shows it.
	pub name: String,
	/// How it is connected and where.
	pub detail: String,
	/// Whether it is the scanner in use.
	pub current: bool,
}

/// What the main window knows about the scanners, for the dialog to read.
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
	/// Counts each change, so a waiting dialog knows to redraw.
	pub generation: u64,
	/// A search is running.
	pub searching: bool,
	/// The scanners found, in the dropdown's order.
	pub rows: Vec<Row>,
}

impl Snapshot {
	/// Replaces the list with `devices`; `open` is the index of the one in use.
	pub fn set(&mut self, devices: &[DeviceInfo], open: Option<usize>) {
		self.rows = devices
			.iter()
			.enumerate()
			.map(|(index, info)| Row {
				id: info.id.0.clone(),
				name: display_name(info),
				detail: t(keys::PLATEN_DIALOG_CHOOSER_DETAIL)
					.arg("connection", &info.connection)
					.arg("id", &info.id.0)
					.resolve(),
				current: open == Some(index),
			})
			.collect();
		self.searching = false;
		self.generation += 1;
	}

	/// A search began.
	pub fn begin_search(&mut self) {
		self.searching = true;
		self.generation += 1;
	}
}

/// The snapshot shared between the windows.
pub type Shared = Arc<Mutex<Snapshot>>;

/// A scanner was chosen: its id, as the main window opens it.
pub type ChooseSink = Arc<dyn Fn(String) + Send + Sync>;

/// Refresh was pressed: the main window searches again.
pub type RefreshSink = Arc<dyn Fn() + Send + Sync>;

/// A message to the dialog.
#[derive(Clone, Debug)]
pub enum Msg {
	/// The selection changed.
	Select(Selection),
	/// A row was double-clicked or Enter was pressed on it.
	Activate(u64),
	/// Refresh was pressed.
	Refresh,
	/// The snapshot changed: redraw.
	Changed,
	/// A button or the window's Close.
	Answer(DialogAnswer),
}

/// The dialog's app.
pub struct ChooserDialog {
	shared: Shared,
	selection: Selection,
	style: ControlsStyle,
	choose: ChooseSink,
	refresh: RefreshSink,
}

impl ChooserDialog {
	/// A dialog over `shared`, with the scanner in use selected.
	pub fn new(
		shared: Shared,
		style: ControlsStyle,
		choose: ChooseSink,
		refresh: RefreshSink,
	) -> ChooserDialog {
		let selection = Self::current(&shared);
		ChooserDialog {
			shared,
			selection,
			style,
			choose,
			refresh,
		}
	}

	fn snapshot(shared: &Shared) -> Snapshot {
		shared
			.lock()
			.unwrap_or_else(PoisonError::into_inner)
			.clone()
	}

	/// The selection that holds the row of the scanner in use, or none.
	fn current(shared: &Shared) -> Selection {
		Self::snapshot(shared)
			.rows
			.iter()
			.position(|row| row.current)
			.map_or_else(Selection::new, |index| Selection::single(index as u64))
	}

	/// The dialog's frame: title and its two buttons. Enter chooses.
	pub fn spec() -> DialogSpec {
		DialogSpec::custom(ui(keys::PLATEN_DIALOG_CHOOSER_TITLE))
			.button(DialogButton::new(
				CANCEL,
				ui(keys::PLATEN_DIALOG_CHOOSER_CANCEL),
			))
			.button(
				DialogButton::new(OK, ui(keys::PLATEN_DIALOG_CHOOSER_USE))
					.variant(ButtonVariant::Primary),
			)
			.default_button(OK)
			.size(SIZE)
	}

	/// The default button's name, which has the focus when the window opens.
	pub fn default_label() -> Option<String> {
		ChooserDialog::spec().default_label()
	}

	/// Sends the chosen scanner to the main window and closes.
	fn choose_row(&self, index: u64) -> Task<Msg> {
		let snapshot = Self::snapshot(&self.shared);
		if let Some(row) = snapshot.rows.get(index as usize) {
			(self.choose)(row.id.clone());
		}
		Task::command(Command::Window(WindowAction::Close))
	}

	fn content(&self) -> Element<Msg> {
		let snapshot = Self::snapshot(&self.shared);
		let items = snapshot.rows.iter().enumerate().map(|(index, row)| {
			let detail = if row.current {
				format!(
					"{} · {}",
					row.detail,
					t(keys::PLATEN_DIALOG_CHOOSER_CURRENT).resolve()
				)
			} else {
				row.detail.clone()
			};
			ListItem::new(index as u64, UiText::data(row.name.clone())).detail(UiText::data(detail))
		});
		let list = List::new(
			ui(keys::PLATEN_DIALOG_CHOOSER_LIST),
			SelectMode::Single,
			items,
		)
		.selection(&self.selection)
		.empty_text(ui(if snapshot.searching {
			keys::PLATEN_DIALOG_CHOOSER_SEARCHING
		} else {
			keys::PLATEN_DIALOG_CHOOSER_NONE
		}))
		.visible_rows(6)
		.on_change(Msg::Select)
		.on_activate(Msg::Activate);
		let refresh = Button::new(ui(keys::PLATEN_DIALOG_CHOOSER_REFRESH)).on_press(Msg::Refresh);
		let status: Element<Msg> = if snapshot.searching {
			column([
				Element::from(
					ProgressBar::indeterminate(ui(keys::PLATEN_DIALOG_CHOOSER_SEARCHING))
						.clocked()
						.show_label(false),
				)
				.width(Dim::Percent(100.0)),
				Element::from(
					Label::new(ui(keys::PLATEN_DIALOG_CHOOSER_SEARCHING))
						.style("ui-sm")
						.tone(LabelTone::Secondary),
				),
			])
			.gap(Space::S1)
			.align(Align::Stretch)
		} else {
			column([])
		};
		column([
			Element::from(list).width(Dim::Percent(100.0)),
			row([Element::from(refresh).shrink(0.0), status.grow(1.0)])
				.gap(Space::S3)
				.align(Align::Center),
		])
		.gap(Space::S3)
		.align(Align::Stretch)
		.width(Dim::Px((SIZE.0 - 40.0) as f32))
	}
}

impl App for ChooserDialog {
	type Msg = Msg;

	fn update(&mut self, message: Msg) -> Task<Msg> {
		match message {
			Msg::Select(selection) => {
				self.selection = selection;
				Task::none()
			}
			Msg::Activate(index) => self.choose_row(index),
			Msg::Refresh => {
				let seen = {
					let mut snapshot = self.shared.lock().unwrap_or_else(PoisonError::into_inner);
					snapshot.begin_search();
					snapshot.generation
				};
				(self.refresh)();
				let shared = Arc::clone(&self.shared);
				// Wait for the main window to say what it found (the generation moves), then redraw.
				Task::spawn(move |proxy| {
					let started = Instant::now();
					while started.elapsed() < SEARCH_LIMIT {
						std::thread::sleep(Duration::from_millis(100));
						let generation = shared
							.lock()
							.unwrap_or_else(PoisonError::into_inner)
							.generation;
						if generation != seen {
							break;
						}
					}
					proxy.send(Msg::Changed);
				})
			}
			Msg::Changed => {
				// The list may have changed under the selection: keep the choice only if it is still a row.
				let rows = Self::snapshot(&self.shared).rows.len() as u64;
				self.selection.retain(|id| id < rows);
				if self.selection.is_empty() {
					self.selection = Self::current(&self.shared);
				}
				Task::none()
			}
			Msg::Answer(DialogAnswer::Button(OK)) => match self.selection.iter().next() {
				Some(index) => self.choose_row(index),
				None => Task::none(),
			},
			Msg::Answer(_) => Task::command(Command::Window(WindowAction::Close)),
		}
	}

	fn view(&self) -> Element<Msg> {
		Dialog::new(ChooserDialog::spec(), Msg::Answer)
			.controls_style(self.style)
			.content(self.content())
			.into()
	}

	fn title(&self) -> UiText {
		ui(keys::PLATEN_DIALOG_CHOOSER_TITLE)
	}
}
