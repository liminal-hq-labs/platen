// Pixel data: rasters, page parameters and row conversion.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use serde::{Deserialize, Serialize};

/// The channels of a pixel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColourSpace {
	/// One channel.
	Grey,
	/// Red, green, blue, interleaved.
	Rgb,
}

impl ColourSpace {
	/// The number of channels.
	pub fn channels(self) -> usize {
		match self {
			ColourSpace::Grey => 1,
			ColourSpace::Rgb => 3,
		}
	}
}

/// The geometry and pixel format of one page, as a stream reports it.
///
/// Sample layout (PLT-35): rows are tightly packed and top to bottom; channels are interleaved;
/// 8-bit samples are one byte; 16-bit samples are two bytes, little-endian; 1-bit pages are grey
/// only, eight pixels to a byte, most significant bit first, rows padded to a whole byte, and a
/// set bit is black (as SANE's lineart).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageParams {
	/// Pixels per line.
	pub width: u32,
	/// Number of lines, or `None` when the device cannot say (feeders): progress is indeterminate.
	pub height: Option<u32>,
	/// Grey or RGB.
	pub space: ColourSpace,
	/// Bits per sample: 1, 8 or 16.
	pub depth: u8,
	/// The resolution the device actually used, which may differ from the one asked for.
	pub dpi: u32,
}

impl PageParams {
	/// True for a combination a raster can hold: depth 1, 8 or 16, and 1-bit only in grey.
	pub fn is_valid(&self) -> bool {
		self.width > 0
			&& self.dpi > 0
			&& match self.depth {
				1 => self.space == ColourSpace::Grey,
				8 | 16 => true,
				_ => false,
			}
	}

	/// Bytes in one row.
	pub fn bytes_per_row(&self) -> usize {
		let bits = self.width as usize * self.space.channels() * usize::from(self.depth);
		bits.div_ceil(8)
	}
}

/// A whole page of pixels in the layout described at [`PageParams`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Raster {
	params: PageParams,
	height: u32,
	data: Vec<u8>,
}

impl Raster {
	/// A zeroed raster, or `None` when the parameters are not a valid combination.
	pub fn new(width: u32, height: u32, space: ColourSpace, depth: u8, dpi: u32) -> Option<Self> {
		let params = PageParams {
			width,
			height: Some(height),
			space,
			depth,
			dpi,
		};
		params.is_valid().then(|| {
			let len = params.bytes_per_row() * height as usize;
			Self {
				params,
				height,
				data: vec![0; len],
			}
		})
	}

	/// Wraps existing pixel data; `None` when its length does not match.
	pub fn from_data(params: PageParams, height: u32, data: Vec<u8>) -> Option<Self> {
		(params.is_valid() && data.len() == params.bytes_per_row() * height as usize).then_some(
			Self {
				params: PageParams {
					height: Some(height),
					..params
				},
				height,
				data,
			},
		)
	}

	/// The page parameters (with `height` filled in).
	pub fn params(&self) -> PageParams {
		self.params
	}

	/// Width in pixels.
	pub fn width(&self) -> u32 {
		self.params.width
	}

	/// Height in pixels.
	pub fn height(&self) -> u32 {
		self.height
	}

	/// All pixel bytes.
	pub fn data(&self) -> &[u8] {
		&self.data
	}

	/// All pixel bytes, writable.
	pub fn data_mut(&mut self) -> &mut [u8] {
		&mut self.data
	}

	/// One row of bytes.
	pub fn row(&self, y: u32) -> &[u8] {
		let n = self.params.bytes_per_row();
		&self.data[y as usize * n..(y as usize + 1) * n]
	}

	/// Appends rows read from a stream. The slice must hold whole rows.
	pub fn push_rows(&mut self, rows: &[u8]) -> bool {
		let n = self.params.bytes_per_row();
		if n == 0 || !rows.len().is_multiple_of(n) {
			return false;
		}
		self.data.extend_from_slice(rows);
		self.height = (self.data.len() / n) as u32;
		self.params.height = Some(self.height);
		true
	}

	/// The whole raster as RGBA8.
	pub fn to_rgba8(&self) -> Vec<u8> {
		rows_to_rgba8(&self.params, &self.data)
	}
}

