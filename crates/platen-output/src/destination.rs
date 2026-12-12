// The destination folder: the XDG default, the override, typed paths and the checks before a scan (PLT-13).
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::error::OutputError;
use crate::fsys::{FileSystem, map_io};

/// The folder under Pictures the default destination uses.
pub const DEFAULT_SUBFOLDER: &str = "Scans";

/// How many recent folders the Save to menu lists.
pub const RECENT_LIMIT: usize = 8;

/// The places the default destination is worked out from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UserDirs {
	/// The home folder.
	pub home: Option<PathBuf>,
	/// The XDG Pictures folder (`XDG_PICTURES_DIR` in `user-dirs.dirs`).
	pub pictures: Option<PathBuf>,
}

impl UserDirs {
	/// Reads the person's XDG user directories from the environment and `user-dirs.dirs`.
	pub fn system() -> Self {
		Self::from_sources(&|name| std::env::var_os(name), &|path| {
			std::fs::read_to_string(path).ok()
		})
	}

	/// The same with the environment and the file reader given, so tests need neither.
	///
	/// - Home is `$HOME`, else the system's idea of it.
	/// - Pictures is `$XDG_PICTURES_DIR` when it is an absolute path, else the `XDG_PICTURES_DIR` line of
	///   `$XDG_CONFIG_HOME/user-dirs.dirs` (`~/.config/user-dirs.dirs` without it).
	pub fn from_sources(
		env: &dyn Fn(&str) -> Option<OsString>,
		read: &dyn Fn(&Path) -> Option<String>,
	) -> Self {
		let absolute = |name: &str| env(name).map(PathBuf::from).filter(|p| p.is_absolute());
		let home = absolute("HOME").or_else(std::env::home_dir);
		let config =
			absolute("XDG_CONFIG_HOME").or_else(|| home.as_ref().map(|h| h.join(".config")));
		let from_file = config
			.and_then(|c| read(&c.join("user-dirs.dirs")))
			.and_then(|text| parse_user_dir(&text, "XDG_PICTURES_DIR", home.as_deref()));
		let pictures = absolute("XDG_PICTURES_DIR").or(from_file);
		// xdg-user-dirs writes `$HOME` itself for a directory the person turned off: it is not a Pictures folder.
		let pictures = pictures.filter(|p| Some(p) != home.as_ref());
		Self { home, pictures }
	}

	/// The default destination: the Pictures folder plus `Scans`. Without a Pictures folder, `~/Pictures/Scans`; without a home
	/// folder, `Scans` in the current folder (a last resort that the checks before a scan will still test).
	pub fn default_destination(&self) -> PathBuf {
		let pictures = self
			.pictures
			.clone()
			.or_else(|| self.home.as_ref().map(|h| h.join("Pictures")));
		match pictures {
			Some(p) => p.join(DEFAULT_SUBFOLDER),
			None => PathBuf::from(DEFAULT_SUBFOLDER),
		}
	}

	/// What a typed path means: `~` and `~/x` are in the home folder, and a path that is not absolute is taken as under the
	/// home folder too (a scanner app has no useful current folder). `None` for an empty string.
	pub fn resolve_typed(&self, typed: &str) -> Option<PathBuf> {
		let typed = typed.trim();
		if typed.is_empty() {
			return None;
		}
		let home = self.home.clone().unwrap_or_default();
		let path = if typed == "~" {
			home
		} else if let Some(rest) = typed.strip_prefix("~/") {
			home.join(rest)
		} else if Path::new(typed).is_absolute() {
			PathBuf::from(typed)
		} else {
			home.join(typed)
		};
		Some(normalise(&path))
	}

	/// A path written for display: the home folder shortened to `~`.
	pub fn display(&self, path: &Path) -> String {
		if let Some(home) = &self.home
			&& !home.as_os_str().is_empty()
			&& let Ok(rest) = path.strip_prefix(home)
		{
			return if rest.as_os_str().is_empty() {
				"~".to_owned()
			} else {
				format!("~/{}", rest.display())
			};
		}
		path.display().to_string()
	}
}

