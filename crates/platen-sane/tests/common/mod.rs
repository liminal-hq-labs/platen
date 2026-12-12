// A fake libsane: the `SaneLib` trait implemented in safe Rust, so no library and no scanner.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The fake serves any descriptor table, applies SANE's rules for setting (rounding with
//! `INEXACT`, `INVAL` for a string not in its list, strict geometry), logs every call, and produces
//! pages from a pattern the tests can recompute. It never talks to anything.

#![allow(dead_code)]

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use platen_sane::api::{
	Frame, Handle, RawConstraint, RawDevice, RawOption, RawParams, RawType, RawUnit, RawValue,
	SaneLib, SetResult, Status, cap, fix, info, unfix,
};
use platen_sane::mapping::Entry;

/// What the fake does besides the plain case.
#[derive(Clone, Debug, Default)]
pub struct Quirks {
	/// Refuse a geometry write that would leave `tl >= br` or a box under 1.3 mm.
	pub strict_geometry: bool,
	/// Report `lines = -1`.
	pub lines_unknown: bool,
	/// Send colour as three red, green, blue frames.
	pub three_pass: bool,
	/// Padding bytes at the end of each line.
	pub pad: usize,
	/// At most this many bytes per `sane_read` (zero for as many as asked).
	pub chunk: usize,
	/// A read after this many bytes fails with this status.
	pub fail_read: Option<(usize, Status)>,
	/// `sane_start` fails with these statuses, one per call, before it succeeds.
	pub start_statuses: VecDeque<Status>,
	/// The feeder runs out after this many pages (`NO_DOCS`).
	pub feeder_pages: Option<u32>,
	/// The `br-y` maximum and value when a source containing "ADF" is selected.
	pub feeder_height: Option<f64>,
	/// `sane_open` fails with this.
	pub open_status: Option<Status>,
	/// `sane_init` fails with this.
	pub init_status: Option<Status>,
}

/// The fake's state, shared with the test.
#[derive(Default)]
pub struct State {
	pub devices: Vec<RawDevice>,
	pub options: Vec<RawOption>,
	pub values: Vec<Option<RawValue>>,
	pub quirks: Quirks,
	/// Every call that matters, as text.
	pub log: Vec<String>,
	pub open_handles: i32,
	pub exits: u32,
	pub inits: u32,
	frame: usize,
	bytes_sent: usize,
	frame_bytes: usize,
	scanning: bool,
	pages_started: u32,
	/// Set options a test can read back.
	pub auto_calls: Vec<String>,
	pub pressed: Vec<String>,
}

/// The fake library; clone the `Arc` first to keep a view of its state.
pub struct FakeLib {
	pub state: Arc<Mutex<State>>,
}

impl FakeLib {
	/// A fake serving this table. Each entry's `raw.index` must be its position plus one.
	pub fn new(entries: Vec<Entry>, quirks: Quirks) -> (FakeLib, Arc<Mutex<State>>) {
		let state = State {
			devices: vec![RawDevice {
				name: "fake:0".into(),
				vendor: "Fake".into(),
				model: "Fake Scanner".into(),
				kind: "flatbed scanner".into(),
			}],
			options: entries.iter().map(|e| e.raw.clone()).collect(),
			values: entries.iter().map(|e| e.value.clone()).collect(),
			quirks,
			..State::default()
		};
		let state = Arc::new(Mutex::new(state));
		(
			FakeLib {
				state: Arc::clone(&state),
			},
			state,
		)
	}
}

impl State {
	fn pos(&self, name: &str) -> Option<usize> {
		self.options.iter().position(|o| o.name == name)
	}

	pub fn value(&self, name: &str) -> Option<RawValue> {
		self.pos(name).and_then(|p| self.values[p].clone())
	}

	pub fn number(&self, name: &str) -> Option<f64> {
		match self.value(name)? {
			RawValue::Int(v) => Some(f64::from(v)),
			RawValue::Fixed(v) => Some(unfix(v)),
			_ => None,
		}
	}

	pub fn text(&self, name: &str) -> Option<String> {
		match self.value(name)? {
			RawValue::Str(s) => Some(s),
			_ => None,
		}
	}

	/// The logged lines that start with `prefix`.
	pub fn calls(&self, prefix: &str) -> Vec<String> {
		self.log
			.iter()
			.filter(|l| l.starts_with(prefix))
			.cloned()
			.collect()
	}

