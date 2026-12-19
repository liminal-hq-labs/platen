// The row router: where the backend's rows go while a scan job runs.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! PLT-430, PLT-431. A scan page is up to 210 MB (600 dpi, 16 bits), and it used to pass through the UI queue and `update`
//! on its way to the pipeline. The [`Router`] sits in the backend's sink, on the backend thread: while a job holds a route,
//! each page start, row chunk and page end of the scan goes straight to the pipeline over a bounded queue, and the UI is told
//! only the page's parameters and, for rows, a progress count ([`JobMsg::Progress`]). A slow pipeline makes the sender wait
//! for room, so the scanner slows down instead of memory filling, and the wait ends when the job is cancelled.

use std::sync::{Arc, Mutex, PoisonError};

use lintel_core::exec::{CancelToken, Sender};
use platen_backend::{BackendEvent, JobKind};

use super::pipeline::{JobMsg, Work};
use crate::msg::Msg;

/// How many row chunks may wait for the pipeline before the scanner is made to wait (PLT-431).
pub const WORK_QUEUE: usize = 16;

struct Route {
	tx: Sender<Work>,
	cancel: CancelToken,
	/// A scan page is open: its rows belong to the pipeline, not to a preview.
	in_page: bool,
}

/// Shared between the app's model (which opens and closes the route) and the backend's sink (which uses it).
#[derive(Clone, Default)]
pub struct Router(Arc<Mutex<Option<Route>>>);

impl Router {
	/// A router with no route: every event goes to the UI.
	pub fn new() -> Router {
		Router::default()
	}

	/// A job begins: its pages go to `tx` until [`close`](Router::close). Sends stop waiting for room when `cancel` is set.
	pub fn open(&self, tx: Sender<Work>, cancel: CancelToken) {
		*self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(Route {
			tx,
			cancel,
			in_page: false,
		});
	}

	/// The job is over.
	pub fn close(&self) {
		*self.0.lock().unwrap_or_else(PoisonError::into_inner) = None;
	}

	/// Whether a job holds the route.
	pub fn is_open(&self) -> bool {
		self.0
			.lock()
			.unwrap_or_else(PoisonError::into_inner)
			.is_some()
	}

	/// Takes the pipeline's share of `event` (waiting for room if the queue is full) and gives back the message the UI gets.
	pub fn route(&self, event: BackendEvent) -> Msg {
		// The lock is held only to read and set the route, never across a wait for room.
		let (tx, cancel) = {
			let mut guard = self.0.lock().unwrap_or_else(PoisonError::into_inner);
			let Some(route) = guard.as_mut() else {
				return Msg::Backend(event);
			};
			match &event {
				BackendEvent::PageStarted {
					job: JobKind::Scan, ..
				} => route.in_page = true,
				BackendEvent::PageDone { .. } if route.in_page => route.in_page = false,
				BackendEvent::Rows { .. } if route.in_page => {}
				_ => return Msg::Backend(event),
			}
			(route.tx.clone(), route.cancel.clone())
		};
		match event {
			BackendEvent::PageStarted { params, .. } => {
				let _ = tx.send_blocking(Work::Page(params), cancel.flag());
				Msg::Backend(event)
			}
			BackendEvent::Rows {
				data, row_count, ..
			} => {
				let _ = tx.send_blocking(Work::Rows(data), cancel.flag());
				Msg::Job(JobMsg::Progress { rows: row_count })
			}
			BackendEvent::PageDone { .. } => {
				let _ = tx.send_blocking(Work::PageDone, cancel.flag());
				Msg::Backend(event)
			}
			other => Msg::Backend(other),
		}
	}
}

#[cfg(test)]
mod tests {
	use std::sync::atomic::{AtomicUsize, Ordering};

	use lintel_core::exec::bounded;
	use platen_core::{ColourSpace, PageParams};

	use super::*;

	fn params() -> PageParams {
		PageParams {
			width: 4,
			height: Some(8),
			space: ColourSpace::Rgb,
			depth: 8,
			dpi: 75,
		}
	}

