// The review: the model, its messages and the update that runs a preview scan and edits selections.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The preview pane's behaviour (`docs/ui.md`, "The preview pane"; WP-PLT-6 and WP-PLT-7). The pane is Lintel's
//! `ImageView`: it draws the glass, the picture as it builds up, the scan line and the marquees, and reports what the
//! person did. This module owns the model the viewer is controlled by ([`PreviewState`]: the picture, the zoom and pan,
//! the selections and which is active) and the messages ([`CanvasMsg`]); the view is `view/preview.rs`.
//!
//! **Selections and the Area section.** While a selection is active, the Area section's numbers, the Size, orientation
//! and Rotate controls and the readout all describe that selection: the form's scan area is kept equal to the active
//! selection's rectangle, and an edit to either side is copied to the other (`sync_*`). With none active the Area section
//! edits the scan area as before. Every geometry change is also noted in [`PreviewState::changes`] with whether it is
//! still in progress (a drag) or settled (a release, a typed value, a key step), for the adjustments to follow.

pub mod adjusted;
pub mod badge;
pub mod detect;
pub mod items;
pub mod picture;
pub mod readout;
pub mod selections;
pub mod transform;

use lintel_core::geometry::{Point, Rect as ViewRect};
use lintel_core::task::Task;
use lintel_i18n::UiText;
use lintel_widgets::image_view::{MarqueeEvent, View, Zoom};
use lintel_widgets::marquee::{Marquee, MarqueeId, MarqueeRect};
use lintel_widgets::toast::{Toast, ToastTone};
use platen_backend::BackendEvent;
use platen_core::{Rect, Rotation, Selection};

use crate::app::Platen;
use crate::i18n::{t, ui};
use crate::msg::{Msg, Pane};
use crate::settings::SizeChoice;
use crate::settings::form::Touched;

pub use picture::Picture;
pub use selections::{Item, MAX_SELECTIONS, Selections};

/// How far a preview has got.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Phase {
	/// No preview is running and there is no picture, or it was cancelled.
	Idle,
	/// A preview is running: rows are arriving.
	Previewing,
	/// Cancel was asked for and the scanner has not stopped yet.
	Cancelling,
	/// A preview finished and its picture is on the glass.
	Done,
	/// A preview failed.
	Failed,
}

/// One geometry change of one selection, for whatever measures or renders from the selection's pixels.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct GeometryChange {
	/// The selection that changed.
	pub id: u64,
	/// `false` while a drag is still going; `true` for a release, a typed value or a key step.
	pub settled: bool,
}

/// The most changes kept before the oldest are dropped.
const CHANGE_LOG: usize = 256;

/// What the toast after a change to the selections offers to undo.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Offer {
	/// "Selection removed".
	Removed,
	/// "n items found".
	Found(usize),
}

/// A message from the preview pane or the tool strip.
#[derive(Clone, Debug)]
pub enum CanvasMsg {
	/// The viewer's zoom or pan changed.
	View(View),
	/// The person did something to the marquees.
	Marquee(MarqueeEvent),
	/// The pointer moved over the glass (in millimetres), or left it.
	Pointer(Option<Point>),
	/// Add a selection, centred.
	Add,
	/// Copy the active selection.
	Duplicate,
	/// Remove the active selection.
	Remove,
	/// Remove every selection.
	RemoveAll,
	/// One selection over the whole glass.
	SelectAll,
	/// Tick or untick the selection at this position in the list.
	TickAt(usize),
	/// Turn the active selection's output by a quarter turn (true: clockwise).
	Turn(bool),
	/// Zoom in one step.
	ZoomIn,
	/// Zoom out one step.
	ZoomOut,
	/// Fit the glass.
	ZoomFit,
	/// 100%.
	ZoomActual,
	/// Fit the active selection.
	ZoomSelection,
	/// Cancel the running preview.
	Cancel,
	/// Show or hide the failed preview's technical details.
	Details,
	/// Escape: cancel a running preview, else deselect.
	Escape,
}

/// What the form was asked to change, for the selection to follow.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum FormEdit {
	/// Not something a selection mirrors.
	None,
	/// One of the four Area numbers, or Lock.
	Area,
	/// Orientation or Size: a paper size resizes the selection, or makes one.
	Size,
	/// The Rotate control.
	Rotate,
	/// Straighten: detected selections swap between the tilted and the upright geometry.
	Straighten,
}

