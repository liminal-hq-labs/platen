// The `platen-output` crate.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Output: naming, destinations and the JPEG, PNG, TIFF and PDF encoders. No UI, no scanner dependency.
//!
//! The pieces, in the order a scan uses them:
//!
//! 1. [`Template`] parses the file name template (O7) and says why it is invalid; [`plan_names`] and [`NamePreview`] give the
//!    live "Resulting name" line (O8) without touching the disk.
//! 2. [`UserDirs`], [`Destination`] and [`check_destination`] work out and check the folder (O10): the XDG default, the
//!    person's override, writable, enough room.
//! 3. [`encode`] turns a [`platen_core::Raster`] into the bytes of a JPEG, PNG, TIFF or single-page PDF.
//! 4. [`save_raster`] names it with a [`NameAllocator`], writes it through a temporary file and keeps it without replacing
//!    anything.
//!
//! The clock and the file system are traits ([`Clock`], [`FileSystem`]) so tests choose the date and break the disk.

mod clock;
mod destination;
mod encode;
mod error;
mod format;
mod fsys;
mod multipage;
mod naming;
mod pdf_multi;
mod save;
mod template;
mod tiff_multi;

pub use clock::{Clock, FixedClock, LocalDateTime, SystemClock};
pub use destination::{
	DEFAULT_SUBFOLDER, Destination, RECENT_LIMIT, RecentFolders, UserDirs, check_destination,
	create_destination,
};
pub use encode::encode;
pub use error::{OutputError, TemplateError};
pub use format::{Format, Metadata, OutputFormat, PdfImage, PngCompression, TiffCompression};
pub use fsys::{FileSystem, MemFs, RealFs, TempFile, map_io};
pub use multipage::{
	FileSpill, MemSpill, MultiPageWriter, PageId, PageInfo, PageOptions, PagePlan, PagesMode,
	PdfOverlay, Rotation, Spill, job_names,
};
pub use naming::{ChosenName, NameAllocator, NamePlan, NamePreview, plan_names};
pub use save::{SaveTarget, Saved, save_bytes, save_raster};
pub use template::{
	DEFAULT_TEMPLATE, Kind, MAX_NAME_BYTES, NameContext, Template, Token, short_scanner,
};

/// The crate's name, which the smoke test checks.
pub const CRATE_NAME: &str = "platen-output";

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn crate_is_wired_into_the_workspace() {
		assert_eq!(CRATE_NAME, env!("CARGO_PKG_NAME"));
	}
}
