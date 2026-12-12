// Lists SANE devices and prints the capability model of one. Reads only.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! `cargo run -p platen-sane --example list [DEVICE]`
//!
//! Discovers devices, shows how they group (PLT-25), then opens one (the first scanner, or the
//! named one) and prints what the backend makes of its options. It never sets an option and never
//! starts a scan: only `sane_get_devices`, `sane_open`, the descriptors and their current values.

use platen_backend::{Backend, DeviceKind};
use platen_core::ScanError;
use platen_sane::SaneBackend;
use platen_sane::group::{group_devices, physical_key};

fn main() {
	let mut backend = SaneBackend::new();
	let devices = match backend.discover() {
		Ok(d) => d,
		Err(ScanError::NoBackend { detail, .. }) => {
			println!("Scanning support is not installed ({detail}).");
			return;
		}
		Err(e) => {
			println!("discovery failed: {e}");
			return;
		}
	};
	println!("{} device(s) from libsane:", devices.len());
	for d in &devices {
		println!(
			"  {:<8} {:<9?} {} | {} {} | key {:?}",
			d.connection,
			d.kind,
			d.id,
			d.vendor,
			d.model,
			physical_key(d)
		);
	}
	println!("\nAs the chooser shows them (one row per scanner, cameras hidden):");
	for g in group_devices(&devices) {
		let others: Vec<_> = g.others.iter().map(|o| o.id.0.as_str()).collect();
		println!(
			"  {} {}  -> {}  (other connections: {others:?})",
			g.primary.vendor, g.primary.model, g.primary.id
		);
	}
	let wanted = std::env::args().nth(1);
	let pick = devices
		.iter()
		.find(|d| match &wanted {
			Some(w) => d.id.0 == *w,
			None => d.kind == DeviceKind::Scanner,
		})
		.cloned();
	let Some(pick) = pick else {
		println!("\nNo scanner to open.");
		return;
	};
	println!("\nOpening {} (read only)...", pick.id);
	let mut device = match backend.open(&pick.id) {
		Ok(d) => d,
		Err(e) => {
			println!("open failed: {e:?}");
			return;
		}
	};
	let caps = match device.capabilities() {
		Ok(c) => c,
		Err(e) => {
			println!("capabilities failed: {e:?}");
			return;
		}
	};
	println!("current source: #{}", caps.current_source);
	for (i, s) in caps.sources.iter().enumerate() {
		println!(
			"\nsource {i}: {:?} (device value {:?}, {})",
			s.kind,
			s.device_value,
			if s.known { "read now" } else { "not read yet" }
		);
		println!(
			"  area {:.3} x {:.3} mm, min {:?}, step {:?}",
			s.area.width, s.area.height, s.area.min_size, s.area.step
		);
		println!(
			"  modes {:?}",
			s.modes
				.iter()
				.map(|m| (&m.mode, &m.device_value))
				.collect::<Vec<_>>()
		);
		println!(
			"  resolutions {:?}  depths {:?}  native {:?}",
			s.resolutions, s.depths, s.native
		);
	}
	println!("\ndevice options ({}):", caps.device_options.len());
	for o in &caps.device_options {
		println!(
			"  {:<18} {:?} {:?} {:?} value {:?} {}{}{}{}",
			o.id.as_str(),
			o.kind,
			o.unit,
			o.constraint,
			o.value,
			if o.active { "" } else { "[inactive] " },
			if o.read_only { "[read-only] " } else { "" },
			if o.advanced { "[advanced] " } else { "" },
			if o.auto { "[auto]" } else { "" },
		);
	}
	println!("\nopen handles: {}", backend.open_handles());
}
