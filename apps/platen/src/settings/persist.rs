// Per-scanner settings files: `scanners/<slug>.toml` under the app's config folder (PLT-17).
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Saving and loading what the column holds, one file per scanner. The file is keyed by a stable identity (the maker and
//! the model, never the connection, which changes between runs), written atomically (a temporary file in the same folder,
//! then a rename), re-validated against the scanner when it is loaded (a value from one scanner is never forced on
//! another), and a file that cannot be read is renamed aside so the next save does not overwrite the evidence.

use std::collections::BTreeSet;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use platen_backend::DeviceInfo;
use platen_core::{ColourMode, OptionId, OptionValue, Rect};
use serde::{Deserialize, Serialize};

use super::form::{Form, Format, SizeChoice, Touched, Units};
use crate::msg::Kind;

/// The file layout's version, so a later change can still read an older file.
const VERSION: u32 = 1;

/// A stable file name for a scanner: its maker and model, lowercase, with every run of other characters as one hyphen. Two
/// SANE backends name one scanner differently (`epsonds` says "EPSON" and "Perfection V600 Photo", `airscan` may repeat the
/// maker inside the model or add "Series"), so the maker is dropped from the front of the model, a trailing "Series" is
/// dropped and the placeholder maker `Noname` counts as none. A replugged scanner, or the same one through another backend,
/// then finds its settings (PLT-191). The device id is never part of the name: it changes with the port.
pub fn slug(info: &DeviceInfo) -> String {
	let vendor = info.vendor.trim();
	let vendor = if vendor.eq_ignore_ascii_case("noname") || vendor.eq_ignore_ascii_case("unknown")
	{
		""
	} else {
		vendor
	};
	let mut model = info.model.trim();
	if !vendor.is_empty()
		&& model.len() > vendor.len()
		&& model.is_char_boundary(vendor.len())
		&& model[..vendor.len()].eq_ignore_ascii_case(vendor)
		&& !model[vendor.len()..].starts_with(|c: char| c.is_alphanumeric())
	{
		model = model[vendor.len()..].trim_start_matches(|c: char| !c.is_alphanumeric());
	}
	if model.len() > 6 && model.is_char_boundary(model.len() - 6) {
		let (head, tail) = model.split_at(model.len() - 6);
		if tail.eq_ignore_ascii_case("series") && head.ends_with(|c: char| !c.is_alphanumeric()) {
			model = head;
		}
	}
	let mut out = String::new();
	for c in format!("{vendor} {model}").chars() {
		if c.is_alphanumeric() {
			out.extend(c.to_lowercase());
		} else if !out.is_empty() && !out.ends_with('-') {
			out.push('-');
		}
	}
	let slug = out.trim_end_matches('-').to_string();
	if slug.is_empty() {
		"scanner".to_string()
	} else {
		slug
	}
}

/// The folder Platen keeps its files in: `$XDG_CONFIG_HOME/platen`, else `~/.config/platen`.
pub fn default_config_dir() -> Option<PathBuf> {
	let base = std::env::var_os("XDG_CONFIG_HOME")
		.filter(|value| !value.is_empty())
		.map(PathBuf::from)
		.or_else(|| std::env::var_os("HOME").map(|home| Path::new(&home).join(".config")))?;
	Some(base.join("platen"))
}

/// The file for a scanner.
pub fn file(dir: &Path, slug: &str) -> PathBuf {
	dir.join("scanners").join(format!("{slug}.toml"))
}

/// The file that remembers which scanner was used last.
pub fn last_file(dir: &Path) -> PathBuf {
	dir.join("last-scanner.toml")
}

/// A value of a device option as the file holds it. TOML keeps integers and floats apart, so an untagged enum round-trips.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
enum Value {
	Bool(bool),
	Int(i64),
	Number(f64),
	Text(String),
}

impl From<&OptionValue> for Value {
	fn from(value: &OptionValue) -> Value {
		match value {
			OptionValue::Bool(v) => Value::Bool(*v),
			OptionValue::Int(v) => Value::Int(*v),
			OptionValue::Number(v) => Value::Number(*v),
			OptionValue::Text(v) => Value::Text(v.clone()),
		}
	}
}

impl From<Value> for OptionValue {
	fn from(value: Value) -> OptionValue {
		match value {
			Value::Bool(v) => OptionValue::Bool(v),
			Value::Int(v) => OptionValue::Int(v),
			Value::Number(v) => OptionValue::Number(v),
			Value::Text(v) => OptionValue::Text(v),
		}
	}
}

/// What one scanner's file holds. Every field has a default, so a file from an older or newer Platen still loads.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
	/// The layout version.
	version: u32,
	/// Photo or Document.
	kind: Kind,
	/// The source, by the device's own string.
	source: Option<String>,
	/// The mode: `colour`, `grey`, `lineart` or the device's own string.
	mode: Option<String>,
	/// Bits per channel.
	depth: u8,
	/// Resolution in dpi.
	resolution: u32,
	/// The size choice.
	size: SizeChoice,
	/// Landscape.
	landscape: bool,
	/// The scan area as x, y, width, height in millimetres.
	area: Option<[f64; 4]>,
	/// The unit of the Area fields.
	units: Units,
	/// Lock proportions.
	lock: bool,
	/// Rotation position.
	rotate: usize,
	/// Straighten.
	straighten: bool,
	/// Embed the colour profile.
	embed: bool,
	/// Open the folder after scanning.
	open_after: bool,
	/// Feeder: skip blank pages.
	skip_blank: bool,
	/// Feeder: all pages in one file.
	one_file: bool,
	/// The format.
	format: Format,
	/// JPEG quality.
	quality: u8,
	/// Compression position.
	compression: usize,
	/// The file name template.
	template: String,
	/// Counter digits.
	digits: usize,
	/// Next number.
	counter: u32,
	/// The folder.
	folder: Option<String>,
	/// Recent folders.
	recent: Vec<String>,
	/// Settings changed by hand.
	touched: BTreeSet<Touched>,
	/// Device option values by id.
	options: std::collections::BTreeMap<String, Value>,
	/// Options whose Auto box is ticked.
	auto: Vec<String>,
	/// Whether the person keeps a custom resolution field open.
	custom_resolution: bool,
	/// The default-scope adjustments; a file from before they were kept has none and takes the kind's own.
	adjust: Option<crate::presets::AdjustSaved>,
}