impl FormEdit {
	/// What `message` changes.
	pub fn of(message: &Msg) -> FormEdit {
		use crate::msg::{NumberField, Pick};
		match message {
			Msg::Number(NumberField::Area(_), _) => FormEdit::Area,
			Msg::Orientation(_) | Msg::Pick(Pick::Size, _) => FormEdit::Size,
			Msg::Rotate(_) => FormEdit::Rotate,
			Msg::Straighten(_) => FormEdit::Straighten,
			_ => FormEdit::None,
		}
	}
}

/// What the preview pane holds.
#[derive(Clone, Debug)]
pub struct PreviewState {
	phase: Phase,
	picture: Option<Picture>,
	selections: Selections,
	view: View,
	pointer: Option<Point>,
	/// What a drag in progress proposes, for the readout and the Area numbers.
	live: Vec<(MarqueeId, MarqueeRect)>,
	changes: Vec<GeometryChange>,
	/// The one undo and redo history (`crate::history`).
	history: crate::history::History,
	/// Set when a removal or a detection has just changed the list, until the toast that offers its Undo is queued.
	undo_offered: Option<Offer>,
	/// Detection: the shared pixels, what it proposed and what Auto measured for it.
	detect: detect::DetectState,
	pub(crate) limit_hit: bool,
	error: Option<String>,
	/// The plain-words reason a failed preview shows (P24), from the error.
	reason: Option<crate::i18n::Key>,
	/// Whether the failed preview's technical details are showing.
	details: bool,
}

impl PreviewState {
	/// A different scanner (or none) is in use: the picture and the selections belong to the old one's glass.
	pub(crate) fn reset_for_scanner(&mut self) {
		*self = PreviewState::default();
	}
}

impl Default for PreviewState {
	fn default() -> Self {
		PreviewState {
			phase: Phase::Idle,
			picture: None,
			selections: Selections::default(),
			view: View::FIT,
			pointer: None,
			live: Vec::new(),
			changes: Vec::new(),
			history: crate::history::History::default(),
			undo_offered: None,
			detect: detect::DetectState::default(),
			limit_hit: false,
			error: None,
			reason: None,
			details: false,
		}
	}
}

impl PreviewState {
	/// How far the preview has got.
	pub fn phase(&self) -> Phase {
		self.phase
	}

	/// Whether a preview is running or being cancelled.
	pub fn busy(&self) -> bool {
		matches!(self.phase, Phase::Previewing | Phase::Cancelling)
	}

	/// The picture, once a preview has begun.
	pub fn picture(&self) -> Option<&Picture> {
		self.picture.as_ref()
	}

	/// The selections.
	pub fn selections(&self) -> &Selections {
		&self.selections
	}

	/// The selections, writable (the tests fill them).
	pub fn selections_mut(&mut self) -> &mut Selections {
		&mut self.selections
	}

	/// The zoom and pan.
	pub fn view(&self) -> View {
		self.view
	}

	/// Where the pointer is over the glass, in millimetres.
	pub fn pointer(&self) -> Option<Point> {
		self.pointer
	}

	/// The pointer's place as a pair of millimetres.
	pub fn pointer_mm(&self) -> Option<(f64, f64)> {
		self.pointer.map(|p| (p.x, p.y))
	}

	/// What a drag in progress proposes.
	pub fn live(&self) -> &[(MarqueeId, MarqueeRect)] {
		&self.live
	}

	/// Detection's state.
	pub fn detect_state(&self) -> &detect::DetectState {
		&self.detect
	}

	/// The geometry changes since they were last taken, oldest first.
	pub fn changes(&self) -> &[GeometryChange] {
		&self.changes
	}

	/// Takes the geometry changes, leaving none.
	pub fn take_changes(&mut self) -> Vec<GeometryChange> {
		std::mem::take(&mut self.changes)
	}

	/// Whether the last attempt to add a selection was refused for the limit.
	pub fn limit_hit(&self) -> bool {
		self.limit_hit
	}

	/// The scanner's own words for why a preview failed.
	pub fn error(&self) -> Option<&str> {
		self.error.as_deref()
	}

	/// The failed preview's reason in plain words.
	pub fn reason(&self) -> Option<crate::i18n::Key> {
		self.reason
	}

	/// Whether the failed preview's technical details are showing.
	pub fn details_open(&self) -> bool {
		self.details
	}

	/// Whether there is a step to undo.
	pub fn can_undo(&self) -> bool {
		self.history.can_undo()
	}

