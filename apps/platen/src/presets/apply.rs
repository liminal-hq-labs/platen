// Applying a preset to the scanner that is open, and saying what did not fit.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A preset made on one scanner meets another that may lack a source, both-sides scanning, a colour mode or a resolution
//! (PLT-301). The rule: a setting the scanner does not offer at all is **skipped** (left as it was) and a number the
//! scanner offers only near is **changed** to the nearest value it has. Both are listed in the [`Outcome`] for the toast and
//! the note under the Preset row, so nothing is dropped silently.

use platen_backend::BackendCommand;
use platen_core::ColourMode;

use super::preset::{Preset, SourceWord, mode_from};
use crate::i18n::{keys, t, ui};
use crate::msg::Kind;
use crate::settings::adjust;
use crate::settings::form::{Form, Format, SizeChoice, Touched};

/// A setting a preset can ask for.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum What {
	/// The kind of source.
	Source,
	/// Scan both sides.
	Duplex,
	/// The colour mode.
	Colour,
	/// The bit depth.
	Depth,
	/// The resolution.
	Resolution,
	/// The size.
	Size,
	/// The file format.
	Format,
}

/// A setting the scanner does not offer, left as it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skip {
	/// Which setting.
	pub what: What,
	/// What the preset asked for, as it reads on screen ("Document feeder"); empty when the name says it all.
	pub wanted: String,
}

/// A value the scanner offers only near, changed to the nearest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
	/// Which setting.
	pub what: What,
	/// What the preset asked for.
	pub from: String,
	/// What it became.
	pub to: String,
}

/// What applying a preset did beyond setting what it asked for.
#[derive(Clone, Debug, Default)]
pub struct Outcome {
	/// Settings the scanner does not offer.
	pub skipped: Vec<Skip>,
	/// Values moved to the nearest the scanner offers.
	pub changed: Vec<Change>,
	/// What the scanner must be told (a new source or mode).
	pub commands: Vec<BackendCommand>,
}

impl Outcome {
	/// Whether the preset fitted exactly.
	pub fn exact(&self) -> bool {
		self.skipped.is_empty() && self.changed.is_empty()
	}

	/// The changed settings as one line.
	pub fn changed_text(&self) -> String {
		join(self.changed.iter().map(|change| {
			t(keys::PLATEN_PRESETS_CHANGED_ITEM)
				.arg("setting", setting_text(change.what, ""))
				.arg("from", &change.from)
				.arg("to", &change.to)
				.resolve()
		}))
	}

	/// The toast: "Applied 'Office pages'. 2 settings were skipped." The detail is in the note under the Preset row.
	pub fn toast(&self, name: &str) -> String {
		let mut text = t(if self.exact() {
			keys::PLATEN_PRESETS_APPLIED
		} else {
			keys::PLATEN_PRESETS_APPLIED_LEAD
		})
		.arg("name", name)
		.resolve();
		let skipped = self.skipped.len();
		if skipped > 0 {
			text.push(' ');
			text.push_str(&count_text(
				skipped,
				keys::PLATEN_PRESETS_TOAST_SKIPPED_ONE,
				keys::PLATEN_PRESETS_TOAST_SKIPPED_MANY,
			));
		}
		let changed = self.changed.len();
		if changed > 0 {
			text.push(' ');
			text.push_str(&count_text(
				changed,
				keys::PLATEN_PRESETS_TOAST_CHANGED_ONE,
				keys::PLATEN_PRESETS_TOAST_CHANGED_MANY,
			));
		}
		text
	}

	/// The note under the Preset row, made from the lists: "This scanner has no document feeder or two-sided scanning, so
	/// those were left as they were." and, for values moved to the nearest, which ones. `None` when the preset fitted.
	pub fn note(&self) -> Option<String> {
		let mut parts = Vec::new();
		if !self.skipped.is_empty() {
			parts.push(
				t(if self.skipped.len() == 1 {
					keys::PLATEN_PRESETS_NOTE_SKIPPED_ONE
				} else {
					keys::PLATEN_PRESETS_NOTE_SKIPPED
				})
				.arg("list", or_list(self.skipped.iter().map(lacks_text)))
				.resolve(),
			);
		}
		if !self.changed.is_empty() {
			parts.push(
				t(keys::PLATEN_PRESETS_NOTE_CHANGED)
					.arg("changed", self.changed_text())
					.resolve(),
			);
		}
		(!parts.is_empty()).then(|| parts.join(" "))
	}
}

/// "1 setting was skipped." or "3 settings were skipped.", from the two catalogue keys.
fn count_text(count: usize, one: crate::i18n::Key, many: crate::i18n::Key) -> String {
	if count == 1 {
		t(one).resolve()
	} else {
		t(many).arg("count", count).resolve()
	}
}

