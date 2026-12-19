// What a render job is asked for, and the counters it keeps.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The plain data of the render jobs (PLT-410): one [`Request`] per selection, a [`HistRequest`] for the levels strip and
//! the [`Counters`] the tests and `platen.state` read. Latest wins, cancellation and the order of the queue are Lintel's:
//! see `render::RenderState::job` and `docs/async.md`.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use platen_core::{AdjustDefaults, ColourMode, Measured, Selection};

/// What a job does about Auto's measurement for a request.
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
	/// Counts this selection's requests; a result for an older one is dropped when it arrives.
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

/// What the render pool has done, for the tests and `platen.state`.
#[derive(Default, Debug)]
pub struct Counters {
	/// Requests the render pool began.
	pub started: AtomicU64,
	/// Requests that ran to the end.
	pub finished: AtomicU64,
	/// Requests stopped part way because a newer one superseded them.
	pub cancelled: AtomicU64,
	/// Measurements taken.
	pub measures: AtomicU64,
	/// Render jobs running on the pool now (one at most while the pool has one thread).
	pub running: AtomicUsize,
	/// Histogram jobs running on the pool now.
	pub hist_running: AtomicUsize,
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
