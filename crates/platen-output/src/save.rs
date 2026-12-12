// Writing a file: name it, encode it, write it next to its place and keep it without replacing anything.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use platen_core::Raster;

use crate::destination::create_destination;
use crate::encode::encode;
use crate::error::OutputError;
use crate::format::{Metadata, OutputFormat};
use crate::fsys::{FileSystem, map_io};
use crate::naming::NameAllocator;

/// How often a name is tried again after another program takes it first.
const RACE_RETRIES: u32 = 50;

/// A file that was written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saved {
	/// The full path.
	pub path: PathBuf,
	/// The file name.
	pub name: String,
	/// The size in bytes.
	pub bytes: u64,
	/// The counter the name used, when the template has `{n}`.
	pub n: Option<u32>,
}

/// Where and how to write one file.
pub struct SaveTarget<'a> {
	/// The disk.
	pub fs: &'a dyn FileSystem,
	/// The destination folder.
	pub dir: &'a Path,
	/// Make the folder (and its parents) when it is missing: the default folder on first save, or after "Create it". When
	/// false a missing folder is [`OutputError::DestinationMissing`].
	pub create_missing: bool,
}

/// Encodes `raster` and writes it as the next name `names` gives for item `item` (1-based).
///
/// - The picture is encoded **before** anything touches the disk, so an encoder failure leaves no folder or file.
/// - The bytes go to a temporary file in the destination folder and are given their name only when whole, without replacing
///   any existing file (never an overwrite, even when another program makes the name in between: the next name is used).
/// - Not enough room is [`OutputError::DiskFull`] before writing when the file system can say, and when a write fails.
pub fn save_raster(
	target: &SaveTarget<'_>,
	names: &mut NameAllocator,
	item: u32,
	raster: &Raster,
	format: &OutputFormat,
	meta: &Metadata,
) -> Result<Saved, OutputError> {
	let bytes = encode(raster, format, meta)?;
	save_bytes(target, names, item, &bytes)
}

/// The writing half of [`save_raster`], for bytes that are already encoded.
pub fn save_bytes(
	target: &SaveTarget<'_>,
	names: &mut NameAllocator,
	item: u32,
	bytes: &[u8],
) -> Result<Saved, OutputError> {
	let dir = target.dir;
	if !target.fs.exists(dir) {
		if target.create_missing {
			create_destination(target.fs, dir)?;
		} else {
			return Err(OutputError::DestinationMissing {
				path: dir.to_path_buf(),
			});
		}
	}
	if let Ok(free) = target.fs.free_space(dir)
		&& free < bytes.len() as u64
	{
		return Err(OutputError::DiskFull {
			path: dir.to_path_buf(),
		});
	}
	for _ in 0..RACE_RETRIES {
		let chosen = names.next_name(target.fs, dir, item)?;
		let dest = dir.join(&chosen.name);
		let mut temp = target.fs.create_temp(dir).map_err(|e| map_io(dir, &e))?;
		temp.write_all(bytes)
			.and_then(|()| temp.flush())
			.map_err(|e| map_io(dir, &e))?;
		match temp.persist_new(&dest) {
			Ok(()) => {
				return Ok(Saved {
					path: dest,
					name: chosen.name,
					bytes: bytes.len() as u64,
					n: chosen.n,
				});
			}
			// Someone made the name since it was chosen; the temporary file is already gone. Try the next name.
			Err(e) if e.kind() == ErrorKind::AlreadyExists => names.reject(&chosen.name),
			Err(e) => return Err(map_io(dir, &e)),
		}
	}
	Err(OutputError::Io {
		path: dir.to_path_buf(),
		detail: "the file name kept being taken".to_owned(),
	})
}
