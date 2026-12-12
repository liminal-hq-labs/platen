// Choosing file names that never collide (PLT-12, ui.md "Collisions").
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::collections::HashSet;
use std::path::Path;

use crate::error::{OutputError, TemplateError};
use crate::fsys::FileSystem;
use crate::template::{MAX_NAME_BYTES, NameContext, Template, Token};

/// How far the counter or the `(2)` suffix is tried before giving up.
const MAX_TRIES: u32 = 100_000;

/// The naming settings of a job.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamePlan {
	/// The template (O7).
	pub template: Template,
	/// The counter's width, 2 to 6 (O9).
	pub digits: usize,
	/// The counter to try first (O9, "Next number").
	pub first_n: u32,
}

impl Default for NamePlan {
	fn default() -> Self {
		Self {
			template: Template::default(),
			digits: 3,
			first_n: 1,
		}
	}
}

/// One name chosen for a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChosenName {
	/// The file name with its extension.
	pub name: String,
	/// The counter the name used, when the template has `{n}`.
	pub n: Option<u32>,
}

/// Hands out names in order for the files of one scan, each free on disk and different from the ones already given.
///
/// - The counter is per file: three files with `scan_{date}_{n}` are `001`, `002`, `003`. A number that is taken is skipped, so
///   the next name is the next **free** one.
/// - A template with no `{n}` has a suffix ` (2)`, ` (3)` after the name when it is taken (a template with `{time}` is
///   protected too: two scans in one second still never overwrite).
/// - Several files and neither `{n}` nor `{i}` in the template: `_{i}` is appended.
#[derive(Debug)]
pub struct NameAllocator {
	plan: NamePlan,
	ctx: NameContext,
	total: u32,
	extension: String,
	cursor: u32,
	taken: HashSet<String>,
}

impl NameAllocator {
	/// An allocator for `total` files that will all have `extension` (without the dot).
	pub fn new(plan: NamePlan, ctx: NameContext, total: u32, extension: &str) -> Self {
		let cursor = plan.first_n;
		Self {
			plan,
			ctx,
			total,
			extension: extension.to_owned(),
			cursor,
			taken: HashSet::new(),
		}
	}

	/// The counter the next file will try first; "Next number" after a scan.
	pub fn next_counter(&self) -> u32 {
		self.cursor
	}

	/// Notes that a name turned out to be taken after all (another program won the race), so the next call skips it.
	pub fn reject(&mut self, name: &str) {
		self.taken.insert(name.to_owned());
	}

	/// The name for item `item` (1-based): the first free one at or after the counter, or with the next suffix.
	pub fn next_name(
		&mut self,
		fs: &dyn FileSystem,
		dir: &Path,
		item: u32,
	) -> Result<ChosenName, OutputError> {
		let t = &self.plan.template;
		let has_n = t.has(Token::N);
		let tail = if self.total > 1 && !has_n && !t.has(Token::I) {
			format!("_{item}")
		} else {
			String::new()
		};
		let free = |taken: &HashSet<String>, name: &str| {
			!taken.contains(name) && !fs.exists(&dir.join(name))
		};
		if has_n {
			for n in self.cursor..self.cursor.saturating_add(MAX_TRIES) {
				let name = self.finish(&format!(
					"{}{tail}",
					t.expand(&self.ctx, item, n, self.plan.digits)
				))?;
				if free(&self.taken, &name) {
					self.cursor = n.saturating_add(1);
					self.taken.insert(name.clone());
					return Ok(ChosenName { name, n: Some(n) });
				}
			}
		} else {
			let stem = format!("{}{tail}", t.expand(&self.ctx, item, 0, self.plan.digits));
			for k in 1..MAX_TRIES {
				let stem = if k == 1 {
					stem.clone()
				} else {
					format!("{stem} ({k})")
				};
				let name = self.finish(&stem)?;
				if free(&self.taken, &name) {
					self.taken.insert(name.clone());
					return Ok(ChosenName { name, n: None });
				}
			}
		}
		Err(OutputError::Io {
			path: dir.to_path_buf(),
			detail: "no free file name was found".to_owned(),
		})
	}

	fn finish(&self, stem: &str) -> Result<String, TemplateError> {
		let name = format!("{stem}.{}", self.extension);
		if name.len() > MAX_NAME_BYTES {
			return Err(TemplateError::TooLong {
				bytes: name.len(),
				limit: MAX_NAME_BYTES,
			});
		}
		Ok(name)
	}
}

/// The names the next `total` files of a scan would get, without writing anything: the Resulting name line (O8).
pub fn plan_names(
	fs: &dyn FileSystem,
	dir: &Path,
	plan: &NamePlan,
	ctx: &NameContext,
	total: u32,
	extension: &str,
) -> Result<Vec<ChosenName>, OutputError> {
	let mut alloc = NameAllocator::new(plan.clone(), ctx.clone(), total, extension);
	(1..=total.max(1))
		.map(|item| alloc.next_name(fs, dir, item))
		.collect()
}

