// The option table to `Capabilities` mapping.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Turns a device's option descriptors and current values into Platen's capability model. Pure:
//! no library, no device. Every distrust rule that belongs here is applied (the rest live in
//! `platen-core`'s `Capabilities::normalised`, which the backend thread runs on every report).

use std::collections::HashMap;

use platen_core::{
	Area, Capabilities, ColourMode, Constraint, DeviceOption, ModeCaps, NativeControls, OptionKind,
	OptionValue, Resolutions, SourceCaps, SourceKind, Unit,
};

use crate::api::{RawConstraint, RawOption, RawType, RawUnit, RawValue, cap, unfix};
use crate::classify::{classify_mode, classify_source};
use crate::geometry::EdgeUnit;

/// A descriptor with the value read from the device now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
	/// The descriptor.
	pub raw: RawOption,
	/// The value, when the option is active, scalar and readable.
	pub value: Option<RawValue>,
}

/// Where the first-class options are in the option table (positions in the `entries` slice).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Layout {
	/// `source`.
	pub source: Option<usize>,
	/// `mode`.
	pub mode: Option<usize>,
	/// `depth`.
	pub depth: Option<usize>,
	/// `resolution`, or `x-resolution` on a device that has no single one.
	pub resolution: Option<usize>,
	/// `y-resolution`, only when `resolution` is `x-resolution`.
	pub resolution_y: Option<usize>,
	/// `tl-x`.
	pub tl_x: Option<usize>,
	/// `tl-y`.
	pub tl_y: Option<usize>,
	/// `br-x`.
	pub br_x: Option<usize>,
	/// `br-y`.
	pub br_y: Option<usize>,
	/// `preview`.
	pub preview: Option<usize>,
	/// `preview-in-gray`, hidden with `preview` but never set.
	pub preview_in_gray: Option<usize>,
}

impl Layout {
	/// Finds the first-class options by name and type.
	pub fn find(options: &[RawOption]) -> Layout {
		let by = |name: &str, ok: fn(RawType) -> bool| {
			options.iter().position(|o| o.name == name && ok(o.kind))
		};
		let string = |k: RawType| k == RawType::String;
		let number = |k: RawType| matches!(k, RawType::Int | RawType::Fixed);
		let boolean = |k: RawType| k == RawType::Bool;
		let mut layout = Layout {
			source: by("source", string),
			mode: by("mode", string),
			depth: by("depth", number),
			resolution: by("resolution", number),
			resolution_y: None,
			tl_x: by("tl-x", number),
			tl_y: by("tl-y", number),
			br_x: by("br-x", number),
			br_y: by("br-y", number),
			preview: by("preview", boolean),
			preview_in_gray: by("preview-in-gray", boolean),
		};
		if layout.resolution.is_none() {
			layout.resolution = by("x-resolution", number);
			if layout.resolution.is_some() {
				layout.resolution_y = by("y-resolution", number);
			}
		}
		layout
	}

	fn consumed(&self, position: usize) -> bool {
		[
			self.source,
			self.mode,
			self.depth,
			self.resolution,
			self.resolution_y,
			self.tl_x,
			self.tl_y,
			self.br_x,
			self.br_y,
			self.preview,
			self.preview_in_gray,
		]
		.contains(&Some(position))
	}

	/// The four geometry positions, when the device has all of them.
	pub fn geometry(&self) -> Option<[usize; 4]> {
		Some([self.tl_x?, self.tl_y?, self.br_x?, self.br_y?])
	}
}

/// What `build` returns.
#[derive(Clone, Debug, PartialEq)]
pub struct Built {
	/// The capability model, not yet normalised.
	pub caps: Capabilities,
	/// The `source` value in force now (empty when the device has no `source` option).
	pub source_value: String,
}

/// The sources seen so far, by the device's own string, so a source that is not selected now still
/// reports what it did when it was.
pub type SourceCache = HashMap<String, SourceCaps>;

/// A real value from a raw one, in the option's own unit.
pub fn number_of(raw: &RawValue) -> Option<f64> {
	match raw {
		RawValue::Int(v) => Some(f64::from(*v)),
		RawValue::Fixed(v) => Some(unfix(*v)),
		_ => None,
	}
}

