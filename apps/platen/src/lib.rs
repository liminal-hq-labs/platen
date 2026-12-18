// The Platen app as a library, so the tests drive it headless; the binary only starts the shell.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The Platen app (`SPEC.md`, `docs/ui.md`).
//!
//! [`app::Platen`] is an ordinary Lintel [`App`](lintel_core::app::App): the binary runs it on the shell and the tests
//! run it in the headless harness. The settings column is generated from the open scanner's capabilities
//! ([`settings`]); the scanner is behind a backend thread ([`backend`]).

pub mod app;
pub mod backend;
pub mod dialogs;
#[cfg(feature = "drive")]
pub mod drive;
pub mod history;
pub mod i18n;
pub mod job;
pub mod layout;
pub mod msg;
pub mod presets;
pub mod preview;
pub mod quick_actions;
pub mod render;
pub mod scanner;
pub mod settings;
pub mod shortcuts;
pub mod text;
pub mod theme;
pub mod view;
pub mod widgets;

pub use app::Platen;
pub use msg::Msg;
pub use text::ShellText;
