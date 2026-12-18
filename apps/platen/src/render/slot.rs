// The latest-wins slots between the UI thread and the render worker.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! One waiting request per selection (a newer one replaces it), a generation counter per selection that a running render
//! compares at every cancel check, the order the worker picks in (the active selection, then visible ones, then the rest)
//! and the settle timers. Plain `Mutex` and `Condvar`; nothing here names a Lintel type (`docs/architecture.md`, "The render
//! worker").

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use platen_core::{AdjustDefaults, ColourMode, Measured, Raster, Selection};

/// What the worker does about Auto's measurement for a request.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Measure {
	/// Nothing is measured: Auto is off and the mode needs no threshold.
	Skip,
	/// The selection was measured for exactly this geometry already.
	Known(Measured),
	/// Measure the selection's own pixels first, and report it.
	Take,
}

/// One selection's picture to make.
#[derive(Clone, Debug)]
pub struct Request {
	/// The selection.
	pub id: u64,
	/// Counts this selection's requests; an older one is cancelled when a newer is submitted.
	pub generation: u64,
	/// Which preview raster this is for.
	pub epoch: u64,
	/// The geometry, turn and adjustments to render.
	pub selection: Selection,
	/// The document defaults.
	pub defaults: AdjustDefaults,
	/// The colour mode.
	pub mode: ColourMode,
	/// Auto's measurement.
	pub measure: Measure,
	/// Make the Glass view's tile (the selection in place).
	pub glass: bool,
	/// Make a reduced draft first.
	pub draft: bool,
	/// Make the Items view's picture (the selection straightened and turned).
	pub item: bool,
}

/// A histogram of one selection's own pixels before and after its adjustments (the levels strip).
#[derive(Clone, Debug)]
pub struct HistRequest {
	/// The selection, or `None` for the whole preview (the Default scope).
	pub id: Option<u64>,
	/// Which preview raster this is for.
	pub epoch: u64,
	/// What the answer is stored under, handed back untouched.
	pub key: u64,
	/// The selection (its adjustments are what the "after" counts are made through).
	pub selection: Selection,
	/// The document defaults.
	pub defaults: AdjustDefaults,
	/// The colour mode.
	pub mode: ColourMode,
	/// Auto's measurement for the selection, when there is one.
	pub measured: Option<Measured>,
	/// Whether to count the "after" pixels: off in the Default scope.
	pub after: bool,
}

/// How urgent a selection is: its place in the order the worker picks.
pub type Rank = (u8, usize);

/// What the worker should do next.
pub enum Work {
	/// Render this.
	Render(Box<Job>),
	/// The settle timer of this selection ran out.
	Settle {
		/// The selection.
		id: u64,
		/// Which arming it was.
		ticket: u64,
	},
	/// Count the pixels of this selection (only when nothing else is waiting).
	Histogram(Box<(HistRequest, Arc<Raster>)>),
	/// Stop the thread.
	Quit,
}

/// A request with what it runs against.
pub struct Job {
	/// The request.
	pub request: Request,
	/// The preview raster, shared.
	pub raster: Arc<Raster>,
	/// The newest generation asked for this selection: the request is cancelled when it is no longer this one.
	pub newest: Arc<AtomicU64>,
}

#[derive(Default)]
struct Inner {
	raster: Option<Arc<Raster>>,
	slots: HashMap<u64, Request>,
	ranks: HashMap<u64, Rank>,
	newest: HashMap<u64, Arc<AtomicU64>>,
	timers: HashMap<u64, (Instant, u64)>,
	hist: Option<HistRequest>,
}

/// What the worker has done, for the tests and `platen.state`.
#[derive(Default, Debug)]
pub struct Counters {
	/// Requests the worker began.
	pub started: AtomicU64,
	/// Requests that ran to the end.
	pub finished: AtomicU64,
	/// Requests stopped part way because a newer one superseded them.
	pub cancelled: AtomicU64,
	/// Measurements taken.
	pub measures: AtomicU64,
	/// The worker is running a request now.
	pub busy: AtomicBool,
	/// The worker is counting a histogram now.
	pub hist_busy: AtomicBool,
	/// Histograms made.
	pub histograms: AtomicU64,
}

