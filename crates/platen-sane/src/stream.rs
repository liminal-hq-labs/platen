// One page being read: sane_read into whole rows.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Reading is blocking, in bounded chunks (at most `MAX_READ_BYTES`, never less than one row), so
//! the backend thread can check its cancel flag between reads and call [`ScanStream::cancel`]
//! (`sane_cancel`) itself (PLT-6, PLT-37). `lines == -1` is a page of unknown height that ends at
//! `EOF`. A three-pass colour page is read frame by frame and interleaved before it is handed on.

use std::sync::Arc;
use std::time::Duration;

use platen_backend::{MAX_READ_BYTES, ScanStream};
use platen_core::{ColourSpace, PageParams, ScanError};

use crate::api::{Frame, Handle, RawParams, Status};
use crate::backend::Shared;
use crate::status::{Context, to_error};

/// How many times a read may return no data and no end before it is called a stall.
const MAX_EMPTY_READS: u32 = 500;
/// Pause between empty reads.
const EMPTY_READ_PAUSE: Duration = Duration::from_millis(2);

/// The row arithmetic of one frame.
#[derive(Clone, Copy, Debug)]
struct Layout {
	/// Bytes per line as the device sends them (may carry padding).
	stride: usize,
	/// Bytes per line in Platen's layout.
	row_bytes: usize,
	width: u32,
	height: Option<u32>,
	/// The depth the device reports; Platen holds 1, 8 or 16.
	device_depth: i32,
}

/// The state of reading one frame.
struct FrameReader {
	layout: Layout,
	pending: Vec<u8>,
	rows_out: u32,
	eof: bool,
}

impl FrameReader {
	fn new(layout: Layout) -> Self {
		Self {
			layout,
			pending: Vec::new(),
			rows_out: 0,
			eof: false,
		}
	}
}

/// Sample depth Platen holds for a device depth: 1, 8 or 16 (10, 12 and 14 bits arrive in
/// 16-bit containers and are scaled up).
fn held_depth(device: i32) -> Option<u8> {
	match device {
		1 => Some(1),
		8 => Some(8),
		9..=16 => Some(16),
		_ => None,
	}
}

/// Scales a sample of `from` bits (in a 16-bit word) to the full 16-bit range.
fn scale16(v: u16, from: u32) -> u16 {
	if from >= 16 {
		return v;
	}
	let v = u32::from(v) & ((1 << from) - 1);
	((v << (16 - from)) | (v >> (2 * from).saturating_sub(16))) as u16
}

/// Converts one device row into Platen's layout, appending it to `out`.
fn convert_row(row: &[u8], layout: &Layout, out: &mut Vec<u8>) {
	if layout.device_depth <= 8 {
		out.extend_from_slice(&row[..layout.row_bytes]);
		return;
	}
	// 16-bit container: device byte order is the host's; Platen's is little-endian.
	for pair in row[..layout.row_bytes].as_chunks::<2>().0 {
		let word = u16::from_ne_bytes([pair[0], pair[1]]);
		let word = scale16(word, layout.device_depth as u32);
		out.extend_from_slice(&word.to_le_bytes());
	}
}

fn layout_of(raw: &RawParams) -> Result<(Layout, ColourSpace), ScanError> {
	let unsupported = |what: &str| ScanError::Unsupported { what: what.into() };
	let space = match raw.format {
		Frame::Gray | Frame::Red | Frame::Green | Frame::Blue => ColourSpace::Grey,
		Frame::Rgb => ColourSpace::Rgb,
	};
	let depth = held_depth(raw.depth).ok_or_else(|| unsupported("sample depth"))?;
	if depth == 1 && space != ColourSpace::Grey {
		return Err(unsupported("one-bit colour"));
	}
	if raw.pixels_per_line <= 0 || raw.bytes_per_line <= 0 {
		return Err(unsupported("an empty line"));
	}
	let width = raw.pixels_per_line as u32;
	let row_bytes = (width as usize * space.channels() * usize::from(depth)).div_ceil(8);
	let stride = raw.bytes_per_line as usize;
	if stride < row_bytes {
		return Err(ScanError::Io {
			detail: format!(
				"the scanner sends {stride} bytes a line, fewer than the {row_bytes} its parameters need"
			),
		});
	}
	Ok((
		Layout {
			stride,
			row_bytes,
			width,
			height: (raw.lines >= 0).then_some(raw.lines as u32),
			device_depth: raw.depth,
		},
		space,
	))
}

