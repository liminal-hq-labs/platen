// The Platen app as a library, so the tests drive it headless; the binary only starts the shell.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The Platen app (`SPEC.md`, `docs/ui.md`).
//!
//! [`app::Platen`] is an ordinary Lintel [`App`](lintel_core::app::App): the binary runs it on the shell and the tests
//! run it in the headless harness. This is the static shell: the window, the settings column, the preview pane, the
//! action footer and the status bar read a hard-coded [`fixture::Fixture`], and no backend is behind them yet.

pub mod app;
pub mod fixture;
pub mod i18n;
pub mod layout;
pub mod msg;
pub mod text;
pub mod theme;
pub mod view;
pub mod widgets;

pub use app::Platen;
pub use msg::Msg;
pub use text::ShellText;
