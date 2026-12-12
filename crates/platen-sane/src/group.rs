// Discovery results: cameras, duplicates and the one-row-per-scanner rule.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The same physical scanner often appears through several backends (`escl`, `airscan`, a vendor
//! driver). PLT-25: one row per physical device, preferring a vendor backend, then `airscan`, then
//! `escl`; cameras are hidden. The others stay available as "Other connections".

use platen_backend::{DeviceInfo, DeviceKind};
use platen_core::DeviceId;

use crate::api::RawDevice;

/// A scanner as the chooser shows it: the preferred connection and the alternatives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceGroup {
	/// The connection to open by default.
	pub primary: DeviceInfo,
	/// The same device through other backends, best first ("Other connections").
	pub others: Vec<DeviceInfo>,
}

/// The backend a device name belongs to: the text before the first colon (`escl`, `v4l`).
pub fn connection_of(name: &str) -> &str {
	name.split_once(':').map_or("sane", |(c, _)| c)
}

/// Converts one library entry. Cameras (`v4l`, and anything SANE types as a camera) are marked so
/// the chooser can hide them.
pub fn info_of(raw: &RawDevice) -> DeviceInfo {
	let connection = connection_of(&raw.name).to_owned();
	let kind_text = raw.kind.to_ascii_lowercase();
	let camera = connection == "v4l"
		|| connection == "gphoto2"
		|| kind_text.contains("camera")
		|| kind_text.contains("webcam")
		|| kind_text.contains("video");
	DeviceInfo {
		id: DeviceId(raw.name.clone()),
		vendor: raw.vendor.clone(),
		model: raw.model.clone(),
		connection,
		kind: if camera {
			DeviceKind::Camera
		} else {
			DeviceKind::Scanner
		},
	}
}

/// How much a connection is preferred: lower wins. A vendor driver is any backend not listed here.
pub fn rank(connection: &str) -> u8 {
	match connection {
		"airscan" => 1,
		"escl" => 2,
		"net" => 3,
		_ => 0,
	}
}

/// The model reduced to what two backends agree on: lower case, letters and digits only, with a
/// trailing "series" dropped.
pub fn model_key(model: &str) -> String {
	let lower = model.to_ascii_lowercase();
	let trimmed = lower.trim().trim_end_matches("series").trim();
	trimmed
		.chars()
		.filter(char::is_ascii_alphanumeric)
		.collect()
}

fn alnum(s: &str) -> String {
	s.to_ascii_lowercase()
		.chars()
		.filter(char::is_ascii_alphanumeric)
		.collect()
}

/// A stable identity for the physical device across backends and runs (PLT-17): the vendor and
/// model, with no backend and no address. Empty when the model is unknown.
pub fn physical_key(info: &DeviceInfo) -> String {
	let model = model_key(&info.model);
	if model.is_empty() {
		return String::new();
	}
	let vendor: String = info
		.vendor
		.to_ascii_lowercase()
		.chars()
		.filter(char::is_ascii_alphanumeric)
		.collect();
	if vendor.is_empty() || vendor == "noname" {
		model
	} else {
		format!("{vendor}-{model}")
	}
}

/// The host of a network device name (`escl:http://192.168.1.184:80` gives `192.168.1.184`).
pub fn host_of(name: &str) -> Option<String> {
	let rest = name.split_once("://")?.1;
	let host = rest.split(['/', ':', '?']).next()?;
	(!host.is_empty()).then(|| host.to_ascii_lowercase())
}

/// Groups scanners that share a model and an address. Two entries with the same model and no
/// address on one side are taken to be one device; the same model at two different addresses are
/// two. Cameras are left out. Groups keep the order of their first entry.
pub fn group_devices(devices: &[DeviceInfo]) -> Vec<DeviceGroup> {
	struct Slot {
		key: String,
		host: Option<String>,
		members: Vec<DeviceInfo>,
	}
	// Vendor names seen in the list, so "Brother MFC-L8610CDW" and "MFC-L8610CDW" agree.
	let vendors: Vec<String> = devices
		.iter()
		.map(|d| alnum(&d.vendor))
		.filter(|v| v.len() > 2 && v != "noname" && v != "airscan")
		.collect();
	let mut slots: Vec<Slot> = Vec::new();
	for d in devices.iter().filter(|d| d.kind == DeviceKind::Scanner) {
		let key = {
			let k = model_key(&d.model);
			vendors
				.iter()
				.find_map(|v| k.strip_prefix(v.as_str()))
				.map_or(k.clone(), str::to_owned)
		};
		let host = host_of(&d.id.0);
		let found = (!key.is_empty())
			.then(|| {
				slots.iter().position(|s| {
					s.key == key && (s.host == host || s.host.is_none() || host.is_none())
				})
			})
			.flatten();
		match found {
			Some(i) => {
				if slots[i].host.is_none() {
					slots[i].host = host;
				}
				slots[i].members.push(d.clone());
			}
			None => slots.push(Slot {
				key,
				host,
				members: vec![d.clone()],
			}),
		}
	}
	slots
		.into_iter()
		.map(|mut s| {
			s.members.sort_by_key(|m| rank(&m.connection));
			let primary = s.members.remove(0);
			DeviceGroup {
				primary,
				others: s.members,
			}
		})
		.collect()
}

