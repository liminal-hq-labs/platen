// The actions Platen registers for Lintel's drive interface (feature `drive`).
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The drive actions (`docs/e2e.md`, PLT-160 to PLT-166). They let an agent or a test reach what a scenario needs by
//! name rather than by pixel position: one read-only query, `platen.state`, and commands that each become one of the
//! app's own messages, so the app's rules hold exactly as for a click. Nothing here writes to the model directly.
//!
//! The Preferences window is a second window with its own runtime, and an action runs against the main window's, so
//! there is an action to open it but not one to close it: a scenario presses its Close button (`window` selector).

use lintel_drive::{DriveActions, schema::Schema};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::app::Platen;
use crate::history::HistoryMsg;
use crate::msg::{Detail, Kind, MockAction, Msg, NumberField, Pane, Pick, Section, View};
use crate::preview::CanvasMsg;
use crate::preview::detect::DetectMsg;
use crate::render::{AdjustField, AdjustMsg, AdjustTarget, Stage, TileKind};
use crate::settings::AreaField;
use crate::theme::ThemeChoice;

/// Every setting `setting.set` can name, with the kind of value it takes.
const SETTINGS: &[(&str, &str)] = &[
	("kind", "photo or document"),
	("colour", "a colour mode, by position"),
	("source", "a source, by position"),
	("depth", "a bit depth, by position"),
	("resolution", "a resolution, by position in the list"),
	("resolution.dpi", "a typed resolution in dpi"),
	("size", "a paper size, by position"),
	("orientation", "portrait or landscape"),
	("rotate", "0 to 3 quarter turns"),
	("area.x", "the area's left edge in the chosen units"),
	("area.y", "the area's top edge"),
	("area.width", "the area's width"),
	("area.height", "the area's height"),
	("units", "millimetres, inches or pixels, by position"),
	("duplex", "true or false"),
	("skip_blank", "true or false"),
	("one_file", "true or false"),
	("straighten", "true or false"),
	("lock", "true or false"),
	("embed", "true or false"),
	("open_after", "true or false"),
	(
		"format",
		"a file format, by position (JPEG, PNG, TIFF, PDF)",
	),
	("compression", "the format's compression, by position"),
	("quality", "JPEG quality, 1 to 100"),
	("template", "the file name template"),
	(
		"digits",
		"the counter's digits, by position (0 is two digits)",
	),
	("counter", "the next file number"),
	("folder", "the destination folder"),
];

#[derive(Deserialize)]
struct Index {
	index: usize,
}

/// A mock scanner and a count: sheets, or pages until a jam.
#[derive(Deserialize)]
struct MockCount {
	value: String,
	count: u32,
}

/// A mock scanner and a switch.
#[derive(Deserialize)]
struct MockFlag {
	value: String,
	on: bool,
}

#[derive(Deserialize)]
struct SetSetting {
	name: String,
	value: String,
}

#[derive(Deserialize)]
struct SetOption {
	id: String,
	value: String,
}

/// The value of a scanner's own option from text: `true` or `false`, a whole number, a number, else the text itself.
fn option_value(text: &str) -> platen_core::OptionValue {
	use platen_core::OptionValue;
	match text {
		"true" => OptionValue::Bool(true),
		"false" => OptionValue::Bool(false),
		other => other
			.parse::<i64>()
			.map(OptionValue::Int)
			.or_else(|_| other.parse::<f64>().map(OptionValue::Number))
			.unwrap_or_else(|_| OptionValue::Text(other.to_string())),
	}
}

#[derive(Deserialize)]
struct AdjustSet {
	selection: usize,
	field: String,
	value: f64,
}

#[derive(Deserialize)]
struct AdjustClear {
	selection: usize,
	field: String,
}

#[derive(Deserialize)]
struct AdjustAuto {
	selection: usize,
	on: bool,
}

#[derive(Deserialize)]
struct Word {
	value: String,
}

fn schema(value: Value) -> Schema {
	Schema::parse(&value.to_string()).expect("a valid schema")
}

fn word_schema(about: &str, words: &[&str]) -> Schema {
	schema(json!({
		"type": "object",
		"required": ["value"],
		"properties": {"value": {"type": "string", "enum": words, "description": about}},
	}))
}

/// The word a theme goes by: the one Preferences keeps in `preferences.toml`.
fn word(choice: ThemeChoice) -> &'static str {
	choice.word()
}

/// The mock scanners a scenario can pull the cable of, by short name.
const MOCKS: [&str; 3] = ["flatbed", "office", "film"];

