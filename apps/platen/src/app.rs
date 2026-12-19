// The app's model, its update and its view entry.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! [`Platen`] is the app: the model, `update` and the `App` hooks. The view is in [`crate::view`]. The settings column's values
//! and rules are in [`crate::settings`]; the scanner is behind a [`BackendThread`] started on the first frame (PLT-6), whose
//! events come back as messages. Nothing here names a scanner.

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use lintel_core::app::App;
use lintel_core::appearance::Appearance;
use lintel_core::element::Element;
use lintel_core::task::{Command, Task};
use lintel_i18n::UiText;
use lintel_shell::proxy::ShellProxy;
use lintel_widgets::menu_model::MenuState;
use platen_backend::{
	Backend, BackendCommand, BackendEvent, BackendThread, DeviceInfo, DeviceKind, MockControl,
};
use platen_core::{DeviceId, OptionId, OptionKind, OptionValue};

use crate::backend::{self, Factory, State};
use crate::dialogs::preferences::PreferencesDialog;
use crate::i18n::{keys, ui};
use crate::job::JobState;
use crate::job::route::Router;
use crate::layout::{self, Layout};
use crate::msg::{Detail, MockAction, Msg, NumberField, Pane, Pick, Section, View};
use crate::preview::{FormEdit, PreviewState};
use crate::render::{AdjustMsg, AdjustTarget};
use crate::scanner::{chooser, states};
use crate::settings::output::{SharedClock, SharedFs};
use crate::settings::persist::{self, Problem};
use crate::settings::prefs::{self, Preferences};
use crate::settings::{Form, Notice, Scope, Units};
use crate::theme::{self, ThemeChoice};
use lintel_widgets::toast::{ToastId, ToastQueue};

/// The detail the window opens in. Advanced is the owner's daily mode (PLT-31), and there is no settings file to remember
/// the choice yet (WP-PLT-20), so Advanced is the default until there is. One line to swap.
pub const DEFAULT_DETAIL: Detail = Detail::Advanced;

/// The Platen window's model.
pub struct Platen {
	pub(crate) form: Form,
	pub(crate) devices: Vec<DeviceInfo>,
	pub(crate) device: Option<usize>,
	pub(crate) state: State,
	pub(crate) detail: Detail,
	pub(crate) view: View,
	pub(crate) pane: Pane,
	pub(crate) sections: [bool; 5],
	/// Whether the Corrections fold is open when the person has chosen; `None` follows the window's height.
	pub(crate) corrections: Option<bool>,
	pub(crate) picks: [usize; Pick::COUNT],
	pub(crate) open_pick: Option<Pick>,
	/// Whether the tool strip's overflow list is open (PLT-420).
	pub(crate) strip_open: bool,
	pub(crate) open_option: Option<OptionId>,
	pub(crate) width: f32,
	pub(crate) height: f32,
	pub(crate) menus: MenuState,
	pub(crate) choice: ThemeChoice,
	/// The colour override from `theme-override.toml` and what became of it (WP-PLT-27).
	pub(crate) over: theme::OverrideState,
	pub(crate) prefs: Preferences,
	/// The saved presets, which one is applied and how it fitted (WP-PLT-20).
	pub(crate) presets: crate::presets::PresetState,
	pub(crate) shell: Arc<OnceLock<Arc<ShellProxy>>>,
	pub(crate) appearance: Appearance,
	pub(crate) preview: PreviewState,
	pub(crate) toasts: ToastQueue<Msg>,
	pub(crate) undo_toast: Option<ToastId>,
	pub(crate) thread: Option<BackendThread>,
	/// The scanner that was open and is gone (unplugged, or missing from the list), by id and name, while it is missed.
	pub(crate) lost: Option<(DeviceId, String)>,
	/// The id of the scanner whose capabilities the form holds, so a different one starts a fresh preview.
	opened_id: Option<DeviceId>,
	/// What the Choose Scanner dialog reads; kept current while the model changes.
	pub(crate) snapshot: chooser::Shared,
	mock: Option<MockControl>,
	factory: Option<Factory>,
	pub(crate) config_dir: Option<PathBuf>,
	/// `auto` found no libsane and the scanners are the mock's, so the status bar says so (PLT-190).
	pub(crate) demo: bool,
	/// How many more times a reload may send saved option values to the scanner (PLT-193).
	resync: u8,
	pub(crate) quit: bool,
	/// The scan job: its stage, progress, results and problems (WP-PLT-12).
	pub(crate) job: JobState,
	/// The disk the job writes to and checks (injected so tests break it).
	pub(crate) fs: SharedFs,
	/// Where "now" comes from for names and metadata.
	pub(crate) clock: SharedClock,
	/// The person's folders, for the default destination and `~`.
	pub(crate) dirs: platen_output::UserDirs,
	/// Where the backend's rows go while a scan job runs (PLT-430): to the pipeline, past the UI thread.
	pub(crate) router: Router,
	/// The one thread a scan job runs on: a job holds it for minutes, so it must not take one of the shared pool's (PLT-432).
	pub(crate) job_pool: lintel_core::exec::Pool,
	/// Quit was confirmed while a job ran: the app quits when the job reports, or when the grace runs out (PLT-436).
	pub(crate) quitting: bool,
	/// The question "stop scanning and quit?" is open.
	pub(crate) quit_asking: bool,
	/// Bytes of scanner rows that reached `update` (a preview's, or none while a scan runs: PLT-430). For `platen.state` and tests.
	pub(crate) row_bytes_seen: u64,
	/// A detection starts and never answers, so a window can be looked at while one is under way (tests and goldens).
	pub(crate) detect_held: bool,
	/// A search for scanners is under way, so another Refresh does nothing (PLT-402).
	discovering: bool,
	/// The render worker and each selection's adjusted pictures (WP-PLT-16).
	pub(crate) render: crate::render::RenderState,
	/// How long the scanner being opened has been waited for (PLT-413).
	pub(crate) opening: crate::scanner::states::OpeningWait,
	/// Whether Open and Open folder ask the desktop to open anything (off in tests and driven runs).
	pub(crate) open_real: bool,
	/// A page larger than this many bytes is confirmed first (1 GiB; tests lower it).
	pub(crate) large_limit: u64,
	/// Where a feeder job's encoded pages wait until the file is written (a file next to the destination).
	pub(crate) spill: crate::job::feeder::SpillMaker,
}

