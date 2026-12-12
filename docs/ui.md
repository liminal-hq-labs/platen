# User interface

The plan for Platen's window. Nothing is built yet. The model is the reference tool studied in [research.md](research.md); the look is the house style in [house-style.md](house-style.md) drawn with Lintel's widgets and themes; the controls are generated from what the scanner reports ([scanner-capabilities.md](scanner-capabilities.md)). Widgets marked *app-local* are ones Lintel lacks today ([lintel-gaps.md](lintel-gaps.md)).

## Principles

- **Settings beside the picture.** Settings at the start side (left in left-to-right locales), preview at the end side. One window. The preview is always there; the window never grows or shrinks by itself (PLT-1).
- **One layout, two depths.** A Basic and Advanced switch, not separate modes or tabs. Basic shows what most scans need; Advanced adds, and never moves, controls (PLT-2).
- **Discovered, not assumed.** A control exists only when the device, or Platen's software, can honour it. A control that exists but cannot apply now is disabled with a tooltip that says why.
- **Two actions.** Preview and Scan, always in the same place, always visible. Scan is the only accent button.
- **No surprises on disk.** The name and folder the next file will get are on screen before Scan is pressed. Nothing is overwritten without being asked.
- **A tool, not a wizard.** Dense, quiet, keyboard-complete. No ribbon.

## Window anatomy

Default size 1120 × 720 logical pixels; minimum 480 × 480. Title Case title: "Platen".

```text
+--------------------------------------------------------------------------------------------------+
| [≡]                                    Platen                                          [–] [□] [×]|  title bar, 40 px
+-------------------------------+------------------------------------------------------------------+
| SCANNER HEADER (fixed)        | PREVIEW TOOL STRIP (36 px)                                       |
|-------------------------------|------------------------------------------------------------------|
|                               |                                                                  |
| SETTINGS BODY (scrolls)       |                                                                  |
|   Scan                        |                     PREVIEW CANVAS                               |
|   Area                        |                                                                  |
|   Adjustments                 |                                                                  |
|   Scanner options (Advanced)  |                                                                  |
|   Output                      |                                                                  |
|                               |------------------------------------------------------------------|
|-------------------------------| READOUT ROW (28 px)                                              |
| ACTION FOOTER (fixed)         |                                                                  |
+-------------------------------+------------------------------------------------------------------+
| status bar, 28 px                                                                                |
+--------------------------------------------------------------------------------------------------+
```

