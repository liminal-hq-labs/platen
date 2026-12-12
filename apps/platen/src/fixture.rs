// The hard-coded fixture the static shell reads until the backend arrives.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! What the view shows in place of a scanner's capabilities and the person's settings. WP-PLT-5 replaces this with values
//! read from the backend; nothing else in the app names a scanner, a resolution or a folder.

/// What a scanner and a few settings are in the static shell.
#[derive(Debug, Clone, PartialEq)]
pub struct Fixture {
	/// The scanner's own name, shown as data.
	pub scanner: &'static str,
	/// The whole glass in millimetres, width then height.
	pub glass_mm: (f64, f64),
	/// The resolutions the device offers, in dpi.
	pub resolutions: &'static [u32],
	/// The folder files go to, as shown.
	pub folder: &'static str,
	/// The default folder, as shown.
	pub default_folder: &'static str,
	/// The folders used lately, as shown.
	pub recent_folders: &'static [&'static str],
	/// The file name template.
	pub template: &'static str,
	/// The date the next name carries.
	pub date: &'static str,
	/// The next counter value and how many digits it takes.
	pub counter: (u32, usize),
}

/// The Brother flatbed-and-feeder of the wireframes.
pub const BROTHER: Fixture = Fixture {
	scanner: "Brother MFC-L8610CDW",
	glass_mm: (215.9, 296.9),
	resolutions: &[75, 150, 200, 300, 600, 1200],
	folder: "~/Pictures/Scans",
	default_folder: "~/Pictures/Scans",
	recent_folders: &["~/Pictures/Scans", "~/Documents/Receipts"],
	template: "scan_{date}_{n}",
	date: "2026-12-12",
	counter: (1, 3),
};

impl Fixture {
	/// The whole glass in pixels at `dpi`.
	pub fn glass_px(&self, dpi: u32) -> (u32, u32) {
		let px = |mm: f64| (mm * f64::from(dpi) / 25.4).round() as u32;
		(px(self.glass_mm.0), px(self.glass_mm.1))
	}

	/// The last part of the folder: "Scans" for `~/Pictures/Scans`.
	pub fn folder_name(folder: &str) -> &str {
		folder.rsplit('/').next().unwrap_or(folder)
	}

	/// The next file's name for `template` and `extension`, with the counter padded to its digits.
	pub fn next_name(&self, template: &str, extension: &str, digits: usize) -> String {
		let n = format!("{:0digits$}", self.counter.0);
		let stem = template.replace("{date}", self.date).replace("{n}", &n);
		format!("{stem}.{extension}")
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_whole_glass_in_pixels_matches_the_wireframe() {
		assert_eq!(BROTHER.glass_px(300), (2550, 3507));
	}

	#[test]
	fn the_next_name_matches_the_wireframe() {
		assert_eq!(
			BROTHER.next_name(BROTHER.template, "jpg", 3),
			"scan_2026-12-12_001.jpg"
		);
	}
}