/// The value of `key` in the text of a `user-dirs.dirs` file: lines like `XDG_PICTURES_DIR="$HOME/Pictures"`. `$HOME` is
/// replaced; a value that is not an absolute path is ignored.
fn parse_user_dir(text: &str, key: &str, home: Option<&Path>) -> Option<PathBuf> {
	text.lines().find_map(|line| {
		let value = line
			.trim()
			.strip_prefix(key)?
			.trim_start()
			.strip_prefix('=')?
			.trim();
		let value = value
			.strip_prefix('"')
			.and_then(|v| v.strip_suffix('"'))
			.unwrap_or(value);
		let value = match value.strip_prefix("$HOME") {
			Some(rest) => format!("{}{rest}", home?.display()),
			None => value.to_owned(),
		};
		let path = PathBuf::from(value);
		path.is_absolute().then(|| normalise(&path))
	})
}

/// Removes `.`, empty parts and trailing separators, and resolves `..` without touching the disk.
fn normalise(path: &Path) -> PathBuf {
	use std::path::Component;
	let mut out = PathBuf::new();
	for c in path.components() {
		match c {
			Component::CurDir => {}
			Component::ParentDir => {
				if !out.pop() {
					out.push("..");
				}
			}
			c => out.push(c.as_os_str()),
		}
	}
	out
}

/// Where scans are saved: the default, or the person's override (PLT-13).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Destination {
	default: PathBuf,
	override_to: Option<PathBuf>,
}

impl Destination {
	/// The default destination from the XDG user directories, with no override.
	pub fn new(dirs: &UserDirs) -> Self {
		Self {
			default: dirs.default_destination(),
			override_to: None,
		}
	}

	/// A destination from a saved override (the persisted setting). An override equal to the default counts as no override.
	pub fn with_override(dirs: &UserDirs, saved: Option<PathBuf>) -> Self {
		let mut d = Self::new(dirs);
		d.set(saved);
		d
	}

	/// The folder scans go to now.
	pub fn effective(&self) -> &Path {
		self.override_to.as_deref().unwrap_or(&self.default)
	}

	/// The default folder.
	pub fn default_folder(&self) -> &Path {
		&self.default
	}

	/// The override, for saving; `None` when the default is in use.
	pub fn saved_override(&self) -> Option<&Path> {
		self.override_to.as_deref()
	}

	/// True when the folder in use is not the default (the "not the default" marker).
	pub fn is_overridden(&self) -> bool {
		self.override_to.is_some()
	}

	/// Sets the folder to use; the default itself is stored as no override.
	pub fn set(&mut self, folder: Option<PathBuf>) {
		self.override_to = folder.filter(|f| *f != self.default);
	}

	/// The reset button: back to the default.
	pub fn reset(&mut self) {
		self.override_to = None;
	}

	/// "Make default": the folder in use becomes the default and the override clears.
	pub fn make_default(&mut self) {
		if let Some(f) = self.override_to.take() {
			self.default = f;
		}
	}

	/// True when the effective folder is the XDG default and so is created on first save rather than offered to be made.
	pub fn is_default(&self) -> bool {
		self.override_to.is_none()
	}
}

/// The last folders used, newest first, at most [`RECENT_LIMIT`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecentFolders(Vec<PathBuf>);

impl RecentFolders {
	/// A list from saved folders.
	pub fn from_saved(saved: Vec<PathBuf>) -> Self {
		let mut r = Self::default();
		for p in saved.into_iter().rev() {
			r.push(p);
		}
		r
	}

	/// Records a folder as the newest, without a duplicate.
	pub fn push(&mut self, folder: PathBuf) {
		self.0.retain(|p| *p != folder);
		self.0.insert(0, folder);
		self.0.truncate(RECENT_LIMIT);
	}

	/// The folders, newest first.
	pub fn folders(&self) -> &[PathBuf] {
		&self.0
	}
}