	/// Whether there is a step to redo.
	pub fn can_redo(&self) -> bool {
		self.history.can_redo()
	}

	/// The undo and redo history.
	pub fn history(&self) -> &crate::history::History {
		&self.history
	}

	pub(crate) fn history_mut(&mut self) -> &mut crate::history::History {
		&mut self.history
	}

	/// The picture's pixels per millimetre (75 dpi until a picture says otherwise).
	pub fn pixels_per_mm(&self) -> f64 {
		f64::from(self.picture.as_ref().map_or(75, Picture::dpi)) / 25.4
	}

	/// The share of the picture received, 0 to 1.
	pub fn fraction(&self) -> f32 {
		self.picture.as_ref().map_or(0.0, Picture::fraction)
	}

	/// The whole percent for the footer and the status bar.
	pub fn percent(&self) -> u32 {
		(self.fraction() * 100.0).floor() as u32
	}

	pub(crate) fn note(&mut self, id: u64, settled: bool) {
		if self.changes.len() >= CHANGE_LOG {
			self.changes.remove(0);
		}
		self.changes.push(GeometryChange { id, settled });
	}
}

impl Platen {
	/// The preview pane's state.
	pub fn preview_state(&self) -> &PreviewState {
		&self.preview
	}

	/// The preview pane's state, writable.
	pub fn preview_state_mut(&mut self) -> &mut PreviewState {
		&mut self.preview
	}

	// ----- Running a preview ---------------------------------------------------------------------------------------

	/// Preview was chosen: ask the scanner for the whole glass. Does nothing while one is running or with no scanner.
	pub(crate) fn start_preview(&mut self) {
		if self.preview.busy()
			|| self.job.busy()
			|| self.form.feeder()
			|| self.thread.is_none()
			|| self.state != crate::backend::State::Ready
		{
			return;
		}
		let Some(request) = self.form.preview_request() else {
			return;
		};
		self.preview.phase = Phase::Previewing;
		self.preview.picture = None;
		self.preview.error = None;
		self.preview.details = false;
		self.preview.live.clear();
		self.preview.detect.new_preview();
		self.preview.history.clear();
		self.send(vec![platen_backend::BackendCommand::Preview(request)]);
	}

	/// Cancels the running preview: the scanner stops and the answer comes back as `Cancelled`.
	pub(crate) fn cancel_preview(&mut self) {
		if self.preview.phase != Phase::Previewing {
			return;
		}
		self.preview.phase = Phase::Cancelling;
		if let Some(thread) = &self.thread {
			thread.cancel();
		}
	}

	/// What the backend thread said about a preview. Returns whether the event is fully dealt with; a failure is also left
	/// for the settings column's notice.
	pub(crate) fn preview_event(&mut self, event: &BackendEvent) -> bool {
		let glass = self.glass_mm();
		match event {
			BackendEvent::PageStarted {
				job: platen_backend::JobKind::Preview,
				params,
				..
			} => {
				self.preview.history.clear();
				self.preview.picture = Picture::new(*params, glass);
				self.preview.phase = Phase::Previewing;
				self.preview.error = None;
				self.preview.view = View::FIT;
				true
			}
			BackendEvent::Rows {
				first_row, data, ..
			} if self.preview.phase == Phase::Previewing => {
				if let Some(picture) = &mut self.preview.picture {
					picture.write(*first_row, data);
					picture.refresh();
				}
				true
			}
			BackendEvent::PageDone { .. } if self.preview.busy() => true,
			BackendEvent::JobDone { .. } if self.preview.phase == Phase::Previewing => {
				if let Some(picture) = &mut self.preview.picture {
					picture.refresh();
				}
				let raster = self.preview.picture.as_ref().and_then(Picture::raster);
				self.preview.detect.preview_done(raster);
				self.preview.phase = Phase::Done;
				self.preview.view = View::FIT;
				true
			}
			BackendEvent::Cancelled if self.preview.busy() => {
				self.preview.phase = Phase::Idle;
				self.preview.picture = None;
				true
			}
			BackendEvent::Failed(error) if self.preview.busy() => {
				self.preview.phase = Phase::Failed;
				self.preview.picture = None;
				self.preview.error = Some(error.to_string());
				self.preview.reason = Some(reason_key(error));
				self.preview.details = false;
				false
			}
			_ => false,
		}
	}

	// ----- The selection and the form ------------------------------------------------------------------------------

