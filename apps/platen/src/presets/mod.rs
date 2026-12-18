// Presets and per-scanner profiles (WP-PLT-20): what a preset holds, where it is kept and how it is applied.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Named presets (`docs/ui.md`, "Presets"). A preset is a small TOML file in `presets/` under the config folder: the scan
//! settings that make sense on any scanner (kind, source, colour, depth, resolution, size, format and quality, the name
//! template, the default-scope adjustments, and the destination only when the person asked for it). It is global, never
//! tied to a scanner: [`apply`] fits it to the scanner that is open and says exactly what it had to skip or change.
//! Per-scanner profiles are the `scanners/<slug>.toml` files of `settings::persist`; the global "last used" file here is
//! what a scanner with no profile of its own starts from.

pub mod apply;
pub mod glue;
pub mod preset;
pub mod state;
pub mod store;

pub use apply::{Change, Outcome, Skip, What};
pub use preset::{AdjustSaved, Preset, SourceWord};
pub use state::{Applied, Entry, PresetMsg, PresetState};
