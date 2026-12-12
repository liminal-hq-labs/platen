// The messages the window sends itself, and the small enums they carry.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The app's messages (`app.rs` registers them; each package adds its own variants). The small enums here name the
//! choices the static shell can already make.

use lintel_widgets::menu_model::MenuEvent;

use crate::theme::ThemeChoice;

/// How many controls the settings column shows (PLT-31): Advanced shows all of them, Basic the filtered view.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Detail {
	/// The controls most scans need.
	Basic,
	/// Every control.
	Advanced,
}

/// What is being scanned. It only supplies defaults.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Kind {
	/// A photograph.
	Photo,
	/// A page of text.
	Document,
}

/// What the preview pane shows.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum View {
	/// The whole scan area with its selections.
	Glass,
	/// One tile per selection.
	Items,
}

/// The two tabs of the stacked layout.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Pane {
	/// The settings column.
	Settings,
	/// The preview.
	Preview,
}

/// The collapsible sections of the settings column.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Section {
	/// Kind, source, colour, depth, resolution.
	Scan,
	/// Size, orientation, position, rotation, straighten.
	Area,
	/// The software adjustments (from P6).
	Adjustments,
	/// The device's own options (Advanced only).
	Device,
	/// Format, naming, destination.
	Output,
}

impl Section {
	/// Every section, in the column's order.
	pub const ALL: [Section; 5] = [
		Section::Scan,
		Section::Area,
		Section::Adjustments,
		Section::Device,
		Section::Output,
	];
}

/// The dropdowns of the window, each with a place in the model.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Pick {
	/// The scanner.
	Scanner,
	/// The preset.
	Preset,
	/// The source of the original.
	Source,
	/// The bit depth.
	Depth,
	/// The resolution.
	Resolution,
	/// The size of the area.
	Size,
	/// Millimetres, inches or pixels.
	Units,
	/// The file format.
	Format,
	/// The format's compression.
	Compression,
	/// The counter's digits.
	Digits,
	/// The recent folders.
	Recent,
	/// The detection sensitivity.
	Sensitivity,
	/// The zoom level.
	Zoom,
}

impl Pick {
	/// How many dropdowns there are.
	pub const COUNT: usize = 13;
}

/// A message to the app.
#[derive(Clone, Debug)]
pub enum Msg {
	/// Nothing: a menu item or a control that has nothing behind it yet.
	Noop,
	/// A menu opened, closed or moved.
	Menu(MenuEvent),
	/// Basic or Advanced.
	Detail(Detail),
	/// Switches between Basic and Advanced (Ctrl+Shift+A).
	ToggleDetail,
	/// Photo or Document.
	Kind(Kind),
	/// A colour mode, by position.
	Colour(usize),
	/// Scan both sides.
	Duplex(bool),
	/// An orientation, by position.
	Orientation(usize),
	/// A rotation, by position.
	Rotate(usize),
	/// Straighten.
	Straighten(bool),
	/// Lock proportions.
	Lock(bool),
	/// Embed the colour profile.
	Embed(bool),
	/// Open the folder after scanning.
	OpenAfter(bool),
	/// Glass or Items.
	View(View),
	/// Switches between Glass and Items (Ctrl+G).
	ToggleView,
	/// A tab of the stacked layout.
	Pane(Pane),
	/// A section's heading was pressed.
	Section(Section),
	/// A dropdown's list opened or closed.
	Open(Pick, bool),
	/// A dropdown's option was chosen.
	Pick(Pick, usize),
	/// The file name template was edited.
	Template(String),
	/// The folder field was edited.
	Folder(String),
	/// A theme was chosen.
	Theme(ThemeChoice),
	/// Preview was chosen.
	Preview,
	/// Scan was chosen.
	Scan,
	/// Quit.
	Quit,
}