/// What the scanner lacks, as the note's list names it: "document feeder", "two-sided scanning".
fn lacks_text(skip: &Skip) -> String {
	let (key, wanted) = match skip.what {
		What::Source => (keys::PLATEN_PRESETS_LACKS_SOURCE, true),
		What::Duplex => (keys::PLATEN_PRESETS_LACKS_DUPLEX, false),
		What::Colour => (keys::PLATEN_PRESETS_LACKS_COLOUR, true),
		What::Size => (keys::PLATEN_PRESETS_LACKS_SIZE, true),
		What::Depth => (keys::PLATEN_PRESETS_LACKS_DEPTH, false),
		What::Resolution => (keys::PLATEN_PRESETS_LACKS_RESOLUTION, false),
		What::Format => (keys::PLATEN_PRESETS_LACKS_FORMAT, false),
	};
	let text = t(key);
	if wanted {
		// The wanted value reads as a name on screen ("Document feeder"); inside a sentence it is lower case.
		text.arg("wanted", skip.wanted.to_lowercase()).resolve()
	} else {
		text.resolve()
	}
}

/// "a", "a or b", "a, b or c".
fn or_list(items: impl Iterator<Item = String>) -> String {
	let items: Vec<String> = items.collect();
	match items.split_last() {
		None => String::new(),
		Some((last, [])) => last.clone(),
		Some((last, rest)) => format!(
			"{}{}{}",
			rest.join(&t(keys::PLATEN_PRESETS_LIST_SEPARATOR_PLAIN).resolve()),
			t(keys::PLATEN_PRESETS_LIST_OR).resolve(),
			last
		),
	}
}

fn join(items: impl Iterator<Item = String>) -> String {
	items
		.collect::<Vec<_>>()
		.join(&t(keys::PLATEN_PRESETS_LIST_SEPARATOR).resolve())
}

/// A setting's name as the note says it; `value` follows for the settings that have one worth naming.
fn setting_text(what: What, value: &str) -> String {
	let (key, with_value) = match what {
		What::Source => (keys::PLATEN_PRESETS_SETTING_SOURCE, true),
		What::Duplex => (keys::PLATEN_PRESETS_SETTING_DUPLEX, false),
		What::Colour => (keys::PLATEN_PRESETS_SETTING_COLOUR, true),
		What::Depth => (keys::PLATEN_PRESETS_SETTING_DEPTH, false),
		What::Resolution => (keys::PLATEN_PRESETS_SETTING_RESOLUTION, false),
		What::Size => (keys::PLATEN_PRESETS_SETTING_SIZE, true),
		What::Format => (keys::PLATEN_PRESETS_SETTING_FORMAT, false),
	};
	if with_value && !value.is_empty() {
		t(keys::PLATEN_PRESETS_SETTING_WITH_VALUE)
			.arg("setting", t(key).resolve())
			.arg("value", value)
			.resolve()
	} else {
		t(key).resolve()
	}
}

fn source_name(word: SourceWord) -> String {
	ui(match word {
		SourceWord::Flatbed => keys::PLATEN_SCAN_SOURCE_FLATBED,
		SourceWord::Feeder => keys::PLATEN_SCAN_SOURCE_FEEDER,
		SourceWord::Transparency => keys::PLATEN_SCAN_SOURCE_TRANSPARENCY,
	})
	.resolve()
}

fn dpi(value: u32) -> String {
	t(keys::PLATEN_SCAN_RESOLUTION_VALUE)
		.arg("dpi", value)
		.resolve()
}

fn depth_name(bits: u8) -> String {
	t(keys::PLATEN_PRESETS_BITS).arg("bits", bits).resolve()
}

fn format_name(format: Format) -> String {
	ui(match format {
		Format::Jpeg => keys::PLATEN_OUTPUT_FORMAT_JPEG,
		Format::Png => keys::PLATEN_OUTPUT_FORMAT_PNG,
		Format::Tiff => keys::PLATEN_OUTPUT_FORMAT_TIFF,
		Format::Pdf => keys::PLATEN_OUTPUT_FORMAT_PDF,
	})
	.resolve()
}

fn size_name(size: &SizeChoice) -> String {
	match size {
		SizeChoice::Automatic => ui(keys::PLATEN_AREA_SIZE_AUTOMATIC).resolve(),
		SizeChoice::WholeGlass => ui(keys::PLATEN_AREA_SIZE_WHOLE_GLASS).resolve(),
		SizeChoice::Custom => ui(keys::PLATEN_AREA_SIZE_CUSTOM).resolve(),
		SizeChoice::Paper(key) => key.to_uppercase(),
	}
}

fn mode_name(mode: &ColourMode) -> String {
	crate::view::options::mode_label(mode, false).resolve()
}

/// What "Photo defaults" and "Document defaults" do: the kind's own settings, with nothing kept from the hand.
pub fn apply_defaults(form: &mut Form, kind: Kind) -> Vec<BackendCommand> {
	form.touched.clear();
	form.apply_kind(kind)
}

