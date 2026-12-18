// The form model: every value the settings column edits, fitted to what the open scanner offers.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The form behind the settings column. It holds the open scanner's [`Capabilities`] and the person's
//! [`ScanSettings`], and every edit goes through a method here, so the rules (a source change clamps the area and the
//! resolution, a depth of 16 bits leaves only the formats that can hold it, a Kind supplies defaults without discarding
//! what was set by hand) are plain functions that tests run without a window or a thread. A method that changes what the
//! scanner must know returns the [`BackendCommand`]s to send; nothing here touches a thread (PLT-6).

use std::collections::{BTreeMap, BTreeSet};

use platen_backend::BackendCommand;
use platen_core::{
	Area, Capabilities, ColourMode, OptionId, OptionKind, OptionValue, PaperSize, Rect,
	Resolutions, ScanSettings, SettingField, SourceCaps, SourceKind, ids, mm_to_pixels,
	paper_sizes_for,
};

use super::naming;
use crate::msg::Kind;

/// The file formats of the Output section, in the order the dropdown lists them.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
	/// JPEG.
	Jpeg,
	/// PNG.
	Png,
	/// TIFF.
	Tiff,
	/// PDF.
	Pdf,
}

impl Format {
	/// Every format, in dropdown order.
	pub const ALL: [Format; 4] = [Format::Jpeg, Format::Png, Format::Tiff, Format::Pdf];

	/// The position in the dropdown.
	pub fn index(self) -> usize {
		Format::ALL.iter().position(|f| *f == self).unwrap_or(0)
	}

	/// The file extension.
	pub fn extension(self) -> &'static str {
		match self {
			Format::Jpeg => "jpg",
			Format::Png => "png",
			Format::Tiff => "tif",
			Format::Pdf => "pdf",
		}
	}

	/// Whether a 16-bit scan can be saved in this format (PLT-22).
	pub fn holds_16_bit(self) -> bool {
		matches!(self, Format::Png | Format::Tiff)
	}

	/// How many compression choices the format has (O3); JPEG has none.
	pub fn compressions(self) -> usize {
		match self {
			Format::Jpeg => 0,
			Format::Png => 3,
			Format::Tiff => 4,
			Format::Pdf => 3,
		}
	}

	/// Whether one file can hold several pages (O4): PDF and TIFF.
	pub fn holds_pages(self) -> bool {
		matches!(self, Format::Tiff | Format::Pdf)
	}

	/// Whether the format has a quality setting (O2): JPEG, and PDF with JPEG pages.
	pub fn has_quality(self) -> bool {
		matches!(self, Format::Jpeg | Format::Pdf)
	}
}

/// What the Size dropdown holds (A1).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SizeChoice {
	/// Detect the items after each preview.
	Automatic,
	/// The whole glass (or sheet).
	WholeGlass,
	/// A paper or photo size, by its key in the paper table.
	Paper(String),
	/// A rectangle given by hand.
	Custom,
}

/// The unit the Area fields are shown in (A3).
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Units {
	/// Millimetres.
	Mm,
	/// Inches.
	In,
	/// Pixels at the chosen resolution.
	Px,
}

impl Units {
	/// The position in the dropdown.
	pub fn index(self) -> usize {
		match self {
			Units::Mm => 0,
			Units::In => 1,
			Units::Px => 2,
		}
	}

	/// The unit at a dropdown position.
	pub fn from_index(index: usize) -> Units {
		match index {
			1 => Units::In,
			2 => Units::Px,
			_ => Units::Mm,
		}
	}
}

/// One of the four numbers of A3.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AreaField {
	/// Left edge.
	X,
	/// Top edge.
	Y,
	/// Width.
	Width,
	/// Height.
	Height,
}

impl AreaField {
	/// All four, in the order the column draws them.
	pub const ALL: [AreaField; 4] = [
		AreaField::X,
		AreaField::Y,
		AreaField::Width,
		AreaField::Height,
	];

	/// The key of its draft text.
	pub fn key(self) -> &'static str {
		match self {
			AreaField::X => "area.x",
			AreaField::Y => "area.y",
			AreaField::Width => "area.width",
			AreaField::Height => "area.height",
		}
	}
}

/// A setting the person changed by hand; a Kind never overwrites one (`docs/ui.md`, S1).
#[derive(
	Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum Touched {
	/// The colour mode.
	Mode,
	/// The resolution.
	Resolution,
	/// The size.
	Size,
	/// The file format.
	Format,
	/// Straighten.
	Straighten,
}

