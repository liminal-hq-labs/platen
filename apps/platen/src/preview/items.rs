// The Items view: one tile per selection, on Lintel's tile grid.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The Items view (`docs/ui.md`, "Items view"). One tile per selection, in output order, each showing the selection's own
//! adjusted picture, straightened and turned, exactly as the scan saves it: the picture is the render worker's
//! [`TileKind::Item`] image (`crate::render`), so this module only places it.
//!
//! - **Selecting a tile makes that selection active** (one piece of state, the selections' active id, shared with the
//!   Glass view's canvas and the settings column).
//! - **The tick** is the selection's scan tick (`included`), separate from the selection.
//! - **Rotate** turns the selection's output by a quarter, **Remove** removes it with the Undo toast; both go through the
//!   canvas's own messages, so the two views cannot disagree.
//! - **Enter or a double-click** returns to Glass and zooms to the selection.
//! - **Not reorderable.** The selections' order is the output order (the file numbering), and the model has no move, so the
//!   grid does not offer one.
//!
//! The grid is a shrinking flex child of the preview pane, so it scrolls itself and follows the keyboard highlight.

use lintel_core::element::Element;
use lintel_core::layout::{Align, Dim, Padding, Space, column};
use lintel_i18n::UiText;
use lintel_widgets::tile_grid::{ItemId, Selection, Tile, TileAction, TileGrid, TileLayout};

use super::CanvasMsg;
use crate::app::Platen;
use crate::i18n::{keys, t, ui};
use crate::msg::{Msg, View};
use crate::render::TileKind;

/// The narrowest a tile may be, in logical pixels: wide enough for the tick, the badge and both buttons.
pub const TILE_MIN_WIDTH: f32 = 168.0;

/// What the Items view sends.
#[derive(Clone, Debug, PartialEq)]
pub enum ItemsMsg {
	/// A tile was selected: its selection is now the active one. `None` leaves the active selection as it is.
	Select(Option<ItemId>),
	/// A tile's tick was flipped.
	Tick(ItemId, bool),
	/// A tile's Rotate or Remove button, or Delete on it.
	Action(ItemId, TileAction),
	/// Enter or a double-click: back to Glass, zoomed to the selection.
	Open(ItemId),
}

/// The Items view's body: the grid, or the empty state while there are no selections.
pub fn view(app: &Platen) -> Element<Msg> {
	let selections = app.preview.selections();
	if selections.is_empty() {
		return empty(app);
	}
	let count = selections.len();
	let names = app.item_file_names();
	let render = app.render_state();
	let mut next_name = 0;
	let tiles: Vec<Tile> = selections
		.items()
		.iter()
		.enumerate()
		.map(|(index, item)| {
			let sel = &item.sel;
			let position = index + 1;
			let name = t(keys::PLATEN_ITEMS_TILE)
				.arg("index", position)
				.arg("count", count)
				.ui();
			let file = if sel.included {
				next_name += 1;
				names.get(next_name - 1).cloned()
			} else {
				None
			};
			let mut tile = Tile::new(item.id, name)
				.caption(super::badge::tile_caption(position, &sel.adjust))
				.detail(detail(sel))
				.description(description(app, sel, file))
				.checked(sel.included);
			if let Some(image) = render.tile(item.id, TileKind::Item) {
				tile = tile.picture(image.image.clone());
			}
			tile
		})
		.collect();
	let active = selections
		.active_id()
		.map_or_else(Selection::new, Selection::single);
	let grid = TileGrid::new(
		ui(keys::PLATEN_ITEMS_NAME),
		TileLayout::Wrap {
			min_width: TILE_MIN_WIDTH,
		},
		tiles,
	)
	.selection(&active)
	.actions(&[TileAction::Rotate, TileAction::Remove])
	.on_change(|selection| Msg::Items(ItemsMsg::Select(selection.iter().next())))
	.on_activate(|id| Msg::Items(ItemsMsg::Open(id)))
	.on_toggle(|id, on| Msg::Items(ItemsMsg::Tick(id, on)))
	.on_action(|id, action| Msg::Items(ItemsMsg::Action(id, action)));
	// A shrinking flex child with a bounded height: the grid scrolls itself and follows the highlighted tile.
	column([Element::from(grid).grow(1.0).min_height(Dim::Px(0.0))])
		.align(Align::Stretch)
		.padding(Padding::all(Space::S3))
}

