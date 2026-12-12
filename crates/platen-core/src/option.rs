// Device options, values and constraints.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::units::Unit;

/// The stable id of a device option (SANE's option name, for example `source` or `tl-x`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct OptionId(pub String);

impl OptionId {
	/// The id as text.
	pub fn as_str(&self) -> &str {
		&self.0
	}
}

impl From<&str> for OptionId {
	fn from(value: &str) -> Self {
		OptionId(value.to_owned())
	}
}

impl fmt::Display for OptionId {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.write_str(&self.0)
	}
}

/// The id of a device as a backend names it. Not stable between runs for SANE; see PLT-17.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct DeviceId(pub String);

impl From<&str> for DeviceId {
	fn from(value: &str) -> Self {
		DeviceId(value.to_owned())
	}
}

impl fmt::Display for DeviceId {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.write_str(&self.0)
	}
}

/// The kind of value an option holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OptionKind {
	/// On or off.
	Bool,
	/// A whole number.
	Int,
	/// A real number (SANE's fixed point).
	Number,
	/// Text.
	Text,
	/// A button: it does something when pressed and holds no value.
	Action,
}

/// A value of a device option.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum OptionValue {
	/// A switch.
	Bool(bool),
	/// A whole number.
	Int(i64),
	/// A real number.
	Number(f64),
	/// Text.
	Text(String),
}

impl OptionValue {
	/// The value as a number, for `Int` and `Number`.
	pub fn as_f64(&self) -> Option<f64> {
		match self {
			OptionValue::Int(v) => Some(*v as f64),
			OptionValue::Number(v) => Some(*v),
			_ => None,
		}
	}

	/// The text, for `Text`.
	pub fn as_text(&self) -> Option<&str> {
		match self {
			OptionValue::Text(v) => Some(v),
			_ => None,
		}
	}

	/// The kind of value this is.
	pub fn kind(&self) -> OptionKind {
		match self {
			OptionValue::Bool(_) => OptionKind::Bool,
			OptionValue::Int(_) => OptionKind::Int,
			OptionValue::Number(_) => OptionKind::Number,
			OptionValue::Text(_) => OptionKind::Text,
		}
	}
}

/// What a device says about the values an option accepts. Only believed when
/// [`Constraint::is_sane`] and the option is active.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Constraint {
	/// No constraint known.
	#[default]
	None,
	/// A range, with a quantisation step (zero for none).
	Range {
		/// Smallest value.
		min: f64,
		/// Largest value.
		max: f64,
		/// Step from `min`, or zero.
		step: f64,
	},
	/// A list of whole numbers.
	IntList(Vec<i64>),
	/// A list of real numbers.
	NumberList(Vec<f64>),
	/// A list of strings.
	TextList(Vec<String>),
}

impl Constraint {
	/// False for a range the device cannot mean: a non-finite end, `min > max`, a negative step, or
	/// a step larger than the span. Lists are sane when they are not empty.
	pub fn is_sane(&self) -> bool {
		match self {
			Constraint::None => true,
			Constraint::Range { min, max, step } => {
				min.is_finite()
					&& max.is_finite()
					&& step.is_finite()
					&& min <= max && *step >= 0.0
					&& (*step == 0.0 || *step <= max - min || max == min)
			}
			Constraint::IntList(v) => !v.is_empty(),
			Constraint::NumberList(v) => !v.is_empty(),
			Constraint::TextList(v) => !v.is_empty(),
		}
	}

