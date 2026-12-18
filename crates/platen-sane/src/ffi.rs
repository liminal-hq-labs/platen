// The only module with `unsafe`: libsane's C interface, declared by hand from sane.h.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! `libsane.so.1` loaded at run time with `libloading` (PLT-5): never linked, never bundled. The
//! declarations are written by hand from `sane.h` (SANE 1.0 interface, no bindgen). Every unsafe
//! block says why it is sound. Pointers to library memory are copied into owned values before the
//! call returns, and an open device's pointer is kept as a plain number (`Handle`), so nothing
//! outside this module holds a raw pointer.

#![allow(unsafe_code)]

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::ptr;
use std::sync::{Condvar, Mutex, PoisonError};

use libloading::Library;

use crate::api::{
	Frame, Handle, RawConstraint, RawDevice, RawOption, RawParams, RawType, RawUnit, RawValue,
	SaneLib, SetResult, Status,
};

/// The library names tried in order: the versioned one every distribution ships first.
pub const DEFAULT_LIBRARY_NAMES: [&str; 2] = ["libsane.so.1", "libsane.so"];

type SaneStatus = c_int;
type AuthCallback = unsafe extern "C" fn(*const c_char, *mut c_char, *mut c_char);

#[repr(C)]
struct CDevice {
	name: *const c_char,
	vendor: *const c_char,
	model: *const c_char,
	kind: *const c_char,
}

#[repr(C)]
struct CRange {
	min: c_int,
	max: c_int,
	quant: c_int,
}

// A C union of three pointers; read according to `constraint_type`.
#[repr(C)]
union CConstraint {
	string_list: *const *const c_char,
	word_list: *const c_int,
	range: *const CRange,
}

#[repr(C)]
struct CDescriptor {
	name: *const c_char,
	title: *const c_char,
	desc: *const c_char,
	kind: c_int,
	unit: c_int,
	size: c_int,
	cap: c_int,
	constraint_type: c_int,
	constraint: CConstraint,
}

#[repr(C)]
struct CParameters {
	format: c_int,
	last_frame: c_int,
	bytes_per_line: c_int,
	pixels_per_line: c_int,
	lines: c_int,
	depth: c_int,
}

type InitFn = unsafe extern "C" fn(*mut c_int, Option<AuthCallback>) -> SaneStatus;
type ExitFn = unsafe extern "C" fn();
type GetDevicesFn = unsafe extern "C" fn(*mut *const *const CDevice, c_int) -> SaneStatus;
type OpenFn = unsafe extern "C" fn(*const c_char, *mut *mut c_void) -> SaneStatus;
type CloseFn = unsafe extern "C" fn(*mut c_void);
type DescriptorFn = unsafe extern "C" fn(*mut c_void, c_int) -> *const CDescriptor;
type ControlFn =
	unsafe extern "C" fn(*mut c_void, c_int, c_int, *mut c_void, *mut c_int) -> SaneStatus;
type ParametersFn = unsafe extern "C" fn(*mut c_void, *mut CParameters) -> SaneStatus;
type StartFn = unsafe extern "C" fn(*mut c_void) -> SaneStatus;
type ReadFn = unsafe extern "C" fn(*mut c_void, *mut u8, c_int, *mut c_int) -> SaneStatus;
type CancelFn = unsafe extern "C" fn(*mut c_void);

const ACTION_GET_VALUE: c_int = 0;
const ACTION_SET_VALUE: c_int = 1;
const ACTION_SET_AUTO: c_int = 2;

/// The authorization callback: SANE asks for credentials and Platen has none to give, so the user
/// name and password are empty and the backend answers `ACCESS_DENIED` (WP-PLT-9).
///
/// # Safety
/// Called by libsane with writable buffers of 128 bytes (`SANE_MAX_USERNAME_LEN`, `SANE_MAX_PASSWORD_LEN`) for the user name and the
/// password.
unsafe extern "C" fn no_credentials(
	_resource: *const c_char,
	user: *mut c_char,
	pass: *mut c_char,
) {
	// SAFETY: libsane documents both buffers as at least 128 bytes (`SANE_MAX_USERNAME_LEN`, `SANE_MAX_PASSWORD_LEN`); one byte is written.
	unsafe {
		if !user.is_null() {
			*user = 0;
		}
		if !pass.is_null() {
			*pass = 0;
		}
	}
}

