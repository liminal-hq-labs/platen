// The app's model, its update and its view entry.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! [`Platen`] is the app: the model of the static shell, `update` and the `App` hooks. The view is in [`crate::view`].
//! Everything it shows comes from a [`Fixture`]; the settings the person can already change (the detail, the kind, the
//! dropdowns, the switches, the open sections) live here and take effect at once, but nothing is scanned.

use lintel_core::app::App;
use lintel_core::appearance::Appearance;
use lintel_core::element::Element;
use lintel_core::task::{Command, Task};
use lintel_i18n::UiText;
use lintel_widgets::menu_model::MenuState;

use crate::fixture::{BROTHER, Fixture};
use crate::i18n::{keys, ui};
use crate::layout::{self, Layout};
use crate::msg::{Detail, Kind, Msg, Pane, Pick, Section, View};
use crate::theme::{self, ThemeChoice};

/// The detail the window opens in. Advanced is the owner's daily mode (PLT-31), and there is no settings file to remember
/// the choice yet (WP-PLT-20), so Advanced is the default until there is. One line to swap.
pub const DEFAULT_DETAIL: Detail = Detail::Advanced;

/// The position of "Automatic" and the paper sizes in the size dropdown.
pub mod size {
	/// Automatic detection.
	pub const AUTOMATIC: usize = 0;
	/// The whole glass.
	pub const WHOLE_GLASS: usize = 1;
	/// Letter paper.
	pub const LETTER: usize = 2;
	/// A4 paper.
	pub const A4: usize = 3;
	/// A 4 × 6 in photo.
	pub const PHOTO: usize = 4;
	/// A size drawn by hand.
	pub const CUSTOM: usize = 5;
}

/// The positions in the format dropdown.
pub mod format {
	/// JPEG.
	pub const JPEG: usize = 0;
	/// PNG.
	pub const PNG: usize = 1;
	/// TIFF.
	pub const TIFF: usize = 2;
	/// PDF.
	pub const PDF: usize = 3;
}

/// The positions in the source dropdown.
pub mod source {
	/// The flatbed.
	pub const FLATBED: usize = 0;
	/// The document feeder.
	pub const FEEDER: usize = 1;
}

/// The Platen window's model.
pub struct Platen {
	pub(crate) fixture: &'static Fixture,
	pub(crate) detail: Detail,
	pub(crate) kind: Kind,
	pub(crate) colour: usize,
	pub(crate) duplex: bool,
	pub(crate) orientation: usize,
	pub(crate) rotate: usize,
	pub(crate) straighten: bool,
	pub(crate) lock: bool,
	pub(crate) embed: bool,
	pub(crate) open_after: bool,
	pub(crate) view: View,
	pub(crate) pane: Pane,
	pub(crate) sections: [bool; 5],
	pub(crate) picks: [usize; Pick::COUNT],
	pub(crate) open_pick: Option<Pick>,
	pub(crate) template: String,
	pub(crate) folder: String,
	pub(crate) width: f32,
	pub(crate) height: f32,
	pub(crate) menus: MenuState,
	pub(crate) choice: ThemeChoice,
	pub(crate) appearance: Appearance,
	quit: bool,
}

impl Default for Platen {
	fn default() -> Self {
		Platen::new()
	}
}

impl Platen {
	/// The window as it opens: Idle, a scanner ready, no preview yet.
	pub fn new() -> Platen {
		let fixture = &BROTHER;
		let mut app = Platen {
			fixture,
			detail: DEFAULT_DETAIL,
			kind: Kind::Photo,
			colour: 0,
			duplex: false,
			orientation: 0,
			rotate: 0,
			straighten: true,
			lock: false,
			embed: false,
			open_after: false,
			view: View::Glass,
			pane: Pane::Settings,
			sections: [true, true, false, true, true],
			picks: [0; Pick::COUNT],
			open_pick: None,
			template: fixture.template.to_string(),
			folder: fixture.folder.to_string(),
			width: layout::DEFAULT_SIZE.0 as f32,
			height: layout::DEFAULT_SIZE.1 as f32,
			menus: MenuState::default(),
			choice: ThemeChoice::System,
			appearance: Appearance::default(),
			quit: false,
		};
		app.apply_kind(Kind::Photo);
		app.picks[Pick::Digits as usize] = fixture.counter.1 - 2;
		app.picks[Pick::Sensitivity as usize] = 1;
		app
	}

	/// The window opens in `detail`.
	#[must_use]
	pub fn with_detail(mut self, detail: Detail) -> Platen {
		self.detail = detail;
		self
	}

	/// The window opens with `choice` of theme.
	#[must_use]
	pub fn with_theme_choice(mut self, choice: ThemeChoice) -> Platen {
		self.choice = choice;
		self
	}

	/// The window's height, which the toolkit does not report to an app: the compact rules read it, and the tests set it.
	#[must_use]
	pub fn with_height(mut self, height: f32) -> Platen {
		self.height = height;
		self
	}

	/// The detail now shown.
	pub fn detail(&self) -> Detail {
		self.detail
	}

	/// The tab the stacked layout shows.
	pub fn pane(&self) -> Pane {
		self.pane
	}

	/// The layout for the current width.
	pub fn layout(&self) -> Layout {
		Layout::for_width(self.width)
	}

	/// The position chosen in dropdown `pick`.
	pub fn pick(&self, pick: Pick) -> usize {
		self.picks[pick as usize]
	}

	/// Whether the window is short enough that the header loses the preset row and the footer its summary line.
	pub fn compact(&self) -> bool {
		self.height < layout::COMPACT_BELOW
	}