impl Default for Platen {
	fn default() -> Self {
		Platen::new()
	}
}

impl Platen {
	/// The window as it opens: no scanner yet, the Output settings live. Nothing is read from or written to disk until
	/// [`Platen::with_config_dir`], so a test never touches the person's settings.
	pub fn new() -> Platen {
		let mut picks = [0; Pick::COUNT];
		picks[Pick::Sensitivity as usize] = 1;
		Platen {
			form: Form::new(),
			devices: Vec::new(),
			device: None,
			state: State::None,
			detail: DEFAULT_DETAIL,
			view: View::Glass,
			pane: Pane::Settings,
			sections: [true, true, false, true, true],
			corrections: None,
			picks,
			open_pick: None,
			strip_open: false,
			open_option: None,
			width: layout::DEFAULT_SIZE.0 as f32,
			height: layout::DEFAULT_SIZE.1 as f32,
			menus: MenuState::default(),
			choice: ThemeChoice::System,
			over: theme::OverrideState::default(),
			prefs: Preferences::default(),
			presets: crate::presets::PresetState::default(),
			shell: Arc::new(OnceLock::new()),
			appearance: Appearance::default(),
			preview: PreviewState::default(),
			toasts: ToastQueue::new(),
			undo_toast: None,
			thread: None,
			lost: None,
			opened_id: None,
			snapshot: chooser::Shared::default(),
			mock: None,
			factory: None,
			config_dir: None,
			demo: false,
			resync: 0,
			quit: false,
			job: JobState::default(),
			fs: Arc::new(platen_output::RealFs),
			clock: Arc::new(platen_output::FixedClock(
				platen_output::LocalDateTime::new(2026, 12, 12, 12, 0, 0),
			)),
			dirs: platen_output::UserDirs::system(),
			router: Router::new(),
			job_pool: lintel_core::exec::Pool::new("platen-job", crate::job::JOB_THREADS),
			quitting: false,
			quit_asking: false,
			row_bytes_seen: 0,
			detect_held: false,
			discovering: false,
			render: crate::render::RenderState::default(),
			opening: crate::scanner::states::OpeningWait::default(),
			open_real: false,
			large_limit: crate::job::LARGE_PAGE_BYTES,
			spill: crate::job::feeder::file_spill(),
		}
	}

	/// A feeder job's pages wait in memory: for a test whose disk is `MemFs`.
	#[must_use]
	pub fn with_memory_spill(mut self) -> Platen {
		self.spill = crate::job::feeder::memory_spill();
		self
	}

	/// The window opens in `detail`.
	#[must_use]
	pub fn with_detail(mut self, detail: Detail) -> Platen {
		self.detail = detail;
		self
	}

	/// The window opens with `choice` of theme.
	#[must_use]
	pub fn with_theme_choice(mut self, choice: ThemeChoice) -> Platen {
		self.choice = choice;
		self
	}

	/// The window's height, which the toolkit does not report to an app: the compact rules read it, and the tests set it.
	#[must_use]
	pub fn with_height(mut self, height: f32) -> Platen {
		self.height = height;
		self
	}

	/// Keeps each scanner's settings under `dir` (`scanners/<slug>.toml`), remembers the scanner used last and keeps the
	/// preferences (`preferences.toml`), which are read now: the theme, the default folder, the units and the format.
	#[must_use]
	pub fn with_config_dir(mut self, dir: PathBuf) -> Platen {
		let (prefs, problem) = prefs::load(&dir);
		if problem.is_some() {
			self.form.notice = Some(Notice::SavedNotRead);
		}
		self.choice = prefs.theme;
		self.over = theme::OverrideState::read(&dir);
		prefs.apply(&mut self.form);
		self.prefs = prefs;
		self.config_dir = Some(dir);
		self.load_presets();
		self
	}

	/// The place the shell hands its proxy to once the window exists, so the app can open dialog windows. An app in a test
	/// never fills it, and Preferences then does nothing.
	pub fn shell_slot(&self) -> Arc<OnceLock<Arc<ShellProxy>>> {
		Arc::clone(&self.shell)
	}

	/// The preferences in force.
	pub fn preferences(&self) -> &Preferences {
		&self.prefs
	}

	/// The date the next file name carries: the clock stands still at noon on that day (`YYYY-MM-DD`), so names repeat in
	/// tests and evidence runs. Without it the clock is fixed at 2026-12-12 until [`Platen::with_clock`] gives it the
	/// system's (the binary does).
	#[must_use]
	pub fn with_date(mut self, date: String) -> Platen {
		let parts: Vec<i32> = date.split('-').filter_map(|p| p.parse().ok()).collect();
		if let [year, month, day] = parts[..] {
			self.clock = Arc::new(platen_output::FixedClock(
				platen_output::LocalDateTime::new(year, month as u8, day as u8, 12, 0, 0),
			));
		}
		self.form.date = date;
		self
	}

	/// The clock names and metadata read.
	#[must_use]
	pub fn with_clock(mut self, clock: SharedClock) -> Platen {
		self.clock = clock;
		self
	}

	/// The disk the scan job checks and writes (tests give a broken one).
	#[must_use]
	pub fn with_fs(mut self, fs: SharedFs) -> Platen {
		self.fs = fs;
		self
	}

	/// The person's folders: where the default destination is and what `~` means.
	#[must_use]
	pub fn with_dirs(mut self, dirs: platen_output::UserDirs) -> Platen {
		self.dirs = dirs;
		self
	}

	/// A detection starts (the window says so and Detect items waits) but no worker runs, so it never answers: for a test or a
	/// golden of the window while one is under way.
	#[must_use]
	pub fn with_detection_held(mut self, held: bool) -> Platen {
		self.detect_held = held;
		self
	}

	/// The render worker's state: each selection's pictures, generations and counters.
	pub fn render_state(&self) -> &crate::render::RenderState {
		&self.render
	}

