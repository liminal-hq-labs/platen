// Shared test fixtures: the app in the headless harness, this crate's goldens and the checks several tests share.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

#![allow(dead_code)]

use std::path::Path;

pub mod gate;
pub mod rig;

use lintel_core::a11y;
use lintel_core::app::App;
use lintel_test::Harness;
use lintel_test::golden::Goldens;
use lintel_tokens::ThemeId;
use platen_app::Platen;
use platen_app::i18n;
use platen_app::msg::{Detail, Msg};
use platen_backend::{MOCK_FLATBED, MockBackend};

/// The window's default logical size.
pub const SIZE: (f64, f64) = (1120.0, 720.0);

/// Whether the latency budgets (and the render counts that depend on how fast frames come) are asserted or only reported.
///
/// They are asserted in a release build on a developer's machine. Under `CI` (a shared runner, whose speed depends on its
/// neighbours) they are reported and not asserted (PLT-461); `PLATEN_BUDGETS=enforce` asserts them there too and
/// `PLATEN_BUDGETS=report` turns them off anywhere.
pub fn budgets_enforced() -> bool {
	if cfg!(debug_assertions) {
		return false;
	}
	match std::env::var("PLATEN_BUDGETS").as_deref() {
		Ok("enforce") => true,
		Ok("report") => false,
		_ => std::env::var_os("CI").is_none_or(|value| value.is_empty()),
	}
}

/// Whether a wall-clock bound that holds in a debug build too (such as "a superseded render stops within 5 ms") is
/// asserted: everywhere except under `CI`, unless `PLATEN_BUDGETS` says otherwise (PLT-461).
pub fn timing_enforced() -> bool {
	match std::env::var("PLATEN_BUDGETS").as_deref() {
		Ok("enforce") => true,
		Ok("report") => false,
		_ => std::env::var_os("CI").is_none_or(|value| value.is_empty()),
	}
}

/// The least number of renders a 200-step drag must start: 30 where timing is enforced, a handful on a shared runner. The
/// count follows how many 16 ms ticks the machine delivers, so only "the drag asked for pictures at all" holds everywhere.
pub fn drag_render_floor() -> u64 {
	if std::env::var_os("CI").is_some_and(|value| !value.is_empty())
		&& std::env::var("PLATEN_BUDGETS").as_deref() != Ok("enforce")
	{
		10
	} else {
		30
	}
}

