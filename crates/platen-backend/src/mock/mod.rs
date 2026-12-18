// The mock backend: three fixture devices, a synthetic glass and scripted faults.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

mod fixtures;
mod scene;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use platen_core::{
	Capabilities, ColourMode, ColourSpace, DeviceId, OptionId, OptionValue, PageParams, Rect,
	ScanError, ScanRequest, SourceKind, ids, mm_to_pixels,
};

use crate::traits::{Backend, Device, DeviceInfo, ScanStream, SetOutcome};
use fixtures::{Fixture, fixture, report};
use scene::{Scene, hash};

pub use fixtures::{MOCK_FILM, MOCK_FLATBED, MOCK_OFFICE};

/// A scripted fault, set with [`MockBackend::with_fault`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
	/// `open` fails with `Busy`.
	Busy,
	/// `open` fails with `Offline`.
	Offline,
	/// `open` fails with `AccessDenied`.
	AccessDenied,
	/// `start` fails with `CoverOpen`.
	CoverOpen,
	/// The feeder jams when this many pages have been scanned in the session.
	JamAfterPages(u32),
	/// The feeder has no paper.
	EmptyFeeder,
	/// Every row takes this long to arrive.
	SlowRows(Duration),
	/// Reading fails with an I/O error when this row is reached.
	IoErrorAtRow(u32),
}

/// Behaviour that is not a fault.
#[derive(Clone, Debug)]
pub struct MockOptions {
	/// Seeds the synthetic pages; the same seed gives the same pixels.
	pub seed: u64,
	/// Lay a document page (text-like lines) on the glass.
	pub document_on_glass: bool,
	/// Sheets in the feeder when a device is opened.
	pub sheets: u32,
}

impl Default for MockOptions {
	fn default() -> Self {
		Self {
			seed: 0x504c_4154_454e,
			document_on_glass: false,
			sheets: 3,
		}
	}
}

/// A handle on the mock's cable and power, shared with the backend and every device it opened: a test or a driven scenario
/// unplugs a scanner or marks it busy while the app runs. An unplugged device is left out of discovery, fails to open with
/// `Offline` and, when already open, fails its next call with `Offline` (a scanner lost mid-use). A busy device opens with
/// `Busy`. Clones share the same state.
#[derive(Clone, Debug, Default)]
pub struct MockControl(Arc<Mutex<Plugs>>);

#[derive(Debug, Default)]
struct Plugs {
	unplugged: HashSet<DeviceId>,
	busy: HashSet<DeviceId>,
	jams: HashMap<DeviceId, Jam>,
	loads: HashMap<DeviceId, u32>,
	blank_backs: HashSet<DeviceId>,
}

/// A jam asked of a device through the control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Jam {
	/// Jam when this many more pages have been started; the device turns it into [`Jam::Live`] when it next starts a page.
	Armed(u32),
	/// Jammed once the device has started this many pages in all.
	Live(u32),
}

impl MockControl {
	/// A handle with everything plugged in and free.
	pub fn new() -> Self {
		Self::default()
	}

	fn plugs(&self) -> std::sync::MutexGuard<'_, Plugs> {
		self.0.lock().unwrap_or_else(PoisonError::into_inner)
	}

	/// Pulls the cable of `device`.
	pub fn unplug(&self, device: &str) {
		self.plugs().unplugged.insert(DeviceId::from(device));
	}

	/// Plugs `device` back in.
	pub fn plug(&self, device: &str) {
		self.plugs().unplugged.remove(&DeviceId::from(device));
	}

	/// Marks `device` as in use by another program, or free again.
	pub fn set_busy(&self, device: &str, busy: bool) {
		let mut plugs = self.plugs();
		if busy {
			plugs.busy.insert(DeviceId::from(device));
		} else {
			plugs.busy.remove(&DeviceId::from(device));
		}
	}

	/// Makes the feeder of `device` jam once `pages` more pages have been started (0: at the next page). The page that finds
	/// the jam fails with `FeederJam`, and so does every one after it until [`MockControl::clear_jam`].
	pub fn jam_after(&self, device: &str, pages: u32) {
		self.plugs()
			.jams
			.insert(DeviceId::from(device), Jam::Armed(pages));
	}

	/// Clears the jam of `device`: the feeder takes pages again.
	pub fn clear_jam(&self, device: &str) {
		self.plugs().jams.remove(&DeviceId::from(device));
	}

	/// Puts `sheets` sheets in the feeder of `device`, replacing what is left in it (0 empties it). The open device takes the
	/// new count at its next page.
	pub fn load_feeder(&self, device: &str, sheets: u32) {
		self.plugs().loads.insert(DeviceId::from(device), sheets);
	}

	/// Makes the back of every duplex sheet of `device` blank (an empty page), or puts the print back.
	pub fn set_blank_backs(&self, device: &str, blank: bool) {
		let mut plugs = self.plugs();
		if blank {
			plugs.blank_backs.insert(DeviceId::from(device));
		} else {
			plugs.blank_backs.remove(&DeviceId::from(device));
		}
	}

	/// Whether `device` is unplugged.
	pub fn is_unplugged(&self, device: &DeviceId) -> bool {
		self.plugs().unplugged.contains(device)
	}

	fn is_busy(&self, device: &DeviceId) -> bool {
		self.plugs().busy.contains(device)
	}

	/// What the device does with a jam asked of it: the page count at which it jams now, if any.
	fn jam_at(&self, device: &DeviceId, started: u32) -> Option<u32> {
		let mut plugs = self.plugs();
		match plugs.jams.get(device).copied() {
			None => None,
			Some(Jam::Armed(n)) => {
				plugs.jams.insert(device.clone(), Jam::Live(started + n));
				Some(started + n)
			}
			Some(Jam::Live(at)) => Some(at),
		}
	}

	fn take_load(&self, device: &DeviceId) -> Option<u32> {
		self.plugs().loads.remove(device)
	}

	fn blank_backs(&self, device: &DeviceId) -> bool {
		self.plugs().blank_backs.contains(device)
	}
}

