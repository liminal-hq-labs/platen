# Platen specification

The source of truth for behaviour. A change that alters behaviour updates this file in the same change. **Nothing is built yet**: every section describes the contract the work packages in [docs/work-packages.md](docs/work-packages.md) build to, and each behaviour names the phase (P0 to P8) that delivers it.

## Purpose

Scanning on Linux tends to be either a one-button document tool that hides resolution, area and format, or a dense front end to raw driver options. The scanner makers' own tools get one thing right: a preview with the settings right beside it, selections drawn on the glass, each selection saved as its own file with a predictable name. Platen is that tool for Linux, for any scanner SANE can drive, built in Rust on Lintel. It previews the glass, finds the items on it, lets the person adjust the selections and the settings side by side, corrects each selection on its own with a live preview, and saves each selection where and how they chose.

## Users and scenarios

- **A shoebox of photos.** Someone lays four prints on the glass, presses Preview, sees four selections proposed, nudges one, presses Scan and gets four straightened JPEGs named in sequence in `~/Pictures/Scans`.
- **A document to send.** Someone scans a signed page from the glass, or a stack from the feeder, to one PDF in a folder they pick for this job.
- **Mixed originals.** Someone lays a dark print and a faded one on the glass. Each selection is corrected from its own pixels, they nudge the contrast of one while watching it change, and the scan saves both as they looked in the preview.
- **A careful scan.** Someone archiving artwork sets 600 dpi, 16 bits and TIFF, types an exact area in millimetres and checks the output size before scanning.
- **A network multifunction printer.** Someone with an AirScan device and no vendor driver opens Platen and finds it listed, with only the controls that device supports.
- **A keyboard or screen-reader user** does all of the above without a pointer and hears each control's name and state.
- **A scanner that misbehaves.** Someone whose scanner is off, busy or jammed is told what happened in plain words and what to do next.

## Non-goals

- Printing, copying, faxing and emailing.
- Editing pictures beyond the scan-time adjustments. Platen is not an image editor.
- Managing a library of scans. The file manager does that.
- Installing or configuring drivers, SANE backends, udev rules or network discovery.
- Windows and macOS. Lintel runs on Windows, but Platen's scanner layer is SANE.
- Infrared dust removal and film-holder frame detection in the first versions.
- Bundling SANE or any backend in a package.
- A command-line scanner. `scanimage` exists.
- The reference tool's name, artwork or look in the app.

## Components

| Part | Role |
|---|---|
| `platen-core` | Capability model, settings, selections and geometry, the scan job model, errors. No I/O |
| `platen-backend` | The `Backend`, `Device` and `ScanStream` traits, the backend thread, and a mock backend with synthetic scans and scripted faults |
| `platen-sane` | SANE behind the trait: `libsane.so.1` loaded at run time. Reaches AirScan devices and vendor backends through SANE |
| `platen-imaging` | Item detection, crop, rotation, straightening, measuring a selection, adjustments, and the one pipeline the preview and the scan share |
| `platen-output` | File naming, destination, JPEG, PNG, TIFF, PDF; later the searchable text layer |
| `apps/platen` | The app, on Lintel. Its own Cargo workspace |

See [docs/architecture.md](docs/architecture.md).

## Behaviour

### Window (P0)

One window. The settings column is at the start side (left in left-to-right locales, right in right-to-left ones) and the preview at the end side, with a title bar above and a status bar below. Under 640 logical pixels wide, counted after dividing by the system's text scale, the two become tabs, so 200% text makes a 1120 px window lay out as 560 px. Preview and Scan are always visible at the foot of the column. The title bar carries the app menu button, a strip of New scan, Save, Undo and Redo (one table with the menu rows, left out when narrow) and the open scanner's name (PLT-390 to PLT-393). The full plan is [docs/ui.md](docs/ui.md).

### Scanners (P1 mock, P3 real)