	/// The selection is active (or none is): the form shows it. With one, the scan area is its rectangle and Rotate its
	/// turn; with none, the area goes back to where Size says.
	pub(crate) fn sync_form_from_active(&mut self) {
		for field in crate::settings::AreaField::ALL {
			self.form.drafts.remove(field.key());
		}
		match self.preview.selections.active().map(|item| item.sel) {
			Some(sel) => {
				let differs = self.form.settings.area != sel.rect;
				self.form.settings.area = sel.rect;
				self.form.rotate = usize::from(sel.rotation.count());
				if differs
					&& matches!(
						self.form.size,
						SizeChoice::Paper(_) | SizeChoice::WholeGlass
					) {
					self.form.size = SizeChoice::Custom;
				}
			}
			None => self.form.restore_size(),
		}
	}

	/// The form's area and rotation are copied to the active selection, kept inside the glass.
	fn sync_active_from_form(&mut self) {
		let area = self.form.glass();
		let Some(id) = self.preview.selections.active_id() else {
			return;
		};
		let rotation = Rotation::quarters(self.form.rotate as u8);
		let wanted = self.form.settings.area;
		if let Some(item) = self.preview.selections.get_mut(id) {
			item.sel.rect = wanted;
			item.sel.rotation = rotation;
			item.sel.clamp_to(&area);
			self.form.settings.area = item.sel.rect;
		}
		self.preview.note(id, true);
	}

	/// A control the selection mirrors was edited.
	pub(crate) fn after_form_edit(&mut self, edit: FormEdit) {
		match edit {
			FormEdit::None => {}
			FormEdit::Area | FormEdit::Rotate => self.sync_active_from_form(),
			FormEdit::Size => self.size_applied(),
			FormEdit::Straighten => self.apply_straighten(),
		}
	}

	/// A Size or Orientation was chosen. A paper size or the whole glass resizes the active selection, or makes one.
	fn size_applied(&mut self) {
		if !matches!(
			self.form.size,
			SizeChoice::Paper(_) | SizeChoice::WholeGlass
		) {
			return;
		}
		if self.preview.selections.active().is_some() {
			self.sync_active_from_form();
		} else if let Some(id) = self.add_selection(self.form.settings.area) {
			self.preview.note(id, true);
		}
	}

	/// Adds a ticked selection starting from the adjustment defaults, keeping it inside the glass. Notes the limit when it
	/// is reached.
	fn add_selection(&mut self, rect: Rect) -> Option<u64> {
		let area = self.form.glass();
		let mut sel = Selection::with_defaults(rect, &self.form.settings.adjust_defaults);
		sel.clamp_to(&area);
		match self.preview.selections.add_selection(sel) {
			Some(id) => {
				self.preview.limit_hit = false;
				self.sync_form_from_active();
				Some(id)
			}
			None => {
				self.preview.limit_hit = true;
				None
			}
		}
	}

	/// The zoom list entry `index` was chosen.
	pub(crate) fn zoom_pick(&mut self, index: usize) {
		self.preview.view = transform::view_for_pick(index, self.preview.view);
	}

	/// Steps the zoom about the middle of the viewer.
	fn zoom_step(&mut self, steps: i32) {
		let geometry = transform::geometry(self);
		self.preview.view = self.preview.view.step(steps, None, &geometry);
	}

	/// Fits the active selection (its tilted box) to the viewer.
	fn zoom_to_selection(&mut self, id: Option<u64>) {
		let Some(item) = id
			.and_then(|id| self.preview.selections.get(id))
			.or_else(|| self.preview.selections.active())
		else {
			return;
		};
		let b = item.sel.bounding_box();
		let rect = ViewRect::new(b.x, b.y, b.right(), b.bottom());
		self.preview.view = View::fit_rect(rect, &transform::geometry(self));
	}

	/// A removal is about to happen: its toast will offer Undo (the step itself is the history's, from `update`).
	pub(crate) fn remember(&mut self) {
		self.preview.undo_offered = Some(Offer::Removed);
	}

	// ----- Messages ------------------------------------------------------------------------------------------------