/// The id of the mock scanner called `name`.
fn mock(name: &str) -> Result<String, String> {
	use platen_backend::{MOCK_FILM, MOCK_FLATBED, MOCK_OFFICE};
	match name {
		"flatbed" => Ok(MOCK_FLATBED.to_string()),
		"office" => Ok(MOCK_OFFICE.to_string()),
		"film" => Ok(MOCK_FILM.to_string()),
		other => Err(format!("{other:?} is not flatbed, office or film")),
	}
}

fn flag(value: &str) -> Result<bool, String> {
	match value {
		"true" | "on" | "yes" | "1" => Ok(true),
		"false" | "off" | "no" | "0" => Ok(false),
		other => Err(format!("{other:?} is not true or false")),
	}
}

fn position(value: &str) -> Result<usize, String> {
	value
		.parse()
		.map_err(|_| format!("{value:?} is not a position (a whole number from 0)"))
}

/// The message a named setting and its value stand for.
pub fn setting(name: &str, value: &str) -> Result<Msg, String> {
	let number = |field: NumberField| Msg::Number(field, value.to_string());
	Ok(match name {
		"kind" => Msg::Kind(match value {
			"photo" => Kind::Photo,
			"document" => Kind::Document,
			other => return Err(format!("{other:?} is not photo or document")),
		}),
		"colour" => Msg::Colour(position(value)?),
		"source" => Msg::Pick(Pick::Source, position(value)?),
		"depth" => Msg::Pick(Pick::Depth, position(value)?),
		"resolution" => Msg::Pick(Pick::Resolution, position(value)?),
		"resolution.dpi" => number(NumberField::Resolution),
		"size" => Msg::Pick(Pick::Size, position(value)?),
		"orientation" => Msg::Orientation(match value {
			"portrait" => 0,
			"landscape" => 1,
			other => return Err(format!("{other:?} is not portrait or landscape")),
		}),
		"rotate" => Msg::Rotate(position(value)?),
		"area.x" => number(NumberField::Area(AreaField::X)),
		"area.y" => number(NumberField::Area(AreaField::Y)),
		"area.width" => number(NumberField::Area(AreaField::Width)),
		"area.height" => number(NumberField::Area(AreaField::Height)),
		"units" => Msg::Pick(Pick::Units, position(value)?),
		"duplex" => Msg::Duplex(flag(value)?),
		"skip_blank" => Msg::SkipBlank(flag(value)?),
		"one_file" => Msg::OneFile(flag(value)?),
		"straighten" => Msg::Straighten(flag(value)?),
		"lock" => Msg::Lock(flag(value)?),
		"embed" => Msg::Embed(flag(value)?),
		"open_after" => Msg::OpenAfter(flag(value)?),
		"format" => Msg::Pick(Pick::Format, position(value)?),
		"compression" => Msg::Pick(Pick::Compression, position(value)?),
		"quality" => number(NumberField::Quality),
		"template" => Msg::Template(value.to_string()),
		"digits" => Msg::Pick(Pick::Digits, position(value)?),
		"counter" => number(NumberField::Counter),
		"folder" => Msg::Folder(value.to_string()),
		other => return Err(format!("no setting called {other:?}")),
	})
}

/// The field a drive action names.
fn adjust_field(word: &str) -> Result<AdjustField, String> {
	AdjustField::from_word(word).ok_or_else(|| format!("{word:?} is not an adjustment"))
}

/// A selection's manual values, by name, for the ones that are set.
fn manual_values(patch: &platen_core::AdjustmentPatch) -> Value {
	let mut out = serde_json::Map::new();
	let mut put = |name: &str, value: Option<Value>| {
		if let Some(value) = value {
			out.insert(name.to_string(), value);
		}
	};
	put("brightness", patch.brightness.map(|v| json!(v)));
	put("contrast", patch.contrast.map(|v| json!(v)));
	put("saturation", patch.saturation.map(|v| json!(v)));
	put("gamma", patch.gamma.map(|v| json!(v)));
	put("threshold", patch.threshold.map(|v| json!(v)));
	put(
		"sharpen",
		patch
			.sharpen
			.map(|v| json!(format!("{v:?}").to_lowercase())),
	);
	put("restore_colour", patch.restore_colour.map(|v| json!(v)));
	let word = |v: &dyn std::fmt::Debug| json!(format!("{v:?}").to_lowercase());
	put("backlight", patch.backlight.map(|v| word(&v)));
	put("dust", patch.dust.map(|v| word(&v)));
	put("print_pattern", patch.print_pattern.map(|v| word(&v)));
	put("background", patch.background.map(|v| word(&v)));
	put("text", patch.text.map(|v| word(&v)));
	put(
		"levels",
		patch
			.levels
			.map(|v| json!(v.map(|l| json!({"black": l.black, "mid": l.mid, "white": l.white})))),
	);
	Value::Object(out)
}