/// What the checks before a scan look at.
///
/// - The folder exists, else [`OutputError::DestinationMissing`] (the UI offers "Create it").
/// - A file can be made in it, else [`OutputError::DestinationNotWritable`].
/// - It has at least `needed` bytes free, else [`OutputError::DiskFull`]. A file system that cannot say is taken as having room.
pub fn check_destination(fs: &dyn FileSystem, dir: &Path, needed: u64) -> Result<(), OutputError> {
	if !fs.exists(dir) {
		return Err(OutputError::DestinationMissing {
			path: dir.to_path_buf(),
		});
	}
	if !fs.is_dir(dir) {
		return Err(OutputError::DestinationNotWritable {
			path: dir.to_path_buf(),
		});
	}
	// The only honest test of "writable" is to make a file; dropping it removes it again.
	let probe = fs.create_temp(dir).map_err(|e| map_io(dir, &e))?;
	drop(probe);
	if let Ok(free) = fs.free_space(dir)
		&& free < needed
	{
		return Err(OutputError::DiskFull {
			path: dir.to_path_buf(),
		});
	}
	Ok(())
}

/// Makes the folder and its parents ("Create it", or the first save into the default).
pub fn create_destination(fs: &dyn FileSystem, dir: &Path) -> Result<(), OutputError> {
	if fs.is_dir(dir) {
		return Ok(());
	}
	fs.create_dir_all(dir).map_err(|e| match e.kind() {
		std::io::ErrorKind::AlreadyExists => OutputError::DestinationNotWritable {
			path: dir.to_path_buf(),
		},
		_ => map_io(dir, &e),
	})
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::fsys::MemFs;

	fn dirs() -> UserDirs {
		UserDirs {
			home: Some(PathBuf::from("/home/ada")),
			pictures: Some(PathBuf::from("/home/ada/Pictures")),
		}
	}

	#[test]
	fn the_default_is_pictures_scans() {
		assert_eq!(
			dirs().default_destination(),
			PathBuf::from("/home/ada/Pictures/Scans")
		);
	}

	#[test]
	fn a_custom_xdg_pictures_folder_is_followed() {
		let d = UserDirs {
			home: Some(PathBuf::from("/home/ada")),
			pictures: Some(PathBuf::from("/home/ada/Images")),
		};
		assert_eq!(
			d.default_destination(),
			PathBuf::from("/home/ada/Images/Scans")
		);
	}

	#[test]
	fn without_a_pictures_folder_it_falls_back_to_home_pictures() {
		let d = UserDirs {
			home: Some(PathBuf::from("/home/ada")),
			pictures: None,
		};
		assert_eq!(
			d.default_destination(),
			PathBuf::from("/home/ada/Pictures/Scans")
		);
	}

	#[test]
	fn without_a_home_folder_it_falls_back_to_a_relative_scans() {
		assert_eq!(
			UserDirs::default().default_destination(),
			PathBuf::from("Scans")
		);
	}

	#[test]
	fn the_system_lookup_runs() {
		let d = UserDirs::system().default_destination();
		assert!(d.ends_with("Scans"));
	}

	#[test]
	fn typed_paths_are_resolved() {
		let d = dirs();
		let table = [
			("~", Some("/home/ada")),
			("~/Scans-2026", Some("/home/ada/Scans-2026")),
			("/srv/scans/", Some("/srv/scans")),
			("/srv/./a/../scans", Some("/srv/scans")),
			("projects/taxes", Some("/home/ada/projects/taxes")),
			("  /srv/x  ", Some("/srv/x")),
			("", None),
			("   ", None),
		];
		for (typed, expected) in table {
			assert_eq!(
				d.resolve_typed(typed),
				expected.map(PathBuf::from),
				"{typed:?}"
			);
		}
	}

	#[test]
	fn paths_display_with_a_tilde() {
		let d = dirs();
		assert_eq!(
			d.display(Path::new("/home/ada/Pictures/Scans")),
			"~/Pictures/Scans"
		);
		assert_eq!(d.display(Path::new("/home/ada")), "~");
		assert_eq!(d.display(Path::new("/home/adam/x")), "/home/adam/x");
		assert_eq!(d.display(Path::new("/srv/x")), "/srv/x");
	}

	#[test]
	fn the_override_persists_until_reset() {
		let mut dest = Destination::new(&dirs());
		assert!(dest.is_default() && !dest.is_overridden());
		assert_eq!(dest.effective(), Path::new("/home/ada/Pictures/Scans"));

		dest.set(Some(PathBuf::from("/srv/project")));
		assert!(dest.is_overridden());
		assert_eq!(dest.effective(), Path::new("/srv/project"));
		assert_eq!(dest.saved_override(), Some(Path::new("/srv/project")));

		// A restart: the saved override is given back.
		let restored = Destination::with_override(&dirs(), Some(PathBuf::from("/srv/project")));
		assert_eq!(restored, dest);

		dest.reset();
		assert!(!dest.is_overridden());
		assert_eq!(dest.effective(), Path::new("/home/ada/Pictures/Scans"));
		assert_eq!(dest.saved_override(), None);
	}

	#[test]
	fn choosing_the_default_folder_is_no_override() {
		let mut dest = Destination::new(&dirs());
		dest.set(Some(PathBuf::from("/home/ada/Pictures/Scans")));
		assert!(!dest.is_overridden());
	}

	#[test]
	fn make_default_moves_the_default() {
		let mut dest = Destination::new(&dirs());
		dest.set(Some(PathBuf::from("/srv/project")));
		dest.make_default();
		assert!(!dest.is_overridden());
		assert_eq!(dest.effective(), Path::new("/srv/project"));
		assert_eq!(dest.default_folder(), Path::new("/srv/project"));
	}

	#[test]
	fn recent_folders_keep_eight_newest_first_without_duplicates() {
		let mut r = RecentFolders::default();
		for i in 0..10 {
			r.push(PathBuf::from(format!("/f/{i}")));
		}
		assert_eq!(r.folders().len(), 8);
		assert_eq!(r.folders()[0], PathBuf::from("/f/9"));
		r.push(PathBuf::from("/f/5"));
		assert_eq!(r.folders()[0], PathBuf::from("/f/5"));
		assert_eq!(
			r.folders()
				.iter()
				.filter(|p| **p == Path::new("/f/5"))
				.count(),
			1
		);
		let again = RecentFolders::from_saved(r.folders().to_vec());
		assert_eq!(again, r);
	}

	#[test]
	fn a_missing_folder_is_reported_and_can_be_made() {
		let fs = MemFs::new();
		let dir = Path::new("/home/ada/Pictures/Scans");
		assert_eq!(
			check_destination(&fs, dir, 10),
			Err(OutputError::DestinationMissing {
				path: dir.to_path_buf()
			})
		);
		create_destination(&fs, dir).unwrap();
		assert_eq!(check_destination(&fs, dir, 10), Ok(()));
		// Making it twice is fine.
		create_destination(&fs, dir).unwrap();
	}

	#[test]
	fn a_read_only_folder_is_not_writable() {
		let fs = MemFs::new();
		let dir = Path::new("/ro");
		fs.add_dir(dir);
		fs.set_read_only(dir);
		assert_eq!(
			check_destination(&fs, dir, 1),
			Err(OutputError::DestinationNotWritable {
				path: dir.to_path_buf()
			})
		);
	}

	#[test]
	fn a_file_where_a_folder_should_be_is_not_writable() {
		let fs = MemFs::new();
		fs.add_file("/a/file", b"x");
		assert!(matches!(
			check_destination(&fs, Path::new("/a/file"), 1),
			Err(OutputError::DestinationNotWritable { .. })
		));
		assert!(matches!(
			create_destination(&fs, Path::new("/a/file")),
			Err(OutputError::DestinationNotWritable { .. })
		));
	}

	#[test]
	fn a_full_disk_is_reported_against_the_estimate() {
		let fs = MemFs::new();
		let dir = Path::new("/d");
		fs.add_dir(dir);
		fs.set_free_space(Some(1_000));
		assert_eq!(check_destination(&fs, dir, 1_000), Ok(()));
		assert_eq!(
			check_destination(&fs, dir, 1_001),
			Err(OutputError::DiskFull {
				path: dir.to_path_buf()
			})
		);
	}

	#[test]
	fn the_check_leaves_nothing_behind() {
		let fs = MemFs::new();
		fs.add_dir("/d");
		check_destination(&fs, Path::new("/d"), 1).unwrap();
		assert_eq!(fs.temp_count(), 0);
		assert!(fs.files().is_empty());
	}
}