/// Converts whole rows to RGBA8 for display: grey is replicated, 1-bit is expanded (set bit is
/// black), 16-bit keeps its high byte.
pub fn rows_to_rgba8(params: &PageParams, rows: &[u8]) -> Vec<u8> {
	let stride = params.bytes_per_row();
	if stride == 0 {
		return Vec::new();
	}
	let width = params.width as usize;
	let count = rows.len() / stride;
	let mut out = Vec::with_capacity(count * width * 4);
	for row in rows.chunks_exact(stride) {
		for x in 0..width {
			let (r, g, b) = match (params.space, params.depth) {
				(ColourSpace::Grey, 1) => {
					let v = if row[x / 8] >> (7 - x % 8) & 1 == 1 {
						0
					} else {
						255
					};
					(v, v, v)
				}
				(ColourSpace::Grey, 8) => (row[x], row[x], row[x]),
				(ColourSpace::Grey, _) => (row[x * 2 + 1], row[x * 2 + 1], row[x * 2 + 1]),
				(ColourSpace::Rgb, 8) => (row[x * 3], row[x * 3 + 1], row[x * 3 + 2]),
				(ColourSpace::Rgb, _) => (row[x * 6 + 1], row[x * 6 + 3], row[x * 6 + 5]),
			};
			out.extend_from_slice(&[r, g, b, 255]);
		}
	}
	out
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn row_sizes_for_every_format() {
		let p = |space, depth, width| PageParams {
			width,
			height: None,
			space,
			depth,
			dpi: 75,
		};
		assert_eq!(p(ColourSpace::Rgb, 8, 10).bytes_per_row(), 30);
		assert_eq!(p(ColourSpace::Rgb, 16, 10).bytes_per_row(), 60);
		assert_eq!(p(ColourSpace::Grey, 16, 10).bytes_per_row(), 20);
		assert_eq!(p(ColourSpace::Grey, 8, 10).bytes_per_row(), 10);
		assert_eq!(p(ColourSpace::Grey, 1, 10).bytes_per_row(), 2);
		assert_eq!(p(ColourSpace::Grey, 1, 16).bytes_per_row(), 2);
	}

	#[test]
	fn invalid_combinations_are_refused() {
		assert!(Raster::new(4, 4, ColourSpace::Rgb, 1, 75).is_none());
		assert!(Raster::new(4, 4, ColourSpace::Grey, 4, 75).is_none());
		assert!(Raster::new(0, 4, ColourSpace::Grey, 8, 75).is_none());
		assert!(Raster::new(4, 4, ColourSpace::Grey, 1, 75).is_some());
	}

	#[test]
	fn push_rows_grows_the_page() {
		let mut r = Raster::new(3, 0, ColourSpace::Rgb, 8, 75).unwrap();
		assert!(r.push_rows(&[1; 18]));
		assert_eq!(r.height(), 2);
		assert!(!r.push_rows(&[1; 4]));
		assert_eq!(r.row(1), &[1; 9]);
	}

	#[test]
	fn conversion_to_rgba() {
		let g1 = PageParams {
			width: 9,
			height: None,
			space: ColourSpace::Grey,
			depth: 1,
			dpi: 75,
		};
		let out = rows_to_rgba8(&g1, &[0b1000_0000, 0b1000_0000]);
		assert_eq!(&out[0..4], &[0, 0, 0, 255]);
		assert_eq!(&out[4..8], &[255, 255, 255, 255]);
		assert_eq!(&out[32..36], &[0, 0, 0, 255]);
		let rgb16 = PageParams {
			width: 1,
			height: None,
			space: ColourSpace::Rgb,
			depth: 16,
			dpi: 75,
		};
		assert_eq!(
			rows_to_rgba8(&rgb16, &[0, 10, 0, 20, 0, 30]),
			vec![10, 20, 30, 255]
		);
		let g16 = PageParams {
			width: 1,
			height: None,
			space: ColourSpace::Grey,
			depth: 16,
			dpi: 75,
		};
		assert_eq!(
			rows_to_rgba8(&g16, &[0xff, 0x80]),
			vec![0x80, 0x80, 0x80, 255]
		);
	}
}
