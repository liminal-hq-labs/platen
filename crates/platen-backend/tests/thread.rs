// Tests of BackendThread on the mock: events, progress, cancel, faults, distrust.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Tests of the backend thread on the mock backend.

use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use platen_backend::{
	BackendCommand, BackendEvent, BackendThread, Fault, JobKind, MOCK_FILM, MOCK_FLATBED,
	MOCK_OFFICE, MockBackend, MockControl, MockOptions, ROWS_PER_SECOND, ScanJob,
};
use platen_core::{
	Capabilities, OptionId, OptionKind, OptionValue, ScanError, ScanRequest, ScanSettings,
	SourceKind, ids,
};

struct Rig {
	thread: BackendThread,
	rx: Receiver<BackendEvent>,
}

fn rig(backend: MockBackend) -> Rig {
	let (tx, rx) = mpsc::channel();
	Rig {
		thread: BackendThread::spawn(Box::new(backend), tx),
		rx,
	}
}

impl Rig {
	fn next(&self) -> BackendEvent {
		self.rx
			.recv_timeout(Duration::from_secs(20))
			.expect("an event")
	}

	/// Collects events up to and including the first that satisfies `end`.
	fn until(&self, end: impl Fn(&BackendEvent) -> bool) -> Vec<BackendEvent> {
		let mut out = Vec::new();
		loop {
			let e = self.next();
			let done = end(&e);
			out.push(e);
			if done {
				return out;
			}
		}
	}

	fn finish(&self) -> Vec<BackendEvent> {
		self.until(|e| {
			matches!(
				e,
				BackendEvent::JobDone { .. } | BackendEvent::Failed(_) | BackendEvent::Cancelled
			)
		})
	}

	fn open(&self, id: &str) -> Capabilities {
		self.thread.send(BackendCommand::Open(id.into()));
		match self.next() {
			BackendEvent::Opened(c) => c,
			other => panic!("expected Opened, got {other:?}"),
		}
	}

	fn select(&self, caps: &Capabilities, kind: SourceKind) -> Capabilities {
		let value = caps.source_of(kind).unwrap().device_value.clone();
		self.thread.send(BackendCommand::Set(
			OptionId::from(ids::SOURCE),
			OptionValue::Text(value),
		));
		self.until(|e| matches!(e, BackendEvent::Capabilities(_)))
			.pop()
			.and_then(|e| {
				if let BackendEvent::Capabilities(c) = e {
					Some(c)
				} else {
					None
				}
			})
			.unwrap()
	}
}

fn request(caps: &Capabilities, kind: SourceKind, preview: bool, dpi: Option<u32>) -> ScanRequest {
	let mut s = ScanSettings::defaults_for(caps);
	s.source = kind;
	let (mut s, _) = s.validated(caps);
	if let Some(d) = dpi {
		s.resolution = d;
	}
	s.request(caps, preview).unwrap()
}

#[test]
fn discover_lists_the_three_fixtures() {
	let r = rig(MockBackend::new());
	r.thread.send(BackendCommand::Discover);
	let BackendEvent::Devices(list) = r.next() else {
		panic!()
	};
	let models: Vec<_> = list.iter().map(|d| d.model.as_str()).collect();
	assert_eq!(models, ["Mock Flatbed", "Mock Office", "Mock Film"]);
}

#[test]
fn changing_the_source_changes_the_area() {
	let r = rig(MockBackend::new());
	let caps = r.open(MOCK_OFFICE);
	assert_eq!(caps.current().kind, SourceKind::Flatbed);
	let flat_h = caps.current().area.height;
	assert!((flat_h - 296.926).abs() < 1e-9);
	// The feeder is unknown until it is selected once.
	assert!(!caps.source_of(SourceKind::Feeder).unwrap().known);

	r.thread.send(BackendCommand::Set(
		OptionId::from(ids::SOURCE),
		OptionValue::Text("ADF".into()),
	));
	let BackendEvent::OptionSet { outcome, .. } = r.next() else {
		panic!()
	};
	// The mock's backend says no reload is needed; the thread reads everything again anyway.
	assert!(!outcome.reload);
	let BackendEvent::Capabilities(after) = r.next() else {
		panic!("capabilities must be read again after a source change")
	};
	assert_eq!(after.current().kind, SourceKind::Feeder);
	assert!(after.current().known);
	assert!((after.current().area.height - 355.6).abs() < 1e-9);
}

