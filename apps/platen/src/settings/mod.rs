// The settings behind the column: the form model, the controls generated from capabilities, kinds and persistence.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The settings column's model (WP-PLT-5). [`form::Form`] holds the scanner's capabilities and the person's values and fits
//! one to the other; [`controls::controls`] says which controls exist for a scanner and a detail; [`persist`] keeps the
//! values per scanner, [`prefs`] keeps the app's own preferences; [`naming`] is the stub for the live file name. The view
//! in `view/column.rs` only draws what these say.

pub mod controls;
pub mod form;
pub mod naming;
pub mod output;
pub mod persist;
pub mod prefs;

pub use controls::{Control, controls};
pub use form::{
	AreaField, Form, Format, Notice, SizeChoice, SourceEntry, SourceLabel, Touched, Units,
};

/// What the Area and Adjustments sections edit. Today there are no selections, so the sections edit the scan area and the
/// default; WP-PLT-7 and WP-PLT-24 bind them to the active selection through this (`docs/ui.md`, "What a section edits").
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Scope {
	/// The default every selection follows: nothing is selected.
	Default,
	/// The selection at this position.
	Selection(usize),
}
