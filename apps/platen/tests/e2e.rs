// The end-to-end scenario files (WP-PLT-26): they parse, and every action they call exists and takes its parameters.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! `scripts/e2e/*.json` are replayed through Lintel's MCP server by `scripts/e2e/run.py` (`make e2e`). These tests
//! need no display and no server: the files must be well formed, a scenario that is ready must have steps and state
//! checks, and (with the `drive` feature) every `call` step names a registered action whose parameters pass the
//! action's schema, run in the headless harness through the same dispatcher the server uses.

use std::path::PathBuf;

use serde_json::Value;

fn scenarios() -> Vec<(String, Value)> {
	let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../scripts/e2e");
	let mut found = Vec::new();
	for entry in std::fs::read_dir(&dir).expect("the scenario folder") {
		let path = entry.unwrap().path();
		if path.extension().is_some_and(|ext| ext == "json") {
			let text = std::fs::read_to_string(&path).unwrap();
			let value: Value = serde_json::from_str(&text)
				.unwrap_or_else(|error| panic!("{} is not JSON: {error}", path.display()));
			found.push((
				path.file_name().unwrap().to_string_lossy().into_owned(),
				value,
			));
		}
	}
	found.sort_by(|a, b| a.0.cmp(&b.0));
	found
}

/// Every step of a scenario, flattening phases and the loops' `do`.
fn steps(scenario: &Value) -> Vec<&Value> {
	fn walk<'a>(list: &'a Value, out: &mut Vec<&'a Value>) {
		for step in list.as_array().into_iter().flatten() {
			out.push(step);
			for inner in ["for_each", "repeat"] {
				if let Some(body) = step.get(inner).and_then(|s| s.get("do")) {
					walk(body, out);
				}
			}
		}
	}
	let mut out = Vec::new();
	walk(&scenario["steps"], &mut out);
	for phase in scenario["phases"].as_array().into_iter().flatten() {
		walk(&phase["steps"], &mut out);
	}
	out
}

#[test]
fn scenario_files_are_well_formed() {
	let all = scenarios();
	assert!(all.len() >= 5, "the scenarios are checked in");
	for (name, scenario) in &all {
		assert_eq!(
			format!("{}.json", scenario["scenario"].as_str().unwrap_or("?")),
			*name,
			"the file is named for its scenario"
		);
		assert!(
			!scenario["description"].as_str().unwrap_or("").is_empty(),
			"{name} says what it does"
		);
		match scenario["status"].as_str() {
			Some("ready") => {
				assert!(!steps(scenario).is_empty(), "{name} has steps");
				assert!(
					scenario["expect"].as_array().is_some_and(|e| !e.is_empty()),
					"{name} checks the model, not only the tree"
				);
				let named: Vec<&str> = steps(scenario)
					.iter()
					.filter_map(|step| {
						step["call"]["as"]
							.as_str()
							.or_else(|| step["query"]["as"].as_str())
					})
					.collect();
				for check in scenario["expect"].as_array().unwrap() {
					let wanted = check["as"].as_str().unwrap();
					assert!(
						named.contains(&wanted),
						"{name}: no call is named {wanted:?}"
					);
				}
			}
			Some("pending") => assert!(
				!scenario["pending_reason"].as_str().unwrap_or("").is_empty(),
				"{name} says what it waits for"
			),
			other => panic!("{name}: status {other:?} is neither ready nor pending"),
		}
	}
}

#[cfg(feature = "drive")]
#[test]
fn scenario_calls_are_registered_and_valid() {
	use lintel_test::Harness;
	use platen_app::Platen;
	use platen_app::drive::actions;

	let mut ui = Harness::builder()
		.size(1120.0, 720.0)
		.build(Platen::new())
		.with_actions(actions());
	ui.pump();
	let known: Vec<String> = ui
		.drive(serde_json::json!({"method": "actions", "params": {}}))
		.unwrap()
		.as_array()
		.unwrap()
		.iter()
		.map(|a| a["name"].as_str().unwrap().to_string())
		.collect();
	for (name, scenario) in scenarios() {
		if scenario["status"] != "ready" {
			continue;
		}
		for step in steps(&scenario) {
			let Some(call) = step.get("call") else {
				continue;
			};
			let action = call["name"].as_str().unwrap();
			assert!(
				known.contains(&action.to_string()),
				"{name}: no action {action:?}"
			);
			let result = ui.drive(serde_json::json!({"method": "call", "params": {
				"name": action,
				"params": if call["params"].is_null() { serde_json::json!({}) } else { call["params"].clone() },
			}}));
			assert!(
				result.is_ok(),
				"{name}: {action} {:?}: {result:?}",
				call["params"]
			);
		}
	}
}

#[cfg(feature = "drive")]
#[test]
fn setting_names_reach_the_form() {
	use lintel_test::Harness;
	use platen_app::Platen;
	use platen_app::drive::actions;

	let mut ui = Harness::builder()
		.size(1120.0, 720.0)
		.build(Platen::new())
		.with_actions(actions());
	ui.pump();
	for (name, value) in [
		("kind", "document"),
		("resolution.dpi", "600"),
		("template", "e2e_{n}"),
	] {
		ui.drive(serde_json::json!({"method": "call", "params": {
			"name": "setting.set", "params": {"name": name, "value": value}}}))
			.unwrap();
	}
	let state = ui
		.drive(
			serde_json::json!({"method": "call", "params": {"name": "platen.state", "params": {}}}),
		)
		.unwrap();
	assert_eq!(state["settings"]["kind"], "document");
	assert_eq!(state["settings"]["resolution"], 600);
	assert_eq!(state["settings"]["template"], "e2e_{n}");
	let refused = ui.drive(serde_json::json!({"method": "call", "params": {
		"name": "setting.set", "params": {"name": "nonsense", "value": "1"}}}));
	assert!(
		refused.is_err(),
		"an unknown setting is refused before the app sees it"
	);
}