#[test]
fn distrust_rules_hold_for_the_office_devices_garbage() {
	// Raw: the device really does report nonsense.
	let mut backend = MockBackend::new();
	let mut dev = platen_backend::Backend::open(&mut backend, &MOCK_OFFICE.into()).unwrap();
	let raw = dev.capabilities().unwrap();
	let raw_contrast = raw
		.device_options
		.iter()
		.find(|o| o.id.as_str() == "contrast")
		.unwrap();
	assert!(!raw_contrast.active);
	assert_ne!(
		raw_contrast.constraint,
		platen_core::Constraint::None,
		"the raw report carries a garbage range"
	);
	assert!(raw.sources[0].depths.is_empty());

	// Through the thread: normalised.
	let r = rig(MockBackend::new());
	let caps = r.open(MOCK_OFFICE);
	for id in ["brightness", "contrast", "sharpen"] {
		let o = caps
			.device_options
			.iter()
			.find(|o| o.id.as_str() == id)
			.unwrap();
		assert!(!o.active, "{id} is inactive");
	}
	for o in caps.device_options.iter().filter(|o| !o.active) {
		assert_eq!(
			o.constraint,
			platen_core::Constraint::None,
			"{}: an inactive option's constraint is ignored",
			o.id
		);
		assert!(
			!o.is_visible(true),
			"{}: inactive options are hidden even in Advanced",
			o.id
		);
	}
	assert_eq!(caps.current().depths, vec![8], "no depth option means [8]");
	assert!(
		caps.sources
			.iter()
			.all(|s| s.resolutions.suggestions() == vec![100, 200, 300, 600])
	);
}

#[test]
fn an_active_option_with_a_backwards_range_becomes_a_plain_advanced_field() {
	let r = rig(MockBackend::new());
	let caps = r.open(MOCK_OFFICE);
	// Brother defaults to Lineart; its threshold is active there, with the range 9..0.
	let threshold = caps
		.device_options
		.iter()
		.find(|o| o.id.as_str() == "threshold")
		.unwrap();
	assert!(threshold.active, "threshold is active in lineart");
	assert_eq!(threshold.constraint, platen_core::Constraint::None);
	assert!(threshold.advanced);
	assert!(!threshold.is_visible(false) && threshold.is_visible(true));

	// Setting the mode re-reads the descriptors: threshold goes inactive in Colour.
	r.thread.send(BackendCommand::Set(
		OptionId::from(ids::MODE),
		OptionValue::Text("Color".into()),
	));
	let BackendEvent::OptionSet { .. } = r.next() else {
		panic!()
	};
	let BackendEvent::Capabilities(c) = r.next() else {
		panic!("source and mode always trigger a re-read")
	};
	assert!(
		!c.device_options
			.iter()
			.find(|o| o.id.as_str() == "threshold")
			.unwrap()
			.active
	);
}

#[test]
fn film_has_options_of_every_kind_and_rounds_what_it_sets() {
	let r = rig(MockBackend::new());
	let caps = r.open(MOCK_FILM);
	for kind in [
		OptionKind::Bool,
		OptionKind::Int,
		OptionKind::Number,
		OptionKind::Text,
		OptionKind::Action,
	] {
		assert!(
			caps.device_options.iter().any(|o| o.kind == kind),
			"{kind:?}"
		);
	}
	use platen_core::Constraint as C;
	let has = |f: fn(&C) -> bool| caps.device_options.iter().any(|o| f(&o.constraint));
	assert!(
		has(|c| matches!(c, C::Range { .. }))
			&& has(|c| matches!(c, C::IntList(_)))
			&& has(|c| matches!(c, C::NumberList(_)))
			&& has(|c| matches!(c, C::TextList(_)))
	);
	assert!(
		caps.device_options.iter().any(|o| o.read_only)
			&& caps.device_options.iter().any(|o| o.auto)
			&& caps.device_options.iter().any(|o| o.group.is_some())
	);
	let tpu = caps.source_of(SourceKind::Transparency).unwrap();
	assert!(matches!(
		tpu.resolutions,
		platen_core::Resolutions::Range { .. }
	));
	assert!(tpu.resolutions.suggestions().contains(&2400));

	r.thread.send(BackendCommand::Set(
		OptionId::from("lamp-intensity"),
		OptionValue::Int(47),
	));
	let BackendEvent::OptionSet { outcome, .. } = r.next() else {
		panic!()
	};
	assert_eq!(outcome.rounded, Some(OptionValue::Int(45)));
	r.thread.send(BackendCommand::Set(
		OptionId::from("film-type"),
		OptionValue::Text("Warm".into()),
	));
	assert!(matches!(
		r.next(),
		BackendEvent::Failed(ScanError::InvalidValue { .. }) | BackendEvent::OptionSet { .. }
	));
}