/// A page being read from an open device.
pub(crate) struct SaneStream {
	shared: Arc<Shared>,
	handle: Handle,
	params: PageParams,
	frame: FrameReader,
	/// Three-pass colour: the assembled RGB page, once all frames are in, and how much was served.
	assembled: Option<(Vec<u8>, usize)>,
	three_pass: bool,
	/// The format of the first frame of a three-pass page.
	first_frame: Frame,
	feeder: bool,
	completed: bool,
	cancelled: bool,
	scratch: Vec<u8>,
}

impl SaneStream {
	/// Starts reading a page whose first frame has these parameters.
	pub(crate) fn begin(
		shared: Arc<Shared>,
		handle: Handle,
		raw: RawParams,
		dpi: u32,
		feeder: bool,
	) -> Result<SaneStream, ScanError> {
		let three_pass = matches!(raw.format, Frame::Red | Frame::Green | Frame::Blue);
		let built = layout_of(&raw);
		let (layout, space) = match built {
			Ok(v) => v,
			Err(e) => {
				shared.lib().cancel(handle);
				return Err(e);
			}
		};
		let depth = held_depth(raw.depth).unwrap_or(8);
		let space = if three_pass { ColourSpace::Rgb } else { space };
		let params = PageParams {
			width: layout.width,
			height: layout.height,
			space,
			depth,
			dpi: dpi.max(1),
		};
		Ok(SaneStream {
			shared,
			handle,
			params,
			frame: FrameReader::new(layout),
			assembled: None,
			three_pass,
			first_frame: raw.format,
			feeder,
			completed: false,
			cancelled: false,
			scratch: Vec::new(),
		})
	}

	fn cancel_device(&mut self) {
		self.shared.lib().cancel(self.handle);
	}

	/// One bounded `sane_read` into the frame's pending bytes.
	fn fill(&mut self, max_rows: usize) -> Result<(), ScanError> {
		let stride = self.frame.layout.stride;
		let chunk = (max_rows.max(1) * stride).clamp(stride, MAX_READ_BYTES.max(stride));
		self.scratch.resize(chunk, 0);
		let mut empty = 0;
		loop {
			let read = self.shared.lib().read(self.handle, &mut self.scratch);
			match read {
				Ok(0) => {
					empty += 1;
					if empty > MAX_EMPTY_READS {
						return Err(ScanError::Io {
							detail: "the scanner stopped sending data".into(),
						});
					}
					std::thread::sleep(EMPTY_READ_PAUSE);
				}
				Ok(n) => {
					self.frame.pending.extend_from_slice(&self.scratch[..n]);
					return Ok(());
				}
				Err(Status::Eof) => {
					self.frame.eof = true;
					return Ok(());
				}
				Err(s) => return Err(to_error(s, Context::Read)),
			}
		}
	}

	/// Whole rows of the current frame, in Platen's layout. `Ok(0)` is the end of the frame.
	fn read_frame_rows(&mut self, out: &mut Vec<u8>, max_rows: usize) -> Result<usize, ScanError> {
		loop {
			let layout = self.frame.layout;
			let remaining = layout
				.height
				.map_or(usize::MAX, |h| (h - self.frame.rows_out.min(h)) as usize);
			let available = self.frame.pending.len() / layout.stride;
			let n = available.min(max_rows).min(remaining);
			if n > 0 {
				for row in self.frame.pending[..n * layout.stride].chunks_exact(layout.stride) {
					convert_row(row, &layout, out);
				}
				self.frame.pending.drain(..n * layout.stride);
				self.frame.rows_out += n as u32;
				return Ok(n);
			}
			if remaining == 0 {
				// The device owes an `EOF`: read to it, so the page ends in a state the next
				// `sane_start` accepts. Anything extra is dropped.
				while !self.frame.eof {
					self.frame.pending.clear();
					self.fill(1)?;
				}
				self.frame.pending.clear();
				return Ok(0);
			}
			if self.frame.eof {
				if let Some(h) = layout.height {
					return Err(ScanError::Io {
						detail: format!("the page ended at row {} of {h}", self.frame.rows_out),
					});
				}
				return Ok(0);
			}
			self.fill(max_rows)?;
		}
	}

