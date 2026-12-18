// The job plan: which passes to scan and which outputs come out of them, each with its own adjustments.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The plan rule of PLT-10 and PLT-62 (`docs/architecture.md`). Pure: the model's selections, the form's request and the
//! measurements it holds go in, a [`Plan`] comes out.
//!
//! - **Passes.** Several selections are scanned in one pass over the union of their boxes when the union is at most 1.5
//!   times their summed area, else one pass each. With nothing ticked, the scan area is the one item.
//! - **Adjustments.** Every output carries the [`ResolvedAdjustments`] its selection has now, or asks to be measured from
//!   its own scanned pixels ([`AdjustPlan::MeasureAtScan`]) when there is no current measurement. The app holds no
//!   adjustment code: the worker calls `platen_imaging::adjust` for both.

use platen_core::{
	AdjustDefaults, Area, ColourMode, Measured, Rect, ResolvedAdjustments, ScanRequest, Selection,
	SelectionAdjust, resolve,
};

/// How much larger than the sum of the selections a single pass over their union may be (PLT-10).
pub const UNION_LIMIT: f64 = 1.5;

/// What an output's adjustments are when Scan is pressed.
#[derive(Clone, Debug, PartialEq)]
pub enum AdjustPlan {
	/// Concrete values, from the model as it stands.
	Resolved(ResolvedAdjustments),
	/// No current measurement: measure the selection's own scanned pixels, then resolve with these.
	MeasureAtScan {
		/// The document defaults.
		defaults: AdjustDefaults,
		/// The selection's Auto state and manual values.
		adjust: SelectionAdjust,
		/// The colour mode the scan is made in.
		mode: ColourMode,
	},
}

/// One picture to save.
#[derive(Clone, Debug, PartialEq)]
pub struct OutputPlan {
	/// The selection's id, or zero for the scan area standing in for one.
	pub id: u64,
	/// The selection: rectangle, tilt and quarter turn.
	pub selection: Selection,
	/// Its adjustments.
	pub adjust: AdjustPlan,
	/// The pass its pixels come from.
	pub pass: usize,
}

/// One trip over the glass.
#[derive(Clone, Debug, PartialEq)]
pub struct Pass {
	/// What to ask the scanner for.
	pub request: ScanRequest,
	/// Where the picture's top-left corner lies on the glass, in millimetres.
	pub origin: (f64, f64),
}

/// What Scan will do.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
	/// The trips, in order.
	pub passes: Vec<Pass>,
	/// The pictures, in output order.
	pub outputs: Vec<OutputPlan>,
	/// About how many bytes each output's pixels take uncompressed, in output order.
	pub pixel_bytes: Vec<u64>,
}

impl Plan {
	/// How many files this job makes.
	pub fn files(&self) -> u32 {
		self.outputs.len() as u32
	}

	/// The index of the first output of `pass`.
	pub fn first_output_of(&self, pass: usize) -> usize {
		self.outputs
			.iter()
			.position(|output| output.pass == pass)
			.unwrap_or(0)
	}
}

/// The inputs of [`plan`].
pub struct PlanInput<'a> {
	/// The selections with their ids, in output order.
	pub items: Vec<(u64, Selection)>,
	/// The scan area standing in for a selection when none is ticked.
	pub fallback: Rect,
	/// The source's extent, minimum size and step.
	pub area: Area,
	/// The request for the settings, area and all (never a preview).
	pub base: ScanRequest,
	/// The defaults new selections start from.
	pub defaults: AdjustDefaults,
	/// What is currently measured for the selection with this id, when anything is.
	pub measured: &'a dyn Fn(u64) -> Option<Measured>,
}

fn box_of(selection: &Selection, area: &Area) -> Rect {
	let wanted = selection.bounding_box();
	let step = area.step.filter(|s| *s > 0.0);
	let snapped = step.map_or(wanted, |s| wanted.snapped_outward(s));
	area.clamp_rect(snapped)
}

