// `SaneBackend`: libsane behind the `Backend` and `Device` traits.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Every call happens on the one backend thread (PLT-6): `Mutex` here is only the way to share
//! the library between the backend and the devices it opened, never to share it between threads.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use platen_backend::{Backend, Device, DeviceInfo, ScanStream, SetOutcome};
use platen_core::{
	Capabilities, ColourMode, DeviceId, OptionId, OptionValue, PageParams, Rect, ScanError,
	ScanRequest, ids,
};

use crate::api::{Handle, RawConstraint, RawOption, RawType, RawValue, SaneLib, cap, fix, info};
use crate::ffi::{DEFAULT_LIBRARY_NAMES, Libsane};
use crate::geometry::{Edge, EdgeUnit, Edges, plan};
use crate::group::{info_of, ordered};
use crate::mapping::{
	Entry, Layout, SourceCache, build, current_dpi, number_of, origin_of, to_option_value,
};
use crate::status::{Context, to_error};
use crate::stream::SaneStream;

const BACKEND_ID: &str = "sane";

/// The loaded library and the count of open devices, shared by the backend and its devices.
pub(crate) struct Shared {
	lib: Mutex<Box<dyn SaneLib>>,
	open: AtomicUsize,
}

impl Shared {
	pub(crate) fn lib(&self) -> MutexGuard<'_, Box<dyn SaneLib>> {
		self.lib.lock().unwrap_or_else(PoisonError::into_inner)
	}
}

impl Drop for Shared {
	fn drop(&mut self) {
		// `sane_exit` once, when the backend and every device are gone.
		self.lib().exit();
	}
}

enum LibSource {
	Dynamic(Vec<String>),
	Injected(Option<Box<dyn SaneLib>>),
}

/// The SANE backend. Cheap to build: libsane is loaded and initialised on the first `discover` or
/// `open`, and a missing library is a typed error then, never a crash (PLT-5).
pub struct SaneBackend {
	source: LibSource,
	shared: Option<Arc<Shared>>,
}

impl SaneBackend {
	/// The system's `libsane.so.1`.
	pub fn new() -> Self {
		Self::with_library_names(&DEFAULT_LIBRARY_NAMES)
	}

	/// A library found under another name or path (tests use a name that does not exist).
	pub fn with_library_names(names: &[&str]) -> Self {
		Self {
			source: LibSource::Dynamic(names.iter().map(|n| (*n).to_owned()).collect()),
			shared: None,
		}
	}

	/// A library supplied by the caller: a fake, so the backend runs with no libsane and no
	/// scanner.
	pub fn with_lib(lib: Box<dyn SaneLib>) -> Self {
		Self {
			source: LibSource::Injected(Some(lib)),
			shared: None,
		}
	}

	/// Whether the system's libsane can be loaded. Loads the library (running its loader initialisers, not `sane_init`) and
	/// keeps it mapped; the app asks this once to choose between SANE and the mock when `PLATEN_BACKEND` is `auto`.
	pub fn library_present() -> bool {
		Libsane::load(&DEFAULT_LIBRARY_NAMES).is_ok()
	}

	/// How many devices are open now. After every device is dropped this is zero.
	pub fn open_handles(&self) -> usize {
		self.shared
			.as_ref()
			.map_or(0, |s| s.open.load(Ordering::SeqCst))
	}

	fn shared(&mut self) -> Result<Arc<Shared>, ScanError> {
		if let Some(s) = &self.shared {
			return Ok(Arc::clone(s));
		}
		let no_backend = |detail: String| ScanError::NoBackend {
			backend: BACKEND_ID,
			detail,
		};
		let mut lib: Box<dyn SaneLib> = match &mut self.source {
			LibSource::Dynamic(names) => {
				let names: Vec<&str> = names.iter().map(String::as_str).collect();
				Box::new(Libsane::load(&names).map_err(no_backend)?)
			}
			LibSource::Injected(slot) => slot
				.take()
				.ok_or_else(|| no_backend("the supplied library is gone".into()))?,
		};
		lib.init()
			.map_err(|s| no_backend(format!("sane_init failed: {s:?}")))?;
		let shared = Arc::new(Shared {
			lib: Mutex::new(lib),
			open: AtomicUsize::new(0),
		});
		self.shared = Some(Arc::clone(&shared));
		Ok(shared)
	}
}