/// The value as Platen holds it.
pub fn to_option_value(raw: &RawValue) -> OptionValue {
	match raw {
		RawValue::Bool(b) => OptionValue::Bool(*b),
		RawValue::Int(v) => OptionValue::Int(i64::from(*v)),
		RawValue::Fixed(v) => OptionValue::Number(unfix(*v)),
		RawValue::Str(s) => OptionValue::Text(s.clone()),
	}
}

fn unit_of(unit: RawUnit) -> Unit {
	match unit {
		RawUnit::None => Unit::None,
		RawUnit::Pixel => Unit::Pixel,
		RawUnit::Bit => Unit::Bit,
		RawUnit::Mm => Unit::Mm,
		RawUnit::Dpi => Unit::Dpi,
		RawUnit::Percent => Unit::Percent,
		RawUnit::Microsecond => Unit::Microsecond,
	}
}

fn constraint_of(option: &RawOption) -> Constraint {
	let fixed = option.kind == RawType::Fixed;
	let num = |v: i32| if fixed { unfix(v) } else { f64::from(v) };
	match &option.constraint {
		RawConstraint::None => Constraint::None,
		RawConstraint::Range { min, max, quant } => Constraint::Range {
			min: num(*min),
			max: num(*max),
			step: num(*quant),
		},
		RawConstraint::WordList(words) if fixed => {
			Constraint::NumberList(words.iter().map(|w| unfix(*w)).collect())
		}
		RawConstraint::WordList(words) => {
			Constraint::IntList(words.iter().map(|w| i64::from(*w)).collect())
		}
		RawConstraint::StringList(list) => Constraint::TextList(list.clone()),
	}
}

/// The scalar value of an entry as a real number.
fn value_number(entry: &Entry) -> Option<f64> {
	entry.value.as_ref().and_then(number_of)
}

fn text_value(entry: &Entry) -> Option<&str> {
	match &entry.value {
		Some(RawValue::Str(s)) => Some(s),
		_ => None,
	}
}

/// The entries that are not first-class, as device options in device order, with their groups.
fn device_options(entries: &[Entry], layout: &Layout) -> Vec<DeviceOption> {
	let mut out = Vec::new();
	let mut group: Option<String> = None;
	for (i, e) in entries.iter().enumerate() {
		let o = &e.raw;
		if o.kind == RawType::Group {
			group = (!o.title.is_empty()).then(|| o.title.clone());
			continue;
		}
		// Unnamed options cannot be addressed; vectors have no place in the model (gamma tables).
		if o.name.is_empty() || !o.is_scalar() || layout.consumed(i) {
			continue;
		}
		let kind = match o.kind {
			RawType::Bool => OptionKind::Bool,
			RawType::Int => OptionKind::Int,
			RawType::Fixed => OptionKind::Number,
			RawType::String => OptionKind::Text,
			RawType::Button => OptionKind::Action,
			RawType::Group => continue,
		};
		let mut d = DeviceOption::new(&o.name, &o.title, kind);
		d.description = o.desc.clone();
		d.group = group.clone();
		d.unit = unit_of(o.unit);
		d.constraint = constraint_of(o);
		d.value = e.value.as_ref().map(to_option_value);
		d.read_only = o.cap & cap::SOFT_SELECT == 0;
		d.advanced = o.cap & cap::ADVANCED != 0;
		d.auto = o.cap & cap::AUTOMATIC != 0;
		d.active = !o.inactive();
		out.push(d);
	}
	out
}

fn modes_of(entries: &[Entry], layout: &Layout) -> Vec<ModeCaps> {
	let Some(entry) = layout.mode.map(|i| &entries[i]) else {
		// No `mode` option: the device scans in one mode, which is taken to be colour.
		return vec![ModeCaps {
			mode: ColourMode::Colour,
			device_value: String::new(),
		}];
	};
	let names: Vec<String> = match &entry.raw.constraint {
		RawConstraint::StringList(list) if !entry.raw.inactive() && !list.is_empty() => {
			list.clone()
		}
		_ => text_value(entry)
			.map(|s| vec![s.to_owned()])
			.unwrap_or_default(),
	};
	let mut out: Vec<ModeCaps> = Vec::new();
	for name in names {
		let mut mode = classify_mode(&name);
		// The first string of each mode keeps it; later ones stay offered under their own label.
		if !matches!(mode, ColourMode::Other(_)) && out.iter().any(|m| m.mode == mode) {
			mode = ColourMode::Other(name.clone());
		}
		out.push(ModeCaps {
			mode,
			device_value: name,
		});
	}
	if out.is_empty() {
		out.push(ModeCaps {
			mode: ColourMode::Colour,
			device_value: String::new(),
		});
	}
	out
}

