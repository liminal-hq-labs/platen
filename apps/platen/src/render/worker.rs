// The render worker: one long-lived thread that makes each selection's adjusted picture.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The worker takes the most urgent request from the slots, measures when asked, resolves the values and calls
//! `platen_imaging::adjust` (the only code that makes pixels). It posts what it makes through the outbox: as a message on the
//! shell's proxy in the app, or to a channel in a test. A request that is superseded stops at the next cancel check (every
//! 32 rows), counts as cancelled and posts nothing for the stage it was in.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;

use platen_core::{Measured, Raster, ResolvedAdjustments, resolve};
use platen_imaging::adjust::{
	Cancel, Geometry, RenderError, histogram, measure, render, render_in_place,
};
use platen_imaging::geometry::Edge;

use super::draft;
use super::slot::{HistRequest, Job, Measure, Shared, Work};
use super::{RenderEvent, Stage, TileData, TileKind};

/// Where the worker's events go.
pub type Sink = Arc<dyn Fn(RenderEvent) + Send + Sync>;

/// The worker's way out: events wait here until the shell's proxy (or a test's channel) is there to take them.
#[derive(Default)]
pub struct Outbox {
	inner: Mutex<(Option<Sink>, Vec<RenderEvent>)>,
}

impl Outbox {
	/// Takes what the worker has said so far in order, and everything it says from now on.
	pub fn install(&self, sink: Sink) {
		let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
		for event in std::mem::take(&mut inner.1) {
			sink(event);
		}
		inner.0 = Some(sink);
	}

	/// Whether a sink is there.
	pub fn installed(&self) -> bool {
		self.inner
			.lock()
			.unwrap_or_else(PoisonError::into_inner)
			.0
			.is_some()
	}

	fn send(&self, event: RenderEvent) {
		let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
		match &inner.0 {
			Some(sink) => sink(event),
			None => inner.1.push(event),
		}
	}
}

/// Starts the worker thread.
pub fn spawn(shared: Arc<Shared>, out: Arc<Outbox>) -> JoinHandle<()> {
	std::thread::Builder::new()
		.name("platen-render".to_string())
		.spawn(move || run(&shared, &out))
		.expect("the render worker thread starts")
}

fn run(shared: &Shared, out: &Outbox) {
	// The half-scale copy of the raster the worker last saw, made on first need.
	let mut half: Option<(usize, Option<Arc<Raster>>)> = None;
	loop {
		match shared.next() {
			Work::Quit => return,
			Work::Settle { id, ticket } => out.send(RenderEvent::Settle { id, ticket }),
			Work::Histogram(job) => {
				let (request, raster) = *job;
				histogram_job(shared, out, &request, &raster);
				shared.counters.hist_busy.store(false, Ordering::SeqCst);
			}
			Work::Render(job) => {
				let key = Arc::as_ptr(&job.raster) as usize;
				if half.as_ref().is_none_or(|(k, _)| *k != key) {
					half = None;
				}
				let reduced = if job.request.draft {
					half.get_or_insert_with(|| (key, draft::halve(&job.raster).map(Arc::new)))
						.1
						.clone()
				} else {
					None
				};
				render_job(shared, out, &job, reduced.as_deref());
				shared.done();
			}
		}
	}
}

