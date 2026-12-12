# Brand

What Platen's mark is, why, and the rules for using it. Built by WP-PLT-22 (hero and icon half). The packaging half (desktop entry, AppStream, AppImage) is not here yet.

## The mark

A flatbed scanner with its lid raised, drawn as one outline motif in the house gradient: a lifted lid (a shallow trapezoid, hinged at the back), a glass seen at a slant, a thin body, and one bright light bar across the glass. It sits on the family's ink squircle with a faint warm glow under the glass.

Why this: a scanner is a flat thing with a lid, and the lid lifting is the one moment everyone recognises. The bar is the only bright element, so the eye lands on "something is being read" and on nothing else. It is calm and precise rather than decorative, which suits a utility. It follows the family shape (dark squircle, one gradient outline, a glow) without borrowing any sibling's artwork, and it does not imitate any other scanner product's look or name.

## Files

| File | What it is |
|---|---|
| `assets/icon/icon.svg` | Master, 512 × 512, with the lid. For 32 px and up |
| `assets/icon/icon-small.svg` | The small master: the glass and the bar, no lid, heavier strokes, no glow. For 16 to 24 px |
| `assets/icon/icon-symbolic.svg` | One colour on a 16 px grid, `currentColor`, for panels and trays. Install as `hq.liminal.Platen-symbolic.svg` |
| `assets/icon/png/<size>.png` | Rasters at 16, 20, 24, 32, 48, 64, 128, 256 and 512 px, made by `scripts/render-icons.sh` and never edited by hand |
| `assets/wordmark.svg` | "Platen" as outlined paths (Adwaita Sans ExtraBold, SIL OFL 1.1) in the afterglow gradient. No font needed |
| `assets/hero.svg` | The README banner, 1200 × 320 |

`bash scripts/render-icons.sh [OUTDIR]` uses `rsvg-convert`, then Inkscape, then ImageMagick, then an Alpine container with `librsvg`, whichever it finds first. It needs no network unless it falls back to Docker with no cached image, and installs nothing. The window icon is the 256 px raster read as straight RGBA (Lintel's `WindowConfig::icon`).

## Sizes

| Size | Source | Why |
|---|---|---|
| 16, 20, 24 | `icon-small.svg` | The lid and the glow turn to mush; the glass and bar survive |
| 32 and up | `icon.svg` | The full mark |
| Panel and tray | `icon-symbolic.svg` | Takes the host's text colour |

## Colour tokens

Taken from the house style ([house-style.md](house-style.md)). The icon is a fixed artwork and carries hex values; the app itself uses Lintel's roles and never writes one.

| Token | Value | Used for |
|---|---|---|
| `ink` | `#0A0A0D` | Icon squircle, glass fill |
| `plum` | `#5D3147` | Start of the gradient stroke |
| `ember` | `#CF5D22` | Middle of the gradient stroke, lid fill |
| `amber` | `#F19B18` | End of the gradient stroke, glow |
| `glow` | `#ffaa40` | The Afterglow accent, the bar's halo, the hero title |
| `bar` | `#F7E2BA` | The light bar itself, selection rectangles |
| `lime` | `#a3e635` | The "experimental" chip dot only (template convention) |

## The hero

Name, tagline ("A scanning app for Linux, built on Lintel") and four chips (Rust, Lintel, SANE, experimental) at the start; at the end a scanner glass seen from above. On a nine-second loop the lid lifts to a thin strip, a bright bar sweeps left to right, two tilted photo outlines light up behind it, each gaining a dashed selection rectangle as the bar passes, and the lid closes. The lid is shut at the loop seam, which hides the reset. Under reduced motion it holds one still frame: lid raised, photos lit, selections drawn, bar mid-glass. It is 10 KB against a 61,440-byte budget and passes `scripts/check-banner.sh`.

## Rules

- Do not use the name or the look of any other scanner vendor in the artwork, the icon or the tagline.
- The mark is the lid, the glass and the bar. Do not add a document, a person, a rainbow or text to the icon.
- Keep the bar the brightest thing in every size. If a size loses it, that size needs its own drawing.
- Rasters come from the script. Change the SVG, run the script, commit both.
- Keep the squircle radius at 112 of 512 (21.9 per cent) and the ink ground, so Platen sits in a row with the other Liminal HQ icons.
- On a light background the icon is shown as it is, on its own dark squircle. There is no light variant.
- Canadian English in the descriptions and titles; every SVG carries the SPDX header.
