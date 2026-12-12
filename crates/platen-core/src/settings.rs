// Scan settings, requests, and fitting settings to a device's capabilities.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::adjust::AdjustDefaults;
use crate::caps::{Capabilities, ColourMode, SourceCaps, SourceKind};
use crate::geometry::Rect;
use crate::option::{OptionId, OptionValue};

/// The ids of the first-class options, as SANE names them.
pub mod ids {
	/// The scan source.
	pub const SOURCE: &str = "source";
	/// The colour mode.
	pub const MODE: &str = "mode";
	/// The resolution in dpi.
	pub const RESOLUTION: &str = "resolution";
	/// The bit depth.
	pub const DEPTH: &str = "depth";
	/// Left edge of the scan area.
	pub const TL_X: &str = "tl-x";
	/// Top edge of the scan area.
	pub const TL_Y: &str = "tl-y";
	/// Right edge of the scan area.
	pub const BR_X: &str = "br-x";
	/// Bottom edge of the scan area.
	pub const BR_Y: &str = "br-y";
}

/// A setting that [`ScanSettings::validated`] had to change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingField {
	/// The source.
	Source,
	/// The colour mode.
	Mode,
	/// The bit depth.
	Depth,
	/// The resolution.
	Resolution,
	/// The scan area.
	Area,
	/// A device option, changed or dropped.
	Option(OptionId),
}

/// What a person has chosen. Re-validated against a device's capabilities whenever the source
/// changes or a saved value is loaded (PLT-17).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScanSettings {
	/// The source, by kind.
	pub source: SourceKind,
	/// The colour mode.
	pub mode: ColourMode,
	/// Bits per sample.
	pub depth: u8,
	/// Resolution in dpi.
	pub resolution: u32,
	/// The area to scan, in millimetres from the device's corner.
	pub area: Rect,
	/// Device option values by id.
	pub options: BTreeMap<OptionId, OptionValue>,
	/// The adjustment defaults new selections start from.
	pub adjust_defaults: AdjustDefaults,
}

/// One page to scan, with the device's own strings so a backend need not look them up.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScanRequest {
	/// The source kind.
	pub source: SourceKind,
	/// The string that selects the source.
	pub source_value: String,
	/// The colour mode.
	pub mode: ColourMode,
	/// The string that selects the mode.
	pub mode_value: String,
	/// Bits per sample.
	pub depth: u8,
	/// Resolution in dpi.
	pub resolution: u32,
	/// The area in millimetres.
	pub area: Rect,
	/// True for a preview scan.
	pub preview: bool,
	/// Device options to set before the scan, by id.
	pub options: Vec<(OptionId, OptionValue)>,
}

impl ScanSettings {
	/// Platen's own defaults for a device (PLT-26): the current source, colour if offered, 8 bits,
	/// 300 dpi or the nearest, the whole area.
	pub fn defaults_for(caps: &Capabilities) -> Self {
		let src = caps.current();
		let seed = ScanSettings {
			source: src.kind,
			mode: ColourMode::Colour,
			depth: 8,
			resolution: 300,
			area: src.area.rect(),
			options: BTreeMap::new(),
			adjust_defaults: AdjustDefaults::default(),
		};
		seed.validated(caps).0
	}

	/// Fits these settings to `caps`, returning the result and the fields that had to change.
	/// Validating a validated value changes nothing.
	pub fn validated(&self, caps: &Capabilities) -> (ScanSettings, Vec<SettingField>) {
		let mut changed = Vec::new();
		let mut out = self.clone();
		let src = match caps.source_of(self.source) {
			Some(s) => s,
			None => {
				let s = caps.current();
				out.source = s.kind;
				changed.push(SettingField::Source);
				s
			}
		};
		if src.mode_value(&self.mode).is_none() {
			out.mode = default_mode(src);
			changed.push(SettingField::Mode);
		}
		if !src.depths.contains(&self.depth) {
			out.depth = if src.depths.contains(&8) {
				8
			} else {
				src.depths.first().copied().unwrap_or(8)
			};
			changed.push(SettingField::Depth);
		}
		if let Some(dpi) = src.resolutions.fit(self.resolution)
			&& dpi != self.resolution
		{
			out.resolution = dpi;
			changed.push(SettingField::Resolution);
		}
		let area = if src.area.is_valid() && self.area.is_valid() {
			src.area.clamp_rect(self.area)
		} else if src.area.is_valid() {
			src.area.rect()
		} else {
			self.area
		};
		if area != self.area {
			out.area = area;
			changed.push(SettingField::Area);
		}
		out.options.clear();
		for (id, value) in &self.options {
			let fitted = caps
				.device_options
				.iter()
				.find(|o| o.id == *id)
				.and_then(|o| o.fit(value));
			match fitted {
				Some(v) => {
					if v != *value {
						changed.push(SettingField::Option(id.clone()));
					}
					out.options.insert(id.clone(), v);
				}
				None => changed.push(SettingField::Option(id.clone())),
			}
		}
		(out, changed)
	}

