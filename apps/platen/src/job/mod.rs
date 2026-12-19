// The scan job in the app: Scan, its progress, Cancel, the checks before it and the toast after it.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! WP-PLT-12 (`docs/ui.md`, "Scan, preview and cancel"; PLT-180 to PLT-189). Pressing Scan makes a [`plan::Plan`] from the
//! model as it stands (each ticked selection with its own adjustments, or the scan area when nothing is ticked), checks the
//! destination through the injected file system, asks about a very large page, and starts the pipeline worker
//! ([`pipeline`]) and the scanner's job together. The backend's rows are forwarded to the worker as they arrive; the worker
//! writes each finished file and tells the model, which lists it in the results strip. Cancel stops the scanner and the
//! worker; files already written stay. This module is the model's side: the state, the checks and the messages.

pub mod feeder;
pub mod pipeline;
pub mod plan;
pub mod quit;
pub mod results;
pub mod route;

use std::path::PathBuf;
use std::sync::Arc;

use lintel_core::exec::{AbortOnDrop, CancelToken, Sender, bounded};
use lintel_core::task::{Command, Task};
use lintel_widgets::toast::{Toast, ToastTone};
use platen_backend::{BackendCommand, BackendEvent, JobKind, ScanJob};
use platen_output::{Metadata, OutputError, TemplateError, check_destination};

use crate::app::Platen;
use crate::backend::State;
use crate::i18n::{keys, t, ui};
use crate::msg::Msg;
use crate::settings::output;
use pipeline::{JobMsg, Spec, Summary, Work};
use plan::{Plan, PlanInput};
use results::ResultItem;

/// The scan job's pool has one thread (PLT-432).
pub const JOB_THREADS: usize = 1;

/// A page larger than this is confirmed first (ui.md, "Large scan").
pub const LARGE_PAGE_BYTES: u64 = 1 << 30;

/// Where the job is.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Stage {
	/// Nothing is running.
	Idle,
	/// The scanner is moving and rows are arriving.
	Scanning,
	/// The scanner is done; the worker is finishing the files.
	Saving,
	/// Cancel was asked for and the job has not stopped yet.
	Cancelling,
	/// A feeder scan is over and its pages wait for Save or Discard. Nothing is running, so the job is not busy.
	Reviewing,
	/// The feeder jammed and the job waits for the person's word.
	Jammed,
}

/// Why Scan did not start, shown inline at the control it concerns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
	/// The file name template is not valid.
	Template(TemplateError),
	/// The folder is gone; it can be made.
	Missing(PathBuf),
	/// The folder cannot be written.
	NotWritable(PathBuf),
	/// There is not enough room.
	Full(PathBuf),
	/// Anything else the disk said.
	Other(String),
}

impl Problem {
	fn of(error: &OutputError) -> Problem {
		match error {
			OutputError::DestinationMissing { path } => Problem::Missing(path.clone()),
			OutputError::DestinationNotWritable { path } => Problem::NotWritable(path.clone()),
			OutputError::DiskFull { path } => Problem::Full(path.clone()),
			OutputError::Template(e) => Problem::Template(e.clone()),
			other => Problem::Other(other.to_string()),
		}
	}
}

/// A scan waiting for the person to say yes to its size.
#[derive(Clone)]
pub struct Pending {
	/// What to do.
	pub plan: Arc<Plan>,
	/// The folder.
	pub dir: PathBuf,
	/// Make the folder if it is missing.
	pub create_missing: bool,
	/// The biggest page, in bytes.
	pub bytes: u64,
}

/// The job's state in the model.
pub struct JobState {
	/// Where the job is.
	pub stage: Stage,
	plan: Option<Arc<Plan>>,
	tx: Option<Sender<Work>>,
	/// Cancelled when the person stops the job (the pipeline still reports what it finished).
	cancel: CancelToken,
	/// Aborts the pipeline's task when the job's state is dropped or replaced.
	handle: Option<AbortOnDrop>,
	rows_done: u64,
	rows_total: u64,
	page: u32,
	working: u32,
	pub(crate) results: Vec<ResultItem>,
	pub(crate) problem: Option<Problem>,
	pub(crate) confirm: Option<Pending>,
	/// What was last opened (the app records it and, when allowed, asks the desktop to).
	pub(crate) opened: Vec<PathBuf>,
	/// The scanner's own words for why the last job stopped, when it did.
	pub(crate) error: Option<String>,
	pub(crate) last: Option<Summary>,
	/// The toast the last job left, taken down when the next one starts.
	toast: Option<lintel_widgets::toast::ToastId>,
	total: u32,
	/// What only a feeder job has: its pages, the jam and the blank pages left out.
	pub(crate) feeder: Option<feeder::FeederState>,
}