	/// Whether `section` is open.
	pub fn is_open(&self, section: Section) -> bool {
		self.sections[section as usize]
	}

	/// The theme choice.
	pub fn theme_choice(&self) -> ThemeChoice {
		self.choice
	}

	/// Whether Quit was chosen (the shell's own quit command is a task; tests read this).
	pub fn quit_requested(&self) -> bool {
		self.quit
	}

	/// Applies the defaults of `kind` (`docs/ui.md`, "Kinds"). A hand-set value is not discarded without the undo toast that
	/// a later package adds.
	fn apply_kind(&mut self, kind: Kind) {
		self.kind = kind;
		let resolution = match kind {
			Kind::Photo => 300,
			Kind::Document => 200,
		};
		self.picks[Pick::Resolution as usize] = self
			.fixture
			.resolutions
			.iter()
			.position(|dpi| *dpi == resolution)
			.unwrap_or(0);
		self.picks[Pick::Size as usize] = match kind {
			Kind::Photo => size::AUTOMATIC,
			Kind::Document => size::LETTER,
		};
		self.picks[Pick::Format as usize] = match kind {
			Kind::Photo => format::JPEG,
			Kind::Document => format::PDF,
		};
		self.picks[Pick::Compression as usize] = 0;
		self.straighten = true;
	}

	/// The extension of the chosen format.
	pub(crate) fn extension(&self) -> &'static str {
		match self.pick(Pick::Format) {
			format::PNG => "png",
			format::TIFF => "tif",
			format::PDF => "pdf",
			_ => "jpg",
		}
	}

	/// How many digits the counter takes.
	pub(crate) fn digits(&self) -> usize {
		self.pick(Pick::Digits) + 2
	}

	/// The next file's name, as O8 shows it.
	pub(crate) fn next_name(&self) -> String {
		self.fixture
			.next_name(&self.template, self.extension(), self.digits())
	}

	/// Whether the source is a feeder, which hides most of the Area section.
	pub(crate) fn feeder(&self) -> bool {
		self.pick(Pick::Source) == source::FEEDER
	}

	/// Whether the size is a paper or photo size (orientation applies).
	pub(crate) fn paper_size(&self) -> bool {
		matches!(self.pick(Pick::Size), size::LETTER | size::A4 | size::PHOTO)
	}

	/// The resolution in dpi.
	pub(crate) fn dpi(&self) -> u32 {
		self.fixture.resolutions[self.pick(Pick::Resolution)]
	}

	/// The theme's request, for the runtime.
	fn theme_task(&self) -> Task<Msg> {
		Task::command(Command::set_theme(theme::request(self.choice)))
	}
}

impl App for Platen {
	type Msg = Msg;

	fn update(&mut self, message: Msg) -> Task<Msg> {
		match message {
			Msg::Noop => {}
			Msg::Menu(event) => self.menus.apply(event),
			Msg::Detail(detail) => self.detail = detail,
			Msg::ToggleDetail => {
				self.detail = match self.detail {
					Detail::Basic => Detail::Advanced,
					Detail::Advanced => Detail::Basic,
				};
			}
			Msg::Kind(kind) => {
				self.open_pick = None;
				self.apply_kind(kind);
			}
			Msg::Colour(index) => self.colour = index,
			Msg::Duplex(on) => self.duplex = on,
			Msg::Orientation(index) => self.orientation = index,
			Msg::Rotate(index) => self.rotate = index,
			Msg::Straighten(on) => self.straighten = on,
			Msg::Lock(on) => self.lock = on,
			Msg::Embed(on) => self.embed = on,
			Msg::OpenAfter(on) => self.open_after = on,
			Msg::View(view) => self.view = view,
			Msg::ToggleView => {
				self.view = match self.view {
					View::Glass => View::Items,
					View::Items => View::Glass,
				};
			}
			Msg::Pane(pane) => self.pane = pane,
			Msg::Section(section) => {
				let open = &mut self.sections[section as usize];
				*open = !*open;
			}
			Msg::Open(pick, open) => self.open_pick = open.then_some(pick),
			Msg::Pick(pick, index) => {
				self.open_pick = None;
				// The last scanner entry opens the chooser, which a later package builds: the choice stays where it was.
				if pick == Pick::Scanner && index != 0 {
					return Task::none();
				}
				self.picks[pick as usize] = index;
				if pick == Pick::Format {
					self.picks[Pick::Compression as usize] = 0;
				}
			}
			Msg::Template(text) => self.template = text,
			Msg::Folder(text) => self.folder = text,
			Msg::Theme(choice) => {
				self.choice = choice;
				return self.theme_task();
			}
			Msg::Preview => {
				// Starting a preview switches the stacked layout to its Preview tab.
				if self.layout() == Layout::Stacked {
					self.pane = Pane::Preview;
				}
			}
			Msg::Scan => {}
			Msg::Quit => {
				self.quit = true;
				return Task::command(Command::Quit);
			}
		}
		Task::none()
	}

	fn view(&self) -> Element<Msg> {
		crate::view::window(self)
	}

	fn title(&self) -> UiText {
		ui(keys::PLATEN_APP_TITLE)
	}

	fn width_changed(&mut self, width: f32) -> bool {
		self.width = width;
		true
	}

	fn appearance_changed(&mut self, appearance: &Appearance) -> Task<Msg> {
		self.appearance = appearance.clone();
		// The window follows the choice again: the shell's own "follow the desktop" would otherwise override a fixed theme.
		self.theme_task()
	}
}
