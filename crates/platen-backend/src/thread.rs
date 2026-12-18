// The backend thread: one worker that owns the backend and answers commands with events.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use platen_core::{
	Capabilities, DeviceId, OptionId, OptionValue, PageParams, ScanError, ScanRequest, ids,
};

use crate::traits::{Backend, Device, DeviceInfo, MAX_READ_BYTES, ScanStream, SetOutcome};

/// The most `Rows` events sent per second, however fast the device is.
pub const ROWS_PER_SECOND: u32 = 15;

/// Why a page is being scanned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobKind {
	/// A preview of the whole glass.
	Preview,
	/// The scan the person asked for.
	Scan,
}

/// The pages of one scan job. A feeder pass repeats until the feeder is empty; any other
/// source gives one page per request.
#[derive(Clone, Debug, PartialEq)]
pub struct ScanJob {
	/// The requests, in order.
	pub passes: Vec<ScanRequest>,
}

/// What the app asks of the backend thread.
#[derive(Clone, Debug)]
pub enum BackendCommand {
	/// Find devices.
	Discover,
	/// Open a device, closing any open one.
	Open(DeviceId),
	/// Close the open device.
	Close,
	/// Set one option.
	Set(OptionId, OptionValue),
	/// Ask the device to choose an option's value itself (the "Auto" box of a device option).
	SetAuto(OptionId),
	/// Scan one preview page.
	Preview(ScanRequest),
	/// Run a scan job.
	Scan(ScanJob),
	/// Stop the thread.
	Shutdown,
}

/// What the backend thread tells the app.
#[derive(Clone, Debug, PartialEq)]
pub enum BackendEvent {
	/// The result of `Discover`.
	Devices(Vec<DeviceInfo>),
	/// A device opened; its normalised capabilities.
	Opened(Capabilities),
	/// The device was closed.
	Closed,
	/// An option was set; `outcome` says whether the device rounded it.
	OptionSet {
		/// The option.
		option: OptionId,
		/// What the device did with it.
		outcome: SetOutcome,
	},
	/// Capabilities were read again (always after `source` and `mode`), normalised.
	Capabilities(Capabilities),
	/// A page began.
	PageStarted {
		/// Preview or scan.
		job: JobKind,
		/// Index within the job, from zero.
		page: u32,
		/// Geometry and format.
		params: PageParams,
	},
	/// Whole rows of a page, in the layout of `PageParams`. At most about 15 a second.
	Rows {
		/// Index within the job.
		page: u32,
		/// The first row in `data`.
		first_row: u32,
		/// How many rows `data` holds.
		row_count: u32,
		/// The pixel bytes.
		data: Vec<u8>,
	},
	/// A page ended.
	PageDone {
		/// Index within the job.
		page: u32,
		/// Rows received.
		rows: u32,
	},
	/// The job ended normally (a feeder running empty after at least one page is normal).
	JobDone {
		/// Pages scanned.
		pages: u32,
	},
	/// A command failed, or a job stopped on an error.
	Failed(ScanError),
	/// The job was cancelled and the stream stopped.
	Cancelled,
}

/// Where events go. The app implements it over Lintel's `Proxy`; tests use a channel. This crate
/// does not depend on the UI toolkit.
pub trait EventSink: Send + Sync + 'static {
	/// Delivers one event. Must not block for long.
	fn send(&self, event: BackendEvent);

	/// A command was queued for the worker. A sink that tells a runtime when work is outstanding takes a guard here; the
	/// default does nothing. Called on the thread that sent the command.
	fn busy(&self) {}

	/// A command that was counted by [`EventSink::busy`] is finished (every event it made has been sent), or could not be
	/// queued. Called on the worker's thread.
	fn idle(&self) {}
}

impl EventSink for Sender<BackendEvent> {
	fn send(&self, event: BackendEvent) {
		let _ = Sender::send(self, event);
	}
}

/// The handle to the worker. Dropping it shuts the worker down.
pub struct BackendThread {
	commands: Sender<BackendCommand>,
	cancel: Arc<AtomicBool>,
	sink: Arc<dyn EventSink>,
	handle: Option<JoinHandle<()>>,
}

