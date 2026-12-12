// Recorded and synthetic descriptor tables, for the mapping tests and the fake library.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Option tables as a device reports them: the Brother MFC-L8610CDW over eSCL, as recorded on
//! 2026-12-12 (`docs/scanner-capabilities.md`), and two synthetic ones. Test support, but public so
//! the integration tests' fake library can serve them.

use crate::api::{RawConstraint, RawOption, RawType, RawUnit, RawValue, cap, fix};
use crate::mapping::Entry;

/// A descriptor with an empty title and description.
pub fn opt(
	index: i32,
	name: &str,
	kind: RawType,
	unit: RawUnit,
	cap: u32,
	constraint: RawConstraint,
) -> RawOption {
	RawOption {
		index,
		name: name.into(),
		title: name.into(),
		desc: String::new(),
		kind,
		unit,
		size: if kind == RawType::String { 32 } else { 4 },
		cap,
		constraint,
	}
}

/// The capabilities of an ordinary settable, readable option.
pub const SOFT: u32 = cap::SOFT_SELECT | cap::SOFT_DETECT;

/// A string-list constraint.
pub fn strings(list: &[&str]) -> RawConstraint {
	RawConstraint::StringList(list.iter().map(|s| (*s).to_owned()).collect())
}

/// A descriptor with its current value.
pub fn entry(raw: RawOption, value: Option<RawValue>) -> Entry {
	Entry { raw, value }
}

/// A fixed-point range constraint from millimetre values.
pub fn mm(range: (f64, f64, f64)) -> RawConstraint {
	RawConstraint::Range {
		min: fix(range.0),
		max: fix(range.1),
		quant: fix(range.2),
	}
}

/// The Brother MFC-L8610CDW over eSCL, as `scanimage -A` printed it on 2026-12-12
/// (`docs/scanner-capabilities.md`), with the inactive options' uninitialised ranges.
pub fn brother() -> Vec<Entry> {
	let inactive = SOFT | cap::INACTIVE;
	let garbage = |a: i32, b: i32, q: i32| RawConstraint::Range {
		min: a,
		max: b,
		quant: q,
	};
	vec![
		entry(
			opt(1, "", RawType::Group, RawUnit::None, 0, RawConstraint::None),
			None,
		),
		entry(
			opt(
				2,
				"mode",
				RawType::String,
				RawUnit::None,
				SOFT,
				strings(&["Lineart", "Gray", "Color"]),
			),
			Some(RawValue::Str("Lineart".into())),
		),
		entry(
			opt(
				3,
				"resolution",
				RawType::Int,
				RawUnit::Dpi,
				SOFT,
				RawConstraint::WordList(vec![100, 200, 300, 600]),
			),
			Some(RawValue::Int(100)),
		),
		entry(
			opt(
				4,
				"source",
				RawType::String,
				RawUnit::None,
				SOFT,
				strings(&["Flatbed", "ADF", "ADF Duplex"]),
			),
			Some(RawValue::Str("Flatbed".into())),
		),
		entry(
			opt(
				5,
				"tl-x",
				RawType::Fixed,
				RawUnit::Mm,
				SOFT,
				mm((0.0, 214.545, 0.0)),
			),
			Some(RawValue::Fixed(0)),
		),
		entry(
			opt(
				6,
				"tl-y",
				RawType::Fixed,
				RawUnit::Mm,
				SOFT,
				mm((0.0, 295.571, 0.0)),
			),
			Some(RawValue::Fixed(0)),
		),
		entry(
			opt(
				7,
				"br-x",
				RawType::Fixed,
				RawUnit::Mm,
				SOFT,
				mm((1.35466, 215.9, 0.0)),
			),
			Some(RawValue::Fixed(fix(215.9))),
		),
		entry(
			opt(
				8,
				"br-y",
				RawType::Fixed,
				RawUnit::Mm,
				SOFT,
				mm((1.35466, 296.926, 0.0)),
			),
			Some(RawValue::Fixed(fix(296.926))),
		),
		entry(
			opt(
				9,
				"preview",
				RawType::Bool,
				RawUnit::None,
				SOFT,
				RawConstraint::None,
			),
			Some(RawValue::Bool(false)),
		),
		entry(
			opt(
				10,
				"preview-in-gray",
				RawType::Bool,
				RawUnit::None,
				SOFT,
				RawConstraint::None,
			),
			Some(RawValue::Bool(false)),
		),
		entry(
			opt(
				11,
				"brightness",
				RawType::Int,
				RawUnit::None,
				inactive,
				garbage(32_756, 760_726_072, 21_974),
			),
			None,
		),
		entry(
			opt(
				12,
				"contrast",
				RawType::Int,
				RawUnit::None,
				inactive,
				garbage(760_726_072, 21_974, 760_793_280),
			),
			None,
		),
		entry(
			opt(
				13,
				"sharpen",
				RawType::Int,
				RawUnit::None,
				inactive,
				garbage(0, 9, 0),
			),
			None,
		),
		entry(
			opt(
				14,
				"threshold",
				RawType::Int,
				RawUnit::None,
				inactive,
				garbage(9, 0, 1),
			),
			None,
		),
	]
}

