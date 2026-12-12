// The three traits every backend implements.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use platen_core::{
	Capabilities, DeviceId, OptionId, OptionValue, PageParams, ScanError, ScanRequest,
};

/// The most bytes one `read_rows` call should return, so cancel latency stays bounded
/// (`docs/architecture.md`, "Cancel").
pub const MAX_READ_BYTES: usize = 64 * 1024;

/// What kind of thing a discovered device is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceKind {
	/// A scanner.
	Scanner,
	/// A camera (`v4l`); hidden from the chooser by default.
	Camera,
}

/// A device found by discovery.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceInfo {
	/// The id to open it with.
	pub id: DeviceId,
	/// The maker.
	pub vendor: String,
	/// The model.
	pub model: String,
	/// How it is connected, as the backend says (`usb`, `escl`, ...), never translated.
	pub connection: String,
	/// Scanner or camera.
	pub kind: DeviceKind,
}

/// The answer to setting one option.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SetOutcome {
	/// The value the device took, when it rounded the one asked for (SANE `INEXACT`).
	pub rounded: Option<OptionValue>,
	/// True when the backend says every descriptor must be read again. The backend thread reads
	/// them again after `source` and `mode` whatever this says.
	pub reload: bool,
}

/// A source of devices. Every call is made on the backend thread, in order.
pub trait Backend: Send {
	/// A short stable id: "sane", "mock", later "escl", "gtx750".
	fn id(&self) -> &'static str;
	/// Finds devices. May take seconds (network probing).
	fn discover(&mut self) -> Result<Vec<DeviceInfo>, ScanError>;
	/// Opens one. Fails with `Busy`, `Offline` or `AccessDenied`.
	fn open(&mut self, device: &DeviceId) -> Result<Box<dyn Device>, ScanError>;
}

/// An open device.
pub trait Device: Send {
	/// What the device offers now, given the current option values. The report may be raw: the
	/// backend thread applies `Capabilities::normalised`.
	fn capabilities(&mut self) -> Result<Capabilities, ScanError>;
	/// Sets one option.
	fn set(&mut self, option: &OptionId, value: OptionValue) -> Result<SetOutcome, ScanError>;
	/// Asks the device to choose the option's value itself (SANE `SET_AUTO`; offered when the
	/// option's `auto` is true). A backend with no such thing refuses with `Unsupported`. To press a
	/// button option (`OptionKind::Action`), `set` it to `OptionValue::Bool(true)`.
	fn set_auto(&mut self, option: &OptionId) -> Result<SetOutcome, ScanError> {
		Err(ScanError::Unsupported {
			what: format!("automatic value for {option}"),
		})
	}
	/// Starts one page. For a feeder, call again until `ScanError::FeederEmpty`.
	fn start<'a>(
		&'a mut self,
		request: &ScanRequest,
	) -> Result<Box<dyn ScanStream + 'a>, ScanError>;
}

/// One page being read.
pub trait ScanStream {
	/// Geometry and pixel format. `height` is `None` when the device cannot say.
	fn params(&self) -> PageParams;
	/// Appends up to `max_rows` whole rows to `buf` and returns how many. `Ok(0)` is the end of the
	/// page.
	fn read_rows(&mut self, buf: &mut Vec<u8>, max_rows: usize) -> Result<usize, ScanError>;
	/// Stops the page. Safe to call at any point; idempotent.
	fn cancel(&mut self);
}
