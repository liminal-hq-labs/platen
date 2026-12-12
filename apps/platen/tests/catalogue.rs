// The message catalogue: every key is used, every key used exists, and the pseudo-locales are in step.
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The constants in [`platen_app::i18n::keys`] are generated from `messages/en-CA/*.toml`, so a key used in code that is not in
//! the catalogue does not compile; these tests cover the other direction (a string nobody uses), the placeholders, and
//! `en-XA` and `ar-XB`.

mod common;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use common::locale_turn;
use platen_app::i18n::{self, keys};

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
	for entry in fs::read_dir(dir).unwrap() {
		let path = entry.unwrap().path();
		if path.is_dir() {
			sources(&path, out);
		} else if path.extension().is_some_and(|ext| ext == "rs") {
			out.push(path);
		}
	}
}

fn used_constants() -> BTreeSet<String> {
	let mut files = Vec::new();
	sources(
		&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
		&mut files,
	);
	let mut used = BTreeSet::new();
	for file in files {
		let text = fs::read_to_string(file).unwrap();
		let mut rest = text.as_str();
		while let Some(at) = rest.find("keys::") {
			let tail = &rest[at + 6..];
			let name: String = tail
				.chars()
				.take_while(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == '_')
				.collect();
			if !name.is_empty() {
				used.insert(name);
			}
			rest = tail;
		}
	}
	used
}

#[test]
fn every_string_in_the_catalogue_is_used() {
	let used = used_constants();
	let unused: Vec<&str> = i18n::ALL
		.iter()
		.filter(|(name, _)| !used.contains(*name))
		.map(|(_, key)| *key)
		.collect();
	assert!(unused.is_empty(), "unused strings: {unused:?}");
}

#[test]
fn every_constant_used_in_code_is_in_the_catalogue() {
	let known: BTreeSet<&str> = i18n::ALL.iter().map(|(name, _)| *name).collect();
	let missing: Vec<String> = used_constants()
		.into_iter()
		.filter(|name| !known.contains(name.as_str()) && name != "KEY")
		.collect();
	assert!(
		missing.is_empty(),
		"keys used but not in the catalogue: {missing:?}"
	);
}

#[test]
fn every_key_follows_the_scheme_and_has_a_file_of_its_area() {
	let area_files: BTreeSet<String> =
		fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("messages/en-CA"))
			.unwrap()
			.map(|entry| {
				entry
					.unwrap()
					.path()
					.file_stem()
					.unwrap()
					.to_string_lossy()
					.to_string()
			})
			.collect();
	for (_, key) in i18n::ALL {
		let mut parts = key.split('.');
		assert_eq!(
			parts.next(),
			Some("platen"),
			"{key} must start with platen."
		);
		let area = parts.next().unwrap_or_default();
		assert!(
			!area.is_empty() && parts.next().is_some(),
			"{key} needs an area and an item"
		);
		assert_eq!(*key, key.to_lowercase(), "{key} must be lower case");
		assert!(
			area_files.contains(area) || matches!(area, "device"),
			"{key}: no messages/en-CA/{area}.toml"
		);
	}
}

#[test]
fn the_pseudo_locales_generate_every_string() {
	let _turn = locale_turn();
	assert_eq!(i18n::available_locales(), ["en-CA", "en-XA", "ar-XB"]);
	for tag in ["en-XA", "ar-XB"] {
		assert!(i18n::set_locale(tag));
		for (_, key) in i18n::ALL {
			let text = i18n::t(i18n::Key::new(key)).resolve();
			assert_ne!(text, *key, "{key} has no text in {tag}");
			if tag == "en-XA" {
				assert!(
					text.starts_with('[') && text.ends_with(']'),
					"{key}: {text}"
				);
			}
		}
	}
	i18n::set_locale("en-CA");
}

#[test]
fn tokens_are_filled() {
	let _turn = locale_turn();
	i18n::set_locale("en-CA");
	let text = i18n::t(keys::PLATEN_SCAN_RESOLUTION_HINT)
		.arg("width", 2550)
		.arg("height", 3507)
		.resolve();
	assert_eq!(text, "Whole glass: 2550 × 3507 px");
}
