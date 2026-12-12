// File writing tests.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Writing files: never overwrite, atomic, and the errors the UI names.

mod common;

use std::io::Write;
use std::path::{Path, PathBuf};

use common::{raster, test_meta};
use platen_core::ColourSpace;
use platen_output::{
	FileSystem, LocalDateTime, MemFs, NameAllocator, NameContext, NamePlan, OutputError,
	OutputFormat, RealFs, SaveTarget, Template, save_bytes, save_raster,
};

fn ctx() -> NameContext {
	NameContext {
		now: LocalDateTime::new(2026, 12, 12, 14, 3, 27),
		scanner: "Mock Flatbed".to_owned(),
		kind: platen_output::Kind::Photo,
		dpi: 300,
	}
}

fn allocator(template: &str, total: u32, ext: &str) -> NameAllocator {
	NameAllocator::new(
		NamePlan {
			template: Template::parse(template).unwrap(),
			digits: 3,
			first_n: 1,
		},
		ctx(),
		total,
		ext,
	)
}

fn target<'a>(fs: &'a dyn FileSystem, dir: &'a Path) -> SaveTarget<'a> {
	SaveTarget {
		fs,
		dir,
		create_missing: false,
	}
}

#[test]
fn a_scan_is_written_under_the_planned_name() {
	let fs = MemFs::new();
	fs.add_dir("/s");
	let r = raster(ColourSpace::Rgb, 8, 20, 10, 300);
	let mut names = allocator("scan_{date}_{n}", 1, "jpg");
	let saved = save_raster(
		&target(&fs, Path::new("/s")),
		&mut names,
		1,
		&r,
		&OutputFormat::JPEG,
		&test_meta(),
	)
	.unwrap();
	assert_eq!(saved.path, PathBuf::from("/s/scan_2026-12-12_001.jpg"));
	assert_eq!(saved.n, Some(1));
	assert_eq!(fs.read(&saved.path).unwrap().len() as u64, saved.bytes);
	assert_eq!(fs.temp_count(), 0, "no temporary file is left");
	assert_eq!(fs.files(), vec![saved.path]);
}

#[test]
fn three_items_are_three_files_and_nothing_is_overwritten_across_scans() {
	let fs = MemFs::new();
	fs.add_dir("/s");
	fs.add_file("/s/scan_2026-12-12_002.png", b"precious");
	let r = raster(ColourSpace::Grey, 8, 8, 8, 300);
	let mut written = Vec::new();
	for _ in 0..2 {
		let mut names = allocator("scan_{date}_{n}", 3, "png");
		for item in 1..=3 {
			let saved = save_raster(
				&target(&fs, Path::new("/s")),
				&mut names,
				item,
				&r,
				&OutputFormat::PNG,
				&test_meta(),
			)
			.unwrap();
			written.push(saved.name);
		}
	}
	assert_eq!(
		written,
		[
			"scan_2026-12-12_001.png",
			"scan_2026-12-12_003.png",
			"scan_2026-12-12_004.png",
			// The second scan starts again at 1: 001 is now ours, 002 is the old file, so the rest come after.
			"scan_2026-12-12_005.png",
			"scan_2026-12-12_006.png",
			"scan_2026-12-12_007.png",
		]
	);
	assert_eq!(
		fs.read("/s/scan_2026-12-12_002.png").unwrap(),
		b"precious",
		"the file that was there is untouched"
	);
	assert_eq!(fs.files().len(), 7);
}

#[test]
fn a_name_taken_in_the_meantime_is_not_overwritten() {
	let fs = MemFs::new();
	fs.add_dir("/s");
	// Another program makes the very name Platen chose, between the choosing and the keeping.
	fs.race_on_next_persist("/s/scan_2026-12-12_001.jpg");
	let mut names = allocator("scan_{date}_{n}", 1, "jpg");
	let saved = save_bytes(&target(&fs, Path::new("/s")), &mut names, 1, b"mine").unwrap();
	assert_eq!(saved.name, "scan_2026-12-12_002.jpg");
	assert_eq!(
		fs.read("/s/scan_2026-12-12_001.jpg").unwrap(),
		b"someone else's file"
	);
	assert_eq!(fs.read("/s/scan_2026-12-12_002.jpg").unwrap(), b"mine");
	assert_eq!(fs.temp_count(), 0);
}