/// What a source dropdown entry stands for: several scanner sources can share one entry (a feeder, one side or both).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceEntry {
	/// What the entry is called.
	pub label: SourceLabel,
	/// The index in the capabilities' sources that choosing the entry selects (one side, for a feeder).
	pub index: usize,
	/// The both-sides source of the same feeder, when the device has both.
	pub duplex: Option<usize>,
}

/// The name of a source entry: a catalogue word, or the device's own string, shown as data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SourceLabel {
	/// The glass.
	Flatbed,
	/// The document feeder.
	Feeder,
	/// The transparency unit.
	Transparency,
	/// A source Platen does not recognise: the device's own text.
	Device(String),
}

/// What the form says about a problem to show in the column.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Notice {
	/// A saved file could not be read and was set aside.
	SavedNotRead,
	/// Saved values did not fit this scanner and were changed to fit.
	SavedAdjusted,
	/// The scanner is busy.
	Busy,
	/// The scanner cannot be reached.
	Offline,
	/// The system refused access to the scanner.
	AccessDenied,
	/// The scanner did not accept a value.
	Rejected,
	/// Something else went wrong.
	Problem,
}

/// Everything the column edits.
#[derive(Clone, Debug)]
pub struct Form {
	/// Photo or Document.
	pub kind: Kind,
	/// What the scanner offers now; `None` until a scanner has opened.
	pub caps: Option<Capabilities>,
	/// The index in `caps.sources` of the source in use. The truth for which source is chosen: two sources may share a kind.
	pub source_index: usize,
	/// The values the scan will use.
	pub settings: ScanSettings,
	/// What the Size dropdown says.
	pub size: SizeChoice,
	/// Landscape instead of portrait, for a paper size.
	pub landscape: bool,
	/// The Area fields' unit.
	pub units: Units,
	/// Lock proportions.
	pub lock: bool,
	/// The output rotation, as a position in 0, 90, 180, 270.
	pub rotate: usize,
	/// Straighten.
	pub straighten: bool,
	/// The resolution dropdown shows "Custom…" and its number field.
	pub custom_resolution: bool,
	/// Embed the colour profile.
	pub embed: bool,
	/// Open the folder after scanning.
	pub open_after: bool,
	/// Feeder: leave out the pages that hold nothing (S7).
	pub skip_blank: bool,
	/// Feeder: PDF and TIFF hold every page in one file (O4); off writes one file a page.
	pub one_file: bool,
	/// The file format.
	pub format: Format,
	/// JPEG quality, 1 to 100.
	pub quality: u8,
	/// The position in the format's compression list.
	pub compression: usize,
	/// The file name template.
	pub template: String,
	/// How many digits the counter takes.
	pub digits: usize,
	/// The next number.
	pub counter: u32,
	/// The folder files go to.
	pub folder: String,
	/// The default folder.
	pub default_folder: String,
	/// The folders used lately, newest first.
	pub recent: Vec<String>,
	/// Options whose "Auto" box is ticked.
	pub auto_options: BTreeSet<OptionId>,
	/// Settings changed by hand.
	pub touched: BTreeSet<Touched>,
	/// Text being typed in a number field, by field key, until the field is left.
	pub drafts: BTreeMap<String, String>,
	/// What to tell the person, if anything.
	pub notice: Option<Notice>,
	/// Whether the paper of the locale is Letter (it sorts first and is Document's default).
	pub letter_first: bool,
	/// The date the next name carries.
	pub date: String,
}

impl Default for Form {
	fn default() -> Form {
		Form::new()
	}
}

/// The units `Form::quality` accepts.
const QUALITY: std::ops::RangeInclusive<u8> = 1..=100;

impl Form {
	/// A form with no scanner: the Output settings are live, nothing else is known.
	pub fn new() -> Form {
		let default_folder = naming::default_folder();
		Form {
			kind: Kind::Photo,
			caps: None,
			source_index: 0,
			settings: ScanSettings {
				source: SourceKind::Flatbed,
				mode: ColourMode::Colour,
				depth: 8,
				resolution: 300,
				area: Rect::new(0.0, 0.0, 215.9, 296.9),
				options: BTreeMap::new(),
				adjust_defaults: platen_core::AdjustDefaults::default(),
			},
			size: SizeChoice::Automatic,
			landscape: false,
			units: Units::Mm,
			lock: false,
			rotate: 0,
			straighten: true,
			custom_resolution: false,
			embed: false,
			open_after: false,
			skip_blank: false,
			one_file: true,
			format: Format::Jpeg,
			quality: 90,
			compression: 0,
			template: naming::DEFAULT_TEMPLATE.to_string(),
			digits: 3,
			counter: 1,
			folder: default_folder.clone(),
			recent: vec![default_folder.clone()],
			default_folder,
			auto_options: BTreeSet::new(),
			touched: BTreeSet::new(),
			drafts: BTreeMap::new(),
			notice: None,
			letter_first: true,
			date: "2026-12-12".to_string(),
		}
	}

