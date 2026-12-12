// The output formats, their options and the metadata every file carries.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use platen_core::ColourSpace;

use crate::clock::LocalDateTime;

/// A file format (O1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Format {
	/// JPEG.
	Jpeg,
	/// PNG.
	Png,
	/// TIFF.
	Tiff,
	/// A PDF with one page.
	Pdf,
}

impl Format {
	/// Every format, in the order of the Format dropdown.
	pub const ALL: [Format; 4] = [Format::Jpeg, Format::Png, Format::Tiff, Format::Pdf];

	/// The file extension, without the dot, added by Platen and not part of the template.
	pub fn extension(self) -> &'static str {
		match self {
			Format::Jpeg => "jpg",
			Format::Png => "png",
			Format::Tiff => "tif",
			Format::Pdf => "pdf",
		}
	}

	/// True when the format can hold a page of this colour space and depth (O1: a format that cannot is disabled with the
	/// reason).
	///
	/// - JPEG holds 8 bits only. A 1-bit page is written as 8-bit grey (0 and 255), which a viewer shows as the same picture.
	/// - PDF holds 1 and 8 bits; 16 bits would be reduced, and PLT-84 says that must be the person's choice, not a silent one.
	/// - PNG and TIFF hold every page.
	pub fn can_hold(self, _space: ColourSpace, depth: u8) -> bool {
		match self {
			Format::Png | Format::Tiff => matches!(depth, 1 | 8 | 16),
			Format::Jpeg | Format::Pdf => matches!(depth, 1 | 8),
		}
	}

	/// PLT-84: the format a scan of this depth is written in. A format that cannot hold the depth becomes TIFF.
	pub fn for_depth(self, space: ColourSpace, depth: u8) -> Format {
		if self.can_hold(space, depth) {
			self
		} else {
			Format::Tiff
		}
	}
}

/// How hard PNG tries (O3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PngCompression {
	/// Quick, larger files.
	Fast,
	/// The default.
	Balanced,
	/// Slow, smallest.
	Smallest,
}

/// TIFF compression (O3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TiffCompression {
	/// None.
	None,
	/// LZW, the default.
	Lzw,
	/// Deflate (Adobe), usually the smallest.
	Deflate,
	/// PackBits, simple and fast.
	PackBits,
}

/// How a PDF page holds its picture (O3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PdfImage {
	/// JPEG for colour and grey, lossless for black and white.
	Automatic,
	/// JPEG, embedded as encoded.
	Jpeg,
	/// Flate, with every pixel kept.
	Lossless,
}

/// A format with its options.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OutputFormat {
	/// JPEG at a quality of 1 to 100 (O2).
	Jpeg {
		/// 1 to 100; values outside are clamped.
		quality: u8,
	},
	/// PNG.
	Png {
		/// How hard to compress.
		compression: PngCompression,
	},
	/// TIFF.
	Tiff {
		/// The compression.
		compression: TiffCompression,
	},
	/// A single-page PDF.
	Pdf {
		/// How the picture is held.
		image: PdfImage,
		/// The JPEG quality when the picture is JPEG.
		quality: u8,
	},
}

impl OutputFormat {
	/// JPEG at quality 90 (O2).
	pub const JPEG: OutputFormat = OutputFormat::Jpeg { quality: 90 };
	/// PNG, balanced.
	pub const PNG: OutputFormat = OutputFormat::Png {
		compression: PngCompression::Balanced,
	};
	/// TIFF, LZW.
	pub const TIFF: OutputFormat = OutputFormat::Tiff {
		compression: TiffCompression::Lzw,
	};
	/// PDF, automatic, JPEG at quality 90.
	pub const PDF: OutputFormat = OutputFormat::Pdf {
		image: PdfImage::Automatic,
		quality: 90,
	};

	/// The format without its options.
	pub fn format(&self) -> Format {
		match self {
			OutputFormat::Jpeg { .. } => Format::Jpeg,
			OutputFormat::Png { .. } => Format::Png,
			OutputFormat::Tiff { .. } => Format::Tiff,
			OutputFormat::Pdf { .. } => Format::Pdf,
		}
	}
}

/// What every file carries besides its pixels. The resolution comes from the raster.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Metadata {
	/// The software tag, for example `Platen 0.1.0`.
	pub software: String,
	/// When the file was made; left out of the file when `None` (so tests and goldens repeat).
	pub created: Option<LocalDateTime>,
	/// An ICC profile to embed (O5). The hook for later: JPEG, PNG and TIFF write it when it is given; PDF does not yet.
	pub icc_profile: Option<Vec<u8>>,
}

impl Metadata {
	/// The software tag this build writes.
	pub fn software_tag() -> String {
		format!("Platen {}", env!("CARGO_PKG_VERSION"))
	}

	/// The usual metadata: this build's software tag, no date, no profile.
	pub fn platen() -> Self {
		Self {
			software: Self::software_tag(),
			created: None,
			icc_profile: None,
		}
	}

	/// The same with the creation time.
	pub fn at(mut self, created: LocalDateTime) -> Self {
		self.created = Some(created);
		self
	}
}

impl Default for Metadata {
	fn default() -> Self {
		Self::platen()
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn sixteen_bits_moves_the_format() {
		for f in [Format::Jpeg, Format::Pdf] {
			assert!(!f.can_hold(ColourSpace::Rgb, 16));
			assert_eq!(f.for_depth(ColourSpace::Rgb, 16), Format::Tiff);
			assert!(f.can_hold(ColourSpace::Rgb, 8));
			assert_eq!(f.for_depth(ColourSpace::Rgb, 8), f);
		}
		for f in [Format::Png, Format::Tiff] {
			assert!(f.can_hold(ColourSpace::Grey, 16));
			assert_eq!(f.for_depth(ColourSpace::Grey, 16), f);
		}
		assert!(Format::Pdf.can_hold(ColourSpace::Grey, 1));
		assert!(!Format::Png.can_hold(ColourSpace::Grey, 4));
	}

	#[test]
	fn extensions() {
		let got: Vec<_> = Format::ALL.iter().map(|f| f.extension()).collect();
		assert_eq!(got, ["jpg", "png", "tif", "pdf"]);
		assert_eq!(OutputFormat::PDF.format(), Format::Pdf);
	}
}
