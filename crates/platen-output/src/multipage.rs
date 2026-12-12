// Multi-page files: the writer that takes pages one at a time, the page plan and the job's naming (WP-PLT-18).
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Multi-page PDF and TIFF, written incrementally.
//!
//! A feeder job hands pages over as they arrive. [`MultiPageWriter::add_page`] encodes each one at once and moves the encoded
//! bytes to a [`Spill`] (a file on disk), keeping only a few dozen bytes per page in memory. At the end
//! [`MultiPageWriter::finish`] streams the pages from the spill into the output in the order the page strip gives
//! ([`PagePlan`]: reordered, some left out, some turned), through the same temporary file and no-overwrite rename as every
//! other file ([`crate::save_bytes`], PLT-101).
//!
//! **Memory (PLT-131).** While a job runs the writer holds the page record (about 100 bytes, plus the strip table for a TIFF,
//! 4 bytes a strip) for each page, and for one `add_page` call the raster the caller lends plus its encoded form. Finishing
//! copies with a 64 KiB buffer. So 50 or 500 pages cost the same as one page plus the index.
//!
//! **Where the spill goes.** [`FileSpill::in_dir`] with the destination folder, or any folder on a disk. Not `/tmp`: it is
//! often a RAM disk, which would defeat the purpose.
//!
//! **Cancel and jam.** Nothing is ever written under the final name until [`MultiPageWriter::finish`] or
//! [`MultiPageWriter::save_partial`] runs. [`MultiPageWriter::cancel`] (or just dropping the writer) removes the spill and
//! leaves no file at all; `save_partial` writes the pages scanned so far as a complete, valid file.
//!
//! **Rotation at finish is metadata** (PDF `/Rotate`, TIFF `Orientation`): lossless and instant, and every reader of note honours
//! it. Turning the pixels (for a reader that ignores the tag) is `platen_imaging::rotate_quarters` before `add_page`.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use platen_core::Raster;

use crate::destination::create_destination;
use crate::error::OutputError;
use crate::format::{Format, Metadata, OutputFormat};
use crate::fsys::map_io;
use crate::naming::{NameAllocator, NamePlan};
use crate::pdf_multi::{self, PdfPage};
use crate::save::{SaveTarget, Saved};
use crate::template::NameContext;
use crate::tiff_multi::{self, TiffPage};

pub use crate::pdf_multi::PdfOverlay;

/// How often a name is tried again after another program takes it first.
const RACE_RETRIES: u32 = 50;

/// A place for encoded pages while the job runs: append-only, read back in any order.
pub trait Spill {
	/// Appends `data` and returns the offset it starts at. On failure nothing is recorded: the next append starts where the
	/// last good one ended.
	fn append(&mut self, data: &[u8]) -> io::Result<u64>;
	/// Copies `len` bytes from `offset` to `out`.
	fn copy_to(&mut self, offset: u64, len: u64, out: &mut dyn Write) -> io::Result<()>;
	/// Bytes held.
	fn len(&self) -> u64;
	/// True when nothing is held.
	fn is_empty(&self) -> bool {
		self.len() == 0
	}
	/// The folder, for error messages.
	fn location(&self) -> PathBuf;
}

/// A spill in an anonymous file: it has no name, so a crash or a drop removes it.
#[derive(Debug)]
pub struct FileSpill {
	file: File,
	len: u64,
	dir: PathBuf,
}

impl FileSpill {
	/// A spill file in `dir` (the destination folder, or `~/.cache`). Not `/tmp`, which may be a RAM disk.
	pub fn in_dir(dir: &Path) -> io::Result<Self> {
		Ok(Self {
			file: tempfile::tempfile_in(dir)?,
			len: 0,
			dir: dir.to_path_buf(),
		})
	}
}

impl Spill for FileSpill {
	fn append(&mut self, data: &[u8]) -> io::Result<u64> {
		let at = self.len;
		self.file.seek(SeekFrom::Start(at))?;
		if let Err(e) = self.file.write_all(data) {
			// Drop what part of the write landed, so the file is as long as the record says.
			let _ = self.file.set_len(at);
			return Err(e);
		}
		self.len = at + data.len() as u64;
		Ok(at)
	}