impl Default for SaneBackend {
	fn default() -> Self {
		Self::new()
	}
}

impl Backend for SaneBackend {
	fn id(&self) -> &'static str {
		BACKEND_ID
	}

	/// An empty list is `Ok`: "no scanner found" is a state, not a failure.
	fn discover(&mut self) -> Result<Vec<DeviceInfo>, ScanError> {
		let shared = self.shared()?;
		let raw = shared
			.lib()
			.get_devices()
			.map_err(|s| to_error(s, Context::Other))?;
		let infos: Vec<DeviceInfo> = raw.iter().map(info_of).collect();
		Ok(ordered(&infos))
	}

	fn open(&mut self, device: &DeviceId) -> Result<Box<dyn Device>, ScanError> {
		let shared = self.shared()?;
		let handle = shared
			.lib()
			.open(&device.0)
			.map_err(|s| to_error(s, Context::Open))?;
		shared.open.fetch_add(1, Ordering::SeqCst);
		let mut dev = SaneDevice {
			shared,
			handle,
			entries: Vec::new(),
			cache: SourceCache::new(),
		};
		// The first read tells whether the device answers at all; on failure `dev` is dropped and
		// the handle is closed.
		dev.read_all()?;
		Ok(Box::new(dev))
	}
}

/// An open device.
pub(crate) struct SaneDevice {
	pub(crate) shared: Arc<Shared>,
	pub(crate) handle: Handle,
	/// The descriptors and values as last read.
	pub(crate) entries: Vec<Entry>,
	cache: SourceCache,
}

impl Drop for SaneDevice {
	fn drop(&mut self) {
		self.shared.lib().close(self.handle);
		self.shared.open.fetch_sub(1, Ordering::SeqCst);
	}
}

fn invalid(id: &str) -> ScanError {
	ScanError::InvalidValue {
		option: OptionId::from(id),
	}
}

/// What an `OptionValue` means for this option, or `None` when it does not fit its type.
fn to_raw(option: &RawOption, value: &OptionValue) -> Option<RawValue> {
	match (option.kind, value) {
		(RawType::Bool, OptionValue::Bool(b)) => Some(RawValue::Bool(*b)),
		(RawType::Int, OptionValue::Int(v)) => i32::try_from(*v).ok().map(RawValue::Int),
		(RawType::Int, OptionValue::Number(v)) if v.is_finite() => Some(RawValue::Int(
			v.round().clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32,
		)),
		(RawType::Fixed, OptionValue::Number(v)) if v.is_finite() => Some(RawValue::Fixed(fix(*v))),
		(RawType::Fixed, OptionValue::Int(v)) => Some(RawValue::Fixed(fix(*v as f64))),
		(RawType::String, OptionValue::Text(t)) => Some(RawValue::Str(t.clone())),
		_ => None,
	}
}

impl SaneDevice {
	fn layout(&self) -> Layout {
		Layout::find(
			&self
				.entries
				.iter()
				.map(|e| e.raw.clone())
				.collect::<Vec<_>>(),
		)
	}

	/// Reads every descriptor and every readable value again (the rule for distrust: after a
	/// `source` or `mode` change, always, whatever the backend said).
	pub(crate) fn read_all(&mut self) -> Result<(), ScanError> {
		let mut lib = self.shared.lib();
		let count = lib
			.option_count(self.handle)
			.map_err(|s| to_error(s, Context::Other))?;
		let mut entries = Vec::new();
		for index in 1..count.max(1) {
			let Some(raw) = lib.descriptor(self.handle, index) else {
				continue;
			};
			let readable = !raw.inactive()
				&& raw.cap & cap::SOFT_DETECT != 0
				&& raw.is_scalar()
				&& !matches!(raw.kind, RawType::Group | RawType::Button);
			// A value that cannot be read leaves the option shown without one.
			let value = if readable {
				lib.get_value(self.handle, &raw).ok()
			} else {
				None
			};
			entries.push(Entry { raw, value });
		}
		self.entries = entries;
		let _ = build(&self.entries, &mut self.cache);
		Ok(())
	}