#[test]
fn an_interrupted_write_leaves_nothing_under_the_final_name() {
	let fs = MemFs::new();
	fs.add_dir("/s");
	fs.fail_writes_after(10);
	let r = raster(ColourSpace::Rgb, 8, 30, 30, 300);
	let mut names = allocator("scan_{n}", 1, "tif");
	let err = save_raster(
		&target(&fs, Path::new("/s")),
		&mut names,
		1,
		&r,
		&OutputFormat::TIFF,
		&test_meta(),
	)
	.unwrap_err();
	assert_eq!(
		err,
		OutputError::DiskFull {
			path: PathBuf::from("/s")
		}
	);
	assert!(fs.files().is_empty(), "no file under any name");
	assert_eq!(fs.temp_count(), 0, "the temporary file is gone");
}

#[test]
fn the_real_disk_never_shows_a_half_written_file_under_the_final_name() {
	let dir = tempfile::tempdir().unwrap();
	let fs = RealFs;
	// Start a write and stop half way, as a crash or a cancel would.
	{
		let mut temp = fs.create_temp(dir.path()).unwrap();
		temp.write_all(&[0u8; 1000]).unwrap();
		assert!(!dir.path().join("scan_001.jpg").exists());
		// The half-written file has a hidden temporary name, not the final one.
		let names: Vec<_> = std::fs::read_dir(dir.path())
			.unwrap()
			.map(|e| e.unwrap().file_name().into_string().unwrap())
			.collect();
		assert_eq!(names.len(), 1);
		assert!(names[0].starts_with(".platen-") && names[0].ends_with(".part"));
	}
	// Dropped without persisting: it is removed.
	assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn the_real_disk_keeps_a_whole_file_and_never_replaces() {
	let dir = tempfile::tempdir().unwrap();
	let fs = RealFs;
	let mut names = allocator("p_{n}", 1, "bin");
	let t = target(&fs, dir.path());
	let first = save_bytes(&t, &mut names, 1, b"first").unwrap();
	assert_eq!(std::fs::read(&first.path).unwrap(), b"first");
	// Another scan with the counter back at 1: the first name exists, so the next free one is used.
	let mut names = allocator("p_{n}", 1, "bin");
	let second = save_bytes(&t, &mut names, 1, b"second").unwrap();
	assert_ne!(first.path, second.path);
	assert_eq!(std::fs::read(&first.path).unwrap(), b"first");
	assert_eq!(std::fs::read(&second.path).unwrap(), b"second");
	// persist_new itself refuses to replace.
	let mut temp = fs.create_temp(dir.path()).unwrap();
	temp.write_all(b"third").unwrap();
	let err = temp.persist_new(&first.path).unwrap_err();
	assert_eq!(err.kind(), std::io::ErrorKind::AlreadyExists);
	assert_eq!(std::fs::read(&first.path).unwrap(), b"first");
	// No temporary files left.
	let hidden = std::fs::read_dir(dir.path())
		.unwrap()
		.filter(|e| {
			e.as_ref()
				.unwrap()
				.file_name()
				.to_string_lossy()
				.starts_with(".platen-")
		})
		.count();
	assert_eq!(hidden, 0);
}

#[test]
fn the_real_disk_reports_a_missing_folder_and_creates_it_on_request() {
	let dir = tempfile::tempdir().unwrap();
	let missing = dir.path().join("a/b/Scans");
	let fs = RealFs;
	let mut names = allocator("x", 1, "bin");
	let err = save_bytes(&target(&fs, &missing), &mut names, 1, b"x").unwrap_err();
	assert_eq!(
		err,
		OutputError::DestinationMissing {
			path: missing.clone()
		}
	);
	let t = SaveTarget {
		fs: &fs,
		dir: &missing,
		create_missing: true,
	};
	let saved = save_bytes(&t, &mut names, 1, b"x").unwrap();
	assert_eq!(saved.path, missing.join("x.bin"));
}

#[test]
fn the_real_disk_reports_a_read_only_folder() {
	use std::os::unix::fs::PermissionsExt;
	let dir = tempfile::tempdir().unwrap();
	let ro = dir.path().join("ro");
	std::fs::create_dir(&ro).unwrap();
	std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o555)).unwrap();
	let fs = RealFs;
	let mut names = allocator("x", 1, "bin");
	let result = save_bytes(&target(&fs, &ro), &mut names, 1, b"x");
	let check = platen_output::check_destination(&fs, &ro, 1);
	std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o755)).unwrap();
	// Root ignores permission bits; the test means nothing there.
	if std::fs::write(ro.join("probe"), b"").is_ok() && is_root() {
		return;
	}
	assert_eq!(
		result.unwrap_err(),
		OutputError::DestinationNotWritable { path: ro.clone() }
	);
	assert_eq!(check, Err(OutputError::DestinationNotWritable { path: ro }));
}

