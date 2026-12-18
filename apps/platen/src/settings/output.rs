// The Output section as the scan job reads it: the format with its options, the name plan, the folder and the checks.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! What the Output section means to a scan (WP-PLT-12, PLT-180 to PLT-183). The form holds the text and the positions
//! the controls edit; these functions turn them into `platen-output`'s own types and ask it for the answers the section
//! shows: whether the template is valid, the names the next files will get, whether the folder can be used. Pure: the disk
//! and the clock arrive as arguments (the injected file system and clock of the app).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use platen_output::{
	ChosenName, Clock, FileSystem, Format as OutFormat, Kind as NameKind, LocalDateTime,
	NameContext, NamePlan, NamePreview, OutputError, OutputFormat, PdfImage, PngCompression,
	TemplateError, TiffCompression, UserDirs, plan_names,
};

use super::form::{Form, Format};
use crate::msg::Kind;

/// The disk, shared with the worker thread.
pub type SharedFs = Arc<dyn FileSystem + Send + Sync>;

/// The clock, shared with the worker thread.
pub type SharedClock = Arc<dyn Clock + Send + Sync>;

/// The format and its options as the encoders take them. The compression is the position in the dropdown's list for the
/// format (`view/options.rs`): TIFF LZW, None, Deflate, PackBits; PNG Balanced, Fast, Smallest; PDF Automatic, JPEG, Lossless.
pub fn output_format(form: &Form) -> OutputFormat {
	match form.format {
		Format::Jpeg => OutputFormat::Jpeg {
			quality: form.quality,
		},
		Format::Png => OutputFormat::Png {
			compression: match form.compression {
				1 => PngCompression::Fast,
				2 => PngCompression::Smallest,
				_ => PngCompression::Balanced,
			},
		},
		Format::Tiff => OutputFormat::Tiff {
			compression: match form.compression {
				1 => TiffCompression::None,
				2 => TiffCompression::Deflate,
				3 => TiffCompression::PackBits,
				_ => TiffCompression::Lzw,
			},
		},
		Format::Pdf => OutputFormat::Pdf {
			image: match form.compression {
				1 => PdfImage::Jpeg,
				2 => PdfImage::Lossless,
				_ => PdfImage::Automatic,
			},
			quality: form.quality,
		},
	}
}

/// Why the template is not valid, or `None` when it is (O7).
pub fn template_problem(form: &Form) -> Option<TemplateError> {
	platen_output::Template::parse(&form.template).err()
}

/// The naming settings of a scan: the template, the digits and the next number (O7, O9).
pub fn name_plan(form: &Form) -> Result<NamePlan, TemplateError> {
	Ok(NamePlan {
		template: platen_output::Template::parse(&form.template)?,
		digits: form.digits,
		first_n: form.counter,
	})
}

/// The facts a name can use: the moment, the scanner's model, the kind and the resolution.
pub fn name_context(now: LocalDateTime, scanner: &str, form: &Form) -> NameContext {
	NameContext {
		now,
		scanner: scanner.to_owned(),
		kind: match form.kind {
			Kind::Photo => NameKind::Photo,
			Kind::Document => NameKind::Document,
		},
		dpi: form.settings.resolution,
	}
}

/// The folder the Save to field names, with `~` and a relative path worked out (O10).
pub fn folder(form: &Form, dirs: &UserDirs) -> Option<PathBuf> {
	dirs.resolve_typed(&form.folder)
}

/// Whether the folder in the field is the default one, which is made on first save without asking (O10).
pub fn is_default_folder(form: &Form, dirs: &UserDirs) -> bool {
	folder(form, dirs).is_some_and(|dir| dir == dirs.default_destination())
}

