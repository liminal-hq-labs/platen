// The capability model: what a scanner offers, source by source.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use serde::{Deserialize, Serialize};

use crate::geometry::Area;
use crate::option::DeviceOption;

/// The resolutions offered as suggestions when a device reports a range.
pub const COMMON_RESOLUTIONS: [u32; 10] = [75, 100, 150, 200, 300, 400, 600, 1200, 2400, 4800];

/// What kind of source a scan comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SourceKind {
	/// The glass.
	Flatbed,
	/// A sheet feeder, one side.
	Feeder,
	/// A sheet feeder, both sides.
	FeederDuplex,
	/// A transparency unit (film, slides).
	Transparency,
	/// A source the classification table does not know.
	Other,
}

impl SourceKind {
	/// True for the two feeder kinds.
	pub fn is_feeder(self) -> bool {
		matches!(self, SourceKind::Feeder | SourceKind::FeederDuplex)
	}
}

/// A colour mode.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ColourMode {
	/// Full colour.
	Colour,
	/// Greyscale.
	Grey,
	/// Black and white, one bit.
	Lineart,
	/// A mode the table does not know, with the device's own label.
	Other(String),
}

/// A mode a source offers, with the device's own string to send back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModeCaps {
	/// The classified mode.
	pub mode: ColourMode,
	/// What the device calls it.
	pub device_value: String,
}

/// The resolutions a source offers: a list, or a range.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Resolutions {
	/// Exactly these values.
	List(Vec<u32>),
	/// Any value from `min` to `max`, on a grid of `step` (zero or one for every value).
	Range {
		/// Smallest.
		min: u32,
		/// Largest.
		max: u32,
		/// Step from `min`.
		step: u32,
	},
}

impl Resolutions {
	/// True when the report is usable: a non-empty list of positive values, or `0 < min <= max`.
	pub fn is_sane(&self) -> bool {
		match self {
			Resolutions::List(v) => !v.is_empty() && v.iter().all(|r| *r > 0),
			Resolutions::Range { min, max, .. } => *min > 0 && min <= max,
		}
	}

	/// The smallest value offered.
	pub fn lowest(&self) -> Option<u32> {
		match self {
			Resolutions::List(v) => v.iter().copied().min(),
			Resolutions::Range { min, .. } => Some(*min),
		}
	}

	/// The largest value offered.
	pub fn highest(&self) -> Option<u32> {
		match self {
			Resolutions::List(v) => v.iter().copied().max(),
			Resolutions::Range { max, .. } => Some(*max),
		}
	}

	/// True when `dpi` is offered exactly.
	pub fn contains(&self, dpi: u32) -> bool {
		self.fit(dpi) == Some(dpi)
	}

	/// The nearest value offered (ties go to the lower one).
	pub fn fit(&self, dpi: u32) -> Option<u32> {
		match self {
			Resolutions::List(v) => v.iter().copied().min_by_key(|r| (r.abs_diff(dpi), *r)),
			Resolutions::Range { min, max, step } => {
				if min > max {
					return None;
				}
				let v = dpi.clamp(*min, *max);
				if *step > 1 && v < *max {
					let k = ((v - min) + step / 2) / step;
					Some((min + k * step).min(*max))
				} else {
					Some(v)
				}
			}
		}
	}

	/// The values to offer in a dropdown: the list itself, or the common values inside a range.
	pub fn suggestions(&self) -> Vec<u32> {
		match self {
			Resolutions::List(v) => {
				let mut v = v.clone();
				v.sort_unstable();
				v.dedup();
				v
			}
			Resolutions::Range { .. } => COMMON_RESOLUTIONS
				.iter()
				.copied()
				.filter(|r| self.contains(*r))
				.collect(),
		}
	}

	/// The resolution Preview scans at (PLT-9): 75 dpi, or the lowest offered at or above 50,
	/// stepping down while the picture would exceed about 1.2 megapixels for `area`.
	pub fn preview(&self, area: &Area) -> Option<u32> {
		let mut pick = self.fit(75)?;
		if pick < 50 {
			pick = self
				.fit(50)
				.filter(|r| *r >= 50)
				.or(self.highest().filter(|h| *h >= 50))?;
		}
		let mp =
			|dpi: u32| (area.width / 25.4 * f64::from(dpi)) * (area.height / 25.4 * f64::from(dpi));
		while mp(pick) > 1.2e6 {
			let lower = self.suggestions_or_fit_below(pick);
			match lower {
				Some(l) => pick = l,
				None => break,
			}
		}
		Some(pick)
	}

	fn suggestions_or_fit_below(&self, dpi: u32) -> Option<u32> {
		match self {
			Resolutions::List(v) => v.iter().copied().filter(|r| *r < dpi).max(),
			Resolutions::Range { min, .. } => (dpi > *min)
				.then(|| self.fit(dpi - 1))
				.flatten()
				.filter(|r| *r < dpi),
		}
	}
}

/// Which native adjustment controls a source has (offered under "Scanner options" in Advanced).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NativeControls {
	/// A native brightness option.
	pub brightness: bool,
	/// A native contrast option.
	pub contrast: bool,
	/// A native threshold option.
	pub threshold: bool,
	/// A native sharpen option.
	pub sharpen: bool,
	/// A native gamma option.
	pub gamma: bool,
}

