// The preview picture as it builds up from the scanner's rows.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The picture a preview scan makes. Rows arrive from the backend thread at most 15 times a second; each batch is
//! converted to RGBA8 into one buffer, and [`Picture::image`] makes the `Image` the viewer draws. Everything that builds
//! the picture for the viewer is this one function, so the later swap to Lintel's `LiveImage` (which writes rows into one
//! image without making a new one) changes [`Picture::refresh`] and nothing else.

use lintel_scene::image::Image;
use platen_core::{PageParams, Raster, rows_to_rgba8};

/// The preview raster being received.
#[derive(Clone, Debug)]
pub struct Picture {
	params: PageParams,
	/// The picture's height in pixels: the page's own, or worked out from the glass when the device cannot say.
	height: u32,
	/// RGBA8, straight alpha, `width * height * 4` bytes; rows not yet received are transparent.
	rgba: Vec<u8>,
	/// The rows as the device sent them (`bytes_per_row` a row), for detection and measuring, which read the device's pixels
	/// and not the display copy.
	raw: Vec<u8>,
	/// How many rows from the top are valid.
	ready: u32,
	image: Option<Image>,
}

impl Picture {
	/// An empty picture for a page of `params`. `glass` is the glass's width and height in millimetres, which gives the
	/// height when the device does not report the page's length.
	pub fn new(params: PageParams, glass: (f64, f64)) -> Option<Picture> {
		let height = params.height.unwrap_or_else(|| {
			(f64::from(params.width) * glass.1 / glass.0.max(1.0)).round() as u32
		});
		let len = (params.width as usize)
			.checked_mul(height as usize)?
			.checked_mul(4)?;
		if params.width == 0 || height == 0 {
			return None;
		}
		Some(Picture {
			params,
			height,
			rgba: vec![0; len],
			raw: vec![0; params.bytes_per_row().checked_mul(height as usize)?],
			ready: 0,
			image: None,
		})
	}

	/// Adds whole rows starting at `first_row`. Rows past the bottom are dropped. The picture is not rebuilt until
	/// [`Picture::refresh`].
	pub fn write(&mut self, first_row: u32, data: &[u8]) {
		let bytes_per_row = self.params.bytes_per_row();
		let raw_at = first_row as usize * bytes_per_row;
		if bytes_per_row > 0 && raw_at < self.raw.len() {
			let take = data.len().min(self.raw.len() - raw_at);
			self.raw[raw_at..raw_at + take].copy_from_slice(&data[..take]);
		}
		let converted = rows_to_rgba8(&self.params, data);
		let stride = self.params.width as usize * 4;
		let at = first_row as usize * stride;
		if at >= self.rgba.len() || stride == 0 {
			return;
		}
		let take = converted.len().min(self.rgba.len() - at);
		self.rgba[at..at + take].copy_from_slice(&converted[..take]);
		let rows = (take / stride) as u32;
		self.ready = self.ready.max(first_row + rows).min(self.height);
	}

	/// Builds the viewer's image from the rows received so far: the one place the picture is made. A new `Image` per call
	/// is affordable at preview size (about 1 megapixel, 15 times a second).
	pub fn refresh(&mut self) {
		self.image = Image::from_rgba8(self.params.width, self.height, &self.rgba);
	}

	/// The image to draw, as of the last [`Picture::refresh`].
	pub fn image(&self) -> Option<&Image> {
		self.image.as_ref()
	}

	/// The rows that are valid.
	pub fn ready(&self) -> u32 {
		self.ready
	}

	/// The picture's height in pixels.
	pub fn height(&self) -> u32 {
		self.height
	}

	/// The picture's width in pixels.
	pub fn width(&self) -> u32 {
		self.params.width
	}

	/// The resolution the device used.
	pub fn dpi(&self) -> u32 {
		self.params.dpi
	}

	/// The share of the picture received, 0 to 1.
	pub fn fraction(&self) -> f32 {
		self.ready as f32 / self.height as f32
	}

	/// The rows received as a raster (the device's own pixels), once any have arrived.
	pub fn raster(&self) -> Option<Raster> {
		let rows = self.ready.min(self.height);
		let bytes = self.params.bytes_per_row() * rows as usize;
		(rows > 0).then(|| Raster::from_data(self.params, rows, self.raw[..bytes].to_vec()))?
	}

	/// The whole picture RGBA8, for the tests.
	pub fn rgba(&self) -> &[u8] {
		&self.rgba
	}
}