impl Default for JobState {
	fn default() -> Self {
		JobState {
			stage: Stage::Idle,
			plan: None,
			tx: None,
			cancel: CancelToken::new(),
			handle: None,
			rows_done: 0,
			rows_total: 0,
			page: 0,
			working: 0,
			results: Vec::new(),
			problem: None,
			confirm: None,
			opened: Vec::new(),
			error: None,
			last: None,
			toast: None,
			total: 0,
			feeder: None,
		}
	}
}

impl JobState {
	/// Whether a job is running or being stopped.
	pub fn busy(&self) -> bool {
		!matches!(self.stage, Stage::Idle | Stage::Reviewing)
	}

	/// The share of the job done, 0 to 1.
	pub fn fraction(&self) -> f32 {
		let passes = self.plan.as_ref().map_or(1, |p| p.passes.len().max(1)) as f64;
		match self.stage {
			Stage::Saving => 1.0,
			_ => {
				let page = if self.rows_total == 0 {
					0.0
				} else {
					(self.rows_done as f64 / self.rows_total as f64).min(1.0)
				};
				((f64::from(self.page) + page) / passes).min(1.0) as f32
			}
		}
	}

	/// The whole percent.
	pub fn percent(&self) -> u32 {
		(self.fraction() * 100.0).floor() as u32
	}

	/// How many files the job makes.
	pub fn total(&self) -> u32 {
		self.total
	}

	/// The output being scanned or saved, counting from one.
	pub fn item(&self) -> u32 {
		match (&self.plan, self.stage) {
			(Some(plan), Stage::Scanning | Stage::Cancelling) => {
				(plan.first_output_of(self.page as usize) + 1) as u32
			}
			_ => self.working + 1,
		}
	}

	/// Whether each output has a pass of its own, so a pass is an item.
	pub fn passes_are_items(&self) -> bool {
		self.plan
			.as_ref()
			.is_some_and(|p| p.passes.len() == p.outputs.len())
	}

	/// The files written so far.
	pub fn results(&self) -> &[ResultItem] {
		&self.results
	}

	/// The inline problem, if any.
	pub fn problem(&self) -> Option<&Problem> {
		self.problem.as_ref()
	}

	/// The scan waiting for a yes about its size.
	pub fn confirm(&self) -> Option<&Pending> {
		self.confirm.as_ref()
	}

	/// What the app was asked to open, in order.
	pub fn opened(&self) -> &[PathBuf] {
		&self.opened
	}

	/// How the last job ended.
	pub fn last(&self) -> Option<&Summary> {
		self.last.as_ref()
	}

	/// The scanner's own words for the last failure.
	pub fn error(&self) -> Option<&str> {
		self.error.as_deref()
	}
}

impl Platen {
	/// The job's state.
	pub fn job(&self) -> &JobState {
		&self.job
	}

	/// The name of the open scanner's model, for `{scanner}`.
	pub(crate) fn scanner_model(&self) -> String {
		self.device
			.and_then(|i| self.devices.get(i))
			.map(|d| d.model.clone())
			.unwrap_or_default()
	}

	/// The current moment, from the injected clock.
	pub(crate) fn now(&self) -> platen_output::LocalDateTime {
		self.clock.now()
	}

	/// How many files Scan would make now: the ticked selections, or one.
	pub(crate) fn planned_files(&self) -> u32 {
		let ticked = self
			.preview
			.selections()
			.items()
			.iter()
			.filter(|item| item.sel.included)
			.count();
		ticked.max(1) as u32
	}