impl Preset {
	/// Puts this preset into `form` as far as the open scanner allows. Starts from the kind's own defaults (so what the
	/// preset leaves out is what Photo or Document would have), then lays each setting over them.
	pub fn apply(&self, form: &mut Form) -> Outcome {
		let mut out = Outcome::default();
		out.commands.extend(apply_defaults(form, self.kind));
		form.settings.adjust_defaults = self
			.adjust
			.map_or_else(|| adjust::kind_defaults(self.kind), Into::into);
		// Source first: the resolutions and depths on offer follow it.
		let mut source_ok = true;
		if let Some(word) = self.source {
			let entries = form.source_entries();
			match entries.iter().position(|entry| entry.label == word.label()) {
				Some(index) => {
					if index != form.source_entry() {
						out.commands.extend(form.select_source_entry(index));
					}
				}
				None => {
					source_ok = false;
					out.skipped.push(Skip {
						what: What::Source,
						wanted: source_name(word),
					});
				}
			}
		}
		// Both sides: only a feeder that has both a one-side and a both-sides source can do it.
		if source_ok && form.duplex_choice() {
			if form.duplex() != self.duplex {
				out.commands.extend(form.set_duplex(self.duplex));
			}
		} else if self.duplex {
			out.skipped.push(Skip {
				what: What::Duplex,
				wanted: String::new(),
			});
		}
		if let Some(text) = &self.mode {
			let mode = mode_from(text);
			match form.modes().iter().position(|have| *have == mode) {
				Some(index) => {
					if index != form.mode_index() {
						out.commands.extend(form.select_mode(index));
					}
					form.touched.insert(Touched::Mode);
				}
				None => out.skipped.push(Skip {
					what: What::Colour,
					wanted: mode_name(&mode),
				}),
			}
		}
		let nearest = form
			.depths()
			.into_iter()
			.min_by_key(|have| (i32::from(*have) - i32::from(self.depth)).abs());
		if let Some(depth) = nearest {
			form.settings.depth = depth;
			if depth != self.depth {
				out.changed.push(Change {
					what: What::Depth,
					from: depth_name(self.depth),
					to: depth_name(depth),
				});
			}
		}
		form.set_resolution(self.resolution);
		form.custom_resolution =
			form.resolution_is_range() && !form.resolutions().contains(&form.settings.resolution);
		if form.settings.resolution != self.resolution {
			out.changed.push(Change {
				what: What::Resolution,
				from: dpi(self.resolution),
				to: dpi(form.settings.resolution),
			});
		}
		match form
			.size_choices()
			.iter()
			.position(|choice| *choice == self.size)
		{
			Some(index) => {
				form.select_size(index);
				if matches!(self.size, SizeChoice::Paper(_)) {
					form.set_landscape(self.landscape);
				}
			}
			None => out.skipped.push(Skip {
				what: What::Size,
				wanted: size_name(&self.size),
			}),
		}
		form.rotate = self.rotate.min(3);
		form.set_straighten(self.straighten);
		form.embed = self.embed;
		if form.format_enabled(self.format) {
			form.select_format(self.format.index());
			form.quality = self.quality.clamp(1, 100);
			form.compression = self
				.compression
				.min(self.format.compressions().saturating_sub(1));
		} else {
			// The scan's depth cannot be held by the format: the form keeps the format it fitted.
			out.changed.push(Change {
				what: What::Format,
				from: format_name(self.format),
				to: format_name(form.format),
			});
		}
		if !self.template.trim().is_empty() {
			form.template.clone_from(&self.template);
		}
		if let Some(folder) = self.destination.as_deref().filter(|f| !f.trim().is_empty()) {
			form.set_folder(folder.to_string());
			form.remember_folder();
		}
		form.refit();
		out
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn skipped(what: What, wanted: &str) -> Skip {
		Skip {
			what,
			wanted: wanted.into(),
		}
	}

	#[test]
	fn the_toast_counts_and_the_note_names_what_was_skipped() {
		crate::i18n::set_locale("en-CA");
		let outcome = Outcome {
			skipped: vec![
				skipped(What::Source, "Document feeder"),
				skipped(What::Duplex, ""),
			],
			..Outcome::default()
		};
		assert_eq!(
			outcome.toast("Office pages"),
			"Applied 'Office pages'. 2 settings were skipped."
		);
		assert_eq!(
			outcome.note().as_deref(),
			Some(
				"This scanner has no document feeder or two-sided scanning, so those were left as they were."
			)
		);
		let three = Outcome {
			skipped: vec![
				skipped(What::Source, "Film adapter"),
				skipped(What::Duplex, ""),
				skipped(What::Colour, "Greyscale"),
			],
			..Outcome::default()
		};
		assert_eq!(
			three.note().as_deref(),
			Some(
				"This scanner has no film adapter, two-sided scanning or greyscale mode, so those were left as they were."
			)
		);
		assert_eq!(Outcome::default().note(), None);
		assert_eq!(Outcome::default().toast("Plain"), "Applied 'Plain'.");
	}
}