	fn frame_geometry(&self) -> (u32, u32) {
		let get = |n: &str| self.number(n).unwrap_or(0.0);
		let px = |n: &str| {
			let p = self.pos(n).unwrap();
			self.options[p].unit == RawUnit::Pixel
		};
		let (w, h) = (get("br-x") - get("tl-x"), get("br-y") - get("tl-y"));
		if px("tl-x") {
			(w.round() as u32, h.round() as u32)
		} else {
			let dpi = self
				.number("resolution")
				.or(self.number("x-resolution"))
				.unwrap_or(100.0);
			(
				(w / 25.4 * dpi).round().max(1.0) as u32,
				(h / 25.4 * dpi).round().max(1.0) as u32,
			)
		}
	}

	/// What `sane_get_parameters` says for the current frame.
	pub fn params(&self) -> RawParams {
		let (w, h) = self.frame_geometry();
		let mode = self.text("mode").unwrap_or_else(|| "Color".into());
		let depth_opt = self.number("depth").map(|d| d as i32);
		let (format, depth, last) = if mode.to_lowercase().contains("lineart") {
			(Frame::Gray, 1, true)
		} else if mode.to_lowercase().contains("gray") {
			(Frame::Gray, depth_opt.unwrap_or(8), true)
		} else if self.quirks.three_pass {
			let f = [Frame::Red, Frame::Green, Frame::Blue][self.frame];
			(f, depth_opt.unwrap_or(8), self.frame == 2)
		} else {
			(Frame::Rgb, depth_opt.unwrap_or(8), true)
		};
		let channels = if format == Frame::Rgb { 3 } else { 1 };
		let row = (w as usize * channels * depth as usize).div_ceil(8);
		RawParams {
			format,
			last_frame: last,
			bytes_per_line: (row + self.quirks.pad) as i32,
			pixels_per_line: w as i32,
			lines: if self.quirks.lines_unknown {
				-1
			} else {
				h as i32
			},
			depth,
		}
	}
}

/// The pattern a page holds, so a test can recompute any row.
pub fn sample(x: u32, y: u32, channel: u32) -> u8 {
	((x * 3 + y * 5 + channel * 11) % 251) as u8
}

/// A row in Platen's layout (PLT-35) as the fake would have sent it, for a given format.
pub fn expected_row(width: u32, y: u32, channels: u32, depth: u8) -> Vec<u8> {
	match depth {
		1 => {
			let mut row = vec![0u8; (width as usize).div_ceil(8)];
			for x in 0..width {
				if (x + y).is_multiple_of(2) {
					row[x as usize / 8] |= 0x80 >> (x % 8);
				}
			}
			row
		}
		8 => {
			let mut row = Vec::with_capacity((width * channels) as usize);
			for x in 0..width {
				for c in 0..channels {
					row.push(sample(x, y, c));
				}
			}
			row
		}
		_ => (0..width)
			.flat_map(|x| {
				(0..channels).flat_map(move |c| (u16::from(sample(x, y, c)) * 257).to_le_bytes())
			})
			.collect(),
	}
}

impl State {
	/// The bytes of the current frame, from byte `from`, as the device sends them.
	fn frame_data(&self, from: usize, len: usize) -> Vec<u8> {
		let p = self.params();
		let stride = p.bytes_per_line as usize;
		let w = p.pixels_per_line as u32;
		let channel_of_frame = match p.format {
			Frame::Red => Some(0),
			Frame::Green => Some(1),
			Frame::Blue => Some(2),
			_ => None,
		};
		let channels = if p.format == Frame::Rgb { 3 } else { 1 };
		let mut out = Vec::with_capacity(len);
		let mut at = from;
		while at < from + len {
			let (y, off) = ((at / stride) as u32, at % stride);
			let mut row = match channel_of_frame {
				Some(c) => (0..w).map(|x| sample(x, y, c)).collect::<Vec<_>>(),
				None => expected_row_native(w, y, channels, p.depth as u8),
			};
			if channel_of_frame.is_some() && p.depth > 8 {
				row = row
					.iter()
					.flat_map(|v| (u16::from(*v) * 257).to_ne_bytes())
					.collect();
			}
			row.resize(stride, 0xEE);
			let take = (stride - off).min(from + len - at);
			out.extend_from_slice(&row[off..off + take]);
			at += take;
		}
		out
	}
}

/// Like `expected_row` but with host byte order for 16-bit, as libsane sends it.
fn expected_row_native(width: u32, y: u32, channels: u32, depth: u8) -> Vec<u8> {
	if depth <= 8 {
		return expected_row(width, y, channels, depth);
	}
	(0..width)
		.flat_map(|x| {
			(0..channels).flat_map(move |c| (u16::from(sample(x, y, c)) * 257).to_ne_bytes())
		})
		.collect()
}

