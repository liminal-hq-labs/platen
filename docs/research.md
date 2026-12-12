# Research

What the plan is based on, and where each claim can be checked. Gathered on 2026-12-12. Reference screenshots were downloaded to `~/.cache/platen-research/` (regenerable; two manifests there list every file with its source) and are not in this repository: Platen recreates the idea with Lintel's own look, uses no vendor artwork, and does not use the reference tool's name in its UI.

Marks: **[S]** seen in a screenshot that was opened and looked at; **[M]** stated in a manual's text; **[U]** not verified.

## The reference tool, current version (Epson Scan 2)

### Sources

| Source | What it shows |
|---|---|
| <https://www.epson.eu/en_EU/faq/KA-01830/contents> | Overview FAQ with screenshots of the main window, both tabs in both modes, the format list, the file name dialog, the add-page and edit-page dialogs and the preview pane |
| <https://files.support.epson.com/docid/cpd6/cpd60205/helpcontents.html> | A current user guide: "Scanning in Epson Scan 2", with the main window and the window after a preview |
| <https://download3.ebz.epson.net/dsc/f/03/00/16/65/12/c6ff2cd7ad9ba8a970390eec77cd2192c219b552/epsonscan2_e.pdf> | The Linux manual (text only): Main Settings, Advanced Settings, formats, format options |

### Layout

- **One window; settings on the left, preview on the right.** [S] Before a preview the window is only the narrow settings column. After Preview the window grows to the right with a dark grey pane holding the page. The Linux manual says the same ("preview window on the right of the driver screen"). [M]
- **Header rows**, top to bottom: Scanner, Scan Settings (a preset dropdown: "Default Setting", "Not Selected"), Mode. [S]
- **Two modes: Document Mode and Photo Mode**, from the Mode dropdown. [S] The four-mode scheme (Full Auto, Home, Office, Professional) belongs to the legacy tool. The Linux manual describes no Mode selector. [M]
- **Two tabs:** "Main Settings" and "Advanced Settings". [S]
- **Footer under the tabs:** Image Format, File Name, Folder; then a row with Help and Configuration icons at the start and **Preview** then **Scan** at the end. [S] Output settings are in the main window, not behind a dialog.

### Controls, in order

| Mode and tab | Controls (value in the screenshot) |
|---|---|
| Document, Main [S] | Document Source (Scanner Glass; Auto Detect on feeder models) · Document Size (Letter or A4) with two orientation buttons · Image Type (Colour; Black & White in another shot) · Resolution (editable, 200 dpi) · Rotate (0°) · Correct Document Skew (Off) · checkbox "Add or edit pages after scanning" (off) |
| Document, Main, feeder models [M] | Also Scanning Side, Detect Double Feed, Skip Blank Pages, Background Colour |
| Document, Advanced [S] | Image Option radio group: None · Remove Background (Standard) · Text Enhancement (Standard) · Auto Area Segmentation · Colour Enhance (Red). Then sliders with number boxes: Brightness 0, Contrast 0, Gamma 2.2. Then checkboxes Unsharp Mask, Descreening. Then dropdowns Edge Fill (None), Dual Image Output (Off), Watermark (Off) |
| Document, Advanced, black and white [M] | Threshold, Dropout |
| Photo, Main [S] | Document Source · Document Type (Reflective) · Image Type (Colour) · Resolution (300 dpi) · buttons "Colour Management…" and "Thumbnail Options…". No Document Size, Rotate or Skew |
| Photo, Advanced [S] | Brightness, Contrast, Saturation sliders · "Detailed Adjustments…" · dropdowns Unsharp Mask (Low), Colour Restoration (On), Backlight Correction (Middle), Descreening (Middle), Dust Removal (High) |

The values in the Photo Advanced shot are what the screenshot shows, not confirmed factory defaults. [U]

### Preview pane

- Dark grey surround; the page drawn on it; one dashed marquee. [S]
- A vertical strip of icon buttons at the top start corner of the pane, in order: close the preview, zoom to the marquee, remove marquee, copy marquee, select all marquees (with a count). [S]
- A status line under the page with the marquee's width and height (mm or inches). [S]
- Skew correction, edge fill and descreening are applied only to the final scan, not shown in the preview. [M]
- In Photo Mode the preview opens as thumbnails, one per photo found, with a "Thumbnail" checkbox to switch to the whole glass. [M, from guide text in search results only; the pages refused a fetch, so there is no screenshot] [U]

### Saving