/// A backend with three fixture devices: "Mock Flatbed", "Mock Office" and "Mock Film".
#[derive(Debug, Default)]
pub struct MockBackend {
	options: MockOptions,
	faults: HashMap<DeviceId, Vec<Fault>>,
	control: MockControl,
}

impl MockBackend {
	/// The three devices, no faults, delays off.
	pub fn new() -> Self {
		Self::default()
	}

	/// Replaces the behaviour options.
	pub fn with_options(mut self, options: MockOptions) -> Self {
		self.options = options;
		self
	}

	/// Uses `control` for the cable and the busy flag, so the caller can change them while the backend runs.
	pub fn with_control(mut self, control: MockControl) -> Self {
		self.control = control;
		self
	}

	/// Adds a scripted fault to one device.
	pub fn with_fault(mut self, device: &str, fault: Fault) -> Self {
		self.faults
			.entry(DeviceId::from(device))
			.or_default()
			.push(fault);
		self
	}
}

impl Backend for MockBackend {
	fn id(&self) -> &'static str {
		"mock"
	}

	fn discover(&mut self) -> Result<Vec<DeviceInfo>, ScanError> {
		Ok(fixtures::all_infos()
			.into_iter()
			.filter(|info| !self.control.is_unplugged(&info.id))
			.collect())
	}

	fn open(&mut self, device: &DeviceId) -> Result<Box<dyn Device>, ScanError> {
		let fx = fixture(device.0.as_str()).ok_or(ScanError::NoDevices)?;
		if self.control.is_unplugged(device) {
			return Err(ScanError::Offline);
		}
		if self.control.is_busy(device) {
			return Err(ScanError::Busy);
		}
		let faults = self.faults.get(device).cloned().unwrap_or_default();
		for f in &faults {
			match f {
				Fault::Busy => return Err(ScanError::Busy),
				Fault::Offline => return Err(ScanError::Offline),
				Fault::AccessDenied => return Err(ScanError::AccessDenied),
				_ => {}
			}
		}
		let sheets = if faults.contains(&Fault::EmptyFeeder) {
			0
		} else {
			self.options.sheets
		};
		let visited = vec![false; fx.sources.len()];
		let mode_value = fx.default_mode.to_owned();
		Ok(Box::new(MockDevice {
			fx,
			current: 0,
			visited: {
				let mut v = visited;
				v[0] = true;
				v
			},
			mode_value,
			options: self.options.clone(),
			faults,
			sheets,
			feed_limit: None,
			pages_started: 0,
			stack_from: 0,
			control: self.control.clone(),
			id: device.clone(),
		}))
	}
}

struct MockDevice {
	fx: Fixture,
	current: usize,
	visited: Vec<bool>,
	mode_value: String,
	options: MockOptions,
	faults: Vec<Fault>,
	sheets: u32,
	/// Set when the control loaded the feeder: the page count at which it runs empty, replacing `sheets`.
	feed_limit: Option<u32>,
	pages_started: u32,
	/// Where the stack in the feeder began: a fresh load gives the same pages again, whatever was scanned before.
	stack_from: u32,
	control: MockControl,
	id: DeviceId,
}

impl MockDevice {
	/// A scanner whose cable was pulled answers nothing.
	fn present(&self) -> Result<(), ScanError> {
		if self.control.is_unplugged(&self.id) {
			Err(ScanError::Offline)
		} else {
			Ok(())
		}
	}
}