fn word_of(v: &RawValue) -> i32 {
	match v {
		RawValue::Int(i) | RawValue::Fixed(i) => *i,
		RawValue::Bool(b) => i32::from(*b),
		RawValue::Str(_) => 0,
	}
}

impl SaneLib for FakeLib {
	fn init(&mut self) -> Result<(), Status> {
		let mut s = self.state.lock().unwrap();
		s.inits += 1;
		match s.quirks.init_status {
			Some(st) => Err(st),
			None => Ok(()),
		}
	}

	fn exit(&mut self) {
		self.state.lock().unwrap().exits += 1;
	}

	fn get_devices(&mut self) -> Result<Vec<RawDevice>, Status> {
		let mut s = self.state.lock().unwrap();
		s.log.push("get_devices".into());
		Ok(s.devices.clone())
	}

	fn open(&mut self, name: &str) -> Result<Handle, Status> {
		let mut s = self.state.lock().unwrap();
		s.log.push(format!("open {name}"));
		if let Some(st) = s.quirks.open_status {
			return Err(st);
		}
		if !s.devices.iter().any(|d| d.name == name) {
			return Err(Status::Inval);
		}
		s.open_handles += 1;
		Ok(Handle(1000 + s.open_handles as usize))
	}

	fn close(&mut self, _handle: Handle) {
		let mut s = self.state.lock().unwrap();
		s.log.push("close".into());
		s.open_handles -= 1;
	}

	fn option_count(&mut self, _handle: Handle) -> Result<i32, Status> {
		Ok(self.state.lock().unwrap().options.len() as i32 + 1)
	}

	fn descriptor(&mut self, _handle: Handle, index: i32) -> Option<RawOption> {
		let s = self.state.lock().unwrap();
		s.options.get((index - 1) as usize).cloned()
	}

	fn get_value(&mut self, _handle: Handle, option: &RawOption) -> Result<RawValue, Status> {
		let s = self.state.lock().unwrap();
		if option.inactive() {
			return Err(Status::Inval);
		}
		s.values[(option.index - 1) as usize]
			.clone()
			.ok_or(Status::Inval)
	}

	fn set_value(
		&mut self,
		_handle: Handle,
		option: &RawOption,
		value: &RawValue,
	) -> Result<SetResult, Status> {
		let mut s = self.state.lock().unwrap();
		let p = (option.index - 1) as usize;
		let current = s.options[p].clone();
		s.log.push(format!("set {} {:?}", current.name, value));
		if current.inactive() || current.cap & cap::SOFT_SELECT == 0 {
			return Err(Status::Inval);
		}
		let mut info_bits = 0;
		let held = match (&current.constraint, value) {
			(RawConstraint::StringList(list), RawValue::Str(t)) => {
				if !list.contains(t) {
					return Err(Status::Inval);
				}
				value.clone()
			}
			(RawConstraint::Range { min, max, quant }, RawValue::Int(v) | RawValue::Fixed(v)) => {
				let mut n = (*v).clamp(*min, *max);
				if *quant > 0 {
					n = min + ((n - min) as f64 / f64::from(*quant)).round() as i32 * quant;
					n = n.clamp(*min, *max);
				}
				if n != *v {
					info_bits |= info::INEXACT;
				}
				if current.kind == RawType::Fixed {
					RawValue::Fixed(n)
				} else {
					RawValue::Int(n)
				}
			}
			(RawConstraint::WordList(list), RawValue::Int(v) | RawValue::Fixed(v)) => {
				let n = *list.iter().min_by_key(|w| (**w - v).abs()).unwrap();
				if n != *v {
					info_bits |= info::INEXACT;
				}
				if current.kind == RawType::Fixed {
					RawValue::Fixed(n)
				} else {
					RawValue::Int(n)
				}
			}
			_ => value.clone(),
		};
		if s.quirks.strict_geometry
			&& matches!(current.name.as_str(), "tl-x" | "tl-y" | "br-x" | "br-y")
		{
			let old = s.values[p].clone();
			s.values[p] = Some(held.clone());
			let n = |s: &State, k: &str| s.number(k).unwrap_or(0.0);
			let bad = n(&s, "br-x") - n(&s, "tl-x") < 1.3 || n(&s, "br-y") - n(&s, "tl-y") < 1.3;
			if bad {
				s.values[p] = old;
				s.log.push("REJECTED".into());
				return Err(Status::Inval);
			}
		}
		s.values[p] = Some(held.clone());
		if current.name == "source" {
			info_bits |= info::RELOAD_OPTIONS;
			if let (Some(h), RawValue::Str(t)) = (s.quirks.feeder_height, &held) {
				let q = s.pos("br-y").unwrap();
				let feeder = t.contains("ADF");
				let max = if feeder { h } else { 296.926 };
				s.options[q].constraint = RawConstraint::Range {
					min: fix(1.35466),
					max: fix(max),
					quant: 0,
				};
				s.values[q] = Some(RawValue::Fixed(fix(max)));
			}
		}
		if current.name == "mode" {
			info_bits |= info::RELOAD_OPTIONS;
		}
		Ok(SetResult {
			info: info_bits,
			value: Some(held),
		})
	}

