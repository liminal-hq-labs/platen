// The file system, behind a trait so tests can fill the disk, take away permission or interrupt a write.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::error::OutputError;

/// A file being written next to its final place. Dropping it without [`TempFile::persist_new`] removes it, so an interrupted
/// write never leaves a file under the final name.
pub trait TempFile: Write {
	/// Flushes to disk and gives the file its final name, **without replacing** anything: if `dest` exists by now the
	/// error kind is [`io::ErrorKind::AlreadyExists`] and the temporary file is removed.
	fn persist_new(self: Box<Self>, dest: &Path) -> io::Result<()>;
}

/// What the output code needs from the disk.
pub trait FileSystem {
	/// True when something (a file, a folder or a link) is at `path`.
	fn exists(&self, path: &Path) -> bool;
	/// True when `path` is a folder.
	fn is_dir(&self, path: &Path) -> bool;
	/// Makes a folder and its parents.
	fn create_dir_all(&self, path: &Path) -> io::Result<()>;
	/// Bytes available to this user in the folder's file system.
	fn free_space(&self, dir: &Path) -> io::Result<u64>;
	/// A new temporary file in `dir`, on the same file system as the files that will be kept there.
	fn create_temp(&self, dir: &Path) -> io::Result<Box<dyn TempFile>>;
}

/// The real disk.
#[derive(Clone, Copy, Debug, Default)]
pub struct RealFs;

struct RealTemp(tempfile::NamedTempFile);

impl Write for RealTemp {
	fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
		self.0.write(buf)
	}
	fn flush(&mut self) -> io::Result<()> {
		self.0.flush()
	}
}

impl TempFile for RealTemp {
	fn persist_new(self: Box<Self>, dest: &Path) -> io::Result<()> {
		let this = *self;
		this.0.as_file().sync_all()?;
		// `persist_noclobber` links or renames without replacing, so two writers can never lose a file to each other.
		this.0
			.persist_noclobber(dest)
			.map(drop)
			.map_err(|e| e.error)
	}
}

impl FileSystem for RealFs {
	fn exists(&self, path: &Path) -> bool {
		path.symlink_metadata().is_ok()
	}

	fn is_dir(&self, path: &Path) -> bool {
		path.is_dir()
	}

	fn create_dir_all(&self, path: &Path) -> io::Result<()> {
		std::fs::create_dir_all(path)
	}

	fn free_space(&self, dir: &Path) -> io::Result<u64> {
		let stat = rustix::fs::statvfs(dir)?;
		Ok(stat.f_bavail.saturating_mul(stat.f_frsize))
	}

	fn create_temp(&self, dir: &Path) -> io::Result<Box<dyn TempFile>> {
		let file = tempfile::Builder::new()
			.prefix(".platen-")
			.suffix(".part")
			.tempfile_in(dir)?;
		Ok(Box::new(RealTemp(file)))
	}
}

/// Maps a failure at `dir` to the error the UI names.
pub fn map_io(dir: &Path, err: &io::Error) -> OutputError {
	use io::ErrorKind as K;
	let path = dir.to_path_buf();
	match err.kind() {
		K::NotFound => OutputError::DestinationMissing { path },
		K::PermissionDenied | K::ReadOnlyFilesystem | K::NotADirectory => {
			OutputError::DestinationNotWritable { path }
		}
		K::StorageFull | K::QuotaExceeded | K::FileTooLarge => OutputError::DiskFull { path },
		_ => OutputError::Io {
			path,
			detail: err.to_string(),
		},
	}
}

/// A file system in memory, with switches for the failures the UI has words for. For tests of this crate and of the app.
#[derive(Clone, Debug, Default)]
pub struct MemFs {
	state: Arc<Mutex<MemState>>,
}

#[derive(Debug, Default)]
struct MemState {
	files: BTreeMap<PathBuf, Vec<u8>>,
	dirs: BTreeSet<PathBuf>,
	/// Bytes free; `None` is unlimited.
	free: Option<u64>,
	/// Folders that refuse every write.
	read_only: BTreeSet<PathBuf>,
	/// Fail a temporary file's write with `StorageFull` once it holds this many bytes.
	fail_after: Option<usize>,
	/// A file to create just before the next `persist_new`, as if another program won the race.
	race: Option<PathBuf>,
	next_temp: u64,
	temps: BTreeSet<PathBuf>,
}

impl MemFs {
	/// An empty disk with no folders.
	pub fn new() -> Self {
		Self::default()
	}

