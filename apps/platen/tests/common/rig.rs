// A window with a finished mock preview and selections on it, for the polish tests.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

#![allow(dead_code)]

use std::sync::Arc;
use std::time::{Duration, Instant};

use lintel_core::geometry::{Point, Size};
use lintel_test::Harness;
use lintel_tokens::ThemeId;
use lintel_widgets::image_view::MarqueeEvent;
use lintel_widgets::marquee::MarqueeRect;
use platen_app::Platen;
use platen_app::msg::{Detail, Msg, View};
use platen_app::preview::CanvasMsg;
use platen_backend::{Backend, BackendEvent, JobKind, MOCK_FLATBED, MockBackend};
use platen_output::MemFs;

use super::app_with;

/// A window with a finished preview of the mock's glass, in `detail`, in a theme and locale.
pub struct Rig {
	/// The window.
	pub ui: Harness<Platen>,
	/// The page the mock's preview describes.
	pub params: platen_core::PageParams,
}

impl Rig {
	/// The window at `width` by `height`.
	pub fn new(detail: Detail, theme: ThemeId, locale: &str, width: f64, height: f64) -> Rig {
		let fs = MemFs::new();
		fs.add_dir("/home/ada/Pictures/Scans");
		let source = app_with(MOCK_FLATBED, detail, height)
			.with_fs(Arc::new(fs))
			.with_dirs(platen_output::UserDirs {
				home: Some("/home/ada".into()),
				pictures: Some("/home/ada/Pictures".into()),
			})
			.with_detect_sink(Arc::new(|_| {}));
		let mut backend = MockBackend::new();
		let info = backend
			.discover()
			.unwrap()
			.into_iter()
			.find(|device| device.id.0 == MOCK_FLATBED)
			.unwrap();
		let mut device = backend.open(&info.id).unwrap();
		let mut stream = device
			.start(&source.form().preview_request().unwrap())
			.unwrap();
		let params = stream.params();
		let mut data = Vec::new();
		while stream.read_rows(&mut data, 64).unwrap() > 0 {}
		let mut ui = Harness::builder()
			.size(width, height)
			.theme(theme)
			.locale(locale)
			.render_frames(false)
			.build(source);
		platen_app::i18n::set_locale(locale);
		ui.pump();
		let mut rig = Rig { ui, params };
		let rows = params.height.unwrap();
		rig.send(Msg::Backend(BackendEvent::PageStarted {
			job: JobKind::Preview,
			page: 0,
			params,
		}));
		rig.send(Msg::Backend(BackendEvent::Rows {
			page: 0,
			first_row: 0,
			row_count: rows,
			data,
		}));
		rig.send(Msg::Backend(BackendEvent::PageDone { page: 0, rows }));
		rig.send(Msg::Backend(BackendEvent::JobDone { pages: 1 }));
		rig
	}

	/// A new preview begins arriving (its first page starts), as it does when Preview is pressed.
	pub fn begin_preview(&mut self) {
		let params = self.params;
		self.send(Msg::Backend(BackendEvent::PageStarted {
			job: JobKind::Preview,
			page: 0,
			params,
		}));
	}

	/// Sends a message and pumps.
	pub fn send(&mut self, message: Msg) {
		self.ui.dispatch(message);
		self.ui.pump();
	}

	/// The app.
	pub fn app(&self) -> &Platen {
		self.ui.app()
	}

	/// Makes `n` selections in a grid on the glass (the last one active), and shows `view`.
	pub fn with_selections(&mut self, n: usize, view: View) -> Vec<u64> {
		let mut ids = Vec::new();
		for index in 0..n {
			let (col, row) = ((index % 3) as f64, (index / 3) as f64);
			let (w, h) = (
				50.0 + 12.0 * (index % 2) as f64,
				60.0 - 8.0 * (index % 3) as f64,
			);
			let (x, y) = (8.0 + col * 62.0, 10.0 + row * 80.0);
			let rect = MarqueeRect {
				centre: Point::new(x + w / 2.0, y + h / 2.0),
				size: Size::new(w, h),
				angle: 0.0,
			};
			self.send(Msg::Canvas(CanvasMsg::Marquee(MarqueeEvent::Create(rect))));
			ids.push(self.app().preview_state().selections().active_id().unwrap());
		}
		self.send(Msg::View(view));
		self.settle();
		ids
	}

	/// Pumps until every picture asked for is shown.
	pub fn settle(&mut self) {
		let end = Instant::now() + Duration::from_secs(20);
		loop {
			self.ui.pump();
			if self.app().render_state().idle() {
				self.ui.pump();
				if self.app().render_state().idle() {
					return;
				}
			}
			assert!(Instant::now() < end, "the worker never finished");
			std::thread::sleep(Duration::from_millis(1));
		}
	}
}