	/// The size of a page above which Scan asks first (1 GiB unless changed).
	#[must_use]
	pub fn with_large_scan_limit(mut self, bytes: u64) -> Platen {
		self.large_limit = bytes;
		self
	}

	/// Whether Open and Open folder ask the desktop (`xdg-open`) to open anything.
	#[must_use]
	pub fn with_real_open(mut self, real: bool) -> Platen {
		self.open_real = real;
		self
	}

	/// Whether the locale's paper is Letter (it comes first in Size and is the Document default) or A4.
	#[must_use]
	pub fn with_letter_paper(mut self, letter: bool) -> Platen {
		self.form.letter_first = letter;
		self
	}

	/// The backend starts on the first frame, built by `factory` on its own thread.
	#[must_use]
	pub fn with_backend_factory(
		mut self,
		factory: impl FnOnce() -> Box<dyn Backend> + Send + 'static,
	) -> Platen {
		self.factory = Some(Box::new(factory));
		// The first search is as good as under way: until the thread is up the window says so, not "No scanner was found".
		self.state = State::Searching;
		self
	}

	/// Lets the app pull the mock's cable and mark it busy (`Msg::Mock`): the handle the mock backend was built with.
	#[must_use]
	pub fn with_mock_control(mut self, control: MockControl) -> Platen {
		self.mock = Some(control);
		self
	}

	/// The scanners are the mock's because the scanning system is not installed: the status bar says so (PLT-190).
	#[must_use]
	pub fn with_demo_scanners(mut self, demo: bool) -> Platen {
		self.demo = demo;
		self
	}

	/// Uses an already started backend thread (tests start one over a channel and feed its events back).
	#[must_use]
	pub fn with_backend_thread(mut self, thread: BackendThread) -> Platen {
		self.thread = Some(thread);
		self
	}

	/// Opens device `id` of `backend` now, on the calling thread, as the first scanner (tests and evidence use this to get a
	/// column with no waiting). No thread is started, so commands to the scanner go nowhere: a source change does not
	/// reload. Use [`Platen::with_backend_thread`] for the whole flow.
	#[must_use]
	pub fn with_scanner(mut self, backend: &mut dyn Backend, id: &str) -> Platen {
		if let Ok(devices) = backend.discover() {
			self.devices = devices
				.into_iter()
				.filter(|d| d.kind == DeviceKind::Scanner)
				.collect();
		}
		self.device = self.devices.iter().position(|d| d.id.0 == id);
		if let Some(index) = self.device
			&& let Ok(mut open) = backend.open(&self.devices[index].id)
			&& let Ok(caps) = open.capabilities()
		{
			self.opened(caps.normalised());
		}
		self
	}

	/// How many toasts are on screen.
	pub fn toast_count(&self) -> usize {
		self.toasts.len()
	}

	/// The detail now shown.
	pub fn detail(&self) -> Detail {
		self.detail
	}

	/// The form behind the column.
	pub fn form(&self) -> &Form {
		&self.form
	}

	/// What the Area and Adjustments sections are editing: the active selection (by position), else the default.
	pub fn scope(&self) -> Scope {
		let selections = self.preview.selections();
		selections
			.active_id()
			.and_then(|id| selections.position(id))
			.map_or(Scope::Default, Scope::Selection)
	}

	/// The scanners found, as the dropdown lists them.
	pub fn devices(&self) -> &[DeviceInfo] {
		&self.devices
	}

	/// How many scanners the Choose Scanner dialog would list right now.
	pub fn chooser_rows(&self) -> usize {
		self.snapshot
			.lock()
			.unwrap_or_else(std::sync::PoisonError::into_inner)
			.rows
			.len()
	}

	/// The scanner's state.
	pub fn state(&self) -> State {
		self.state
	}

	/// The tab the stacked layout shows.
	pub fn pane(&self) -> Pane {
		self.pane
	}

	/// The system's text scale, 1.0 and up: a smaller one changes nothing in the layout.
	pub fn text_scale(&self) -> f32 {
		self.appearance.clamped_text_scale().max(1.0)
	}

	/// The window's width in units of the text: its logical width divided by the text scale. The layout rules are written for
	/// text at 100%, so at 200% a 1120 px window is laid out as one 560 px wide (PLT-343).
	pub fn effective_width(&self) -> f32 {
		self.width / self.text_scale()
	}

	/// The layout for the current width and text scale.
	pub fn layout(&self) -> Layout {
		Layout::for_width(self.effective_width())
	}

	/// The settings column's width in logical pixels, grown with the text so its controls keep their room, or `None` when it
	/// fills the window.
	pub fn column_px(&self) -> Option<f32> {
		self.layout()
			.column_width()
			.map(|width| width * self.text_scale())
	}

	/// The position chosen in dropdown `pick`.
	pub fn pick(&self, pick: Pick) -> usize {
		let form = &self.form;
		match pick {
			Pick::Scanner => self.device.unwrap_or(0),
			Pick::Source => form.source_entry(),
			Pick::Mode => form.mode_index(),
			Pick::Depth => form
				.depths()
				.iter()
				.position(|depth| *depth == form.settings.depth)
				.unwrap_or(0),
			Pick::Resolution => form.resolution_index(),
			Pick::Size => form.size_index(),
			Pick::Units => form.units.index(),
			Pick::Format => form.format.index(),
			Pick::Compression => form.compression,
			Pick::Digits => form.digits - 2,
			Pick::Recent => form.recent_index(),
			Pick::Preset => self.presets.selected(),
			Pick::Sensitivity | Pick::Zoom => self.picks[pick as usize],
			Pick::More => 0,
			Pick::Scope => match self.scope() {
				Scope::Default => 0,
				Scope::Selection(position) => position + 1,
			},
			Pick::Sharpen
			| Pick::PrintPattern
			| Pick::Dust
			| Pick::Backlight
			| Pick::Background
			| Pick::Text => pick
				.adjust_field()
				.map_or(0, |field| self.adjust_value(field) as usize),
		}
	}