	// ----- What the scanner offers -------------------------------------------------------------------------------

	/// The source in use, when a scanner is open.
	pub fn source(&self) -> Option<&SourceCaps> {
		let caps = self.caps.as_ref()?;
		caps.sources
			.get(self.source_index.min(caps.sources.len().saturating_sub(1)))
	}

	/// The dropdown's entries: each source, with a feeder's two sides sharing one entry.
	pub fn source_entries(&self) -> Vec<SourceEntry> {
		let Some(caps) = &self.caps else {
			return Vec::new();
		};
		let mut entries: Vec<SourceEntry> = Vec::new();
		for (index, source) in caps.sources.iter().enumerate() {
			if source.kind.is_feeder()
				&& let Some(entry) = entries
					.iter_mut()
					.find(|entry| entry.label == SourceLabel::Feeder)
			{
				if source.kind == SourceKind::FeederDuplex {
					entry.duplex = Some(index);
				} else {
					// A one-side source listed after the both-sides one: it becomes the entry's own.
					entry.duplex = Some(entry.index);
					entry.index = index;
				}
				continue;
			}
			let label = match source.kind {
				SourceKind::Flatbed => SourceLabel::Flatbed,
				SourceKind::Feeder | SourceKind::FeederDuplex => SourceLabel::Feeder,
				SourceKind::Transparency => SourceLabel::Transparency,
				SourceKind::Other => SourceLabel::Device(source.device_value.clone()),
			};
			entries.push(SourceEntry {
				label,
				index,
				duplex: None,
			});
		}
		entries
	}

	/// The position in [`Form::source_entries`] of the source in use.
	pub fn source_entry(&self) -> usize {
		self.source_entries()
			.iter()
			.position(|entry| {
				entry.index == self.source_index || entry.duplex == Some(self.source_index)
			})
			.unwrap_or(0)
	}

	/// Whether the Scan both sides switch applies: a feeder source whose device has both a one-side and a both-sides source.
	pub fn duplex_choice(&self) -> bool {
		self.source_entries()
			.get(self.source_entry())
			.is_some_and(|entry| entry.label == SourceLabel::Feeder && entry.duplex.is_some())
	}

	/// Whether the source in use scans both sides.
	pub fn duplex(&self) -> bool {
		self.source()
			.is_some_and(|source| source.kind == SourceKind::FeederDuplex)
	}

	/// Whether the source in use is a feeder, which hides most of the Area section.
	pub fn feeder(&self) -> bool {
		self.source().is_some_and(|source| source.kind.is_feeder())
	}

	/// The colour modes the source offers, in the order of the segmented control: colour, grey, black and white, then any
	/// the table does not know in the device's order.
	pub fn modes(&self) -> Vec<ColourMode> {
		let Some(source) = self.source() else {
			return Vec::new();
		};
		let mut modes: Vec<ColourMode> =
			[ColourMode::Colour, ColourMode::Grey, ColourMode::Lineart]
				.into_iter()
				.filter(|mode| source.mode_value(mode).is_some())
				.collect();
		for mode in &source.modes {
			if !modes.contains(&mode.mode) {
				modes.push(mode.mode.clone());
			}
		}
		modes
	}

	/// The position of the current mode in [`Form::modes`].
	pub fn mode_index(&self) -> usize {
		self.modes()
			.iter()
			.position(|mode| *mode == self.settings.mode)
			.unwrap_or(0)
	}

	/// The bit depths the source offers.
	pub fn depths(&self) -> Vec<u8> {
		self.source().map(|s| s.depths.clone()).unwrap_or_default()
	}

	/// The resolutions the dropdown lists: a list as the device gives it, or the common values inside a range.
	pub fn resolutions(&self) -> Vec<u32> {
		self.source()
			.map(|source| source.resolutions.suggestions())
			.unwrap_or_default()
	}

