// The window's view: title bar, the settings column, the preview pane, the action footer and the status bar.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The window (`docs/ui.md`, "Window anatomy"). [`window`] puts the title bar over a side-by-side or stacked body and
//! the status bar under it; the regions are the settings column, the preview and the status bar, and F6 walks them.
//! Advanced shows the full set of controls (PLT-31); Basic is the filtered view of the same set.

pub mod adjust;
pub mod banner;
pub mod column;
pub mod footer;
pub mod icon;
pub mod menu;
pub mod options;
pub mod pages;
pub mod panel;
pub mod parts;
pub mod preview;
pub mod results;
pub mod status;

use lintel_core::element::Element;
use lintel_core::layout::{Align, Dim, Padding, Space, column, row};
use lintel_core::reference::{Label, LabelTone};
use lintel_i18n::UiText;
use lintel_widgets::dropdown::{Dropdown, DropdownOption};
use lintel_widgets::tabs::{TabItem, tabs};
use lintel_widgets::title_bar::{TitleAlign, TitleBar};
use lintel_widgets::window_buttons::ControlsStyle;

use crate::app::Platen;
use crate::i18n::{Key, keys, ui};
use crate::layout::{self, Layout};
use crate::msg::{Msg, Pane, Pick};

/// The controls style the title bar draws its window buttons in.
pub const STYLE: ControlsStyle = if cfg!(windows) {
	ControlsStyle::Win11
} else {
	ControlsStyle::Gnome
};

/// The title bar's window button style for this platform.
fn title_bar(app: &Platen, start: Element<Msg>) -> Element<Msg> {
	// The centre of the bar is for the document or instance name, which for Platen is the scanner that is open (a data run
	// that reads left to right in any locale). With none it stays empty: the app's name is on the app menu button (owner
	// decision 42). The strip beside the menu button collapses when the window is too narrow for it (PLT-392).
	let bar = TitleBar::new()
		.instance_title(app.instance_name().map(UiText::data_ltr))
		.quick_actions(crate::quick_actions::actions(app))
		.available_width(app.width)
		.appearance(&app.appearance)
		.controls_style(STYLE)
		.title_align(TitleAlign::Center)
		.start(start);
	Element::from(bar)
		.height(Dim::Px(layout::TITLE_HEIGHT))
		.shrink(0.0)
}

/// The window's content.
pub fn window(app: &Platen) -> Element<Msg> {
	let menus = menu::menus(app);
	let start = menu::app_button(&menus);
	let mut top: Vec<Element<Msg>> = vec![title_bar(app, start)];
	match app.layout() {
		Layout::Wide | Layout::Medium => {
			let width = app.column_px().unwrap_or(340.0);
			top.push(
				row([
					column::settings(app, true)
						.width(Dim::Px(width))
						.shrink(0.0),
					preview::pane(app),
				])
				.grow(1.0)
				.align(Align::Stretch)
				.min_width(Dim::Px(0.0))
				.min_height(Dim::Px(0.0)),
			);
		}
		Layout::Stacked => {
			top.push(
				tabs(
					ui(keys::PLATEN_APP_TABS_LABEL),
					[
						TabItem::new(ui(keys::PLATEN_APP_TABS_SETTINGS)),
						TabItem::new(ui(keys::PLATEN_APP_TABS_PREVIEW)),
					],
					usize::from(app.pane == Pane::Preview),
					|index| {
						Msg::Pane(if index == 0 {
							Pane::Settings
						} else {
							Pane::Preview
						})
					},
				)
				.shrink(0.0),
			);
			let body = match app.pane {
				Pane::Settings => column::settings(app, false),
				Pane::Preview => preview::pane(app),
			};
			top.push(body.grow(1.0).min_height(Dim::Px(0.0)));
			top.push(footer::footer(app));
		}
	}
	top.push(status::bar(app));
	let content = column(top).align(Align::Stretch);
	menus.host(lintel_widgets::toast::toast_layer_inset(
		content,
		&app.toasts,
		Msg::DismissToast,
		toast_inset(app),
	))
}

/// The footer's height in the stacked layout (the buttons, and the summary line when the window is tall enough), at 100%.
const STACKED_FOOTER_HEIGHT: f32 = 96.0;

/// How far the toasts rise above the window's foot so they clear the status bar and what sits over it: the preview's
/// readout row, or the stacked layout's footer (PLT-394).
fn toast_inset(app: &Platen) -> f32 {
	let above = match app.layout() {
		Layout::Wide | Layout::Medium => layout::READOUT_HEIGHT + 8.0,
		Layout::Stacked => STACKED_FOOTER_HEIGHT,
	};
	(layout::STATUS_HEIGHT + above) * app.text_scale()
}

/// A label above a control: the column is narrow and translations run long.
pub(crate) fn field(label: Key, control: Element<Msg>) -> Element<Msg> {
	field_text(ui(label), control)
}

/// [`field`] with the label already made.
pub(crate) fn field_text(label: UiText, control: Element<Msg>) -> Element<Msg> {
	column([caption(label), control])
		.gap(Space::S1)
		.align(Align::Stretch)
}

/// The small secondary text above a control.
pub(crate) fn caption(text: UiText) -> Element<Msg> {
	Element::from(Label::new(text).style("ui-sm").tone(LabelTone::Secondary))
		.width(Dim::Percent(100.0))
}

/// A muted one-line hint under a control, wrapping when it must.
pub(crate) fn hint(text: UiText) -> Element<Msg> {
	Element::from(Label::new(text).style("ui-sm").tone(LabelTone::Muted)).width(Dim::Percent(100.0))
}

/// The dropdown for `pick`, named `name`, with its list from [`options::options`].
pub(crate) fn dropdown(app: &Platen, pick: Pick, name: Key) -> Element<Msg> {
	let listed = options::options(app, pick);
	let selected = match pick {
		Pick::Scanner if app.device.is_none() => None,
		_ => Some(app.pick(pick)),
	};
	let mut dropdown = Dropdown::new(
		ui(name),
		listed.into_iter().enumerate().map(|(index, label)| {
			DropdownOption::new(label).disabled(options::disabled(app, pick, index))
		}),
	)
	.selected(selected)
	.open(app.open_pick == Some(pick))
	.on_open_change(move |open| Msg::Open(pick, open))
	.on_select(move |index| Msg::Pick(pick, index));
	if pick == Pick::Scanner {
		dropdown = dropdown.placeholder(ui(if app.state == crate::backend::State::Searching {
			keys::PLATEN_STATE_SEARCHING_TITLE
		} else {
			keys::PLATEN_SCANNER_NONE
		}));
	}
	dropdown.into()
}

/// The padding the column's rows use.
pub(crate) const INSET: Padding = Padding::symmetric(Space::S4, Space::S2);