	/// Whether the window is short enough that the header loses the preset row and the footer its summary line.
	pub fn compact(&self) -> bool {
		self.height / self.text_scale() < layout::COMPACT_BELOW
	}

	/// Whether `section` is open.
	pub fn is_open(&self, section: Section) -> bool {
		self.sections[section as usize]
	}

	/// Whether the Corrections fold of the Adjustments section is open: the person's choice, else open in a window at least
	/// 800 px high and folded under that (PLT-355).
	pub fn corrections_open(&self) -> bool {
		self.corrections
			.unwrap_or(self.height / self.text_scale() >= layout::CORRECTIONS_OPEN_FROM)
	}

	/// What the desktop last said about its appearance.
	pub fn appearance(&self) -> &Appearance {
		&self.appearance
	}

	/// The theme choice.
	pub fn theme_choice(&self) -> ThemeChoice {
		self.choice
	}

	/// Bytes of scanner rows that have reached `update`. A preview's rows do; a scan's go to the pipeline instead (PLT-430).
	pub fn row_bytes_seen(&self) -> u64 {
		self.row_bytes_seen
	}

	/// Whether the question "stop scanning and quit?" is open.
	pub fn quit_question(&self) -> bool {
		self.quit_asking
	}

	/// Whether Quit was chosen (the shell's own quit command is a task; tests read this).
	pub fn quit_requested(&self) -> bool {
		self.quit
	}

	/// The resolution in dpi.
	pub(crate) fn dpi(&self) -> u32 {
		self.form.settings.resolution
	}

	/// The whole glass in millimetres, width then height.
	pub(crate) fn glass_mm(&self) -> (f64, f64) {
		let glass = self.form.glass();
		(glass.width, glass.height)
	}

	/// The whole glass in pixels at the chosen resolution.
	pub(crate) fn glass_px(&self) -> (u32, u32) {
		self.form.glass_px()
	}

	/// The name of this window's instance: the open scanner. Platen has no documents, and one window per scanner is how a
	/// second window would be told apart. `None` before a scanner is open, and then the window's title falls back to the
	/// app's name (owner decision 42).
	pub fn instance_name(&self) -> Option<String> {
		self.device
			.and_then(|index| self.devices.get(index))
			.map(backend::display_name)
	}

	/// The scanner's name as shown, when one is open or was and is missed.
	pub fn scanner_name(&self) -> Option<String> {
		self.device
			.and_then(|index| self.devices.get(index))
			.map(backend::display_name)
			.or_else(|| self.lost.as_ref().map(|(_, name)| name.clone()))
	}

	/// Writes the scanner list and the open scanner into what the Choose Scanner dialog reads.
	fn publish(&self) {
		self.snapshot
			.lock()
			.unwrap_or_else(std::sync::PoisonError::into_inner)
			.set(&self.devices, self.device);
	}

	/// Opens the Choose Scanner dialog over this window. It tells the app what was chosen as `Msg::Choose`, and a Refresh as
	/// `Msg::Refresh`, through the proxy.
	fn open_chooser(&self) -> Task<Msg> {
		let Some(shell) = self.shell.get().cloned() else {
			return Task::none();
		};
		let Ok(theme) = self.theme_now() else {
			return Task::none();
		};
		self.publish();
		let shared = Arc::clone(&self.snapshot);
		Task::with_proxy(move |proxy| {
			use lintel_shell::dialog_window::{AnswerSlot, DialogWindow, open};
			use lintel_widgets::dialog::DialogAnswer;
			let window =
				DialogWindow::new(chooser::SIZE).focus_on(chooser::ChooserDialog::default_label());
			let slot = AnswerSlot::new(|_: DialogAnswer| {});
			let chosen = proxy.clone();
			let choose: chooser::ChooseSink = Arc::new(move |id| {
				chosen.send(Msg::Choose(id));
			});
			let refresh: chooser::RefreshSink = Arc::new(move || {
				proxy.send(Msg::Refresh);
			});
			open(
				&shell,
				window,
				theme,
				crate::text::ShellText::new,
				slot.clone(),
				DialogAnswer::Dismissed,
				move |_slot| {
					chooser::ChooserDialog::new(shared, crate::view::STYLE, choose, refresh)
				},
			);
			Msg::Noop
		})
	}

	/// What the person asked of the mock: ignored when the backend is not the mock.
	fn mock_action(&self, action: MockAction) {
		let Some(control) = &self.mock else {
			return;
		};
		match action {
			MockAction::Unplug(id) => control.unplug(&id),
			MockAction::Plug(id) => control.plug(&id),
			MockAction::Busy(id, busy) => control.set_busy(&id, busy),
			MockAction::Jam(id, pages) => control.jam_after(&id, pages),
			MockAction::ClearJam(id) => control.clear_jam(&id),
			MockAction::Load(id, sheets) => control.load_feeder(&id, sheets),
			MockAction::BlankBacks(id, on) => control.set_blank_backs(&id, on),
		}
	}

	/// The theme showing now, with the colour override when it passes the contrast gate (a dialog window is given this, as
	/// it has no override of its own).
	pub(crate) fn theme_now(&self) -> Result<lintel_tokens::Theme, lintel_tokens::TokenError> {
		self.over
			.theme(theme::resolved(self.choice, self.appearance.scheme))
	}

	/// The colour override in force, for the shell's options.
	pub fn theme_override(&self) -> Option<&lintel_tokens::ThemeOverride> {
		self.over.active.as_ref()
	}

	/// The override file's state, for Preferences and the drive interface.
	pub fn override_state(&self) -> &theme::OverrideState {
		&self.over
	}

	/// Checks the override against the theme the window opens with (`desktop` is the scheme as read at start). One that
	/// breaks contrast is dropped and the reason returned (and kept, for Preferences). Call it once after
	/// [`Platen::with_config_dir`].
	pub fn verify_override(&mut self, desktop: Option<lintel_tokens::Scheme>) -> Option<String> {
		self.over.verify(theme::resolved(self.choice, desktop))
	}

	/// The theme's request, for the runtime.
	fn theme_task(&self) -> Task<Msg> {
		Task::command(Command::set_theme(theme::request(self.choice)))
	}