/// The list `discover` returns: each scanner group with its preferred connection first and its
/// alternatives right after it, then the cameras (kept so the chooser can offer them on request).
pub fn ordered(devices: &[DeviceInfo]) -> Vec<DeviceInfo> {
	let mut out: Vec<DeviceInfo> = group_devices(devices)
		.into_iter()
		.flat_map(|g| std::iter::once(g.primary).chain(g.others))
		.collect();
	out.extend(
		devices
			.iter()
			.filter(|d| d.kind == DeviceKind::Camera)
			.cloned(),
	);
	out
}

#[cfg(test)]
mod tests {
	use super::*;

	fn raw(name: &str, vendor: &str, model: &str, kind: &str) -> RawDevice {
		RawDevice {
			name: name.into(),
			vendor: vendor.into(),
			model: model.into(),
			kind: kind.into(),
		}
	}

	#[test]
	fn the_webcam_is_a_camera_and_the_brother_a_scanner() {
		let cam = info_of(&raw(
			"v4l:/dev/video0",
			"Noname",
			"HD Pro Webcam C920",
			"virtual device",
		));
		assert_eq!(cam.kind, DeviceKind::Camera);
		assert_eq!(cam.connection, "v4l");
		let brother = info_of(&raw(
			"escl:http://192.168.1.184:80",
			"Brother",
			"MFC-L8610CDW series",
			"flatbed scanner",
		));
		assert_eq!(brother.kind, DeviceKind::Scanner);
		assert_eq!(brother.connection, "escl");
		// The test backend's virtual devices are scanners.
		let test = info_of(&raw(
			"test:0",
			"Noname",
			"frontend-tester",
			"virtual device",
		));
		assert_eq!(test.kind, DeviceKind::Scanner);
	}

	#[test]
	fn one_physical_scanner_through_three_backends_is_one_group() {
		let list: Vec<DeviceInfo> = [
			raw(
				"escl:http://192.168.1.184:80",
				"Brother",
				"MFC-L8610CDW series",
				"flatbed scanner",
			),
			raw(
				"airscan:e0:Brother MFC-L8610CDW series",
				"AirScan",
				"Brother MFC-L8610CDW series",
				"eSCL network scanner",
			),
			raw("brscan5:net1;dev0", "Brother", "MFC-L8610CDW", "scanner"),
			raw(
				"v4l:/dev/video0",
				"Noname",
				"HD Pro Webcam C920",
				"virtual device",
			),
			raw(
				"escl:http://192.168.1.50:80",
				"Brother",
				"MFC-L8610CDW series",
				"flatbed scanner",
			),
		]
		.iter()
		.map(info_of)
		.collect();
		let groups = group_devices(&list);
		assert_eq!(
			groups.len(),
			2,
			"the webcam is hidden, and a second address is a second printer"
		);
		assert_eq!(
			groups[0].primary.connection, "brscan5",
			"a vendor backend wins"
		);
		let others: Vec<_> = groups[0]
			.others
			.iter()
			.map(|d| d.connection.as_str())
			.collect();
		assert_eq!(others, ["airscan", "escl"]);
		assert_eq!(groups[1].primary.id.0, "escl:http://192.168.1.50:80");
		let order = ordered(&list);
		assert_eq!(order.len(), 5);
		assert_eq!(order.last().unwrap().kind, DeviceKind::Camera);
		assert_eq!(order[0].connection, "brscan5");
	}

	#[test]
	fn identity_ignores_the_backend_and_the_address() {
		let a = info_of(&raw(
			"escl:http://10.0.0.2:80",
			"Brother",
			"MFC-L8610CDW series",
			"",
		));
		let b = info_of(&raw("airscan:e0:x", "Brother", "MFC-L8610CDW", ""));
		assert_eq!(physical_key(&a), "brother-mfcl8610cdw");
		assert_eq!(physical_key(&a), physical_key(&b));
		assert_eq!(physical_key(&info_of(&raw("x:1", "Noname", "", ""))), "");
		assert_eq!(
			host_of("escl:http://192.168.1.184:80").as_deref(),
			Some("192.168.1.184")
		);
		assert_eq!(host_of("test:0"), None);
	}
}
