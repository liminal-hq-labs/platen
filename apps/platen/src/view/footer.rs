// The action footer: Preview and Scan, always in the same place, with one line saying what Scan will do.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The action footer (`docs/ui.md`, "Action footer"), idle state. Preview is the default button and Scan the only accent
//! one. The footer never scrolls; in the stacked layout it is pinned at the window's bottom in both tabs. A short window
//! drops the summary line.

use lintel_core::element::Element;
use lintel_core::layout::{Align, Dim, Space, column, row};
use lintel_core::reference::{Label, LabelTone};
use lintel_i18n::UiText;
use lintel_widgets::button::{Button, ButtonVariant};
use lintel_widgets::progress::ProgressBar;
use lintel_widgets::shortcuts::{NamedKey, Shortcut};
use lintel_widgets::tooltip::{TooltipContent, tooltip};

use super::parts::{Surface, panel_ruled};
use super::{INSET, hint};
use crate::app::Platen;
use crate::i18n::{keys, t, ui};
use crate::msg::Msg;
use crate::preview::{CanvasMsg, Phase};
use crate::settings::naming::folder_name;
use crate::shortcuts::text as key_text;

/// The footer.
pub fn footer(app: &Platen) -> Element<Msg> {
	if app.preview.busy() {
		return running(app);
	}
	if app.job.busy() {
		return scanning(app);
	}
	let ready = app.state == crate::backend::State::Ready;
	let preview = tooltip(
		Element::from(Button::new(ui(keys::PLATEN_JOB_PREVIEW)).on_press(Msg::Preview))
			.width(Dim::Percent(100.0))
			.disabled(!ready || app.form.feeder()),
		{
			let content = TooltipContent::new(ui(keys::PLATEN_JOB_PREVIEW))
				.shortcut(UiText::data_ltr(key_text(keys::PLATEN_SHORTCUTS_PREVIEW)));
			if app.form.feeder() {
				content.reason(ui(keys::PLATEN_JOB_FEEDER_NO_PREVIEW))
			} else {
				content
			}
		},
	);
	// Scan is off for a reason, and the line under it gives that reason (ui.md, "Naming"; P23). The tooltip is more exact
	// about a file name that will not do.
	let mut why_not = super::column::template_error(app);
	let mut reason_line = why_not.as_ref().map(|_| ui(keys::PLATEN_JOB_REASON_NAME));
	if why_not.is_none() && app.pages_waiting() {
		why_not = Some(ui(keys::PLATEN_JOB_FEEDER_SAVE_FIRST));
		reason_line = why_not.clone();
	}
	if !ready {
		let reason = ui(not_ready_reason(app.state));
		reason_line = Some(reason.clone());
		why_not = Some(reason);
	}
	let mut scan_tip = TooltipContent::new(ui(keys::PLATEN_JOB_SCAN))
		.shortcut(UiText::data_ltr(key_text(keys::PLATEN_SHORTCUTS_SCAN)));
	if let Some(why) = why_not.clone() {
		scan_tip = scan_tip.reason(why);
	}
	let scan = tooltip(
		Element::from(
			Button::new(ui(keys::PLATEN_JOB_SCAN))
				.variant(ButtonVariant::Primary)
				.on_press(Msg::Scan),
		)
		.width(Dim::Percent(100.0))
		.disabled(!ready || why_not.is_some()),
		scan_tip,
	);
	let mut parts = vec![
		row([
			preview.grow(1.0).min_width(Dim::Px(0.0)),
			scan.grow(1.0).min_width(Dim::Px(0.0)),
		])
		.gap(Space::S2)
		.align(Align::Stretch),
	];
	if !app.compact() {
		let folder = folder_name(&app.form.folder);
		let ticked = app.planned_files();
		let summary = if let Some(reason) = reason_line {
			reason
		} else if app.form.feeder() {
			t(keys::PLATEN_JOB_SUMMARY_FEEDER)
				.arg("folder", folder)
				.ui()
		} else if app.preview.selections().is_empty() {
			t(keys::PLATEN_JOB_SUMMARY).arg("folder", folder).ui()
		} else if ticked == 1 {
			t(keys::PLATEN_JOB_SUMMARY_ONE).arg("folder", folder).ui()
		} else {
			t(keys::PLATEN_JOB_SUMMARY_MANY)
				.arg("count", ticked)
				.arg("folder", folder)
				.ui()
		};
		parts.push(hint(summary));
	}
	panel_ruled(
		Surface::Sidebar,
		true,
		column(parts)
			.padding(INSET)
			.gap(Space::S2)
			.align(Align::Stretch),
	)
	.shrink(0.0)
}

/// Why Scan is off while the scanner is not ready, in words for the line under it.
fn not_ready_reason(state: crate::backend::State) -> crate::i18n::Key {
	use crate::backend::State;
	match state {
		State::None | State::Searching | State::NoSystem => keys::PLATEN_JOB_REASON_NO_SCANNER,
		State::Busy => keys::PLATEN_JOB_REASON_BUSY,
		State::Denied => keys::PLATEN_JOB_REASON_DENIED,
		_ => keys::PLATEN_JOB_REASON_NOT_RESPONDING,
	}
}