/// Makes the plan.
pub fn plan(input: &PlanInput<'_>) -> Plan {
	let mode = input.base.mode.clone();
	let mut chosen: Vec<(u64, Selection)> = input
		.items
		.iter()
		.filter(|(_, s)| s.included)
		.cloned()
		.collect();
	if chosen.is_empty() {
		let mut whole = Selection::with_defaults(input.fallback, &input.defaults);
		whole.clamp_to(&input.area);
		chosen.push((0, whole));
	}
	let boxes: Vec<Rect> = chosen.iter().map(|(_, s)| box_of(s, &input.area)).collect();
	let union = boxes.iter().skip(1).fold(boxes[0], |a, b| a.union(b));
	let summed: f64 = boxes.iter().map(Rect::area).sum();
	let single = boxes.len() == 1 || union.area() <= UNION_LIMIT * summed;
	let pass_rects: Vec<Rect> = if single { vec![union] } else { boxes.clone() };
	let passes: Vec<Pass> = pass_rects
		.iter()
		.map(|rect| Pass {
			request: ScanRequest {
				area: *rect,
				preview: false,
				..input.base.clone()
			},
			origin: (rect.x, rect.y),
		})
		.collect();
	let dpi = input.base.resolution;
	let channels = match mode {
		ColourMode::Lineart => 0,
		ColourMode::Grey => 1,
		_ => 3,
	};
	let mut outputs = Vec::new();
	let mut pixel_bytes = Vec::new();
	for (index, (id, selection)) in chosen.into_iter().enumerate() {
		let measured = (input.measured)(id);
		let needs_measuring = measured.is_none()
			&& (selection.adjust.auto.enabled
				|| (mode == ColourMode::Lineart
					&& selection
						.adjust
						.effective(&input.defaults)
						.threshold
						.is_none()));
		let adjust = if needs_measuring {
			AdjustPlan::MeasureAtScan {
				defaults: input.defaults,
				adjust: selection.adjust,
				mode: mode.clone(),
			}
		} else {
			AdjustPlan::Resolved(resolve(
				&input.defaults,
				&selection.adjust,
				measured.as_ref(),
				&mode,
			))
		};
		let (w, h) = selection.output_size();
		let (wpx, hpx) = (
			u64::from(platen_core::mm_to_pixels(w, dpi)),
			u64::from(platen_core::mm_to_pixels(h, dpi)),
		);
		pixel_bytes.push(if channels == 0 {
			wpx.div_ceil(8) * hpx
		} else {
			wpx * hpx * channels * u64::from(input.base.depth.div_ceil(8))
		});
		outputs.push(OutputPlan {
			id,
			selection,
			adjust,
			pass: if single { 0 } else { index },
		});
	}
	Plan {
		passes,
		outputs,
		pixel_bytes,
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use platen_core::SourceKind;

	fn base() -> ScanRequest {
		ScanRequest {
			source: SourceKind::Flatbed,
			source_value: "Flatbed".into(),
			mode: ColourMode::Colour,
			mode_value: "Color".into(),
			depth: 8,
			resolution: 300,
			area: Rect::new(0.0, 0.0, 215.9, 297.0),
			preview: false,
			options: Vec::new(),
		}
	}

	fn input(items: Vec<(u64, Selection)>, auto: bool) -> PlanInput<'static> {
		PlanInput {
			items,
			fallback: Rect::new(0.0, 0.0, 215.9, 297.0),
			area: Area::new(215.9, 297.0),
			base: base(),
			defaults: AdjustDefaults {
				auto,
				..AdjustDefaults::default()
			},
			measured: &|_| None,
		}
	}

	fn sel(x: f64, y: f64, w: f64, h: f64) -> Selection {
		Selection::new(Rect::new(x, y, w, h))
	}

	#[test]
	fn nothing_ticked_scans_the_area_as_one_item() {
		let p = plan(&input(Vec::new(), false));
		assert_eq!(p.outputs.len(), 1);
		assert_eq!(p.passes.len(), 1);
		assert_eq!(p.outputs[0].id, 0);
		assert!(p.passes[0].request.area.w > 215.0);
	}

	#[test]
	fn close_items_share_a_pass_and_distant_ones_do_not() {
		let near = plan(&input(
			vec![
				(1, sel(10.0, 10.0, 60.0, 60.0)),
				(2, sel(75.0, 10.0, 60.0, 60.0)),
			],
			false,
		));
		assert_eq!(near.passes.len(), 1);
		assert_eq!(
			near.outputs.iter().map(|o| o.pass).collect::<Vec<_>>(),
			[0, 0]
		);
		let far = plan(&input(
			vec![
				(1, sel(5.0, 5.0, 40.0, 40.0)),
				(2, sel(150.0, 240.0, 40.0, 40.0)),
			],
			false,
		));
		assert_eq!(far.passes.len(), 2);
		assert_eq!(
			far.outputs.iter().map(|o| o.pass).collect::<Vec<_>>(),
			[0, 1]
		);
		assert_eq!(far.passes[1].origin, (150.0, 240.0));
	}

	#[test]
	fn unticked_selections_are_left_out() {
		let mut off = sel(5.0, 5.0, 40.0, 40.0);
		off.included = false;
		let p = plan(&input(
			vec![(1, off), (2, sel(60.0, 60.0, 30.0, 30.0))],
			false,
		));
		assert_eq!(p.outputs.len(), 1);
		assert_eq!(p.outputs[0].id, 2);
	}

	#[test]
	fn auto_without_a_measurement_waits_for_the_scan_and_with_one_resolves() {
		let mut s = sel(10.0, 10.0, 50.0, 50.0);
		s.adjust.auto.enabled = true;
		let p = plan(&input(vec![(1, s)], true));
		assert!(matches!(
			p.outputs[0].adjust,
			AdjustPlan::MeasureAtScan { .. }
		));
		let measured = |_: u64| Some(Measured::NEUTRAL);
		let mut with = input(vec![(1, s)], true);
		with.measured = &measured;
		assert!(matches!(
			plan(&with).outputs[0].adjust,
			AdjustPlan::Resolved(_)
		));
	}

	#[test]
	fn defaults_with_auto_off_are_neutral() {
		let p = plan(&input(vec![(1, sel(10.0, 10.0, 50.0, 50.0))], false));
		assert_eq!(
			p.outputs[0].adjust,
			AdjustPlan::Resolved(ResolvedAdjustments::NEUTRAL)
		);
	}
}