| Region | Lintel | Notes |
|---|---|---|
| Title bar | `title_bar` | App menu button at the start (where the desktop's control style puts it), centred title, window buttons at the end. While a preview exists the title is "Platen" only; the scanner's name lives in the column and status bar |
| App menu | `app_menu` | Choose scanner… · Refresh scanners · Presets ▸ · View ▸ (Basic, Advanced; Glass, Items; Zoom; Theme ▸; Units ▸) · Preferences… · Keyboard shortcuts · About Platen · Quit. No menu bar by default; "Show menu bar" in View adds File, Edit, View, Scan, Help with the same commands |
| Settings column | `Column` in a region named `settings` (landmark: navigation), on the `bg-sidebar` role, 340 px wide | Fixed width until Lintel has a split pane; then resizable between 300 and 460 px |
| Preview | `Column` in a region named `preview` (landmark: main) | Tool strip, canvas, readout row |
| Status bar | `status_bar`, region `status` | Start: scanner state. End: output summary |
| Toasts | `toast_layer` | Bottom end of the window, over the preview |
| Dialogs | `DialogSpec` child windows | Scanner chooser, preferences, naming help, confirmations |

F6 and Shift+F6 cycle settings → preview → status.

## The settings column

Labels sit above their controls (the column is narrow and translations run long). Each row is a label, a control, and where needed a muted one-line hint. Sections are collapsible (*app-local* `Section` until Lintel has one) and remember their state. "Vis." is when the control is shown: **B** in Basic and Advanced, **A** in Advanced only, plus any capability condition.

### Header (fixed, does not scroll)

| # | Control | Widget | Default | Vis. | Behaviour |
|---|---|---|---|---|---|
| H1 | Scanner | `Dropdown` with a refresh icon `Button` beside it | The last scanner used, if found; else the only one found; else empty | B | Lists found scanners by name with a connection hint ("Network", "USB"). The last entry is "Choose scanner…", which opens the chooser dialog. Refresh searches again. A 6 px status dot before the name: green ready, amber busy, red offline |
| H2 | Preset | `Dropdown` with a "Save…" icon `Button` | "Last used" | A (B from P8) | "Last used", "Photo defaults", "Document defaults", then saved presets, then "Manage presets…". Choosing one applies every setting that the current scanner supports and lists what it could not apply in a toast |
| H3 | Detail | `segmented`: Basic · Advanced | Basic | B | Switches the depth. The choice persists |

### Section "Scan"

| # | Control | Widget | Default | Vis. | Behaviour |
|---|---|---|---|---|---|
| S1 | Kind | `segmented`: Photo · Document | Photo | B | Sets defaults only (see "Kinds"). Changing it never discards a value the person set by hand in this session without a confirmation toast with Undo |
| S2 | Source | `Dropdown` | The device's flatbed if it has one, else its first source | B, when the device reports more than one source | "Flatbed", "Document feeder", "Transparency unit", or the device's own string for a source Platen does not recognize. Changing it reloads capabilities, clamps the area and clears selections that no longer fit. A feeder source hides the selection tools |
| S3 | Scan both sides | `switch` | Off | B, when the source is a feeder and the device has a duplex source or option | Chooses the duplex source underneath |
| S4 | Colour | `segmented`: Colour · Greyscale · Black and white | Colour | B, showing only modes the device or software offers | When the device lacks greyscale or black and white, Platen scans colour and converts; the tooltip says so. More than three modes, or an unrecognized one, turns this into a `Dropdown` |
| S5 | Bit depth | `Dropdown`: 8 bits · 16 bits per channel | 8 | A, when the device reports more than one depth | Choosing 16 limits Format to TIFF and PNG and says why on the disabled formats |
| S6 | Resolution | `Dropdown` of the device's list, values with "dpi"; or, for a range, a `Dropdown` of common values ending in "Custom…" that reveals a `NumberField` (*app-local*) | Photo 300, Document 200, else the nearest offered | B | The hint under it gives the output size for the active selection: "1200 × 1800 px · about 6 MB". A value above 1200 dpi shows a caution hint about time and size |

### Section "Area"

Hidden when the source is a feeder, apart from A1 (as "Paper size") and A6.

| # | Control | Widget | Default | Vis. | Behaviour |
|---|---|---|---|---|---|
| A1 | Size | `Dropdown` | Photo: "Automatic". Document: the locale's paper (Letter in Canada) if it fits, else "Whole glass" | B | "Automatic" (detect items after each preview) · "Whole glass" · the paper and photo sizes that fit the source's area · "Custom". Choosing a size resizes the active selection, or makes one. Dragging a handle switches this to "Custom" |
| A2 | Orientation | `segmented` with two icons: portrait · landscape | Portrait | B, when A1 is a paper or photo size | Swaps width and height of the active selection |
| A3 | Position and size | Four `NumberField`s (*app-local*) in a 2 × 2 `Grid`: X, Y, Width, Height, with a units `Dropdown` (mm · in · px) | From the active selection; units from the locale (mm; inches where the system uses them) | A, or B when A1 is "Custom" | Edits the active selection. Clamped to the source's area and snapped to the device's step. Disabled with "No selection" when there is none |
| A4 | Lock proportions | `checkbox` | Off | A | Width and height change together; Shift while dragging does the same for one drag |
| A5 | Rotate | `segmented` with four icons: 0° · 90° · 180° · 270° | 0° | B | Rotation of the output for the active selection. The preview shows it at once |
| A6 | Straighten | `switch` | Photo: on. Document: on | B | Rotates each output by the small angle found by detection (or by text lines for documents). The hint says "Applied when scanning" because the glass view shows the item as it lies |

### Section "Adjustments" (from P6)

All are software and work on any scanner (PLT-14). Order on screen is the order of use, not the processing order, which is fixed ([scanner-capabilities.md](scanner-capabilities.md)).

| # | Control | Widget | Default | Vis. | Behaviour |
|---|---|---|---|---|---|
| J0 | Show in preview | `switch` in the section heading | On | B | Runs the adjustment chain on the preview |
| J1 | Auto exposure | `switch` | Photo: on. Document: off | B | |
| J2 | Brightness | `Slider` (*app-local*) −100 to 100 with a `NumberField` | 0 | B | Double-click the slider, or its reset glyph, to return to 0 |
| J3 | Contrast | The same | 0 | B | |
| J4 | Saturation | The same | 0 | A, colour only | |
| J5 | Gamma | `Slider` 0.5 to 3.0, step 0.1 | 1.0 (no change) | A | |
| J6 | Threshold | `Slider` 0 to 255 with an "Automatic" `checkbox` | Automatic | B, when Colour is black and white | |
| J7 | Sharpen | `Dropdown`: Off · Low · Medium · High | Photo: Low. Document: Off | B | Hint: "Approximate in preview" |
| J8 | Reduce print pattern | `Dropdown`: Off · Newspaper · Magazine · Fine print | Off | B | For printed originals that show moiré |
| J9 | Remove background | `Dropdown`: Off · Standard · Strong | Off | B, Document kind; A otherwise | |
| J10 | Enhance text | `Dropdown`: Off · Standard · Strong | Off | B, Document kind; A otherwise | |
| J11 | Restore faded colour | `switch` | Off | B, Photo kind; A otherwise; colour only | |
| J12 | Fix backlighting | `Dropdown`: Off · Low · Medium · High | Off | B, Photo kind; A otherwise | |
| J13 | Remove dust | `Dropdown`: Off · Low · Medium · High | Off | B, Photo kind; A otherwise | Hint: "Approximate in preview" |
| J14 | Levels… | `Button` (opens a dialog with a histogram and black, mid and white points) | — | A | P6, last |
| J15 | Reset adjustments | `Button`, quiet variant | — | B, enabled when anything differs from the kind's defaults | |

J9 and J10 are mutually exclusive, as in the reference tool: choosing one sets the other to Off.

### Section "Scanner options" (Advanced only)

Generated from the device's remaining options, in device order, under the device's own group headings. Titles and descriptions are the backend's own text, shown as data (not translated), with the description as the tooltip.

| Option kind | Widget |
|---|---|
| Boolean | `switch` |
| Number with a range | `Slider` with a `NumberField`, the unit as suffix |
| Number with a list | `Dropdown` |
| Number with no constraint | `NumberField` |
| Text with a list | `Dropdown` |
| Text with no constraint | `TextField` |
| Action (a SANE button) | `Button` |
| Supports automatic | An "Auto" `checkbox` beside the control |
| Read-only | A label with the value |

An empty section says "This scanner reports no further options." A device's native brightness, contrast, threshold or sharpen appears here, named as the device names it, with a hint: "Applied by the scanner, before Platen's adjustments."

### Section "Output"

| # | Control | Widget | Default | Vis. | Behaviour |
|---|---|---|---|---|---|
| O1 | Format | `Dropdown` | Photo: JPEG. Document: PDF | B | JPEG · PNG · TIFF · PDF (P4) · "PDF, searchable" (P8, shown only when OCR is available). A format that cannot hold the current depth or mode is disabled with the reason |
| O2 | Quality | `Slider` 1 to 100 with a `NumberField` | 90 | B, JPEG and PDF with JPEG pages | Hint with the estimated size |
| O3 | Compression | `Dropdown` | TIFF: LZW. PNG: Balanced. PDF: Automatic | A | TIFF: None · LZW · Deflate · PackBits. PNG: Fast · Balanced · Smallest. PDF: Automatic (JPEG for colour and grey, lossless for black and white) · JPEG · Lossless |
| O4 | Pages | `radio` group: One file per item · All in one file | PDF: all in one file. Others: one file per item | B, when the format can hold several pages (PDF, TIFF) and the job can have more than one output | P7 |
| O5 | Embed colour profile | `switch` | Off | A | sRGB tag in P6; a device profile is a later phase |
| O6 | Language of the text | `Dropdown` of installed OCR languages | The locale's, if installed | B, searchable PDF only | P8 |
| O7 | File name | `TextField` holding the template, with an "Insert" `Button` that opens a `context_menu` of tokens | `scan_{date}_{n}` | B | See "Naming". An invalid template marks the field invalid and says why under it |
| O8 | Resulting name | `label`, mono | — | B | The exact next file name, live: `scan_2026-12-12_001.jpg`. With several selections: `scan_2026-12-12_001.jpg … 003.jpg (3 files)`. Read by screen readers as a polite live region when it changes |
| O9 | Counter | `NumberField` "Next number", and a "Digits" `Dropdown` (2 to 6) | The next free number; 3 digits | A | |
| O10 | Save to | `FilePicker` (path field and "Browse…"), with a recent-folders `Dropdown` button and a reset icon `Button` | The default destination: the XDG Pictures folder + `Scans` | B | See "Destination" |
| O11 | Use as default | `Button`, quiet, "Make default" | — | B, only while the folder differs from the default | |
| O12 | Open folder after scanning | `switch` | Off | B | |

### Action footer (fixed)

| State | Content |
|---|---|
| Idle | `Button` "Preview" (default variant) and `Button` "Scan" (accent), side by side, each half the column. Under them, one muted line: what Scan will do — "Scan 2 items to ~/Pictures/Scans" |
| Preview or scan running | A `ProgressBar` (determinate when the device reports its length), a status line ("Previewing… 62%" · "Scanning item 2 of 3 · 41%" · "Page 5"), and `Button` "Cancel" |
| Cancelling | The bar goes indeterminate; "Cancelling…"; Cancel is disabled |
| No scanner | Both buttons disabled, with the tooltip reason "Choose a scanner first" |

Scan is enabled with no preview: it scans the Size chosen (the whole glass when Size is Automatic, with detection run on the result).

### Kinds

Kind only supplies defaults; every control stays editable.

| Setting | Photo | Document |
|---|---|---|
| Colour | Colour | Colour |
| Resolution | 300 dpi | 200 dpi |
| Size | Automatic | The locale's paper, else whole glass |
| Detect after preview | Yes, several items | Yes, one item (the largest) |
| Auto exposure | On | Off |
| Sharpen | Low | Off |
| Format | JPEG, quality 90 | PDF, all in one file |
| Extra adjustments in Basic | Restore faded colour, Fix backlighting, Remove dust | Remove background, Enhance text |

## The preview pane

### Tool strip

One row of icon buttons with tooltips (name, shortcut, and the reason when disabled), grouped by hairlines. In a wide window the first button of each group carries its label. Order from the start side:

| Group | Control | Widget | Behaviour |
|---|---|---|---|
| View | Glass · Items | `segmented` | Glass shows the whole scan area with selections. Items shows one tile per selection (see "Items view") |
| Detect | Detect items | `Button` with icon and label | Runs detection on the current preview and replaces the detected selections (hand-made ones are kept). Disabled without a preview |
| | Sensitivity | `Dropdown`: Low · Normal · High | A. Normal by default |
| Selections | Add | toggle `Button` | The next drag on the canvas draws a new selection. Dragging on empty glass always draws one too; the button is for the keyboard and for discoverability |
| | Duplicate | `Button` | Copies the active selection, offset by 5 mm |
| | Remove | `Button` | Removes the active selection |
| | Remove all | `Button` | With a confirmation toast that offers Undo |
| Rotate | Rotate left · Rotate right | two `Button`s | Turns the active selection's output by 90°. With no selection, turns the whole preview's orientation (for a page laid sideways) |
| Zoom | Zoom out · level · Zoom in | `Button`, `Dropdown` (Fit · Fill · 50% · 100% · 200% · 400%), `Button` | |
| | Zoom to selection | `Button` | Fits the active selection to the pane |

### Canvas (*app-local* `PreviewCanvas`; Lintel's image viewer when it exists)

- **Surround.** A neutral ground, never the accent. The glass is drawn as a rectangle in the device's proportions with a hairline border; before the first preview it is the "glass" tone with the empty-state text centred.
- **Zoom.** Fit by default and after each preview. Ctrl+wheel zooms about the pointer; steps of 1.25×; limits 10% to 1600%. Above 400% pixels are drawn hard (nearest), below, smooth.
- **Pan.** Wheel scrolls vertically, Shift+wheel horizontally, middle-button drag or Space+drag pans. Scroll bars appear when the glass is larger than the pane.
- **Selections (marquees).** Each is a rectangle in device millimetres with an angle and an output rotation. Drawn as a 1 px light line over a 1 px dark line so it shows on any picture; the active one in the accent with handles; the area outside every selection is dimmed 35% when at least one selection exists.
  - **Handles.** Four corners and four edges, 10 px squares with a 24 px hit area. A rotate handle on a short stem above the top edge, in Advanced only; it turns the rectangle itself (for an item lying askew), snapping at 0°, 90° and each 15° with Shift.
  - **Drag inside** moves; **drag a handle** resizes (Shift keeps proportions, Alt resizes from the centre); **drag on empty glass** draws a new one; **click** activates; **Escape** during a drag puts it back.
  - **Limits.** Kept inside the source's area; minimum size is the device's minimum or 5 mm; snapped to the device's step on release. At most 50 selections; the Add button says why when the limit is reached.
  - **Badge.** A small numbered chip at each selection's top start corner (1, 2, 3 — the output order) with a tick box: unticked selections stay on the glass but are not scanned. Every new selection is ticked (PLT-27).
  - **Output rotation** is shown by a small arrow on the chip pointing to the output's top edge.
- **Context menu** on a selection: Duplicate · Remove · Rotate left · Rotate right · Zoom to selection · Set size ▸ (the size list) · Include when scanning (ticked). On empty glass: Add selection here · Detect items · Select whole glass · Zoom to fit.
- **While a preview runs** the picture fills in from the top; rows not yet scanned show the glass tone; a 2 px accent line marks the scan head. Selections from the previous preview are hidden until it ends.
- **After a preview** with Size "Automatic", detection runs by itself and proposes selections, which appear with a short fade (none under reduced motion). A toast says "2 items found" with an Undo that removes them.

### Items view

One tile per selection in output order (*app-local* tile grid): the cropped, rotated, adjusted picture as it will be saved, its number, a tick box, its size in the chosen units and pixels, and rotate and remove buttons that appear on hover and focus. Enter on a tile switches to Glass view zoomed to that selection. With no selections the view says "No items yet. Choose Detect items, or draw a selection in Glass view." This is the reference tool's thumbnail preview.

### Readout row

Under the canvas, one line, mono digits:

```text
Selection 2 of 3    X 112.0  Y 18.5    101.6 × 152.4 mm    1200 × 1800 px    about 6.2 MB    [mm ▾]
```

- Units `Dropdown` at the end: mm · in · px. It is the same setting as A3's and the View menu's.
- Pixels are at the chosen resolution; the size estimate uses the format and quality.
- With no selection: the whole glass's size and the pointer's position while it is over the glass.
- X and Y are always measured from the device's origin corner, in every locale.

## Scan, preview and cancel

```text
            Preview                      Scan
   idle ─────────────▶ previewing   idle ─────────▶ scanning ──▶ processing ──▶ saving ─┐
     ▲                    │           ▲                │  ▲          (per output)       │
     │   done / detect    │           │                │  └──── next pass or page ◀─────┘
     └────────────────────┘           │     Cancel     ▼
     ▲        Cancel                  └──────────── cancelling ──▶ (files already finished are kept)
     └──────── cancelling ◀── previewing
```

1. **Preview** scans the whole area of the source at the preview resolution (75 dpi, or the lowest the device offers at or above 50 dpi, capped so the picture stays near 1 megapixel) in the chosen colour mode (PLT-9). The settings column stays usable; Source and Scanner are disabled until it ends.
2. **Scan** makes the job plan ([architecture.md](architecture.md)), checks the destination (exists or can be made, writable, free space against the estimate) and starts. A problem found before the scanner moves is shown inline at the control it concerns, with the focus moved there.
3. **Progress** is in the action footer and, in short, in the status bar. For several items: the bar covers the whole job; the line names the item. Each finished output appears as a tile in a results strip that slides over the bottom of the preview: thumbnail, file name, and Open and Show in folder buttons.
4. **Cancel** (the button or Escape) asks nothing when no file has been written yet. When some outputs are already saved, they are kept and the toast says "Scan cancelled. 1 of 3 files were saved." Cancel never deletes a finished file.
5. **Done.** A success toast: "Saved 3 files to Scans" with the actions Open folder and (for one file) Open. The counter advances. If "Open folder after scanning" is on, the folder opens through the desktop's file manager. The preview and selections stay, so the next scan of the same layout is one press.
6. **Feeder.** Scan runs until the feeder is empty. Each page appears in the results strip. At the end, with "All in one file", the file is written once; cancelling mid-job offers "Save the 4 pages scanned" or "Discard".

Budgets: a click on Preview or Scan changes the footer within 100 ms; cancel returns to idle within 2 s on the mock backend; dragging a handle redraws within 16 ms at 1120 × 720 on the CPU renderer.

## Output

### Naming

The template is text with tokens in braces. The Insert menu lists them with an example each.

| Token | Meaning | Example |
|---|---|---|
| `{date}` | Local date, ISO | `2026-12-12` |
| `{time}` | Local time, no separators that file systems dislike | `14-03-27` |
| `{n}` | The counter, zero-padded to the Digits setting | `001` |
| `{i}` | The item's number within this scan | `2` |
| `{scanner}` | A short form of the scanner's model | `MFC-L8610CDW` |
| `{kind}` | `photo` or `document` | `photo` |
| `{dpi}` | Resolution | `300` |

- The extension is added by Platen from the format and is not part of the template.
- Default `scan_{date}_{n}`. The reference tool's default is a prefix plus date and time; a counter sorts better and reads better.
- **Collisions.** Platen never overwrites. If the name exists, `{n}` advances to the next free number; a template without `{n}` or `{time}` gets a suffix such as `(2)` appended after a space. The Resulting name line already shows the name that will really be used. There is no "overwrite" switch in the first version.
- **Validation.** Empty, a path separator, a control character, an unknown token, or a result longer than 200 bytes marks the field invalid with a message under it ("`{foo}` is not a token Platen knows"). Scan is disabled while the template is invalid, and says why.
- With several outputs in one scan and no `{n}` or `{i}` in the template, `_{i}` is appended.

### Destination

- **Default** is the XDG Pictures folder with `Scans` under it (`~/Pictures/Scans` on most systems), created on first save. Changing the default is in Preferences, or "Make default" beside the field.
- **Override.** The Save to field is the destination for the scans made from now until it is changed or reset. It persists across restarts (so a project folder stays put) and shows a small "not the default" marker and a reset button that returns to the default (PLT-13).
- **Browse…** opens the desktop's folder chooser (the XDG portal). The recent button lists the last eight folders used.
- **Typed paths** accept `~`. A folder that does not exist is offered to be made at scan time ("Create Scans-2026?" inline, not a dialog). A folder that cannot be written marks the field invalid: "Platen cannot write to this folder."
- The field shows the path shortened in the middle when it does not fit, with the full path as its tooltip and its accessible value.

## The scanner chooser

- **In the column**: the Scanner dropdown (H1) is enough for most people.
- **The dialog** ("Choose Scanner", `DialogSpec::custom`, 560 × 420): a `List` (single select) with, per row, the name, a detail line ("Network · 192.168.1.184 · eSCL" or "USB · SANE epson2") and the state; a `Button` "Refresh"; a `checkbox` "Show other connections" (duplicates of the same device through another backend, and cameras); buttons Cancel and "Use scanner". Double-click or Enter chooses.
- **When it opens by itself**: on first run when more than one scanner is found. With exactly one, it is chosen silently. With none, the main window shows the "No scanner found" state instead of a dialog.
- **Searching** takes seconds on a network. The list shows what is found as it arrives where the backend can stream, else a `ProgressBar` (indeterminate) and "Looking for scanners…". The last scanner used is tried first, so the window is usable before the search ends.
- **Duplicates** are grouped ([scanner-capabilities.md](scanner-capabilities.md)).

## States

Each is a golden test. The tone column is how it is shown: *inline* (in the preview's empty area or at a control), *toast*, or *dialog*.

| State | When | Shown as | Text (en-CA) | Actions |
|---|---|---|---|---|
| No scanning system | libsane cannot be loaded | Inline, preview | "Scanning support is not installed." / "Platen uses SANE to talk to scanners. Install the `sane` package, then choose Try again." | Try again |
| Searching | Discovery running, nothing chosen yet | Inline, preview | "Looking for scanners…" | — |
| No scanner found | Discovery ended empty | Inline, preview | "No scanner was found." / "Check that it is on and connected. Network scanners can take a moment to appear." | Search again · Choose scanner… |
| Ready, no preview | Scanner open | Inline, preview | "Put something on the glass, then choose Preview." (feeder: "Load the feeder, then choose Scan.") | — |
| Previewing, scanning, cancelling | See above | Footer, status bar | "Previewing… 62%" · "Scanning item 2 of 3" · "Cancelling…" | Cancel |
| Busy | `Busy` on open or start | Toast (warning), status dot amber | "{scanner} is busy." / "Another program may be using it." | Try again |
| Offline | `Offline` or an I/O error on open | Inline banner over the preview, status dot red | "{scanner} is not responding." | Try again · Choose scanner… |
| No permission | `AccessDenied` | Inline banner | "Platen is not allowed to use {scanner}." / "Your account may need to be in the `scanner` group." | Details |
| Cover open | `CoverOpen` | Toast (warning) | "Close the scanner's cover, then try again." | Try again |
| Feeder empty at start | `FeederEmpty` with no page scanned | Toast (warning) | "The feeder is empty." | Scan from the glass instead |
| Feeder jam | `FeederJam` | Dialog (the job needs a decision) | "A page is stuck in the feeder." / "Clear it, then continue. {n} pages are scanned so far." | Continue · Save what is scanned · Discard |
| Cancelled | After cancel | Toast (neutral) | "Scan cancelled." or "Scan cancelled. {n} of {m} files were saved." | — |
| Device error | Any other backend error | Toast (error, stays) | "The scan could not be finished." | Details (the backend's own message, copyable) · Try again |
| Destination missing | Folder gone at scan time | Inline at Save to | "This folder no longer exists." | Create it · Browse… |
| Not writable, disk full | At check or write | Inline at Save to, plus an error toast if it happened mid-job | "Platen cannot write to this folder." · "There is not enough room in {folder}." | Browse… |
| Large scan | Estimated page over 1 GiB | Dialog (confirm) | "This scan will be very large." / "About {size} per item at {dpi} dpi." | Scan anyway · Cancel |
| Saved | Job done | Toast (success) | "Saved {n} files to {folder}" | Open folder · Open |
| Settings reset | A settings file could not be read | Toast (warning) | "Settings could not be read and were reset." | Details |

Errors never show a raw status code as the headline. "Details" opens a small dialog with the backend's text and a Copy button.

## Wireframes

Left-to-right locale, Basic view, 1120 × 720. `(•)` is a selected segment, `[x]` a ticked box, `▾` a dropdown, `━` the accent.

### Idle: scanner ready, no preview yet

```text
+--------------------------------------------------------------------------------------------------+
| ≡                                         Platen                                        –  □  ×  |
+--------------------------------+-----------------------------------------------------------------+
| Scanner                        | (Glass) Items | Detect items | + ⧉ ✕ | ⟲ ⟳ | – [Fit ▾] + ⤢      |
| [● Brother MFC-L8610CDW   ▾][↻]|-----------------------------------------------------------------|
| ( Basic ) Advanced             |                                                                 |
|--------------------------------|          +---------------------------------------+              |
| ▾ Scan                         |          |                                       |              |
|   Kind                         |          |                                       |              |
|   (Photo) Document             |          |                                       |              |
|   Source                       |          |      Put something on the glass,      |              |
|   [Flatbed                  ▾] |          |         then choose Preview.          |              |
|   Colour                       |          |                                       |              |
|   (Colour) Greyscale  B&W      |          |                                       |              |
|   Resolution                   |          |                                       |              |
|   [300 dpi                  ▾] |          |                                       |              |
|   whole glass: 2550 × 3507 px  |          |                                       |              |
| ▾ Area                         |          +---------------------------------------+              |
|   Size  [Automatic          ▾] |                                                                 |
|   Rotate  (0°) 90° 180° 270°   |                                                                 |
|   Straighten            [ on ] |                                                                 |
| ▸ Adjustments                  |                                                                 |
| ▾ Output                       |                                                                 |
|   Format  [JPEG             ▾] |                                                                 |
|   Quality  ────────●──  [ 90 ] |                                                                 |
|   File name                    |                                                                 |
|   [scan_{date}_{n}    ][Insert]|                                                                 |
|   scan_2026-12-12_001.jpg      |-----------------------------------------------------------------|
|   Save to                      | Whole glass   215.9 × 296.9 mm   2550 × 3507 px          [mm ▾] |
|   [~/Pictures/Scans ][Browse…] |                                                                 |
|--------------------------------|                                                                 |
| [   Preview    ] [━━ Scan ━━━] |                                                                 |
| Scan the whole glass to Scans  |                                                                 |
+--------------------------------+-----------------------------------------------------------------+
| ● Brother MFC-L8610CDW · Ready                                 JPEG · 300 dpi · ~/Pictures/Scans |
+--------------------------------------------------------------------------------------------------+
```

### Previewing

```text
+--------------------------------+-----------------------------------------------------------------+
| Scanner                        | (Glass) Items | Detect items | + ⧉ ✕ | ⟲ ⟳ | – [Fit ▾] + ⤢      |
| [● Brother MFC-L8610CDW   ▾][↻]|-----------------------------------------------------------------|
| ( Basic ) Advanced             |          +---------------------------------------+              |
|--------------------------------|          |▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒|              |
| ▾ Scan                         |          |▒▒▒▓▓▓▓▓▓▓▓▓▓▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒▒|              |
|   Kind                         |          |▒▒▒▓▓▓▓▓▓▓▓▓▓▒▒▒▒▒▒▓▓▓▓▓▓▓▓▓▓▓▓▓▒▒▒▒▒▒▒|              |
|   (Photo) Document             |          |▒▒▒▓▓▓▓▓▓▓▓▓▓▒▒▒▒▒▒▓▓▓▓▓▓▓▓▓▓▓▓▓▒▒▒▒▒▒▒|              |
|   Source  (disabled)           |          |━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━|  ← scan head |
|   [Flatbed                  ▾] |          |                                       |              |
|   …                            |          |          (not scanned yet)            |              |
|                                |          |                                       |              |
|                                |          +---------------------------------------+              |
|--------------------------------|-----------------------------------------------------------------|
| [██████████████░░░░░░░░░] 62%  | Whole glass   215.9 × 296.9 mm                           [mm ▾] |
| Previewing…         [ Cancel ] |                                                                 |
+--------------------------------+-----------------------------------------------------------------+
| ● Brother MFC-L8610CDW · Previewing 62%                                                          |
+--------------------------------------------------------------------------------------------------+
```

### Preview with two detected selections

```text
+--------------------------------+-----------------------------------------------------------------+
| Scanner                        | (Glass) Items | Detect items | + ⧉ ✕ | ⟲ ⟳ | – [Fit ▾] + ⤢      |
| [● Brother MFC-L8610CDW   ▾][↻]|-----------------------------------------------------------------|
| ( Basic ) Advanced             |          +---------------------------------------+              |
|--------------------------------|          |░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░|              |
| ▾ Scan                         |          |░░[1 x]┄┄┄┄┄┄┄┐░░░░░░░░░░░░░░░░░░░░░░░░|              |
|   Resolution                   |          |░░┆▓▓▓▓▓▓▓▓▓▓▓┆░░░░■━[2 x]━━■━━━━━━■░░░|              |
|   [300 dpi                  ▾] |          |░░┆▓▓ photo ▓▓┆░░░░┃▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓┃░░░|              |
|   1200 × 1800 px · about 6 MB  |          |░░┆▓▓▓▓▓▓▓▓▓▓▓┆░░░░■▓▓▓ photo ▓▓▓▓▓■░░░|              |
| ▾ Area                         |          |░░└┄┄┄┄┄┄┄┄┄┄┄┘░░░░┃▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓┃░░░|              |
|   Size  [Automatic          ▾] |          |░░░░░░░░░░░░░░░░░░░■━━━━━━━■━━━━━━━■░░░|              |
|   Rotate  (0°) 90° 180° 270°   |          |░░░░░░░░░░ (dimmed outside) ░░░░░░░░░░░|              |
|   Straighten            [ on ] |          +---------------------------------------+              |
| ▸ Adjustments                  |                                    +--------------------------+ |
| ▾ Output                       |                                    | 2 items found     [Undo] | |
|   …                            |                                    +--------------------------+ |
|   scan_2026-12-12_001.jpg      |-----------------------------------------------------------------|
|     … 002.jpg (2 files)        | Selection 2 of 2  X 112.0 Y 18.5  152.4 × 101.6 mm              |
|--------------------------------|                   1800 × 1200 px  about 6.2 MB           [mm ▾] |
| [   Preview    ] [━━ Scan ━━━] |                                                                 |
| Scan 2 items to Scans          |                                                                 |
+--------------------------------+-----------------------------------------------------------------+
| ● Brother MFC-L8610CDW · Ready                              2 items · JPEG · 300 dpi · ~12 MB    |
+--------------------------------------------------------------------------------------------------+
```

Selection 1 is inactive (dashed, muted); selection 2 is active (accent line, eight handles `■`). `[1 x]` is the numbered chip with its tick.

### Scanning with progress

```text
+--------------------------------+-----------------------------------------------------------------+
| Scanner  (disabled)            | (Glass) Items | Detect items | + ⧉ ✕ | ⟲ ⟳ | – [Fit ▾] + ⤢      |
| [● Brother MFC-L8610CDW   ▾][↻]|-----------------------------------------------------------------|
| ( Basic ) Advanced             |          +---------------------------------------+              |
|--------------------------------|          |░░[1 ✓]┄┄┄┄┄┄┄┐░░░░░░░░░░░░░░░░░░░░░░░░|              |
| ▾ Scan      (all disabled      |          |░░┆▓▓ saved ▓▓┆░░░░■━[2 …]━━━━━━━━━■░░░|              |
|   …          while scanning)   |          |░░┆▓▓▓▓▓▓▓▓▓▓▓┆░░░░┃▓▓▓ scanning ▓▓┃░░░|              |
|                                |          |░░└┄┄┄┄┄┄┄┄┄┄┄┘░░░░┃━━━━━━━━━━━━━━━┃░░░|              |
|                                |          |░░░░░░░░░░░░░░░░░░░■━━━━━━━━━━━━━━━■░░░|              |
|                                |          +---------------------------------------+              |
|                                |  Results ------------------------------------------------------ |
|                                |  +--------+                                                     |
|                                |  | thumb  | scan_2026-12-12_001.jpg   [Open] [Show in folder]   |
|                                |  +--------+                                                     |
|--------------------------------|-----------------------------------------------------------------|
| [████████████████░░░░░░░] 70%  | Selection 2 of 2  152.4 × 101.6 mm  1800 × 1200 px       [mm ▾] |
| Scanning item 2 of 2 [ Cancel ]|                                                                 |
+--------------------------------+-----------------------------------------------------------------+
| ● Brother MFC-L8610CDW · Scanning item 2 of 2 · 41%                                              |
+--------------------------------------------------------------------------------------------------+
```

### Error: scanner not responding

```text
+--------------------------------+-----------------------------------------------------------------+
| Scanner                        | (Glass) Items | Detect items | + ⧉ ✕ | ⟲ ⟳ | – [Fit ▾] + ⤢      |
| [● Brother MFC-L8610CDW   ▾][↻]|-----------------------------------------------------------------|
| ( Basic ) Advanced             | +-------------------------------------------------------------+ |
|--------------------------------| | ! Brother MFC-L8610CDW is not responding.                   | |
| ▾ Scan                         | |   Check that it is on and connected.                        | |
|   …                            | |                  [ Try again ] [ Choose scanner… ] [Details]| |
|                                | +-------------------------------------------------------------+ |
|                                |          +---------------------------------------+              |
|                                |          |                                       |              |
|                                |          |   (the last preview stays, dimmed)    |              |
|                                |          |                                       |              |
|                                |          +---------------------------------------+              |
|--------------------------------|-----------------------------------------------------------------|
| [   Preview    ] [   Scan    ] | Whole glass   215.9 × 296.9 mm                           [mm ▾] |
| The scanner is not responding  |                                                                 |
+--------------------------------+-----------------------------------------------------------------+
| ● Brother MFC-L8610CDW · Not responding                                                          |
+--------------------------------------------------------------------------------------------------+
```

Preview and Scan are disabled; the footer line gives the reason. The dot is red. The banner has the keyboard focus on "Try again" when it appears and is announced assertively.

### No scanner found

```text
| Scanner                        |                                                                 |
| [No scanner               ▾][↻]|                     No scanner was found.                       |
| ( Basic ) Advanced             |        Check that it is on and connected. Network scanners      |
|--------------------------------|                 can take a moment to appear.                    |
|  (sections hidden: nothing     |                                                                 |
|   to configure yet)            |              [ Search again ]  [ Choose scanner… ]              |
|--------------------------------|                                                                 |
| [   Preview    ] [   Scan    ] |                                                                 |
| Choose a scanner first         |                                                                 |
```

The Output section stays visible with no scanner (a destination and name can be set ahead of time); the Scan, Area and Adjustments sections are hidden.

## Narrow windows

`App::width_changed` drives three layouts.

| Window width | Layout |
|---|---|
| 900 px and up | Side by side, as drawn. Tool-strip groups show labels above 1200 px |
| 640 to 899 px | Side by side; the column is 300 px; tool-strip labels go; the Zoom group collapses into one `Dropdown`; the readout drops the size estimate, then the pixel size |
| 480 to 639 px | Stacked with `tabs` under the title bar: "Settings" and "Preview". The action footer stays pinned at the bottom of the window in both tabs. Starting a preview switches to the Preview tab; an error at a control switches to Settings and focuses it |

Height: under 560 px the column's header loses the preset row into the app menu; the footer's summary line goes. The body always scrolls; the footer never does. Tests cover 480 × 480, 720 × 560, 1120 × 720 and 1600 × 1000.

## Right to left

- The column is at the start side: on the **right** in a right-to-left locale, preview on the left. `Row` mirrors by itself in Lintel.
- Labels, section chevrons, the tool strip's order, the readout's order and the toast corner mirror.
- **The scanned picture, the glass and the selection coordinates do not mirror.** The glass is drawn as the device reports it, origin at its top-left; X is measured from the device's origin in every locale.
- Rotate left and right keep their meaning and their icons (they describe a turn, not a reading direction). The portrait and landscape icons do not mirror. Sliders mirror (minimum at the start side); the progress bar mirrors.
- Numbers, file names, paths and the template stay left-to-right runs inside right-to-left text.
- Goldens in `ar-XB` for every wireframe state, and in `en-XA` (30% longer) to catch truncation. The column's label-above-control layout is what lets long strings wrap.

## Light and dark

- Follows the system: `afterglow` (dark) or `afterglow-light`; the View menu also offers `afterglow-dark` and `afterglow-classic`. The change applies at once (`Command::SetTheme`).
- Every colour is a theme role. The only values Platen defines are relative ones: the 35% dim outside selections and the two-line (light over dark) selection stroke.
- The picture is never tinted. The preview surround is neutral in every theme so colour judgments are not skewed: the `bg-app` role in dark themes, a mid neutral from the panel family in light themes.
- Goldens for every wireframe state in `afterglow` and `afterglow-light`.

## Keyboard

Everything works without a pointer. Shortcuts are shown in tooltips and in the app menu, and listed in a "Keyboard shortcuts" dialog.

| Keys | Action |
|---|---|
| Ctrl+P | Preview |
| Ctrl+Enter | Scan |
| Escape | Cancel the running preview or scan; cancel a drag; close a toast's focus |
| Ctrl+D | Detect items |
| Ctrl+N | Add a selection (centred, a quarter of the glass) |
| Ctrl+Shift+D | Duplicate the selection |
| Delete, Backspace | Remove the selection |
| Ctrl+A | Select the whole glass (one selection over all of it) |
| Tab, Shift+Tab in the canvas | Next and previous selection, then out of the canvas |
| Arrows | Move the selection by 1 mm (Shift: 10 mm; Ctrl: one device step) |
| Alt+arrows | Resize the selection from its bottom end corner, same steps |
| Space | Tick or untick the selection for scanning |
| Ctrl+[ and Ctrl+] | Rotate left and right |
| Ctrl+= , Ctrl+− , Ctrl+0 , Ctrl+1 , Ctrl+2 | Zoom in, out, fit, 100%, zoom to selection |
| Ctrl+G | Switch between Glass and Items |
| Ctrl+Shift+A | Switch between Basic and Advanced |
| Ctrl+Shift+S | Choose scanner… |
| F5 | Refresh scanners |
| Ctrl+L | Focus Save to |
| Ctrl+Shift+O | Open the destination folder |
| Ctrl+, | Preferences |
| F6, Shift+F6 | Next and previous region |
| F1 | Help (opens the README's usage section until there is in-app help) |
| Ctrl+Q | Quit (asks first if a scan is running) |

With no pointer, the arrow keys with no selection pan the canvas.

## Accessibility

- **Focus order** follows reading order: title bar's app menu → settings header (scanner, refresh, preset, detail) → each section's heading then its controls → footer (Preview, Scan or Cancel) → preview tool strip (one Tab stop; arrows move within it) → canvas → readout's units → status bar. The focus is always a visible 2 px accent ring.
- **Names.** Every control has a name from the catalogue; icon buttons are named by their action ("Rotate left"), never by their glyph. Controls generated from device options are named by the device's title. `assert_a11y` runs on every screen in the tests.
- **The canvas** is a group named "Preview". Each selection is a child named "Selection {i} of {n}" with a description of its place and size in the chosen units ("112 by 18.5 millimetres from the corner, 101.6 by 152.4 millimetres, included") and its ticked state. Moving or resizing by keyboard announces the new values politely, at most once a second.
- **Live regions.** Progress is a `ProgressIndicator` with value text ("Scanning item 2 of 3, 41 percent"); state changes are announced politely; errors assertively. Toasts are announced by Lintel.
- **Sections** expose expanded and collapsed. Disabled controls say why in their description (the tooltip's reason).
- **Not colour alone.** The status dot is paired with text; the active selection differs by handles and line style, not only colour; invalid fields carry a message.
- **Reduced motion** removes the detection fade, the results strip's slide and the scan-head animation's easing.
- **Text scale.** Layout is tested at 100%, 150% and 200%; at 200% the narrow layout rules apply earlier because they are driven by logical width.
- Not promised: screen-reader behaviour is checked through the accessibility tree in tests; a pass with Orca on the real app is part of P8's evidence.

## Strings

Every visible string goes through Lintel's i18n as `UiText`. Until Lintel has an app catalogue hook, Platen follows Remix Builder: the catalogue lives in `apps/platen/messages/en-CA/*.toml`, the app's `build.rs` compiles it (with the `en-XA` and `ar-XB` pseudo-locales), and a test fails on an unused key or a literal reaching a widget. Text from the device (option titles, backend error details) and data (paths, file names) is `UiText::data`.

Key scheme: `platen.<area>.<item>[.<part>]`, lower case, hyphens inside a word group, one file per area.

| Area (file) | Holds | Examples |
|---|---|---|
| `app` | Window title, app menu, about | `platen.app.title`, `platen.app.menu.choose-scanner` |
| `scanner` | Header, chooser, connection hints | `platen.scanner.label`, `platen.scanner.chooser.title`, `platen.scanner.connection.network` |
| `scan` | The Scan section | `platen.scan.kind.photo`, `platen.scan.source.flatbed`, `platen.scan.colour.greyscale`, `platen.scan.resolution.hint` |
| `area` | The Area section, sizes, units | `platen.area.size.automatic`, `platen.area.size.a4`, `platen.area.unit.mm` |
| `adjust` | Adjustments | `platen.adjust.sharpen.label`, `platen.adjust.sharpen.low`, `platen.adjust.approximate` |
| `device` | The Scanner options section's own chrome | `platen.device.empty`, `platen.device.auto` |
| `output` | Format, options, naming, destination | `platen.output.format.jpeg`, `platen.output.name.token.date`, `platen.output.name.error.unknown-token`, `platen.output.folder.make-default` |
| `preview` | Tool strip, canvas, items view, readout | `platen.preview.tool.detect`, `platen.preview.selection.name`, `platen.preview.readout.size` |
| `job` | Footer, progress, results | `platen.job.preview`, `platen.job.scan`, `platen.job.progress.item`, `platen.job.saved.one`, `platen.job.saved.other` |
| `state` | Empty and error states | `platen.state.no-scanner.title`, `platen.state.no-scanner.body`, `platen.state.busy.title` |
| `dialog` | Dialog titles and buttons | `platen.dialog.jam.title`, `platen.dialog.large-scan.confirm` |
| `shortcut` | The shortcuts list | `platen.shortcut.preview` |

Parts: `.label`, `.hint`, `.tooltip`, `.title`, `.body`, `.action`, `.a11y` (a name or description that differs from the visible text), and `.one` and `.other` for plurals. Each entry has a `# translator:` note. Voice follows [house-style.md](house-style.md): sentence case, Canadian spelling, an ellipsis on what opens a dialog, errors as "X could not be Y: {reason}".

## Preferences

A custom dialog ("Preferences", 560 × 480) with `tabs`:

- **General**: theme (System · the four themes); units (mm · in); start in (Basic · Advanced); ask before quitting during a scan.
- **Saving**: default destination (`FilePicker`); default template; digits; open folder after scanning.
- **Preview**: preview resolution (Automatic · 50 · 75 · 100 · 150 dpi); detect items after preview (on); keep the last preview between runs (on).
- **Scanners**: show other connections and cameras (off); forget saved scanner settings (a danger button with a confirmation).