	/// Sends commands to the scanner's thread, when there is one.
	pub(crate) fn send(&self, commands: Vec<BackendCommand>) {
		if let Some(thread) = &self.thread {
			for command in commands {
				thread.send(command);
			}
		}
	}

	/// The path of the open scanner's settings file.
	fn settings_path(&self) -> Option<PathBuf> {
		let dir = self.config_dir.as_ref()?;
		let info = self.devices.get(self.device?)?;
		Some(persist::file(dir, &persist::slug(info)))
	}

	/// Writes the preferences. A failure is not fatal: they stay in the window.
	fn save_prefs(&mut self) {
		if let Some(dir) = &self.config_dir
			&& prefs::save(dir, &self.prefs).is_err()
		{
			self.form.notice = Some(Notice::Problem);
		}
	}

	/// Opens the Preferences window over this one. It tells the app what changed as `Msg::Prefs`, through the proxy.
	fn open_preferences(&self) -> Task<Msg> {
		let Some(shell) = self.shell.get().cloned() else {
			return Task::none();
		};
		let Ok(theme) = self.theme_now() else {
			return Task::none();
		};
		let scale = self.text_scale();
		let prefs = self.prefs.clone();
		let names = self.presets.names();
		let (over, scheme) = (self.over.clone(), self.appearance.scheme);
		Task::with_proxy(move |proxy| {
			use lintel_shell::dialog_window::{AnswerSlot, DialogWindow, open};
			use lintel_widgets::dialog::DialogAnswer;
			let window = DialogWindow::new(crate::dialogs::scaled(
				crate::dialogs::preferences::SIZE,
				scale,
			))
			.focus_on(PreferencesDialog::first_focus_label());
			// Every change goes to the main window as it happens; closing says nothing more.
			let slot = AnswerSlot::new(|_: DialogAnswer| {});
			let reset_proxy = proxy.clone();
			let manage_proxy = proxy.clone();
			let sink: crate::dialogs::preferences::Sink = Arc::new(move |prefs| {
				proxy.send(Msg::Prefs(prefs));
			});
			let reset: crate::dialogs::preferences::ResetSink = Arc::new(move |outcome| {
				reset_proxy.send(Msg::OverrideReset(outcome));
			});
			let manage_proxy = manage_proxy;
			let manage: crate::dialogs::preferences::ManageSink = Arc::new(move || {
				manage_proxy.send(Msg::Preset(crate::presets::PresetMsg::OpenManage));
			});
			open(
				&shell,
				window,
				theme,
				crate::text::ShellText::new,
				slot.clone(),
				DialogAnswer::Dismissed,
				move |_slot| {
					PreferencesDialog::new(prefs, crate::view::STYLE, sink)
						.with_override(over, scheme, reset)
						.with_presets(names, manage)
				},
			);
			Msg::Noop
		})
	}

	/// Writes the open scanner's settings. A failure is not fatal: the values stay in the window.
	pub(crate) fn save(&mut self) {
		// The form belongs to the open scanner only while it is ready: between choosing another and its opening the form
		// still holds the old one's values, which must not land in the new one's file.
		if self.form.caps.is_none() || self.state != State::Ready {
			return;
		}
		if let Some(path) = self.settings_path()
			&& persist::save(&path, &self.form).is_err()
		{
			self.form.notice = Some(Notice::Problem);
		}
		self.save_last_used();
	}

	// ----- The scanner -------------------------------------------------------------------------------------------

	/// Opens device `index`: the thread closes any open one first.
	fn open_device(&mut self, index: usize) {
		let Some(info) = self.devices.get(index) else {
			return;
		};
		self.device = Some(index);
		self.lost = None;
		self.state = State::Opening;
		let id = info.id.clone();
		self.send(vec![BackendCommand::Open(id)]);
		self.publish();
	}

	/// Search again. A scanner that is ready stays ready while the list is read; one that is missed stays missed; with
	/// nothing open the window says it is searching.
	fn search(&mut self) {
		if !matches!(
			self.state,
			State::Ready | State::Opening | State::Lost | State::Searching
		) {
			self.state = State::Searching;
		}
		self.snapshot
			.lock()
			.unwrap_or_else(std::sync::PoisonError::into_inner)
			.begin_search();
		// A second Refresh while the first is still being answered would list the scanners twice (PLT-402).
		if self.thread.is_some() && !std::mem::replace(&mut self.discovering, true) {
			self.send(vec![BackendCommand::Discover]);
		}
	}

	/// The scanner stopped being usable: its settings leave the form until it is open again.
	fn unusable(&mut self, state: State) {
		self.state = state;
		self.form.caps = None;
		self.preview.reset_for_scanner();
	}

	/// The scanners were listed. Keeps the open one when it is still there; a missed one that is back is opened again; an
	/// open one that is gone is lost; otherwise opens the last one used, else the first.
	fn devices_found(&mut self, found: Vec<DeviceInfo>) {
		let open = self
			.device
			.and_then(|i| self.devices.get(i))
			.map(|d| (d.id.clone(), backend::display_name(d)));
		self.devices = found
			.into_iter()
			.filter(|device| device.kind == DeviceKind::Scanner)
			.collect();
		let wanted = open
			.as_ref()
			.map(|(id, _)| id)
			.or(self.lost.as_ref().map(|(id, _)| id));
		let back = wanted.and_then(|id| self.devices.iter().position(|d| d.id == *id));
		match (open, back) {
			// Still there.
			(Some(_), Some(index)) => {
				self.device = Some(index);
				if self.state == State::Searching {
					self.state = State::Ready;
				}
				self.publish();
				return;
			}
			// Gone while in use.
			(Some((id, name)), None) => {
				self.device = None;
				self.lost = Some((id, name));
				self.unusable(State::Lost);
				self.send(vec![BackendCommand::Close]);
				self.publish();
				return;
			}
			_ => {}
		}
		if self.lost.is_some() {
			match back {
				// The missed scanner is back: open it again.
				Some(index) => self.open_device(index),
				// Still missed.
				None => self.publish(),
			}
			return;
		}
		if self.devices.is_empty() {
			self.device = None;
			self.unusable(State::None);
			self.publish();
			return;
		}
		let last = self.config_dir.as_deref().and_then(persist::read_last);
		let index = last
			.and_then(|slug| self.devices.iter().position(|d| persist::slug(d) == slug))
			.unwrap_or(0);
		self.open_device(index);
	}

