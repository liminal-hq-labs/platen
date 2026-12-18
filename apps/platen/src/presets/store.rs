// Presets on disk: `presets/<name>.toml` under the config folder, and the global "last used" file.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! One small TOML file per preset, written atomically like the per-scanner files, so a person can read, copy or delete one
//! by hand. The file name is made from the preset's name; the name itself is the `name` key inside, so any characters are
//! allowed in it. A file that does not parse is renamed aside (`.bad`) and the rest still load (PLT-302). Names are compared
//! without regard to case or the spaces at the ends.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::preset::Preset;
use crate::i18n::{keys, t};
use crate::settings::persist;

/// The folder holding the presets.
pub fn dir(config: &Path) -> PathBuf {
	config.join("presets")
}

/// The file the global last-used settings are kept in.
pub fn last_used_file(config: &Path) -> PathBuf {
	config.join("last-used.toml")
}

/// A file name stem from a preset's name: lowercase letters and digits, every other run one hyphen.
pub fn stem(name: &str) -> String {
	let mut out = String::new();
	for c in name.chars() {
		if c.is_alphanumeric() {
			out.extend(c.to_lowercase());
		} else if !out.is_empty() && !out.ends_with('-') {
			out.push('-');
		}
	}
	let out = out.trim_end_matches('-').to_string();
	if out.is_empty() {
		"preset".to_string()
	} else {
		out
	}
}

/// Whether two names are the same preset.
pub fn same(a: &str, b: &str) -> bool {
	a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// What is wrong with a name, if anything.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Check {
	/// Nothing: the name can be used.
	Ok,
	/// Nothing typed.
	Empty,
	/// It is the name of an entry the dropdown already has ("Last used", "Photo defaults"…).
	Reserved,
	/// Another preset has it (the name that has it, as written).
	Taken(String),
}

/// The entries the dropdown reserves, in the language showing.
fn reserved() -> Vec<String> {
	[
		keys::PLATEN_SCANNER_PRESET_LAST_USED,
		keys::PLATEN_SCANNER_PRESET_PHOTO,
		keys::PLATEN_SCANNER_PRESET_DOCUMENT,
		keys::PLATEN_SCANNER_PRESET_MANAGE,
	]
	.map(|key| t(key).resolve())
	.to_vec()
}

/// Checks `name` against the names in use. `editing` is the preset being renamed or replaced, which may keep its own name.
pub fn check(name: &str, names: &[String], editing: Option<&str>) -> Check {
	let name = name.trim();
	if name.is_empty() {
		return Check::Empty;
	}
	if reserved().iter().any(|word| same(word, name)) {
		return Check::Reserved;
	}
	match names
		.iter()
		.find(|have| same(have, name) && !editing.is_some_and(|own| same(own, have)))
	{
		Some(have) => Check::Taken(have.clone()),
		None => Check::Ok,
	}
}

/// A name for a copy of `name` that nothing uses: "Photos 600 copy", then "Photos 600 copy 2" and so on.
pub fn copy_name(name: &str, names: &[String]) -> String {
	let base = t(keys::PLATEN_PRESETS_COPY_NAME).arg("name", name.trim());
	let first = base.resolve();
	if !names.iter().any(|have| same(have, &first)) {
		return first;
	}
	(2..)
		.map(|n| {
			t(keys::PLATEN_PRESETS_COPY_NAME_N)
				.arg("name", name.trim())
				.arg("n", n)
				.resolve()
		})
		.find(|candidate| !names.iter().any(|have| same(have, candidate)))
		.unwrap_or(first)
}

/// Sorts names the way the lists show them: without regard to case.
pub fn sort(presets: &mut [Preset]) {
	presets.sort_by_key(|preset| preset.name.to_lowercase());
}

/// The presets in the config folder, sorted by name, and how many files could not be read (each was set aside).
pub fn load_all(config: &Path) -> (Vec<Preset>, usize) {
	let mut found = Vec::new();
	let mut set_aside = 0;
	let Ok(entries) = fs::read_dir(dir(config)) else {
		return (found, 0);
	};
	let mut paths: Vec<PathBuf> = entries
		.filter_map(Result::ok)
		.map(|entry| entry.path())
		.filter(|path| path.extension().is_some_and(|ext| ext == "toml"))
		.collect();
	paths.sort();
	for path in paths {
		match read(&path) {
			Some(preset) => found.push(preset),
			None => {
				set_aside += 1;
				let _ = persist::set_aside(&path);
			}
		}
	}
	// Two files may carry one name (copied by hand): the first wins and the other stays on disk untouched.
	let mut unique: Vec<Preset> = Vec::new();
	for preset in found {
		if !unique.iter().any(|have| same(&have.name, &preset.name)) {
			unique.push(preset);
		}
	}
	sort(&mut unique);
	(unique, set_aside)
}

/// One preset file. A file with no name takes its file's name.
fn read(path: &Path) -> Option<Preset> {
	let text = fs::read_to_string(path).ok()?;
	let mut preset = Preset::from_toml(&text).ok()?;
	if preset.name.trim().is_empty() {
		preset.name = path.file_stem()?.to_string_lossy().into_owned();
	}
	Some(preset)
}

/// The file `name` is kept in: the one that already holds a preset of that name, else the first free one.
fn path_for(config: &Path, name: &str) -> PathBuf {
	let folder = dir(config);
	let base = stem(name);
	for n in 1.. {
		let file = if n == 1 {
			format!("{base}.toml")
		} else {
			format!("{base}-{n}.toml")
		};
		let path = folder.join(file);
		match read(&path) {
			Some(have) if same(&have.name, name) => return path,
			Some(_) => {}
			None if !path.exists() => return path,
			None => {}
		}
	}
	unreachable!("an unused file name is always found")
}

/// Writes a preset (replacing one of the same name).
pub fn save(config: &Path, preset: &Preset) -> io::Result<()> {
	let text = preset.to_toml().map_err(io::Error::other)?;
	persist::write_atomic(&path_for(config, &preset.name), &text)
}

/// Removes the preset called `name`; one that is not there is not an error.
pub fn delete(config: &Path, name: &str) -> io::Result<()> {
	let path = path_for(config, name);
	match fs::remove_file(path) {
		Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
		_ => Ok(()),
	}
}

/// Gives the preset called `from` the name `to`.
pub fn rename(config: &Path, from: &Preset, to: &str) -> io::Result<Preset> {
	let mut renamed = from.clone();
	renamed.name = to.trim().to_string();
	delete(config, &from.name)?;
	save(config, &renamed)?;
	Ok(renamed)
}

/// Writes the global last-used settings.
pub fn save_last_used(config: &Path, preset: &Preset) -> io::Result<()> {
	let text = preset.to_toml().map_err(io::Error::other)?;
	persist::write_atomic(&last_used_file(config), &text)
}

/// The global last-used settings, when the file is there and readable. An unreadable one is set aside.
pub fn load_last_used(config: &Path) -> Option<Preset> {
	let path = last_used_file(config);
	let text = fs::read_to_string(&path).ok()?;
	match Preset::from_toml(&text) {
		Ok(preset) => Some(preset),
		Err(_) => {
			let _ = persist::set_aside(&path);
			None
		}
	}
}