	/// Handles a message from the pane or the tool strip.
	pub(crate) fn canvas_update(&mut self, message: CanvasMsg) -> Task<Msg> {
		let area = self.form.glass();
		match message {
			CanvasMsg::View(view) => self.preview.view = view,
			CanvasMsg::Pointer(point) => self.preview.pointer = point,
			CanvasMsg::Marquee(event) => self.marquee_event(event),
			CanvasMsg::Add => {
				if !self.preview.busy() {
					self.add_selection(selections::centred_quarter(&area));
				}
			}
			CanvasMsg::Duplicate => {
				if !self.preview.busy() {
					match self.preview.selections.duplicate_active(&area) {
						Some(id) => {
							self.preview.limit_hit = false;
							self.sync_form_from_active();
							self.preview.note(id, true);
						}
						None if self.preview.selections.active().is_some() => {
							self.preview.limit_hit = true;
						}
						None => {}
					}
				}
			}
			CanvasMsg::Remove => {
				if let Some(id) = self.preview.selections.active_id() {
					self.remove(&[id]);
				}
			}
			CanvasMsg::RemoveAll => {
				if !self.preview.selections.is_empty() {
					self.remember();
					self.preview.selections.clear();
					self.preview.limit_hit = false;
					self.sync_form_from_active();
				}
			}
			CanvasMsg::SelectAll => {
				if !self.preview.busy() {
					let whole = area.rect();
					match self.preview.selections.active_id() {
						Some(id) if self.preview.selections.len() == 1 => {
							if let Some(item) = self.preview.selections.get_mut(id) {
								item.sel.rect = whole;
								item.sel.angle_deg = 0.0;
							}
							self.sync_form_from_active();
							self.preview.note(id, true);
						}
						_ => {
							if let Some(id) = self.add_selection(whole) {
								self.preview.note(id, true);
							}
						}
					}
				}
			}
			CanvasMsg::TickAt(index) => {
				if let Some(id) = self
					.preview
					.selections
					.items()
					.get(index)
					.map(|item| item.id)
				{
					self.preview.selections.toggle(id);
				}
			}
			CanvasMsg::Turn(clockwise) => {
				if let Some(id) = self.preview.selections.active_id() {
					self.preview.selections.turn(id, clockwise);
					self.sync_form_from_active();
					self.preview.note(id, true);
				}
			}
			CanvasMsg::ZoomIn => self.zoom_step(1),
			CanvasMsg::ZoomOut => self.zoom_step(-1),
			CanvasMsg::ZoomFit => self.preview.view = View::FIT,
			CanvasMsg::ZoomActual => {
				self.preview.view = View {
					zoom: Zoom::Scale(1.0),
					centre: self.preview.view.centre,
				};
			}
			CanvasMsg::ZoomSelection => self.zoom_to_selection(None),
			CanvasMsg::Cancel => {
				self.cancel_preview();
				self.cancel_job();
			}
			CanvasMsg::Details => self.preview.details = !self.preview.details,
			CanvasMsg::Escape => {
				if self.job.busy() {
					self.cancel_job();
				} else if self.preview.phase == Phase::Previewing {
					self.cancel_preview();
				} else if self.preview.selections.active().is_some() {
					self.preview.selections.activate(None);
					self.sync_form_from_active();
				}
			}
		}
		self.offer_undo()
	}

	/// Queues the "Selection removed" toast with its Undo button after a removal, replacing an older one.
	pub(crate) fn offer_undo(&mut self) -> Task<Msg> {
		let Some(offer) = self.preview.undo_offered.take() else {
			return Task::none();
		};
		if let Offer::Found(count) = offer {
			return self.found_toast(count, true);
		}
		self.clear_undo_toast();
		let toast = Toast::new(
			ToastTone::Info,
			ui(crate::i18n::keys::PLATEN_PREVIEW_TOAST_REMOVED),
		)
		.action(
			ui(crate::i18n::keys::PLATEN_PREVIEW_TOAST_UNDO),
			Msg::History(crate::history::HistoryMsg::Undo),
		)
		.lasts(None);
		let (id, announce) = self.toasts.push(toast);
		self.undo_toast = Some(id);
		announce
	}

	/// Takes the undo toast down, when there is one.
	pub(crate) fn clear_undo_toast(&mut self) {
		if let Some(id) = self.undo_toast.take() {
			self.toasts.dismiss(id);
		}
	}

	fn remove(&mut self, ids: &[u64]) {
		if ids.is_empty() {
			return;
		}
		self.remember();
		self.preview.selections.remove(ids);
		self.preview.limit_hit = false;
		self.sync_form_from_active();
	}