	/// A scanner opened: its settings are the saved ones, fitted to it, else Platen's defaults.
	fn opened(&mut self, caps: platen_core::Capabilities) {
		self.state = State::Ready;
		self.lost = None;
		let id = self
			.device
			.and_then(|i| self.devices.get(i))
			.map(|d| d.id.clone());
		if id != self.opened_id {
			self.preview.reset_for_scanner();
			self.opened_id = id;
		}
		self.form.notice = None;
		self.presets.applied = None;
		self.presets.note = None;
		self.form.open(caps);
		if let Some(path) = self.settings_path() {
			match persist::load(&path) {
				Ok(saved) => {
					if saved.apply(&mut self.form) {
						self.form.notice = Some(Notice::SavedAdjusted);
					}
				}
				Err(Problem::Missing) => self.start_from_last_used(),
				Err(Problem::SetAside(_)) => self.form.notice = Some(Notice::SavedNotRead),
				Err(Problem::Io(_)) => self.form.notice = Some(Notice::Problem),
			}
		}
		let mut sync = self.form.sync_commands();
		sync.extend(self.form.option_sync_commands());
		self.resync = 3;
		self.send(sync);
		if let (Some(dir), Some(info)) = (
			&self.config_dir,
			self.device.and_then(|i| self.devices.get(i)),
		) {
			let _ = persist::write_last(dir, &persist::slug(info));
		}
	}

	/// What the backend thread said.
	fn backend_event(&mut self, event: BackendEvent) {
		if let BackendEvent::Rows { data, .. } = &event {
			self.row_bytes_seen += data.len() as u64;
		}
		if matches!(event, BackendEvent::Devices(_) | BackendEvent::Failed(_)) {
			self.discovering = false;
		}
		let Some(event) = self.job_backend_event(event) else {
			return;
		};
		if self.preview_event(&event) {
			return;
		}
		match event {
			BackendEvent::Devices(list) => self.devices_found(list),
			BackendEvent::Opened(caps) => self.opened(caps),
			BackendEvent::Capabilities(caps) => {
				self.form.reload(caps);
				// A reload may have switched on options the person had set (a saved `enable-test-options` or a mode that
				// unlocks others): hand them over, a few times at most so a scanner that rounds a value cannot loop (PLT-193).
				if self.resync > 0 {
					let more = self.form.option_sync_commands();
					if !more.is_empty() {
						self.resync -= 1;
						self.send(more);
					}
				}
				self.save();
			}
			BackendEvent::OptionSet { option, outcome } => {
				if let Some(rounded) = outcome.rounded {
					self.form.option_rounded(&option, rounded);
					self.save();
				}
			}
			BackendEvent::Failed(error) => {
				let (notice, state) = backend::explain(&error, self.state);
				match state {
					// The panel says it; the header's notice would say it twice.
					Some(state) => {
						self.form.notice = None;
						self.unusable(state);
					}
					// A failed preview has its own panel in the pane; a line in the column would say it twice (P24).
					None if self.preview.phase() == crate::preview::Phase::Failed => {}
					None => self.form.notice = Some(notice),
				}
			}
			BackendEvent::Closed => {
				if self.state == State::Ready {
					self.state = State::None;
				}
				self.form.caps = None;
			}
			// Scans are a later package (WP-PLT-12).
			_ => {}
		}
	}

	// ----- Edits -------------------------------------------------------------------------------------------------

	/// A number typed into a field: kept as typed, and applied when it reads as a number the control can take.
	fn number(&mut self, field: NumberField, text: String) {
		let key = field.key();
		let parsed = text
			.trim()
			.replace(',', ".")
			.parse::<f64>()
			.ok()
			.filter(|v| v.is_finite());
		if let Some(value) = parsed {
			match &field {
				NumberField::Area(area) => self.form.set_area(*area, value),
				NumberField::Resolution => self.form.set_resolution(value.max(1.0).round() as u32),
				NumberField::Quality => {
					self.form.set_quality(value.clamp(1.0, 100.0).round() as u8)
				}
				NumberField::Counter => {
					self.form.counter = value.clamp(1.0, 999_999.0).round() as u32
				}
				NumberField::Option(id) => {
					let value = match self.form.option_kind(id) {
						Some(OptionKind::Int) => OptionValue::Int(value.round() as i64),
						_ => OptionValue::Number(value),
					};
					let commands = self.form.set_option(id, value);
					self.send(commands);
				}
			}
		}
		self.form.drafts.insert(key, text);
	}

	/// A change of a setting the form holds, for `update` to route.
	fn edit(&mut self, message: Msg) -> Task<Msg> {
		let commands = match message {
			Msg::Kind(kind) => {
				self.open_pick = None;
				self.form.apply_kind(kind)
			}
			Msg::Colour(index) => self.form.select_mode(index),
			Msg::Duplex(on) => self.form.set_duplex(on),
			Msg::Orientation(index) => {
				self.form.set_landscape(index == 1);
				Vec::new()
			}
			Msg::Rotate(index) => {
				self.form.rotate = index.min(3);
				Vec::new()
			}
			Msg::Straighten(on) => {
				self.form.set_straighten(on);
				Vec::new()
			}
			Msg::Lock(on) => {
				self.form.lock = on;
				Vec::new()
			}
			Msg::Embed(on) => {
				self.form.embed = on;
				Vec::new()
			}
			Msg::OpenAfter(on) => {
				self.form.open_after = on;
				Vec::new()
			}
			Msg::SkipBlank(on) => {
				self.form.skip_blank = on;
				Vec::new()
			}
			Msg::OneFile(on) => {
				self.form.one_file = on;
				Vec::new()
			}
			Msg::Template(text) => {
				self.form.template = text;
				Vec::new()
			}
			Msg::Folder(text) => {
				self.job.problem = None;
				self.form.set_folder(text);
				Vec::new()
			}
			Msg::FolderDone => {
				self.form.remember_folder();
				Vec::new()
			}
			Msg::Number(field, text) => {
				self.number(field, text);
				Vec::new()
			}
			Msg::Blur(field) => {
				self.form.drafts.remove(&field.key());
				Vec::new()
			}
			Msg::Option(id, value) => {
				self.open_option = None;
				self.form.set_option(&id, value)
			}
			Msg::OptionAuto(id, auto) => self.form.set_option_auto(&id, auto),
			Msg::Action(id) => vec![BackendCommand::Set(id, OptionValue::Bool(true))],
			Msg::Pick(pick, index) => return self.pick_edit(pick, index),
			_ => Vec::new(),
		};
		self.send(commands);
		Task::none()
	}

