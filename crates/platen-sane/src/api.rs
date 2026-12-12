// The safe face of libsane: owned data types and the `SaneLib` trait the backend is written against.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Everything the rest of the crate knows about libsane. The real implementation (`ffi`) is the
//! only code that touches raw pointers; tests supply a pure-Rust fake of [`SaneLib`], so the
//! backend can be tested with no library and no scanner.

/// A SANE status other than `SANE_STATUS_GOOD`, by its number in `sane.h`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
	/// `SANE_STATUS_UNSUPPORTED`.
	Unsupported,
	/// `SANE_STATUS_CANCELLED`.
	Cancelled,
	/// `SANE_STATUS_DEVICE_BUSY`.
	DeviceBusy,
	/// `SANE_STATUS_INVAL`.
	Inval,
	/// `SANE_STATUS_EOF`: the end of a frame, not a failure.
	Eof,
	/// `SANE_STATUS_JAMMED`.
	Jammed,
	/// `SANE_STATUS_NO_DOCS`.
	NoDocs,
	/// `SANE_STATUS_COVER_OPEN`.
	CoverOpen,
	/// `SANE_STATUS_IO_ERROR`.
	IoError,
	/// `SANE_STATUS_NO_MEM`.
	NoMem,
	/// `SANE_STATUS_ACCESS_DENIED`.
	AccessDenied,
	/// A number this table does not know.
	Other(i32),
}

impl Status {
	/// The status for a raw code; `None` for `SANE_STATUS_GOOD` (zero).
	pub fn from_code(code: i32) -> Option<Status> {
		Some(match code {
			0 => return None,
			1 => Status::Unsupported,
			2 => Status::Cancelled,
			3 => Status::DeviceBusy,
			4 => Status::Inval,
			5 => Status::Eof,
			6 => Status::Jammed,
			7 => Status::NoDocs,
			8 => Status::CoverOpen,
			9 => Status::IoError,
			10 => Status::NoMem,
			11 => Status::AccessDenied,
			other => Status::Other(other),
		})
	}

	/// The code in `sane.h`.
	pub fn code(self) -> i32 {
		match self {
			Status::Unsupported => 1,
			Status::Cancelled => 2,
			Status::DeviceBusy => 3,
			Status::Inval => 4,
			Status::Eof => 5,
			Status::Jammed => 6,
			Status::NoDocs => 7,
			Status::CoverOpen => 8,
			Status::IoError => 9,
			Status::NoMem => 10,
			Status::AccessDenied => 11,
			Status::Other(c) => c,
		}
	}
}

/// An open device, as the library numbers it. Opaque: the real library keeps a pointer here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Handle(pub usize);

/// One entry of `sane_get_devices`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawDevice {
	/// The name to open it with, for example `escl:http://192.168.1.184:80`.
	pub name: String,
	/// The maker.
	pub vendor: String,
	/// The model.
	pub model: String,
	/// SANE's device type text, for example `flatbed scanner`.
	pub kind: String,
}

/// `SANE_Value_Type`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RawType {
	/// `SANE_TYPE_BOOL`.
	Bool,
	/// `SANE_TYPE_INT`.
	Int,
	/// `SANE_TYPE_FIXED` (16.16).
	Fixed,
	/// `SANE_TYPE_STRING`.
	String,
	/// `SANE_TYPE_BUTTON`.
	Button,
	/// `SANE_TYPE_GROUP`.
	Group,
}

/// `SANE_Unit`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RawUnit {
	/// No unit.
	None,
	/// Pixels.
	Pixel,
	/// Bits.
	Bit,
	/// Millimetres.
	Mm,
	/// Dots per inch.
	Dpi,
	/// Percent.
	Percent,
	/// Microseconds.
	Microsecond,
}

/// The constraint of an option, with values in the option's own representation (fixed point is
/// still 16.16 here).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RawConstraint {
	/// `SANE_CONSTRAINT_NONE`.
	None,
	/// `SANE_CONSTRAINT_RANGE`.
	Range {
		/// Smallest value.
		min: i32,
		/// Largest value.
		max: i32,
		/// Step, or zero.
		quant: i32,
	},
	/// `SANE_CONSTRAINT_WORD_LIST`.
	WordList(Vec<i32>),
	/// `SANE_CONSTRAINT_STRING_LIST`.
	StringList(Vec<String>),
}

/// Capability bits (`SANE_CAP_*`).
pub mod cap {
	/// The frontend may set the value.
	pub const SOFT_SELECT: u32 = 1;
	/// Only the user may set it, at the device.
	pub const HARD_SELECT: u32 = 2;
	/// The frontend may read the value.
	pub const SOFT_DETECT: u32 = 4;
	/// Emulated by the backend.
	pub const EMULATED: u32 = 8;
	/// The device can choose the value itself.
	pub const AUTOMATIC: u32 = 16;
	/// Not relevant now.
	pub const INACTIVE: u32 = 32;
	/// For advanced users.
	pub const ADVANCED: u32 = 64;
}

/// Set-option result bits (`SANE_INFO_*`).
pub mod info {
	/// The value was rounded.
	pub const INEXACT: u32 = 1;
	/// Every descriptor may have changed.
	pub const RELOAD_OPTIONS: u32 = 2;
	/// The scan parameters may have changed.
	pub const RELOAD_PARAMS: u32 = 4;
}

