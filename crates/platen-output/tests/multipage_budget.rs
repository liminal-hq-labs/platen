// The memory budget of the multi-page writers.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The budget (work-packages.md, WP-PLT-18): a 50-page 300 dpi colour PDF peaks under 400 MB; PLT-131 adds that a 200-page
//! job costs the same as one page plus the index. Slow in a debug build, so ignored by default. Run in release, one test at a
//! time so each has its own peak (`VmHWM` is per process):
//! `cargo test --release -p platen-output --test multipage_budget -- --ignored --exact budget_pdf_50_pages_300_dpi`

mod common;

use std::path::Path;
use std::time::Instant;

use platen_core::{ColourSpace, PageParams, Raster};
use platen_output::{
	FileSpill, Format, Kind, LocalDateTime, Metadata, MultiPageWriter, NameContext, NamePlan,
	OutputFormat, PagesMode, RealFs, SaveTarget, TiffCompression, job_names,
};

/// A photograph-like page: smooth gradients with sensor-like noise.
fn page(width: u32, height: u32, dpi: u32) -> Raster {
	let params = PageParams {
		width,
		height: Some(height),
		space: ColourSpace::Rgb,
		depth: 8,
		dpi,
	};
	let mut data = Vec::with_capacity(params.bytes_per_row() * height as usize);
	let mut seed = 0x2545_F491_4F6C_DD1Du64;
	for y in 0..height {
		for x in 0..width {
			for c in 0..3u32 {
				seed ^= seed << 13;
				seed ^= seed >> 7;
				seed ^= seed << 17;
				let noise = (seed % 9) as u32;
				data.push(((x * 180 / width + y * 60 / height + c * 15 + noise) % 256) as u8);
			}
		}
	}
	Raster::from_data(params, height, data).unwrap()
}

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

fn run(name: &str, format: OutputFormat, pages: u32, (w, h, dpi): (u32, u32, u32), limit_mb: u64) {
	// Spill and output go to the target folder on disk, never /tmp (a RAM disk).
	let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
	let raster = page(w, h, dpi);
	let raster_mb = raster.data().len() as u64 / 1_000_000;
	let before = peak_rss();
	let started = Instant::now();
	let spill = FileSpill::in_dir(dir.path()).unwrap();
	let mut writer = MultiPageWriter::new(format, Metadata::platen(), Box::new(spill)).unwrap();
	for _ in 0..pages {
		writer.add_page(&raster).unwrap();
	}
	let spilled_mb = writer.spilled_bytes() / 1_000_000;
	let ctx = NameContext {
		now: LocalDateTime::new(2026, 12, 12, 14, 3, 27),
		scanner: "Mock".to_owned(),
		kind: Kind::Document,
		dpi,
	};
	let target = SaveTarget {
		fs: &RealFs,
		dir: dir.path(),
		create_missing: false,
	};
	let ext = format.format();
	let mut names = job_names(PagesMode::AllInOne, NamePlan::default(), ctx, ext);
	let saved = writer.finish_all(&target, &mut names, 1).unwrap();
	let took = started.elapsed().as_secs_f64();
	let peak_mb = peak_rss() / 1_000_000;
	println!(
		"{name}: {pages} pages of {raster_mb} MB raw ({} MB if held), spilled {spilled_mb} MB, file {} MB, {took:.1} s, \
		 peak {peak_mb} MB (one raster {raster_mb} MB; before the job {} MB), limit {limit_mb} MB",
		u64::from(pages) * raster_mb,
		saved.bytes / 1_000_000,
		before / 1_000_000
	);
	assert!(peak_mb < limit_mb, "{name} peaked at {peak_mb} MB");
	assert!(Path::new(&saved.path).exists());
}

#[test]
#[ignore = "slow in debug; run in release"]
fn budget_pdf_50_pages_300_dpi() {
	// A4 at 300 dpi colour, 26 MB a page, 1.3 GB if held. The package limit is 400 MB.
	run(
		"pdf 50 x A4/300 colour",
		OutputFormat::PDF,
		50,
		(2480, 3508, 300),
		400,
	);
}

#[test]
#[ignore = "slow in debug; run in release"]
fn budget_pdf_200_pages() {
	run(
		"pdf 200 x A4/150 colour",
		OutputFormat::PDF,
		200,
		(1240, 1754, 150),
		100,
	);
}

#[test]
#[ignore = "slow in debug; run in release"]
fn budget_tiff_200_pages() {
	run(
		"tiff lzw 200 x A4/150 colour",
		OutputFormat::Tiff {
			compression: TiffCompression::Lzw,
		},
		200,
		(1240, 1754, 150),
		100,
	);
}

#[test]
fn the_formats_are_what_the_budget_names() {
	assert_eq!(OutputFormat::PDF.format(), Format::Pdf);
}