	/// The request for one page. A preview covers the whole area of the source at the preview
	/// resolution (PLT-9), 8 bits. `None` when `caps` does not offer the settings' source or mode
	/// (validate first).
	pub fn request(&self, caps: &Capabilities, preview: bool) -> Option<ScanRequest> {
		let src = caps.source_of(self.source)?;
		let mode_value = src.mode_value(&self.mode)?.to_owned();
		let (resolution, area, depth) = if preview {
			(
				src.resolutions
					.preview(&src.area)
					.unwrap_or(self.resolution),
				src.area.rect(),
				8,
			)
		} else {
			(self.resolution, self.area, self.depth)
		};
		Some(ScanRequest {
			source: src.kind,
			source_value: src.device_value.clone(),
			mode: self.mode.clone(),
			mode_value,
			depth: if src.depths.contains(&depth) {
				depth
			} else {
				src.depths[0]
			},
			resolution,
			area,
			preview,
			options: self
				.options
				.iter()
				.map(|(k, v)| (k.clone(), v.clone()))
				.collect(),
		})
	}
}

fn default_mode(src: &SourceCaps) -> ColourMode {
	[ColourMode::Colour, ColourMode::Grey, ColourMode::Lineart]
		.into_iter()
		.find(|m| src.mode_value(m).is_some())
		.or_else(|| src.modes.first().map(|m| m.mode.clone()))
		.unwrap_or(ColourMode::Colour)
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::caps::{ModeCaps, NativeControls, Resolutions};
	use crate::geometry::Area;
	use crate::option::{Constraint, DeviceOption, OptionKind};

	fn mode(m: ColourMode, v: &str) -> ModeCaps {
		ModeCaps {
			mode: m,
			device_value: v.into(),
		}
	}

	fn source(kind: SourceKind, value: &str, area: Area, res: Vec<u32>) -> SourceCaps {
		SourceCaps {
			kind,
			device_value: value.into(),
			area,
			modes: vec![
				mode(ColourMode::Lineart, "Lineart"),
				mode(ColourMode::Grey, "Gray"),
				mode(ColourMode::Colour, "Color"),
			],
			resolutions: Resolutions::List(res),
			depths: vec![8],
			native: NativeControls::default(),
			known: true,
		}
	}

	fn caps() -> Capabilities {
		let mut gain = DeviceOption::new("gain", "Gain", OptionKind::Int);
		gain.constraint = Constraint::Range {
			min: 0.0,
			max: 10.0,
			step: 0.0,
		};
		Capabilities {
			sources: vec![
				source(
					SourceKind::Flatbed,
					"Flatbed",
					Area {
						width: 215.9,
						height: 296.926,
						min_size: Some(1.35466),
						step: None,
					},
					vec![100, 200, 300, 600],
				),
				source(
					SourceKind::Feeder,
					"ADF",
					Area::new(215.9, 355.6),
					vec![100, 200, 300],
				),
			],
			current_source: 0,
			device_options: vec![gain],
		}
	}

	#[test]
	fn defaults_prefer_colour_over_the_devices_lineart() {
		let s = ScanSettings::defaults_for(&caps());
		assert_eq!(s.mode, ColourMode::Colour);
		assert_eq!(s.resolution, 300);
		assert_eq!(s.area, Rect::new(0.0, 0.0, 215.9, 296.926));
	}

	#[test]
	fn changing_source_clamps_resolution_and_area() {
		let c = caps();
		let mut s = ScanSettings::defaults_for(&c);
		s.resolution = 600;
		s.area = Rect::new(10.0, 10.0, 200.0, 290.0);
		s.source = SourceKind::Feeder;
		let (v, changed) = s.validated(&c);
		assert_eq!(v.resolution, 300);
		assert!(changed.contains(&SettingField::Resolution));
		assert!(v.area.bottom() <= 355.6 + 1e-9);
		// Back to the flatbed: the area is clamped again to the glass.
		let mut back = v.clone();
		back.source = SourceKind::Flatbed;
		back.area = Rect::new(0.0, 0.0, 215.9, 355.6);
		let (v2, ch2) = back.validated(&c);
		assert!(ch2.contains(&SettingField::Area));
		assert!(v2.area.bottom() <= 296.926 + 1e-9);
	}

	#[test]
	fn unknown_source_falls_back_and_validation_is_idempotent() {
		let c = caps();
		let mut s = ScanSettings::defaults_for(&c);
		s.source = SourceKind::Transparency;
		s.mode = ColourMode::Other("Weird".into());
		s.depth = 16;
		s.options.insert("gain".into(), OptionValue::Int(99));
		s.options.insert("ghost".into(), OptionValue::Int(1));
		let (v, changed) = s.validated(&c);
		assert_eq!(v.source, SourceKind::Flatbed);
		assert_eq!(v.mode, ColourMode::Colour);
		assert_eq!(v.depth, 8);
		assert_eq!(
			v.options.get(&OptionId::from("gain")),
			Some(&OptionValue::Int(10))
		);
		assert!(!v.options.contains_key(&OptionId::from("ghost")));
		assert!(changed.contains(&SettingField::Option("ghost".into())));
		assert_eq!(v.validated(&c), (v.clone(), vec![]));
	}

	#[test]
	fn preview_request_covers_the_glass_at_the_preview_resolution() {
		let c = caps();
		let s = ScanSettings::defaults_for(&c);
		let r = s.request(&c, true).unwrap();
		assert!(r.preview);
		assert_eq!(r.resolution, 100);
		assert_eq!(r.area, c.current().area.rect());
		assert_eq!(r.mode_value, "Color");
		let full = s.request(&c, false).unwrap();
		assert_eq!(full.resolution, 300);
	}
}