/// Reads a possibly-null C string into an owned one (lossy for invalid UTF-8).
///
/// # Safety
/// `p` is null or points at a NUL-terminated string that stays valid for the call.
unsafe fn text(p: *const c_char) -> String {
	if p.is_null() {
		String::new()
	} else {
		// SAFETY: non-null and NUL-terminated by the caller's contract.
		unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
	}
}

fn check(code: SaneStatus) -> Result<(), Status> {
	match Status::from_code(code) {
		None => Ok(()),
		Some(s) => Err(s),
	}
}

/// libsane keeps its state in the process (one `sane_init` and `sane_exit` pair, one device list, not thread-safe), so only one
/// initialised `Libsane` may exist at a time. A second one waits in `init` until the first has exited. Without this, two
/// backends in one process (parallel tests) crashed with `free(): invalid pointer` (PLT-190). The app has exactly one.
struct ProcessSlot {
	taken: Mutex<bool>,
	free: Condvar,
}

static SLOT: ProcessSlot = ProcessSlot {
	taken: Mutex::new(false),
	free: Condvar::new(),
};

impl ProcessSlot {
	fn take(&self) {
		let mut taken = self.taken.lock().unwrap_or_else(PoisonError::into_inner);
		while *taken {
			taken = self
				.free
				.wait(taken)
				.unwrap_or_else(PoisonError::into_inner);
		}
		*taken = true;
	}

	fn give_back(&self) {
		*self.taken.lock().unwrap_or_else(PoisonError::into_inner) = false;
		self.free.notify_one();
	}
}

/// libsane, loaded.
pub struct Libsane {
	// Kept so the library stays mapped for as long as the function pointers below are used. It is
	// leaked on drop (see `Drop`), never closed.
	library: Option<Library>,
	init: InitFn,
	exit: ExitFn,
	get_devices: GetDevicesFn,
	open: OpenFn,
	close: CloseFn,
	descriptor: DescriptorFn,
	control: ControlFn,
	parameters: ParametersFn,
	start: StartFn,
	read: ReadFn,
	cancel: CancelFn,
	initialised: bool,
}

impl Libsane {
	/// Loads the first of `names` that opens, and resolves every function. The error is the
	/// loader's own text, for the "Scanning support is not installed" state.
	pub fn load(names: &[&str]) -> Result<Libsane, String> {
		let mut last = String::from("no library name given");
		for name in names {
			// SAFETY: loading a shared library runs its initialisers; libsane's are the ones every
			// SANE frontend runs, and the name is a fixed soname, not user input.
			match unsafe { Library::new(name) } {
				Ok(lib) => return Self::resolve(lib).map_err(|e| format!("{name}: {e}")),
				Err(e) => last = format!("{name}: {e}"),
			}
		}
		Err(last)
	}

	fn resolve(lib: Library) -> Result<Libsane, String> {
		// SAFETY (each `sym!` use): the symbol names and signatures are the SANE 1.0 interface
		// from sane.h, which every libsane exports; the copied function pointer stays valid
		// because `library` is kept and never unloaded.
		macro_rules! sym {
			($name:literal, $ty:ty) => {{
				let s: libloading::Symbol<'_, $ty> =
					unsafe { lib.get($name) }.map_err(|e| e.to_string())?;
				*s
			}};
		}
		let init = sym!(b"sane_init\0", InitFn);
		let exit = sym!(b"sane_exit\0", ExitFn);
		let get_devices = sym!(b"sane_get_devices\0", GetDevicesFn);
		let open = sym!(b"sane_open\0", OpenFn);
		let close = sym!(b"sane_close\0", CloseFn);
		let descriptor = sym!(b"sane_get_option_descriptor\0", DescriptorFn);
		let control = sym!(b"sane_control_option\0", ControlFn);
		let parameters = sym!(b"sane_get_parameters\0", ParametersFn);
		let start = sym!(b"sane_start\0", StartFn);
		let read = sym!(b"sane_read\0", ReadFn);
		let cancel = sym!(b"sane_cancel\0", CancelFn);
		Ok(Libsane {
			library: Some(lib),
			init,
			exit,
			get_devices,
			open,
			close,
			descriptor,
			control,
			parameters,
			start,
			read,
			cancel,
			initialised: false,
		})
	}