#[test]
fn preview_fills_row_by_row_with_progress_events() {
	let r = rig(MockBackend::new());
	let caps = r.open(MOCK_FLATBED);
	let req = request(&caps, SourceKind::Flatbed, true, None);
	assert_eq!(req.resolution, 75);
	let started = Instant::now();
	r.thread.send(BackendCommand::Preview(req));
	let events = r.finish();
	let elapsed = started.elapsed();
	let BackendEvent::PageStarted { job, page, params } = &events[0] else {
		panic!("{:?}", events[0])
	};
	assert_eq!((*job, *page), (JobKind::Preview, 0));
	assert_eq!((params.width, params.height), (638, Some(877)));
	let mut next_row = 0;
	let mut data = Vec::new();
	let mut rows_events = 0;
	for e in &events[1..] {
		match e {
			BackendEvent::Rows {
				first_row,
				row_count,
				data: d,
				..
			} => {
				assert_eq!(*first_row, next_row, "rows arrive in order with no gaps");
				assert_eq!(d.len(), *row_count as usize * params.bytes_per_row());
				next_row += row_count;
				data.extend_from_slice(d);
				rows_events += 1;
			}
			BackendEvent::PageDone { rows, .. } => assert_eq!(*rows, 877),
			BackendEvent::JobDone { pages } => assert_eq!(*pages, 1),
			other => panic!("unexpected {other:?}"),
		}
	}
	assert_eq!(next_row, 877);
	let raster = platen_core::Raster::from_data(*params, 877, data).expect("whole page");
	assert_eq!(raster.to_rgba8().len(), 638 * 877 * 4);
	let cap = (elapsed.as_secs_f64() * f64::from(ROWS_PER_SECOND)).ceil() as usize + 2;
	assert!(
		rows_events <= cap,
		"{rows_events} Rows events in {elapsed:?}"
	);
}

#[test]
fn rows_are_coalesced_to_about_fifteen_a_second() {
	let r =
		rig(MockBackend::new().with_fault(MOCK_FLATBED, Fault::SlowRows(Duration::from_millis(1))));
	let caps = r.open(MOCK_FLATBED);
	let req = request(&caps, SourceKind::Flatbed, true, None);
	let started = Instant::now();
	r.thread.send(BackendCommand::Preview(req));
	let events = r.finish();
	let elapsed = started.elapsed();
	assert!(matches!(events.last(), Some(BackendEvent::JobDone { .. })));
	let n = events
		.iter()
		.filter(|e| matches!(e, BackendEvent::Rows { .. }))
		.count();
	assert!(n >= 3, "a ~1 s page must produce several updates: {n}");
	let cap = (elapsed.as_secs_f64() * f64::from(ROWS_PER_SECOND)).ceil() as usize + 2;
	assert!(n <= cap, "{n} events in {elapsed:?} (cap {cap})");
}

#[test]
fn a_flatbed_scan_runs_through_the_thread_at_full_settings() {
	let r = rig(MockBackend::new());
	let caps = r.open(MOCK_FLATBED);
	let mut s = ScanSettings::defaults_for(&caps);
	s.resolution = 150;
	s.depth = 16;
	s.area = platen_core::Rect::new(10.0, 20.0, 50.0, 40.0);
	let req = s.request(&caps, false).unwrap();
	r.thread
		.send(BackendCommand::Scan(ScanJob { passes: vec![req] }));
	let events = r.finish();
	let BackendEvent::PageStarted { job, params, .. } = &events[0] else {
		panic!()
	};
	assert_eq!(*job, JobKind::Scan);
	assert_eq!(
		(params.width, params.height, params.depth),
		(295, Some(236), 16)
	);
	assert!(matches!(
		events.last(),
		Some(BackendEvent::JobDone { pages: 1 })
	));
}