	/// The closest value the constraint allows, or `None` when `value` is of the wrong kind for
	/// it. A constraint of `None` accepts anything.
	pub fn fit(&self, value: &OptionValue) -> Option<OptionValue> {
		if !self.is_sane() {
			// A range the device cannot mean constrains nothing (and `clamp` would panic on it).
			return Some(value.clone());
		}
		match (self, value) {
			(Constraint::None, v) => Some(v.clone()),
			(Constraint::Range { min, max, step }, OptionValue::Int(v)) => {
				let f = fit_range(*v as f64, *min, *max, *step);
				Some(OptionValue::Int(f.round() as i64))
			}
			(Constraint::Range { min, max, step }, OptionValue::Number(v)) => {
				Some(OptionValue::Number(fit_range(*v, *min, *max, *step)))
			}
			(Constraint::IntList(list), v) if v.as_f64().is_some() => {
				let v = v.as_f64()?;
				list.iter()
					.copied()
					.min_by(|a, b| dist(*a as f64, v).total_cmp(&dist(*b as f64, v)))
					.map(OptionValue::Int)
			}
			(Constraint::NumberList(list), v) if v.as_f64().is_some() => {
				let v = v.as_f64()?;
				list.iter()
					.copied()
					.min_by(|a, b| dist(*a, v).total_cmp(&dist(*b, v)))
					.map(OptionValue::Number)
			}
			(Constraint::TextList(list), OptionValue::Text(t)) => list
				.iter()
				.find(|s| s.eq_ignore_ascii_case(t))
				.or_else(|| list.first())
				.cloned()
				.map(OptionValue::Text),
			_ => None,
		}
	}

	/// True when `value` is exactly acceptable (no change from [`Constraint::fit`]).
	pub fn accepts(&self, value: &OptionValue) -> bool {
		match (self, value) {
			(Constraint::TextList(list), OptionValue::Text(t)) => list.contains(t),
			(_, v) => self.fit(v).is_some_and(|f| f == *v),
		}
	}
}

fn dist(a: f64, b: f64) -> f64 {
	(a - b).abs()
}

fn fit_range(v: f64, min: f64, max: f64, step: f64) -> f64 {
	let v = if v.is_finite() {
		v.clamp(min, max)
	} else {
		min
	};
	if step > 0.0 && v < max {
		(min + ((v - min) / step).round() * step).clamp(min, max)
	} else {
		v
	}
}

/// A device option that is not one of the first-class settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DeviceOption {
	/// The option's id.
	pub id: OptionId,
	/// A short title, as the backend words it (never translated).
	pub title: String,
	/// A longer description from the backend.
	pub description: String,
	/// The group heading it sits under, if any.
	pub group: Option<String>,
	/// The kind of value.
	pub kind: OptionKind,
	/// The unit of the value.
	pub unit: Unit,
	/// What the device says it accepts.
	pub constraint: Constraint,
	/// The current value, when it has one.
	pub value: Option<OptionValue>,
	/// True when the person cannot set it (the device does not allow soft selection).
	pub read_only: bool,
	/// True when it belongs in Advanced only.
	pub advanced: bool,
	/// True when the device offers an automatic choice.
	pub auto: bool,
	/// False when the device marks it inactive: it is hidden and its constraint means nothing.
	pub active: bool,
}

impl DeviceOption {
	/// An active, writable, basic option with no constraint, group or value.
	pub fn new(id: &str, title: &str, kind: OptionKind) -> Self {
		Self {
			id: OptionId::from(id),
			title: title.to_owned(),
			description: String::new(),
			group: None,
			kind,
			unit: Unit::None,
			constraint: Constraint::None,
			value: None,
			read_only: false,
			advanced: false,
			auto: false,
			active: true,
		}
	}

	/// Applies the rules for distrust to this one option: an inactive option's constraint is
	/// dropped; a constraint that is not sane is dropped and the option moves to Advanced.
	pub fn normalise(&mut self) {
		if !self.active {
			self.constraint = Constraint::None;
		} else if !self.constraint.is_sane() {
			self.constraint = Constraint::None;
			self.advanced = true;
		}
	}

	/// True when the option is shown in the given mode: never when inactive, and Advanced-only
	/// options only in Advanced.
	pub fn is_visible(&self, advanced_mode: bool) -> bool {
		self.active && (advanced_mode || !self.advanced)
	}

