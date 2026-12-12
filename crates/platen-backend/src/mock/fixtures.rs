// The three fixture devices and what each reports.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use platen_core::{
	Area, Capabilities, ColourMode, Constraint, DeviceId, DeviceOption, ModeCaps, NativeControls,
	OptionKind, OptionValue, Resolutions, SourceCaps, SourceKind, Unit,
};

use crate::traits::{DeviceInfo, DeviceKind};

/// The id of "Mock Flatbed".
pub const MOCK_FLATBED: &str = "mock:flatbed";
/// The id of "Mock Office".
pub const MOCK_OFFICE: &str = "mock:office";
/// The id of "Mock Film".
pub const MOCK_FILM: &str = "mock:film";

/// A fixture: what a device reports at rest, and how it behaves.
pub(crate) struct Fixture {
	pub info: DeviceInfo,
	/// The true sources, in device order.
	pub sources: Vec<SourceCaps>,
	/// Options that are not first-class.
	pub options: Vec<DeviceOption>,
	/// The mode the device starts in (its own default, which Platen overrides, PLT-26).
	pub default_mode: &'static str,
	/// SANE describes only the current source: the others read as unknown until selected.
	pub hide_unvisited: bool,
	/// A backend that says "no reload needed" after a source change anyway.
	pub lies_about_reload: bool,
	/// `threshold` is only active in lineart mode, with its nonsense range (Brother).
	pub threshold_follows_lineart: bool,
	/// A feeder cannot say how many lines a page has.
	pub feeder_height_unknown: bool,
}

fn info(id: &str, vendor: &str, model: &str, connection: &str) -> DeviceInfo {
	DeviceInfo {
		id: DeviceId::from(id),
		vendor: vendor.into(),
		model: model.into(),
		connection: connection.into(),
		kind: DeviceKind::Scanner,
	}
}

fn modes(entries: &[(ColourMode, &str)]) -> Vec<ModeCaps> {
	entries
		.iter()
		.map(|(m, v)| ModeCaps {
			mode: m.clone(),
			device_value: (*v).into(),
		})
		.collect()
}

fn source(
	kind: SourceKind,
	value: &str,
	area: Area,
	modes: Vec<ModeCaps>,
	resolutions: Resolutions,
	depths: Vec<u8>,
) -> SourceCaps {
	SourceCaps {
		kind,
		device_value: value.into(),
		area,
		modes,
		resolutions,
		depths,
		native: NativeControls::default(),
		known: true,
	}
}

fn int_option(id: &str, title: &str, min: f64, max: f64, step: f64, active: bool) -> DeviceOption {
	let mut o = DeviceOption::new(id, title, OptionKind::Int);
	o.constraint = Constraint::Range { min, max, step };
	o.value = Some(OptionValue::Int(0));
	o.active = active;
	o
}

pub(crate) fn fixture(id: &str) -> Option<Fixture> {
	match id {
		MOCK_FLATBED => Some(flatbed()),
		MOCK_OFFICE => Some(office()),
		MOCK_FILM => Some(film()),
		_ => None,
	}
}

pub(crate) fn all_infos() -> Vec<DeviceInfo> {
	[MOCK_FLATBED, MOCK_OFFICE, MOCK_FILM]
		.iter()
		.filter_map(|id| fixture(id))
		.map(|f| f.info)
		.collect()
}

fn flatbed() -> Fixture {
	Fixture {
		info: info(MOCK_FLATBED, "Platen", "Mock Flatbed", "mock"),
		sources: vec![source(
			SourceKind::Flatbed,
			"Flatbed",
			Area {
				width: 216.0,
				height: 297.0,
				min_size: Some(1.0),
				step: None,
			},
			modes(&[
				(ColourMode::Colour, "Color"),
				(ColourMode::Grey, "Gray"),
				(ColourMode::Lineart, "Lineart"),
			]),
			Resolutions::List(vec![75, 100, 150, 200, 300, 600, 1200]),
			vec![8, 16],
		)],
		options: vec![],
		default_mode: "Color",
		hide_unvisited: false,
		lies_about_reload: false,
		threshold_follows_lineart: false,
		feeder_height_unknown: false,
	}
}

/// Modelled on the Brother MFC-L8610CDW over eSCL (`docs/scanner-capabilities.md`).
fn office() -> Fixture {
	let m = || {
		modes(&[
			(ColourMode::Grey, "Gray"),
			(ColourMode::Colour, "Color"),
			(ColourMode::Lineart, "Lineart"),
		])
	};
	let res = || Resolutions::List(vec![100, 200, 300, 600]);
	let flat = Area {
		width: 215.9,
		height: 296.926,
		min_size: Some(1.35466),
		step: None,
	};
	let legal = Area {
		width: 215.9,
		height: 355.6,
		min_size: Some(1.35466),
		step: None,
	};
	// No depth option: the report is empty and normalisation makes it [8].
	let sources = vec![
		source(SourceKind::Flatbed, "Flatbed", flat, m(), res(), vec![]),
		source(SourceKind::Feeder, "ADF", legal, m(), res(), vec![]),
		source(
			SourceKind::FeederDuplex,
			"ADF Duplex",
			legal,
			m(),
			res(),
			vec![],
		),
	];
	// The four inactive options carry uninitialised-memory ranges; the rest of the list is as
	// the backend printed it.
	let mut brightness = int_option(
		"brightness",
		"Brightness",
		32_756.0,
		760_726_072.0,
		21_974.0,
		false,
	);
	brightness.advanced = true;
	let mut contrast = int_option(
		"contrast",
		"Contrast",
		760_726_072.0,
		21_974.0,
		760_793_280.0,
		false,
	);
	contrast.advanced = true;
	let mut sharpen = int_option("sharpen", "Sharpen", 0.0, 9.0, 0.0, false);
	sharpen.advanced = true;
	let mut threshold = int_option("threshold", "Threshold", 9.0, 0.0, 1.0, false);
	threshold.advanced = true;
	Fixture {
		info: info(MOCK_OFFICE, "Platen", "Mock Office", "mock"),
		sources,
		options: vec![brightness, contrast, sharpen, threshold],
		default_mode: "Lineart",
		hide_unvisited: true,
		lies_about_reload: true,
		threshold_follows_lineart: true,
		feeder_height_unknown: true,
	}
}