	fn lock(&self) -> std::sync::MutexGuard<'_, MemState> {
		self.state
			.lock()
			.expect("the mock disk lock is not poisoned")
	}

	/// Adds a folder (and its parents).
	pub fn add_dir(&self, path: impl AsRef<Path>) {
		let mut s = self.lock();
		for p in path.as_ref().ancestors() {
			if !p.as_os_str().is_empty() {
				s.dirs.insert(p.to_path_buf());
			}
		}
	}

	/// Adds a file with its contents, making its folder.
	pub fn add_file(&self, path: impl AsRef<Path>, bytes: &[u8]) {
		if let Some(parent) = path.as_ref().parent() {
			self.add_dir(parent);
		}
		self.lock()
			.files
			.insert(path.as_ref().to_path_buf(), bytes.to_vec());
	}

	/// Sets the free space; `None` is unlimited.
	pub fn set_free_space(&self, bytes: Option<u64>) {
		self.lock().free = bytes;
	}

	/// Makes a folder refuse writes.
	pub fn set_read_only(&self, path: impl AsRef<Path>) {
		self.lock().read_only.insert(path.as_ref().to_path_buf());
	}

	/// Makes every temporary file fail with `StorageFull` after `bytes` bytes.
	pub fn fail_writes_after(&self, bytes: usize) {
		self.lock().fail_after = Some(bytes);
	}

	/// Creates `path` just before the next file is kept, as if another program had made it first.
	pub fn race_on_next_persist(&self, path: impl AsRef<Path>) {
		self.lock().race = Some(path.as_ref().to_path_buf());
	}

	/// The contents of a kept file.
	pub fn read(&self, path: impl AsRef<Path>) -> Option<Vec<u8>> {
		self.lock().files.get(path.as_ref()).cloned()
	}

	/// The paths of every kept file, in order.
	pub fn files(&self) -> Vec<PathBuf> {
		self.lock().files.keys().cloned().collect()
	}

	/// How many temporary files exist right now (zero after any write, finished or not).
	pub fn temp_count(&self) -> usize {
		self.lock().temps.len()
	}
}

struct MemTemp {
	state: Arc<Mutex<MemState>>,
	path: PathBuf,
	buf: Vec<u8>,
	done: bool,
}

impl Write for MemTemp {
	fn write(&mut self, data: &[u8]) -> io::Result<usize> {
		let fail_after = self.state.lock().expect("lock").fail_after;
		if let Some(limit) = fail_after
			&& self.buf.len() + data.len() > limit
		{
			let room = limit.saturating_sub(self.buf.len());
			if room == 0 {
				return Err(io::Error::from(io::ErrorKind::StorageFull));
			}
			self.buf.extend_from_slice(&data[..room]);
			return Ok(room);
		}
		self.buf.extend_from_slice(data);
		Ok(data.len())
	}

	fn flush(&mut self) -> io::Result<()> {
		Ok(())
	}
}

impl TempFile for MemTemp {
	fn persist_new(mut self: Box<Self>, dest: &Path) -> io::Result<()> {
		let mut s = self.state.lock().expect("lock");
		if let Some(race) = s.race.take() {
			s.files.insert(race, b"someone else's file".to_vec());
		}
		self.done = true;
		s.temps.remove(&self.path);
		if s.files.contains_key(dest) || s.dirs.contains(dest) {
			return Err(io::Error::from(io::ErrorKind::AlreadyExists));
		}
		let data = std::mem::take(&mut self.buf);
		s.files.insert(dest.to_path_buf(), data);
		Ok(())
	}
}

impl Drop for MemTemp {
	fn drop(&mut self) {
		if !self.done {
			self.state.lock().expect("lock").temps.remove(&self.path);
		}
	}
}

impl FileSystem for MemFs {
	fn exists(&self, path: &Path) -> bool {
		let s = self.lock();
		s.files.contains_key(path) || s.dirs.contains(path)
	}

	fn is_dir(&self, path: &Path) -> bool {
		self.lock().dirs.contains(path)
	}

	fn create_dir_all(&self, path: &Path) -> io::Result<()> {
		if self.lock().files.contains_key(path) {
			return Err(io::Error::from(io::ErrorKind::AlreadyExists));
		}
		self.add_dir(path);
		Ok(())
	}

	fn free_space(&self, _dir: &Path) -> io::Result<u64> {
		Ok(self.lock().free.unwrap_or(u64::MAX))
	}

	fn create_temp(&self, dir: &Path) -> io::Result<Box<dyn TempFile>> {
		let mut s = self.lock();
		if !s.dirs.contains(dir) {
			return Err(io::Error::from(io::ErrorKind::NotFound));
		}
		if s.read_only.contains(dir) {
			return Err(io::Error::from(io::ErrorKind::PermissionDenied));
		}
		s.next_temp += 1;
		let path = dir.join(format!(".platen-{}.part", s.next_temp));
		s.temps.insert(path.clone());
		Ok(Box::new(MemTemp {
			state: Arc::clone(&self.state),
			path,
			buf: Vec::new(),
			done: false,
		}))
	}
}