impl Device for MockDevice {
	fn capabilities(&mut self) -> Result<Capabilities, ScanError> {
		self.present()?;
		Ok(report(
			&self.fx,
			self.current,
			&self.visited,
			&self.mode_value,
		))
	}

	fn set(&mut self, option: &OptionId, value: OptionValue) -> Result<SetOutcome, ScanError> {
		self.present()?;
		let invalid = || ScanError::InvalidValue {
			option: option.clone(),
		};
		match option.as_str() {
			ids::SOURCE => {
				let text = value.as_text().ok_or_else(invalid)?;
				let i = self
					.fx
					.sources
					.iter()
					.position(|s| s.device_value == text)
					.ok_or_else(invalid)?;
				self.current = i;
				self.visited[i] = true;
				Ok(SetOutcome {
					rounded: None,
					reload: !self.fx.lies_about_reload,
				})
			}
			ids::MODE => {
				let text = value.as_text().ok_or_else(invalid)?;
				if !self.fx.sources[self.current]
					.modes
					.iter()
					.any(|m| m.device_value == text)
				{
					return Err(invalid());
				}
				self.mode_value = text.to_owned();
				Ok(SetOutcome {
					rounded: None,
					reload: !self.fx.lies_about_reload,
				})
			}
			ids::RESOLUTION | ids::DEPTH => Ok(SetOutcome::default()),
			_ => {
				let opt = self
					.fx
					.options
					.iter_mut()
					.find(|o| o.id == *option)
					.ok_or_else(invalid)?;
				// A button is pressed with `Bool(true)`; it holds no value.
				if opt.kind == platen_core::OptionKind::Action {
					return match value {
						OptionValue::Bool(true) if opt.active && !opt.read_only => {
							Ok(SetOutcome::default())
						}
						_ => Err(invalid()),
					};
				}
				let fitted = opt.fit(&value).ok_or_else(invalid)?;
				let rounded = (fitted != value).then(|| fitted.clone());
				opt.value = Some(fitted);
				Ok(SetOutcome {
					rounded,
					reload: false,
				})
			}
		}
	}

	fn set_auto(&mut self, option: &OptionId) -> Result<SetOutcome, ScanError> {
		self.present()?;
		// Only an active, writable option the device offers an automatic choice for.
		let opt = self
			.fx
			.options
			.iter()
			.find(|o| o.id == *option)
			.ok_or_else(|| ScanError::InvalidValue {
				option: option.clone(),
			})?;
		if opt.auto && opt.active && !opt.read_only {
			Ok(SetOutcome::default())
		} else {
			Err(ScanError::Unsupported {
				what: format!("automatic value for {option}"),
			})
		}
	}

	fn start<'a>(
		&'a mut self,
		request: &ScanRequest,
	) -> Result<Box<dyn ScanStream + 'a>, ScanError> {
		let bad = |what: &str| ScanError::InvalidValue {
			option: OptionId::from(what),
		};
		self.present()?;
		if self.faults.contains(&Fault::CoverOpen) {
			return Err(ScanError::CoverOpen);
		}
		let src = self
			.fx
			.sources
			.iter()
			.find(|s| s.device_value == request.source_value)
			.ok_or_else(|| bad(ids::SOURCE))?;
		let kind = src.kind;
		let sides = if kind == SourceKind::FeederDuplex {
			2
		} else {
			1
		};
		if kind.is_feeder() {
			if let Some(sheets) = self.control.take_load(&self.id) {
				self.feed_limit = Some(self.pages_started + sheets * sides);
				self.stack_from = self.pages_started;
			}
			let limit = self.feed_limit.unwrap_or(self.sheets * sides);
			if self.pages_started >= limit {
				return Err(ScanError::FeederEmpty);
			}
			for f in &self.faults {
				if let Fault::JamAfterPages(n) = f
					&& self.pages_started >= *n
				{
					return Err(ScanError::FeederJam);
				}
			}
			if self
				.control
				.jam_at(&self.id, self.pages_started)
				.is_some_and(|at| self.pages_started >= at)
			{
				return Err(ScanError::FeederJam);
			}
		}
		if src.mode_value(&request.mode) != Some(request.mode_value.as_str()) {
			return Err(bad(ids::MODE));
		}
		if !src.resolutions.contains(request.resolution) {
			return Err(bad(ids::RESOLUTION));
		}
		let lineart = request.mode == ColourMode::Lineart;
		if !lineart
			&& !src.depths.contains(&request.depth)
			&& !(src.depths.is_empty() && request.depth == 8)
		{
			return Err(bad(ids::DEPTH));
		}
		let r = request.area;
		if !r.is_valid()
			|| !src.area.rect().contains(&r, 1e-6)
			|| src
				.area
				.min_size
				.is_some_and(|m| r.w < m - 1e-9 || r.h < m - 1e-9)
		{
			return Err(bad("area"));
		}
		let page = self.pages_started;
		self.pages_started += 1;
		let (space, depth) = match (&request.mode, lineart) {
			(_, true) => (ColourSpace::Grey, 1),
			(ColourMode::Grey, _) => (ColourSpace::Grey, request.depth),
			_ => (ColourSpace::Rgb, request.depth),
		};
		let height = mm_to_pixels(r.h, request.resolution);
		let params = PageParams {
			width: mm_to_pixels(r.w, request.resolution),
			height: if kind.is_feeder() && self.fx.feeder_height_unknown {
				None
			} else {
				Some(height)
			},
			space,
			depth,
			dpi: request.resolution,
		};
		let in_stack = page - self.stack_from;
		let seed = hash(self.options.seed ^ (u64::from(in_stack) * 0x1_0001));
		// The back of a duplex sheet is the odd page of the pair.
		let blank = kind == SourceKind::FeederDuplex
			&& in_stack % 2 == 1
			&& self.control.blank_backs(&self.id);
		let scene = Scene::new(
			kind,
			src.area.width,
			src.area.height,
			seed,
			self.options.document_on_glass,
			blank,
		);
		let delay = self.faults.iter().find_map(|f| {
			if let Fault::SlowRows(d) = f {
				Some(*d)
			} else {
				None
			}
		});
		let io_error_row = self.faults.iter().find_map(|f| {
			if let Fault::IoErrorAtRow(n) = f {
				Some(*n)
			} else {
				None
			}
		});
		Ok(Box::new(MockStream {
			params,
			height,
			area: r,
			scene,
			row: 0,
			delay,
			io_error_row,
			cancelled: false,
		}))
	}
}