/// What one request makes, stage by stage; stops at the first cancel.
fn render_job(shared: &Shared, out: &Outbox, job: &Job, half: Option<&Raster>) {
	let counters = &shared.counters;
	let request = &job.request;
	let cancelled = || shared.superseded(job);
	if cancelled() {
		counters.cancelled.fetch_add(1, Ordering::Relaxed);
		return;
	}
	counters.started.fetch_add(1, Ordering::Relaxed);
	let geometry = (request.selection.rect, request.selection.angle_deg);
	let measured: Option<Measured> = match request.measure {
		Measure::Skip => None,
		Measure::Known(m) => Some(m),
		Measure::Take => {
			let m = measure(&job.raster, &request.selection, (0.0, 0.0));
			counters.measures.fetch_add(1, Ordering::Relaxed);
			out.send(RenderEvent::Measured {
				id: request.id,
				epoch: request.epoch,
				geometry,
				values: m,
			});
			Some(m)
		}
	};
	if cancelled() {
		counters.cancelled.fetch_add(1, Ordering::Relaxed);
		return;
	}
	let resolved = resolve(
		&request.defaults,
		&request.selection.adjust,
		measured.as_ref(),
		&request.mode,
	);
	let check = || shared.superseded(job);
	let cancel = Cancel::Check(&check);
	let post = |kind, stage, tile: TileData| {
		out.send(RenderEvent::Tile {
			id: request.id,
			epoch: request.epoch,
			generation: request.generation,
			kind,
			stage,
			tile: Arc::new(tile),
		});
	};
	let stopped = |error: RenderError| match error {
		RenderError::Cancelled => {
			counters.cancelled.fetch_add(1, Ordering::Relaxed);
		}
		RenderError::Empty => out.send(RenderEvent::Empty {
			id: request.id,
			epoch: request.epoch,
			generation: request.generation,
		}),
	};
	if request.glass {
		if let (true, Some(half)) = (request.draft, half) {
			let scaled = draft::scaled_for_half(&request.selection, job.raster.params().dpi);
			match render_in_place(half, &scaled, (0.0, 0.0), &resolved, &cancel) {
				Ok(tile) => post(
					TileKind::Glass,
					Stage::Draft,
					TileData::new(tile.x, tile.y, tile.width, tile.height, 2, tile.rgba),
				),
				Err(error) => return stopped(error),
			}
		}
		match render_in_place(
			&job.raster,
			&request.selection,
			(0.0, 0.0),
			&resolved,
			&cancel,
		) {
			Ok(tile) => post(
				TileKind::Glass,
				Stage::Full,
				TileData::new(tile.x, tile.y, tile.width, tile.height, 1, tile.rgba),
			),
			Err(error) => return stopped(error),
		}
	}
	if request.item {
		let picture = render(
			&job.raster,
			&Geometry::Selection {
				selection: &request.selection,
				origin_mm: (0.0, 0.0),
				edge: Edge::WHITE,
			},
			&resolved,
			&cancel,
		);
		match picture {
			Ok(raster) => post(
				TileKind::Item,
				Stage::Full,
				TileData::new(0, 0, raster.width(), raster.height(), 1, raster.to_rgba8()),
			),
			Err(error) => return stopped(error),
		}
	}
	counters.finished.fetch_add(1, Ordering::Relaxed);
}

/// The counts of the selection's own pixels, and of the same pixels through its adjustments.
fn histogram_job(shared: &Shared, out: &Outbox, request: &HistRequest, raster: &Raster) {
	let pixels = |resolved: &ResolvedAdjustments| -> Option<Raster> {
		let sel = request.selection;
		render(
			raster,
			&Geometry::Selection {
				selection: &sel,
				origin_mm: (0.0, 0.0),
				edge: Edge::WHITE,
			},
			resolved,
			&Cancel::Never,
		)
		.ok()
	};
	let (before, after) = match request.id {
		None => (Some(histogram(raster)), None),
		Some(_) => {
			let before = pixels(&ResolvedAdjustments::NEUTRAL).map(|r| histogram(&r));
			let after = request
				.after
				.then(|| {
					let resolved = resolve(
						&request.defaults,
						&request.selection.adjust,
						request.measured.as_ref(),
						&request.mode,
					);
					pixels(&resolved).map(|r| histogram(&r))
				})
				.flatten();
			(before, after)
		}
	};
	shared.counters.histograms.fetch_add(1, Ordering::Relaxed);
	if let Some(before) = before {
		out.send(RenderEvent::Histogram {
			id: request.id,
			epoch: request.epoch,
			key: request.key,
			before: Arc::new(before),
			after: after.map(Arc::new),
		});
	}
}