fn film() -> Fixture {
	let m = || modes(&[(ColourMode::Colour, "Color"), (ColourMode::Grey, "Gray")]);
	let flat = source(
		SourceKind::Flatbed,
		"Flatbed",
		Area {
			width: 216.0,
			height: 297.0,
			min_size: Some(1.0),
			step: None,
		},
		m(),
		Resolutions::List(vec![300, 600, 1200]),
		vec![8, 16],
	);
	let tpu = source(
		SourceKind::Transparency,
		"Transparency Unit",
		Area {
			width: 203.2,
			height: 254.0,
			min_size: Some(1.0),
			step: Some(0.1),
		},
		m(),
		Resolutions::Range {
			min: 50,
			max: 6400,
			step: 25,
		},
		vec![8, 16],
	);
	let grouped = |mut o: DeviceOption, g: &str| {
		o.group = Some(g.into());
		o
	};
	let mut film_type = DeviceOption::new("film-type", "Film type", OptionKind::Text);
	film_type.constraint =
		Constraint::TextList(vec!["Positive".into(), "Negative".into(), "Slide".into()]);
	film_type.value = Some(OptionValue::Text("Positive".into()));
	let mut ir = DeviceOption::new("infrared-clean", "Infrared clean", OptionKind::Bool);
	ir.value = Some(OptionValue::Bool(false));
	ir.advanced = true;
	let mut lamp = int_option("lamp-intensity", "Lamp intensity", 0.0, 100.0, 5.0, true);
	lamp.unit = Unit::Percent;
	let mut passes = DeviceOption::new("scan-passes", "Passes", OptionKind::Int);
	passes.constraint = Constraint::IntList(vec![1, 2, 4, 8, 16]);
	passes.value = Some(OptionValue::Int(1));
	let mut gamma = DeviceOption::new("gamma-value", "Gamma", OptionKind::Number);
	gamma.constraint = Constraint::NumberList(vec![1.0, 1.8, 2.2]);
	gamma.value = Some(OptionValue::Number(2.2));
	let mut focus = DeviceOption::new("focus", "Focus offset", OptionKind::Number);
	focus.constraint = Constraint::Range {
		min: 0.0,
		max: 10.0,
		step: 0.1,
	};
	focus.unit = Unit::Mm;
	focus.auto = true;
	focus.value = Some(OptionValue::Number(2.5));
	let mut warmup = DeviceOption::new("warmup-time", "Warm-up time", OptionKind::Int);
	warmup.constraint = Constraint::Range {
		min: 0.0,
		max: 60_000_000.0,
		step: 1000.0,
	};
	warmup.unit = Unit::Microsecond;
	warmup.value = Some(OptionValue::Int(0));
	let mut comment = DeviceOption::new("comment", "Comment", OptionKind::Text);
	comment.value = Some(OptionValue::Text(String::new()));
	comment.advanced = true;
	let mut serial = DeviceOption::new("serial", "Serial number", OptionKind::Text);
	serial.value = Some(OptionValue::Text("MOCK-0001".into()));
	serial.read_only = true;
	let calibrate = DeviceOption::new("calibrate", "Calibrate", OptionKind::Action);
	// Active, but with a range that cannot be meant: shown as a plain field in Advanced only.
	let mut gain = int_option("gain", "Gain", 9.0, 0.0, 1.0, true);
	gain.advanced = true;
	let mut inactive = int_option("lamp-warm", "Lamp warm", 700.0, 3.0, 2.0, false);
	inactive.advanced = true;
	Fixture {
		info: info(MOCK_FILM, "Platen", "Mock Film", "mock"),
		sources: vec![flat, tpu],
		options: vec![
			grouped(film_type, "Film"),
			grouped(ir, "Film"),
			grouped(lamp, "Lamp"),
			grouped(warmup, "Lamp"),
			passes,
			gamma,
			focus,
			comment,
			serial,
			calibrate,
			gain,
			inactive,
		],
		default_mode: "Color",
		hide_unvisited: false,
		lies_about_reload: false,
		threshold_follows_lineart: false,
		feeder_height_unknown: false,
	}
}

/// What a fixture reports for its current state, raw (not normalised).
pub(crate) fn report(
	fx: &Fixture,
	current: usize,
	visited: &[bool],
	mode_value: &str,
) -> Capabilities {
	let placeholder = fx.sources[0].area;
	let sources = fx
		.sources
		.iter()
		.enumerate()
		.map(|(i, s)| {
			let mut s = s.clone();
			if fx.hide_unvisited && !visited[i] {
				s.known = false;
				s.area = placeholder;
			}
			s
		})
		.collect();
	let mut device_options = fx.options.clone();
	if fx.threshold_follows_lineart
		&& let Some(t) = device_options
			.iter_mut()
			.find(|o| o.id.as_str() == "threshold")
	{
		t.active = mode_value == "Lineart";
	}
	Capabilities {
		sources,
		current_source: current,
		device_options,
	}
}
