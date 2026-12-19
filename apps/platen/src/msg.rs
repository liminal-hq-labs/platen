// The messages the window sends itself, and the small enums they carry.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The app's messages (`app.rs` registers them; each package adds its own variants). The small enums here name the
//! choices the static shell can already make.

use lintel_widgets::menu_model::MenuEvent;
use platen_backend::BackendEvent;
use platen_core::{OptionId, OptionValue};

use crate::backend::Handoff;
use crate::preview::CanvasMsg;
use crate::settings::AreaField;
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
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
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
	/// Format, naming, destination.
	Output,
	/// The device's own options (Advanced only, last: the list is long and device-made, PLT-66).
	Device,
}

impl Section {
	/// Every section, in the column's order.
	pub const ALL: [Section; 5] = [
		Section::Scan,
		Section::Area,
		Section::Adjustments,
		Section::Output,
		Section::Device,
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
	/// The colour mode, when there are too many for a segmented switch.
	Mode,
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
	/// What the Adjustments section edits: the default or one selection (the scope row).
	Scope,
	/// Sharpen.
	Sharpen,
	/// Reduce print pattern.
	PrintPattern,
	/// Remove dust.
	Dust,
	/// Fix backlighting.
	Backlight,
	/// Remove background.
	Background,
	/// Enhance text.
	Text,
	/// The scope row's "More" list of commands.
	More,
}

impl Pick {
	/// How many dropdowns there are.
	pub const COUNT: usize = 22;

	/// The adjustment a dropdown of the Adjustments section sets.
	pub fn adjust_field(self) -> Option<crate::render::AdjustField> {
		use crate::render::AdjustField;
		match self {
			Pick::Sharpen => Some(AdjustField::Sharpen),
			Pick::PrintPattern => Some(AdjustField::PrintPattern),
			Pick::Dust => Some(AdjustField::Dust),
			Pick::Backlight => Some(AdjustField::Backlight),
			Pick::Background => Some(AdjustField::Background),
			Pick::Text => Some(AdjustField::Text),
			_ => None,
		}
	}
}

/// A number typed into a field: the field it belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NumberField {
	/// One of the four Area numbers.
	Area(AreaField),
	/// The typed resolution.
	Resolution,
	/// JPEG quality.
	Quality,
	/// The next file number.
	Counter,
	/// A scanner option that takes a number.
	Option(OptionId),
}

impl NumberField {
	/// The key its draft text is kept under.
	pub fn key(&self) -> String {
		match self {
			NumberField::Area(field) => field.key().to_string(),
			NumberField::Resolution => "scan.resolution".to_string(),
			NumberField::Quality => "output.quality".to_string(),
			NumberField::Counter => "output.counter".to_string(),
			NumberField::Option(id) => format!("device.{id}"),
		}
	}
}