	/// Reads the remaining frames of a three-pass page and interleaves them.
	fn assemble_three_pass(&mut self, first: Frame) -> Result<(), ScanError> {
		let mut planes: [Option<Vec<u8>>; 3] = [None, None, None];
		let mut format = first;
		loop {
			let slot = match format {
				Frame::Red => 0,
				Frame::Green => 1,
				Frame::Blue => 2,
				_ => {
					return Err(ScanError::Unsupported {
						what: "a mixed frame format".into(),
					});
				}
			};
			let mut plane = Vec::new();
			while self.read_frame_rows(&mut plane, 64)? > 0 {}
			if planes[slot].replace(plane).is_some() {
				return Err(ScanError::Io {
					detail: "the same colour frame arrived twice".into(),
				});
			}
			if planes.iter().all(Option::is_some) {
				break;
			}
			// The next frame: start it, and read its parameters.
			self.shared
				.lib()
				.start(self.handle)
				.map_err(|s| to_error(s, Context::Start))?;
			let raw = self
				.shared
				.lib()
				.parameters(self.handle)
				.map_err(|s| to_error(s, Context::Read))?;
			let (layout, _) = layout_of(&raw)?;
			if layout.width != self.params.width
				|| layout.device_depth != self.frame.layout.device_depth
			{
				return Err(ScanError::Io {
					detail: "the colour frames differ in size".into(),
				});
			}
			self.frame = FrameReader::new(layout);
			format = raw.format;
		}
		let [Some(r), Some(g), Some(b)] = planes else {
			return Err(ScanError::Io {
				detail: "a colour frame is missing".into(),
			});
		};
		if r.len() != g.len() || g.len() != b.len() {
			return Err(ScanError::Io {
				detail: "the colour frames differ in height".into(),
			});
		}
		let sample = if self.params.depth == 16 { 2 } else { 1 };
		let mut rgb = Vec::with_capacity(r.len() * 3);
		for i in 0..r.len() / sample {
			for plane in [&r, &g, &b] {
				rgb.extend_from_slice(&plane[i * sample..(i + 1) * sample]);
			}
		}
		let row_bytes = self.params.width as usize * 3 * sample;
		self.params.height = Some((rgb.len() / row_bytes.max(1)) as u32);
		self.assembled = Some((rgb, 0));
		Ok(())
	}

	fn finish(&mut self) {
		if self.completed {
			return;
		}
		self.completed = true;
		// A flatbed page ends in a known state with `sane_cancel`; a feeder keeps going and the next
		// `sane_start` takes the next sheet, so it is left alone.
		if !self.feeder {
			self.cancel_device();
		}
	}
}

impl ScanStream for SaneStream {
	fn params(&self) -> PageParams {
		self.params
	}

	fn read_rows(&mut self, buf: &mut Vec<u8>, max_rows: usize) -> Result<usize, ScanError> {
		if self.cancelled {
			return Err(ScanError::Cancelled);
		}
		if self.completed {
			return Ok(0);
		}
		let max_rows = max_rows.max(1);
		let result = if self.three_pass {
			if self.assembled.is_none()
				&& let Err(e) = self.assemble_three_pass(self.first_frame)
			{
				self.cancel_device();
				self.completed = true;
				return Err(e);
			}
			let row_bytes = self.params.bytes_per_row();
			match self.assembled.as_mut() {
				Some((data, served)) => {
					let left = (data.len() - *served) / row_bytes.max(1);
					let n = left.min(max_rows);
					buf.extend_from_slice(&data[*served..*served + n * row_bytes]);
					*served += n * row_bytes;
					Ok(n)
				}
				None => Ok(0),
			}
		} else {
			self.read_frame_rows(buf, max_rows)
		};
		match result {
			Ok(0) => {
				self.finish();
				Ok(0)
			}
			Ok(n) => Ok(n),
			Err(e) => {
				self.cancel();
				Err(e)
			}
		}
	}

	fn cancel(&mut self) {
		if !self.cancelled && !self.completed {
			self.cancel_device();
		}
		self.cancelled = true;
	}
}

impl Drop for SaneStream {
	fn drop(&mut self) {
		// A page left unfinished is cancelled so the next `sane_start` is not refused as busy.
		if !self.cancelled && !self.completed {
			self.cancel_device();
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn depths_held_by_platen() {
		assert_eq!(held_depth(1), Some(1));
		assert_eq!(held_depth(8), Some(8));
		assert_eq!(held_depth(12), Some(16));
		assert_eq!(held_depth(16), Some(16));
		assert_eq!(held_depth(4), None);
	}

	#[test]
	fn twelve_bit_samples_scale_to_the_full_range() {
		assert_eq!(scale16(0, 12), 0);
		assert_eq!(scale16(0x0fff, 12), 0xffff);
		assert_eq!(scale16(0x0800, 12), 0x8008);
		assert_eq!(scale16(0xabcd, 16), 0xabcd);
	}
}