/// The Resulting name line as parts, so the app can put its own words around them: the first name, the short tail of the last
/// one and the count. One file: no tail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamePreview {
	/// The first file's name.
	pub first: String,
	/// The part of the last name from where it differs from the first, backed up to the start of a number: `003.jpg`.
	pub last_tail: Option<String>,
	/// How many files.
	pub count: usize,
}

impl NamePreview {
	/// Builds the preview from the names a plan chose (at least one).
	pub fn from_names(names: &[ChosenName]) -> Option<NamePreview> {
		let first = names.first()?.name.clone();
		let last = &names.last()?.name;
		if names.len() == 1 {
			return Some(NamePreview {
				first,
				last_tail: None,
				count: 1,
			});
		}
		let common = first
			.char_indices()
			.zip(last.chars())
			.find(|((_, a), b)| a != b)
			.map_or(first.len().min(last.len()), |((i, _), _)| i);
		let mut start = common;
		let bytes = last.as_bytes();
		while start > 0 && bytes[start - 1].is_ascii_digit() {
			start -= 1;
		}
		Some(NamePreview {
			first,
			last_tail: Some(last[start..].to_owned()),
			count: names.len(),
		})
	}

	/// The line in English with no catalogue: `scan_2026-12-12_001.jpg … 003.jpg (3 files)`. The app builds its own from the
	/// parts.
	pub fn plain(&self) -> String {
		match &self.last_tail {
			None => self.first.clone(),
			Some(tail) => format!("{} … {tail} ({} files)", self.first, self.count),
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::clock::LocalDateTime;
	use crate::fsys::MemFs;
	use crate::template::Kind;

	fn ctx() -> NameContext {
		NameContext {
			now: LocalDateTime::new(2026, 12, 12, 14, 3, 27),
			scanner: "Brother MFC-L8610CDW".to_owned(),
			kind: Kind::Photo,
			dpi: 300,
		}
	}

	fn plan(template: &str) -> NamePlan {
		NamePlan {
			template: Template::parse(template).unwrap(),
			digits: 3,
			first_n: 1,
		}
	}

	fn names(fs: &MemFs, template: &str, total: u32, ext: &str) -> Vec<String> {
		plan_names(fs, Path::new("/s"), &plan(template), &ctx(), total, ext)
			.unwrap()
			.into_iter()
			.map(|c| c.name)
			.collect()
	}

	fn fs_with(files: &[&str]) -> MemFs {
		let fs = MemFs::new();
		fs.add_dir("/s");
		for f in files {
			fs.add_file(format!("/s/{f}"), b"x");
		}
		fs
	}

	#[test]
	fn an_empty_folder_starts_at_the_first_number() {
		let fs = fs_with(&[]);
		assert_eq!(
			names(&fs, "scan_{date}_{n}", 1, "jpg"),
			["scan_2026-12-12_001.jpg"]
		);
	}

	#[test]
	fn the_counter_advances_past_taken_names() {
		let fs = fs_with(&["scan_2026-12-12_001.jpg", "scan_2026-12-12_002.jpg"]);
		assert_eq!(
			names(&fs, "scan_{date}_{n}", 1, "jpg"),
			["scan_2026-12-12_003.jpg"]
		);
	}

	#[test]
	fn a_gap_is_reused_only_from_the_counter_up() {
		let fs = fs_with(&["scan_2026-12-12_001.jpg", "scan_2026-12-12_003.jpg"]);
		assert_eq!(
			names(&fs, "scan_{date}_{n}", 3, "jpg"),
			[
				"scan_2026-12-12_002.jpg",
				"scan_2026-12-12_004.jpg",
				"scan_2026-12-12_005.jpg"
			]
		);
	}

	#[test]
	fn another_extension_does_not_collide() {
		let fs = fs_with(&["scan_2026-12-12_001.png"]);
		assert_eq!(
			names(&fs, "scan_{date}_{n}", 1, "jpg"),
			["scan_2026-12-12_001.jpg"]
		);
	}

	#[test]
	fn several_files_each_get_the_next_number() {
		let fs = fs_with(&[]);
		assert_eq!(
			names(&fs, "scan_{date}_{n}", 3, "tif"),
			[
				"scan_2026-12-12_001.tif",
				"scan_2026-12-12_002.tif",
				"scan_2026-12-12_003.tif"
			]
		);
	}

	#[test]
	fn a_template_without_n_gets_a_suffix_after_a_space() {
		let fs = fs_with(&["holiday.jpg", "holiday (2).jpg"]);
		assert_eq!(names(&fs, "holiday", 1, "jpg"), ["holiday (3).jpg"]);
		let fs = fs_with(&[]);
		assert_eq!(names(&fs, "holiday", 1, "jpg"), ["holiday.jpg"]);
	}

	#[test]
	fn a_time_template_is_protected_too() {
		let fs = fs_with(&["14-03-27.png"]);
		assert_eq!(names(&fs, "{time}", 1, "png"), ["14-03-27 (2).png"]);
	}

	#[test]
	fn several_files_without_n_or_i_get_an_item_suffix() {
		let fs = fs_with(&[]);
		assert_eq!(
			names(&fs, "holiday", 3, "jpg"),
			["holiday_1.jpg", "holiday_2.jpg", "holiday_3.jpg"]
		);
		// The suffix and the collision suffix work together.
		let fs = fs_with(&["holiday_2.jpg"]);
		assert_eq!(
			names(&fs, "holiday", 2, "jpg"),
			["holiday_1.jpg", "holiday_2 (2).jpg"]
		);
	}

	#[test]
	fn an_item_token_stops_the_suffix() {
		let fs = fs_with(&[]);
		assert_eq!(
			names(&fs, "holiday-{i}", 2, "jpg"),
			["holiday-1.jpg", "holiday-2.jpg"]
		);
	}

	#[test]
	fn one_file_gets_no_item_suffix() {
		assert_eq!(names(&fs_with(&[]), "holiday", 1, "jpg"), ["holiday.jpg"]);
	}

	#[test]
	fn n_and_i_together() {
		assert_eq!(
			names(&fs_with(&[]), "{kind}{i}_{n}", 2, "png"),
			["photo1_001.png", "photo2_002.png"]
		);
	}

	#[test]
	fn the_first_number_and_digits_are_honoured() {
		let fs = fs_with(&[]);
		let p = NamePlan {
			template: Template::parse("p{n}").unwrap(),
			digits: 5,
			first_n: 42,
		};
		let got = plan_names(&fs, Path::new("/s"), &p, &ctx(), 2, "jpg").unwrap();
		assert_eq!(got[0].name, "p00042.jpg");
		assert_eq!(got[1].name, "p00043.jpg");
		assert_eq!(got[1].n, Some(43));
	}

	#[test]
	fn the_allocator_reports_the_next_counter() {
		let fs = fs_with(&["a_001.jpg"]);
		let mut a = NameAllocator::new(plan("a_{n}"), ctx(), 2, "jpg");
		assert_eq!(
			a.next_name(&fs, Path::new("/s"), 1).unwrap().name,
			"a_002.jpg"
		);
		assert_eq!(a.next_counter(), 3);
	}

	#[test]
	fn a_rejected_name_is_skipped() {
		let fs = fs_with(&[]);
		let mut a = NameAllocator::new(plan("a_{n}"), ctx(), 1, "jpg");
		let first = a.next_name(&fs, Path::new("/s"), 1).unwrap();
		assert_eq!(first.name, "a_001.jpg");
		let mut b = NameAllocator::new(plan("a_{n}"), ctx(), 1, "jpg");
		b.reject("a_001.jpg");
		assert_eq!(
			b.next_name(&fs, Path::new("/s"), 1).unwrap().name,
			"a_002.jpg"
		);
	}

	#[test]
	fn a_name_made_too_long_by_a_suffix_is_refused() {
		let fs = fs_with(&[]);
		let p = NamePlan {
			template: Template::parse(&format!("{}{{n}}", "a".repeat(185))).unwrap(),
			digits: 20,
			first_n: 1,
		};
		let err = plan_names(&fs, Path::new("/s"), &p, &ctx(), 1, "jpg").unwrap_err();
		assert!(matches!(
			err,
			OutputError::Template(TemplateError::TooLong { .. })
		));
	}

	#[test]
	fn the_resulting_name_line() {
		let fs = fs_with(&[]);
		let one = plan_names(
			&fs,
			Path::new("/s"),
			&plan("scan_{date}_{n}"),
			&ctx(),
			1,
			"jpg",
		)
		.unwrap();
		assert_eq!(
			NamePreview::from_names(&one).unwrap().plain(),
			"scan_2026-12-12_001.jpg"
		);
		let three = plan_names(
			&fs,
			Path::new("/s"),
			&plan("scan_{date}_{n}"),
			&ctx(),
			3,
			"jpg",
		)
		.unwrap();
		let preview = NamePreview::from_names(&three).unwrap();
		assert_eq!(
			preview.plain(),
			"scan_2026-12-12_001.jpg … 003.jpg (3 files)"
		);
		assert_eq!(preview.count, 3);
		assert!(NamePreview::from_names(&[]).is_none());
	}
}