struct MockStream {
	params: PageParams,
	height: u32,
	area: Rect,
	scene: Scene,
	row: u32,
	delay: Option<Duration>,
	io_error_row: Option<u32>,
	cancelled: bool,
}

impl MockStream {
	fn render_row(&self, y: u32, out: &mut Vec<u8>) {
		let mm = platen_core::MM_PER_INCH / f64::from(self.params.dpi);
		let ymm = self.area.y + (f64::from(y) + 0.5) * mm;
		let start = out.len();
		let (space, depth) = (self.params.space, self.params.depth);
		out.resize(start + self.params.bytes_per_row(), 0);
		let candidates = self.scene.row_shapes(ymm);
		for x in 0..self.params.width {
			let [r, g, b] =
				self.scene
					.sample(&candidates, self.area.x + (f64::from(x) + 0.5) * mm, ymm);
			let grey =
				((u32::from(r) * 299 + u32::from(g) * 587 + u32::from(b) * 114) / 1000) as u8;
			let x = x as usize;
			match (space, depth) {
				(ColourSpace::Grey, 1) => {
					if grey < 128 {
						out[start + x / 8] |= 0x80 >> (x % 8);
					}
				}
				(ColourSpace::Grey, 8) => out[start + x] = grey,
				(ColourSpace::Grey, _) => put16(out, start + x * 2, grey),
				(ColourSpace::Rgb, 8) => {
					out[start + x * 3..start + x * 3 + 3].copy_from_slice(&[r, g, b])
				}
				(ColourSpace::Rgb, _) => {
					put16(out, start + x * 6, r);
					put16(out, start + x * 6 + 2, g);
					put16(out, start + x * 6 + 4, b);
				}
			}
		}
	}
}

fn put16(out: &mut [u8], at: usize, v: u8) {
	let w = u16::from(v) * 257;
	out[at..at + 2].copy_from_slice(&w.to_le_bytes());
}

impl ScanStream for MockStream {
	fn params(&self) -> PageParams {
		self.params
	}

	fn read_rows(&mut self, buf: &mut Vec<u8>, max_rows: usize) -> Result<usize, ScanError> {
		if self.cancelled {
			return Err(ScanError::Cancelled);
		}
		let mut n = max_rows.min((self.height - self.row) as usize);
		if let Some(d) = self.delay
			&& !d.is_zero()
		{
			// About 100 ms of data per read, as a real backend's bounded read would give.
			let per_read =
				(Duration::from_millis(100).as_nanos() / d.as_nanos().max(1)).max(1) as usize;
			n = n.min(per_read);
		}
		if let Some(bad) = self.io_error_row {
			if self.row >= bad && bad < self.height {
				return Err(ScanError::Io {
					detail: "mock: injected read error".into(),
				});
			}
			n = n
				.min((bad - self.row) as usize)
				.max(usize::from(self.row < bad));
		}
		for i in 0..n {
			self.render_row(self.row + i as u32, buf);
		}
		if let Some(d) = self.delay {
			std::thread::sleep(d * n as u32);
		}
		self.row += n as u32;
		Ok(n)
	}

	fn cancel(&mut self) {
		self.cancelled = true;
	}
}
