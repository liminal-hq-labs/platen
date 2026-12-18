// The Platen binary: parses the command line, picks the theme and locale and runs the app on the shell.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The Platen binary. `--version` and `--help` answer without opening a window. `--locale TAG` picks a locale (`en-CA`,
//! `en-XA`, `ar-XB`), `--theme system|dark|light` picks a theme for this run (Preferences keeps the usual one) and `--detail basic|advanced` the depth of detail.
//! `PLATEN_RENDERER=auto|cpu|gpu` picks the renderer (auto: the GPU when a hardware adapter works, else the CPU) and
//! `PLATEN_TIMING=1` prints how long the window took to be ready.

#[cfg(all(feature = "drive", not(debug_assertions)))]
compile_error!("the `drive` feature is for debug builds only: it must never ship in a release");

use std::process::ExitCode;

use lintel_shell::app::ShellOptions;
use lintel_shell::window::WindowConfig;
use lintel_tokens::Theme;
use platen_app::i18n::{self, keys};
use platen_app::layout::{DEFAULT_SIZE, MIN_SIZE};
use platen_app::msg::Detail;
use platen_app::theme::{self, ThemeChoice};
use platen_app::{Platen, ShellText};

const NAME: &str = "platen";
/// The application id: the Wayland `app_id` and the X11 class, the desktop file's name without `.desktop`.
const APP_ID: &str = "hq.liminal.Platen";

fn usage() -> String {
	format!(
		"{NAME} {} — a scanning app for Linux, built on Lintel\n\n\
		 Usage: {NAME} [--locale TAG] [--theme system|dark|light] [--detail basic|advanced]\n\
		        {NAME} [--version | --help]\n",
		env!("CARGO_PKG_VERSION")
	)
}

struct Options {
	locale: Option<String>,
	theme: Option<ThemeChoice>,
	detail: Option<Detail>,
}

fn parse(args: impl Iterator<Item = String>) -> Result<Option<Options>, String> {
	let mut options = Options {
		locale: None,
		theme: None,
		detail: None,
	};
	let mut args = args;
	while let Some(arg) = args.next() {
		let mut value = |name: &str| args.next().ok_or_else(|| format!("{name} needs a value"));
		match arg.as_str() {
			"-V" | "--version" => {
				println!("{NAME} {}", env!("CARGO_PKG_VERSION"));
				return Ok(None);
			}
			"-h" | "--help" => {
				print!("{}", usage());
				return Ok(None);
			}
			"--locale" => options.locale = Some(value("--locale")?),
			"--theme" => {
				options.theme = Some(match value("--theme")?.as_str() {
					"system" => ThemeChoice::System,
					"dark" => ThemeChoice::Dark,
					"light" => ThemeChoice::Light,
					other => {
						return Err(format!(
							"{other:?} is not a theme; use system, dark or light"
						));
					}
				});
			}
			"--detail" => {
				options.detail = Some(match value("--detail")?.as_str() {
					"basic" => Detail::Basic,
					"advanced" => Detail::Advanced,
					other => {
						return Err(format!("{other:?} is not a detail; use basic or advanced"));
					}
				});
			}
			other => return Err(format!("unknown argument {other:?}")),
		}
	}
	Ok(Some(options))
}

