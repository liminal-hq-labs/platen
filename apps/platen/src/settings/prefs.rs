// The app's own preferences: `preferences.toml` under the config folder (PLT-150).
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! What Preferences keeps (`docs/ui.md`, "Preferences"): the theme, the default destination folder, the units and the
//! default format. One small file beside the per-scanner ones, written atomically like them. Every field has a default, so
//! a file from an older or newer Platen still loads, and a file that cannot be read is renamed aside (`.bad`) and the
//! defaults are used.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::form::{Form, Format, Units};
use super::persist::{self, Problem};
use crate::theme::ThemeChoice;

/// The file layout's version.
/// Version 2 renamed the themes: before it `dark` was Afterglow and `violet` was Afterglow Dark (WP-PLT-27).
const VERSION: u32 = 2;

/// The file in the config folder.
pub fn file(dir: &Path) -> PathBuf {
	dir.join("preferences.toml")
}

/// What the Preferences dialog edits.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
	/// The layout version.
	pub version: u32,
	/// The theme.
	pub theme: ThemeChoice,
	/// The default destination folder, as the person wrote it; `None` is the XDG Pictures folder with `Scans` under it.
	pub folder: Option<String>,
	/// The unit of the Area fields.
	pub units: Units,
	/// The format a new scanner starts with.
	pub format: Format,
}

impl Default for Preferences {
	fn default() -> Preferences {
		Preferences {
			version: VERSION,
			theme: ThemeChoice::System,
			folder: None,
			units: Units::Mm,
			format: Format::Jpeg,
		}
	}
}

impl Preferences {
	/// The default folder: the one written, else the XDG one.
	pub fn folder_or_default(&self) -> String {
		self.folder
			.as_deref()
			.map(str::trim)
			.filter(|folder| !folder.is_empty())
			.map_or_else(super::naming::default_folder, str::to_string)
	}

	/// Puts the preferences into `form`: the default folder (and the folder in use, while it is still the old default),
	/// the units and the format. A format the chosen depth cannot hold waits for a shallower scan.
	pub fn apply(&self, form: &mut Form) {
		let folder = self.folder_or_default();
		if form.folder == form.default_folder {
			form.folder.clone_from(&folder);
			if let Some(first) = form.recent.first_mut()
				&& *first == form.default_folder
			{
				first.clone_from(&folder);
			}
		}
		form.default_folder = folder;
		form.units = self.units;
		if form.format_enabled(self.format) {
			form.format = self.format;
			form.compression = 0;
		}
	}
}

/// Reads the preferences. A first run has none (the defaults, no problem); a file that does not parse is renamed aside and
/// reported with the defaults.
pub fn load(dir: &Path) -> (Preferences, Option<Problem>) {
	let path = file(dir);
	let text = match fs::read_to_string(&path) {
		Ok(text) => text,
		Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
			return (Preferences::default(), None);
		}
		Err(error) => return (Preferences::default(), Some(Problem::Io(error))),
	};
	match parse(&text) {
		Some(prefs) => (prefs, None),
		None => {
			let problem = match persist::set_aside(&path) {
				Ok(aside) => Problem::SetAside(aside),
				Err(error) => Problem::Io(error),
			};
			(Preferences::default(), Some(problem))
		}
	}
}

/// Reads the file's text, bringing a version 1 theme word to its new meaning.
fn parse(text: &str) -> Option<Preferences> {
	let mut table: toml::Table = text.parse().ok()?;
	let old = table
		.get("version")
		.and_then(toml::Value::as_integer)
		.is_none_or(|version| version < 2);
	if old && let Some(toml::Value::String(word)) = table.get_mut("theme") {
		match word.as_str() {
			"dark" => *word = "afterglow".to_string(),
			"violet" => *word = "dark".to_string(),
			_ => {}
		}
	}
	table.insert("version".into(), toml::Value::Integer(i64::from(VERSION)));
	table.try_into().ok()
}

/// Writes the preferences atomically.
pub fn save(dir: &Path, prefs: &Preferences) -> std::io::Result<()> {
	let text =
		toml::to_string_pretty(prefs).map_err(|error| std::io::Error::other(error.to_string()))?;
	persist::write_atomic(&file(dir), &text)
}