	fn page(job: JobKind) -> BackendEvent {
		BackendEvent::PageStarted {
			job,
			page: 0,
			params: params(),
		}
	}

	fn rows(first: u32, tag: u8) -> BackendEvent {
		BackendEvent::Rows {
			page: 0,
			first_row: first,
			row_count: 1,
			data: vec![tag; 12],
		}
	}

	#[test]
	fn rows_of_a_scan_page_go_to_the_pipeline_and_the_ui_gets_progress() {
		let router = Router::new();
		let (tx, rx) = bounded::<Work>(8);
		router.open(tx, CancelToken::new());
		assert!(matches!(
			router.route(page(JobKind::Scan)),
			Msg::Backend(BackendEvent::PageStarted { .. })
		));
		let seen = router.route(rows(0, 7));
		assert!(
			matches!(seen, Msg::Job(JobMsg::Progress { rows: 1 })),
			"{seen:?}"
		);
		assert!(matches!(
			router.route(BackendEvent::PageDone { page: 0, rows: 1 }),
			Msg::Backend(BackendEvent::PageDone { .. })
		));
		assert!(matches!(rx.recv_blocking(), Some(Work::Page(_))));
		assert!(matches!(rx.recv_blocking(), Some(Work::Rows(d)) if d == vec![7; 12]));
		assert!(matches!(rx.recv_blocking(), Some(Work::PageDone)));
	}

	#[test]
	fn a_preview_and_a_closed_route_go_to_the_ui_whole() {
		let router = Router::new();
		let seen = router.route(rows(0, 1));
		assert!(matches!(seen, Msg::Backend(BackendEvent::Rows { .. })));
		let (tx, rx) = bounded::<Work>(8);
		router.open(tx, CancelToken::new());
		// A preview page inside an open route is not the job's.
		router.route(page(JobKind::Preview));
		let seen = router.route(rows(0, 1));
		assert!(matches!(seen, Msg::Backend(BackendEvent::Rows { .. })));
		router.close();
		assert!(!router.is_open());
		drop(router);
		assert!(rx.recv_blocking().is_none(), "nothing was sent");
	}

	#[test]
	fn a_slow_pipeline_slows_the_sender_and_loses_no_row() {
		const CAPACITY: usize = 2;
		const ROWS: u32 = 40;
		let router = Router::new();
		let (tx, rx) = bounded::<Work>(CAPACITY);
		router.open(tx, CancelToken::new());
		router.route(page(JobKind::Scan));
		let started = Arc::new(AtomicUsize::new(0));
		let sender = {
			let (router, started) = (router.clone(), Arc::clone(&started));
			std::thread::spawn(move || {
				for i in 0..ROWS {
					started.store(i as usize + 1, Ordering::SeqCst);
					router.route(rows(i, i as u8));
				}
				router.close();
			})
		};
		let mut got = Vec::new();
		// The consumer is the slow side: after taking k chunks the sender can have begun at most the k taken, the queue's
		// capacity and the one it waits with, give or take the page start. It never runs ahead without limit.
		while let Some(work) = rx.recv_blocking() {
			if let Work::Rows(data) = work {
				got.push(data[0]);
				let ahead = started.load(Ordering::SeqCst);
				assert!(
					ahead <= got.len() + CAPACITY + 3,
					"the sender ran ahead: {ahead} begun, {} taken",
					got.len()
				);
			}
		}
		sender.join().unwrap();
		assert_eq!(
			got,
			(0..ROWS as u8).collect::<Vec<_>>(),
			"in order, none lost"
		);
	}

	#[test]
	fn cancelling_frees_a_sender_that_waits_for_room() {
		let router = Router::new();
		let cancel = CancelToken::new();
		let (tx, rx) = bounded::<Work>(1);
		router.open(tx, cancel.clone());
		router.route(page(JobKind::Scan));
		let sender = {
			let router = router.clone();
			std::thread::spawn(move || {
				// The queue holds the page start, so the first rows wait for room; nobody reads.
				for i in 0..4 {
					router.route(rows(i, 0));
				}
			})
		};
		cancel.cancel();
		sender.join().unwrap();
		drop(rx);
	}
}