/// An option descriptor, copied out of the library.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawOption {
	/// The option's number (zero is the count, and is never listed).
	pub index: i32,
	/// SANE's name; empty for a group.
	pub name: String,
	/// The short title.
	pub title: String,
	/// The long description.
	pub desc: String,
	/// The value type.
	pub kind: RawType,
	/// The unit.
	pub unit: RawUnit,
	/// The value's size in bytes (for a string, with its terminator).
	pub size: i32,
	/// `cap::*` bits.
	pub cap: u32,
	/// What the device accepts.
	pub constraint: RawConstraint,
}

impl RawOption {
	/// True when the device marks the option inactive.
	pub fn inactive(&self) -> bool {
		self.cap & cap::INACTIVE != 0
	}

	/// True when the value is one word (not a vector). Strings and buttons are not vectors.
	pub fn is_scalar(&self) -> bool {
		match self.kind {
			RawType::Bool => true,
			RawType::Int | RawType::Fixed => self.size == 4,
			RawType::String | RawType::Button | RawType::Group => true,
		}
	}
}

/// A value, as the library holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RawValue {
	/// `SANE_TYPE_BOOL`.
	Bool(bool),
	/// `SANE_TYPE_INT`.
	Int(i32),
	/// `SANE_TYPE_FIXED`, 16.16.
	Fixed(i32),
	/// `SANE_TYPE_STRING`.
	Str(String),
}

/// What `sane_control_option` answered to a set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetResult {
	/// `info::*` bits.
	pub info: u32,
	/// The value after the call (rounded if the device rounded it).
	pub value: Option<RawValue>,
}

/// The frame format of `sane_get_parameters`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Frame {
	/// One grey channel.
	Gray,
	/// Interleaved red, green, blue.
	Rgb,
	/// A red frame of a three-pass scan.
	Red,
	/// A green frame.
	Green,
	/// A blue frame.
	Blue,
}

/// `SANE_Parameters`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RawParams {
	/// The frame format.
	pub format: Frame,
	/// True for the last (or only) frame.
	pub last_frame: bool,
	/// Bytes in one line as the device sends it.
	pub bytes_per_line: i32,
	/// Pixels in one line.
	pub pixels_per_line: i32,
	/// Lines, or -1 when unknown.
	pub lines: i32,
	/// Bits per sample.
	pub depth: i32,
}

/// The calls the backend makes on libsane, in safe form. Every call is made on the backend thread
/// (PLT-6). A fake implements this in tests.
pub trait SaneLib: Send {
	/// `sane_init`, with an authorization callback that answers "no credentials".
	fn init(&mut self) -> Result<(), Status>;
	/// `sane_exit`.
	fn exit(&mut self);
	/// `sane_get_devices` (not local only).
	fn get_devices(&mut self) -> Result<Vec<RawDevice>, Status>;
	/// `sane_open`.
	fn open(&mut self, name: &str) -> Result<Handle, Status>;
	/// `sane_close`.
	fn close(&mut self, handle: Handle);
	/// How many options the device has (option zero's value), including option zero.
	fn option_count(&mut self, handle: Handle) -> Result<i32, Status>;
	/// `sane_get_option_descriptor`; `None` when the index is out of range.
	fn descriptor(&mut self, handle: Handle, index: i32) -> Option<RawOption>;
	/// `sane_control_option` with `SANE_ACTION_GET_VALUE`.
	fn get_value(&mut self, handle: Handle, option: &RawOption) -> Result<RawValue, Status>;
	/// `sane_control_option` with `SANE_ACTION_SET_VALUE`.
	fn set_value(
		&mut self,
		handle: Handle,
		option: &RawOption,
		value: &RawValue,
	) -> Result<SetResult, Status>;
	/// `sane_control_option` with `SANE_ACTION_SET_AUTO`. Returns the `info` bits.
	fn set_auto(&mut self, handle: Handle, option: &RawOption) -> Result<u32, Status>;
	/// Presses a button: `SANE_ACTION_SET_VALUE` with no value. Returns the `info` bits.
	fn press(&mut self, handle: Handle, option: &RawOption) -> Result<u32, Status>;
	/// `sane_get_parameters`.
	fn parameters(&mut self, handle: Handle) -> Result<RawParams, Status>;
	/// `sane_start`.
	fn start(&mut self, handle: Handle) -> Result<(), Status>;
	/// `sane_read` into `buf`. `Ok(0)` is "no data yet"; the end of a frame is `Err(Status::Eof)`.
	fn read(&mut self, handle: Handle, buf: &mut [u8]) -> Result<usize, Status>;
	/// `sane_cancel`.
	fn cancel(&mut self, handle: Handle);
}

/// 16.16 fixed point to a real number.
pub fn unfix(v: i32) -> f64 {
	f64::from(v) / 65536.0
}

/// A real number to 16.16 fixed point, rounded to nearest and saturating.
pub fn fix(v: f64) -> i32 {
	(v * 65536.0)
		.round()
		.clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn status_codes_round_trip() {
		assert_eq!(Status::from_code(0), None);
		for code in 1..=11 {
			assert_eq!(Status::from_code(code).map(Status::code), Some(code));
		}
		assert_eq!(Status::from_code(99), Some(Status::Other(99)));
	}

	#[test]
	fn fixed_point_round_trips_with_a_sixteenth_of_a_unit_of_error_at_most() {
		assert_eq!(fix(215.9), 14_149_222);
		assert!((unfix(fix(215.9)) - 215.9).abs() < 1e-4);
		assert_eq!(fix(-1.5), -98_304);
		assert_eq!(fix(1e12), i32::MAX);
	}
}
