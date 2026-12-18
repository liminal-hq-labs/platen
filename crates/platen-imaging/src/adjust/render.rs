// The one pipeline: geometry, then the chain, for the scan and the preview alike.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! `render` and `render_in_place`: the only functions that make an output picture (PLT-62).

use platen_core::{
	ColourSpace, Level, MM_PER_INCH, OutputMode, Raster, ResolvedAdjustments, Selection,
};

use crate::geometry::{Edge, PixelRect, crop, extract_selection};

use super::background::remove_background;
use super::backlight::fix_backlight;
use super::colour::{saturate, saturation_factor};
use super::descreen::descreen;
use super::dust::remove_dust;
use super::lut::{Lut, S8, S16, Sample};
use super::sharpen::sharpen;
use super::text::enhance_text;
use super::threshold::{convert, widen_1bit};
use super::{BAND_ROWS, Cancel, RenderError};

/// Which part of the raster `render` takes before the chain.
#[derive(Clone, Copy, Debug)]
pub enum Geometry<'a> {
	/// The whole raster, as it is.
	Whole,
	/// A selection: its tilted rectangle straightened, then its quarter turn.
	Selection {
		/// The selection.
		selection: &'a Selection,
		/// Where the raster's corner lies in the selection's coordinates, in millimetres.
		origin_mm: (f64, f64),
		/// What lies beyond the raster's edge.
		edge: Edge,
	},
}

/// A selection's adjusted pixels in place on the glass, for the canvas to draw over the preview.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tile {
	/// Left column of the box in the raster.
	pub x: u32,
	/// Top row of the box in the raster.
	pub y: u32,
	/// Width in pixels.
	pub width: u32,
	/// Height in pixels.
	pub height: u32,
	/// RGBA8; alpha is 0 outside a tilted selection and 255 elsewhere.
	pub rgba: Vec<u8>,
}

/// The one function that makes an output picture. Takes `geometry` out of `raster`, then runs
/// the chain of [`super::CHAIN`] with `resolved` at the raster's own resolution
/// (`raster.params().dpi`, which the physical sizes of the area corrections use). Keeps the
/// colour space and depth, except that a 1-bit page is widened to 8-bit grey unless the mode is
/// lineart, grey mode gives one channel, and lineart gives one bit (a set bit is black).
/// Neutral values are exact: the pixels come out as they went in.
///
/// Checks `cancel` every 32 rows and returns [`RenderError::Cancelled`] at once; a cancelled
/// render never returns a half-made picture. Pure and deterministic.
pub fn render(
	raster: &Raster,
	geometry: &Geometry,
	resolved: &ResolvedAdjustments,
	cancel: &Cancel,
) -> Result<Raster, RenderError> {
	if cancel.is_cancelled() {
		return Err(RenderError::Cancelled);
	}
	let taken = match geometry {
		Geometry::Whole => None,
		Geometry::Selection {
			selection,
			origin_mm,
			edge,
		} => Some(
			extract_selection(raster, selection, *origin_mm, *edge).ok_or(RenderError::Empty)?,
		),
	};
	let src = taken.as_ref().unwrap_or(raster);
	if src.height() == 0 {
		return Err(RenderError::Empty);
	}
	let p = src.params();
	if p.depth == 1
		&& resolved.mode == OutputMode::Lineart
		&& resolved.tone_is_neutral()
		&& resolved.area_is_neutral()
	{
		return Ok(src.clone());
	}
	let mut work = if p.depth == 1 {
		widen_1bit(src)
	} else {
		src.clone()
	};

	// Levels, restore faded colour, brightness, contrast and gamma are one table per channel;
	// saturation follows in the same pass. Fix backlighting sits between restore and brightness
	// in the order, so when it is on the pass splits there: levels, backlight, then the rest.
	if resolved.backlight == Level::Off {
		if !resolved.tone_is_neutral() {
			point_stage(&mut work, resolved, cancel)?;
		}
	} else {
		let first = ResolvedAdjustments {
			black: resolved.black,
			white: resolved.white,
			mid: resolved.mid,
			..ResolvedAdjustments::NEUTRAL
		};
		let second = ResolvedAdjustments {
			brightness: resolved.brightness,
			contrast: resolved.contrast,
			gamma: resolved.gamma,
			saturation: resolved.saturation,
			restore_colour: resolved.restore_colour,
			..ResolvedAdjustments::NEUTRAL
		};
		if !first.tone_is_neutral() {
			point_stage(&mut work, &first, cancel)?;
		}
		fix_backlight(&mut work, resolved.backlight, p.dpi, cancel)?;
		if !second.tone_is_neutral() {
			point_stage(&mut work, &second, cancel)?;
		}
	}
	area_corrections(&mut work, resolved, cancel)?;
	convert(work, resolved, cancel)
}

/// The area corrections after saturation, in the fixed order: remove background, reduce print
/// pattern, remove dust, sharpen, enhance text. Each is a no-op when off. (Fix backlighting runs
/// inside the point stage.) The resolution is the raster's own.
fn area_corrections(
	work: &mut Raster,
	r: &ResolvedAdjustments,
	cancel: &Cancel,
) -> Result<(), RenderError> {
	let dpi = work.params().dpi;
	remove_background(work, r.background, r.paper, cancel)?;
	descreen(work, r.print_pattern, dpi, cancel)?;
	remove_dust(work, r.dust, dpi, cancel)?;
	sharpen(work, r.sharpen, dpi, cancel)?;
	enhance_text(work, r.text, dpi, cancel)
}