/// The empty state: the shared state panel, centred, with no glass outline.
fn empty(_app: &Platen) -> Element<Msg> {
	crate::view::panel::bare(
		ui(keys::PLATEN_PREVIEW_CANVAS_NAME),
		crate::view::panel::content(
			ui(keys::PLATEN_PREVIEW_ITEMS_EMPTY_TITLE),
			vec![crate::view::panel::line(ui(
				keys::PLATEN_PREVIEW_ITEMS_EMPTY_BODY,
			))],
			Vec::new(),
		),
	)
}

/// What assistive technology reads after the tile's name: where the selection is, and the file it will be saved as.
fn description(app: &Platen, sel: &platen_core::Selection, file: Option<String>) -> UiText {
	let base = super::readout::describe(app, sel);
	match file {
		Some(file) => t(keys::PLATEN_ITEMS_DESCRIPTION_FILE)
			.arg("description", base.resolve())
			.arg("file", file)
			.ui(),
		None => base,
	}
}

/// The tile's detail line: the size of the file's picture in millimetres (the output is turned, so a quarter turn swaps the
/// sides). The file name is too long for a tile, so it is in the description assistive technology reads.
fn detail(sel: &platen_core::Selection) -> UiText {
	let (mut width, mut height) = (sel.rect.w, sel.rect.h);
	if sel.rotation.count() % 2 == 1 {
		std::mem::swap(&mut width, &mut height);
	}
	t(keys::PLATEN_ITEMS_DETAIL_SIZE)
		.arg("width", format!("{width:.0}"))
		.arg("height", format!("{height:.0}"))
		.ui()
}

/// The letters the marquee chip carries for an item (A, A+ or M, from `preview::badge`), or `None` for none. The tile
/// spells the same thing out in its caption instead (`badge::tile_caption`).
pub fn adjustment_badge(app: &Platen, id: ItemId) -> Option<UiText> {
	let item = app.preview.selections().get(id)?;
	let tag = super::badge::chip_tag(app, id, &item.sel.adjust);
	if tag.is_empty() {
		None
	} else {
		Some(UiText::data(tag))
	}
}

impl Platen {
	/// Which view the preview pane shows, Glass or Items.
	pub fn shown_view(&self) -> View {
		self.view
	}

	/// The file names the ticked selections will be saved under, in output order (the Resulting name line's names, one for
	/// each ticked selection). Empty when the template is not valid.
	fn item_file_names(&self) -> Vec<String> {
		crate::settings::output::resulting_names(
			&self.form,
			self.fs.as_ref(),
			&self.dirs,
			self.now(),
			&self.scanner_model(),
			self.planned_files(),
		)
		.map(|names| names.into_iter().map(|chosen| chosen.name).collect())
		.unwrap_or_default()
	}

	/// Handles a message from the Items view.
	pub(crate) fn items_update(&mut self, message: ItemsMsg) -> lintel_core::task::Task<Msg> {
		match message {
			ItemsMsg::Select(Some(id)) => {
				self.preview.selections.activate(Some(id));
				self.sync_form_from_active();
				lintel_core::task::Task::none()
			}
			ItemsMsg::Select(None) => lintel_core::task::Task::none(),
			ItemsMsg::Tick(id, on) => {
				if let Some(item) = self.preview.selections.get_mut(id) {
					item.sel.included = on;
				}
				lintel_core::task::Task::none()
			}
			ItemsMsg::Action(id, TileAction::Rotate) => {
				self.preview.selections.activate(Some(id));
				self.canvas_update(CanvasMsg::Turn(true))
			}
			ItemsMsg::Action(id, TileAction::Remove) => {
				self.preview.selections.activate(Some(id));
				self.canvas_update(CanvasMsg::Remove)
			}
			ItemsMsg::Open(id) => {
				self.preview.selections.activate(Some(id));
				self.sync_form_from_active();
				self.view = View::Glass;
				self.zoom_to_selection(Some(id));
				lintel_core::task::Task::none()
			}
		}
	}
}