	fn position(&self, id: &str) -> Option<usize> {
		self.entries
			.iter()
			.position(|e| !e.raw.name.is_empty() && e.raw.name == id)
	}

	/// Writes one value, with the checks SANE would make anyway, and keeps `entries` current.
	/// Returns the info bits and the value the device holds now.
	fn write(
		&mut self,
		position: usize,
		value: RawValue,
		id: &str,
	) -> Result<(u32, Option<RawValue>), ScanError> {
		let raw = self.entries[position].raw.clone();
		if raw.inactive() || raw.cap & cap::SOFT_SELECT == 0 {
			return Err(invalid(id));
		}
		let result = self
			.shared
			.lib()
			.set_value(self.handle, &raw, &value)
			.map_err(|s| to_error(s, Context::Option(id)))?;
		let held = result.value.clone().unwrap_or(value);
		self.entries[position].value = Some(held.clone());
		if result.info & (info::RELOAD_OPTIONS | info::RELOAD_PARAMS) != 0 {
			self.read_all()?;
		}
		Ok((result.info, Some(held)))
	}

	fn outcome(
		info_bits: u32,
		held: Option<&RawValue>,
		convert: impl Fn(&RawValue) -> OptionValue,
	) -> SetOutcome {
		SetOutcome {
			rounded: (info_bits & info::INEXACT != 0)
				.then(|| held.map(convert))
				.flatten(),
			reload: info_bits & (info::RELOAD_OPTIONS | info::RELOAD_PARAMS) != 0,
		}
	}

	/// Sets `resolution` (and `y-resolution` when the device has the pair).
	fn set_resolution(
		&mut self,
		layout: &Layout,
		value: &OptionValue,
	) -> Result<SetOutcome, ScanError> {
		let id = ids::RESOLUTION;
		let Some(p) = layout.resolution else {
			return Err(invalid(id));
		};
		let raw = to_raw(&self.entries[p].raw, value).ok_or_else(|| invalid(id))?;
		let (bits, held) = self.write(p, raw.clone(), id)?;
		let mut out = Self::outcome(bits, held.as_ref(), |v| {
			OptionValue::Int(number_of(v).unwrap_or(0.0).round() as i64)
		});
		if let Some(y) = layout.resolution_y {
			// Re-read the pair's layout: the first write may have reloaded everything.
			let y_raw = to_raw(&self.entries[y].raw, value).ok_or_else(|| invalid(id))?;
			let (bits_y, _) = self.write(y, y_raw, "y-resolution")?;
			out.reload |= bits_y & (info::RELOAD_OPTIONS | info::RELOAD_PARAMS) != 0;
		}
		Ok(out)
	}

	/// The scan area as four device edges in millimetres, when the device has them all.
	fn edges(&self, layout: &Layout) -> Option<Edges> {
		let geometry = layout.geometry()?;
		let dpi = current_dpi(&self.entries, layout);
		let mm = |i: usize| -> Option<f64> {
			let e = &self.entries[geometry[i]];
			let unit = EdgeUnit::of(&e.raw, dpi)?;
			let raw = match e.value.as_ref()? {
				RawValue::Int(v) | RawValue::Fixed(v) => *v,
				_ => return None,
			};
			Some(unit.to_mm(&e.raw, raw))
		};
		Some(Edges {
			left: mm(0)?,
			top: mm(1)?,
			right: mm(2)?,
			bottom: mm(3)?,
		})
	}