	/// The Resulting name line (O8): the exact next name, or the first and the end of the last with the count. `None` when
	/// the template is not valid (the field says why).
	pub fn resulting_name(&self) -> Option<String> {
		let line = output::name_line(
			&self.form,
			self.fs.as_ref(),
			&self.dirs,
			self.now(),
			&self.scanner_model(),
			self.planned_files(),
		)
		.ok()?;
		Some(match line.last_tail {
			None => line.first,
			Some(last) => t(keys::PLATEN_OUTPUT_NAME_RESULT_MANY)
				.arg("first", line.first)
				.arg("last", last)
				.arg("count", line.count)
				.resolve(),
		})
	}

	/// The plan Scan would run now, from the model as it stands.
	pub(crate) fn make_plan(&self) -> Option<Plan> {
		let base = self.form.scan_request()?;
		let area = self.form.glass();
		let items = self
			.preview
			.selections()
			.items()
			.iter()
			.map(|item| (item.id, item.sel))
			.collect();
		// What was measured from a selection's own preview pixels (by the render worker, else by detection) is carried into the
		// scan (PLT-62), while the selection still holds the rectangle it was measured for (PLT-236). Every other Auto selection is measured at the scan.
		let measured = |id: u64| self.measured_for(id);
		Some(plan::plan(&PlanInput {
			items,
			// With selections that are all unticked, the whole glass; with none, the Size the person chose.
			fallback: if self.preview.selections().is_empty() {
				self.form.settings.area
			} else {
				area.rect()
			},
			area,
			base,
			defaults: self.form.settings.adjust_defaults,
			measured: &measured,
		}))
	}

	/// Scan was chosen.
	pub(crate) fn start_scan(&mut self) -> Task<Msg> {
		if self.job.busy()
			|| self.pages_waiting()
			|| self.preview.busy()
			|| self.thread.is_none()
			|| self.state != State::Ready
		{
			return Task::none();
		}
		self.job.problem = None;
		self.job.confirm = None;
		if let Some(error) = output::template_problem(&self.form) {
			self.job.problem = Some(Problem::Template(error));
			return Task::none();
		}
		let plan = if self.form.feeder() {
			self.make_feeder_plan()
		} else {
			self.make_plan()
		};
		let Some(plan) = plan else {
			return Task::none();
		};
		let Some(dir) = output::folder(&self.form, &self.dirs) else {
			self.job.problem = Some(Problem::Missing(PathBuf::new()));
			return Task::none();
		};
		let format = output::output_format(&self.form);
		let needed: u64 = plan
			.pixel_bytes
			.iter()
			.map(|b| output::estimate_file_bytes(format.format(), *b))
			.sum();
		let default_folder = output::is_default_folder(&self.form, &self.dirs);
		match check_destination(self.fs.as_ref(), &dir, needed) {
			Ok(()) => {}
			// The default folder is made on first save, without asking.
			Err(OutputError::DestinationMissing { .. }) if default_folder => {}
			Err(error) => {
				self.job.problem = Some(Problem::of(&error));
				return Task::none();
			}
		}
		let biggest = plan.pixel_bytes.iter().copied().max().unwrap_or(0);
		let pending = Pending {
			plan: Arc::new(plan),
			dir,
			create_missing: default_folder,
			bytes: biggest,
		};
		if biggest > self.large_limit {
			self.job.confirm = Some(pending);
			return self.ask_about_size();
		}
		self.begin(pending)
	}

	/// The dialog's answer, or the driven scenario's: go on with the large scan, or drop it.
	pub(crate) fn confirm_scan(&mut self, yes: bool) -> Task<Msg> {
		match self.job.confirm.take() {
			Some(pending) if yes => self.begin(pending),
			_ => Task::none(),
		}
	}

	/// "Create it": makes the missing folder and scans.
	pub(crate) fn create_folder_and_scan(&mut self) -> Task<Msg> {
		if let Some(Problem::Missing(path)) = self.job.problem.clone()
			&& let Err(error) = platen_output::create_destination(self.fs.as_ref(), &path)
		{
			self.job.problem = Some(Problem::of(&error));
			return Task::none();
		}
		self.job.problem = None;
		self.start_scan()
	}

