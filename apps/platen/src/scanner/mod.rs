// The scanner chooser and the device states.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Which scanner is in use and what to say when there is none or it is not well (`docs/ui.md`, "The scanner chooser" and
//! "States"). [`states`] maps a [`State`](crate::backend::State) to its words, its dot and its actions; [`chooser`] is the
//! Choose Scanner dialog, a window of its own like Preferences.

pub mod chooser;
pub mod states;