- **Image Format:** BITMAP, JPEG, PNG, TIFF, Multi-TIFF, PDF, Searchable PDF, then "Options…". [S] The Linux build has PNM in place of BITMAP and no Searchable PDF. [M]
- **Format options** [M]: JPEG — standard or progressive, quality. PDF — all pages in one file or a set number per file, compression. TIFF — none or CCITT G4 for black and white.
- **File Name** is a field showing the generated name, with "Settings…" at the end of its list. [S]
- **File Name Settings** [S]: a live "File Name Preview" at the top (`img20260827_11245790.jpg`); Prefix (`img`); Add Date (on) with Add Hours, Minutes and Seconds (on); Use File Counter (off) with Number of Characters (4), Start Number (1) and Do Not Update Start Number; Overwrite files with the same name (off).
- **Folder:** Documents (shown), Pictures, Desktop, "Select…". [S, M]
- With "Add or edit pages after scanning" ticked, a dialog after the scan offers Edit, Add, Save, Cancel; Edit opens a page grid with select odd, select even, select all, rotate and delete. [S]

## The reference tool, legacy version (Epson Scan 3.x), Professional Mode

Source: the Perfection V700 Photo user's guide, <https://files.support.epson.com/htmldocs/prv7ph/prv7phug/html/scan1_7.htm> and `scan1_8.htm`, `scan1_9.htm` beside it.

- **Two separate windows.** A narrow, tall settings window and a separate, resizable Preview window. [S]
- **Settings window**, top to bottom [S]: Mode dropdown · Settings (Name: Current Setting; Save, Delete) · **Original** (Document Type: Reflective; Document Source: Document Table; Auto Exposure Type: Photo) · **Destination** (Image Type: 24-bit Colour; Resolution: 300 dpi; Document Size W 215.9 H 297.2 mm; Target Size: Original) · **Adjustments** (icon buttons: auto exposure, histogram, tone correction, image adjustment, colour palette; Reset; then checkboxes, most with an expander: Unsharp Mask (on), Descreening, Colour Restoration, Backlight Correction, Dust Removal, Digital ICE) · large **Preview** and **Scan** buttons with a small file-save-settings button · Help, Configuration…, Close.
- **Preview window** [S]: tabs **Normal** and **Thumbnail**; a tool column at the start side. Normal: Zoom; a Marquee group (auto-locate, copy, delete, a count, "All"); Rotate left and right. Thumbnail: a Frame group (rotate, mirror, "All"); a Size group; each thumbnail has a numbered tick box. A status bar with width and height, pixel dimensions, file size and an RGB readout.
- **Behaviour** [M]: thumbnail preview locates, exposes and rotates each item automatically; normal preview allows up to 50 marquees; Shift constrains a drag; "All" must be pressed or only the active marquee is scanned.
- **File Save Settings** [S]: Location (Documents, Pictures, Other with Browse) · File Name (Prefix `img`, Start Number `001`) · Image Format (Type, Options…) · tick boxes: Overwrite any files with the same name (off), Show this dialog box before next scan (on), Open image folder after scanning (on), Show Add Page dialog after scanning (on).

## What Platen takes from them

| Observation | Platen |
|---|---|
| Settings left, preview right, one window | Kept (PLT-1). The preview is always present, not grown on demand, because a window that changes size is awkward under a tiling compositor |
| Scanner, preset, then settings, with output and the two action buttons pinned at the bottom of the column | Kept, in that order |
| Main and Advanced tabs; Document and Photo modes | One column with a Basic and Advanced switch and collapsible sections (PLT-2). The Document and Photo split becomes a "Kind" choice that only changes defaults |
| Marquee tools as an icon strip beside the page; size readout under it | Kept: a tool strip at the top of the preview and a readout row under it |
| Normal and Thumbnail preview | Kept as "Glass" and "Items" views |
| "All" must be pressed to scan every marquee | Not kept. Every selection with its tick on is scanned; that is the default (PLT-27) |
| File name preview at the top of the naming dialog | Kept, and moved inline: the resulting name is always visible under the template field |
| Folder list with a "Select…" entry | Kept as a destination field with Browse, recent folders and a reset |
| "Open image folder after scanning" | Kept as a switch |
| Overwrite off by default | Kept, and stronger: Platen never overwrites silently |

## Other scanning apps