impl Default for Saved {
	fn default() -> Saved {
		let form = Form::new();
		Saved {
			adjust: None,
			..Saved::from_form(&form)
		}
	}
}

fn mode_text(mode: &ColourMode) -> String {
	match mode {
		ColourMode::Colour => "colour".into(),
		ColourMode::Grey => "grey".into(),
		ColourMode::Lineart => "lineart".into(),
		ColourMode::Other(label) => format!("other:{label}"),
	}
}

fn mode_from(text: &str) -> ColourMode {
	match text {
		"colour" => ColourMode::Colour,
		"grey" => ColourMode::Grey,
		"lineart" => ColourMode::Lineart,
		other => ColourMode::Other(other.strip_prefix("other:").unwrap_or(other).to_string()),
	}
}

impl Saved {
	/// What `form` holds, as a file keeps it.
	pub fn from_form(form: &Form) -> Saved {
		let area = form.settings.area;
		Saved {
			version: VERSION,
			kind: form.kind,
			source: form.source().map(|source| source.device_value.clone()),
			mode: form.caps.as_ref().map(|_| mode_text(&form.settings.mode)),
			depth: form.settings.depth,
			resolution: form.settings.resolution,
			size: form.size.clone(),
			landscape: form.landscape,
			area: Some([area.x, area.y, area.w, area.h]),
			units: form.units,
			lock: form.lock,
			rotate: form.rotate,
			straighten: form.straighten,
			embed: form.embed,
			open_after: form.open_after,
			skip_blank: form.skip_blank,
			one_file: form.one_file,
			format: form.format,
			quality: form.quality,
			compression: form.compression,
			template: form.template.clone(),
			digits: form.digits,
			counter: form.counter,
			folder: Some(form.folder.clone()),
			recent: form.recent.clone(),
			touched: form.touched.clone(),
			options: form
				.settings
				.options
				.iter()
				.map(|(id, value)| (id.as_str().to_string(), Value::from(value)))
				.collect(),
			auto: form
				.auto_options
				.iter()
				.map(|id| id.as_str().to_string())
				.collect(),
			custom_resolution: form.custom_resolution,
			adjust: Some(form.settings.adjust_defaults.into()),
		}
	}

