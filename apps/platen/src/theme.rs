// The theme choice: follow the system by default, or fix dark or light.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The theme choice (`docs/ui.md`, "Light and dark"): `afterglow` or `afterglow-light` following the system, or one of
//! them fixed from the View menu.

use lintel_core::task::ThemeRequest;
use lintel_tokens::{Scheme, ThemeId};

/// Which theme the window uses.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum ThemeChoice {
	/// Follow the desktop's light or dark setting.
	#[default]
	System,
	/// `afterglow`.
	Dark,
	/// `afterglow-light`.
	Light,
}

/// The theme a choice names: "Follow the system" is the desktop's scheme when the desktop reports one, and dark when it
/// does not.
pub fn resolved(choice: ThemeChoice, desktop: Option<Scheme>) -> ThemeId {
	match choice {
		ThemeChoice::Light => ThemeId::AfterglowLight,
		ThemeChoice::Dark => ThemeId::Afterglow,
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