	/// Checks a value against kind and constraint, returning the value the device would take.
	pub fn fit(&self, value: &OptionValue) -> Option<OptionValue> {
		if self.read_only || self.kind == OptionKind::Action || !self.active {
			return None;
		}
		match (self.kind, value) {
			(OptionKind::Bool, OptionValue::Bool(_)) => Some(value.clone()),
			(OptionKind::Int, OptionValue::Int(_))
			| (OptionKind::Number, OptionValue::Number(_)) => self.constraint.fit(value),
			(OptionKind::Int, OptionValue::Number(v)) => {
				self.constraint.fit(&OptionValue::Int(v.round() as i64))
			}
			(OptionKind::Number, OptionValue::Int(v)) => {
				self.constraint.fit(&OptionValue::Number(*v as f64))
			}
			(OptionKind::Text, OptionValue::Text(_)) => self.constraint.fit(value),
			_ => None,
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn range(min: f64, max: f64, step: f64) -> Constraint {
		Constraint::Range { min, max, step }
	}

	#[test]
	fn the_brother_garbage_ranges_are_not_sane() {
		// docs/scanner-capabilities.md: contrast 760726072..21974 and threshold 9..0.
		assert!(!range(760_726_072.0, 21_974.0, 760_793_280.0).is_sane());
		assert!(!range(9.0, 0.0, 1.0).is_sane());
		assert!(range(0.0, 9.0, 0.0).is_sane());
		assert!(!range(0.0, 10.0, 50.0).is_sane());
		assert!(!range(f64::NAN, 1.0, 0.0).is_sane());
	}

	#[test]
	fn fitting_to_an_insane_range_neither_panics_nor_constrains() {
		let c = range(9.0, 0.0, 1.0);
		assert_eq!(c.fit(&OptionValue::Int(500)), Some(OptionValue::Int(500)));
	}

	#[test]
	fn inactive_option_loses_its_constraint() {
		let mut o = DeviceOption::new("brightness", "Brightness", OptionKind::Int);
		o.active = false;
		o.constraint = range(32756.0, 760_726_072.0, 21974.0);
		o.normalise();
		assert_eq!(o.constraint, Constraint::None);
		assert!(!o.is_visible(true));
	}

	#[test]
	fn insane_active_option_moves_to_advanced_as_a_plain_field() {
		let mut o = DeviceOption::new("threshold", "Threshold", OptionKind::Int);
		o.constraint = range(9.0, 0.0, 1.0);
		o.normalise();
		assert_eq!(o.constraint, Constraint::None);
		assert!(o.advanced);
		assert!(!o.is_visible(false));
		assert!(o.is_visible(true));
	}

	#[test]
	fn fit_clamps_and_snaps() {
		let c = range(0.0, 100.0, 10.0);
		assert_eq!(c.fit(&OptionValue::Int(47)), Some(OptionValue::Int(50)));
		assert_eq!(c.fit(&OptionValue::Int(-3)), Some(OptionValue::Int(0)));
		assert_eq!(
			c.fit(&OptionValue::Number(1e9)),
			Some(OptionValue::Number(100.0))
		);
		assert!(c.accepts(&OptionValue::Int(40)));
		assert!(!c.accepts(&OptionValue::Int(41)));
		assert_eq!(c.fit(&OptionValue::Text("x".into())), None);
	}

	#[test]
	fn fit_picks_the_nearest_list_entry() {
		let c = Constraint::IntList(vec![100, 200, 300, 600]);
		assert_eq!(
			c.fit(&OptionValue::Int(250)).and_then(|v| v.as_f64()),
			Some(200.0)
		);
		let t = Constraint::TextList(vec!["Flatbed".into(), "ADF".into()]);
		assert_eq!(
			t.fit(&OptionValue::Text("adf".into())),
			Some(OptionValue::Text("ADF".into()))
		);
		assert!(t.accepts(&OptionValue::Text("ADF".into())));
		assert!(!t.accepts(&OptionValue::Text("adf".into())));
	}

	#[test]
	fn read_only_and_actions_take_no_value() {
		let mut o = DeviceOption::new("model", "Model", OptionKind::Text);
		o.read_only = true;
		assert_eq!(o.fit(&OptionValue::Text("x".into())), None);
		let a = DeviceOption::new("calibrate", "Calibrate", OptionKind::Action);
		assert_eq!(a.fit(&OptionValue::Bool(true)), None);
	}
}
