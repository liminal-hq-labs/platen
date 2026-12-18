// What a preset holds, and how it reads and writes as TOML.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A [`Preset`] is the person's scan settings without anything that belongs to one scanner: no device options, no scan
//! area, no per-selection adjustments (PLT-300). Every field has a default and unknown keys are ignored, so a file from an
//! older or newer Platen still loads (PLT-150's rule); `version` is written for the day the layout changes.

use platen_core::{AdjustDefaults, Adjustments, ColourMode};
use serde::{Deserialize, Serialize};

use crate::msg::Kind;
use crate::settings::form::{Form, Format, SizeChoice, SourceLabel};

/// The file layout's version.
pub const VERSION: u32 = 1;

/// The kind of source a preset asks for: a scanner may offer several of one kind, so a preset names the kind only.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceWord {
	/// The glass.
	Flatbed,
	/// The document feeder.
	Feeder,
	/// The transparency unit.
	Transparency,
}

impl SourceWord {
	/// The source dropdown entry label this word asks for.
	pub fn label(self) -> SourceLabel {
		match self {
			SourceWord::Flatbed => SourceLabel::Flatbed,
			SourceWord::Feeder => SourceLabel::Feeder,
			SourceWord::Transparency => SourceLabel::Transparency,
		}
	}
}

/// The default-scope adjustments as a file holds them: its own type so each key may be missing.
#[derive(Copy, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AdjustSaved {
	/// Whether new selections start with Auto on.
	pub auto: bool,
	/// The values every selection starts from, including the six corrections.
	pub values: Adjustments,
}

impl From<AdjustDefaults> for AdjustSaved {
	fn from(defaults: AdjustDefaults) -> AdjustSaved {
		AdjustSaved {
			auto: defaults.auto,
			values: defaults.values,
		}
	}
}

impl From<AdjustSaved> for AdjustDefaults {
	fn from(saved: AdjustSaved) -> AdjustDefaults {
		AdjustDefaults {
			auto: saved.auto,
			values: saved.values,
		}
	}
}

/// A named set of settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preset {
	/// The layout version.
	pub version: u32,
	/// The name the person gave it.
	pub name: String,
	/// The scanner it was made on, as a note only: a preset applies to any scanner.
	pub made_on: Option<String>,
	/// Photo or Document.
	pub kind: Kind,
	/// The kind of source; `None` leaves the source alone.
	pub source: Option<SourceWord>,
	/// Scan both sides of a feeder.
	pub duplex: bool,
	/// The colour mode: `colour`, `grey`, `lineart` or the device's own string; `None` leaves it alone.
	pub mode: Option<String>,
	/// Bits per channel.
	pub depth: u8,
	/// Resolution in dpi.
	pub resolution: u32,
	/// The Size dropdown's choice.
	pub size: SizeChoice,
	/// Landscape, for a paper size.
	pub landscape: bool,
	/// The output rotation, as a position in 0, 90, 180, 270.
	pub rotate: usize,
	/// Straighten.
	pub straighten: bool,
	/// Embed the colour profile.
	pub embed: bool,
	/// The format.
	pub format: Format,
	/// JPEG quality.
	pub quality: u8,
	/// The position in the format's compression list.
	pub compression: usize,
	/// The file name template.
	pub template: String,
	/// The destination folder, only when the person ticked "Include the destination folder".
	pub destination: Option<String>,
	/// The default-scope adjustments; `None` leaves the kind's own.
	pub adjust: Option<AdjustSaved>,
}

#[allow(clippy::derivable_impls)] // the defaults are the form's, not each field's own
impl Default for Preset {
	fn default() -> Preset {
		// A key a file leaves out means "leave that alone", so the defaults ask for nothing the form did not have.
		Preset {
			adjust: None,
			..Preset::from_form(&Form::new(), "", false)
		}
	}
}

/// A colour mode as a file holds it.
pub fn mode_text(mode: &ColourMode) -> String {
	match mode {
		ColourMode::Colour => "colour".into(),
		ColourMode::Grey => "grey".into(),
		ColourMode::Lineart => "lineart".into(),
		ColourMode::Other(label) => format!("other:{label}"),
	}
}

/// The colour mode a file's text means.
pub fn mode_from(text: &str) -> ColourMode {
	match text {
		"colour" => ColourMode::Colour,
		"grey" => ColourMode::Grey,
		"lineart" => ColourMode::Lineart,
		other => ColourMode::Other(other.strip_prefix("other:").unwrap_or(other).to_string()),
	}
}

impl Preset {
	/// The settings `form` holds now, named `name`. The destination goes in only when `with_destination`.
	pub fn from_form(form: &Form, name: &str, with_destination: bool) -> Preset {
		use platen_core::SourceKind;
		let source = form.source().and_then(|source| match source.kind {
			SourceKind::Flatbed => Some(SourceWord::Flatbed),
			SourceKind::Feeder | SourceKind::FeederDuplex => Some(SourceWord::Feeder),
			SourceKind::Transparency => Some(SourceWord::Transparency),
			SourceKind::Other => None,
		});
		Preset {
			version: VERSION,
			name: name.to_string(),
			made_on: None,
			kind: form.kind,
			source,
			duplex: form.duplex(),
			mode: form.caps.as_ref().map(|_| mode_text(&form.settings.mode)),
			depth: form.settings.depth,
			resolution: form.settings.resolution,
			// A hand-drawn area belongs to one scan, not to a preset.
			size: match &form.size {
				SizeChoice::Custom => SizeChoice::Automatic,
				other => other.clone(),
			},
			landscape: form.landscape,
			rotate: form.rotate,
			straighten: form.straighten,
			embed: form.embed,
			format: form.format,
			quality: form.quality,
			compression: form.compression,
			template: form.template.clone(),
			destination: with_destination.then(|| form.folder.clone()),
			adjust: Some(form.settings.adjust_defaults.into()),
		}
	}

	/// Whether two presets ask for the same settings (the name and the note do not count).
	pub fn same_settings(&self, other: &Preset) -> bool {
		let strip = |preset: &Preset| Preset {
			name: String::new(),
			made_on: None,
			..preset.clone()
		};
		strip(self) == strip(other)
	}

	/// The text of the file.
	pub fn to_toml(&self) -> Result<String, String> {
		toml::to_string_pretty(self).map_err(|error| error.to_string())
	}

	/// A preset from a file's text.
	pub fn from_toml(text: &str) -> Result<Preset, String> {
		toml::from_str(text).map_err(|error| error.to_string())
	}
}
