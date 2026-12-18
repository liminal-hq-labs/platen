// The app's dialog windows.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The dialogs Platen opens as windows of their own (Lintel's dialog windows block the main window while they are open).
//! Each is a small app of its own that tells the main window what changed through a sink, so the change applies at once.

pub mod jam;
pub mod manage_presets;
pub mod preferences;
pub mod save_preset;