fn resolutions_of(entries: &[Entry], layout: &Layout) -> Resolutions {
	let Some(entry) = layout.resolution.map(|i| &entries[i]) else {
		return Resolutions::List(Vec::new());
	};
	let o = &entry.raw;
	let whole = |v: i32| -> u32 {
		let n = if o.kind == RawType::Fixed {
			unfix(v)
		} else {
			f64::from(v)
		};
		n.round().max(0.0) as u32
	};
	if !o.inactive() {
		match &o.constraint {
			RawConstraint::WordList(words) if !words.is_empty() => {
				return Resolutions::List(words.iter().map(|w| whole(*w)).collect());
			}
			RawConstraint::Range { min, max, quant } => {
				return Resolutions::Range {
					min: whole(*min),
					max: whole(*max),
					step: whole(*quant),
				};
			}
			_ => {}
		}
	}
	// Inactive, or no usable constraint: the one value in force, if it can be read.
	match value_number(entry) {
		Some(v) if v >= 1.0 => Resolutions::List(vec![v.round() as u32]),
		_ => Resolutions::List(Vec::new()),
	}
}

fn depths_of(entries: &[Entry], layout: &Layout) -> Vec<u8> {
	let Some(entry) = layout.depth.map(|i| &entries[i]) else {
		return Vec::new();
	};
	let o = &entry.raw;
	let mut words: Vec<i32> = match &o.constraint {
		RawConstraint::WordList(w) if !o.inactive() => w.clone(),
		_ => value_number(entry)
			.map(|v| vec![v as i32])
			.unwrap_or_default(),
	};
	words.sort_unstable();
	// Platen rasters hold 8 or 16 bits per sample; 1 is lineart, which the mode decides.
	// Depths of 10, 12 or 14 bits arrive in 16-bit containers and are offered as 16.
	let mut out: Vec<u8> = words
		.into_iter()
		.filter(|w| *w >= 8)
		.map(|w| if w == 8 { 8 } else { 16 })
		.collect();
	out.dedup();
	out
}

/// The geometry as an area, from the `tl` and `br` ranges.
fn area_of(entries: &[Entry], layout: &Layout, dpi: Option<f64>) -> Option<Area> {
	let [tl_x, tl_y, br_x, br_y] = layout.geometry()?;
	let span = |tl: usize, br: usize| -> Option<(f64, Option<f64>, Option<f64>)> {
		let (t, b) = (&entries[tl], &entries[br]);
		if t.raw.inactive() || b.raw.inactive() {
			return None;
		}
		let (
			RawConstraint::Range {
				min: tmin, quant, ..
			},
			RawConstraint::Range {
				min: bmin,
				max: bmax,
				..
			},
		) = (&t.raw.constraint, &b.raw.constraint)
		else {
			return None;
		};
		let unit = EdgeUnit::of(&b.raw, dpi)?;
		let (tmin, bmin, bmax) = (
			unit.to_mm(&t.raw, *tmin),
			unit.to_mm(&b.raw, *bmin),
			unit.to_mm(&b.raw, *bmax),
		);
		let width = bmax - tmin;
		if !(width.is_finite() && width > 0.0 && tmin.is_finite()) {
			return None;
		}
		let min = (bmin - tmin)
			.is_finite()
			.then_some(bmin - tmin)
			.filter(|m| *m > 0.0 && *m < width);
		let step = (*quant > 0)
			.then(|| unit.to_mm(&t.raw, *quant))
			.filter(|s| s.is_finite() && *s > 0.0 && *s < width);
		Some((width, min, step))
	};
	let (w, wmin, wstep) = span(tl_x, br_x)?;
	let (h, hmin, hstep) = span(tl_y, br_y)?;
	Some(Area {
		width: w,
		height: h,
		min_size: match (wmin, hmin) {
			(Some(a), Some(b)) => Some(a.max(b)),
			(a, b) => a.or(b),
		},
		step: wstep.or(hstep),
	})
}