fn is_root() -> bool {
	std::fs::read_to_string("/proc/self/status")
		.map(|s| {
			s.lines()
				.any(|l| l.starts_with("Uid:") && l.split_whitespace().nth(1) == Some("0"))
		})
		.unwrap_or(false)
}

#[test]
fn the_real_disk_says_how_much_room_there_is() {
	let dir = tempfile::tempdir().unwrap();
	let free = RealFs.free_space(dir.path()).unwrap();
	assert!(free > 0);
	assert_eq!(
		platen_output::check_destination(&RealFs, dir.path(), free.saturating_add(1)),
		Err(OutputError::DiskFull {
			path: dir.path().to_path_buf()
		})
	);
	assert_eq!(
		platen_output::check_destination(&RealFs, dir.path(), 1),
		Ok(())
	);
}

#[test]
fn a_missing_folder_is_not_made_unless_asked_and_nothing_is_encoded_into_it() {
	let fs = MemFs::new();
	let mut names = allocator("x", 1, "jpg");
	let r = raster(ColourSpace::Grey, 8, 8, 8, 300);
	let err = save_raster(
		&target(&fs, Path::new("/nope")),
		&mut names,
		1,
		&r,
		&OutputFormat::JPEG,
		&test_meta(),
	)
	.unwrap_err();
	assert_eq!(
		err,
		OutputError::DestinationMissing {
			path: PathBuf::from("/nope")
		}
	);
	assert!(!fs.exists(Path::new("/nope")));
}

#[test]
fn an_encoder_failure_leaves_the_folder_alone() {
	let fs = MemFs::new();
	let mut names = allocator("x", 1, "jpg");
	let r = raster(ColourSpace::Rgb, 16, 8, 8, 300);
	let t = SaveTarget {
		fs: &fs,
		dir: Path::new("/new"),
		create_missing: true,
	};
	let err = save_raster(&t, &mut names, 1, &r, &OutputFormat::JPEG, &test_meta()).unwrap_err();
	assert!(matches!(err, OutputError::Encode { .. }));
	assert!(
		!fs.exists(Path::new("/new")),
		"the folder was not made for a file that cannot be written"
	);
}

#[test]
fn not_enough_room_is_reported_before_writing() {
	let fs = MemFs::new();
	fs.add_dir("/s");
	fs.set_free_space(Some(10));
	let mut names = allocator("x", 1, "bin");
	let err = save_bytes(&target(&fs, Path::new("/s")), &mut names, 1, &[0; 100]).unwrap_err();
	assert_eq!(
		err,
		OutputError::DiskFull {
			path: PathBuf::from("/s")
		}
	);
	assert!(fs.files().is_empty());
}

#[test]
fn a_read_only_folder_is_reported_when_saving() {
	let fs = MemFs::new();
	fs.add_dir("/s");
	fs.set_read_only("/s");
	let mut names = allocator("x", 1, "bin");
	let err = save_bytes(&target(&fs, Path::new("/s")), &mut names, 1, b"x").unwrap_err();
	assert_eq!(
		err,
		OutputError::DestinationNotWritable {
			path: PathBuf::from("/s")
		}
	);
}