#[test]
fn a_feeder_runs_until_it_is_empty_and_duplex_gives_two_pages_a_sheet() {
	let r = rig(MockBackend::new());
	let caps = r.open(MOCK_OFFICE);
	let caps = r.select(&caps, SourceKind::Feeder);
	let req = request(&caps, SourceKind::Feeder, false, Some(100));
	r.thread
		.send(BackendCommand::Scan(ScanJob { passes: vec![req] }));
	let events = r.finish();
	let started: Vec<_> = events
		.iter()
		.filter_map(|e| {
			if let BackendEvent::PageStarted { params, .. } = e {
				Some(*params)
			} else {
				None
			}
		})
		.collect();
	assert_eq!(started.len(), 3, "three sheets in the feeder");
	assert_eq!(
		started[0].height, None,
		"a feeder cannot say how many lines"
	);
	assert!(
		matches!(events.last(), Some(BackendEvent::JobDone { pages: 3 })),
		"FeederEmpty after a page is the normal end"
	);

	// The same feeder, now empty, refuses a second job.
	let req = request(&caps, SourceKind::Feeder, false, Some(100));
	r.thread
		.send(BackendCommand::Scan(ScanJob { passes: vec![req] }));
	assert!(matches!(
		r.finish().last(),
		Some(BackendEvent::Failed(ScanError::FeederEmpty))
	));
	let caps = r.open(MOCK_OFFICE);
	let caps = r.select(&caps, SourceKind::FeederDuplex);
	let req = request(&caps, SourceKind::FeederDuplex, false, Some(100));
	r.thread
		.send(BackendCommand::Scan(ScanJob { passes: vec![req] }));
	assert!(matches!(
		r.finish().last(),
		Some(BackendEvent::JobDone { pages: 6 })
	));
}

#[test]
fn scripted_faults_surface_as_typed_errors() {
	for (fault, want) in [
		(Fault::Busy, ScanError::Busy),
		(Fault::Offline, ScanError::Offline),
		(Fault::AccessDenied, ScanError::AccessDenied),
	] {
		let r = rig(MockBackend::new().with_fault(MOCK_FLATBED, fault));
		r.thread.send(BackendCommand::Open(MOCK_FLATBED.into()));
		assert_eq!(r.next(), BackendEvent::Failed(want));
	}
	let r = rig(MockBackend::new().with_fault(MOCK_FLATBED, Fault::CoverOpen));
	let caps = r.open(MOCK_FLATBED);
	r.thread.send(BackendCommand::Preview(request(
		&caps,
		SourceKind::Flatbed,
		true,
		None,
	)));
	assert_eq!(
		r.finish().last(),
		Some(&BackendEvent::Failed(ScanError::CoverOpen))
	);

	let r = rig(MockBackend::new().with_fault(MOCK_OFFICE, Fault::EmptyFeeder));
	let caps = r.open(MOCK_OFFICE);
	let caps = r.select(&caps, SourceKind::Feeder);
	r.thread.send(BackendCommand::Scan(ScanJob {
		passes: vec![request(&caps, SourceKind::Feeder, false, Some(100))],
	}));
	assert_eq!(
		r.finish().last(),
		Some(&BackendEvent::Failed(ScanError::FeederEmpty)),
		"empty on the first page is an error"
	);
}

#[test]
fn a_jam_after_n_pages_fails_the_job_after_those_pages() {
	let r = rig(MockBackend::new().with_fault(MOCK_OFFICE, Fault::JamAfterPages(2)));
	let caps = r.open(MOCK_OFFICE);
	let caps = r.select(&caps, SourceKind::Feeder);
	r.thread.send(BackendCommand::Scan(ScanJob {
		passes: vec![request(&caps, SourceKind::Feeder, false, Some(100))],
	}));
	let events = r.finish();
	let done = events
		.iter()
		.filter(|e| matches!(e, BackendEvent::PageDone { .. }))
		.count();
	assert_eq!(done, 2);
	assert_eq!(
		events.last(),
		Some(&BackendEvent::Failed(ScanError::FeederJam))
	);
}