	/// Writes the four edges in the order that never leaves an invalid state.
	fn set_area(&mut self, layout: &Layout, target: Edges) -> Result<(), ScanError> {
		let Some(current) = self.edges(layout) else {
			return Ok(());
		};
		let dpi = current_dpi(&self.entries, layout);
		let (min_left, min_top) = origin_of(&self.entries, layout, dpi);
		for (edge, mm) in plan(current, target, min_left, min_top) {
			// Positions can move after a reload, so look the option up again each time.
			let layout = self.layout();
			let Some(geometry) = layout.geometry() else {
				break;
			};
			let (position, id) = match edge {
				Edge::Left => (geometry[0], ids::TL_X),
				Edge::Top => (geometry[1], ids::TL_Y),
				Edge::Right => (geometry[2], ids::BR_X),
				Edge::Bottom => (geometry[3], ids::BR_Y),
			};
			let dpi = current_dpi(&self.entries, &layout);
			let raw = &self.entries[position].raw;
			let unit = EdgeUnit::of(raw, dpi).ok_or_else(|| invalid(id))?;
			let value = unit.from_mm(raw, mm);
			self.write(position, value, id)?;
		}
		Ok(())
	}

	fn set_inner(&mut self, id: &str, value: &OptionValue) -> Result<SetOutcome, ScanError> {
		let layout = self.layout();
		match id {
			ids::RESOLUTION => return self.set_resolution(&layout, value),
			ids::TL_X | ids::TL_Y | ids::BR_X | ids::BR_Y => {
				return self.set_one_edge(&layout, id, value);
			}
			ids::SOURCE if layout.source.is_none() => return self.synthetic(id, value),
			ids::MODE if layout.mode.is_none() => return self.synthetic(id, value),
			_ => {}
		}
		let position = self.position(id).ok_or_else(|| invalid(id))?;
		let raw = self.entries[position].raw.clone();
		if raw.kind == RawType::Button {
			// A button takes no value: `Bool(true)` presses it.
			return match value {
				OptionValue::Bool(true) => self.press(position, id),
				_ => Err(invalid(id)),
			};
		}
		let converted = to_raw(&raw, value).ok_or_else(|| invalid(id))?;
		let (bits, held) = self.write(position, converted, id)?;
		if matches!(id, ids::SOURCE | ids::MODE) {
			self.read_all()?;
		}
		Ok(Self::outcome(bits, held.as_ref(), to_option_value))
	}

	/// `source` or `mode` on a device that has no such option: the one synthesized value is the
	/// only one that is accepted.
	fn synthetic(&self, id: &str, value: &OptionValue) -> Result<SetOutcome, ScanError> {
		match value {
			OptionValue::Text(t) if t.is_empty() => Ok(SetOutcome::default()),
			_ => Err(invalid(id)),
		}
	}

	fn set_one_edge(
		&mut self,
		layout: &Layout,
		id: &str,
		value: &OptionValue,
	) -> Result<SetOutcome, ScanError> {
		let position = match id {
			ids::TL_X => layout.tl_x,
			ids::TL_Y => layout.tl_y,
			ids::BR_X => layout.br_x,
			_ => layout.br_y,
		}
		.ok_or_else(|| invalid(id))?;
		let mm = value
			.as_f64()
			.filter(|v| v.is_finite())
			.ok_or_else(|| invalid(id))?;
		let dpi = current_dpi(&self.entries, layout);
		let raw = self.entries[position].raw.clone();
		let unit = EdgeUnit::of(&raw, dpi).ok_or_else(|| invalid(id))?;
		let (bits, held) = self.write(position, unit.from_mm(&raw, mm), id)?;
		Ok(Self::outcome(bits, held.as_ref(), |v| {
			let n = match v {
				RawValue::Int(i) | RawValue::Fixed(i) => *i,
				_ => 0,
			};
			OptionValue::Number(unit.to_mm(&raw, n))
		}))
	}