Screenshots from each app's Flathub page (<https://flathub.org/apps/org.gnome.SimpleScan>, `org.kde.skanlite`, `org.kde.skanpage`, `com.naps2.Naps2`) and VueScan's guide (<https://www.hamrick.com/vuescan/html/vuesc1.htm>). All [S].

| App | Settings and preview | Selection | Pages | Saving | Borrow | Avoid |
|---|---|---|---|---|---|---|
| GNOME Document Scanner 50 | No settings beside the page; a cog opens them | A crop toggle | New document; rotate and delete per page | One save button | The empty state ("Ready to scan" with the device and a refresh), and Scan turning into Stop | Mode, resolution and format hidden |
| Skanlite | Settings left in "Basic options" and "Scanner specific options" tabs; preview right | A rectangle drawn on the preview; a row of small icons under it | None | Not in the main window | The basic and scanner-specific split | Unlabelled icons; six buttons along the bottom |
| Skanpage | Options in a collapsible panel on the right; page in the centre; thumbnails left | A "Scan area size" list | A thumbnail column with reorder | Save all, Export PDF, Share, Print | The page column for multi-page work | Two overlapping save actions |
| NAPS2 8 | Profile, device, source, size, resolution and depth in a left sidebar | A crop dialog after scanning | The main view is a page grid | Save PDF, Save images, Email | Named profiles | A 17-button toolbar; no preview before scanning |
| VueScan 9.8 | Left, in six tabs with a complexity switch | A box with corner and edge handles | A thumbnail strip | Inline: folder, type, a name template such as `YYYY-MM-DD-0001+.pdf` | The name template, and a status line with output pixels, dpi, size and megabytes | Seven near-identical buttons; a wall of tabs |

## SANE and eSCL

- The SANE standard (<https://sane-project.gitlab.io/standard/>) for option types, units, constraints, capability flags, parameters and status codes; summarized in [scanner-capabilities.md](scanner-capabilities.md).
- `scanimage -L` and `scanimage -A` against the Brother MFC-L8610CDW on this network, recorded in [scanner-capabilities.md](scanner-capabilities.md). No scan was run.
- sane-backends is GPL-2-or-later with an exception that linking a SANE library into an executable does not by itself bring the executable under the GPL (<https://gitlab.com/sane-project/backends/-/raw/master/LICENSE>). Platen loads `libsane.so.1` at run time and never bundles or statically links a backend (PLT-5).
- eSCL (the Mopria "AirScan" protocol, <https://mopria.org/spec-download>): `ScannerCapabilities` XML lists input sources (platen, feeder), colour modes, discrete resolutions, document formats and minimum and maximum sizes in 1/300 inch. [M, from memory of the specification, not re-read]

## Rust crates

Versions and licences from the crates.io API on 2026-12-12. Policy: Lintel's `cargo deny` allowlist (Apache-2.0, MIT, BSD-3-Clause, OFL-1.1, Unicode-3.0, Zlib) is the starting point.

| Need | Choice | Why | Passed over |
|---|---|---|---|
| SANE | Our own thin FFI in `platen-sane`: declarations written by hand from `sane.h`, loaded with `libloading` (ISC; Lintel already excepts it) | Small surface (about 15 functions); no libclang at build time; the app starts and explains itself when libsane is missing | `libsane` 0.1.0 with `sane-sys` (MIT OR Apache-2.0): complete, but a month old, one author, needs bindgen; good as a reference. `sane-scan` 0.1.2: unmaintained since 2023 |
| PNG, and image buffers in tests | `image` 0.25 (MIT OR Apache-2.0), `png` 0.18 | Standard; sets an ICC profile | — |
| JPEG | `image`'s built-in encoder to start | No licence addition | `jpeg-encoder` 0.7.1 is better (progressive, optimized tables, density, ICC) but is `(MIT OR Apache-2.0) AND IJG`, which needs IJG added to the allowlist: an owner decision. `mozjpeg`: C build, IJG |
| TIFF | `tiff` 0.11 (MIT) | LZW, Deflate, PackBits, 16-bit, several pages, resolution tags. ICC by writing tag 34675 | — |
| PDF | `pdf-writer` 0.15 (MIT OR Apache-2.0) | Embeds a JPEG as it is (`DCTDecode`), and has the invisible text rendering mode the OCR layer needs | `krilla` 0.8: no invisible text found. `lopdf` 0.48 (MIT): fine for merging. `printpdf` 0.13: re-encodes images and pulls a large tree |
| OCR | The `tesseract` command, run as a child process, reading its TSV output | No link-time dependency; Tesseract is Apache-2.0; the feature simply turns off when the command is absent | `ocrs` 0.14: pure Rust but Latin only, and its models' licence is unclear. `leptess`: unmaintained |
| Item detection, deskew | `imageproc` 0.27 (MIT) | Otsu threshold, morphology, connected components, contours, convex hull, `min_area_rect`, Hough lines, rotation: the whole pipeline with no OpenCV | `kornia-imgproc` 0.2 |
| Resizing | `fast_image_resize` 6 (MIT OR Apache-2.0) | Fast previews and thumbnails | `image::imageops` |
| Folders | `dirs` 7 (MIT OR Apache-2.0) | `picture_dir()` | `directories` 6 |
| Settings | `serde` 1 and `toml` 1 (MIT OR Apache-2.0) | Standard | — |
| eSCL, later | Our own client | `escl` 0.3.0 is stale; `escl-scan` is GPL-3.0 and must not be used | — |

Python is not part of this product, in the build or at run time.

## Not verified

- Any screenshot of the Linux build of the reference tool, and whether it has a Photo Mode.
- The thumbnail preview of the current reference tool (text only).
- The reference tool's format options dialog, configuration dialog and detailed adjustments (histogram, tone) dialogs.
- Factory defaults of the reference tool's Photo Mode adjustments.
- How the reference tool handles a transparency unit in its current version.
- The Brother's scan area for its feeder sources.
- The eSCL details above, which are from memory of the specification.
- Crate behaviour beyond their documentation: nothing was compiled.