	fn ptr(handle: Handle) -> *mut c_void {
		handle.0 as *mut c_void
	}

	/// One `sane_control_option` call on `buf`, which is the value's storage (or null).
	fn control_raw(
		&mut self,
		handle: Handle,
		index: i32,
		action: c_int,
		buf: *mut c_void,
	) -> Result<u32, Status> {
		let mut info: c_int = 0;
		// SAFETY: `handle` came from `sane_open` and is not closed; `buf` is null or points at
		// storage at least as large as the option's `size`, which every caller allocates from the
		// descriptor; `info` is a valid out-pointer.
		let code = unsafe { (self.control)(Self::ptr(handle), index, action, buf, &mut info) };
		check(code)?;
		Ok(info as u32)
	}
}

impl Drop for Libsane {
	fn drop(&mut self) {
		if self.initialised {
			// SAFETY: `sane_init` succeeded and `sane_exit` has not been called yet.
			unsafe { (self.exit)() };
			self.initialised = false;
			SLOT.give_back();
		}
		// Not unloaded: backends may leave a worker thread winding down (for example the
		// `airscan` one), and unmapping their code under it would crash. The process is ending
		// or the library is staying anyway.
		if let Some(lib) = self.library.take() {
			std::mem::forget(lib);
		}
	}
}

fn value_buffer(option: &RawOption) -> Vec<u8> {
	// A string needs its full size; a word is four bytes. Never smaller than a word so a
	// misreported size cannot make the library write past the end.
	vec![0u8; (option.size.max(4) as usize) + 1]
}

fn read_value(option: &RawOption, buf: &[u8]) -> Option<RawValue> {
	let word = || i32::from_ne_bytes([buf[0], buf[1], buf[2], buf[3]]);
	match option.kind {
		RawType::Bool => Some(RawValue::Bool(word() != 0)),
		RawType::Int => Some(RawValue::Int(word())),
		RawType::Fixed => Some(RawValue::Fixed(word())),
		RawType::String => {
			let end = buf.iter().position(|b| *b == 0).unwrap_or(buf.len());
			Some(RawValue::Str(
				String::from_utf8_lossy(&buf[..end]).into_owned(),
			))
		}
		RawType::Button | RawType::Group => None,
	}
}

fn write_value(option: &RawOption, value: &RawValue, buf: &mut [u8]) -> Result<(), Status> {
	match (option.kind, value) {
		(RawType::Bool, RawValue::Bool(b)) => {
			buf[..4].copy_from_slice(&i32::from(*b).to_ne_bytes());
		}
		(RawType::Int, RawValue::Int(v)) | (RawType::Fixed, RawValue::Fixed(v)) => {
			buf[..4].copy_from_slice(&v.to_ne_bytes());
		}
		(RawType::String, RawValue::Str(s)) => {
			let bytes = s.as_bytes();
			let room = (option.size.max(1) as usize) - 1;
			let n = bytes.len().min(room);
			buf[..n].copy_from_slice(&bytes[..n]);
			buf[n] = 0;
		}
		_ => return Err(Status::Inval),
	}
	Ok(())
}

impl SaneLib for Libsane {
	fn init(&mut self) -> Result<(), Status> {
		if self.initialised {
			return Ok(());
		}
		SLOT.take();
		let mut version: c_int = 0;
		// SAFETY: `version` is a valid out-pointer and the callback has the signature libsane
		// expects. Called once per `Libsane`, on the backend thread, and only while this `Libsane`
		// holds the process slot, so no other `sane_init` is running.
		let code = unsafe { (self.init)(&mut version, Some(no_credentials)) };
		if let Err(status) = check(code) {
			SLOT.give_back();
			return Err(status);
		}
		self.initialised = true;
		Ok(())
	}