	/// Whether the device reports a range, so the dropdown ends in "Custom…".
	pub fn resolution_is_range(&self) -> bool {
		self.source()
			.is_some_and(|s| matches!(s.resolutions, Resolutions::Range { .. }))
	}

	/// The dropdown's selected position: the value's place in the list, else "Custom…" (the last entry).
	pub fn resolution_index(&self) -> usize {
		let list = self.resolutions();
		match list.iter().position(|dpi| *dpi == self.settings.resolution) {
			Some(index) if !self.custom_resolution => index,
			_ => list.len(),
		}
	}

	/// The paper and photo sizes that fit the source, in the locale's order.
	pub fn papers(&self) -> Vec<PaperSize> {
		self.source()
			.map(|source| paper_sizes_for(&source.area, self.letter_first))
			.unwrap_or_default()
	}

	/// The Size dropdown's entries as choices: Automatic, whole glass, each paper, Custom.
	pub fn size_choices(&self) -> Vec<SizeChoice> {
		let mut choices = vec![SizeChoice::Automatic, SizeChoice::WholeGlass];
		choices.extend(
			self.papers()
				.into_iter()
				.map(|paper| SizeChoice::Paper(paper.key.to_string())),
		);
		choices.push(SizeChoice::Custom);
		choices
	}

	/// The Size dropdown's selected position.
	pub fn size_index(&self) -> usize {
		self.size_choices()
			.iter()
			.position(|choice| *choice == self.size)
			.unwrap_or(0)
	}

	/// Whether the size is a paper or photo size, so orientation applies.
	pub fn paper_size(&self) -> bool {
		matches!(self.size, SizeChoice::Paper(_))
	}

	/// The whole area of the source in use.
	pub fn glass(&self) -> Area {
		self.source()
			.map_or(Area::new(215.9, 296.9), |source| source.area)
	}

	/// The area to scan, in pixels at the chosen resolution.
	pub fn area_px(&self) -> (u32, u32) {
		let area = self.settings.area;
		(
			mm_to_pixels(area.w, self.settings.resolution),
			mm_to_pixels(area.h, self.settings.resolution),
		)
	}

	/// The whole glass in pixels at the chosen resolution.
	pub fn glass_px(&self) -> (u32, u32) {
		let glass = self.glass();
		(
			mm_to_pixels(glass.width, self.settings.resolution),
			mm_to_pixels(glass.height, self.settings.resolution),
		)
	}

	/// About how many bytes the area takes uncompressed at the chosen mode and depth.
	pub fn estimate_bytes(&self) -> u64 {
		let (w, h) = self.area_px();
		let channels = match self.settings.mode {
			ColourMode::Lineart => return u64::from(w).div_ceil(8) * u64::from(h),
			ColourMode::Grey => 1,
			_ => 3,
		};
		u64::from(w) * u64::from(h) * channels * u64::from(self.settings.depth.div_ceil(8))
	}