- On start Platen opens the last scanner used, if it answers, and searches for others in the background.
- With one scanner found and none remembered, it is chosen. With several, the first is opened and Choose scanner… (the dropdown's last entry, the app menu, Ctrl+Shift+S) opens a list of them with a Refresh (PLT-172, PLT-173). With none, the window says so and offers to search again.
- Every state of the scanner is drawn where the preview would be and said in the status bar and to a screen reader: looking, none found, no scanning system, connecting, busy, not responding, disconnected, not allowed and could not be opened. Each has Try again, Search again or Choose scanner… as it fits, and the controls that need a scanner are off until it is ready (PLT-170, PLT-171).
- A scanner that is unplugged or switched off while in use is noticed at the next call or the next search, kept by name, and opened again when it is back; its settings are kept (PLT-176).
- Cameras are not listed. The same device reached through several backends is listed once, preferring a vendor backend, then `airscan`, then `escl`; the others are under "Show other connections".
- If libsane cannot be loaded the app still starts and says scanning support is not installed.

### Settings from capabilities (P1)

- The controls shown are those the open device reports, plus Platen's own software features. Nothing is assumed: sources, modes, resolutions, depths and area limits come from the device and are read again whenever the source or mode changes.
- A control the device does not support is absent. A control that cannot apply in the current state is disabled and says why.
- Basic shows the common controls; Advanced adds bit depth, exact position and size, the scanner's own options and the finer output options. Switching never moves a control.
- Kind (Photo or Document) sets defaults and nothing else.
- Options Platen does not recognize appear under "Scanner options" with the device's own titles.
- Settings are remembered per scanner and re-validated against the device each time.

### Preview and selections (P2)

- Preview scans the whole area of the source at low resolution and draws it as it arrives. It can be cancelled.
- A selection is a rectangle on the glass in millimetres with an angle, an output rotation (0°, 90°, 180°, 270°), a tick, and its own adjustments (P6). Selections are drawn by dragging, moved, resized by eight handles, duplicated and removed, by pointer or keyboard, and stay inside the source's area, snapped to the device's step. At most 50.
- Each ticked selection becomes one output. There is no separate "select all" step. Selections may overlap; each is treated on its own.
- A selection can be deselected, leaving none active.
- While a selection is active, the Area section, Size, orientation and Rotate describe it and edit it; with none active they edit the scan area.
- Removing selections offers Undo in a toast. There are at most 50 selections. **Undo and Redo (built, WP-PLT-33).** One history covers drawing, moving, resizing, turning, removing and ticking items, finding items, and every change to the adjustments (a slider drag is one step; Auto, a reset and a correction one each), 64 steps deep. Ctrl+Z undoes; Ctrl+Shift+Z and Ctrl+Y redo; the app menu lists both, disabled when there is nothing to do; each is said aloud ("Undone: item drawn."). A new step ends Redo; a new preview clears the history (PLT-380 to PLT-389).
- The Glass view shows the whole area; the Items view shows each selection as it will be saved.
- **Items view (built, WP-PLT-8).** One tile per selection in output order, each showing the selection's own adjusted picture as the scan saves it, captioned "Item n" (with the badge in words after it: "Item 2 · Auto", "Item 2 · Auto, 1 change", "Item 2 · Manual") and its output size in millimetres. A click selects the tile and makes that selection active; the tick is the scan tick; Rotate turns the output a quarter; Remove (or Delete) removes it with the Undo toast; Enter or a double-click returns to Glass fitted to the selection. The tiles are not reorderable: their order is the output order.
- **State panels, the footer and the icons (built, WP-PLT-31).** Every empty or failed pane (no scanner, denied, offline, busy, lost, failed, a preview that failed, no items yet, a feeder before its first page) is one centred panel, 420 px at the widest; with no scanner or a feeder no glass outline is drawn. A failed preview says "The preview could not be finished." with the reason in plain words, Try again and Details. A feeder shows the highlighted page large with the strip under it. Whenever Scan is disabled the line under it says why, a feeder reads "Scan the feeder to {folder}", and the readout is empty with no scanner. The tool strip uses Lintel's icons and the detection dropdown reads "Sensitivity: Normal". A preset applied on a scanner that lacks something says "n settings were skipped" once and names what is missing in the note. The first scanner search starts by itself even on a desktop that reports no appearance, because Lintel always tells the app the first appearance (PLT-397).
- Position, size in millimetres, inches or pixels, output pixels and an estimated file size are shown for the active selection.
- A feeder source has no selections.

### Detection (P5)

- With Size set to Automatic, Platen looks for items after each preview and proposes a selection for each (one for Document, several for Photo). Detect items runs it on request, at a chosen sensitivity. Hand-made selections are kept; proposals can be undone.
- Straighten rotates each output by the small angle found: with it on a detected selection keeps its tilt and the output is upright; with it off the selection is the item's upright bounding box (PLT-215).
- Detection runs off the UI thread. A re-detect keeps hand-made selections; a new find over a proposal it replaces keeps that one's manual adjustments and Auto switch (PLT-212). The toast says "n items found" with Undo; changing the sensitivity looks again. Photos laid edge to edge come out as one rectangle (PLT-114).

### Scanning and saving (P4)

- Scan saves each ticked selection (or the chosen size when there is no preview) at the chosen resolution, through that selection's own adjustments, in the chosen format, to the destination.
- Progress shows the whole job and names the current item. Cancel stops the scanner; files already finished are kept and the message says how many.
- A file is written under a temporary name and renamed when complete. An existing file is never overwritten: the counter advances or a suffix is added, and the name shown before scanning is the name used.
- Before the scanner moves, Platen checks that the destination exists or can be made, is writable and has room, and reports a problem at the control it concerns.
- On success a toast names the folder and offers to open it, and a results strip under the preview shows the newest files with Open and Show in folder (PLT-188). With nothing ticked, Scan saves one file for the form's area or the whole glass (PLT-184).
- Selections whose union is at most 1.5 times their summed area are scanned in one pass, else one pass each (PLT-185). Every output goes through `platen_imaging::adjust::render`, the same call as the preview, so the file equals what the preview showed (PLT-183).
- A missing destination is said at Save to with Create it, except the default folder, which is made (PLT-181). A page over 1 GiB asks first (PLT-189). Settings and tools are off while a job runs (PLT-187).

### Adjustments (P6)

Auto, levels, brightness, contrast, saturation, gamma, threshold, sharpen, reduce print pattern, remove background, enhance text, restore faded colour, fix backlighting and remove dust are done by Platen in software, in a fixed order, on any scanner. A device's own versions of these, where it has them, are under "Scanner options" and apply to the whole scan. See [docs/scanner-capabilities.md](docs/scanner-capabilities.md).

- **Per selection.** Every selection has its own adjustments. Auto is measured from that selection's own pixels (its inner 94%), never from the whole scan. With no selections, the scan area is the one item.
- **Three layers.** A selection's value for each control is the default, overlaid by what Auto measured, overlaid by what the person set by hand for that selection. A value set by hand always wins and is kept when Auto measures again.
- **What the section edits.** The Adjustments section edits the active selection and names it. With nothing selected it edits the default, which every selection follows for each control it has not set by hand.
- **Auto shows its work.** The values Auto found (black point, midtone, white point) are shown and can be refined on top. A selection can be reset to auto, have its Auto values kept as fixed values, and have its adjustments copied to one or all other selections. Each selection's marquee and tile show whether it is on Auto, on Auto with manual changes, or manual.
- **Live.** The preview shows each selection through its own adjustments. A change redraws that selection, and only it, from the preview's pixels without scanning again; a newer change replaces an older one that has not finished. Large selections show a quick draft first. Holding Before shows the selection unadjusted.
- **Live preview (built, WP-PLT-16).** Each selection's adjusted pixels are drawn over the dimmed preview in the Glass view and in the Items view. Render jobs on a pool of one thread (keyed per selection, latest wins) render only the selections that changed, the active one first, a half-scale draft then the full picture for a selection over an eighth of a megapixel; a superseded render is cancelled at its next 32-row check (PLT-410). Auto is measured once when a move or resize settles, never during a drag. Show adjustments off and Before draw the unadjusted preview. Pictures are capped at 32 MB (least recently shown go first, never the active one).
- **The controls (built, WP-PLT-24).** The scope row names what is edited ("Item n" or "Default") and is the canvas selection. Auto is the first control under it; its measured black point, midtone and white point show in the Levels strip and its three numbers (muted while Auto supplies them), and in Basic in its label. A Levels strip draws the selection's histogram before and after, with three markers that pin the three levels when dragged. Brightness, contrast, saturation (colour only) and gamma are sliders with a number: dragging sends live drafts and releasing records one Undo. The corrections are dropdowns in an equal two-column grid under a foldable "Corrections" heading (open from a 800 px high window, folded under, and summarised by what is not Off); Enhance text is offered for Document only, and it and Remove background exclude each other. A changed control has a dot and a reset glyph; There is no Reset all: More has the Reset entries. Badges (A, A+, M) show on the canvas chip and the Items tile. Hold Before (button or `\`) to see the selection unadjusted. Reset to auto, Keep these values, Copy to all, Copy, Paste and Reset to default each show a toast with Undo (PLT-250 to PLT-271). (WP-PLT-30, PLT-350 to PLT-359) The column's sections are flush with the header, a folded heading is one 32 px line with its summary at the end, and sliders are one 32 px row (label, track, number, reset glyph); at 1120 by 720 the tone controls fit without scrolling. Before is a bordered held button, More an icon button that lists its commands under the scope row, and an eye toggle shows or hides the adjustments in the preview.
- **Moving or resizing** a selection keeps its manual values and, once the change settles, measures Auto again from the new pixels.
- **The scan matches the preview.** Scan runs the same pipeline on each selection's own full-resolution pixels with the values shown in the preview; Auto's values are those measured from the preview, and are measured from the scan itself only when there is no current preview. Tone adjustments do not depend on resolution. Every radius, window and speck size of the area corrections is in millimetres and converted with the resolution. Sharpen, reduce print pattern and remove dust act on detail finer than a preview pixel and are marked "Approximate in preview". What else can differ is listed in [docs/ui.md](docs/ui.md), "The final scan agrees with the preview".
- **Out of date.** Changing the source, the colour mode or a scanner option after a preview marks the preview out of date and says so.
- **Basic** behaves the same with fewer controls. Photo has Auto on, so each photo is corrected on its own with nothing touched.

Adjustments belong to each selection, not to the whole scan. Auto is computed from the pixels under that selection, shown live in the preview, and can be refined by hand per selection before the final scan; what the person changes is kept apart from what Auto derived, so they can tweak on top of Auto and revert to it. A selection's effective adjustments are the document defaults, overlaid by Auto's values, overlaid by the manual overrides (PLT-40).

### Feeder and multi-page (P7)

A feeder job scans until the feeder is empty, both sides when asked. Pages can be rotated, removed and reordered before saving. PDF and TIFF can hold every page in one file. Each page keeps its own size and resolution; pages are written to disk as they arrive, so a long job does not grow in memory (PLT-130 to PLT-136). A jam stops the job and offers to continue, save what is scanned or discard. With all in one file the pages wait in the page strip and the file is written when the person chooses Save (PLT-280); an optional Skip blank pages switch (Advanced, off) leaves out near-empty pages (PLT-283). A feeder has no preview (PLT-285).

### Searchable PDF, presets (P8)

When Tesseract is installed, PDF can carry an invisible text layer. Named presets hold a set of settings and apply to any scanner as far as it supports them: what the scanner lacks is skipped and listed, a number it has only near is moved to the nearest and listed (built, WP-PLT-20). Each scanner remembers its own last settings, and a scanner never used starts from the last settings used on any scanner.

### Shortcuts, About and polish (WP-PLT-21)

- **Keyboard shortcuts.** One table of shortcuts is what the window dispatches from, what the app menu shows and what the Keyboard shortcuts window lists (menu, F1 or Ctrl+/). Keys read left to right in every locale.
- **About.** A window with the icon, name, version, licence, repository (plain text) and "Built on Lintel".
- **Text scale.** The layout holds at 150% and 200% text: the width rules, the settings column, the tool strip, the status bar and the dialog windows all follow the scale.
- **Keyboard and screen reader.** Every control is a Tab stop in reading order and Shift+Tab reverses it; Escape closes a dialog and returns the focus to the control that opened it. The Orca walk-through is a manual script in [docs/accessibility.md](docs/accessibility.md); it has not been run.

### Errors

Every failure is shown in plain words with what to do next, never as a raw code; the backend's own text is under Details. The states and their wording are in [docs/ui.md](docs/ui.md), "States".

## Interfaces

- **Binary:** `platen`. `--backend mock|sane|auto` (also `PLATEN_BACKEND`; default `auto`: SANE when libsane loads, else the demo scanners, PLT-190), `--device <id>` (not built), `--theme system|light|charcoal|dark|afterglow|classic`, `--locale <tag>`, `--version`, `--help`.
- **App id:** `hq.liminal.Platen` (desktop entry, Wayland app id, X11 class).
- **Backend traits:** `Backend`, `Device`, `ScanStream` in `platen-backend`.
- **Naming template tokens:** `{date}`, `{time}`, `{n}`, `{i}`, `{scanner}`, `{kind}`, `{dpi}`. The extension is added from the format.
- **Files:** `$XDG_CONFIG_HOME/platen/settings.toml`, `scanners/<slug>.toml`, `presets/<name>.toml`, `last-used.toml`; `$XDG_CACHE_HOME/platen/` (last previews); `$XDG_STATE_HOME/platen/` (log).
- **Drive interface (debug builds only):** `cargo build --features drive` registers `platen.state` and commands such as `setting.set`, `preview.start`, `selection.all` and `theme.set` with Lintel's drive protocol; it starts only with `LINTEL_DRIVE=1` and never ships in a release. `.mcp.json` names Lintel's `lintel-mcp`; `docs/e2e.md` lists the replayable scenarios in `scripts/e2e/` and `make e2e` runs them headless on the mock backend, and scenario 11 on SANE's `test` device.
- **Environment:** `PLATEN_BACKEND`; for tests only, `PLATEN_SANE_TEST=1`, `PLATEN_HW_TEST=1` and `PLATEN_HW_DEVICE`. Lintel's own variables apply (`LINTEL_RENDERER` and others).

## Settings and defaults

| Setting | Default | Meaning |
|---|---|---|
| Detail | Basic | Basic or Advanced |
| Kind | Photo | Photo or Document; sets the defaults marked below |
| Source | Flatbed if present | From the device |
| Colour | Colour | Colour, greyscale, black and white, as the device or software allows |
| Bit depth | 8 | 16 where the device offers it; TIFF and PNG only |
| Resolution | 300 dpi (Photo), 200 dpi (Document), else the nearest offered | From the device's list or range |
| Size | Automatic (Photo); the locale's paper if it fits, else whole glass (Document) | Automatic, whole glass, a paper or photo size, custom |
| Rotate | 0° | Output rotation per selection |
| Straighten | On | |
| Adjustments | Per selection. Auto on and Sharpen low for Photo; all others off or neutral | Ranges in [docs/ui.md](docs/ui.md). The default is kept per scanner; a selection's own values last as long as its preview |
| Auto | On (Photo), off (Document) | Per selection: levels measured from the selection's pixels, clipping 0.1% at each end, ignoring a 3% margin |
| Auto after a move or resize | Measured again 150 ms after the change settles | Manual values are kept |
| Show adjustments in the preview | On | Does not change what is saved |
| Format | JPEG (Photo), PDF (Document) | JPEG, PNG, TIFF, PDF; searchable PDF when available |
| JPEG quality | 90 | 1 to 100 |
| TIFF compression | LZW | None, LZW, Deflate, PackBits |
| Pages | All in one file for PDF; one file per item otherwise | |
| File name | `scan_{date}_{n}` | Template; 3 digits, 2 to 6 |
| Destination | The XDG Pictures folder + `Scans` | Overridable in the window; the override stays until reset |
| Open folder after scanning | Off | |
| Preview resolution | Automatic: 75 dpi, or the lowest offered at or above 50, near 1 megapixel | 50 to 150 dpi |
| Detect after preview | On | |
| Units | Millimetres; inches where the system uses them | mm, in, px |
| Theme | Follows the system (`afterglow-dark` on a dark desktop, `afterglow-light` on a light one) | View ▸ Theme or Preferences pins one rung of the ladder, lightest to darkest (Light, Charcoal, Dark, Afterglow) or Classic; remembered in `preferences.toml`. An optional `theme-override.toml` in the config folder changes single colours, with errors reported and a Reset ([theming.md](docs/theming.md)) |

## Security and privacy

Platen talks to scanners through SANE, which may reach devices on the local network, and to nothing else: no telemetry, no updates check, no cloud. Scans are written only where the person chose. Text from a device (names, option titles, error messages) is treated as data: shown, never interpreted. The optional OCR step runs the system's `tesseract` as a child process on a temporary file that is removed afterwards. The automation interface Lintel offers for tests is compiled out of release builds.

## Limits

| Limit | Value | At the limit |
|---|---|---|
| Selections | 50 | Adding is disabled and says why |
| One page's raster | 1 GiB | A confirmation before scanning |
| Template result | 200 bytes | The field is invalid |
| Cancel | 2 s to idle on the mock backend | A test fails |
| Handle drag redraw | 16 ms at 1120 × 720, CPU renderer | A test fails |
| Adjustment to adjusted pixels on screen | 50 ms at the 95th percentile for a typical selection (10 × 15 cm at preview resolution) on the mock backend; 250 ms for a selection covering a 1-megapixel glass, with a draft within 50 ms | A test fails |
| Smallest selection Auto measures | 32 × 32 preview pixels | Levels stay neutral and the control says why |
| Memory for per-selection previews | 48 MB over the plain preview, with 50 selections | Older tiles are dropped and rendered again when shown |
| Peak memory for a job | 3 times the largest page's raster | A test fails |
| Window | 480 × 480 minimum | — |