/// The footer while a preview runs: the bar, what it is doing and Cancel. After Cancel the bar goes indeterminate, says
/// "Cancelling…" and Cancel is disabled.
fn running(app: &Platen) -> Element<Msg> {
	let cancelling = app.preview.phase() == Phase::Cancelling;
	let name = ui(keys::PLATEN_JOB_PROGRESS_NAME);
	let bar = if cancelling {
		ProgressBar::indeterminate(name).clocked()
	} else {
		ProgressBar::determinate(name, app.preview.fraction())
	}
	.show_label(false);
	let status = if cancelling {
		ui(keys::PLATEN_JOB_CANCELLING)
	} else {
		t(keys::PLATEN_JOB_PREVIEWING)
			.arg("percent", app.preview.percent())
			.ui()
	};
	let cancel = tooltip(
		Element::from(
			Button::new(ui(keys::PLATEN_JOB_CANCEL)).on_press(Msg::Canvas(CanvasMsg::Cancel)),
		)
		.disabled(cancelling),
		TooltipContent::new(ui(keys::PLATEN_JOB_CANCEL))
			.shortcut(UiText::data_ltr(Shortcut::named(NamedKey::Escape).label())),
	);
	panel_ruled(
		Surface::Sidebar,
		true,
		column([
			Element::from(bar).width(Dim::Percent(100.0)),
			row([
				Element::from(Label::new(status).style("ui-sm").tone(LabelTone::Secondary))
					.grow(1.0)
					.min_width(Dim::Px(0.0)),
				cancel.shrink(0.0),
			])
			.gap(Space::S2)
			.align(Align::Center),
		])
		.padding(INSET)
		.gap(Space::S2)
		.align(Align::Stretch),
	)
	.shrink(0.0)
}

/// The footer while a scan runs: the bar, the item and percent, and Cancel. After Cancel the bar goes indeterminate and
/// says "Cancelling…".
fn scanning(app: &Platen) -> Element<Msg> {
	let job = &app.job;
	let cancelling = job.stage == crate::job::Stage::Cancelling;
	let name = ui(keys::PLATEN_JOB_SCAN_PROGRESS_NAME);
	// A feeder does not know how many pages there are, so its bar has no end to fill towards.
	let bar = if cancelling || job.feeder.is_some() {
		ProgressBar::indeterminate(name).clocked()
	} else {
		ProgressBar::determinate(name, job.fraction())
	}
	.show_label(false);
	let status = status_line(app);
	let jammed = job.stage == crate::job::Stage::Jammed;
	let cancel = tooltip(
		Element::from(
			Button::new(ui(keys::PLATEN_JOB_CANCEL)).on_press(Msg::Canvas(CanvasMsg::Cancel)),
		)
		.disabled(cancelling),
		TooltipContent::new(ui(keys::PLATEN_JOB_CANCEL))
			.shortcut(UiText::data_ltr(Shortcut::named(NamedKey::Escape).label())),
	);
	panel_ruled(
		Surface::Sidebar,
		true,
		column({
			// While the jam dialog waits for the person the bar is hidden: it would animate toward nothing.
			let mut parts = Vec::new();
			if !jammed {
				parts.push(Element::from(bar).width(Dim::Percent(100.0)));
			}
			parts.push(
				row([
					Element::from(Label::new(status).style("ui-sm").tone(LabelTone::Secondary))
						.grow(1.0)
						.min_width(Dim::Px(0.0)),
					cancel.shrink(0.0),
				])
				.gap(Space::S2)
				.align(Align::Center),
			);
			parts
		})
		.padding(INSET)
		.gap(Space::S2)
		.align(Align::Stretch),
	)
	.shrink(0.0)
}

/// What the job is doing, in words: "Scanning item 2 of 3 · 41%", "Saving item 3 of 3", "Cancelling…".
pub fn status_line(app: &Platen) -> UiText {
	use crate::job::Stage;
	let job = &app.job;
	if let Some(feeder) = &job.feeder
		&& matches!(job.stage, Stage::Scanning | Stage::Jammed)
	{
		return if job.stage == Stage::Jammed {
			ui(keys::PLATEN_JOB_FEEDER_JAMMED)
		} else {
			t(keys::PLATEN_JOB_FEEDER_SCANNING)
				.arg("page", feeder.started.max(1))
				.ui()
		};
	}
	match job.stage {
		Stage::Cancelling => ui(keys::PLATEN_JOB_CANCELLING),
		Stage::Saving => t(keys::PLATEN_JOB_SAVING_ITEM)
			.arg("item", job.item())
			.arg("count", job.total())
			.ui(),
		_ if job.total() > 1 && job.passes_are_items() => t(keys::PLATEN_JOB_SCANNING_ITEM)
			.arg("item", job.item())
			.arg("count", job.total())
			.arg("percent", job.percent())
			.ui(),
		_ => t(keys::PLATEN_JOB_SCANNING)
			.arg("percent", job.percent())
			.ui(),
	}
}