impl BackendThread {
	/// Starts the worker. Every call into `backend` and its devices happens on this one thread.
	pub fn spawn(backend: Box<dyn Backend>, sink: impl EventSink) -> Self {
		let (commands, rx) = mpsc::channel();
		let cancel = Arc::new(AtomicBool::new(false));
		let flag = Arc::clone(&cancel);
		let sink: Arc<dyn EventSink> = Arc::new(sink);
		let worker = Arc::clone(&sink);
		let handle = std::thread::Builder::new()
			.name("platen-backend".into())
			.spawn(move || run(backend, rx, worker.as_ref(), &flag))
			.ok();
		Self {
			commands,
			cancel,
			sink,
			handle,
		}
	}

	/// Queues a command.
	pub fn send(&self, command: BackendCommand) {
		if matches!(command, BackendCommand::Shutdown) {
			let _ = self.commands.send(command);
			return;
		}
		self.sink.busy();
		if self.commands.send(command).is_err() {
			self.sink.idle();
		}
	}

	/// Asks the running (or next) job to stop. It does not wait in the queue behind the job: the
	/// worker checks the flag between reads, stops the stream on its own thread and sends
	/// `Cancelled`. The flag is cleared when a job ends, so call this only while a job runs or is
	/// queued.
	pub fn cancel(&self) {
		self.cancel.store(true, Ordering::SeqCst);
	}

	/// Stops the worker and waits for it.
	pub fn shutdown(mut self) {
		self.stop();
	}

	fn stop(&mut self) {
		self.cancel.store(true, Ordering::SeqCst);
		let _ = self.commands.send(BackendCommand::Shutdown);
		if let Some(h) = self.handle.take() {
			let _ = h.join();
		}
	}
}

impl Drop for BackendThread {
	fn drop(&mut self) {
		self.stop();
	}
}

fn run(
	mut backend: Box<dyn Backend>,
	rx: Receiver<BackendCommand>,
	sink: &dyn EventSink,
	cancel: &AtomicBool,
) {
	let mut device: Option<Box<dyn Device>> = None;
	while let Ok(command) = rx.recv() {
		match command {
			BackendCommand::Shutdown => break,
			BackendCommand::Discover => match backend.discover() {
				Ok(list) => sink.send(BackendEvent::Devices(list)),
				Err(e) => sink.send(BackendEvent::Failed(e)),
			},
			BackendCommand::Open(id) => {
				device = None;
				match backend
					.open(&id)
					.and_then(|mut d| d.capabilities().map(|c| (d, c)))
				{
					Ok((d, caps)) => {
						device = Some(d);
						sink.send(BackendEvent::Opened(caps.normalised()));
					}
					Err(e) => sink.send(BackendEvent::Failed(e)),
				}
			}
			BackendCommand::Close => {
				device = None;
				sink.send(BackendEvent::Closed);
			}
			BackendCommand::Set(option, value) => match device.as_mut() {
				None => sink.send(no_device()),
				Some(d) => set_option(d.as_mut(), option, value, sink),
			},
			BackendCommand::SetAuto(option) => match device.as_mut() {
				None => sink.send(no_device()),
				Some(d) => set_auto(d.as_mut(), option, sink),
			},
			BackendCommand::Preview(request) => match device.as_mut() {
				None => sink.send(no_device()),
				Some(d) => {
					run_job(
						d.as_mut(),
						JobKind::Preview,
						std::slice::from_ref(&request),
						sink,
						cancel,
					);
				}
			},
			BackendCommand::Scan(job) => match device.as_mut() {
				None => sink.send(no_device()),
				Some(d) => {
					run_job(d.as_mut(), JobKind::Scan, &job.passes, sink, cancel);
				}
			},
		}
		sink.idle();
	}
}

fn no_device() -> BackendEvent {
	BackendEvent::Failed(ScanError::Unsupported {
		what: "no device is open".into(),
	})
}

/// Sets an option. Capabilities are read again after `source` and `mode` whatever the backend says
/// (a rule for distrust), and whenever it asks.
fn set_option(device: &mut dyn Device, option: OptionId, value: OptionValue, sink: &dyn EventSink) {
	match device.set(&option, value) {
		Err(e) => sink.send(BackendEvent::Failed(e)),
		Ok(outcome) => {
			let reread = outcome.reload || matches!(option.as_str(), ids::SOURCE | ids::MODE);
			sink.send(BackendEvent::OptionSet { option, outcome });
			if reread {
				match device.capabilities() {
					Ok(caps) => sink.send(BackendEvent::Capabilities(caps.normalised())),
					Err(e) => sink.send(BackendEvent::Failed(e)),
				}
			}
		}
	}
}