	fn copy_to(&mut self, offset: u64, len: u64, out: &mut dyn Write) -> io::Result<()> {
		self.file.seek(SeekFrom::Start(offset))?;
		let mut limited = (&mut self.file).take(len);
		let copied = io::copy(&mut limited, out)?;
		if copied == len {
			Ok(())
		} else {
			Err(io::Error::from(io::ErrorKind::UnexpectedEof))
		}
	}

	fn len(&self) -> u64 {
		self.len
	}

	fn location(&self) -> PathBuf {
		self.dir.clone()
	}
}

/// A spill in memory, for tests of the app and of this crate. It defeats the memory budget, so a job never uses it.
#[derive(Debug, Default)]
pub struct MemSpill {
	data: Vec<u8>,
	/// Fail an append with `StorageFull` once the spill would hold more than this many bytes.
	limit: Option<usize>,
}

impl MemSpill {
	/// An empty spill.
	pub fn new() -> Self {
		Self::default()
	}

	/// An empty spill that refuses to grow past `bytes` (a full disk).
	pub fn with_limit(bytes: usize) -> Self {
		Self {
			data: Vec::new(),
			limit: Some(bytes),
		}
	}
}

impl Spill for MemSpill {
	fn append(&mut self, data: &[u8]) -> io::Result<u64> {
		if self.limit.is_some_and(|l| self.data.len() + data.len() > l) {
			return Err(io::Error::from(io::ErrorKind::StorageFull));
		}
		let at = self.data.len() as u64;
		self.data.extend_from_slice(data);
		Ok(at)
	}

	fn copy_to(&mut self, offset: u64, len: u64, out: &mut dyn Write) -> io::Result<()> {
		let from = usize::try_from(offset).map_err(io::Error::other)?;
		let to = from
			.checked_add(usize::try_from(len).map_err(io::Error::other)?)
			.filter(|t| *t <= self.data.len())
			.ok_or_else(|| io::Error::from(io::ErrorKind::UnexpectedEof))?;
		out.write_all(&self.data[from..to])
	}

	fn len(&self) -> u64 {
		self.data.len() as u64
	}

	fn location(&self) -> PathBuf {
		PathBuf::from("(memory)")
	}
}

/// A page's handle: its number in the order it was added, from 0. It never changes, whatever the plan does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PageId(pub u32);

/// A clockwise turn applied when the file is finished.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Rotation {
	/// As scanned.
	#[default]
	None,
	/// A quarter turn clockwise.
	Cw90,
	/// A half turn.
	Cw180,
	/// Three quarters clockwise (a quarter turn back).
	Cw270,
}

impl Rotation {
	/// The turn in degrees clockwise.
	pub fn degrees(self) -> u32 {
		match self {
			Rotation::None => 0,
			Rotation::Cw90 => 90,
			Rotation::Cw180 => 180,
			Rotation::Cw270 => 270,
		}
	}

	/// From any number of degrees that is a multiple of 90 (negative turns go the other way); `None` for the rest.
	pub fn from_degrees(degrees: i32) -> Option<Self> {
		if degrees % 90 != 0 {
			return None;
		}
		Some(match degrees.rem_euclid(360) {
			90 => Rotation::Cw90,
			180 => Rotation::Cw180,
			270 => Rotation::Cw270,
			_ => Rotation::None,
		})
	}

	/// This turn followed by `other`.
	pub fn then(self, other: Rotation) -> Rotation {
		Rotation::from_degrees((self.degrees() + other.degrees()) as i32)
			.expect("a sum of quarter turns is a quarter turn")
	}
}

/// What to write, in order: which pages, each with the extra turn to give it. Pages not listed are left out (deleted), and a
/// page listed twice is written twice.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PagePlan {
	items: Vec<(PageId, Rotation)>,
}

impl PagePlan {
	/// Every page of the writer, in the order added, as scanned.
	pub fn all(pages: usize) -> Self {
		Self {
			items: (0..pages as u32)
				.map(|i| (PageId(i), Rotation::None))
				.collect(),
		}
	}

	/// These pages in this order, as scanned.
	pub fn in_order(ids: impl IntoIterator<Item = PageId>) -> Self {
		Self {
			items: ids.into_iter().map(|id| (id, Rotation::None)).collect(),
		}
	}