	/// Starts the worker and the scanner's job together.
	fn begin(&mut self, pending: Pending) -> Task<Msg> {
		let plan = pending.plan;
		let feeder = self.form.feeder();
		let cancel = CancelToken::new();
		let (tx, rx) = bounded::<Work>(route::WORK_QUEUE);
		let names = match output::name_plan(&self.form) {
			Ok(names) => names,
			Err(error) => {
				self.job.problem = Some(Problem::Template(error));
				return Task::none();
			}
		};
		let now = self.now();
		let spec = Spec {
			plan: Arc::clone(&plan),
			fs: Arc::clone(&self.fs),
			dir: pending.dir,
			create_missing: pending.create_missing,
			format: output::output_format(&self.form),
			names,
			context: output::name_context(now, &self.scanner_model(), &self.form),
			extension: self.form.extension().to_owned(),
			metadata: Metadata::platen().at(now),
			cancel: cancel.clone(),
			feeder: feeder.then(|| self.feeder_options()),
		};
		let passes: Vec<_> = plan.passes.iter().map(|p| p.request.clone()).collect();
		if let Some(old) = self.job.toast.take() {
			self.toasts.dismiss(old);
		}
		// The route opens before the scanner is told to move, so no row is ever sent to the UI instead.
		self.router.open(tx.clone(), cancel.clone());
		let (task, handle) = Task::blocking_stream(move |emit, token| {
			pipeline::run(
				spec,
				&rx,
				&|message| {
					emit.send(Msg::Job(message));
				},
				token,
			);
		})
		.on(&self.job_pool)
		.label("scan job")
		.with_handle();
		self.job = JobState {
			stage: Stage::Scanning,
			total: plan.files(),
			plan: Some(plan),
			tx: Some(tx),
			cancel,
			handle: Some(handle.abort_on_drop()),
			feeder: feeder.then(|| feeder::FeederState {
				pages: Vec::new(),
				one_file: self.form.one_file && self.form.format.holds_pages(),
				duplex: self.form.duplex(),
				passes: passes.clone(),
				started: 0,
				done: 0,
				blanks: 0,
				jam: None,
				ask: false,
				empty: false,
				held: false,
				selected: lintel_widgets::tile_grid::Selection::new(),
			}),
			..JobState::default()
		};
		self.clear_undo_toast();
		self.send(vec![BackendCommand::Scan(ScanJob { passes })]);
		task
	}

	/// Cancel (the button, Escape): stops the scanner and the worker. Files already written stay.
	pub(crate) fn cancel_job(&mut self) {
		match self.job.stage {
			Stage::Scanning => {
				self.job.stage = Stage::Cancelling;
				self.job.cancel.cancel();
				if let Some(thread) = &self.thread {
					thread.cancel();
				}
			}
			Stage::Saving => {
				self.job.stage = Stage::Cancelling;
				self.job.cancel.cancel();
			}
			// Cancel while the feeder waits for an answer: the pages stay for Save or Discard, as with the dialog's Escape.
			Stage::Jammed => {
				self.job.cancel.cancel();
				let _ = self.jam_answer(feeder::JamAnswer::Dismissed);
			}
			_ => {}
		}
	}

	fn to_worker(&self, work: Work) {
		if let Some(tx) = &self.job.tx {
			// Waits for room, as the router does: a control message is never dropped, and the pipeline is always reading.
			let _ = tx.send(work);
		}
	}

	/// What the backend said while a job runs. Takes the events of the scan; gives back the others.
	pub(crate) fn job_backend_event(&mut self, event: BackendEvent) -> Option<BackendEvent> {
		if !self.job.busy() {
			return Some(event);
		}
		if self.job.feeder.is_some() {
			return self.feeder_backend_event(event);
		}
		match event {
			BackendEvent::PageStarted {
				job: JobKind::Scan,
				page,
				params,
			} => {
				self.job.page = page;
				self.job.rows_done = 0;
				self.job.rows_total = u64::from(params.height.unwrap_or(0));
				None
			}
			// The rows themselves went to the pipeline from the backend's thread (the router).
			BackendEvent::PageDone { .. } => None,
			BackendEvent::JobDone { .. } => {
				if self.job.stage == Stage::Scanning {
					self.job.stage = Stage::Saving;
				}
				self.to_worker(Work::Finish);
				None
			}
			BackendEvent::Cancelled => {
				self.to_worker(Work::Abort);
				None
			}
			BackendEvent::Failed(error) if self.job.stage != Stage::Saving => {
				self.job.error = Some(error.to_string());
				self.to_worker(Work::Abort);
				None
			}
			other => Some(other),
		}
	}