	fn exit(&mut self) {
		if self.initialised {
			// SAFETY: initialised and not yet exited.
			unsafe { (self.exit)() };
			self.initialised = false;
			SLOT.give_back();
		}
	}

	fn get_devices(&mut self) -> Result<Vec<RawDevice>, Status> {
		let mut list: *const *const CDevice = ptr::null();
		// SAFETY: `list` is a valid out-pointer; libsane has been initialised.
		let code = unsafe { (self.get_devices)(&mut list, 0) };
		check(code)?;
		let mut out = Vec::new();
		if list.is_null() {
			return Ok(out);
		}
		let mut at = list;
		loop {
			// SAFETY: the list is a NULL-terminated array that stays valid until the next call
			// into libsane; each entry is read and copied before then.
			let entry = unsafe { *at };
			if entry.is_null() {
				break;
			}
			// SAFETY: a non-null entry points at a valid `SANE_Device` whose strings are
			// NUL-terminated (or null).
			unsafe {
				out.push(RawDevice {
					name: text((*entry).name),
					vendor: text((*entry).vendor),
					model: text((*entry).model),
					kind: text((*entry).kind),
				});
				at = at.add(1);
			}
		}
		Ok(out)
	}

	fn open(&mut self, name: &str) -> Result<Handle, Status> {
		let c = CString::new(name).map_err(|_| Status::Inval)?;
		let mut handle: *mut c_void = ptr::null_mut();
		// SAFETY: `c` is NUL-terminated and outlives the call; `handle` is a valid out-pointer.
		let code = unsafe { (self.open)(c.as_ptr(), &mut handle) };
		check(code)?;
		if handle.is_null() {
			return Err(Status::IoError);
		}
		Ok(Handle(handle as usize))
	}

	fn close(&mut self, handle: Handle) {
		// SAFETY: the handle came from `sane_open` and the backend closes each one once.
		unsafe { (self.close)(Self::ptr(handle)) };
	}

	fn option_count(&mut self, handle: Handle) -> Result<i32, Status> {
		let mut word = [0u8; 4];
		self.control_raw(handle, 0, ACTION_GET_VALUE, word.as_mut_ptr().cast())?;
		Ok(i32::from_ne_bytes(word))
	}

	fn descriptor(&mut self, handle: Handle, index: i32) -> Option<RawOption> {
		// SAFETY: the handle is open; a null return is "no such option".
		let d = unsafe { (self.descriptor)(Self::ptr(handle), index) };
		if d.is_null() {
			return None;
		}
		// SAFETY: a non-null descriptor is valid until the next call on this handle; every field
		// is copied here. The constraint union is read as the member `constraint_type` names,
		// and a null member is treated as "no constraint".
		unsafe {
			let d = &*d;
			let constraint = match d.constraint_type {
				1 if !d.constraint.range.is_null() => {
					let r = &*d.constraint.range;
					RawConstraint::Range {
						min: r.min,
						max: r.max,
						quant: r.quant,
					}
				}
				2 if !d.constraint.word_list.is_null() => {
					// The first word is the count of words that follow.
					let p = d.constraint.word_list;
					let n = (*p).max(0) as usize;
					RawConstraint::WordList((1..=n).map(|i| *p.add(i)).collect())
				}
				3 if !d.constraint.string_list.is_null() => {
					let mut list = Vec::new();
					let mut p = d.constraint.string_list;
					while !(*p).is_null() {
						list.push(text(*p));
						p = p.add(1);
					}
					RawConstraint::StringList(list)
				}
				_ => RawConstraint::None,
			};
			Some(RawOption {
				index,
				name: text(d.name),
				title: text(d.title),
				desc: text(d.desc),
				kind: match d.kind {
					0 => RawType::Bool,
					1 => RawType::Int,
					2 => RawType::Fixed,
					3 => RawType::String,
					4 => RawType::Button,
					_ => RawType::Group,
				},
				unit: match d.unit {
					1 => RawUnit::Pixel,
					2 => RawUnit::Bit,
					3 => RawUnit::Mm,
					4 => RawUnit::Dpi,
					5 => RawUnit::Percent,
					6 => RawUnit::Microsecond,
					_ => RawUnit::None,
				},
				size: d.size,
				cap: d.cap as u32,
				constraint,
			})
		}
	}