	/// The extension of the chosen format.
	pub fn extension(&self) -> &'static str {
		self.format.extension()
	}

	/// The next file's name, as O8 shows it.
	pub fn next_name(&self) -> String {
		naming::next_name(
			&self.template,
			&self.date,
			self.counter,
			self.digits,
			self.extension(),
		)
	}

	/// Whether the folder is not the default one (PLT-13).
	pub fn folder_is_default(&self) -> bool {
		self.folder == self.default_folder
	}

	/// The formats that can hold the chosen depth; the others are disabled with a reason (PLT-22).
	pub fn format_enabled(&self, format: Format) -> bool {
		self.settings.depth <= 8 || format.holds_16_bit()
	}

	/// The capabilities cut down to the one source in use, so the core's validation looks at it and not at an earlier source
	/// of the same kind.
	fn single(&self) -> Option<Capabilities> {
		let caps = self.caps.as_ref()?;
		let source = self.source()?.clone();
		Some(Capabilities {
			sources: vec![source],
			current_source: 0,
			device_options: caps.device_options.clone(),
		})
	}

	// ----- A scanner opens or reports again --------------------------------------------------------------------------

	/// A scanner opened: takes its capabilities, with Platen's defaults for it (PLT-26) and the Kind's.
	pub fn open(&mut self, caps: Capabilities) {
		let index = caps
			.current_source
			.min(caps.sources.len().saturating_sub(1));
		self.caps = Some(caps);
		self.source_index = index;
		self.touched.clear();
		self.custom_resolution = false;
		self.drafts.clear();
		self.settings.options.clear();
		self.settings.source = self.source().map_or(SourceKind::Flatbed, |s| s.kind);
		if let Some(single) = self.single() {
			let seed = ScanSettings::defaults_for(&single);
			self.settings.mode = seed.mode;
			self.settings.depth = seed.depth;
			self.settings.resolution = seed.resolution;
			self.settings.area = seed.area;
		}
		self.apply_kind(self.kind);
		self.refit();
	}

	/// The scanner described itself again (after a source or mode change, or on its own say-so): keeps the person's values
	/// that still fit and changes the rest. Returns what changed.
	pub fn reload(&mut self, caps: Capabilities) -> Vec<SettingField> {
		self.caps = Some(caps);
		self.refit()
	}

	/// Fits the settings to the capabilities and brings the size, the area and the dependent controls in line.
	pub(crate) fn refit(&mut self) -> Vec<SettingField> {
		let Some(caps) = &self.caps else {
			return Vec::new();
		};
		if self.source_index >= caps.sources.len() {
			self.source_index = caps
				.current_source
				.min(caps.sources.len().saturating_sub(1));
		}
		self.settings.source = self.source().map_or(SourceKind::Flatbed, |s| s.kind);
		let changed = match self.single() {
			Some(single) => {
				let (fitted, changed) = self.settings.validated(&single);
				self.settings = fitted;
				changed
			}
			None => Vec::new(),
		};
		if !self.format_enabled(self.format) {
			self.format = Format::Tiff;
			self.compression = 0;
		}
		self.fit_size();
		self.compression = self
			.compression
			.min(self.format.compressions().saturating_sub(1));
		self.drafts.clear();
		changed
	}

	/// Brings the area in line with the size choice: whole glass and automatic follow the source's area, a paper size is
	/// anchored at the corner, a size that no longer fits falls back to the Kind's.
	fn fit_size(&mut self) {
		let glass = self.glass();
		match self.size.clone() {
			SizeChoice::Automatic | SizeChoice::WholeGlass => self.settings.area = glass.rect(),
			SizeChoice::Paper(key) => match self.papers().into_iter().find(|p| p.key == key) {
				Some(paper) => self.settings.area = self.paper_rect(&paper),
				None => {
					self.size = self.default_size();
					self.fit_size();
				}
			},
			SizeChoice::Custom => {
				if glass.is_valid() && self.settings.area.is_valid() {
					self.settings.area = glass.clamp_rect(self.settings.area);
				} else {
					self.settings.area = glass.rect();
				}
			}
		}
	}

	/// Puts the area back where the Size choice says it is: the preview's selections edit the area while one is active, and
	/// deselecting hands it back.
	pub fn restore_size(&mut self) {
		self.fit_size();
	}

	/// The request for a preview scan: the whole area of the source at the preview resolution (PLT-9).
	pub fn preview_request(&self) -> Option<platen_core::ScanRequest> {
		let caps = self.single()?;
		self.settings.request(&caps, true)
	}

	/// The request for the scan itself: the settings, the area and the depth the person chose (WP-PLT-12).
	pub fn scan_request(&self) -> Option<platen_core::ScanRequest> {
		let caps = self.single()?;
		self.settings.request(&caps, false)
	}

	/// The rectangle of `paper` at the corner, turned when landscape and the source is wide enough.
	fn paper_rect(&self, paper: &PaperSize) -> Rect {
		let glass = self.glass();
		let (w, h) = if self.landscape {
			(paper.height, paper.width)
		} else {
			(paper.width, paper.height)
		};
		let (w, h) = (w.min(glass.width), h.min(glass.height));
		Rect::new(0.0, 0.0, w, h)
	}

	/// The Size a Kind starts with (`docs/ui.md`, "Kinds"): Automatic for a photo; the locale's paper for a document if
	/// it fits, else the whole glass.
	fn default_size(&self) -> SizeChoice {
		match self.kind {
			Kind::Photo => SizeChoice::Automatic,
			Kind::Document => {
				let paper = self
					.papers()
					.into_iter()
					.find(|paper| paper.key == if self.letter_first { "letter" } else { "a4" });
				paper.map_or(SizeChoice::WholeGlass, |paper| {
					SizeChoice::Paper(paper.key.to_string())
				})
			}
		}
	}

	// ----- Kinds ---------------------------------------------------------------------------------------------------

	/// Applies the defaults of `kind` to every setting that was not set by hand (`docs/ui.md`, S1 and "Kinds").
	pub fn apply_kind(&mut self, kind: Kind) -> Vec<BackendCommand> {
		self.kind = kind;
		// A photograph has Auto on and Sharpen Low, a document neither (J1, J7); edits made in the Default scope start over.
		self.settings.adjust_defaults = super::adjust::kind_defaults(kind);
		let target = match kind {
			Kind::Photo => 300,
			Kind::Document => 200,
		};
		let mut commands = Vec::new();
		if !self.touched.contains(&Touched::Mode)
			&& self.modes().contains(&ColourMode::Colour)
			&& self.settings.mode != ColourMode::Colour
		{
			self.settings.mode = ColourMode::Colour;
			commands.extend(self.mode_command());
		}
		if !self.touched.contains(&Touched::Resolution) {
			let fitted = self
				.source()
				.and_then(|source| source.resolutions.fit(target))
				.unwrap_or(target);
			self.settings.resolution = fitted;
			self.custom_resolution = false;
		}
		if !self.touched.contains(&Touched::Size) {
			self.size = self.default_size();
			self.landscape = false;
		}
		if !self.touched.contains(&Touched::Format) {
			let wanted = match kind {
				Kind::Photo => Format::Jpeg,
				Kind::Document => Format::Pdf,
			};
			if self.format_enabled(wanted) {
				self.format = wanted;
				self.quality = 90;
				self.compression = 0;
			}
		}
		if !self.touched.contains(&Touched::Straighten) {
			self.straighten = true;
		}
		self.fit_size();
		commands
	}

	// ----- Edits that reach the scanner ------------------------------------------------------------------------------

	fn mode_command(&self) -> Option<BackendCommand> {
		let value = self.source()?.mode_value(&self.settings.mode)?.to_owned();
		Some(BackendCommand::Set(
			OptionId::from(ids::MODE),
			OptionValue::Text(value),
		))
	}

	/// The commands that bring a freshly opened scanner in line with the form: its source when there is a choice, then its
	/// mode. The scanner's own defaults (the Brother opens in Lineart) are not ours (PLT-26).
	pub fn sync_commands(&self) -> Vec<BackendCommand> {
		let mut commands = Vec::new();
		if let (Some(caps), Some(source)) = (&self.caps, self.source())
			&& caps.sources.len() > 1
		{
			commands.push(BackendCommand::Set(
				OptionId::from(ids::SOURCE),
				OptionValue::Text(source.device_value.clone()),
			));
		}
		commands.extend(self.mode_command());
		// Options the person left on Auto are handed back to the scanner.
		if let Some(caps) = &self.caps {
			commands.extend(
				self.auto_options
					.iter()
					.filter(|id| caps.device_options.iter().any(|o| o.id == **id && o.auto))
					.map(|id| BackendCommand::SetAuto(id.clone())),
			);
		}
		commands
	}

	/// The scanner's own options the person set (and a saved file restored) that the scanner does not hold yet: `Set` for each
	/// active, writable one whose reported value differs. A scanner that has just opened knows nothing of the saved values, and
	/// one that has just described itself again after a reload may have switched other options on (PLT-193).
	pub fn option_sync_commands(&self) -> Vec<BackendCommand> {
		let Some(caps) = &self.caps else {
			return Vec::new();
		};
		self.settings
			.options
			.iter()
			.filter(|(id, wanted)| {
				caps.device_options.iter().any(|o| {
					o.id == **id
						&& o.active && !o.read_only
						&& o.kind != OptionKind::Action
						&& o.value.as_ref().is_some_and(|held| held != *wanted)
				})
			})
			.map(|(id, value)| BackendCommand::Set(id.clone(), value.clone()))
			.collect()
	}

	/// Chooses source `index` (an index in the capabilities' sources). The scanner is told, and describes itself again; the
	/// area and the resolution are clamped to the source at once with what is known and again when the report arrives.
	pub fn select_source(&mut self, index: usize) -> Vec<BackendCommand> {
		let Some(caps) = &self.caps else {
			return Vec::new();
		};
		if index >= caps.sources.len() {
			return Vec::new();
		}
		self.source_index = index;
		self.refit();
		let value = self
			.source()
			.map(|s| s.device_value.clone())
			.unwrap_or_default();
		let mut commands = vec![BackendCommand::Set(
			OptionId::from(ids::SOURCE),
			OptionValue::Text(value),
		)];
		commands.extend(self.mode_command());
		commands
	}

	/// Chooses the source dropdown's entry `entry`; a feeder keeps its one-side or both-sides choice.
	pub fn select_source_entry(&mut self, entry: usize) -> Vec<BackendCommand> {
		let entries = self.source_entries();
		let Some(chosen) = entries.get(entry) else {
			return Vec::new();
		};
		let wants_duplex = self.duplex() && chosen.label == SourceLabel::Feeder;
		let index = match (wants_duplex, chosen.duplex) {
			(true, Some(duplex)) => duplex,
			_ => chosen.index,
		};
		self.select_source(index)
	}

	/// Scan both sides on or off: picks the feeder's both-sides or one-side source.
	pub fn set_duplex(&mut self, on: bool) -> Vec<BackendCommand> {
		let entries = self.source_entries();
		let Some(entry) = entries.get(self.source_entry()) else {
			return Vec::new();
		};
		let Some(duplex) = entry.duplex else {
			return Vec::new();
		};
		// The entry's `index` is the one-side source and `duplex` the both-sides one.
		self.select_source(if on { duplex } else { entry.index })
	}

	/// Chooses mode `index` of [`Form::modes`].
	pub fn select_mode(&mut self, index: usize) -> Vec<BackendCommand> {
		let Some(mode) = self.modes().get(index).cloned() else {
			return Vec::new();
		};
		self.touched.insert(Touched::Mode);
		self.settings.mode = mode;
		self.refit();
		self.mode_command().into_iter().collect()
	}

	/// Chooses depth `index` of [`Form::depths`]. A depth of 16 leaves only the formats that can hold it.
	pub fn select_depth(&mut self, index: usize) {
		if let Some(depth) = self.depths().get(index).copied() {
			self.settings.depth = depth;
			self.refit();
		}
	}

	/// Chooses resolution `index` of [`Form::resolutions`]; the position after the last is "Custom…".
	pub fn select_resolution(&mut self, index: usize) {
		self.touched.insert(Touched::Resolution);
		match self.resolutions().get(index).copied() {
			Some(dpi) => {
				self.custom_resolution = false;
				self.settings.resolution = dpi;
			}
			None => self.custom_resolution = true,
		}
		self.refit();
	}

	/// Types a resolution in the custom field: fitted to the device's range.
	pub fn set_resolution(&mut self, dpi: u32) {
		self.touched.insert(Touched::Resolution);
		self.settings.resolution = dpi;
		self.refit();
	}

	/// Chooses Size entry `index` of [`Form::size_choices`].
	pub fn select_size(&mut self, index: usize) {
		let Some(choice) = self.size_choices().get(index).cloned() else {
			return;
		};
		self.touched.insert(Touched::Size);
		self.size = choice;
		self.fit_size();
	}

	/// Portrait or landscape for a paper size.
	pub fn set_landscape(&mut self, landscape: bool) {
		self.landscape = landscape;
		self.fit_size();
	}

	/// Sets one of the four Area numbers, given in the chosen unit. Typing in the fields makes the size Custom; with
	/// the proportions locked, width and height move together.
	pub fn set_area(&mut self, field: AreaField, value: f64) {
		if !value.is_finite() {
			return;
		}
		let mm = match self.units {
			Units::Mm => value,
			Units::In => value * platen_core::MM_PER_INCH,
			Units::Px => platen_core::pixels_to_mm(value.max(0.0) as u32, self.settings.resolution),
		};
		let mut area = self.settings.area;
		let ratio = if area.h > 0.0 { area.w / area.h } else { 1.0 };
		match field {
			AreaField::X => area.x = mm,
			AreaField::Y => area.y = mm,
			AreaField::Width => {
				area.w = mm;
				if self.lock {
					area.h = mm / ratio;
				}
			}
			AreaField::Height => {
				area.h = mm;
				if self.lock {
					area.w = mm * ratio;
				}
			}
		}
		self.touched.insert(Touched::Size);
		self.size = SizeChoice::Custom;
		self.settings.area = self.glass().clamp_rect(area);
	}

	/// The value of an Area number in the chosen unit.
	pub fn area_value(&self, field: AreaField) -> f64 {
		let area = self.settings.area;
		let mm = match field {
			AreaField::X => area.x,
			AreaField::Y => area.y,
			AreaField::Width => area.w,
			AreaField::Height => area.h,
		};
		match self.units {
			Units::Mm => mm,
			Units::In => mm / platen_core::MM_PER_INCH,
			Units::Px => f64::from(mm_to_pixels(mm, self.settings.resolution)),
		}
	}

	/// Sets a device option. The scanner may round the value; the answer comes back as an event.
	pub fn set_option(&mut self, id: &OptionId, value: OptionValue) -> Vec<BackendCommand> {
		let Some(option) = self
			.caps
			.as_ref()
			.and_then(|caps| caps.device_options.iter().find(|o| o.id == *id))
		else {
			return Vec::new();
		};
		let Some(fitted) = option.fit(&value) else {
			return Vec::new();
		};
		self.settings.options.insert(id.clone(), fitted.clone());
		vec![BackendCommand::Set(id.clone(), fitted)]
	}

	/// The value an option shows: what the person set, else what the scanner reports.
	pub fn option_value(&self, id: &OptionId) -> Option<OptionValue> {
		self.settings.options.get(id).cloned().or_else(|| {
			self.caps
				.as_ref()?
				.device_options
				.iter()
				.find(|o| o.id == *id)?
				.value
				.clone()
		})
	}

	/// The scanner rounded an option's value; shows what it took.
	pub fn option_rounded(&mut self, id: &OptionId, value: OptionValue) {
		if self.settings.options.contains_key(id) {
			self.settings.options.insert(id.clone(), value);
		}
	}

	/// Ticks or clears an option's "Auto" box.
	/// Ticking asks the scanner to choose the value itself (`SetAuto`, PLT-92), which is not a plain `Set` of anything;
	/// clearing needs no command, the value control simply takes over again.
	pub fn set_option_auto(&mut self, id: &OptionId, auto: bool) -> Vec<BackendCommand> {
		if auto {
			self.auto_options.insert(id.clone());
			vec![BackendCommand::SetAuto(id.clone())]
		} else {
			self.auto_options.remove(id);
			Vec::new()
		}
	}

	/// The kind of value of an option, when the scanner has it.
	pub fn option_kind(&self, id: &OptionId) -> Option<OptionKind> {
		self.caps
			.as_ref()?
			.device_options
			.iter()
			.find(|o| o.id == *id)
			.map(|o| o.kind)
	}

	// ----- Output --------------------------------------------------------------------------------------------------

	/// Chooses format `index`. A format that cannot hold the chosen depth is not offered a choice (PLT-22).
	pub fn select_format(&mut self, index: usize) {
		if let Some(format) = Format::ALL.get(index).copied()
			&& self.format_enabled(format)
		{
			self.touched.insert(Touched::Format);
			self.format = format;
			self.compression = 0;
		}
	}

	/// Sets the quality, from 1 to 100.
	pub fn set_quality(&mut self, quality: u8) {
		self.quality = quality.clamp(*QUALITY.start(), *QUALITY.end());
	}

	/// Chooses compression `index` of the format's list.
	pub fn select_compression(&mut self, index: usize) {
		self.compression = index.min(self.format.compressions().saturating_sub(1));
	}

	/// Sets the digits of the counter, 2 to 6.
	pub fn set_digits(&mut self, digits: usize) {
		self.digits = digits.clamp(2, 6);
	}

	/// Sets the folder, and remembers it among the recent ones.
	pub fn set_folder(&mut self, folder: String) {
		self.folder = folder;
	}

	/// Remembers the folder in use among the recent ones, newest first, at most eight. Called when typing in the folder
	/// field ends, so half-typed paths do not fill the list.
	pub fn remember_folder(&mut self) {
		let folder = self.folder.clone();
		if folder.trim().is_empty() {
			return;
		}
		self.recent.retain(|recent| *recent != folder);
		self.recent.insert(0, folder);
		self.recent.truncate(8);
	}

	/// The position of the folder in use among the recent ones.
	pub fn recent_index(&self) -> usize {
		self.recent
			.iter()
			.position(|folder| *folder == self.folder)
			.unwrap_or(0)
	}

	/// Notes that the person changed Straighten by hand.
	pub fn set_straighten(&mut self, on: bool) {
		self.touched.insert(Touched::Straighten);
		self.straighten = on;
	}

	/// The draft text of a number field, or `shown` when none is being typed.
	pub fn draft_or(&self, key: &str, shown: impl FnOnce() -> String) -> String {
		self.drafts.get(key).cloned().unwrap_or_else(shown)
	}
}

/// A number as a field shows it: up to two decimals, no trailing zeros.
pub fn number_text(value: f64) -> String {
	let text = format!("{value:.2}");
	let trimmed = text.trim_end_matches('0').trim_end_matches('.');
	if trimmed.is_empty() || trimmed == "-" {
		"0".to_string()
	} else {
		trimmed.to_string()
	}
}