	fn set_auto(&mut self, _handle: Handle, option: &RawOption) -> Result<u32, Status> {
		let mut s = self.state.lock().unwrap();
		s.log.push(format!("set_auto {}", option.name));
		s.auto_calls.push(option.name.clone());
		Ok(0)
	}

	fn press(&mut self, _handle: Handle, option: &RawOption) -> Result<u32, Status> {
		let mut s = self.state.lock().unwrap();
		s.log.push(format!("press {}", option.name));
		s.pressed.push(option.name.clone());
		Ok(0)
	}

	fn parameters(&mut self, _handle: Handle) -> Result<RawParams, Status> {
		Ok(self.state.lock().unwrap().params())
	}

	fn start(&mut self, _handle: Handle) -> Result<(), Status> {
		let mut s = self.state.lock().unwrap();
		s.log.push("start".into());
		if let Some(st) = s.quirks.start_statuses.pop_front() {
			return Err(st);
		}
		let feeder = s.text("source").is_some_and(|t| t.contains("ADF"));
		if feeder && s.quirks.feeder_pages.is_some_and(|n| s.pages_started >= n) {
			return Err(Status::NoDocs);
		}
		if s.scanning {
			// The next frame of a three-pass page.
			s.frame += 1;
		} else {
			s.scanning = true;
			s.frame = 0;
			s.pages_started += 1;
		}
		s.bytes_sent = 0;
		let p = s.params();
		let lines = if s.quirks.lines_unknown {
			s.frame_geometry().1
		} else {
			p.lines as u32
		};
		s.frame_bytes = p.bytes_per_line as usize * lines as usize;
		Ok(())
	}

	fn read(&mut self, _handle: Handle, buf: &mut [u8]) -> Result<usize, Status> {
		let mut s = self.state.lock().unwrap();
		if let Some((after, st)) = s.quirks.fail_read
			&& s.bytes_sent >= after
		{
			return Err(st);
		}
		let left = s.frame_bytes - s.bytes_sent;
		if left == 0 {
			if s.params().last_frame {
				s.scanning = false;
			}
			return Err(Status::Eof);
		}
		let mut n = left.min(buf.len());
		if s.quirks.chunk > 0 {
			n = n.min(s.quirks.chunk);
		}
		if let Some((after, _)) = s.quirks.fail_read {
			n = n.min(after.saturating_sub(s.bytes_sent).max(1));
		}
		let data = s.frame_data(s.bytes_sent, n);
		buf[..n].copy_from_slice(&data);
		s.bytes_sent += n;
		s.log.push(format!("read {n}"));
		Ok(n)
	}

	fn cancel(&mut self, _handle: Handle) {
		let mut s = self.state.lock().unwrap();
		s.log.push("cancel".into());
		s.scanning = false;
	}
}

/// The Brother table with the fake's feeder height and ranges, as the contract suite needs.
pub fn brother_fake(quirks: Quirks) -> (FakeLib, Arc<Mutex<State>>) {
	let mut quirks = quirks;
	quirks.feeder_height.get_or_insert(355.6);
	let (lib, state) = FakeLib::new(platen_sane::fixtures::brother(), quirks);
	{
		let mut s = state.lock().unwrap();
		// Platen's defaults will ask for colour; the fixture's table is otherwise as recorded.
		s.devices[0].name = "escl:http://192.168.1.184:80".into();
		s.devices[0].vendor = "Brother".into();
		s.devices[0].model = "MFC-L8610CDW series".into();
	}
	(lib, state)
}

pub fn _use_word(v: &RawValue) -> i32 {
	word_of(v)
}