/// two film sources, vectors, groups, a button and an automatic option.
pub fn synthetic_film() -> Vec<Entry> {
	let int_range = |a, b, q| RawConstraint::Range {
		min: a,
		max: b,
		quant: q,
	};
	vec![
		entry(
			opt(1, "", RawType::Group, RawUnit::None, 0, RawConstraint::None),
			None,
		),
		entry(
			opt(
				2,
				"source",
				RawType::String,
				RawUnit::None,
				SOFT,
				strings(&["Flatbed", "Positive Film", "Negative Film"]),
			),
			Some(RawValue::Str("Positive Film".into())),
		),
		entry(
			opt(
				3,
				"mode",
				RawType::String,
				RawUnit::None,
				SOFT,
				strings(&["Color", "24bit Color", "Gray", "Binary", "Halftone"]),
			),
			Some(RawValue::Str("Color".into())),
		),
		entry(
			opt(
				4,
				"depth",
				RawType::Int,
				RawUnit::Bit,
				SOFT,
				RawConstraint::WordList(vec![1, 8, 14, 16]),
			),
			Some(RawValue::Int(8)),
		),
		entry(
			opt(
				5,
				"resolution",
				RawType::Fixed,
				RawUnit::Dpi,
				SOFT,
				int_range(fix(50.0), fix(4800.0), fix(1.0)),
			),
			Some(RawValue::Fixed(fix(300.0))),
		),
		entry(
			opt(
				6,
				"tl-x",
				RawType::Int,
				RawUnit::Pixel,
				SOFT,
				int_range(0, 1199, 1),
			),
			Some(RawValue::Int(0)),
		),
		entry(
			opt(
				7,
				"tl-y",
				RawType::Int,
				RawUnit::Pixel,
				SOFT,
				int_range(0, 1799, 1),
			),
			Some(RawValue::Int(0)),
		),
		entry(
			opt(
				8,
				"br-x",
				RawType::Int,
				RawUnit::Pixel,
				SOFT,
				int_range(1, 1200, 1),
			),
			Some(RawValue::Int(1200)),
		),
		entry(
			opt(
				9,
				"br-y",
				RawType::Int,
				RawUnit::Pixel,
				SOFT,
				int_range(1, 1800, 1),
			),
			Some(RawValue::Int(1800)),
		),
		entry(
			opt(
				10,
				"Lamp",
				RawType::Group,
				RawUnit::None,
				0,
				RawConstraint::None,
			),
			None,
		),
		entry(
			opt(
				11,
				"lamp-timeout",
				RawType::Int,
				RawUnit::Microsecond,
				SOFT | cap::ADVANCED,
				int_range(0, 60, 1),
			),
			Some(RawValue::Int(15)),
		),
		entry(
			opt(
				12,
				"exposure",
				RawType::Fixed,
				RawUnit::Percent,
				SOFT | cap::AUTOMATIC,
				mm((0.0, 100.0, 0.0)),
			),
			Some(RawValue::Fixed(fix(50.0))),
		),
		entry(
			opt(
				13,
				"calibrate",
				RawType::Button,
				RawUnit::None,
				cap::SOFT_SELECT,
				RawConstraint::None,
			),
			None,
		),
		entry(
			{
				let mut v = opt(
					14,
					"gamma-table",
					RawType::Int,
					RawUnit::None,
					SOFT,
					int_range(0, 255, 1),
				);
				v.size = 4 * 256;
				v
			},
			None,
		),
		entry(
			opt(
				15,
				"model",
				RawType::String,
				RawUnit::None,
				cap::SOFT_DETECT,
				RawConstraint::None,
			),
			Some(RawValue::Str("Synthetic Film 9000".into())),
		),
	]
}

/// report and an inactive mode.
pub fn synthetic_sheetfed() -> Vec<Entry> {
	vec![
		entry(
			opt(
				1,
				"mode",
				RawType::String,
				RawUnit::None,
				SOFT | cap::INACTIVE,
				strings(&["Gray", "Color"]),
			),
			Some(RawValue::Str("Gray".into())),
		),
		entry(
			opt(
				2,
				"x-resolution",
				RawType::Int,
				RawUnit::Dpi,
				SOFT,
				RawConstraint::WordList(vec![150, 300]),
			),
			Some(RawValue::Int(300)),
		),
		entry(
			opt(
				3,
				"y-resolution",
				RawType::Int,
				RawUnit::Dpi,
				SOFT,
				RawConstraint::WordList(vec![150, 300]),
			),
			Some(RawValue::Int(300)),
		),
		entry(
			opt(
				4,
				"tl-x",
				RawType::Fixed,
				RawUnit::Mm,
				SOFT,
				mm((0.0, 0.0, 0.0)),
			),
			Some(RawValue::Fixed(0)),
		),
		entry(
			opt(
				5,
				"br-x",
				RawType::Fixed,
				RawUnit::Mm,
				SOFT,
				mm((50.0, 10.0, 0.0)),
			),
			Some(RawValue::Fixed(0)),
		),
	]
}