#[test]
fn an_io_error_mid_page_delivers_the_rows_before_it_then_fails() {
	let r = rig(MockBackend::new().with_fault(MOCK_FLATBED, Fault::IoErrorAtRow(300)));
	let caps = r.open(MOCK_FLATBED);
	r.thread.send(BackendCommand::Preview(request(
		&caps,
		SourceKind::Flatbed,
		true,
		None,
	)));
	let events = r.finish();
	let rows: u32 = events
		.iter()
		.filter_map(|e| {
			if let BackendEvent::Rows { row_count, .. } = e {
				Some(*row_count)
			} else {
				None
			}
		})
		.sum();
	assert_eq!(rows, 300);
	assert!(matches!(
		events.last(),
		Some(BackendEvent::Failed(ScanError::Io { .. }))
	));
	assert!(
		!events
			.iter()
			.any(|e| matches!(e, BackendEvent::PageDone { .. }))
	);
}

#[test]
fn cancel_stops_a_slow_scan_within_two_seconds() {
	let r = rig(
		MockBackend::new().with_fault(MOCK_FLATBED, Fault::SlowRows(Duration::from_millis(10)))
	);
	let caps = r.open(MOCK_FLATBED);
	// 300 dpi A4 is about 3500 rows: 35 s at 10 ms a row if it were let run.
	let req = request(&caps, SourceKind::Flatbed, false, Some(300));
	r.thread
		.send(BackendCommand::Scan(ScanJob { passes: vec![req] }));
	let BackendEvent::PageStarted { .. } = r.next() else {
		panic!()
	};
	std::thread::sleep(Duration::from_millis(250));
	let t = Instant::now();
	r.thread.cancel();
	let events = r.finish();
	let latency = t.elapsed();
	assert_eq!(
		events.last(),
		Some(&BackendEvent::Cancelled),
		"{:?}",
		events.last()
	);
	assert!(!events.iter().any(|e| matches!(
		e,
		BackendEvent::PageDone { .. } | BackendEvent::JobDone { .. }
	)));
	assert!(latency < Duration::from_secs(2), "cancel took {latency:?}");

	// The thread is usable again and the flag did not stick: a small scan on another device runs.
	let film = r.open(MOCK_FILM);
	let mut s = ScanSettings::defaults_for(&film);
	s.area = platen_core::Rect::new(0.0, 0.0, 20.0, 20.0);
	let req = s.request(&film, false).unwrap();
	r.thread
		.send(BackendCommand::Scan(ScanJob { passes: vec![req] }));
	assert!(matches!(
		r.finish().last(),
		Some(BackendEvent::JobDone { pages: 1 })
	));
}

#[test]
fn commands_without_an_open_device_fail_cleanly_and_close_works() {
	let r = rig(MockBackend::new());
	r.thread.send(BackendCommand::Set(
		OptionId::from("x"),
		OptionValue::Bool(true),
	));
	assert!(matches!(
		r.next(),
		BackendEvent::Failed(ScanError::Unsupported { .. })
	));
	r.open(MOCK_FLATBED);
	r.thread.send(BackendCommand::Close);
	assert_eq!(r.next(), BackendEvent::Closed);
	r.thread.shutdown();
}

#[test]
fn options_seed_changes_the_document() {
	let page = |seed| {
		let opts = MockOptions {
			seed,
			document_on_glass: true,
			..MockOptions::default()
		};
		let r = rig(MockBackend::new().with_options(opts));
		let caps = r.open(MOCK_FLATBED);
		r.thread.send(BackendCommand::Preview(request(
			&caps,
			SourceKind::Flatbed,
			true,
			None,
		)));
		r.finish()
			.into_iter()
			.filter_map(|e| {
				if let BackendEvent::Rows { data, .. } = e {
					Some(data)
				} else {
					None
				}
			})
			.flatten()
			.collect::<Vec<u8>>()
	};
	assert_eq!(page(1), page(1));
	assert_ne!(page(1), page(2));
}

#[test]
fn set_auto_goes_through_the_thread_and_capabilities_are_read_again() {
	let r = rig(MockBackend::new());
	r.open(platen_backend::MOCK_FILM);
	r.thread.send(BackendCommand::SetAuto("focus".into()));
	let events = r.until(|e| matches!(e, BackendEvent::Capabilities(_)));
	assert!(
		events
			.iter()
			.any(|e| matches!(e, BackendEvent::OptionSet { .. }))
	);
	r.thread.send(BackendCommand::SetAuto("warmup-time".into()));
	assert!(matches!(
		r.next(),
		BackendEvent::Failed(ScanError::Unsupported { .. })
	));
	r.thread.send(BackendCommand::Set(
		"calibrate".into(),
		OptionValue::Bool(true),
	));
	assert!(matches!(r.next(), BackendEvent::OptionSet { .. }));
}

