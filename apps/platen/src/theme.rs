// The theme choice and the optional colour override: follow the system, or one rung of the Afterglow ladder.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The theme choice (`docs/ui.md`, "Light and dark"; WP-PLT-27): follow the system (a dark desktop gets Afterglow Dark, a
//! light one Afterglow Light, `ThemeId::for_system`), or fix a rung of Lintel's ladder, lightest to darkest: Light,
//! Charcoal, Dark and Afterglow; Classic is opt-in. Also the optional `theme-override.toml` in the config folder
//! (`docs/theming.md`): read at start, every problem reported, never silently dropped.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use lintel_core::task::ThemeRequest;
use lintel_tokens::{OverrideError, Scheme, Theme, ThemeId, ThemeOverride};
use serde::{Deserialize, Serialize};

/// Which theme the window uses.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeChoice {
	/// Follow the desktop's light or dark setting.
	#[default]
	System,
	/// `afterglow-light`: warm paper.
	Light,
	/// `afterglow-charcoal`: neutral grey with the orange accent.
	Charcoal,
	/// `afterglow-dark`: indigo-black with purple as the accent.
	Dark,
	/// `afterglow`: near black with the orange accent, the darkest.
	Afterglow,
	/// `afterglow-classic`: navy, cream and gold.
	Classic,
}

impl ThemeChoice {
	/// Every choice, in the order the menu and the Preferences dialog list them: follow the system, the ladder from lightest
	/// to darkest, then Classic.
	pub const ALL: [ThemeChoice; 6] = [
		ThemeChoice::System,
		ThemeChoice::Light,
		ThemeChoice::Charcoal,
		ThemeChoice::Dark,
		ThemeChoice::Afterglow,
		ThemeChoice::Classic,
	];

	/// The position in [`ThemeChoice::ALL`].
	pub fn index(self) -> usize {
		ThemeChoice::ALL
			.iter()
			.position(|choice| *choice == self)
			.unwrap_or(0)
	}

	/// The choice at a position; an out-of-range one follows the system.
	pub fn from_index(index: usize) -> ThemeChoice {
		ThemeChoice::ALL
			.get(index)
			.copied()
			.unwrap_or(ThemeChoice::System)
	}

	/// The word the choice goes by on the command line, in `preferences.toml` and in the drive interface.
	pub fn word(self) -> &'static str {
		match self {
			ThemeChoice::System => "system",
			ThemeChoice::Light => "light",
			ThemeChoice::Charcoal => "charcoal",
			ThemeChoice::Dark => "dark",
			ThemeChoice::Afterglow => "afterglow",
			ThemeChoice::Classic => "classic",
		}
	}

	/// The choice that names `id` as a fixed theme.
	pub fn of(id: ThemeId) -> ThemeChoice {
		match id {
			ThemeId::AfterglowLight => ThemeChoice::Light,
			ThemeId::AfterglowCharcoal => ThemeChoice::Charcoal,
			ThemeId::AfterglowDark => ThemeChoice::Dark,
			ThemeId::Afterglow => ThemeChoice::Afterglow,
			ThemeId::AfterglowClassic => ThemeChoice::Classic,
		}
	}
}

/// The theme a choice names: "Follow the system" is the desktop's scheme when the desktop reports one (`for_system`), and
/// dark when it does not.
pub fn resolved(choice: ThemeChoice, desktop: Option<Scheme>) -> ThemeId {
	match choice {
		ThemeChoice::Light => ThemeId::AfterglowLight,
		ThemeChoice::Charcoal => ThemeId::AfterglowCharcoal,
		ThemeChoice::Dark => ThemeId::AfterglowDark,
		ThemeChoice::Afterglow => ThemeId::Afterglow,
		ThemeChoice::Classic => ThemeId::AfterglowClassic,
		ThemeChoice::System => ThemeId::for_system(desktop.unwrap_or(Scheme::Dark)),
	}
}

/// What the runtime is asked to do for a choice.
pub fn request(choice: ThemeChoice) -> ThemeRequest {
	match choice {
		ThemeChoice::System => ThemeRequest::System,
		other => ThemeRequest::Fixed(resolved(other, None)),
	}
}

/// Whether the window follows the desktop's scheme from the start (`ShellOptions::follow_system_theme`): only for "Follow
/// the system"; a fixed choice names its theme.
pub fn follows_system(choice: ThemeChoice) -> bool {
	choice == ThemeChoice::System
}

/// The override file's name in the config folder.
pub const OVERRIDE_FILE: &str = "theme-override.toml";

/// What Reset renames the file to: kept, not deleted.
pub const OVERRIDE_OFF: &str = "theme-override.toml.off";

/// What happened to the override file when Reset was pressed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reset {
	/// The file was renamed to this path.
	Renamed(PathBuf),
	/// The file could not be renamed; the override is off for this run and the message says why.
	Failed(String),
}

/// The colour override: what the file said, and what became of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OverrideState {
	/// The file, when there was one at start.
	pub path: Option<PathBuf>,
	/// The override in force: the file's, once it read and passed the contrast gate. `None` for no file, a rejected file or
	/// after Reset.
	pub active: Option<ThemeOverride>,
	/// Why the file was not applied, written for the person (every problem, one per line).
	pub error: Option<String>,
	/// Set by Reset.
	pub reset: Option<Reset>,
}

/// What Preferences says about the override right now.
#[derive(Clone, Debug, PartialEq)]
pub enum Report {
	/// There is no override file.
	NoFile,
	/// The override is laid over the theme: how many colours it sets.
	Applied(usize),
	/// The file is there and is not applied: why.
	NotApplied(String),
	/// Reset was pressed.
	Off(Reset),
}