	/// What the worker said.
	pub(crate) fn job_message(&mut self, message: JobMsg) -> Task<Msg> {
		let held = matches!(message, JobMsg::Held { .. });
		let task = self.job_message_inner(message);
		if held && self.quitting {
			// A feeder job that holds its pages has nothing running: the quit goes ahead.
			self.quit = true;
			return task.and(Task::command(Command::Quit));
		}
		task
	}

	fn job_message_inner(&mut self, message: JobMsg) -> Task<Msg> {
		let message = match self.feeder_message(message) {
			Ok(task) => return task,
			Err(message) => message,
		};
		match message {
			JobMsg::Progress { rows } => {
				self.job.rows_done += u64::from(rows);
				Task::none()
			}
			JobMsg::Working(index) => {
				self.job.working = index;
				Task::none()
			}
			JobMsg::Saved { saved, thumb, .. } => {
				self.job.results.push(ResultItem::new(&saved, &thumb));
				Task::none()
			}
			JobMsg::Done(summary) => self.job_done(summary),
			JobMsg::Page(_) | JobMsg::Blank(_) | JobMsg::Held { .. } => Task::none(),
		}
	}

	fn job_done(&mut self, summary: Summary) -> Task<Msg> {
		let feeder_empty = self.job.feeder.as_ref().is_some_and(|f| f.empty);
		let feeder = self.job.feeder.is_some();
		// Pages that were kept and then saved are a success, whatever the scanner said on the way.
		let device_error = if feeder && summary.saved > 0 {
			None
		} else {
			self.job.error.clone()
		};
		let total = self.job.total;
		if let Some(held) = self.job.toast.take() {
			self.toasts.dismiss(held);
		}
		if let Some(f) = self.job.feeder.as_mut() {
			f.pages.clear();
			f.held = false;
			f.jam = None;
			f.ask = false;
		}
		self.job.stage = Stage::Idle;
		self.job.tx = None;
		self.router.close();
		self.job.handle = None;
		self.job.last = Some(summary.clone());
		if summary.saved > 0 {
			self.form.counter = summary.next_counter;
			self.form.remember_folder();
		}
		let folder = output::folder(&self.form, &self.dirs).unwrap_or_default();
		let folder_name = folder.file_name().map_or_else(
			|| self.form.folder.clone(),
			|n| n.to_string_lossy().into_owned(),
		);
		let mut toast = if let Some(error) = &summary.failure {
			self.job.problem = Some(Problem::of(error));
			Toast::new(ToastTone::Error, ui(failure_key(error))).lasts(None)
		} else if feeder_empty {
			Toast::new(ToastTone::Warning, ui(keys::PLATEN_JOB_FEEDER_EMPTY))
		} else if summary.discarded {
			Toast::new(ToastTone::Info, ui(keys::PLATEN_JOB_FEEDER_DISCARDED))
		} else if summary.cancelled {
			let text = if summary.saved == 0 {
				ui(keys::PLATEN_JOB_CANCELLED)
			} else if feeder {
				t(keys::PLATEN_JOB_FEEDER_CANCELLED_SOME)
					.arg("saved", summary.saved)
					.ui()
			} else {
				t(keys::PLATEN_JOB_CANCELLED_SOME)
					.arg("saved", summary.saved)
					.arg("total", total)
					.ui()
			};
			Toast::new(ToastTone::Info, text)
		} else if device_error.is_some() {
			Toast::new(ToastTone::Error, ui(keys::PLATEN_JOB_ERROR))
				.action(ui(keys::PLATEN_JOB_TRY_AGAIN), Msg::Scan)
				.lasts(None)
		} else if summary.saved == 0 && summary.blanks > 0 {
			Toast::new(ToastTone::Info, ui(keys::PLATEN_JOB_FEEDER_ALL_BLANK))
		} else {
			let text = if summary.saved == 1 {
				t(keys::PLATEN_JOB_SAVED_ONE)
					.arg("folder", &folder_name)
					.ui()
			} else {
				t(keys::PLATEN_JOB_SAVED_MANY)
					.arg("count", summary.saved)
					.arg("folder", &folder_name)
					.ui()
			};
			let mut toast = Toast::new(ToastTone::Success, text).action(
				ui(keys::PLATEN_JOB_OPEN_FOLDER),
				Msg::OpenPath(folder.clone()),
			);
			if let [only] = self.job.results.as_slice() {
				toast = toast.action(ui(keys::PLATEN_JOB_OPEN), Msg::OpenPath(only.path.clone()));
			}
			toast
		};
		toast = toast.lasts(toast_life(&summary, device_error.is_some()));
		let (id, announce) = self.toasts.push(toast);
		self.job.toast = Some(id);
		let open = if self.form.open_after && summary.saved > 0 && summary.failure.is_none() {
			self.open_path(folder)
		} else {
			Task::none()
		};
		let quit = if self.quitting {
			self.quit = true;
			Task::command(Command::Quit)
		} else {
			Task::none()
		};
		announce.and(open).and(quit)
	}

