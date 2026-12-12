// The app icon: the window icon's pixels and the picture on the title bar's menu button.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The family icon's 128 px raster (`assets/icon/png/128.png`, PLT-33), decoded by `build.rs` into straight RGBA8 and
//! embedded. Windows and X11 show it in the title bar and the task switcher; Wayland takes the icon from the desktop file.

use lintel_shell::window::WindowIcon;

/// The icon's side in pixels.
pub const SIDE: u32 = 128;

const PIXELS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/window-icon.rgba"));

/// The window icon.
pub fn window_icon() -> Option<WindowIcon> {
	WindowIcon::new(SIDE, SIDE, PIXELS)
}

/// The icon as a picture, for the app menu button. Built once: the pixels are shared, so each frame clones a handle.
pub fn title_icon() -> Option<lintel_scene::image::Image> {
	static ICON: std::sync::OnceLock<Option<lintel_scene::image::Image>> =
		std::sync::OnceLock::new();
	ICON.get_or_init(|| lintel_scene::image::Image::from_rgba8(SIDE, SIDE, PIXELS))
		.clone()
}