/// A message to the app.
#[derive(Clone, Debug)]
pub enum Msg {
	/// Nothing: a menu item or a control that has nothing behind it yet.
	Noop,
	/// A second has passed while a scanner is being opened (the status gains the time waited after 5 s).
	OpeningTick,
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
	/// Feeder: skip blank pages.
	SkipBlank(bool),
	/// Feeder: one file for every page (true) or one file a page.
	OneFile(bool),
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
	/// Opens a section (and leaves it open when it already is): Ctrl+J for Adjustments.
	OpenSection(Section),
	/// The Corrections fold of the Adjustments section was toggled.
	Corrections,
	/// A dropdown's list opened or closed.
	Open(Pick, bool),
	/// The tool strip's "⋯" overflow list opened or closed (PLT-420).
	StripMore(bool),
	/// A dropdown's option was chosen.
	Pick(Pick, usize),
	/// The file name template was edited.
	Template(String),
	/// The folder field was edited.
	Folder(String),
	/// A theme was chosen.
	Theme(ThemeChoice),
	/// Preferences… was chosen: the dialog opens.
	Preferences,
	/// Keyboard shortcuts was chosen (F1 or Ctrl+/): the window that lists them opens.
	Shortcuts,
	/// About Platen was chosen: the About window opens.
	About,
	/// The Preferences dialog changed something: the preferences as they are now.
	Prefs(crate::settings::prefs::Preferences),
	/// Reset was pressed in Preferences: the override file was renamed (or could not be) and the override is off.
	OverrideReset(crate::theme::Reset),
	/// Something about presets: apply, save, manage (WP-PLT-20).
	Preset(crate::presets::PresetMsg),
	/// Preview was chosen.
	Preview,
	/// Scan was chosen.
	Scan,
	/// Quit. During a scan this asks first (PLT-436).
	Quit,
	/// The answer to "Stop scanning and quit?".
	QuitAnswer(bool),
	/// The job did not stop within the grace: quit anyway.
	QuitNow,
	/// The scan job's worker said something.
	Job(crate::job::pipeline::JobMsg),
	/// The answer to "This scan will be very large": go on, or not.
	ConfirmScan(bool),
	/// "Create it" under Save to: make the missing folder and scan.
	CreateFolder,
	/// Open a file or a folder with the desktop.
	OpenPath(std::path::PathBuf),
	/// Close the results strip.
	DismissResults,
	/// The page strip of a feeder scan: a tick, a turn, a removal, a drag, Save or Discard.
	Pages(crate::job::feeder::PagesMsg),
	/// The answer to "A page is stuck in the feeder", from the dialog or a driven scenario.
	Jam(crate::job::feeder::JamAnswer),
	/// The backend thread started; the model takes it.
	BackendStarted(Handoff),
	/// The backend thread said something.
	Backend(BackendEvent),
	/// Search for scanners again.
	Refresh,
	/// A number field was typed in.
	Number(NumberField, String),
	/// A number field lost the keyboard focus: what was typed is kept, tidied.
	Blur(NumberField),
	/// The folder field lost the keyboard focus.
	FolderDone,
	/// A scanner option was set.
	Option(OptionId, OptionValue),
	/// A scanner option's Auto box was ticked or cleared.
	OptionAuto(OptionId, bool),
	/// A scanner's button option was pressed.
	Action(OptionId),
	/// A scanner option's dropdown opened or closed.
	OpenOption(OptionId, bool),
	/// The preview pane or the tool strip: a zoom, a selection edit, a cancel.
	Canvas(CanvasMsg),
	/// Item detection: the request, or the worker's answer.
	Detect(crate::preview::detect::DetectMsg),
	/// The Items view: a tile was selected, ticked, turned, removed or opened.
	Items(crate::preview::items::ItemsMsg),
	/// Undo or Redo: the one history of what is done to the items and their adjustments.
	History(crate::history::HistoryMsg),
	/// A selection's own adjustments changed, or how they are shown (WP-PLT-16; the controls are WP-PLT-24's).
	Adjust(crate::render::AdjustMsg),
	/// The render worker made something.
	Render(crate::render::RenderEvent),
	/// A toast's dismiss button.
	DismissToast(lintel_widgets::toast::ToastId),
	/// Choose scanner… (the dropdown's last entry, the menu, Ctrl+Shift+S, a state's button): the dialog opens.
	ChooseScanner,
	/// The Choose Scanner dialog chose the scanner with this id.
	Choose(String),
	/// Try again: open the chosen scanner once more, or search when none is chosen.
	Retry,
	/// The mock's cable or busy flag changed (evidence runs and driven scenarios; ignored with any other backend).
	Mock(MockAction),
}

/// A change to the mock backend while the app runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MockAction {
	/// Pull the cable of the device with this id.
	Unplug(String),
	/// Plug it back in.
	Plug(String),
	/// Mark it in use by another program, or free.
	Busy(String, bool),
	/// Make its feeder jam after this many more pages.
	Jam(String, u32),
	/// Clear the jam.
	ClearJam(String),
	/// Put this many sheets in its feeder.
	Load(String, u32),
	/// Make the backs of its duplex sheets blank, or print them again.
	BlankBacks(String, bool),
}