/// The area to report when the device does not describe one: Letter, so the model stays valid.
/// The page parameters of the first scan say what the device really does.
pub const FALLBACK_AREA: (f64, f64) = (215.9, 279.4);

/// The smallest value the two top-left options accept, in device millimetres.
pub fn origin_of(entries: &[Entry], layout: &Layout, dpi: Option<f64>) -> (f64, f64) {
	let min = |i: Option<usize>| -> f64 {
		let Some(e) = i.map(|i| &entries[i]) else {
			return 0.0;
		};
		match (&e.raw.constraint, EdgeUnit::of(&e.raw, dpi)) {
			(RawConstraint::Range { min, .. }, Some(u)) if !e.raw.inactive() => {
				u.to_mm(&e.raw, *min)
			}
			_ => 0.0,
		}
	};
	(min(layout.tl_x), min(layout.tl_y))
}

/// The resolution in force, in dpi.
pub fn current_dpi(entries: &[Entry], layout: &Layout) -> Option<f64> {
	layout
		.resolution
		.and_then(|i| value_number(&entries[i]))
		.filter(|d| *d > 0.0)
}

fn native_of(entries: &[Entry]) -> NativeControls {
	let has = |names: &[&str]| {
		entries
			.iter()
			.any(|e| !e.raw.inactive() && e.raw.is_scalar() && names.contains(&e.raw.name.as_str()))
	};
	NativeControls {
		brightness: has(&["brightness"]),
		contrast: has(&["contrast"]),
		threshold: has(&["threshold"]),
		sharpen: has(&["sharpen"]),
		gamma: has(&["gamma", "analog-gamma"]),
	}
}

/// The classified sources of a `source` option, the first of each kind keeping it.
pub fn sources_of(entries: &[Entry], layout: &Layout) -> Vec<(String, SourceKind)> {
	let Some(entry) = layout.source.map(|i| &entries[i]) else {
		return vec![(String::new(), SourceKind::Flatbed)];
	};
	let names: Vec<String> = match &entry.raw.constraint {
		RawConstraint::StringList(list) if !entry.raw.inactive() && !list.is_empty() => {
			list.clone()
		}
		_ => text_value(entry)
			.map(|s| vec![s.to_owned()])
			.unwrap_or_default(),
	};
	let mut out: Vec<(String, SourceKind)> = Vec::new();
	for name in names {
		let mut kind = classify_source(&name);
		if kind != SourceKind::Other && out.iter().any(|(_, k)| *k == kind) {
			kind = SourceKind::Other;
		}
		out.push((name, kind));
	}
	if out.is_empty() {
		out.push((String::new(), SourceKind::Flatbed));
	}
	out
}