#[cfg(test)]
mod xdg_tests {
	use super::*;
	use std::collections::HashMap;

	fn sources(env: &[(&str, &str)], files: &[(&str, &str)]) -> UserDirs {
		let env: HashMap<String, String> = env
			.iter()
			.map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
			.collect();
		let files: HashMap<PathBuf, String> = files
			.iter()
			.map(|(k, v)| (PathBuf::from(k), (*v).to_owned()))
			.collect();
		UserDirs::from_sources(&|name| env.get(name).map(OsString::from), &|path| {
			files.get(path).cloned()
		})
	}

	const FILE: &str =
		"# comment\nXDG_DESKTOP_DIR=\"$HOME/Desktop\"\nXDG_PICTURES_DIR=\"$HOME/Images\"\n";
	const RC: &str = "/home/ada/.config/user-dirs.dirs";

	#[test]
	fn pictures_comes_from_user_dirs() {
		let d = sources(&[("HOME", "/home/ada")], &[(RC, FILE)]);
		assert_eq!(d.pictures, Some(PathBuf::from("/home/ada/Images")));
		assert_eq!(
			d.default_destination(),
			PathBuf::from("/home/ada/Images/Scans")
		);
	}

	#[test]
	fn xdg_config_home_moves_the_file() {
		let d = sources(
			&[("HOME", "/home/ada"), ("XDG_CONFIG_HOME", "/cfg")],
			&[
				("/cfg/user-dirs.dirs", "XDG_PICTURES_DIR=\"/data/pics\"\n"),
				(RC, FILE),
			],
		);
		assert_eq!(d.default_destination(), PathBuf::from("/data/pics/Scans"));
	}