	fn press(&mut self, position: usize, id: &str) -> Result<SetOutcome, ScanError> {
		let raw = self.entries[position].raw.clone();
		if raw.inactive() || raw.cap & cap::SOFT_SELECT == 0 {
			return Err(invalid(id));
		}
		let bits = self
			.shared
			.lib()
			.press(self.handle, &raw)
			.map_err(|s| to_error(s, Context::Option(id)))?;
		let reload = bits & (info::RELOAD_OPTIONS | info::RELOAD_PARAMS) != 0;
		if reload {
			self.read_all()?;
		}
		Ok(SetOutcome {
			rounded: None,
			reload,
		})
	}

	/// The raw string of the current `mode`, `source` or another string option.
	fn text_of(&self, position: Option<usize>) -> Option<String> {
		match self.entries.get(position?)?.value.as_ref()? {
			RawValue::Str(s) => Some(s.clone()),
			_ => None,
		}
	}

	/// The depth word to send for a wanted depth of 8 or 16 bits.
	fn device_depth(&self, position: usize, want: u8) -> Option<i32> {
		let option = &self.entries[position].raw;
		let words: Vec<i32> = match &option.constraint {
			RawConstraint::WordList(w) => w.clone(),
			RawConstraint::Range { min, max, quant } => {
				let step = (*quant).max(1) as usize;
				(*min..=*max).step_by(step).collect()
			}
			RawConstraint::None | RawConstraint::StringList(_) => {
				return Some(i32::from(want));
			}
		};
		if want == 8 {
			words.contains(&8).then_some(8)
		} else {
			words.iter().copied().filter(|w| *w > 8).max()
		}
	}

	/// Brings the device to the request: source, mode, depth, resolution, device options, then the
	/// area. Values that already match are not written.
	fn apply(&mut self, request: &ScanRequest) -> Result<(), ScanError> {
		let layout = self.layout();
		// 1. The source, because the others depend on it.
		match layout.source {
			Some(p) => {
				if self.text_of(Some(p)).as_deref() != Some(request.source_value.as_str()) {
					self.write(p, RawValue::Str(request.source_value.clone()), ids::SOURCE)?;
					self.read_all()?;
				}
			}
			None if !request.source_value.is_empty() => return Err(invalid(ids::SOURCE)),
			None => {}
		}
		// 2. Check the request against what this source offers now.
		let built = build(&self.entries, &mut self.cache);
		let caps = built.caps.normalised();
		let src = caps.current();
		if !src
			.modes
			.iter()
			.any(|m| m.device_value == request.mode_value)
		{
			return Err(invalid(ids::MODE));
		}
		let lineart = request.mode == ColourMode::Lineart;
		if !lineart && !src.depths.contains(&request.depth) {
			return Err(invalid(ids::DEPTH));
		}
		let res_known = match &src.resolutions {
			platen_core::Resolutions::List(v) => !v.is_empty(),
			platen_core::Resolutions::Range { .. } => true,
		};
		if res_known && !src.resolutions.contains(request.resolution) {
			return Err(invalid(ids::RESOLUTION));
		}
		let r: Rect = request.area;
		let glass = src.area.rect();
		let tolerance = 1e-3;
		if !r.is_valid()
			|| !glass.contains(&r, tolerance)
			|| src
				.area
				.min_size
				.is_some_and(|m| r.w < m - tolerance || r.h < m - tolerance)
		{
			return Err(invalid("area"));
		}
		// 3. Write what differs.
		let layout = self.layout();
		if let Some(p) = layout.mode
			&& !request.mode_value.is_empty()
			&& self.text_of(Some(p)).as_deref() != Some(request.mode_value.as_str())
		{
			self.write(p, RawValue::Str(request.mode_value.clone()), ids::MODE)?;
			self.read_all()?;
		}
		let layout = self.layout();
		if let Some(p) = layout.depth
			&& !lineart
			&& !self.entries[p].raw.inactive()
			&& let Some(word) = self.device_depth(p, request.depth)
			&& self.entries[p].value.as_ref().and_then(number_of) != Some(f64::from(word))
		{
			self.write(p, RawValue::Int(word), ids::DEPTH)?;
		}
		let layout = self.layout();
		if let Some(p) = layout.resolution
			&& res_known
			&& !self.entries[p].raw.inactive()
			&& self.entries[p]
				.value
				.as_ref()
				.and_then(number_of)
				.map(|v| v.round())
				!= Some(f64::from(request.resolution))
		{
			self.set_resolution(&layout, &OptionValue::Int(i64::from(request.resolution)))?;
		}
		let layout = self.layout();
		if let Some(p) = layout.preview
			&& !self.entries[p].raw.inactive()
			&& self.entries[p].raw.cap & cap::SOFT_SELECT != 0
			&& self.entries[p].value != Some(RawValue::Bool(request.preview))
		{
			self.write(p, RawValue::Bool(request.preview), "preview")?;
		}
		for (id, value) in &request.options {
			self.set_inner(id.as_str(), value)?;
		}
		let layout = self.layout();
		if layout.geometry().is_some() {
			let dpi = current_dpi(&self.entries, &layout);
			let (ox, oy) = origin_of(&self.entries, &layout, dpi);
			self.set_area(
				&layout,
				Edges {
					left: ox + r.x,
					top: oy + r.y,
					right: ox + r.right(),
					bottom: oy + r.bottom(),
				},
			)?;
		}
		Ok(())
	}
}

