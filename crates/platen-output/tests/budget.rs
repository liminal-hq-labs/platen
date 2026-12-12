// The speed and memory budget test.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The speed and memory budget (work-packages.md, WP-PLT-11): a 600 dpi A4 colour page encodes as JPEG in under 1.5 s and
//! as balanced PNG in under 4 s, and the peak memory stays under three times the raster.
//!
//! Slow in a debug build, so ignored by default. Run in release, one at a time so each has its own peak:
//! `cargo test --release -p platen-output --test budget -- --ignored --exact budget_jpeg`

mod common;

use std::time::Instant;

use platen_core::{ColourSpace, PageParams, Raster};
use platen_output::{Metadata, OutputFormat, PdfImage, PngCompression, TiffCompression, encode};

/// A4 at 600 dpi.
const WIDTH: u32 = 4961;
const HEIGHT: u32 = 7016;

/// A photograph-like page: smooth gradients with sensor-like noise, which is what makes compression work.
fn a4_600dpi_colour() -> Raster {
	let params = PageParams {
		width: WIDTH,
		height: Some(HEIGHT),
		space: ColourSpace::Rgb,
		depth: 8,
		dpi: 600,
	};
	let mut data = Vec::with_capacity(params.bytes_per_row() * HEIGHT as usize);
	let mut seed = 0x2545_F491_4F6C_DD1Du64;
	for y in 0..HEIGHT {
		for x in 0..WIDTH {
			for c in 0..3u32 {
				seed ^= seed << 13;
				seed ^= seed >> 7;
				seed ^= seed << 17;
				let noise = (seed % 9) as u32;
				data.push(((x * 180 / WIDTH + y * 60 / HEIGHT + c * 15 + noise) % 256) as u8);
			}
		}
	}
	Raster::from_data(params, HEIGHT, data).unwrap()
}

/// The peak resident memory of this process in bytes (`VmHWM`).
fn peak_rss() -> u64 {
	let status = std::fs::read_to_string("/proc/self/status").unwrap();
	let kb: u64 = status
		.lines()
		.find_map(|l| l.strip_prefix("VmHWM:"))
		.and_then(|v| v.split_whitespace().next())
		.and_then(|v| v.parse().ok())
		.unwrap();
	kb * 1024
}

fn run(name: &str, format: OutputFormat, seconds: f64) {
	let raster = a4_600dpi_colour();
	let raster_bytes = raster.data().len() as u64;
	let started = Instant::now();
	let bytes = encode(&raster, &format, &Metadata::platen()).unwrap();
	let took = started.elapsed().as_secs_f64();
	let peak = peak_rss();
	println!(
		"{name}: {took:.2} s (budget {seconds} s), {} MB out, peak {:.2}x the raster ({} MB)",
		bytes.len() / 1_000_000,
		peak as f64 / raster_bytes as f64,
		raster_bytes / 1_000_000
	);
	assert!(took < seconds, "{name} took {took:.2} s");
	// The peak includes the raster itself, the process and the test's own buffers.
	assert!(peak < 3 * raster_bytes, "{name} peaked at {peak} bytes");
}

#[test]
#[ignore = "slow in debug; run in release"]
fn budget_jpeg() {
	run("jpeg q90", OutputFormat::JPEG, 1.5);
}

#[test]
#[ignore = "slow in debug; run in release"]
fn budget_png() {
	run("png balanced", OutputFormat::PNG, 4.0);
}

#[test]
#[ignore = "slow in debug; run in release"]
fn budget_png_smallest() {
	run(
		"png smallest (no budget)",
		OutputFormat::Png {
			compression: PngCompression::Smallest,
		},
		60.0,
	);
}

#[test]
#[ignore = "slow in debug; run in release"]
fn budget_tiff() {
	run("tiff lzw (no budget)", OutputFormat::TIFF, 30.0);
}

#[test]
#[ignore = "slow in debug; run in release"]
fn budget_tiff_deflate() {
	run(
		"tiff deflate (no budget)",
		OutputFormat::Tiff {
			compression: TiffCompression::Deflate,
		},
		60.0,
	);
}

#[test]
#[ignore = "slow in debug; run in release"]
fn budget_pdf_jpeg() {
	run("pdf jpeg", OutputFormat::PDF, 2.0);
}

#[test]
#[ignore = "slow in debug; run in release"]
fn budget_pdf_lossless() {
	run(
		"pdf lossless (no budget)",
		OutputFormat::Pdf {
			image: PdfImage::Lossless,
			quality: 90,
		},
		30.0,
	);
}