	/// A dropdown's option was chosen.
	fn pick_edit(&mut self, pick: Pick, index: usize) -> Task<Msg> {
		self.open_pick = None;
		let mut commands = Vec::new();
		match pick {
			Pick::Scanner => {
				// The last entry opens the chooser; the choice stays where it was until a scanner is picked there.
				if index < self.devices.len() {
					if Some(index) != self.device {
						self.open_device(index);
					}
				} else {
					return self.open_chooser();
				}
			}
			Pick::Source => commands = self.form.select_source_entry(index),
			Pick::Mode => commands = self.form.select_mode(index),
			Pick::Depth => self.form.select_depth(index),
			Pick::Resolution => self.form.select_resolution(index),
			Pick::Size => self.form.select_size(index),
			Pick::Units => self.form.units = Units::from_index(index),
			Pick::Format => self.form.select_format(index),
			Pick::Compression => self.form.select_compression(index),
			Pick::Digits => self.form.set_digits(index + 2),
			Pick::Recent => {
				if let Some(folder) = self.form.recent.get(index).cloned() {
					self.form.set_folder(folder);
					self.form.remember_folder();
				}
			}
			Pick::Zoom => self.zoom_pick(index),
			Pick::Preset => return self.preset_pick(index),
			Pick::Sensitivity => self.picks[pick as usize] = index,
			Pick::Scope => self.activate_scope(index.checked_sub(1)),
			Pick::More => return self.more_command(index),
			Pick::Sharpen
			| Pick::PrintPattern
			| Pick::Dust
			| Pick::Backlight
			| Pick::Background
			| Pick::Text => {
				if let Some(field) = pick.adjust_field() {
					return self.adjust_update(AdjustMsg::Set {
						target: AdjustTarget::Active,
						field,
						value: index as f64,
					});
				}
			}
		}
		self.send(commands);
		if pick == Pick::Sensitivity {
			// A new sensitivity looks again at the preview there is.
			return self.start_detect();
		}
		Task::none()
	}
}

/// Whether a message changes something the person set, so the scanner's file is saved and a notice is cleared.
fn is_edit(message: &Msg) -> bool {
	match message {
		Msg::Pick(pick, _) => !matches!(
			pick,
			Pick::Preset
				| Pick::Sensitivity
				| Pick::Zoom | Pick::Scanner
				| Pick::Scope
				| Pick::More | Pick::Sharpen
				| Pick::PrintPattern
				| Pick::Dust | Pick::Backlight
				| Pick::Background
				| Pick::Text
		),
		Msg::Kind(_)
		| Msg::Colour(_)
		| Msg::Duplex(_)
		| Msg::Orientation(_)
		| Msg::Rotate(_)
		| Msg::Straighten(_)
		| Msg::Lock(_)
		| Msg::Embed(_)
		| Msg::OpenAfter(_)
		| Msg::SkipBlank(_)
		| Msg::OneFile(_)
		| Msg::Template(_)
		| Msg::Folder(_)
		| Msg::FolderDone
		| Msg::Number(..)
		| Msg::Option(..)
		| Msg::OptionAuto(..) => true,
		_ => false,
	}
}

impl App for Platen {
	type Msg = Msg;

