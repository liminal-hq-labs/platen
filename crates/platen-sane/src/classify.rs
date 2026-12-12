// The classification table for `mode` and `source` strings.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! `mode` and `source` values are free strings that differ by backend (`docs/scanner-capabilities.md`).
//! One table here classifies them by case-insensitive match. The device's own string is always kept
//! as the value to send back; a string the table does not know stays offered, classified `Other`.

use platen_core::{ColourMode, SourceKind};

fn has(haystack: &str, needles: &[&str]) -> bool {
	needles.iter().any(|n| haystack.contains(n))
}

/// Classifies a `mode` string.
///
/// `Halftone` is a dithered one-bit mode, not line art, and stays `Other`. A string that names both
/// a colour and a line-art or binary mode (`Color Lineart`) is `Other` too: it is neither.
pub fn classify_mode(value: &str) -> ColourMode {
	let v = value.to_ascii_lowercase();
	let lineart = has(
		&v,
		&[
			"lineart",
			"line art",
			"line-art",
			"binary",
			"black & white",
			"black and white",
			"b&w",
		],
	) || v == "bw"
		|| v == "mono"
		|| v == "monochrome"
		|| v == "1 bit"
		|| v == "1bit";
	let grey = has(&v, &["gray", "grey"]);
	let colour = has(&v, &["colo", "rgb", "true color"]);
	match (lineart, grey, colour) {
		(true, false, false) => ColourMode::Lineart,
		(false, true, false) => ColourMode::Grey,
		(false, false, true) => ColourMode::Colour,
		_ => ColourMode::Other(value.to_owned()),
	}
}

/// Classifies a `source` string.
///
/// Duplex needs both a feeder word and a duplex word. `ADF Back` alone is a feeder source the table
/// does not model, so it is `Other`. A film or slide unit is `Transparency`.
pub fn classify_source(value: &str) -> SourceKind {
	let v = value.to_ascii_lowercase();
	let feeder = has(&v, &["adf", "feeder", "document feeder"]);
	let duplex = has(&v, &["duplex", "both sides", "double"]);
	let transparency = has(
		&v,
		&["transparen", "tpu", "film", "slide", "negative", "positive"],
	);
	if feeder && duplex {
		SourceKind::FeederDuplex
	} else if feeder && has(&v, &["back", "rear", "reverse"]) && !has(&v, &["front"]) {
		SourceKind::Other
	} else if feeder {
		SourceKind::Feeder
	} else if transparency {
		SourceKind::Transparency
	} else if has(&v, &["flatbed", "flat bed", "platen", "glass"]) || v == "normal" {
		SourceKind::Flatbed
	} else {
		SourceKind::Other
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn modes_across_backends() {
		for (s, want) in [
			("Color", ColourMode::Colour),
			("Colour", ColourMode::Colour),
			("24bit Color", ColourMode::Colour),
			("24 bit Color[Fast]", ColourMode::Colour),
			("RGB", ColourMode::Colour),
			("Gray", ColourMode::Grey),
			("Grey", ColourMode::Grey),
			("Grayscale", ColourMode::Grey),
			("8-bit Gray", ColourMode::Grey),
			("Lineart", ColourMode::Lineart),
			("Line Art", ColourMode::Lineart),
			("Binary", ColourMode::Lineart),
			("Black & White", ColourMode::Lineart),
			("Black and White", ColourMode::Lineart),
		] {
			assert_eq!(classify_mode(s), want, "{s}");
		}
	}

	#[test]
	fn modes_the_table_does_not_know_keep_their_own_text() {
		assert_eq!(
			classify_mode("Halftone"),
			ColourMode::Other("Halftone".into())
		);
		assert_eq!(
			classify_mode("Color Lineart"),
			ColourMode::Other("Color Lineart".into())
		);
		assert_eq!(classify_mode(""), ColourMode::Other(String::new()));
	}

	#[test]
	fn sources_across_backends() {
		for (s, want) in [
			("Flatbed", SourceKind::Flatbed),
			("FlatBed", SourceKind::Flatbed),
			("Platen", SourceKind::Flatbed),
			("ADF", SourceKind::Feeder),
			("Automatic Document Feeder", SourceKind::Feeder),
			("ADF Front", SourceKind::Feeder),
			("ADF Duplex", SourceKind::FeederDuplex),
			(
				"Automatic Document Feeder(left aligned,Duplex)",
				SourceKind::FeederDuplex,
			),
			("ADF Back", SourceKind::Other),
			("Transparency Unit", SourceKind::Transparency),
			("TPU8x10", SourceKind::Transparency),
			("Positive Film", SourceKind::Transparency),
			("Negative Film", SourceKind::Transparency),
			("Card", SourceKind::Other),
		] {
			assert_eq!(classify_source(s), want, "{s}");
		}
	}
}
