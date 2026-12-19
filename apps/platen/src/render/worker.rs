// The render jobs: what one selection's job and the histogram job do on the render pool's thread.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A job measures when asked, resolves the values and calls `platen_imaging::adjust` (the only code that makes pixels). It
//! says what it makes through its `Emitter` as `Msg::Render`, and looks at its `CancelToken` every 32 rows (PLT-410). A
//! job that is replaced, aborted or in a dropped group stops at the next check, counts as cancelled and sends nothing for
//! the stage it was in. Lintel drops whatever a cancelled job sent that was not yet delivered.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

use lintel_core::exec::{CancelToken, Emitter};
use platen_core::{Measured, Raster, ResolvedAdjustments, resolve};
use platen_imaging::adjust::{
	Cancel, Geometry, RenderError, histogram, measure, render, render_in_place,
};
use platen_imaging::geometry::Edge;

use super::draft;
use super::request::{Counters, HistRequest, Measure, Request};
use super::{RenderEvent, Stage, TileData, TileKind};
use crate::msg::Msg;

/// The half-scale copy of a preview raster, made by the first job that needs it.
pub type Half = Arc<OnceLock<Option<Arc<Raster>>>>;

/// Counts a job as running while it lives.
struct Running<'a>(&'a AtomicUsize);

impl<'a> Running<'a> {
	fn new(count: &'a AtomicUsize) -> Running<'a> {
		count.fetch_add(1, Ordering::SeqCst);
		Running(count)
	}
}

impl Drop for Running<'_> {
	fn drop(&mut self) {
		self.0.fetch_sub(1, Ordering::SeqCst);
	}
}

fn say(out: &Emitter<Msg>, event: RenderEvent) {
	out.send(Msg::Render(event));
}

/// What one request makes, stage by stage; stops at the first cancel.
pub fn render_job(
	request: &Request,
	raster: &Raster,
	half: &Half,
	counters: &Counters,
	out: &Emitter<Msg>,
	token: &CancelToken,
) {
	let _running = Running::new(&counters.running);
	let cancelled = || token.is_cancelled();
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
			let m = measure(raster, &request.selection, (0.0, 0.0));
			counters.measures.fetch_add(1, Ordering::Relaxed);
			say(
				out,
				RenderEvent::Measured {
					id: request.id,
					epoch: request.epoch,
					geometry,
					values: m,
				},
			);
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
	let cancel = Cancel::Flag(token.flag());
	let post = |kind, stage, tile: TileData| {
		say(
			out,
			RenderEvent::Tile {
				id: request.id,
				epoch: request.epoch,
				generation: request.generation,
				kind,
				stage,
				tile: Arc::new(tile),
			},
		);
	};
	let stopped = |error: RenderError| match error {
		RenderError::Cancelled => {
			counters.cancelled.fetch_add(1, Ordering::Relaxed);
		}
		RenderError::Empty => say(
			out,
			RenderEvent::Empty {
				id: request.id,
				epoch: request.epoch,
				generation: request.generation,
			},
		),
	};
	if request.glass {
		let reduced = request
			.draft
			.then(|| {
				half.get_or_init(|| draft::halve(raster).map(Arc::new))
					.clone()
			})
			.flatten();
		if let Some(reduced) = reduced {
			let scaled = draft::scaled_for_half(&request.selection, raster.params().dpi);
			match render_in_place(&reduced, &scaled, (0.0, 0.0), &resolved, &cancel) {
				Ok(tile) => post(
					TileKind::Glass,
					Stage::Draft,
					TileData::new(tile.x, tile.y, tile.width, tile.height, 2, tile.rgba),
				),
				Err(error) => return stopped(error),
			}
		}
		match render_in_place(raster, &request.selection, (0.0, 0.0), &resolved, &cancel) {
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
			raster,
			&Geometry::Selection {
				selection: &request.selection,
				origin_mm: (0.0, 0.0),
				edge: Edge::WHITE,
			},
			&resolved,
			&cancel,
		);
		match picture {
			Ok(picture) => post(
				TileKind::Item,
				Stage::Full,
				TileData::new(
					0,
					0,
					picture.width(),
					picture.height(),
					1,
					picture.to_rgba8(),
				),
			),
			Err(error) => return stopped(error),
		}
	}
	counters.finished.fetch_add(1, Ordering::Relaxed);
}

/// The counts of the selection's own pixels, and of the same pixels through its adjustments.
pub fn histogram_job(
	request: &HistRequest,
	raster: &Raster,
	counters: &Counters,
	out: &Emitter<Msg>,
	token: &CancelToken,
) {
	let _running = Running::new(&counters.hist_running);
	let cancel = Cancel::Flag(token.flag());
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
			&cancel,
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
	if token.is_cancelled() {
		return;
	}
	counters.histograms.fetch_add(1, Ordering::Relaxed);
	if let Some(before) = before {
		say(
			out,
			RenderEvent::Histogram {
				id: request.id,
				epoch: request.epoch,
				key: request.key,
				before: Arc::new(before),
				after: after.map(Arc::new),
			},
		);
	}
}