	/// Adds a page at the end with a turn.
	pub fn push(&mut self, id: PageId, rotation: Rotation) {
		self.items.push((id, rotation));
	}

	/// Leaves a page out.
	pub fn remove(&mut self, id: PageId) {
		self.items.retain(|(i, _)| *i != id);
	}

	/// Turns a page further (on top of any turn it has).
	pub fn rotate(&mut self, id: PageId, by: Rotation) {
		for (i, r) in &mut self.items {
			if *i == id {
				*r = r.then(by);
			}
		}
	}

	/// Moves the page at position `from` to position `to` (the page strip's drag). Out of range does nothing.
	pub fn move_page(&mut self, from: usize, to: usize) {
		if from < self.items.len() && to < self.items.len() {
			let item = self.items.remove(from);
			self.items.insert(to, item);
		}
	}

	/// The pages, in order, with their turns.
	pub fn items(&self) -> &[(PageId, Rotation)] {
		&self.items
	}

	/// How many pages the file will have.
	pub fn len(&self) -> usize {
		self.items.len()
	}

	/// True when the plan writes nothing.
	pub fn is_empty(&self) -> bool {
		self.items.is_empty()
	}
}

/// How to add one page when it differs from the writer's own settings.
#[derive(Clone, Debug, Default)]
pub struct PageOptions {
	/// A format with options for this page alone: PDF's `image` and `quality`, TIFF's compression. It must be the writer's
	/// format; a PDF page cannot go into a TIFF.
	pub encoding: Option<OutputFormat>,
	/// The invisible text layer of a searchable PDF (the hook for WP-PLT-19). Ignored by TIFF.
	pub overlay: Option<PdfOverlay>,
}

/// What the app shows of a page without holding it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageInfo {
	/// The handle.
	pub id: PageId,
	/// Pixels across.
	pub width: u32,
	/// Pixels down.
	pub height: u32,
	/// The resolution it was scanned at.
	pub dpi: u32,
	/// Bytes the encoded page holds in the spill.
	pub encoded_bytes: u64,
}

enum Pages {
	Pdf(Vec<PdfPage>),
	Tiff(Vec<TiffPage>),
}

/// A multi-page PDF or TIFF being built, page by page.
pub struct MultiPageWriter {
	format: OutputFormat,
	meta: Metadata,
	spill: Box<dyn Spill>,
	pages: Pages,
}

impl std::fmt::Debug for MultiPageWriter {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.debug_struct("MultiPageWriter")
			.field("format", &self.format)
			.field("pages", &self.page_count())
			.field("spilled_bytes", &self.spill.len())
			.finish()
	}
}

impl MultiPageWriter {
	/// A writer for `format` (PDF or TIFF; the options are the default for every page). Anything else is an error: JPEG and
	/// PNG hold one page, so a job of those is one file a page.
	pub fn new(
		format: OutputFormat,
		meta: Metadata,
		spill: Box<dyn Spill>,
	) -> Result<Self, OutputError> {
		let pages = match format {
			OutputFormat::Pdf { .. } => Pages::Pdf(Vec::new()),
			OutputFormat::Tiff { .. } => Pages::Tiff(Vec::new()),
			other => {
				return Err(OutputError::Encode {
					format: other.format(),
					detail: "the format holds one page; use one file a page".to_owned(),
				});
			}
		};
		Ok(Self {
			format,
			meta,
			spill,
			pages,
		})
	}

	/// The format of the file.
	pub fn format(&self) -> Format {
		self.format.format()
	}

	/// How many pages are held.
	pub fn page_count(&self) -> usize {
		match &self.pages {
			Pages::Pdf(p) => p.len(),
			Pages::Tiff(p) => p.len(),
		}
	}

	/// The pages held, in the order added.
	pub fn pages(&self) -> Vec<PageInfo> {
		match &self.pages {
			Pages::Pdf(p) => p
				.iter()
				.enumerate()
				.map(|(i, p)| p.info(PageId(i as u32)))
				.collect(),
			Pages::Tiff(p) => p
				.iter()
				.enumerate()
				.map(|(i, p)| p.info(PageId(i as u32)))
				.collect(),
		}
	}