fn main() -> ExitCode {
	let started = std::time::Instant::now();
	let options = match parse(std::env::args().skip(1)) {
		Ok(Some(options)) => options,
		Ok(None) => return ExitCode::SUCCESS,
		Err(error) => {
			eprintln!("{NAME}: {error}\n\n{}", usage());
			return ExitCode::from(2);
		}
	};
	match std::env::var("PLATEN_RENDERER") {
		Ok(value) if !value.trim().is_empty() => match value.trim().to_ascii_lowercase().as_str() {
			word @ ("auto" | "cpu" | "gpu") => lintel_shell::render::set_renderer_flag(word),
			other => {
				eprintln!(
					"{NAME}: PLATEN_RENDERER={other:?} is not a renderer; use auto, cpu or gpu"
				);
				return ExitCode::from(2);
			}
		},
		_ => {}
	}
	if let Some(tag) = &options.locale {
		i18n::set_locale(tag);
		let _ = lintel_i18n::set_locale(tag);
	}
	// The mock backend until WP-PLT-9 brings SANE: three devices, no hardware (PLT-4). Settings are kept per scanner under
	// the config folder, and `PLATEN_CONFIG_DIR` points them elsewhere (evidence runs use a throwaway folder).
	let config = std::env::var_os("PLATEN_CONFIG_DIR")
		.map(std::path::PathBuf::from)
		.or_else(platen_app::settings::persist::default_config_dir);
	// The mock's cable and busy flag are shared with the app so a driven scenario can unplug a scanner (PLT-172).
	let control = platen_backend::MockControl::new();
	let mock_control = control.clone();
	let mut app = Platen::new()
		.with_date(platen_app::settings::naming::today())
		.with_mock_control(control)
		.with_backend_factory(move || mock(mock_control));
	if let Some(dir) = config {
		app = app.with_config_dir(dir);
	}
	// The preferences' theme is in force once the config folder is read; `--theme` overrides it for this run.
	if let Some(choice) = options.theme {
		app = app.with_theme_choice(choice);
	}
	if let Some(detail) = options.detail {
		app = app.with_detail(detail);
	}
	// The first frame's theme: the choice, and for "Follow the system" the desktop's scheme as read now, so a light desktop
	// does not open dark for a moment before the shell reports it.
	let theme = match Theme::load(theme::resolved(app.theme_choice(), desktop_scheme())) {
		Ok(theme) => theme,
		Err(error) => {
			eprintln!("{NAME}: {error}");
			return ExitCode::FAILURE;
		}
	};
	let shell_slot = app.shell_slot();
	let timing = std::env::var_os("PLATEN_TIMING").is_some_and(|value| value != "0");
	let shell_options = ShellOptions {
		window: WindowConfig {
			title: i18n::s(keys::PLATEN_APP_TITLE),
			app_id: APP_ID.to_string(),
			icon: platen_app::view::icon::window_icon(),
			size: DEFAULT_SIZE,
			min_size: MIN_SIZE,
			frame_stats: std::env::var_os("PLATEN_FRAME_STATS").is_some_and(|value| value != "0"),
			..WindowConfig::default()
		},
		theme,
		on_ready: Some(Box::new(move |proxy| {
			let _ = shell_slot.set(proxy);
			if timing {
				eprintln!("{NAME}: window ready after {:?}", started.elapsed());
			}
		})),
		#[cfg(feature = "drive")]
		drive: Some(Box::new(platen_app::drive::actions())),
	};
	match lintel_shell::run(app, ShellText::new(), shell_options) {
		Ok(()) => ExitCode::SUCCESS,
		Err(error) => {
			eprintln!("{NAME}: {error:?}");
			ExitCode::FAILURE
		}
	}
}

/// The colour scheme the desktop reports, where Lintel can read it.
fn desktop_scheme() -> Option<lintel_tokens::Scheme> {
	#[cfg(target_os = "linux")]
	{
		lintel_shell::linux::appearance::read_full().scheme
	}
	#[cfg(not(target_os = "linux"))]
	{
		None
	}
}

/// The mock backend. `PLATEN_MOCK_SLOW_MS` makes every row take that many milliseconds, so a preview can be looked at
/// while it fills in (evidence runs use it).
fn mock(control: platen_backend::MockControl) -> Box<dyn platen_backend::Backend> {
	use platen_backend::{Fault, MOCK_FILM, MOCK_FLATBED, MOCK_OFFICE, MockBackend};
	let mut backend = MockBackend::new().with_control(control);
	if let Some(ms) = std::env::var("PLATEN_MOCK_SLOW_MS")
		.ok()
		.and_then(|value| value.trim().parse::<u64>().ok())
	{
		for device in [MOCK_FLATBED, MOCK_OFFICE, MOCK_FILM] {
			backend = backend.with_fault(
				device,
				Fault::SlowRows(std::time::Duration::from_millis(ms)),
			);
		}
	}
	Box::new(backend)
}
