// Errors: what can go wrong in naming, the destination and the encoders.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::path::PathBuf;

use crate::format::Format;

/// Why a file name template was refused (O7). The app maps each variant to a catalogue key.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TemplateError {
	/// The template is empty or only blanks.
	#[error("the file name is empty")]
	Empty,
	/// A path separator, which would leave the folder.
	#[error("the file name has a path separator: {ch:?}")]
	PathSeparator {
		/// The character found.
		ch: char,
	},
	/// A control character, including a new line or a tab.
	#[error("the file name has a control character")]
	ControlCharacter,
	/// A word in braces that is not a token.
	#[error("{{{name}}} is not a token Platen knows")]
	UnknownToken {
		/// The word between the braces, as typed.
		name: String,
	},
	/// A brace that opens no token or closes nothing.
	#[error("a brace is not part of a token")]
	StrayBrace,
	/// The longest name the template can make is over the limit (200 bytes with the extension).
	#[error("the file name can be {bytes} bytes long; the limit is {limit}")]
	TooLong {
		/// The longest name the template can make, in bytes.
		bytes: usize,
		/// The limit.
		limit: usize,
	},
}

/// Why a file could not be written. The app maps each variant to a catalogue key, a tone and a recovery (ui.md, "States").
/// `detail` strings come from the system, are shown only under "Details" and are never translated.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum OutputError {
	/// The folder does not exist ("This folder no longer exists.").
	#[error("the folder does not exist: {path}", path = path.display())]
	DestinationMissing {
		/// The folder.
		path: PathBuf,
	},
	/// The folder cannot be written ("Platen cannot write to this folder.").
	#[error("the folder cannot be written: {path}", path = path.display())]
	DestinationNotWritable {
		/// The folder.
		path: PathBuf,
	},
	/// There is not enough room ("There is not enough room in {folder}.").
	#[error("not enough room in {path}", path = path.display())]
	DiskFull {
		/// The folder.
		path: PathBuf,
	},
	/// The picture could not be encoded, or the format cannot hold it.
	#[error("{format:?} could not be encoded: {detail}")]
	Encode {
		/// The format asked for.
		format: Format,
		/// The reason; never translated.
		detail: String,
	},
	/// The file name template is invalid.
	#[error(transparent)]
	Template(#[from] TemplateError),
	/// Any other read or write failure.
	#[error("I/O error at {path}: {detail}", path = path.display())]
	Io {
		/// The file or folder.
		path: PathBuf,
		/// The system's own message; never translated.
		detail: String,
	},
}
