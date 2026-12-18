// The results of a scan: one tile for every file written.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! What the results strip lists (`docs/ui.md`, "Scan, preview and cancel", step 3): each finished output with its name, its
//! place on disk, its size and a small picture. Made from the worker's [`JobMsg::Saved`], on the UI thread, because an
//! `Image` is built where it is drawn.

use std::path::PathBuf;

use lintel_scene::image::Image;

use super::pipeline::Thumb;

/// One finished file.
#[derive(Clone, Debug)]
pub struct ResultItem {
	/// The file name.
	pub name: String,
	/// The full path.
	pub path: PathBuf,
	/// The size in bytes.
	pub bytes: u64,
	/// A small picture of it.
	pub image: Option<Image>,
}

impl ResultItem {
	/// A result from what the worker reported.
	pub fn new(saved: &platen_output::Saved, thumb: &Thumb) -> ResultItem {
		ResultItem {
			name: saved.name.clone(),
			path: saved.path.clone(),
			bytes: saved.bytes,
			image: Image::from_rgba8(thumb.width, thumb.height, &thumb.rgba),
		}
	}

	/// The folder the file is in.
	pub fn folder(&self) -> PathBuf {
		self.path.parent().map(PathBuf::from).unwrap_or_default()
	}
}