	fn update(&mut self, message: Msg) -> Task<Msg> {
		let before = (self.state, self.scanner_name());
		let scope_before = self.scope();
		let edits = is_edit(&message);
		let defaults_before = self.form.settings.adjust_defaults;
		// What the history keeps is compared before and after, so every route that edits it is covered (`crate::history`).
		let track = crate::history::track_of(&message);
		let tracked = (track != crate::history::Track::No).then(|| self.history_snapshot());
		let toast_before = self.undo_toast;
		if edits {
			self.form.notice = None;
			self.presets.note = None;
		}
		let task = match message {
			Msg::Noop => Task::none(),
			Msg::Menu(event) => {
				self.menus.apply(event);
				Task::none()
			}
			Msg::Detail(detail) => {
				self.detail = detail;
				Task::none()
			}
			Msg::ToggleDetail => {
				self.detail = match self.detail {
					Detail::Basic => Detail::Advanced,
					Detail::Advanced => Detail::Basic,
				};
				Task::none()
			}
			Msg::View(view) => {
				self.view = view;
				Task::none()
			}
			Msg::ToggleView => {
				self.view = match self.view {
					View::Glass => View::Items,
					View::Items => View::Glass,
				};
				Task::none()
			}
			Msg::Pane(pane) => {
				self.pane = pane;
				Task::none()
			}
			Msg::Section(section) => {
				let open = &mut self.sections[section as usize];
				*open = !*open;
				Task::none()
			}
			Msg::Corrections => {
				self.corrections = Some(!self.corrections_open());
				Task::none()
			}
			Msg::OpenSection(section) => {
				self.sections[section as usize] = true;
				Task::none()
			}
			Msg::Open(pick, open) => {
				self.open_pick = open.then_some(pick);
				self.open_option = None;
				Task::none()
			}
			Msg::StripMore(open) => {
				self.strip_open = open;
				self.open_pick = None;
				Task::none()
			}
			Msg::OpenOption(id, open) => {
				self.open_option = open.then_some(id);
				self.open_pick = None;
				Task::none()
			}
			Msg::Theme(choice) => {
				self.choice = choice;
				self.prefs.theme = choice;
				self.save_prefs();
				self.theme_task()
			}
			Msg::Preferences => self.open_preferences(),
			Msg::Shortcuts => crate::dialogs::shortcuts::open(self),
			Msg::About => crate::dialogs::about::open(self),
			Msg::Preset(message) => self.preset_update(message),
			Msg::Prefs(prefs) => {
				let theme_changed = prefs.theme != self.choice;
				self.choice = prefs.theme;
				prefs.apply(&mut self.form);
				self.prefs = prefs;
				self.save_prefs();
				// The scanner in use takes the units and the format now, and keeps them.
				self.save();
				if theme_changed {
					self.theme_task()
				} else {
					Task::none()
				}
			}
			Msg::OverrideReset(outcome) => {
				// The Preferences window has already renamed the file; the main window follows.
				self.over.active = None;
				self.over.reset = Some(outcome);
				Task::command(Command::clear_theme_override())
			}
			Msg::Preview => {
				// Starting a preview switches the stacked layout to its Preview tab.
				self.show_preview_pane();
				self.start_preview();
				Task::none()
			}
			Msg::Canvas(message) => self.canvas_update(message),
			Msg::DismissToast(id) => {
				self.toasts.dismiss(id);
				if self.undo_toast == Some(id) {
					self.undo_toast = None;
				}
				Task::none()
			}
			Msg::Scan => self.start_scan(),
			Msg::Job(message) => self.job_message(message),
			Msg::Pages(message) => self.pages_update(message),
			Msg::Jam(answer) => self.jam_answer(answer),
			Msg::ConfirmScan(yes) => self.confirm_scan(yes),
			Msg::CreateFolder => self.create_folder_and_scan(),
			Msg::OpenPath(path) => self.open_path(path),
			Msg::DismissResults => {
				self.dismiss_results();
				Task::none()
			}
			Msg::Quit => self.request_quit(),
			Msg::QuitAnswer(yes) => self.quit_answer(yes),
			Msg::QuitNow => self.quit_now(),
			Msg::BackendStarted(handoff) => {
				self.thread = handoff.take();
				self.discovering = false;
				self.search();
				Task::none()
			}
			Msg::ChooseScanner => {
				self.open_pick = None;
				self.open_chooser()
			}
			Msg::Choose(id) => {
				if let Some(index) = self.devices.iter().position(|d| d.id.0 == id)
					&& (Some(index) != self.device || self.state != State::Ready)
				{
					self.open_device(index);
				}
				Task::none()
			}
			Msg::Retry => {
				match self.device {
					Some(index) if self.state != State::NoSystem => self.open_device(index),
					_ => self.search(),
				}
				Task::none()
			}
			Msg::Mock(action) => {
				self.mock_action(action);
				Task::none()
			}
			Msg::Backend(event) => {
				self.backend_event(event);
				let jam = self.jam_dialog();
				self.detect_after_preview().and(jam)
			}
			Msg::Detect(message) => self.detect_update(message),
			Msg::Items(message) => self.items_update(message),
			Msg::Adjust(message) => self.adjust_update(message),
			Msg::History(message) => self.history_update(message),
			Msg::Render(event) => self.render_event(event),
			Msg::OpeningTick => self.opening_tick(),
			Msg::Refresh => {
				self.search();
				Task::none()
			}
			other => {
				let follows = FormEdit::of(&other);
				let task = self.edit(other);
				self.after_form_edit(follows);
				task
			}
		};
		if let Some(before) = tracked {
			self.history_after(track, before, toast_before);
		}
		if edits || self.form.settings.adjust_defaults != defaults_before {
			self.save();
		}
		self.open_adjustments_once();
		// Every selection's picture is made from what the model holds now.
		let task = task.and(self.render_reconcile());
		let task = task.and(self.opening_after_update());
		// The scope row is a polite live region: what the section edits is said when it changes.
		let task = if self.scope() != scope_before {
			let scope = crate::view::adjust::scope_text(self);
			task.and(Task::command(Command::Announce(
				crate::i18n::t(keys::PLATEN_ADJUST_SCOPE_ANNOUNCE)
					.arg("scope", scope.resolve())
					.ui(),
			)))
		} else {
			task
		};
		// A change of state is said aloud as well as drawn: the panel is not a live region.
		let after = (self.state, self.scanner_name());
		if after != before
			&& let Some(text) =
				states::announcement(after.0, after.1.as_deref().unwrap_or_default())
		{
			return task.and(Task::command(Command::Announce(text)));
		}
		task
	}

	fn view(&self) -> Element<Msg> {
		crate::view::window(self)
	}

	/// The app's name: the window's title when no scanner is open (owner decision 43).
	fn title(&self) -> UiText {
		ui(keys::PLATEN_APP_TITLE)
	}

	/// The open scanner, which is also the window's title in the task bar and Alt+Tab (Lintel's `window_title`).
	fn instance_title(&self) -> Option<UiText> {
		self.instance_name().map(UiText::data)
	}

	/// How many times what the previews draw has changed (a picture installed or let go): the end-to-end runs and the latency
	/// test wait for it (`wait_for` `stamp_at_least`).
	fn frame_stamp(&self) -> u64 {
		self.render.stamp()
	}

	fn width_changed(&mut self, width: f32) -> bool {
		self.width = width;
		true
	}

	fn appearance_changed(&mut self, appearance: &Appearance) -> Task<Msg> {
		self.appearance = appearance.clone();
		// The window follows the choice again: the shell's own "follow the desktop" would otherwise override a fixed theme.
		self.theme_task()
	}

	fn close_requested(&mut self) -> Option<Msg> {
		// A scan in progress asks first (PLT-436); otherwise the window closes as it always did.
		self.job.busy().then_some(Msg::Quit)
	}

	fn started(&mut self) -> Task<Msg> {
		// The backend starts once, before the window's first frame, whatever the desktop reported (PLT-400).
		match self.factory.take() {
			Some(factory) => backend::start(factory, self.router.clone()),
			None => Task::none(),
		}
	}
}