/// What one source of a device offers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SourceCaps {
	/// The classified kind.
	pub kind: SourceKind,
	/// The string to send back to select it.
	pub device_value: String,
	/// The largest scan extent for this source.
	pub area: Area,
	/// The colour modes it offers.
	pub modes: Vec<ModeCaps>,
	/// The resolutions it offers.
	pub resolutions: Resolutions,
	/// Bits per sample; `[8]` when the device has no depth option.
	pub depths: Vec<u8>,
	/// Native adjustment controls.
	pub native: NativeControls,
	/// False until this source has been selected once: SANE describes only the current source.
	pub known: bool,
}

impl SourceCaps {
	/// The device's string for `mode`, if the source offers it.
	pub fn mode_value(&self, mode: &ColourMode) -> Option<&str> {
		self.modes
			.iter()
			.find(|m| m.mode == *mode)
			.map(|m| m.device_value.as_str())
	}
}

/// Everything a device offers now, given its current option values.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Capabilities {
	/// At least one source.
	pub sources: Vec<SourceCaps>,
	/// The index in `sources` of the selected one.
	pub current_source: usize,
	/// Every option that is not first-class, in device order.
	pub device_options: Vec<DeviceOption>,
}

impl Capabilities {
	/// The selected source.
	pub fn current(&self) -> &SourceCaps {
		&self.sources[self.current_source.min(self.sources.len() - 1)]
	}

	/// The first source of the given kind.
	pub fn source_of(&self, kind: SourceKind) -> Option<&SourceCaps> {
		self.sources.iter().find(|s| s.kind == kind)
	}

	/// Options shown in the given mode, in device order.
	pub fn visible_options(&self, advanced_mode: bool) -> impl Iterator<Item = &DeviceOption> {
		self.device_options
			.iter()
			.filter(move |o| o.is_visible(advanced_mode))
	}

	/// Applies the rules for distrust to a report. A backend may hand over raw descriptors; every
	/// consumer sees this form.
	///
	/// - an inactive option's constraint is dropped and the option is hidden;
	/// - an option whose range is not sane becomes a plain field, Advanced only;
	/// - an unusable resolution report becomes an empty list (the device's default applies);
	/// - an empty depth list becomes `[8]`, and depths are sorted and de-duplicated;
	/// - the current source index is pulled into range.
	pub fn normalised(mut self) -> Self {
		for option in &mut self.device_options {
			option.normalise();
		}
		for source in &mut self.sources {
			if !source.resolutions.is_sane() {
				source.resolutions = Resolutions::List(Vec::new());
			}
			if let Resolutions::List(v) = &mut source.resolutions {
				v.sort_unstable();
				v.dedup();
			}
			source.depths.sort_unstable();
			source.depths.dedup();
			if source.depths.is_empty() {
				source.depths.push(8);
			}
		}
		self.current_source = self
			.current_source
			.min(self.sources.len().saturating_sub(1));
		self
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn list_resolutions_fit_to_the_nearest_with_ties_going_low() {
		let r = Resolutions::List(vec![100, 200, 300, 600]);
		assert_eq!(r.fit(250), Some(200));
		assert_eq!(r.fit(10_000), Some(600));
		assert_eq!(r.fit(1), Some(100));
		assert!(r.contains(300) && !r.contains(301));
		assert_eq!(r.suggestions(), vec![100, 200, 300, 600]);
	}

	#[test]
	fn range_resolutions_clamp_snap_and_suggest() {
		let r = Resolutions::Range {
			min: 50,
			max: 6400,
			step: 25,
		};
		assert_eq!(r.fit(76), Some(75));
		assert_eq!(r.fit(9999), Some(6400));
		assert_eq!(r.fit(0), Some(50));
		let s = r.suggestions();
		assert_eq!(s.first(), Some(&75));
		assert_eq!(s.last(), Some(&4800));
		let narrow = Resolutions::Range {
			min: 150,
			max: 450,
			step: 0,
		};
		assert_eq!(narrow.suggestions(), vec![150, 200, 300, 400]);
	}

	#[test]
	fn preview_resolution_follows_plt9() {
		let a4 = Area::new(215.9, 296.9);
		assert_eq!(
			Resolutions::List(vec![100, 200, 300]).preview(&a4),
			Some(100)
		);
		assert_eq!(Resolutions::List(vec![50, 75, 150]).preview(&a4), Some(75));
		assert_eq!(Resolutions::List(vec![300, 600]).preview(&a4), Some(300));
		assert_eq!(
			Resolutions::Range {
				min: 50,
				max: 6400,
				step: 25
			}
			.preview(&a4),
			Some(75)
		);
		// A large glass steps down to stay near a megapixel.
		let big = Area::new(432.0, 600.0);
		assert_eq!(Resolutions::List(vec![50, 75, 100]).preview(&big), Some(50));
	}

	#[test]
	fn insane_resolution_reports_become_empty_and_depths_default() {
		let src = SourceCaps {
			kind: SourceKind::Flatbed,
			device_value: "Flatbed".into(),
			area: Area::new(100.0, 100.0),
			modes: vec![],
			resolutions: Resolutions::Range {
				min: 600,
				max: 100,
				step: 0,
			},
			depths: vec![],
			native: NativeControls::default(),
			known: true,
		};
		let caps = Capabilities {
			sources: vec![src],
			current_source: 7,
			device_options: vec![],
		}
		.normalised();
		assert_eq!(caps.current_source, 0);
		assert_eq!(caps.sources[0].resolutions, Resolutions::List(vec![]));
		assert_eq!(caps.sources[0].depths, vec![8]);
	}
}
