// SANE statuses mapped onto `ScanError`.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use platen_core::{OptionId, ScanError};

use crate::api::Status;

/// Where a status came from, because SANE reuses a few codes for different things.
#[derive(Clone, Copy, Debug)]
pub enum Context<'a> {
	/// `sane_open`: `IO_ERROR` means the device cannot be reached; `INVAL` means no such device.
	Open,
	/// `sane_start`: the scan has not begun, so `IO_ERROR` means the device cannot be reached.
	Start,
	/// `sane_read` or `sane_get_parameters`: a failure part way through a page.
	Read,
	/// Setting or reading the named option: `INVAL` is a value the option refused.
	Option(&'a str),
	/// Anything else.
	Other,
}

/// The one-to-one mapping of WP-PLT-9. `Eof` is never an error to a caller that handles it; it is
/// mapped to an I/O error here only so a stray one is not lost.
pub fn to_error(status: Status, context: Context<'_>) -> ScanError {
	match status {
		Status::Unsupported => ScanError::Unsupported {
			what: match context {
				Context::Option(name) => format!("option {name}"),
				_ => "the request".to_owned(),
			},
		},
		Status::Cancelled => ScanError::Cancelled,
		Status::DeviceBusy => ScanError::Busy,
		Status::Inval => match context {
			Context::Option(name) => ScanError::InvalidValue {
				option: OptionId::from(name),
			},
			Context::Open => ScanError::NoDevices,
			_ => ScanError::Backend {
				code: status.code(),
				detail: "invalid argument".into(),
			},
		},
		Status::Eof => ScanError::Io {
			detail: "unexpected end of data".into(),
		},
		Status::Jammed => ScanError::FeederJam,
		Status::NoDocs => ScanError::FeederEmpty,
		Status::CoverOpen => ScanError::CoverOpen,
		Status::IoError => match context {
			Context::Open | Context::Start => ScanError::Offline,
			_ => ScanError::Io {
				detail: "the scanner reported an I/O error".into(),
			},
		},
		Status::NoMem => ScanError::OutOfMemory,
		Status::AccessDenied => ScanError::AccessDenied,
		Status::Other(code) => ScanError::Backend {
			code,
			detail: "unknown SANE status".into(),
		},
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn every_status_maps_one_to_one() {
		let o = Context::Other;
		assert!(matches!(
			to_error(Status::Unsupported, o),
			ScanError::Unsupported { .. }
		));
		assert_eq!(to_error(Status::Cancelled, o), ScanError::Cancelled);
		assert_eq!(to_error(Status::DeviceBusy, o), ScanError::Busy);
		assert_eq!(to_error(Status::Jammed, o), ScanError::FeederJam);
		assert_eq!(to_error(Status::NoDocs, o), ScanError::FeederEmpty);
		assert_eq!(to_error(Status::CoverOpen, o), ScanError::CoverOpen);
		assert_eq!(to_error(Status::NoMem, o), ScanError::OutOfMemory);
		assert_eq!(to_error(Status::AccessDenied, o), ScanError::AccessDenied);
		assert!(matches!(
			to_error(Status::IoError, Context::Read),
			ScanError::Io { .. }
		));
		assert!(matches!(
			to_error(Status::Other(42), o),
			ScanError::Backend { code: 42, .. }
		));
	}

	#[test]
	fn context_decides_the_reused_codes() {
		assert_eq!(to_error(Status::IoError, Context::Open), ScanError::Offline);
		assert_eq!(
			to_error(Status::IoError, Context::Start),
			ScanError::Offline
		);
		assert_eq!(to_error(Status::Inval, Context::Open), ScanError::NoDevices);
		assert_eq!(
			to_error(Status::Inval, Context::Option("source")),
			ScanError::InvalidValue {
				option: OptionId::from("source")
			}
		);
	}
}