impl Device for SaneDevice {
	fn capabilities(&mut self) -> Result<Capabilities, ScanError> {
		self.read_all()?;
		Ok(build(&self.entries, &mut self.cache).caps.normalised())
	}

	fn set(&mut self, option: &OptionId, value: OptionValue) -> Result<SetOutcome, ScanError> {
		self.set_inner(option.as_str(), &value)
	}

	fn set_auto(&mut self, option: &OptionId) -> Result<SetOutcome, ScanError> {
		let id = option.as_str();
		let position = self.position(id).ok_or_else(|| invalid(id))?;
		let raw = self.entries[position].raw.clone();
		if raw.cap & cap::AUTOMATIC == 0 || raw.inactive() || raw.cap & cap::SOFT_SELECT == 0 {
			return Err(ScanError::Unsupported {
				what: format!("automatic value for {id}"),
			});
		}
		let bits = self
			.shared
			.lib()
			.set_auto(self.handle, &raw)
			.map_err(|s| to_error(s, Context::Option(id)))?;
		// The device chose the value: read it back, and everything else it may have moved.
		self.read_all()?;
		Ok(SetOutcome {
			rounded: None,
			reload: bits & (info::RELOAD_OPTIONS | info::RELOAD_PARAMS) != 0,
		})
	}

	fn start<'a>(
		&'a mut self,
		request: &ScanRequest,
	) -> Result<Box<dyn ScanStream + 'a>, ScanError> {
		self.read_all()?;
		self.apply(request)?;
		let start = self.shared.lib().start(self.handle);
		start.map_err(|s| to_error(s, Context::Start))?;
		let raw_params = match self.shared.lib().parameters(self.handle) {
			Ok(p) => p,
			Err(s) => {
				self.shared.lib().cancel(self.handle);
				return Err(to_error(s, Context::Read));
			}
		};
		let layout = self.layout();
		let dpi = current_dpi(&self.entries, &layout)
			.map_or(request.resolution, |d| d.round().max(1.0) as u32);
		let stream = SaneStream::begin(
			Arc::clone(&self.shared),
			self.handle,
			raw_params,
			dpi,
			request.source.is_feeder(),
		)?;
		Ok(Box::new(stream))
	}
}

/// The parameters of a page, for tests and the example.
pub fn page_params_text(p: &PageParams) -> String {
	format!(
		"{} x {} px, {:?}, {} bit, {} dpi",
		p.width,
		p.height.map_or_else(|| "?".to_owned(), |h| h.to_string()),
		p.space,
		p.depth,
		p.dpi
	)
}