/// The active locale is process-wide, so the tests of one binary that change it take turns.
pub static LOCALE: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Holds the locale for one test.
pub fn locale_turn() -> std::sync::MutexGuard<'static, ()> {
	LOCALE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The app with `device` of the mock backend open (no thread, no disk), in `detail`, at `height` (which the toolkit does not
/// report, so the app is told). The date is fixed so file names repeat.
pub fn app_with(device: &str, detail: Detail, height: f64) -> Platen {
	Platen::new()
		.with_detail(detail)
		.with_height(height as f32)
		.with_date("2026-12-12".to_string())
		.with_scanner(&mut MockBackend::new(), device)
}

/// The app as it opens in the tests: "Mock Flatbed", which has a bit depth to choose and a single source.
pub fn app(detail: Detail, height: f64) -> Platen {
	app_with(MOCK_FLATBED, detail, height)
}

/// `app` in the harness at `width` by `height`.
pub fn shown_at(
	app: Platen,
	theme: ThemeId,
	locale: &str,
	width: f64,
	height: f64,
) -> Harness<Platen> {
	let mut ui = Harness::builder()
		.size(width, height)
		.theme(theme)
		.locale(locale)
		.build(app);
	i18n::set_locale(locale);
	ui.pump();
	ui
}

/// The default window, Advanced, dark, `en-CA`.
pub fn idle() -> Harness<Platen> {
	shown_at(
		app(Detail::Advanced, SIZE.1),
		ThemeId::AfterglowDark,
		"en-CA",
		SIZE.0,
		SIZE.1,
	)
}

/// This crate's goldens.
pub fn goldens() -> Goldens {
	let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
	let update = std::env::var_os("LINTEL_UPDATE_GOLDEN").is_some_and(|value| value == "1");
	Goldens {
		failures: dir.join("failures"),
		dir,
		update,
	}
}

/// Checks the frame at each of `scales` and the accessibility tree against the goldens named `name`; every focusable
/// node must have a name.
pub fn assert_shown<A: App>(ui: &mut Harness<A>, name: &str, scales: &[f32]) {
	let goldens = goldens();
	ui.pump();
	for scale in scales {
		let frame = ui.frame(f64::from(*scale));
		goldens.assert_frame(name, *scale, &frame);
	}
	let update = ui.runtime().accessibility();
	let unnamed = a11y::unnamed_focusable(&update);
	assert!(
		unnamed.is_empty(),
		"focusable nodes with no name: {unnamed:?}"
	);
	goldens.assert_text(name, &a11y::dump(&update));
}

/// Sends `message` and runs the app's tasks to idle (backend start, detection, the render pool's pictures and the like:
/// `Harness::run_until_idle`), so a golden never catches a selection between its unadjusted and its adjusted picture.
pub fn send(ui: &mut Harness<Platen>, message: Msg) {
	ui.dispatch(message);
	ui.run_until_idle();
}

/// Text that spills past the box it is drawn in: past the window, past a clip, or past the box of the accessibility
/// node it belongs to, in logical pixels, to within a pixel. A run's right edge is its last glyph's origin, a lower bound
/// on where the run ends, so a run is never blamed for room it has; what it reports spills by at least a glyph.
pub fn overflow<A: App>(ui: &mut Harness<A>) -> Vec<String> {
	use lintel_scene::list::Item;
	use lintel_scene::shape::Rect;
	let size = ui.size();
	let window = Rect::new(0.0, 0.0, size.width, size.height);
	let update = ui.runtime().accessibility();
	let boxes: Vec<(String, Rect)> = update
		.nodes
		.iter()
		.filter(|(_, node)| {
			use accesskit::Role::{Button, CheckBox, Label, MenuItem, RadioButton};
			matches!(
				node.role(),
				Button | CheckBox | Label | MenuItem | RadioButton
			)
		})
		.filter_map(|(_, node)| {
			let bounds = node.bounds()?;
			// Controls the content scrolled under the status bar are not on show, so no run belongs to them.
			if bounds.y1 > size.height - 28.0 {
				return None;
			}
			Some((
				node.label().unwrap_or_default().to_string(),
				Rect::new(bounds.x0, bounds.y0, bounds.x1, bounds.y1),
			))
		})
		.collect();
	let list = ui.display_list();
	let mut clips: Vec<Rect> = Vec::new();
	let mut found = Vec::new();
	for item in list.items() {
		match item {
			Item::PushClip(shape) => clips.push(shape.bounding_box()),
			Item::PopClip => {
				clips.pop();
			}
			Item::Glyphs(run) if !run.glyphs.is_empty() => {
				let left = run.origin.x
					+ f64::from(run.glyphs.iter().map(|g| g.x).fold(f32::MAX, f32::min));
				let right = run.origin.x
					+ f64::from(run.glyphs.iter().map(|g| g.x).fold(f32::MIN, f32::max));
				let y = run.origin.y;
				let mut within = vec![("the window", window)];
				for clip in &clips {
					if clip.y0 - 1.0 <= y && y <= clip.y1 + 1.0 {
						within.push(("a clip", *clip));
					}
				}
				// The smallest labelled box that holds the run's start.
				let owner = boxes
					.iter()
					.filter(|(_, rect)| {
						rect.x0 - 1.0 <= left
							&& left <= rect.x1 + 1.0
							&& rect.y0 - 1.0 <= y && y <= rect.y1 + 1.0
					})
					.min_by(|a, b| {
						(a.1.width() * a.1.height()).total_cmp(&(b.1.width() * b.1.height()))
					});
				if let Some((name, rect)) = owner {
					within.push(("its control", *rect));
					for (what, rect) in within {
						if left < rect.x0 - 1.0 || right > rect.x1 + 1.0 {
							found.push(format!(
								"text at {left:.0}..{right:.0} (y {y:.0}) spills past {what} {:.0}..{:.0} ({name})",
								rect.x0, rect.x1
							));
						}
					}
				} else {
					for (what, rect) in within {
						if left < rect.x0 - 1.0 || right > rect.x1 + 1.0 {
							found.push(format!(
								"text at {left:.0}..{right:.0} (y {y:.0}) spills past {what} {:.0}..{:.0}",
								rect.x0, rect.x1
							));
						}
					}
				}
			}
			_ => {}
		}
	}
	found.sort();
	found.dedup();
	found
}

/// The names of the interactive nodes in the tree that have no name: a button, box, field, drop-down, link, tab, menu
/// item or picture a screen reader would meet as "unlabelled".
pub fn unnamed_interactive<A: App>(ui: &mut Harness<A>) -> Vec<String> {
	use accesskit::Role::{
		Button, CheckBox, ComboBox, Image, Link, MenuItem, RadioButton, Slider, SpinButton, Switch,
		Tab, TextInput,
	};
	let update = ui.runtime().accessibility();
	update
		.nodes
		.iter()
		.filter(|(_, node)| {
			matches!(
				node.role(),
				Button
					| CheckBox | ComboBox
					| Image | Link | MenuItem
					| RadioButton | Slider
					| SpinButton | Switch
					| Tab | TextInput
			)
		})
		.filter(|(_, node)| {
			node.label().is_none_or(|label| label.trim().is_empty())
				&& node.value().is_none_or(|value| value.trim().is_empty())
		})
		.map(|(id, node)| format!("{:?} (node {})", node.role(), id.0))
		.collect()
}

/// Sets the system's text scale (1.5 for 150%) as the shell would tell a window, and lays the window out again.
pub fn text_scale<A: App>(ui: &mut Harness<A>, scale: f32) {
	use lintel_core::appearance::Appearance;
	use lintel_core::event::Event;
	ui.event(Event::Appearance(Appearance {
		text_scale: scale,
		..Appearance::default()
	}));
	ui.pump();
}

/// Steps the app (its backend thread, the job pipeline and the pools post messages the runtime takes on each step) until
/// `done` holds. It yields between steps and never sleeps; it panics with `what` after 60 seconds.
pub fn until(ui: &mut Harness<Platen>, what: &str, done: impl Fn(&Platen) -> bool) {
	let end = std::time::Instant::now() + std::time::Duration::from_secs(60);
	loop {
		ui.step();
		if done(ui.app()) {
			return;
		}
		assert!(std::time::Instant::now() < end, "{what}");
		std::thread::yield_now();
	}
}