/// One picture of a selection as shown: its stage, request number, size and a hash and mean luma of its pixels.
fn tile_state(app: &Platen, id: u64, kind: TileKind) -> Value {
	app.render_state()
		.tile(id, kind)
		.map_or(Value::Null, |tile| {
			json!({
				"stage": match tile.stage { Stage::Draft => "draft", Stage::Full => "full" },
				"generation": tile.generation,
				"w": tile.pixels.0, "h": tile.pixels.1,
				"mean_luma": tile.mean_luma,
				"checksum": format!("{:016x}", tile.checksum),
			})
		})
}

/// The levels the strip shows for a selection, and where they come from.
fn levels_state(app: &Platen, id: u64, adjust: &platen_core::SelectionAdjust) -> Value {
	let (levels, source) = crate::settings::adjust::levels_shown(
		adjust,
		&app.form().settings.adjust_defaults,
		app.measured_for(id).as_ref(),
	);
	json!({"black": levels.black, "mid": levels.mid, "white": levels.white,
		"source": format!("{source:?}").to_lowercase()})
}

/// The Adjustments section: what it is editing, the defaults, Before and the levels strip's counts.
fn adjust_state(app: &Platen) -> Value {
	use crate::settings::Scope;
	let form = app.form();
	let defaults = &form.settings.adjust_defaults;
	let render = app.render_state();
	let active = app.preview_state().selections().active_id();
	let histogram = render.histogram(active).map(|h| {
		let total = |counts: &crate::render::Counts| -> u64 {
			counts[0].iter().map(|c| u64::from(*c)).sum()
		};
		json!({
			"before_pixels": total(&h.before),
			"after_pixels": h.after.as_deref().map(total),
			"before_peak": h.before[1].iter().max(),
			"after_peak": h.after.as_deref().and_then(|a| a[1].iter().max()),
		})
	});
	json!({
		"scope": match app.scope() { Scope::Default => "default".to_string(), Scope::Selection(i) => format!("selection-{}", i + 1) },
		"scope_index": match app.scope() { Scope::Default => Value::Null, Scope::Selection(i) => json!(i) },
		"open": app.is_open(Section::Adjustments),
		"show": render.shown(),
		"before": render.before_held(),
		"clipboard": app.adjust_clipboard().is_some(),
		"defaults": {
			"auto": defaults.auto,
			"brightness": defaults.values.brightness,
			"contrast": defaults.values.contrast,
			"saturation": defaults.values.saturation,
			"gamma": defaults.values.gamma,
			"sharpen": format!("{:?}", defaults.values.sharpen).to_lowercase(),
		},
		"histogram": histogram,
		"histograms_made": render.histograms_made(),
	})
}

/// The render worker: the frame stamp, what it has done and what is shown.
fn render_state(app: &Platen) -> Value {
	let render = app.render_state();
	let (started, finished, cancelled, measures) = render.counters();
	json!({
		"epoch": render.epoch(),
		"stamp": render.stamp(),
		"idle": render.idle(),
		"started": started, "finished": finished, "cancelled": cancelled, "measures": measures,
		"dropped": render.dropped(),
		"bytes": render.bytes(),
		"drawn": render.drawn(),
	})
}

/// The viewer's zoom and centre, for a scenario to see that a selection was zoomed to.
fn canvas_view(view: lintel_widgets::image_view::View) -> Value {
	use lintel_widgets::image_view::Zoom;
	let (zoom, scale) = match view.zoom {
		Zoom::Fit => ("fit", None),
		Zoom::Fill => ("fill", None),
		Zoom::Scale(scale) => ("scale", Some(scale)),
	};
	json!({
		"zoom": zoom,
		"scale": scale,
		"centre": view.centre.map(|point| json!([point.x, point.y])),
	})
}