	/// Puts the saved values into `form`, which has just opened its scanner, and fits them to it. Returns whether anything
	/// had to change to fit (the person is told).
	pub fn apply(self, form: &mut Form) -> bool {
		form.kind = self.kind;
		form.settings.adjust_defaults = self
			.adjust
			.map_or_else(|| super::adjust::kind_defaults(self.kind), Into::into);
		if let Some(device_value) = &self.source
			&& let Some(caps) = &form.caps
			&& let Some(index) = caps
				.sources
				.iter()
				.position(|source| source.device_value == *device_value)
		{
			form.source_index = index;
			// The settings' own record of the source follows at once: left behind, the refit below would see it move and the
			// person would be told that saved values "were changed to fit" when they were not.
			form.settings.source = form
				.source()
				.map_or(form.settings.source, |source| source.kind);
		}
		if let Some(mode) = &self.mode {
			form.settings.mode = mode_from(mode);
		}
		form.settings.depth = self.depth;
		form.settings.resolution = self.resolution;
		form.size = self.size;
		form.landscape = self.landscape;
		if let Some([x, y, w, h]) = self.area {
			form.settings.area = Rect::new(x, y, w, h);
		}
		form.units = self.units;
		form.lock = self.lock;
		form.rotate = self.rotate.min(3);
		form.straighten = self.straighten;
		form.embed = self.embed;
		form.open_after = self.open_after;
		form.skip_blank = self.skip_blank;
		form.one_file = self.one_file;
		form.format = self.format;
		form.quality = self.quality.clamp(1, 100);
		form.compression = self.compression;
		if !self.template.trim().is_empty() {
			form.template = self.template;
		}
		form.digits = self.digits.clamp(2, 6);
		form.counter = self.counter.max(1);
		if let Some(folder) = self.folder.filter(|f| !f.trim().is_empty()) {
			form.folder = folder;
		}
		if !self.recent.is_empty() {
			form.recent = self.recent;
		}
		form.touched = self.touched;
		form.custom_resolution = self.custom_resolution;
		form.settings.options = self
			.options
			.into_iter()
			.map(|(id, value)| (OptionId::from(id.as_str()), OptionValue::from(value)))
			.collect();
		form.auto_options = self
			.auto
			.iter()
			.map(|id| OptionId::from(id.as_str()))
			.collect();
		let wanted = (form.settings.clone(), form.size.clone(), form.format);
		form.refit();
		wanted != (form.settings.clone(), form.size.clone(), form.format)
	}
}

/// A problem reading or writing a file.
#[derive(Debug)]
pub enum Problem {
	/// The file is not there (a first run, not an error).
	Missing,
	/// The file could not be parsed; it was renamed to this path so it is not lost.
	SetAside(PathBuf),
	/// Reading or writing failed.
	Io(std::io::Error),
}

/// Reads `path`. A file that does not parse is renamed to `<name>.bad` (then `.bad2`, and so on) and reported.
pub fn load(path: &Path) -> Result<Saved, Problem> {
	let text = match fs::read_to_string(path) {
		Ok(text) => text,
		Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Err(Problem::Missing),
		Err(error) => return Err(Problem::Io(error)),
	};
	match toml::from_str::<Saved>(&text) {
		Ok(saved) => Ok(saved),
		Err(_) => {
			let aside = set_aside(path).map_err(Problem::Io)?;
			Err(Problem::SetAside(aside))
		}
	}
}

/// Renames a file that cannot be read to a free `.bad` name beside it.
pub(crate) fn set_aside(path: &Path) -> std::io::Result<PathBuf> {
	let mut n = 1;
	loop {
		let suffix = if n == 1 {
			"bad".to_string()
		} else {
			format!("bad{n}")
		};
		let aside = path.with_extension(format!("toml.{suffix}"));
		if !aside.exists() {
			fs::rename(path, &aside)?;
			return Ok(aside);
		}
		n += 1;
	}
}

/// Writes `text` to `path` atomically: a temporary file beside it, synced, then renamed over it.
pub fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
	if let Some(parent) = path.parent() {
		fs::create_dir_all(parent)?;
	}
	let temporary = path.with_extension("toml.tmp");
	{
		let mut file = fs::File::create(&temporary)?;
		file.write_all(text.as_bytes())?;
		file.sync_all()?;
	}
	fs::rename(&temporary, path)
}

/// Saves `form` to `path`.
pub fn save(path: &Path, form: &Form) -> std::io::Result<()> {
	let text = toml::to_string_pretty(&Saved::from_form(form))
		.map_err(|error| std::io::Error::other(error.to_string()))?;
	write_atomic(path, &text)
}

/// The slug of the scanner used last, if the file is there and readable.
pub fn read_last(dir: &Path) -> Option<String> {
	#[derive(Deserialize)]
	struct Last {
		scanner: String,
	}
	let text = fs::read_to_string(last_file(dir)).ok()?;
	toml::from_str::<Last>(&text).ok().map(|last| last.scanner)
}

/// Remembers the scanner used last.
pub fn write_last(dir: &Path, slug: &str) -> std::io::Result<()> {
	write_atomic(&last_file(dir), &format!("scanner = {slug:?}\n"))
}