/// The names the next `total` files would get, as the Resulting name line shows them.
pub fn resulting_names(
	form: &Form,
	fs: &dyn FileSystem,
	dirs: &UserDirs,
	now: LocalDateTime,
	scanner: &str,
	total: u32,
) -> Result<Vec<ChosenName>, OutputError> {
	let plan = name_plan(form)?;
	let ctx = name_context(now, scanner, form);
	let dir = folder(form, dirs).unwrap_or_else(|| PathBuf::from("."));
	plan_names(fs, &dir, &plan, &ctx, total.max(1), form.extension())
}

/// The Resulting name line as parts, or why there is none.
pub fn name_line(
	form: &Form,
	fs: &dyn FileSystem,
	dirs: &UserDirs,
	now: LocalDateTime,
	scanner: &str,
	total: u32,
) -> Result<NamePreview, OutputError> {
	let names = resulting_names(form, fs, dirs, now, scanner, total)?;
	NamePreview::from_names(&names).ok_or(OutputError::Io {
		path: Path::new(".").to_path_buf(),
		detail: "no name".to_owned(),
	})
}

/// About how many bytes a file of `pixel_bytes` uncompressed pixels takes on the disk, for the check that there is room.
/// Lossy formats are far smaller than their pixels and lossless ones about half; the check is a guard against a full disk,
/// not an accounting, so it errs toward asking for less (PLT-182).
pub fn estimate_file_bytes(format: OutFormat, pixel_bytes: u64) -> u64 {
	match format {
		OutFormat::Jpeg | OutFormat::Pdf => pixel_bytes / 10,
		_ => pixel_bytes / 2,
	}
}

/// The size of the smallest picture the thumbnail strip draws.
pub const THUMBNAIL: u32 = 96;

#[cfg(test)]
mod tests {
	use super::*;
	use platen_output::MemFs;

	fn form() -> Form {
		Form::new()
	}

	#[test]
	fn the_dropdown_positions_become_the_encoders_options() {
		let mut f = form();
		f.format = Format::Tiff;
		f.compression = 0;
		assert_eq!(
			output_format(&f),
			OutputFormat::Tiff {
				compression: TiffCompression::Lzw
			}
		);
		f.compression = 3;
		assert_eq!(
			output_format(&f),
			OutputFormat::Tiff {
				compression: TiffCompression::PackBits
			}
		);
		f.format = Format::Png;
		f.compression = 2;
		assert_eq!(
			output_format(&f),
			OutputFormat::Png {
				compression: PngCompression::Smallest
			}
		);
		f.format = Format::Jpeg;
		f.quality = 70;
		assert_eq!(output_format(&f), OutputFormat::Jpeg { quality: 70 });
	}

	#[test]
	fn a_bad_template_says_why() {
		let mut f = form();
		f.template = "scan_{foo}".into();
		assert!(matches!(
			template_problem(&f),
			Some(TemplateError::UnknownToken { .. })
		));
		f.template = String::new();
		assert_eq!(template_problem(&f), Some(TemplateError::Empty));
		f.template = "scan_{n}".into();
		assert_eq!(template_problem(&f), None);
	}

	#[test]
	fn the_resulting_name_follows_the_counter_and_skips_what_is_taken() {
		let fs = MemFs::new();
		fs.add_file("/pics/scan_2026-12-12_001.jpg", b"x");
		let dirs = UserDirs {
			home: Some("/home/ada".into()),
			pictures: Some("/home/ada/Pictures".into()),
		};
		let mut f = form();
		f.folder = "/pics".into();
		let now = LocalDateTime::new(2026, 12, 12, 9, 0, 0);
		let line = name_line(&f, &fs, &dirs, now, "Mock Flatbed", 1).unwrap();
		assert_eq!(line.first, "scan_2026-12-12_002.jpg");
		let line = name_line(&f, &fs, &dirs, now, "Mock Flatbed", 3).unwrap();
		assert_eq!(line.first, "scan_2026-12-12_002.jpg");
		assert_eq!(line.last_tail.as_deref(), Some("004.jpg"));
		assert_eq!(line.count, 3);
	}
}