	#[test]
	fn the_environment_wins_over_the_file() {
		let d = sources(
			&[("HOME", "/home/ada"), ("XDG_PICTURES_DIR", "/mnt/photos")],
			&[(RC, FILE)],
		);
		assert_eq!(d.default_destination(), PathBuf::from("/mnt/photos/Scans"));
	}

	#[test]
	fn no_file_means_home_pictures() {
		let d = sources(&[("HOME", "/home/ada")], &[]);
		assert_eq!(d.pictures, None);
		assert_eq!(
			d.default_destination(),
			PathBuf::from("/home/ada/Pictures/Scans")
		);
	}

	#[test]
	fn a_disabled_or_relative_entry_is_ignored() {
		for line in [
			"XDG_PICTURES_DIR=\"$HOME/\"\n",
			"XDG_PICTURES_DIR=\"$HOME\"\n",
			"XDG_PICTURES_DIR=\"Pictures\"\n",
			"XDG_PICTURES_DIR\n",
			"",
		] {
			let d = sources(&[("HOME", "/home/ada")], &[(RC, line)]);
			assert_eq!(
				d.default_destination(),
				PathBuf::from("/home/ada/Pictures/Scans"),
				"{line:?}"
			);
		}
	}

	#[test]
	fn the_value_may_be_unquoted_or_spaced() {
		assert_eq!(
			parse_user_dir("XDG_PICTURES_DIR = /srv/pics\n", "XDG_PICTURES_DIR", None),
			Some(PathBuf::from("/srv/pics"))
		);
		assert_eq!(
			parse_user_dir("XDG_PICTURES_DIR=\"$HOME/x\"\n", "XDG_PICTURES_DIR", None),
			None
		);
	}
}