	/// Bytes the encoded pages hold in the spill.
	pub fn spilled_bytes(&self) -> u64 {
		self.spill.len()
	}

	/// Adds a page with the writer's own settings. See [`add_page_with`](Self::add_page_with).
	pub fn add_page(&mut self, raster: &Raster) -> Result<PageId, OutputError> {
		self.add_page_with(raster, &PageOptions::default())
	}

	/// Encodes a page and moves it to the spill. Its own size and resolution become the page's (a mixed job is fine). On an
	/// error (a depth the format cannot hold, a full disk) the writer is as it was and the job can go on or finish.
	pub fn add_page_with(
		&mut self,
		raster: &Raster,
		options: &PageOptions,
	) -> Result<PageId, OutputError> {
		let format = options.encoding.unwrap_or(self.format);
		if format.format() != self.format.format() {
			return Err(OutputError::Encode {
				format: format.format(),
				detail: format!(
					"a {:?} page cannot go into a {:?} file",
					format.format(),
					self.format.format()
				),
			});
		}
		let params = raster.params();
		if !format.format().can_hold(params.space, params.depth) {
			return Err(OutputError::Encode {
				format: format.format(),
				detail: format!("{} bits per sample cannot be held", params.depth),
			});
		}
		if raster.width() == 0 || raster.height() == 0 {
			return Err(OutputError::Encode {
				format: format.format(),
				detail: "the page is empty".to_owned(),
			});
		}
		let id = PageId(self.page_count() as u32);
		let spill: &mut dyn Spill = &mut *self.spill;
		match (&mut self.pages, format) {
			(Pages::Pdf(pages), OutputFormat::Pdf { image, quality }) => {
				pages.push(pdf_multi::add_page(
					spill,
					raster,
					image,
					quality,
					&self.meta,
					options.overlay.as_ref(),
				)?);
			}
			(Pages::Tiff(pages), OutputFormat::Tiff { compression }) => {
				pages.push(tiff_multi::add_page(spill, raster, compression)?);
			}
			_ => unreachable!("the format was checked against the writer's"),
		}
		Ok(id)
	}

	/// Writes every page in the order added. See [`finish`](Self::finish).
	pub fn finish_all(
		self,
		target: &SaveTarget<'_>,
		names: &mut NameAllocator,
		item: u32,
	) -> Result<Saved, OutputError> {
		let plan = PagePlan::all(self.page_count());
		self.finish(&plan, target, names, item)
	}

	/// Writes the file: the pages of `plan`, in its order and with its turns, as the next name `names` gives for `item`.
	///
	/// - The file is made through a temporary file in the destination folder and kept without replacing anything (PLT-101);
	///   a failure at any point leaves no file under the final name.
	/// - An empty plan is an error: a PDF or TIFF with no pages is not a file.
	/// - A plan naming a page the writer does not hold is an error.
	pub fn finish(
		mut self,
		plan: &PagePlan,
		target: &SaveTarget<'_>,
		names: &mut NameAllocator,
		item: u32,
	) -> Result<Saved, OutputError> {
		let format = self.format.format();
		if plan.is_empty() {
			return Err(OutputError::Encode {
				format,
				detail: "there are no pages to write".to_owned(),
			});
		}
		if plan
			.items()
			.iter()
			.any(|(id, _)| id.0 as usize >= self.page_count())
		{
			return Err(OutputError::Encode {
				format,
				detail: "the page plan names a page that is not there".to_owned(),
			});
		}
		let estimate = match &self.pages {
			Pages::Pdf(p) => pdf_multi::estimate(p, plan),
			Pages::Tiff(p) => tiff_multi::estimate(p, plan),
		};
		let dir = target.dir;
		stream_to_file(target, names, item, estimate, |out| {
			let spill: &mut dyn Spill = &mut *self.spill;
			match &self.pages {
				Pages::Pdf(pages) => pdf_multi::write(pages, plan, &self.meta, spill, out, dir),
				Pages::Tiff(pages) => tiff_multi::write(pages, plan, &self.meta, spill, out, dir),
			}
		})
	}