/// What `platen.state` answers: the parts of the model a scenario checks.
pub fn state(app: &Platen) -> Value {
	let preview = app.preview_state();
	let selections = preview.selections();
	let form = app.form();
	json!({
		"detail": format!("{:?}", app.detail()).to_lowercase(),
		"view": format!("{:?}", app.view).to_lowercase(),
		"pane": format!("{:?}", app.pane()).to_lowercase(),
		"theme": word(app.theme_choice()),
		"active_theme": crate::theme::resolved(app.theme_choice(), app.appearance().scheme).as_str(),
		"theme_override": override_state(app),
		"layout": format!("{:?}", app.layout()).to_lowercase(),
		"scanner": {
			"state": format!("{:?}", app.state()).to_lowercase(),
			"index": app.device,
			"name": app.scanner_name(),
			"notice": form.notice.map(|notice| format!("{notice:?}").to_lowercase()),
			"lost": app.lost.as_ref().map(|(_, name)| name.clone()),
			"devices": app.devices().iter().map(crate::backend::display_name).collect::<Vec<_>>(),
			"device_options": form.caps.as_ref().map(|caps| json!({
				"total": caps.device_options.len(),
				"active": caps.device_options.iter().filter(|o| o.active).count(),
				// What the person set and the app holds for the scanner (`settings.options`), by id.
				"set": form.settings.options.iter().map(|(id, v)| (id.to_string(), Value::String(format!("{v:?}")))).collect::<serde_json::Map<String, Value>>(),
				// What the scanner reported when it last described itself (not refreshed by a plain `Set`).
				"held": caps.device_options.iter().filter_map(|o| {
					o.value.as_ref().map(|v| (o.id.to_string(), Value::String(format!("{v:?}"))))
				}).collect::<serde_json::Map<String, Value>>(),
			})),
			"ids": app.devices().iter().map(|d| d.id.0.clone()).collect::<Vec<_>>(),
			"demo": app.demo,
		},
		"preview": {
			"phase": format!("{:?}", preview.phase()).to_lowercase(),
			"percent": preview.percent(),
			"has_picture": preview.picture().is_some(),
			"selections": selections.items().iter().map(|item| json!({
				"id": item.id,
				"x": item.sel.rect.x, "y": item.sel.rect.y, "w": item.sel.rect.w, "h": item.sel.rect.h,
				"angle": item.sel.angle_deg, "included": item.sel.included,
				"rotation": item.sel.rotation.count(),
				"auto": item.sel.adjust.auto.enabled,
				"manual": !item.sel.adjust.manual.is_empty(),
				// Whether detection proposed it and nobody has moved it since.
				"detected": preview.detect_state().proposal(item.id, &item.sel).is_some(),
				// What Auto measured from the selection's own pixels, while it holds the rectangle it was measured for.
				"adjust": {
					"manual_values": manual_values(&item.sel.adjust.manual),
					"effective": {
						"brightness": item.sel.adjust.effective(&form.settings.adjust_defaults).brightness,
						"contrast": item.sel.adjust.effective(&form.settings.adjust_defaults).contrast,
						"saturation": item.sel.adjust.effective(&form.settings.adjust_defaults).saturation,
						"gamma": item.sel.adjust.effective(&form.settings.adjust_defaults).gamma,
						"sharpen": format!("{:?}", item.sel.adjust.effective(&form.settings.adjust_defaults).sharpen).to_lowercase(),
					},
					"badge": crate::settings::adjust::Badge::of(&item.sel.adjust).text(),
					"changed": crate::settings::adjust::manual_count(&item.sel.adjust.manual),
					"levels": levels_state(app, item.id, &item.sel.adjust),
					"generation": app.render_state().generation(item.id),
				},
				"tile": tile_state(app, item.id, TileKind::Glass),
				"item": tile_state(app, item.id, TileKind::Item),
				"measured": app.measured_for(item.id).map(|m| json!({
					"black": m.black, "white": m.white, "mid": m.mid, "paper": m.paper,
					"quality": format!("{:?}", m.quality).to_lowercase(),
				})),
			})).collect::<Vec<_>>(),
			"detect": {
				"running": preview.detect_state().running(),
				"can_detect": app.can_detect(),
				"sensitivity": format!("{:?}", app.sensitivity()).to_lowercase(),
				"can_undo": preview.can_undo(),
				"can_redo": preview.can_redo(),
			},
			"active": selections.active_id(),
			// The viewer's zoom (`fit`, `fill` or a `scale` in logical pixels per millimetre) and the glass point at its middle.
			"canvas": canvas_view(preview.view()),
		},
		"render": render_state(app),
		"adjust": adjust_state(app),
		"presets": presets_state(app),
		"settings": {
			"kind": format!("{:?}", form.kind).to_lowercase(),
			"mode": format!("{:?}", form.settings.mode).to_lowercase(),
			"depth": form.settings.depth,
			"resolution": form.settings.resolution,
			"source": form.source().map(|source| source.device_value.clone()),
			"area": {
				"x": form.settings.area.x, "y": form.settings.area.y,
				"w": form.settings.area.w, "h": form.settings.area.h,
			},
			"duplex": form.duplex(),
			"straighten": form.straighten,
			"lock": form.lock,
			"format": form.extension(),
			"quality": form.quality,
			"template": form.template,
			"folder": form.folder,
			"next_name": app.resulting_name(),
			"template_valid": crate::settings::output::template_problem(form).is_none(),
		},
		"job": job_state(app),
	})
}