	/// What the viewer reported about the marquees.
	fn marquee_event(&mut self, event: MarqueeEvent) {
		if self.preview.busy() || self.job.busy() {
			return;
		}
		let area = self.form.glass();
		match event {
			MarqueeEvent::Changing(list) => {
				for (id, rect) in &list {
					if id.0 == lintel_widgets::marquee::Drag::NEW.0 {
						continue;
					}
					self.preview.note(id.0, false);
					if self.preview.selections.active_id() == Some(id.0) {
						self.form.settings.area = selections::to_selection_geometry(*rect).0;
					}
				}
				self.preview.live = list;
			}
			MarqueeEvent::Changed(list) => {
				self.preview.live.clear();
				for (id, rect) in list {
					self.preview.selections.set_geometry(id.0, rect, &area);
					self.preview.note(id.0, true);
					// Dragging or nudging a selection made it a custom size.
					self.form.touched.insert(Touched::Size);
					self.form.size = SizeChoice::Custom;
				}
				self.sync_form_from_active();
			}
			MarqueeEvent::Cancelled => {
				self.preview.live.clear();
				self.sync_form_from_active();
			}
			MarqueeEvent::Create(rect) => {
				let rect = selections::to_selection_geometry(rect).0;
				if let Some(id) = self.add_selection(rect) {
					self.preview.note(id, true);
				}
			}
			MarqueeEvent::Activate(id) => {
				self.preview.selections.activate(id.map(|id| id.0));
				self.sync_form_from_active();
			}
			MarqueeEvent::Select(ids) => {
				self.preview.selections.activate(ids.first().map(|id| id.0));
				self.sync_form_from_active();
			}
			MarqueeEvent::Remove(ids) => {
				let ids: Vec<u64> = ids.iter().map(|id| id.0).collect();
				self.remove(&ids);
			}
			MarqueeEvent::Toggle(id) => self.preview.selections.toggle(id.0),
			MarqueeEvent::Open(Some(id)) => {
				self.preview.selections.activate(Some(id.0));
				self.sync_form_from_active();
				self.zoom_to_selection(Some(id.0));
			}
			MarqueeEvent::Open(None) => {}
		}
	}

	/// Starting a preview in the stacked layout shows the Preview tab.
	pub(crate) fn show_preview_pane(&mut self) {
		if self.layout() == crate::layout::Layout::Stacked {
			self.pane = Pane::Preview;
		}
	}

	/// The selections as the viewer draws them, in output order: a chip with the number and a tick, the arrow for the
	/// output's rotation, and the name and description assistive technology reads.
	pub fn marquees(&self) -> Vec<Marquee> {
		let count = self.preview.selections.len();
		self.preview
			.selections
			.items()
			.iter()
			.enumerate()
			.map(|(index, item)| {
				let position = index + 1;
				let sel = &item.sel;
				let live = self
					.preview
					.live
					.iter()
					.find(|(id, _)| id.0 == item.id)
					.map(|(_, rect)| *rect);
				let name = t(crate::i18n::keys::PLATEN_PREVIEW_SELECTION_NAME)
					.arg("index", position)
					.arg("count", count)
					.ui();
				Marquee {
					id: MarqueeId(item.id),
					rect: live.unwrap_or_else(|| selections::marquee_rect(sel)),
					chip: Some(UiText::data(badge::chip_text(
						self,
						position,
						item.id,
						&sel.adjust,
					))),
					checked: Some(sel.included),
					turn: selections::quarter(sel.rotation),
					name,
					description: Some(readout::describe(self, sel)),
					locked: false,
				}
			})
			.collect()
	}

	/// The point a pointer event reports, in millimetres, kept for the readout.
	pub fn pointer_mm(&self) -> Option<(f64, f64)> {
		self.preview.pointer.map(|p| (p.x, p.y))
	}
}

/// Why a preview failed, in plain words.
fn reason_key(error: &platen_core::ScanError) -> crate::i18n::Key {
	use crate::i18n::keys;
	use platen_core::ScanError;
	match error {
		ScanError::CoverOpen => keys::PLATEN_PREVIEW_FAILED_COVER,
		ScanError::Busy => keys::PLATEN_PREVIEW_FAILED_BUSY,
		ScanError::Offline | ScanError::NoDevices | ScanError::Io { .. } => {
			keys::PLATEN_PREVIEW_FAILED_OFFLINE
		}
		ScanError::OutOfMemory => keys::PLATEN_PREVIEW_FAILED_MEMORY,
		_ => keys::PLATEN_PREVIEW_FAILED_OTHER,
	}
}
