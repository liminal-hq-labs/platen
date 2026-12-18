// The Platen binary: parses the command line, picks the theme and locale and runs the app on the shell.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The Platen binary. `--version` and `--help` answer without opening a window. `--locale TAG` picks a locale (`en-CA`,
//! `en-XA`, `ar-XB`), `--theme system|light|charcoal|dark|afterglow|classic` picks a theme for this run (Preferences keeps the usual one) and `--detail basic|advanced` the depth of detail.
//! `PLATEN_RENDERER=auto|cpu|gpu` picks the renderer (auto: the GPU when a hardware adapter works, else the CPU) and
//! `PLATEN_TIMING=1` prints how long the window took to be ready. `PLATEN_BACKEND=mock|sane|auto` (or `--backend`, which wins)
//! picks the scanners: the mock's, SANE's, or SANE when libsane loads and the mock's otherwise (the default, PLT-190).

#[cfg(all(feature = "drive", not(debug_assertions)))]
compile_error!("the `drive` feature is for debug builds only: it must never ship in a release");

use std::process::ExitCode;

use lintel_shell::app::ShellOptions;
use lintel_shell::window::WindowConfig;
use platen_app::backend::{self as scanning, Choice};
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
		 Usage: {NAME} [--locale TAG] [--theme system|light|charcoal|dark|afterglow|classic] [--detail basic|advanced]\n\
		        {NAME} [--backend mock|sane|auto]   (or PLATEN_BACKEND; default auto)\n\
		        {NAME} [--version | --help]\n",
		env!("CARGO_PKG_VERSION")
	)
}

struct Options {
	locale: Option<String>,
	theme: Option<ThemeChoice>,
	detail: Option<Detail>,
	backend: Option<Choice>,
}

fn parse(args: impl Iterator<Item = String>) -> Result<Option<Options>, String> {
	let mut options = Options {
		locale: None,
		theme: None,
		detail: None,
		backend: None,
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
					"light" => ThemeChoice::Light,
					"charcoal" => ThemeChoice::Charcoal,
					"dark" => ThemeChoice::Dark,
					"afterglow" => ThemeChoice::Afterglow,
					"classic" => ThemeChoice::Classic,
					other => {
						return Err(format!(
							"{other:?} is not a theme; use system, light, charcoal, dark, afterglow or classic"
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
			"--backend" => options.backend = Some(Choice::parse(&value("--backend")?)?),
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
	// Settings are kept per scanner under the config folder, and `PLATEN_CONFIG_DIR` points them elsewhere (evidence runs
	// use a throwaway folder).
	let config = std::env::var_os("PLATEN_CONFIG_DIR")
		.map(std::path::PathBuf::from)
		.or_else(platen_app::settings::persist::default_config_dir);
	// Which scanners: the flag, else `PLATEN_BACKEND`, else auto (PLT-190).
	let choice = match options.backend {
		Some(choice) => choice,
		None => match std::env::var("PLATEN_BACKEND") {
			Ok(value) => match Choice::parse(&value) {
				Ok(choice) => choice,
				Err(error) => {
					eprintln!("{NAME}: PLATEN_BACKEND: {error}");
					return ExitCode::from(2);
				}
			},
			Err(_) => Choice::Auto,
		},
	};
	let kind = scanning::resolve(choice, platen_sane::SaneBackend::library_present);
	if let scanning::Kind::Mock { demo: true } = kind {
		eprintln!("{NAME}: libsane is not installed: showing the demo scanners");
	}
	// The mock's cable and busy flag are shared with the app so a driven scenario can unplug a scanner (PLT-177).
	let control = platen_backend::MockControl::new();
	let mock_control = control.clone();
	let mut app = Platen::new()
		.with_clock(std::sync::Arc::new(platen_output::SystemClock))
		.with_mock_control(control)
		// A driven run records Open and Open folder and asks the desktop for nothing.
		.with_real_open(std::env::var_os("LINTEL_DRIVE").is_none())
		.with_demo_scanners(kind == scanning::Kind::Mock { demo: true });
	// The backend is built on the task that starts the thread but does nothing there: `SaneBackend` loads libsane and
	// calls `sane_init` on its first `discover`, which runs on the backend thread, so every SANE call is made there (PLT-6).
	app = match kind {
		scanning::Kind::Sane => {
			app.with_backend_factory(|| Box::new(platen_sane::SaneBackend::new()))
		}
		scanning::Kind::Mock { .. } => app.with_backend_factory(move || mock(mock_control)),
	};
	// `PLATEN_DATE=YYYY-MM-DD` stops the clock at noon that day so evidence and goldens repeat (PLT-24).
	if let Some(date) = std::env::var("PLATEN_DATE")
		.ok()
		.filter(|date| !date.trim().is_empty())
	{
		app = app.with_date(date);
	}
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
	let desktop = desktop_scheme();
	// A colour override that breaks the minimum contrast on that theme is reported here and in Preferences, and the window
	// starts without it (WP-PLT-27).
	if let Some(problem) = app.verify_override(desktop) {
		eprintln!("{}", theme::stderr_line(&problem));
	} else if let Some(problem) = app.override_state().error.as_deref() {
		eprintln!("{}", theme::stderr_line(problem));
	}
	let theme = match app
		.override_state()
		.theme(theme::resolved(app.theme_choice(), desktop))
	{
		Ok(theme) => theme,
		Err(error) => {
			eprintln!("{NAME}: {error}");
			return ExitCode::FAILURE;
		}
	};
	let theme_override = app.theme_override().cloned();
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
		// Only "Follow the system" follows the desktop from the start; a fixed choice names its theme. The colour override is
		// the one `theme-override.toml` held, when it read and passed the contrast gate.
		follow_system_theme: theme::follows_system(app.theme_choice()),
		theme_override,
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
