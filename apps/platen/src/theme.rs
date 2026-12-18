// The theme choice: follow the system by default, or fix one of the Afterglow themes.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The theme choice (`docs/ui.md`, "Light and dark"): follow the system (`afterglow` or `afterglow-light` as the desktop's
//! scheme says), or fix one of the four Afterglow themes from View ▸ Theme or Preferences.

use lintel_core::task::ThemeRequest;
use lintel_tokens::{Scheme, ThemeId};
use serde::{Deserialize, Serialize};

/// Which theme the window uses.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeChoice {
	/// Follow the desktop's light or dark setting.
	#[default]
	System,
	/// `afterglow`.
	Dark,
	/// `afterglow-light`.
	Light,
	/// `afterglow-dark`: indigo-black with purple as the accent.
	Violet,
	/// `afterglow-classic`: navy, cream and gold.
	Classic,
}

impl ThemeChoice {
	/// Every choice, in the order the menu and the Preferences dialog list them.
	pub const ALL: [ThemeChoice; 5] = [
		ThemeChoice::System,
		ThemeChoice::Dark,
		ThemeChoice::Light,
		ThemeChoice::Violet,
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
}

/// The theme a choice names: "Follow the system" is the desktop's scheme when the desktop reports one, and dark when it
/// does not.
pub fn resolved(choice: ThemeChoice, desktop: Option<Scheme>) -> ThemeId {
	match choice {
		ThemeChoice::Light => ThemeId::AfterglowLight,
		ThemeChoice::Dark => ThemeId::Afterglow,
		ThemeChoice::Violet => ThemeId::AfterglowDark,
		ThemeChoice::Classic => ThemeId::AfterglowClassic,
		ThemeChoice::System => desktop.map_or(ThemeId::Afterglow, ThemeId::for_system),
	}
}

/// What the runtime is asked to do for a choice.
pub fn request(choice: ThemeChoice) -> ThemeRequest {
	match choice {
		ThemeChoice::System => ThemeRequest::System,
		other => ThemeRequest::Fixed(resolved(other, None)),
	}
}