	/// Asks the desktop to open a file or a folder (and records that it was asked).
	pub(crate) fn open_path(&mut self, path: PathBuf) -> Task<Msg> {
		self.job.opened.push(path.clone());
		if !self.open_real {
			return Task::none();
		}
		Task::blocking_maybe(move |_| {
			let _ = std::process::Command::new("xdg-open").arg(path).spawn();
			None
		})
		.label("open path")
	}

	/// The results strip's close button.
	pub(crate) fn dismiss_results(&mut self) {
		if !self.job.busy() {
			self.job.results.clear();
		}
	}

	/// Opens the dialog that asks about a very large scan, when the window has a shell to open it with. Without one (a
	/// headless session) the question waits in the model and `confirm_scan` answers it.
	fn ask_about_size(&self) -> Task<Msg> {
		use lintel_widgets::dialog::{DialogAnswer, DialogSpec, MessageDialog};
		let (Some(shell), Some(pending)) = (self.shell.get().cloned(), self.job.confirm.clone())
		else {
			return Task::none();
		};
		let Ok(theme) = self.theme_now() else {
			return Task::none();
		};
		let spec = DialogSpec::confirm(
			ui(keys::PLATEN_JOB_LARGE_TITLE),
			t(keys::PLATEN_JOB_LARGE_MESSAGE)
				.arg("size", crate::view::column::file_size(pending.bytes))
				.arg("dpi", self.dpi())
				.ui(),
			ui(keys::PLATEN_JOB_LARGE_ACTION),
		);
		Task::spawn(move |proxy| {
			use lintel_shell::dialog_window::{AnswerSlot, DialogWindow, open};
			let slot = AnswerSlot::new(move |answer: DialogAnswer| {
				proxy.send(Msg::ConfirmScan(answer.confirmed()));
			});
			let window = DialogWindow::new(spec.window_size());
			open(
				&shell,
				window,
				theme,
				crate::text::ShellText::new,
				slot.clone(),
				DialogAnswer::Dismissed,
				move |slot| {
					MessageDialog::new(
						spec,
						crate::view::STYLE,
						Arc::new(move |answer| {
							slot.send(answer);
						}),
					)
				},
			);
		})
	}
}

/// The catalogue key of the headline for a file that could not be written.
pub fn failure_key(error: &OutputError) -> crate::i18n::Key {
	match error {
		OutputError::DestinationMissing { .. } => keys::PLATEN_JOB_PROBLEM_MISSING,
		OutputError::DestinationNotWritable { .. } => keys::PLATEN_JOB_PROBLEM_NOT_WRITABLE,
		OutputError::DiskFull { .. } => keys::PLATEN_JOB_PROBLEM_FULL,
		_ => keys::PLATEN_JOB_ERROR,
	}
}

/// How long a toast stays: an error stays, a result for 8 seconds.
fn toast_life(summary: &Summary, device_error: bool) -> Option<u32> {
	if summary.failure.is_some() || device_error {
		None
	} else {
		Some(8000)
	}
}