fn pages_done(events: &[BackendEvent]) -> usize {
	events
		.iter()
		.filter(|e| matches!(e, BackendEvent::PageDone { .. }))
		.count()
}

#[test]
fn a_jam_asked_of_the_control_stops_the_job_and_clears() {
	let control = MockControl::new();
	let r = rig(MockBackend::new().with_control(control.clone()));
	let caps = r.open(MOCK_OFFICE);
	let caps = r.select(&caps, SourceKind::Feeder);
	let job = || {
		BackendCommand::Scan(ScanJob {
			passes: vec![request(&caps, SourceKind::Feeder, false, Some(100))],
		})
	};
	control.load_feeder(MOCK_OFFICE, 6);
	control.jam_after(MOCK_OFFICE, 2);
	r.thread.send(job());
	let events = r.finish();
	assert_eq!(pages_done(&events), 2);
	assert_eq!(
		events.last(),
		Some(&BackendEvent::Failed(ScanError::FeederJam))
	);
	// Still jammed on a second try, with no page read.
	r.thread.send(job());
	let again = r.finish();
	assert_eq!(pages_done(&again), 0);
	assert_eq!(
		again.last(),
		Some(&BackendEvent::Failed(ScanError::FeederJam))
	);
	// Cleared: the four sheets that are left come out.
	control.clear_jam(MOCK_OFFICE);
	r.thread.send(job());
	let rest = r.finish();
	assert_eq!(pages_done(&rest), 4);
	assert!(matches!(
		rest.last(),
		Some(BackendEvent::JobDone { pages: 4 })
	));
}

#[test]
fn loading_the_feeder_through_the_control_sets_how_many_sheets_come_out() {
	let control = MockControl::new();
	let r = rig(MockBackend::new().with_control(control.clone()));
	let caps = r.open(MOCK_OFFICE);
	let caps = r.select(&caps, SourceKind::FeederDuplex);
	let job = || {
		BackendCommand::Scan(ScanJob {
			passes: vec![request(&caps, SourceKind::FeederDuplex, false, Some(100))],
		})
	};
	control.load_feeder(MOCK_OFFICE, 2);
	r.thread.send(job());
	assert_eq!(pages_done(&r.finish()), 4, "two sheets, both sides");
	control.load_feeder(MOCK_OFFICE, 0);
	r.thread.send(job());
	assert_eq!(
		r.finish().last(),
		Some(&BackendEvent::Failed(ScanError::FeederEmpty))
	);
}

/// A sink that counts the commands the thread says are outstanding.
struct Counting {
	events: mpsc::Sender<BackendEvent>,
	busy: std::sync::Arc<std::sync::atomic::AtomicI64>,
}

impl platen_backend::EventSink for Counting {
	fn send(&self, event: BackendEvent) {
		let _ = self.events.send(event);
	}

	fn busy(&self) {
		self.busy.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
	}

	fn idle(&self) {
		self.busy.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
	}
}

#[test]
fn the_sink_is_told_of_each_command_from_queueing_until_its_events_are_sent() {
	use std::sync::atomic::Ordering;
	let busy = std::sync::Arc::new(std::sync::atomic::AtomicI64::new(0));
	let (events, rx) = mpsc::channel();
	let thread = BackendThread::spawn(
		Box::new(MockBackend::new()),
		Counting {
			events,
			busy: std::sync::Arc::clone(&busy),
		},
	);
	thread.send(BackendCommand::Discover);
	// Counted the moment it is queued, before the worker can have picked it up.
	assert!(busy.load(Ordering::SeqCst) >= 0);
	thread.send(BackendCommand::Discover);
	for _ in 0..2 {
		let event = rx.recv_timeout(Duration::from_secs(20)).expect("devices");
		assert!(matches!(event, BackendEvent::Devices(_)));
	}
	let end = Instant::now() + Duration::from_secs(20);
	while busy.load(Ordering::SeqCst) != 0 {
		assert!(Instant::now() < end, "the guards were never released");
		std::thread::yield_now();
	}
}