impl Counters {
	/// A snapshot as numbers.
	pub fn snapshot(&self) -> (u64, u64, u64, u64) {
		(
			self.started.load(Ordering::Relaxed),
			self.finished.load(Ordering::Relaxed),
			self.cancelled.load(Ordering::Relaxed),
			self.measures.load(Ordering::Relaxed),
		)
	}
}

/// The state the UI thread and the worker share.
#[derive(Default)]
pub struct Shared {
	inner: Mutex<Inner>,
	wake: Condvar,
	epoch: AtomicU64,
	quit: AtomicBool,
	/// What the worker has done.
	pub counters: Counters,
}

impl Shared {
	fn lock(&self) -> MutexGuard<'_, Inner> {
		self.inner.lock().unwrap_or_else(PoisonError::into_inner)
	}

	/// A new preview raster (or none): everything waiting or running for the old one is cancelled.
	pub fn set_raster(&self, epoch: u64, raster: Option<Arc<Raster>>) {
		let mut inner = self.lock();
		self.epoch.store(epoch, Ordering::SeqCst);
		inner.raster = raster;
		inner.slots.clear();
		inner.timers.clear();
		inner.hist = None;
		for newest in inner.newest.values() {
			newest.store(u64::MAX, Ordering::SeqCst);
		}
		inner.newest.clear();
		self.wake.notify_all();
	}

	/// Puts `request` in its selection's slot, replacing a waiting one and cancelling a running one.
	pub fn submit(&self, request: Request) {
		let mut inner = self.lock();
		inner
			.newest
			.entry(request.id)
			.or_default()
			.store(request.generation, Ordering::SeqCst);
		inner.slots.insert(request.id, request);
		self.wake.notify_all();
	}

	/// Asks for a histogram; a newer ask replaces a waiting one, and renders always go first.
	pub fn submit_histogram(&self, request: HistRequest) {
		let mut inner = self.lock();
		inner.hist = Some(request);
		self.wake.notify_all();
	}

	/// The selection is gone: its waiting request is dropped and its running one stopped.
	pub fn forget(&self, id: u64) {
		let mut inner = self.lock();
		inner.slots.remove(&id);
		inner.timers.remove(&id);
		if let Some(newest) = inner.newest.remove(&id) {
			newest.store(u64::MAX, Ordering::SeqCst);
		}
	}

	/// The order the worker picks in.
	pub fn set_ranks(&self, ranks: &[(u64, Rank)]) {
		let mut inner = self.lock();
		inner.ranks = ranks.iter().copied().collect();
		self.wake.notify_all();
	}

	/// Arms the settle timer of `id`; a later arming replaces it.
	pub fn arm(&self, id: u64, at: Instant, ticket: u64) {
		let mut inner = self.lock();
		inner.timers.insert(id, (at, ticket));
		self.wake.notify_all();
	}

	/// Takes the settle timer of `id` away.
	pub fn disarm(&self, id: u64) {
		self.lock().timers.remove(&id);
	}

	/// Whether nothing is waiting or running.
	pub fn idle(&self) -> bool {
		let inner = self.lock();
		inner.slots.is_empty() && !self.counters.busy.load(Ordering::SeqCst)
	}

	/// Whether a histogram is waiting or being made.
	pub fn histogram_pending(&self) -> bool {
		self.lock().hist.is_some() || self.counters.hist_busy.load(Ordering::SeqCst)
	}

	/// Stops the thread.
	pub fn quit(&self) {
		self.quit.store(true, Ordering::SeqCst);
		self.wake.notify_all();
	}

	/// Whether the run of `request` should stop now: a newer request, a new preview or quitting.
	pub fn superseded(&self, job: &Job) -> bool {
		job.newest.load(Ordering::Relaxed) != job.request.generation
			|| self.epoch.load(Ordering::Relaxed) != job.request.epoch
			|| self.quit.load(Ordering::Relaxed)
	}

	/// Blocks until there is work: a due settle timer, else the most urgent waiting request.
	pub fn next(&self) -> Work {
		let mut inner = self.lock();
		loop {
			if self.quit.load(Ordering::SeqCst) {
				return Work::Quit;
			}
			let now = Instant::now();
			if let Some((&id, &(_, ticket))) = inner.timers.iter().find(|(_, (at, _))| *at <= now) {
				inner.timers.remove(&id);
				return Work::Settle { id, ticket };
			}
			let pick = inner
				.slots
				.keys()
				.copied()
				.min_by_key(|id| inner.ranks.get(id).copied().unwrap_or((2, usize::MAX)));
			if let (Some(id), Some(raster)) = (pick, inner.raster.clone()) {
				let request = inner.slots.remove(&id).expect("the picked slot is there");
				let newest = Arc::clone(inner.newest.entry(id).or_default());
				self.counters.busy.store(true, Ordering::SeqCst);
				return Work::Render(Box::new(Job {
					request,
					raster,
					newest,
				}));
			}
			if let (Some(request), Some(raster)) = (inner.hist.take(), inner.raster.clone()) {
				self.counters.hist_busy.store(true, Ordering::SeqCst);
				return Work::Histogram(Box::new((request, raster)));
			}
			let due = inner.timers.values().map(|(at, _)| *at).min();
			inner = match due {
				Some(at) => {
					self.wake
						.wait_timeout(inner, at.saturating_duration_since(now))
						.unwrap_or_else(PoisonError::into_inner)
						.0
				}
				None => self
					.wake
					.wait(inner)
					.unwrap_or_else(PoisonError::into_inner),
			};
		}
	}

	/// The worker finished the request it took.
	pub fn done(&self) {
		self.counters.busy.store(false, Ordering::SeqCst);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use platen_core::Rect;

	fn request(id: u64, generation: u64) -> Request {
		Request {
			id,
			generation,
			epoch: 1,
			selection: Selection::new(Rect::new(0.0, 0.0, 10.0, 10.0)),
			defaults: AdjustDefaults::default(),
			mode: ColourMode::Colour,
			measure: Measure::Skip,
			glass: true,
			draft: false,
			item: false,
		}
	}

	fn shared() -> Shared {
		let shared = Shared::default();
		shared.set_raster(
			1,
			Raster::new(8, 8, platen_core::ColourSpace::Rgb, 8, 75).map(Arc::new),
		);
		shared
	}

	fn take(shared: &Shared) -> Box<Job> {
		match shared.next() {
			Work::Render(job) => {
				shared.done();
				job
			}
			_ => panic!("expected a render"),
		}
	}

	#[test]
	fn a_newer_request_replaces_the_waiting_one() {
		let shared = shared();
		shared.submit(request(1, 1));
		shared.submit(request(1, 2));
		shared.submit(request(1, 3));
		let job = take(&shared);
		assert_eq!(job.request.generation, 3);
		assert!(shared.idle(), "the older two were replaced, not queued");
	}

	#[test]
	fn the_active_selection_goes_first_then_the_visible_then_the_rest() {
		let shared = shared();
		shared.set_ranks(&[(1, (2, 0)), (2, (1, 1)), (3, (0, 2)), (4, (2, 3))]);
		for id in 1..=4 {
			shared.submit(request(id, 1));
		}
		let order: Vec<u64> = (0..4).map(|_| take(&shared).request.id).collect();
		assert_eq!(order, [3, 2, 1, 4]);
	}

	#[test]
	fn a_running_request_is_superseded_by_a_newer_generation_or_a_new_raster() {
		let shared = shared();
		shared.submit(request(1, 1));
		let job = take(&shared);
		assert!(!shared.superseded(&job));
		shared.submit(request(1, 2));
		assert!(shared.superseded(&job));
		let again = take(&shared);
		assert!(!shared.superseded(&again));
		shared.set_raster(2, None);
		assert!(shared.superseded(&again));
	}

	#[test]
	fn a_due_timer_comes_back_as_a_settle() {
		let shared = shared();
		shared.arm(7, Instant::now(), 42);
		match shared.next() {
			Work::Settle { id, ticket } => assert_eq!((id, ticket), (7, 42)),
			_ => panic!("expected a settle"),
		}
	}
}
