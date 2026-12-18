// Which controls the column shows for a scanner: generated from its capabilities and the chosen detail.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The column is generated: [`controls`] reads the [`Form`] (and so the scanner's capabilities) and the detail and returns
//! the controls to draw, in order, each with a stable id. The view only draws what this says, so a table of capabilities
//! and the ids they produce is the whole specification of the column (`docs/ui.md`, "The settings column").
//!
//! Advanced shows every control the scanner reports (PLT-31); Basic shows the controls marked **B** and nothing moves
//! when the detail changes, so Advanced's list always contains Basic's in the same order.

use platen_core::{ColourMode, OptionId};

use super::form::{Form, SizeChoice};
use crate::msg::{Detail, Section};

/// One control of the column.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Control {
	/// S1: Photo or Document.
	Kind,
	/// S2: where the original is.
	Source,
	/// S3: both sides of a sheet.
	Duplex,
	/// S7: leave out blank pages.
	SkipBlank,
	/// S4: the colour mode.
	Colour,
	/// S5: bits per channel.
	Depth,
	/// S6: the resolution.
	Resolution,
	/// S6: the typed resolution, for a device that reports a range.
	ResolutionCustom,
	/// A1: the size.
	Size,
	/// A2: portrait or landscape.
	Orientation,
	/// A3: X, Y, width, height and their unit.
	Position,
	/// A4: lock proportions.
	Lock,
	/// A5: rotate the output.
	Rotate,
	/// A6: straighten.
	Straighten,
	/// O1: the file format.
	Format,
	/// O2: JPEG quality.
	Quality,
	/// O3: compression.
	Compression,
	/// O4: one file for every page, or one file a page.
	Pages,
	/// O5: embed the colour profile.
	Profile,
	/// O7 and O8: the file name template and the name it makes.
	FileName,
	/// O9: the next number and its digits.
	Counter,
	/// O10: the folder.
	SaveTo,
	/// O12: open the folder after scanning.
	OpenAfter,
	/// One of the scanner's own options, by its id.
	Device(OptionId),
}

impl Control {
	/// The control's stable id: `scan.source`, `device.film-type`. Tests, accessibility and persistence key on it.
	pub fn id(&self) -> String {
		let (area, name) = match self {
			Control::Kind => ("scan", "kind"),
			Control::Source => ("scan", "source"),
			Control::Duplex => ("scan", "duplex"),
			Control::SkipBlank => ("scan", "skip-blank"),
			Control::Colour => ("scan", "colour"),
			Control::Depth => ("scan", "depth"),
			Control::Resolution => ("scan", "resolution"),
			Control::ResolutionCustom => ("scan", "resolution-custom"),
			Control::Size => ("area", "size"),
			Control::Orientation => ("area", "orientation"),
			Control::Position => ("area", "position"),
			Control::Lock => ("area", "lock"),
			Control::Rotate => ("area", "rotate"),
			Control::Straighten => ("area", "straighten"),
			Control::Format => ("output", "format"),
			Control::Quality => ("output", "quality"),
			Control::Compression => ("output", "compression"),
			Control::Pages => ("output", "pages"),
			Control::Profile => ("output", "profile"),
			Control::FileName => ("output", "name"),
			Control::Counter => ("output", "counter"),
			Control::SaveTo => ("output", "folder"),
			Control::OpenAfter => ("output", "open-after"),
			Control::Device(id) => return format!("device.{id}"),
		};
		format!("{area}.{name}")
	}

	/// The section the control sits in.
	pub fn section(&self) -> Section {
		match self {
			Control::Kind
			| Control::Source
			| Control::Duplex
			| Control::SkipBlank
			| Control::Colour
			| Control::Depth
			| Control::Resolution
			| Control::ResolutionCustom => Section::Scan,
			Control::Size
			| Control::Orientation
			| Control::Position
			| Control::Lock
			| Control::Rotate
			| Control::Straighten => Section::Area,
			Control::Format
			| Control::Quality
			| Control::Compression
			| Control::Pages
			| Control::Profile
			| Control::FileName
			| Control::Counter
			| Control::SaveTo
			| Control::OpenAfter => Section::Output,
			Control::Device(_) => Section::Device,
		}
	}
}

/// The controls the column shows for `form` in `detail`, in column order.
pub fn controls(form: &Form, detail: Detail) -> Vec<Control> {
	let advanced = detail == Detail::Advanced;
	let mut out = vec![Control::Kind];
	if let Some(source) = form.source() {
		// Scan.
		if form.source_entries().len() > 1 {
			out.push(Control::Source);
		}
		if form.duplex_choice() {
			out.push(Control::Duplex);
		}
		if advanced && form.feeder() {
			out.push(Control::SkipBlank);
		}
		if form.modes().len() > 1 {
			out.push(Control::Colour);
		}
		if advanced && source.depths.len() > 1 {
			out.push(Control::Depth);
		}
		if !form.resolutions().is_empty() || form.resolution_is_range() {
			out.push(Control::Resolution);
			if form.resolution_is_range() && form.resolution_index() == form.resolutions().len() {
				out.push(Control::ResolutionCustom);
			}
		}
		// Area: a feeder keeps the paper size and Straighten.
		out.push(Control::Size);
		if !form.feeder() {
			if form.paper_size() {
				out.push(Control::Orientation);
			}
			if advanced || form.size == SizeChoice::Custom {
				out.push(Control::Position);
			}
			if advanced {
				out.push(Control::Lock);
			}
			out.push(Control::Rotate);
		}
		out.push(Control::Straighten);
	}
	// Output: present for every scanner, and when there is none.
	out.push(Control::Format);
	if form.format.has_quality() {
		out.push(Control::Quality);
	}
	if advanced && form.format.compressions() > 0 {
		out.push(Control::Compression);
	}
	if form.feeder() && form.format.holds_pages() {
		out.push(Control::Pages);
	}
	if advanced {
		out.push(Control::Profile);
	}
	out.push(Control::FileName);
	if advanced {
		out.push(Control::Counter);
	}
	out.push(Control::SaveTo);
	out.push(Control::OpenAfter);
	// Scanner options: every active option the device reports, in its order, in Advanced.
	if advanced && let Some(caps) = &form.caps {
		out.extend(
			caps.visible_options(true)
				.map(|option| Control::Device(option.id.clone())),
		);
	}
	out
}

/// Whether the mode control is a dropdown: more than three modes, or one the table does not know (S4).
pub fn colour_as_dropdown(form: &Form) -> bool {
	let modes = form.modes();
	modes.len() > 3
		|| modes
			.iter()
			.any(|mode| matches!(mode, ColourMode::Other(_)))
}