	/// The jam path: writes the pages scanned so far, in the order added, as a complete file. `Ok(None)` when no page was
	/// scanned (there is nothing to save, and no file is made). The writer is used up either way.
	pub fn save_partial(
		self,
		target: &SaveTarget<'_>,
		names: &mut NameAllocator,
		item: u32,
	) -> Result<Option<Saved>, OutputError> {
		if self.page_count() == 0 {
			return Ok(None);
		}
		self.finish_all(target, names, item).map(Some)
	}

	/// The cancel path: throws the pages away. Nothing was written under any name, so there is nothing to remove.
	pub fn cancel(self) {
		drop(self);
	}
}

/// The writing half of every finish: folder checks, a temporary file, the stream, a no-overwrite rename and a retry when
/// another program takes the name first (the shape of [`crate::save_bytes`], with the bytes coming from `write`).
fn stream_to_file(
	target: &SaveTarget<'_>,
	names: &mut NameAllocator,
	item: u32,
	estimate: u64,
	mut write: impl FnMut(&mut dyn Write) -> Result<(), OutputError>,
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
		&& free < estimate
	{
		return Err(OutputError::DiskFull {
			path: dir.to_path_buf(),
		});
	}
	for _ in 0..RACE_RETRIES {
		let chosen = names.next_name(target.fs, dir, item)?;
		let dest = dir.join(&chosen.name);
		let mut temp = target.fs.create_temp(dir).map_err(|e| map_io(dir, &e))?;
		let mut counted = CountingWriter::new(&mut temp);
		write(&mut counted)?;
		let bytes = counted.written;
		temp.flush().map_err(|e| map_io(dir, &e))?;
		match temp.persist_new(&dest) {
			Ok(()) => {
				return Ok(Saved {
					path: dest,
					name: chosen.name,
					bytes,
					n: chosen.n,
				});
			}
			Err(e) if e.kind() == io::ErrorKind::AlreadyExists => names.reject(&chosen.name),
			Err(e) => return Err(map_io(dir, &e)),
		}
	}
	Err(OutputError::Io {
		path: dir.to_path_buf(),
		detail: "the file name kept being taken".to_owned(),
	})
}

/// Counts what goes through it, so a writer can know offsets and the final size.
pub(crate) struct CountingWriter<'a> {
	inner: &'a mut dyn Write,
	pub(crate) written: u64,
}

impl<'a> CountingWriter<'a> {
	pub(crate) fn new(inner: &'a mut dyn Write) -> Self {
		Self { inner, written: 0 }
	}
}

impl Write for CountingWriter<'_> {
	fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
		let n = self.inner.write(buf)?;
		self.written += n as u64;
		Ok(n)
	}

	fn flush(&mut self) -> io::Result<()> {
		self.inner.flush()
	}
}

/// Maps a spill failure to the error the UI names (the spill's own folder is the one that is full or unwritable).
pub(crate) fn spill_error(spill: &dyn Spill, err: &io::Error) -> OutputError {
	map_io(&spill.location(), err)
}

/// How the files of a job are named (ui.md O4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PagesMode {
	/// One file holds every page: the name has no page suffix.
	AllInOne,
	/// One file a page. `pages` is the count when the job knows it (a flatbed scan with several items); `None` for a feeder
	/// that runs until empty, where the count is not known when the first name is chosen.
	OnePerPage {
		/// The number of pages, when known.
		pages: Option<u32>,
	},
}

/// The allocator for a job's names.
///
/// - [`PagesMode::AllInOne`]: one name, as for any single file: `scan_2026-12-12_001.pdf`.
/// - One file a page, count known: PLT-102's rule (a `_{i}` suffix from two files up when the template has neither `{n}` nor
///   `{i}`).
/// - One file a page, count unknown (PLT-132): the suffix is always added, so a job that turns out to have one page is
///   `scan_1.jpg`, never a name that would have to change when the second page arrives.
pub fn job_names(
	mode: PagesMode,
	plan: NamePlan,
	ctx: NameContext,
	format: Format,
) -> NameAllocator {
	let total = match mode {
		PagesMode::AllInOne => 1,
		PagesMode::OnePerPage { pages: Some(n) } => n.max(1),
		PagesMode::OnePerPage { pages: None } => 2,
	};
	NameAllocator::new(plan, ctx, total, format.extension())
}