/// Builds the capability model. `cache` holds the sources seen on earlier reads and is updated
/// with the current one.
pub fn build(entries: &[Entry], cache: &mut SourceCache) -> Built {
	let layout = Layout::find(&entries.iter().map(|e| e.raw.clone()).collect::<Vec<_>>());
	let sources = sources_of(entries, &layout);
	let current_value = layout
		.source
		.and_then(|i| text_value(&entries[i]))
		.map(str::to_owned)
		.unwrap_or_else(|| sources[0].0.clone());
	let dpi = current_dpi(entries, &layout);
	let area = area_of(entries, &layout, dpi)
		.unwrap_or_else(|| Area::new(FALLBACK_AREA.0, FALLBACK_AREA.1));
	let current = sources
		.iter()
		.position(|(v, _)| *v == current_value)
		.unwrap_or(0);
	let here = SourceCaps {
		kind: sources[current].1,
		device_value: sources[current].0.clone(),
		area,
		modes: modes_of(entries, &layout),
		resolutions: resolutions_of(entries, &layout),
		depths: depths_of(entries, &layout),
		native: native_of(entries),
		known: true,
	};
	cache.insert(here.device_value.clone(), here.clone());
	let list = sources
		.iter()
		.enumerate()
		.map(|(i, (value, kind))| {
			if i == current {
				return here.clone();
			}
			match cache.get(value) {
				Some(seen) => SourceCaps {
					kind: *kind,
					..seen.clone()
				},
				// Not seen yet: the current source's report stands in, marked unknown.
				None => SourceCaps {
					kind: *kind,
					device_value: value.clone(),
					known: false,
					..here.clone()
				},
			}
		})
		.collect();
	Built {
		caps: Capabilities {
			sources: list,
			current_source: current,
			device_options: device_options(entries, &layout),
		},
		source_value: current_value,
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::api::fix;
	use crate::fixtures::*;

	fn built(entries: &[Entry]) -> Capabilities {
		build(entries, &mut SourceCache::new()).caps.normalised()
	}

	#[test]
	fn the_brother_worked_example() {
		let caps = built(&brother());
		let kinds: Vec<_> = caps.sources.iter().map(|s| s.kind).collect();
		assert_eq!(
			kinds,
			[
				SourceKind::Flatbed,
				SourceKind::Feeder,
				SourceKind::FeederDuplex
			]
		);
		assert_eq!(caps.current_source, 0);
		let glass = caps.current();
		assert!(glass.known);
		assert!(!caps.sources[1].known && !caps.sources[2].known);
		assert_eq!(glass.device_value, "Flatbed");
		assert!((glass.area.width - 215.9).abs() < 1e-3);
		assert!((glass.area.height - 296.926).abs() < 1e-3);
		assert!((glass.area.min_size.unwrap() - 1.35466).abs() < 1e-3);
		assert_eq!(
			glass.resolutions,
			Resolutions::List(vec![100, 200, 300, 600])
		);
		assert_eq!(glass.depths, vec![8], "no depth option means 8 bits");
		let modes: Vec<_> = glass
			.modes
			.iter()
			.map(|m| (m.mode.clone(), m.device_value.as_str()))
			.collect();
		assert_eq!(
			modes,
			[
				(ColourMode::Lineart, "Lineart"),
				(ColourMode::Grey, "Gray"),
				(ColourMode::Colour, "Color")
			]
		);
		// The four inactive options are kept but hidden, with no constraint and no native control.
		let hidden: Vec<_> = caps
			.device_options
			.iter()
			.map(|o| (o.id.as_str(), o.active, o.constraint.clone()))
			.collect();
		assert_eq!(hidden.len(), 4);
		assert!(
			hidden
				.iter()
				.all(|(_, active, c)| !active && *c == Constraint::None)
		);
		assert_eq!(glass.native, NativeControls::default());
		assert_eq!(caps.visible_options(true).count(), 0);
		// `preview` and `preview-in-gray` are not controls.
		assert!(
			caps.device_options
				.iter()
				.all(|o| !o.id.as_str().starts_with("preview"))
		);
	}

	#[test]
	fn the_source_cache_remembers_what_a_source_reported() {
		let mut cache = SourceCache::new();
		let first = build(&brother(), &mut cache);
		assert!(!first.caps.sources[1].known);
		let mut adf = brother();
		adf[3].value = Some(RawValue::Str("ADF".into()));
		adf[6].value = Some(RawValue::Fixed(fix(215.9)));
		adf[7].raw.constraint = mm((1.35466, 355.6, 0.0));
		adf[7].value = Some(RawValue::Fixed(fix(355.6)));
		let second = build(&adf, &mut cache);
		assert_eq!(second.caps.current_source, 1);
		assert!((second.caps.current().area.height - 355.6).abs() < 1e-3);
		// Back on the glass, the feeder keeps what it said.
		let third = build(&brother(), &mut cache);
		assert!(third.caps.sources[1].known);
		assert!((third.caps.sources[1].area.height - 355.6).abs() < 1e-3);
		assert_eq!(third.caps.sources[1].kind, SourceKind::Feeder);
	}

	/// A synthetic scanner: pixel geometry, a fixed-point resolution range, three-valued depth,
	#[test]
	fn a_synthetic_film_scanner_with_pixel_geometry_and_every_option_kind() {
		let caps = built(&synthetic_film());
		assert_eq!(caps.current_source, 1);
		assert_eq!(caps.current().kind, SourceKind::Transparency);
		// The second film string stays offered, as `Other`, with its own text.
		assert_eq!(caps.sources[2].kind, SourceKind::Other);
		assert_eq!(caps.sources[2].device_value, "Negative Film");
		let cur = caps.current();
		// Duplicates and unknown modes stay offered under their own labels.
		let modes: Vec<_> = cur.modes.iter().map(|m| m.mode.clone()).collect();
		assert_eq!(
			modes,
			[
				ColourMode::Colour,
				ColourMode::Other("24bit Color".into()),
				ColourMode::Grey,
				ColourMode::Lineart,
				ColourMode::Other("Halftone".into())
			]
		);
		// A 14-bit depth is offered as 16, and 1 (lineart) is not a depth.
		assert_eq!(cur.depths, vec![8, 16]);
		assert_eq!(
			cur.resolutions,
			Resolutions::Range {
				min: 50,
				max: 4800,
				step: 1
			}
		);
		// 1200 x 1800 pixels at 300 dpi is 101.6 x 152.4 mm.
		assert!((cur.area.width - 101.6).abs() < 1e-6, "{:?}", cur.area);
		assert!((cur.area.height - 152.4).abs() < 1e-6);
		let by = |id: &str| {
			caps.device_options
				.iter()
				.find(|o| o.id.as_str() == id)
				.unwrap()
		};
		assert_eq!(by("lamp-timeout").group.as_deref(), Some("Lamp"));
		assert!(by("lamp-timeout").advanced);
		assert_eq!(by("lamp-timeout").unit, Unit::Microsecond);
		assert!(by("exposure").auto);
		assert_eq!(by("exposure").value, Some(OptionValue::Number(50.0)));
		assert_eq!(by("calibrate").kind, OptionKind::Action);
		assert!(!by("calibrate").read_only);
		assert!(by("model").read_only);
		assert_eq!(
			by("model").value,
			Some(OptionValue::Text("Synthetic Film 9000".into()))
		);
		// The vector option has no place in the model.
		assert!(
			caps.device_options
				.iter()
				.all(|o| o.id.as_str() != "gamma-table")
		);
	}

	/// A feeder-only sheet scanner with `x-resolution` and `y-resolution`, an insane geometry
	#[test]
	fn a_synthetic_sheet_scanner_with_nothing_to_trust() {
		let entries = synthetic_sheetfed();
		let caps = built(&entries);
		let cur = caps.current();
		// No `source`: one flatbed-kind source with an empty value.
		assert_eq!(caps.sources.len(), 1);
		assert_eq!(cur.device_value, "");
		// An inactive mode offers only the value in force.
		assert_eq!(cur.modes.len(), 1);
		assert_eq!(cur.modes[0].mode, ColourMode::Grey);
		assert_eq!(cur.resolutions, Resolutions::List(vec![150, 300]));
		// Half a geometry (no `tl-y`) is no geometry: the fallback keeps the model valid.
		assert_eq!((cur.area.width, cur.area.height), FALLBACK_AREA);
		assert!(cur.area.is_valid());
		// `y-resolution` is consumed with `x-resolution`.
		assert!(caps.device_options.is_empty());
		let layout = Layout::find(&entries.iter().map(|e| e.raw.clone()).collect::<Vec<_>>());
		assert_eq!(layout.resolution, Some(1));
		assert_eq!(layout.resolution_y, Some(2));
	}

	#[test]
	fn a_range_the_device_cannot_mean_becomes_a_plain_advanced_field() {
		let entries = vec![
			entry(
				opt(
					1,
					"threshold",
					RawType::Int,
					RawUnit::None,
					SOFT,
					RawConstraint::Range {
						min: 9,
						max: 0,
						quant: 1,
					},
				),
				Some(RawValue::Int(5)),
			),
			entry(
				opt(
					2,
					"tl-x",
					RawType::Int,
					RawUnit::Mm,
					SOFT,
					RawConstraint::None,
				),
				Some(RawValue::Int(0)),
			),
		];
		let caps = built(&entries);
		let t = &caps.device_options[0];
		assert_eq!(t.constraint, Constraint::None);
		assert!(t.advanced);
		assert!(caps.current().native.threshold);
	}
}
