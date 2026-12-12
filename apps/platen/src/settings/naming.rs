// Naming and folders: the stub the Output section uses until WP-PLT-11 does the real thing.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The live "resulting name" line (O8), today's date and the default destination (PLT-12, PLT-13). The tokens are `{date}`
//! and `{n}`; WP-PLT-11 replaces this with the real counter, collision check and more tokens.

use std::time::{SystemTime, UNIX_EPOCH};

/// The template a new scanner starts with (PLT-12).
pub const DEFAULT_TEMPLATE: &str = "scan_{date}_{n}";

/// The next file's name for `template`: the counter padded to `digits`, then the extension.
pub fn next_name(
	template: &str,
	date: &str,
	counter: u32,
	digits: usize,
	extension: &str,
) -> String {
	let n = format!("{counter:0digits$}");
	let stem = template.replace("{date}", date).replace("{n}", &n);
	format!("{stem}.{extension}")
}

/// The last part of a folder: "Scans" for `~/Pictures/Scans`.
pub fn folder_name(folder: &str) -> &str {
	let trimmed = folder.trim_end_matches('/');
	trimmed.rsplit('/').next().unwrap_or(trimmed)
}

/// Today's date as `YYYY-MM-DD` in UTC, from the system clock; `PLATEN_DATE` overrides it so evidence and goldens repeat
/// (PLT-24).
pub fn today() -> String {
	if let Some(date) = std::env::var_os("PLATEN_DATE").and_then(|value| value.into_string().ok())
		&& !date.trim().is_empty()
	{
		return date;
	}
	let days = SystemTime::now()
		.duration_since(UNIX_EPOCH)
		.map_or(0, |elapsed| (elapsed.as_secs() / 86_400) as i64);
	let (year, month, day) = civil_from_days(days);
	format!("{year:04}-{month:02}-{day:02}")
}

/// The proleptic Gregorian date of a day count from 1970-01-01 (Howard Hinnant's algorithm).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
	let z = days + 719_468;
	let era = z.div_euclid(146_097);
	let day_of_era = z.rem_euclid(146_097);
	let year_of_era =
		(day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
	let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
	let shifted_month = (5 * day_of_year + 2) / 153;
	let day = (day_of_year - (153 * shifted_month + 2) / 5 + 1) as u32;
	let month = if shifted_month < 10 {
		shifted_month + 3
	} else {
		shifted_month - 9
	} as u32;
	let year = year_of_era + era * 400 + i64::from(month <= 2);
	(year, month, day)
}

/// The default destination (PLT-13): the XDG Pictures folder plus `Scans`, written with `~` for the home folder.
pub fn default_folder() -> String {
	let home = std::env::var("HOME").unwrap_or_default();
	let pictures = std::env::var("XDG_PICTURES_DIR")
		.ok()
		.or_else(|| user_dirs_pictures(&home))
		.unwrap_or_else(|| format!("{home}/Pictures"));
	let full = format!("{}/Scans", pictures.trim_end_matches('/'));
	tilde(&full, &home)
}

/// `~/.config/user-dirs.dirs` names the Pictures folder as `XDG_PICTURES_DIR="$HOME/Pictures"`.
fn user_dirs_pictures(home: &str) -> Option<String> {
	let config = std::env::var("XDG_CONFIG_HOME").unwrap_or_else(|_| format!("{home}/.config"));
	let text = std::fs::read_to_string(format!("{config}/user-dirs.dirs")).ok()?;
	text.lines().find_map(|line| {
		let value = line.trim().strip_prefix("XDG_PICTURES_DIR=")?;
		Some(
			value
				.trim_matches('"')
				.replace("$HOME", home)
				.replace("${HOME}", home),
		)
	})
}

/// `path` with the home folder written as `~`.
pub fn tilde(path: &str, home: &str) -> String {
	match path.strip_prefix(home) {
		Some(rest) if !home.is_empty() && (rest.is_empty() || rest.starts_with('/')) => {
			format!("~{rest}")
		}
		_ => path.to_string(),
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_next_name_matches_the_wireframe() {
		assert_eq!(
			next_name(DEFAULT_TEMPLATE, "2026-12-12", 1, 3, "jpg"),
			"scan_2026-12-12_001.jpg"
		);
		assert_eq!(next_name("a{n}", "d", 7, 2, "pdf"), "a07.pdf");
	}

	#[test]
	fn civil_dates_from_day_counts() {
		assert_eq!(civil_from_days(0), (1970, 1, 1));
		assert_eq!(civil_from_days(20_799), (2026, 12, 12));
		assert_eq!(civil_from_days(19_782), (2024, 2, 29));
	}

	#[test]
	fn folders_shorten_and_name() {
		assert_eq!(
			tilde("/home/a/Pictures/Scans", "/home/a"),
			"~/Pictures/Scans"
		);
		assert_eq!(tilde("/home/ab/x", "/home/a"), "/home/ab/x");
		assert_eq!(folder_name("~/Pictures/Scans"), "Scans");
		assert_eq!(folder_name("~/Pictures/Scans/"), "Scans");
	}
}