/// The presets: the saved names, which entry is applied, whether the form has moved from it and the note about how it fitted.
fn presets_state(app: &Platen) -> Value {
	use crate::presets::Entry;
	let presets = app.presets();
	let applied = presets
		.applied
		.as_ref()
		.map(|applied| match &applied.entry {
			Entry::LastUsed | Entry::Manage => "last-used".to_string(),
			Entry::Photo => "photo".to_string(),
			Entry::Document => "document".to_string(),
			Entry::Named(name) => name.clone(),
		});
	json!({
		"names": presets.names(),
		"selected": presets.selected(),
		"applied": applied,
		"changed": presets.changed(app.form()),
		"note": presets.note,
		"deleted": presets.deleted.as_ref().map(|preset| preset.name.clone()),
	})
}

/// The scan job: its stage, progress, results, the problem shown at Save to, and what was opened.
fn job_state(app: &Platen) -> Value {
	use crate::job::Problem;
	let job = app.job();
	json!({
		"stage": format!("{:?}", job.stage).to_lowercase(),
		"busy": job.busy(),
		"percent": job.percent(),
		"item": job.item(),
		"total": job.total(),
		"results": job.results().iter().map(|item| json!({
			"name": item.name, "path": item.path, "bytes": item.bytes,
		})).collect::<Vec<_>>(),
		"problem": job.problem().map(|problem| match problem {
			Problem::Template(_) => "template",
			Problem::Missing(_) => "missing",
			Problem::NotWritable(_) => "not-writable",
			Problem::Full(_) => "full",
			Problem::Other(_) => "other",
		}),
		"confirm": job.confirm().map(|pending| json!({"bytes": pending.bytes})),
		"opened": job.opened(),
		"error": job.error(),
		"last": job.last().map(|summary| json!({
			"saved": summary.saved,
			"cancelled": summary.cancelled,
			"failed": summary.failure.is_some(),
			"next_counter": summary.next_counter,
			"discarded": summary.discarded,
		})),
		"toasts": app.toast_count(),
		"feeder": app.feeder().map(|feeder| json!({
			"one_file": feeder.one_file,
			"duplex": feeder.duplex,
			"started": feeder.started,
			"done": feeder.done,
			"blanks": feeder.blanks,
			"jam": feeder.jam,
			"empty": feeder.empty,
			"held": feeder.held,
			"pages": feeder.pages.iter().map(|page| json!({
				"id": page.id.0,
				"side": page.side.map(|side| format!("{side:?}").to_lowercase()),
				"width": page.width, "height": page.height,
				"turn": page.turn.degrees(),
				"included": page.included,
			})).collect::<Vec<_>>(),
		})),
	})
}

/// The colour override: whether it is applied, how many colours it sets, and what is wrong with it.
fn override_state(app: &Platen) -> Value {
	use crate::theme::{Report, Reset};
	let id = crate::theme::resolved(app.theme_choice(), app.appearance().scheme);
	let report = app.override_state().report(id);
	let (status, detail) = match report {
		Report::NoFile => ("none", Value::Null),
		Report::Applied(count) => ("applied", json!(count)),
		Report::NotApplied(error) => ("rejected", json!(error)),
		Report::Off(Reset::Renamed(path)) => ("reset", json!(path.display().to_string())),
		Report::Off(Reset::Failed(error)) => ("reset-failed", json!(error)),
	};
	json!({"status": status, "detail": detail})
}