impl OverrideState {
	/// Reads `theme-override.toml` from `dir`. A missing file is no override; a file that cannot be read, has an unknown role
	/// or a bad colour is an error (all of them listed), and the override is not applied.
	pub fn read(dir: &Path) -> OverrideState {
		let path = dir.join(OVERRIDE_FILE);
		let text = match std::fs::read_to_string(&path) {
			Ok(text) => text,
			Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
				return OverrideState::default();
			}
			Err(error) => {
				return OverrideState::failed(path, format!("the file cannot be read: {error}"));
			}
		};
		match parse(&text) {
			Ok(over) => OverrideState {
				path: Some(path),
				active: Some(over).filter(|over| !over.is_empty()),
				error: None,
				reset: None,
			},
			Err(problems) => OverrideState::failed(path, problems.join("\n")),
		}
	}

	fn failed(path: PathBuf, error: String) -> OverrideState {
		OverrideState {
			path: Some(path),
			active: None,
			error: Some(error),
			reset: None,
		}
	}

	/// Checks the override against the first theme (the contrast gate); one that fails is dropped and the reason kept.
	/// Returns the reason, so the caller can write it to standard error.
	pub fn verify(&mut self, id: ThemeId) -> Option<String> {
		let over = self.active.as_ref()?;
		match Theme::load_with(id, Some(over)) {
			Ok(_) => None,
			Err(error) => {
				let full = error.to_string();
				self.active = None;
				self.error = Some(explain(&error));
				Some(full)
			}
		}
	}

	/// What to tell the person, for the theme `id` that is showing.
	pub fn report(&self, id: ThemeId) -> Report {
		if let Some(reset) = &self.reset {
			return Report::Off(reset.clone());
		}
		if let Some(error) = &self.error {
			return Report::NotApplied(error.clone());
		}
		match &self.active {
			None => Report::NoFile,
			Some(over) => match Theme::load_with(id, Some(over)) {
				Ok(_) => Report::Applied(over.len()),
				// Fine at start, broken by a later theme: that theme is drawn without it (Lintel keeps it for the next).
				Err(error) => Report::NotApplied(explain(&error)),
			},
		}
	}

	/// Whether there is a file to Reset.
	pub fn resettable(&self) -> bool {
		self.path.is_some() && self.reset.is_none()
	}

	/// Reset: the override is off for this run and the file is renamed to `theme-override.toml.off` (kept, never deleted).
	pub fn reset(&mut self) -> Option<Reset> {
		let path = self.path.clone()?;
		let outcome = rename_off(&path);
		self.active = None;
		self.reset = Some(outcome.clone());
		Some(outcome)
	}

	/// The theme `id` as it should be drawn: with the override when it passes, plain when there is none or it fails.
	pub fn theme(&self, id: ThemeId) -> Result<Theme, lintel_tokens::TokenError> {
		match &self.active {
			Some(over) => Theme::load_with(id, Some(over)).or_else(|_| Theme::load(id)),
			None => Theme::load(id),
		}
	}
}

/// How many contrast findings Preferences lists before "and N more" (standard error gets them all).
const FINDINGS_SHOWN: usize = 3;

/// An override error as short text for Preferences: a contrast failure lists its first few pairs.
pub fn explain(error: &OverrideError) -> String {
	let OverrideError::Contrast { theme, findings } = error else {
		return error.to_string();
	};
	let shown: Vec<String> = findings
		.iter()
		.take(FINDINGS_SHOWN)
		.map(ToString::to_string)
		.collect();
	let more = findings.len().saturating_sub(FINDINGS_SHOWN);
	let mut text = format!(
		"the override breaks contrast on {theme}: {}",
		shown.join("; ")
	);
	if more > 0 {
		let _ = write!(text, "; and {more} more");
	}
	text
}

/// Renames the file beside itself to `theme-override.toml.off`, replacing an older `.off` file.
pub fn rename_off(path: &Path) -> Reset {
	let target = path.with_file_name(OVERRIDE_OFF);
	match std::fs::rename(path, &target) {
		Ok(()) => Reset::Renamed(target),
		Err(error) => Reset::Failed(error.to_string()),
	}
}

/// Reads the file's text: dotted role names (`surface.app = "#000000"`) or tables (`[surface]` with `app = "#000000"`) with
/// colour strings. Every unknown role and bad colour is listed.
pub fn parse(text: &str) -> Result<ThemeOverride, Vec<String>> {
	let table: toml::Table = text
		.parse()
		.map_err(|error: toml::de::Error| vec![format!("the file is not valid TOML: {error}")])?;
	let mut pairs = Vec::new();
	flatten(String::new(), &table, &mut pairs);
	let mut over = ThemeOverride::new();
	let mut problems = Vec::new();
	for (name, value) in pairs {
		match value {
			toml::Value::String(colour) => {
				if let Err(error) = over.set_text(&name, &colour) {
					problems.push(error.to_string());
				}
			}
			other => problems.push(
				OverrideError::BadColour {
					role: name,
					value: other.to_string(),
				}
				.to_string(),
			),
		}
	}
	if problems.is_empty() {
		Ok(over)
	} else {
		Err(problems)
	}
}

fn flatten(prefix: String, table: &toml::Table, out: &mut Vec<(String, toml::Value)>) {
	for (key, value) in table {
		let name = if prefix.is_empty() {
			key.clone()
		} else {
			format!("{prefix}.{key}")
		};
		match value {
			toml::Value::Table(inner) => flatten(name, inner, out),
			other => out.push((name, other.clone())),
		}
	}
}

/// The report as one line of text for standard error.
pub fn stderr_line(problem: &str) -> String {
	let mut out = String::new();
	let _ = write!(
		out,
		"platen: {OVERRIDE_FILE} is not applied: {}",
		problem.replace('\n', "; ")
	);
	out
}
