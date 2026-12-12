// Scanner errors: a typed kind with data, never prose.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use crate::option::OptionId;

/// Why a scanner operation failed. The app maps each variant to a catalogue key and a recovery.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum ScanError {
	/// The scanning system (for example libsane) is not installed.
	#[error("no scanning backend: {backend}")]
	NoBackend {
		/// The backend's id.
		backend: &'static str,
		/// Detail from the loader; never translated.
		detail: String,
	},
	/// Discovery found nothing.
	#[error("no scanners found")]
	NoDevices,
	/// Another program is using the scanner.
	#[error("the scanner is busy")]
	Busy,
	/// The scanner cannot be reached.
	#[error("the scanner is offline")]
	Offline,
	/// The system refused access to the scanner.
	#[error("access to the scanner was denied")]
	AccessDenied,
	/// The feeder has no paper. After at least one page this is the normal end of a job.
	#[error("the feeder is empty")]
	FeederEmpty,
	/// Paper jammed in the feeder.
	#[error("the feeder is jammed")]
	FeederJam,
	/// The cover or lid is open.
	#[error("the cover is open")]
	CoverOpen,
	/// The job was cancelled.
	#[error("cancelled")]
	Cancelled,
	/// The device cannot do what was asked.
	#[error("unsupported: {what}")]
	Unsupported {
		/// What was asked.
		what: String,
	},
	/// A value does not fit the option's constraint.
	#[error("invalid value for {option}")]
	InvalidValue {
		/// The option that refused it.
		option: OptionId,
	},
	/// A read or write failed.
	#[error("I/O error: {detail}")]
	Io {
		/// Detail from the backend; never translated.
		detail: String,
	},
	/// Memory ran out.
	#[error("out of memory")]
	OutOfMemory,
	/// Any other backend failure.
	#[error("backend error {code}: {detail}")]
	Backend {
		/// The backend's own code.
		code: i32,
		/// Detail from the backend; never translated.
		detail: String,
	},
}