	fn get_value(&mut self, handle: Handle, option: &RawOption) -> Result<RawValue, Status> {
		if !option.is_scalar() {
			return Err(Status::Unsupported);
		}
		let mut buf = value_buffer(option);
		self.control_raw(
			handle,
			option.index,
			ACTION_GET_VALUE,
			buf.as_mut_ptr().cast(),
		)?;
		read_value(option, &buf).ok_or(Status::Inval)
	}

	fn set_value(
		&mut self,
		handle: Handle,
		option: &RawOption,
		value: &RawValue,
	) -> Result<SetResult, Status> {
		if !option.is_scalar() {
			return Err(Status::Unsupported);
		}
		let mut buf = value_buffer(option);
		write_value(option, value, &mut buf)?;
		let info = self.control_raw(
			handle,
			option.index,
			ACTION_SET_VALUE,
			buf.as_mut_ptr().cast(),
		)?;
		Ok(SetResult {
			info,
			value: read_value(option, &buf),
		})
	}

	fn set_auto(&mut self, handle: Handle, option: &RawOption) -> Result<u32, Status> {
		// SAFETY-relevant: SET_AUTO takes no value, so the pointer is null.
		self.control_raw(handle, option.index, ACTION_SET_AUTO, ptr::null_mut())
	}

	fn press(&mut self, handle: Handle, option: &RawOption) -> Result<u32, Status> {
		// A button takes no value: SET_VALUE with a null pointer.
		self.control_raw(handle, option.index, ACTION_SET_VALUE, ptr::null_mut())
	}

	fn parameters(&mut self, handle: Handle) -> Result<RawParams, Status> {
		let mut p = CParameters {
			format: 0,
			last_frame: 0,
			bytes_per_line: 0,
			pixels_per_line: 0,
			lines: 0,
			depth: 0,
		};
		// SAFETY: the handle is open and `p` is a valid out-structure with the C layout.
		let code = unsafe { (self.parameters)(Self::ptr(handle), &mut p) };
		check(code)?;
		Ok(RawParams {
			format: match p.format {
				0 => Frame::Gray,
				1 => Frame::Rgb,
				2 => Frame::Red,
				3 => Frame::Green,
				4 => Frame::Blue,
				_ => return Err(Status::Unsupported),
			},
			last_frame: p.last_frame != 0,
			bytes_per_line: p.bytes_per_line,
			pixels_per_line: p.pixels_per_line,
			lines: p.lines,
			depth: p.depth,
		})
	}

	fn start(&mut self, handle: Handle) -> Result<(), Status> {
		// SAFETY: the handle is open.
		check(unsafe { (self.start)(Self::ptr(handle)) })
	}

	fn read(&mut self, handle: Handle, buf: &mut [u8]) -> Result<usize, Status> {
		let max = c_int::try_from(buf.len()).unwrap_or(c_int::MAX);
		let mut got: c_int = 0;
		// SAFETY: `buf` is writable for `max` bytes (never more than its length); `got` is a
		// valid out-pointer. The device may write fewer bytes, never more.
		let code = unsafe { (self.read)(Self::ptr(handle), buf.as_mut_ptr(), max, &mut got) };
		check(code)?;
		Ok((got.max(0) as usize).min(buf.len()))
	}

	fn cancel(&mut self, handle: Handle) {
		// SAFETY: the handle is open; `sane_cancel` is safe to call at any point after a start.
		unsafe { (self.cancel)(Self::ptr(handle)) };
	}
}