/// Platen's registry.
pub fn actions() -> DriveActions<Platen> {
	let names: Vec<&str> = SETTINGS.iter().map(|(name, _)| *name).collect();
	let about: Vec<String> = SETTINGS
		.iter()
		.map(|(name, what)| format!("{name}: {what}"))
		.collect();
	let set = schema(json!({
		"type": "object",
		"required": ["name", "value"],
		"properties": {
			"name": {"type": "string", "enum": names, "description": about.join("; ")},
			"value": {"type": "string", "description": "The value as text: a word, a whole number, a number or true or false."},
		},
	}));
	let themes: Vec<&str> = ThemeChoice::ALL
		.iter()
		.map(|choice| word(*choice))
		.collect();
	let mut actions = DriveActions::new();
	actions
		.query(
			"platen.state",
			"The window's model: detail, view, theme, scanner and its state, preview phase and selections, the settings.",
			Schema::empty_object(),
			|app: &Platen, _: Value| Ok(state(app)),
		)
		.command(
			"scanner.choose",
			"Choose a scanner from the dropdown, by position in the list.",
			schema(json!({"type": "object", "required": ["index"], "properties": {"index": {"type": "integer", "minimum": 0}}})),
			|params: Index| Ok(Msg::Pick(Pick::Scanner, params.index)),
		)
		.command(
			"scanner.refresh",
			"Search for scanners again.",
			Schema::empty_object(),
			|_: Value| Ok(Msg::Refresh),
		)
		.command(
			"scanner.retry",
			"Try again: open the chosen scanner once more, or search when none is chosen.",
			Schema::empty_object(),
			|_: Value| Ok(Msg::Retry),
		)
		.command(
			"scanner.chooser",
			"Open the Choose Scanner dialog (Choose scanner…). A headless session has no second window, so nothing opens there.",
			Schema::empty_object(),
			|_: Value| Ok(Msg::ChooseScanner),
		)
		.command(
			"scanner.use",
			"Choose the scanner with this id, as the dialog's Use scanner does.",
			schema(json!({"type": "object", "required": ["value"], "properties": {"value": {"type": "string"}}})),
			|params: Word| Ok(Msg::Choose(params.value)),
		)
		.command(
			"mock.unplug",
			"Pull the cable of a mock scanner (flatbed, office or film). Nothing on screen changes until the app next talks to it or searches.",
			word_schema("The mock scanner.", &MOCKS),
			|params: Word| mock(&params.value).map(|id| Msg::Mock(MockAction::Unplug(id))),
		)
		.command(
			"mock.plug",
			"Plug a mock scanner back in.",
			word_schema("The mock scanner.", &MOCKS),
			|params: Word| mock(&params.value).map(|id| Msg::Mock(MockAction::Plug(id))),
		)
		.command(
			"mock.busy",
			"Mark a mock scanner as in use by another program.",
			word_schema("The mock scanner.", &MOCKS),
			|params: Word| mock(&params.value).map(|id| Msg::Mock(MockAction::Busy(id, true))),
		)
		.command(
			"mock.free",
			"Free a mock scanner that was busy.",
			word_schema("The mock scanner.", &MOCKS),
			|params: Word| mock(&params.value).map(|id| Msg::Mock(MockAction::Busy(id, false))),
		)
		.command(
			"mock.jam",
			"Make the feeder of a mock scanner jam once this many more pages have been started (0: at the next page).",
			schema(json!({"type": "object", "required": ["value", "count"], "properties": {
				"value": {"type": "string", "enum": MOCKS, "description": "The mock scanner."},
				"count": {"type": "integer", "minimum": 0, "description": "Pages to scan before the jam."},
			}})),
			|params: MockCount| {
				mock(&params.value).map(|id| Msg::Mock(MockAction::Jam(id, params.count)))
			},
		)
		.command(
			"mock.unjam",
			"Clear the jam of a mock scanner's feeder, as the person does before pressing Continue.",
			word_schema("The mock scanner.", &MOCKS),
			|params: Word| mock(&params.value).map(|id| Msg::Mock(MockAction::ClearJam(id))),
		)
		.command(
			"mock.load",
			"Put this many sheets in a mock scanner's feeder, replacing what is left (0 empties it).",
			schema(json!({"type": "object", "required": ["value", "count"], "properties": {
				"value": {"type": "string", "enum": MOCKS, "description": "The mock scanner."},
				"count": {"type": "integer", "minimum": 0, "description": "Sheets in the feeder."},
			}})),
			|params: MockCount| {
				mock(&params.value).map(|id| Msg::Mock(MockAction::Load(id, params.count)))
			},
		)
		.command(
			"mock.blank_backs",
			"Make the back of every duplex sheet of a mock scanner blank (on), or print it again (off).",
			schema(json!({"type": "object", "required": ["value", "on"], "properties": {
				"value": {"type": "string", "enum": MOCKS, "description": "The mock scanner."},
				"on": {"type": "boolean"},
			}})),
			|params: MockFlag| {
				mock(&params.value).map(|id| Msg::Mock(MockAction::BlankBacks(id, params.on)))
			},
		)
		.command(
			"scan.jam",
			"Answer \"A page is stuck in the feeder\": continue, save, discard or dismiss (Escape). A headless session has no dialog window.",
			word_schema("The answer.", &["continue", "save", "discard", "dismiss"]),
			|params: Word| {
				use crate::job::feeder::JamAnswer;
				match params.value.as_str() {
					"continue" => Ok(Msg::Jam(JamAnswer::Continue)),
					"save" => Ok(Msg::Jam(JamAnswer::Save)),
					"discard" => Ok(Msg::Jam(JamAnswer::Discard)),
					"dismiss" => Ok(Msg::Jam(JamAnswer::Dismissed)),
					other => Err(format!("{other:?} is not continue, save, discard or dismiss")),
				}
			},
		)
		.command(
			"preview.start",
			"Preview, as the button does.",
			Schema::empty_object(),
			|_: Value| Ok(Msg::Preview),
		)
		.command(
			"preview.cancel",
			"Cancel the running preview.",
			Schema::empty_object(),
			|_: Value| Ok(Msg::Canvas(CanvasMsg::Cancel)),
		)
		.command(
			"scan.start",
			"Scan, as the button does: ticked selections, or the scan area when none.",
			Schema::empty_object(),
			|_: Value| Ok(Msg::Scan),
		)
		.command(
			"scan.cancel",
			"Cancel the running scan (files already written stay).",
			Schema::empty_object(),
			|_: Value| Ok(Msg::Canvas(CanvasMsg::Cancel)),
		)
		.command(
			"scan.confirm",
			"Answer \"This scan will be very large\": true goes on, false drops it. A headless session has no dialog window.",
			word_schema("true or false.", &["true", "false"]),
			|params: Word| flag(&params.value).map(Msg::ConfirmScan),
		)
		.command(
			"folder.create",
			"Create it, under Save to: makes the missing folder and scans.",
			Schema::empty_object(),
			|_: Value| Ok(Msg::CreateFolder),
		)
		.command(
			"results.dismiss",
			"Close the results strip.",
			Schema::empty_object(),
			|_: Value| Ok(Msg::DismissResults),
		)
		.command(
			"selection.add",
			"Add a selection, centred.",
			Schema::empty_object(),
			|_: Value| Ok(Msg::Canvas(CanvasMsg::Add)),
		)
		.command(
			"selection.all",
			"One selection over the whole glass.",
			Schema::empty_object(),
			|_: Value| Ok(Msg::Canvas(CanvasMsg::SelectAll)),
		)
		.command(
			"selection.none",
			"Remove every selection.",
			Schema::empty_object(),
			|_: Value| Ok(Msg::Canvas(CanvasMsg::RemoveAll)),
		)
		.command(
			"detect.run",
			"Detect items, as the button does: on the preview there is, replacing detected selections and keeping hand-made ones. The answer arrives a moment later (wait for `detect.running` to be false).",
			Schema::empty_object(),
			|_: Value| Ok(Msg::Detect(DetectMsg::Run)),
		)
		.command(
			"sensitivity.set",
			"The detection sensitivity, as its dropdown does. A preview that is there is looked at again.",
			word_schema("The sensitivity.", &["low", "normal", "high"]),
			|params: Word| match params.value.as_str() {
				"low" => Ok(Msg::Pick(Pick::Sensitivity, 0)),
				"normal" => Ok(Msg::Pick(Pick::Sensitivity, 1)),
				"high" => Ok(Msg::Pick(Pick::Sensitivity, 2)),
				other => Err(format!("{other:?} is not low, normal or high")),
			},
		)
		.command(
			"adjust.set",
			"Set one selection's manual adjustment, as the section's controls do (they send the same message). Only that selection's picture is made again. `selection` is its position in the list from 0; `field` is brightness, contrast, saturation, gamma, threshold (negative: automatic), sharpen, backlight and dust (0 to 3), print_pattern (0 to 3), background and text (0 to 2), restore_colour (0 or 1), levels_black, levels_mid or levels_white.",
			schema(json!({
				"type": "object",
				"required": ["selection", "field", "value"],
				"properties": {
					"selection": {"type": "integer", "minimum": 0},
					"field": {"type": "string", "enum": AdjustField::ALL.map(AdjustField::word)},
					"value": {"type": "number"},
				},
			})),
			|params: AdjustSet| {
				Ok(Msg::Adjust(AdjustMsg::Set {
					target: AdjustTarget::Position(params.selection),
					field: adjust_field(&params.field)?,
					value: params.value,
				}))
			},
		)
		.command(
			"adjust.clear",
			"Take one manual adjustment of a selection away (its reset glyph).",
			schema(json!({
				"type": "object",
				"required": ["selection", "field"],
				"properties": {
					"selection": {"type": "integer", "minimum": 0},
					"field": {"type": "string", "enum": AdjustField::ALL.map(AdjustField::word)},
				},
			})),
			|params: AdjustClear| {
				Ok(Msg::Adjust(AdjustMsg::Clear {
					target: AdjustTarget::Position(params.selection),
					field: adjust_field(&params.field)?,
				}))
			},
		)
		.command(
			"adjust.auto",
			"Switch one selection's Auto on or off. Auto measures the selection's own pixels.",
			schema(json!({
				"type": "object",
				"required": ["selection", "on"],
				"properties": {
					"selection": {"type": "integer", "minimum": 0},
					"on": {"type": "boolean"},
				},
			})),
			|params: AdjustAuto| {
				Ok(Msg::Adjust(AdjustMsg::Auto {
					target: AdjustTarget::Position(params.selection),
					on: params.on,
				}))
			},
		)
		.command(
			"adjust.revert",
			"Drop every manual value of a selection (Reset to auto).",
			schema(json!({"type": "object", "required": ["index"], "properties": {"index": {"type": "integer", "minimum": 0}}})),
			|params: Index| Ok(Msg::Adjust(AdjustMsg::Revert(AdjustTarget::Position(params.index)))),
		)
		.command(
			"history.undo",
			"Undo the last step of the one history (what Ctrl+Z does).",
			Schema::empty_object(),
			|_: Value| Ok(Msg::History(HistoryMsg::Undo)),
		)
		.command(
			"adjust.undo",
			"Undo the last step (the same as history.undo; kept for the scenarios that name it).",
			Schema::empty_object(),
			|_: Value| Ok(Msg::History(HistoryMsg::Undo)),
		)
		.command(
			"history.redo",
			"Redo the step that was undone (what Ctrl+Shift+Z and Ctrl+Y do).",
			Schema::empty_object(),
			|_: Value| Ok(Msg::History(HistoryMsg::Redo)),
		)
		.command(
			"adjust.show",
			"Show adjustments on or off: off draws the preview as scanned.",
			word_schema("true or false.", &["true", "false"]),
			|params: Word| flag(&params.value).map(|on| Msg::Adjust(AdjustMsg::Show(on))),
		)
		.command(
			"adjust.before",
			"Hold or release Before: draws the preview as scanned while held.",
			word_schema("true or false.", &["true", "false"]),
			|params: Word| flag(&params.value).map(|on| Msg::Adjust(AdjustMsg::Before(on))),
		)
		.command(
			"selection.undo",
			"Undo the last step, as the toast's Undo button does (the same as history.undo).",
			Schema::empty_object(),
			|_: Value| Ok(Msg::History(HistoryMsg::Undo)),
		)
		.command(
			"selection.tick",
			"Tick or untick the selection at this position in the list, from 0 (the tick on its chip).",
			schema(json!({"type": "object", "required": ["index"], "properties": {"index": {"type": "integer", "minimum": 0}}})),
			|params: Index| Ok(Msg::Canvas(CanvasMsg::TickAt(params.index))),
		)
		.command(
			"setting.set",
			"Set a setting by name, as typing in or choosing from its control does.",
			set,
			|params: SetSetting| setting(&params.name, &params.value),
		)
		.command(
			"option.set",
			"Set one of the scanner's own options (the Scanner options section) by its id, such as `test-picture`, as its control does. The value is true, false, a number or text.",
			schema(json!({
				"type": "object",
				"required": ["id", "value"],
				"properties": {
					"id": {"type": "string", "description": "The option's id as the backend names it."},
					"value": {"type": "string", "description": "The value as text: true, false, a number or the text of a choice."},
				},
			})),
			|params: SetOption| {
				Ok(Msg::Option(
					platen_core::OptionId::from(params.id.as_str()),
					option_value(&params.value),
				))
			},
		)
		.command(
			"prefs.open",
			"Open the Preferences window (close it by pressing its Close button in the `Preferences` window).",
			Schema::empty_object(),
			|_: Value| Ok(Msg::Preferences),
		)
		.command(
			"section.toggle",
			"Open or fold a section of the settings column, as its heading does.",
			word_schema("The section.", &["scan", "area", "adjustments", "output", "device"]),
			|params: Word| {
				Section::ALL
					.iter()
					.find(|section| format!("{section:?}").to_lowercase() == params.value)
					.map(|section| Msg::Section(*section))
					.ok_or_else(|| format!("no section called {:?}", params.value))
			},
		)
		.command(
			"theme.set",
			"Choose a theme, as View, Theme does.",
			word_schema("The theme.", &themes),
			|params: Word| {
				ThemeChoice::ALL
					.iter()
					.find(|choice| word(**choice) == params.value)
					.map(|choice| Msg::Theme(*choice))
					.ok_or_else(|| format!("no theme called {:?}", params.value))
			},
		)
		.command(
			"detail.set",
			"Basic or Advanced.",
			word_schema("The detail.", &["basic", "advanced"]),
			|params: Word| {
				Ok(Msg::Detail(if params.value == "basic" {
					Detail::Basic
				} else {
					Detail::Advanced
				}))
			},
		)
		.command(
			"view.set",
			"Glass or Items.",
			word_schema("The view.", &["glass", "items"]),
			|params: Word| {
				Ok(Msg::View(if params.value == "glass" {
					View::Glass
				} else {
					View::Items
				}))
			},
		)
		.command(
			"pane.set",
			"A tab of the stacked layout.",
			word_schema("The tab.", &["settings", "preview"]),
			|params: Word| {
				Ok(Msg::Pane(if params.value == "settings" {
					Pane::Settings
				} else {
					Pane::Preview
				}))
			},
		);
	actions
}