fn point_stage(
	work: &mut Raster,
	r: &ResolvedAdjustments,
	cancel: &Cancel,
) -> Result<(), RenderError> {
	if work.params().depth == 8 {
		point_stage_with::<S8>(work, r, cancel)
	} else {
		point_stage_with::<S16>(work, r, cancel)
	}
}

fn point_stage_with<S: Sample>(
	work: &mut Raster,
	r: &ResolvedAdjustments,
	cancel: &Cancel,
) -> Result<(), RenderError> {
	let p = work.params();
	let lut = Lut::build(r, S::MAX);
	let (w, h) = (p.width as usize, work.height() as usize);
	let stride = p.bytes_per_row();
	let rgb = p.space == ColourSpace::Rgb;
	let sat = if rgb { saturation_factor(r) } else { None };
	let (t0, t1, t2) = (lut.channel(0), lut.channel(1), lut.channel(2));
	for y0 in (0..h).step_by(BAND_ROWS) {
		if cancel.is_cancelled() {
			return Err(RenderError::Cancelled);
		}
		let y1 = (y0 + BAND_ROWS).min(h);
		let band = &mut work.data_mut()[y0 * stride..y1 * stride];
		for row in band.chunks_exact_mut(stride) {
			if rgb {
				for x in 0..w {
					let i = x * 3;
					let (a, b, c) = (S::get(row, i), S::get(row, i + 1), S::get(row, i + 2));
					S::put(row, i, u32::from(t0[a as usize]));
					S::put(row, i + 1, u32::from(t1[b as usize]));
					S::put(row, i + 2, u32::from(t2[c as usize]));
				}
			} else {
				for x in 0..w {
					let a = S::get(row, x);
					S::put(row, x, u32::from(t0[a as usize]));
				}
			}
		}
		if let Some(k) = sat {
			saturate::<S>(band, stride, w, k);
		}
	}
	Ok(())
}

/// The selection's adjusted pixels where they lie on the glass, for the Glass view (which shows
/// items as they lie, so there is no straightening or quarter turn). The box is the selection's
/// bounding box in pixels, clipped to the raster; for a tilted selection the pixels outside the
/// rectangle are transparent. For an untilted selection the tile is exactly `render` of the
/// cropped box with [`Geometry::Whole`], byte for byte.
pub fn render_in_place(
	raster: &Raster,
	selection: &Selection,
	origin_mm: (f64, f64),
	resolved: &ResolvedAdjustments,
	cancel: &Cancel,
) -> Result<Tile, RenderError> {
	let px = f64::from(raster.params().dpi) / MM_PER_INCH;
	let r = selection.rect;
	let turned = selection.angle_deg != 0.0;
	let (x0, y0, x1, y1) = if turned {
		let b = selection.bounding_box();
		(
			((b.x - origin_mm.0) * px).floor(),
			((b.y - origin_mm.1) * px).floor(),
			((b.right() - origin_mm.0) * px).ceil(),
			((b.bottom() - origin_mm.1) * px).ceil(),
		)
	} else {
		(
			((r.x - origin_mm.0) * px).round(),
			((r.y - origin_mm.1) * px).round(),
			((r.right() - origin_mm.0) * px).round(),
			((r.bottom() - origin_mm.1) * px).round(),
		)
	};
	let (rw, rh) = (f64::from(raster.width()), f64::from(raster.height()));
	let (x0, y0) = (x0.clamp(0.0, rw), y0.clamp(0.0, rh));
	let (x1, y1) = (x1.clamp(0.0, rw).max(x0), y1.clamp(0.0, rh).max(y0));
	let (x1, y1) = if !turned {
		((x1).max(x0 + 1.0).min(rw), (y1).max(y0 + 1.0).min(rh))
	} else {
		(x1, y1)
	};
	let rect = PixelRect {
		x: x0 as u32,
		y: y0 as u32,
		w: (x1 - x0) as u32,
		h: (y1 - y0) as u32,
	};
	let cropped = crop(raster, rect).ok_or(RenderError::Empty)?;
	let out = render(&cropped, &Geometry::Whole, resolved, cancel)?;
	let mut rgba = out.to_rgba8();
	let (w, h) = (out.width() as usize, out.height() as usize);
	if turned {
		let (cx, cy) = r.centre();
		let (cx, cy) = (
			(cx - origin_mm.0) * px - f64::from(rect.x),
			(cy - origin_mm.1) * px - f64::from(rect.y),
		);
		let (hw, hh) = (r.w * px / 2.0, r.h * px / 2.0);
		let (s, c) = selection.angle_deg.to_radians().sin_cos();
		for y in 0..h {
			for x in 0..w {
				let (dx, dy) = (x as f64 + 0.5 - cx, y as f64 + 0.5 - cy);
				let (u, v) = (dx * c + dy * s, -dx * s + dy * c);
				if u.abs() > hw || v.abs() > hh {
					rgba[(y * w + x) * 4..(y * w + x) * 4 + 4].fill(0);
				}
			}
		}
	}
	Ok(Tile {
		x: rect.x,
		y: rect.y,
		width: w as u32,
		height: h as u32,
		rgba,
	})
}