/// Asks the device to choose a value. The device may change anything else with it, so capabilities
/// are read again.
fn set_auto(device: &mut dyn Device, option: OptionId, sink: &dyn EventSink) {
	match device.set_auto(&option) {
		Err(e) => sink.send(BackendEvent::Failed(e)),
		Ok(outcome) => {
			sink.send(BackendEvent::OptionSet { option, outcome });
			match device.capabilities() {
				Ok(caps) => sink.send(BackendEvent::Capabilities(caps.normalised())),
				Err(e) => sink.send(BackendEvent::Failed(e)),
			}
		}
	}
}

fn run_job(
	device: &mut dyn Device,
	kind: JobKind,
	passes: &[ScanRequest],
	sink: &dyn EventSink,
	cancel: &AtomicBool,
) {
	let outcome = job_pages(device, kind, passes, sink, cancel);
	cancel.store(false, Ordering::SeqCst);
	match outcome {
		Ok(pages) => sink.send(BackendEvent::JobDone { pages }),
		Err(ScanError::Cancelled) => sink.send(BackendEvent::Cancelled),
		Err(e) => sink.send(BackendEvent::Failed(e)),
	}
}

fn job_pages(
	device: &mut dyn Device,
	kind: JobKind,
	passes: &[ScanRequest],
	sink: &dyn EventSink,
	cancel: &AtomicBool,
) -> Result<u32, ScanError> {
	let mut page = 0u32;
	for request in passes {
		loop {
			if cancel.load(Ordering::SeqCst) {
				return Err(ScanError::Cancelled);
			}
			let mut stream = match device.start(request) {
				Ok(s) => s,
				Err(ScanError::FeederEmpty) if page > 0 => return Ok(page),
				Err(e) => return Err(e),
			};
			read_page(stream.as_mut(), kind, page, sink, cancel)?;
			page += 1;
			if !request.source.is_feeder() {
				break;
			}
		}
	}
	Ok(page)
}

/// Reads one page, coalescing rows into at most `ROWS_PER_SECOND` events a second.
fn read_page(
	stream: &mut dyn ScanStream,
	kind: JobKind,
	page: u32,
	sink: &dyn EventSink,
	cancel: &AtomicBool,
) -> Result<(), ScanError> {
	let params = stream.params();
	sink.send(BackendEvent::PageStarted {
		job: kind,
		page,
		params,
	});
	let stride = params.bytes_per_row().max(1);
	let rows_per_read = (MAX_READ_BYTES / stride).max(1);
	let interval = Duration::from_secs(1) / ROWS_PER_SECOND;
	let mut pending: Vec<u8> = Vec::new();
	let mut pending_first = 0u32;
	let mut total = 0u32;
	let mut last_flush = Instant::now();
	let mut chunk = Vec::with_capacity(stride * rows_per_read);
	let flush = |pending: &mut Vec<u8>, first: &mut u32, total: u32| {
		if !pending.is_empty() {
			let data = std::mem::take(pending);
			sink.send(BackendEvent::Rows {
				page,
				first_row: *first,
				row_count: (data.len() / stride) as u32,
				data,
			});
			*first = total;
		}
	};
	let result = loop {
		if cancel.load(Ordering::SeqCst) {
			stream.cancel();
			break Err(ScanError::Cancelled);
		}
		chunk.clear();
		match stream.read_rows(&mut chunk, rows_per_read) {
			Ok(0) => break Ok(()),
			Ok(n) => {
				pending.extend_from_slice(&chunk);
				total += n as u32;
				if last_flush.elapsed() >= interval {
					flush(&mut pending, &mut pending_first, total);
					last_flush = Instant::now();
				}
			}
			Err(e) => {
				stream.cancel();
				break Err(e);
			}
		}
	};
	if result.is_ok() || !matches!(result, Err(ScanError::Cancelled)) {
		flush(&mut pending, &mut pending_first, total);
	}
	result?;
	sink.send(BackendEvent::PageDone { page, rows: total });
	Ok(())
}
