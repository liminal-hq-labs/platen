# User interface

The plan for Platen's window. Nothing is built yet. The model is the reference tool studied in [research.md](research.md); the look is the house style in [house-style.md](house-style.md) drawn with Lintel's widgets and themes; the controls are generated from what the scanner reports ([scanner-capabilities.md](scanner-capabilities.md)). Widgets marked *app-local* are ones Lintel lacks today ([lintel-gaps.md](lintel-gaps.md)).

## Principles

- **Settings beside the picture.** Settings at the start side (left in left-to-right locales), preview at the end side. One window. The preview is always there; the window never grows or shrinks by itself (PLT-1).
- **One layout, two depths.** A Basic and Advanced switch, not separate modes or tabs. Basic shows what most scans need; Advanced adds, and never moves, controls (PLT-2).
- **Discovered, not assumed.** A control exists only when the device, or Platen's software, can honour it. A control that exists but cannot apply now is disabled with a tooltip that says why.
- **Each selection is its own picture.** Adjustments belong to a selection, and automatic adjustment is measured from that selection's pixels, never from the whole glass. The preview shows each selection as it will be saved, live, so a preview can be refined before the final scan (PLT-60).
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
|   Output                      |                                                                  |
|   Scanner options (Advanced)  |                                                                  |
|                               |------------------------------------------------------------------|
|-------------------------------| READOUT ROW (28 px)                                              |
| ACTION FOOTER (fixed)         |                                                                  |
+-------------------------------+------------------------------------------------------------------+
| status bar, 28 px                                                                                |
+--------------------------------------------------------------------------------------------------+
```

| Region | Lintel | Notes |
|---|---|---|
| Title bar | `title_bar` | App menu button at the start (where the desktop's control style puts it), then the quick actions (a `quick_actions` strip of New scan, Save, Undo and Redo, left out when the window is narrow, PLT-391 and PLT-392), the open scanner's name in the centre (the window's own title too; the app's name is on the menu button, PLT-390), window buttons at the end |
| App menu | `app_menu` | Choose scanner… · Refresh scanners · Presets ▸ · View ▸ (Basic, Advanced; Glass, Items; Zoom; Theme ▸; Units ▸) · Preferences… · Keyboard shortcuts · About Platen · Quit. No menu bar by default; "Show menu bar" in View adds File, Edit, View, Scan, Help with the same commands |
| Settings column | `Column` in a region named `settings` (landmark: navigation), on the `bg-sidebar` role, 340 px wide | Fixed width until Lintel has a split pane; then resizable between 300 and 460 px |
| Preview | `Column` in a region named `preview` (landmark: main) | Tool strip, canvas, readout row |
| Status bar | `status_bar`, region `status` | Start: scanner state. End: output summary |
| Toasts | `toast_layer` | Bottom end of the window, over the preview |
| Dialogs | `DialogSpec` child windows | Scanner chooser, preferences, naming help, confirmations |

F6 and Shift+F6 cycle settings → preview → status.

## The settings column

Labels sit above their controls (the column is narrow and translations run long). Each row is a label, a control, and where needed a muted one-line hint. Sections are collapsible (the app-local `widgets/section.rs` fold, standing in for Lintel's `section`, PLT-350) and remember their state. "Vis." is when the control is shown: **B** in Basic and Advanced, **A** in Advanced only, plus any capability condition.

**Order.** Scan · Area · Adjustments · Output · Scanner options. The scanner's own options come last because that list is long and device-made, and it must not push Output away from the three sections used on every scan (PLT-66). The order is the same in Basic and Advanced.

**Collapsed sections say what they hold.** A heading is one 32 px line: the chevron hangs in the 16 px gutter before the column's edge, then the title, then, while the section is folded, a muted summary at the end of the line that ends in an ellipsis when it is short of room ("Colour · 300 dpi", "60 × 80 mm", "Item 2: Auto, 1 changed", "Default", "JPEG · Scans"), so in Advanced a person can fold everything but the section in use and still read the whole setup. An open section's controls start at the same edge as the header's (16 px from the column's edge) and run to 16 px from the other edge; nothing is indented (PLT-350, PLT-351).

**What a section edits.** Scan, Output and Scanner options are settings of the whole job. Area and Adjustments edit **one selection**: the active one. Both headings carry the item's numbered chip (the same chip as on the marquee) so it is plain which item a change lands on. Everywhere a person reads it, the thing is an "Item" (owner decision 36).

### Header (fixed, does not scroll)

| # | Control | Widget | Default | Vis. | Behaviour |
|---|---|---|---|---|---|
| H1 | Scanner | `Dropdown` with a refresh icon `Button` (Lintel's `Refresh` glyph) beside it, no label line over it; the dropdown's accessible name is "Scanner" | The last scanner used, if found; else the only one found; else empty | B | Lists found scanners by name with a connection hint ("Network", "USB"). The last entry is "Choose scanner…", which opens the chooser dialog. Refresh searches again. A 6 px status dot before the name: green ready, amber busy, red offline |
| H2 | Preset | The label inline at the start of the row ("Preset"), then a `Dropdown` with a "Save…" `Button` (and an "Update" button while a saved preset is applied and the form has moved from it) | "Last used" | B (owner decision 37; a short window moves the row into the app menu) | "Last used", "Photo defaults", "Document defaults", then saved presets, then "Manage presets…" (no divider: PLT-304). Choosing one applies every setting that the current scanner supports and lists what it skipped or changed in a toast and a note under the row until the next edit (PLT-301). The applied entry reads "Name (changed)" once the form differs. Save… opens the Save preset window (name, "Include the destination folder"; Replace for a name in use). Manage presets… opens the Manage window (rename, duplicate, delete with Undo). Presets are global files in `presets/`; "Last used" puts back the settings from before the last preset |
| H3 | Detail | The label inline ("Detail"), then a `segmented` that fills the track: Basic · Advanced | Basic | B | Switches the depth. The choice persists |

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

All are software and work on any scanner (PLT-14). **Adjustments are per selection** (PLT-60): every selection owns its own values and its own Auto state, and Auto is measured from that selection's pixels. The section edits the active selection, or the default when nothing is selected. Order on screen is the order of use, not the processing order, which is fixed ([scanner-capabilities.md](scanner-capabilities.md)).

#### What the section is editing

| Scope | When | What a change does |
|---|---|---|
| **Item n** | An item (a selection) is active | Changes that item only. Other items do not move |
| **Default** | Nothing is selected (click empty glass, or Escape in the canvas, or choose "Default" in J16) | Changes the default. Every selection follows the default for each control it has not changed by hand, so the change shows at once on all of them; new and detected selections start from it |
| **Whole area** | There are no selections at all | The same as Default; Scan then treats the scan area as one item and Auto measures that area |

The value a selection ends up with is built in three layers, per control (PLT-61): the **default** (the kind's values plus edits made in the Default scope), then what **Auto** measured from the selection's own pixels (levels, and the automatic threshold and paper colour where those are in use), then the selection's **manual changes** on top. A manual change always wins and is never discarded by Auto measuring again.

#### Controls

| # | Control | Widget | Default | Vis. | Behaviour |
|---|---|---|---|---|---|
| J0 | Show adjustments | An eye toggle icon `Button` at the end of the heading (Lintel has no eye glyph yet, so it draws its magnifier: gap in [lintel-gaps.md](lintel-gaps.md)); tooltip "Show adjustments in the preview" | On | B | Off draws the preview unadjusted everywhere. It does not change what Scan saves; the section says "Hidden in preview" while it is off |
| J16 | Editing | A `Dropdown`: "Default" · "Item 1" … "Item n" | The active selection, else "Default" | B | The scope row, first in the section and pinned under the heading while the section scrolls. Choosing an entry activates that selection on the canvas (and "Default" deselects), so the row and the canvas can never disagree. In the Default scope the chip is replaced by a hollow chip and the row reads "Default for every item" and the folded heading says "Default" |
| J17 | Before | `Button` with its border, held: it is drawn pressed while held and the unadjusted picture shows | — | B, enabled when the scope's picture differs from the unadjusted one | Hold to compare. The active selection (every selection, in the Default scope) is drawn without adjustments, with its crop and rotation kept, and a "Before" tag on its chip. `\` does the same from the keyboard |
| J18 | More | Icon `Button` "⋯" (Lintel's `More`, in the primary text colour). It opens its commands as a list of quiet buttons under the scope row; choosing one or pressing the button again closes it (Lintel's popups cannot hang off an icon button yet) | — | B | **Reset to auto** (drops this selection's manual changes and turns Auto on) · **Keep these values** (turns Auto off and keeps what it measured as manual values, so moving the selection no longer changes them) · **Copy to all items** · **Copy adjustments** and **Paste adjustments** · **Reset to default** (drops manual changes and follows the default's Auto state). Each shows a toast with Undo. In the Default scope the menu is "Reset to the kind's defaults" and "Apply to all items" (drops every item's manual changes) |
| J14 | Levels | *app-local* `LevelsStrip`: a 64 px histogram of the scope's pixels with three draggable markers (black point, midtone, white point) and three `NumberField`s under it | From Auto when it is on; else 0 · 1.00 · 255 | A | The grey fill is the histogram before adjustment, the line over it is after. Values Auto measured are drawn muted (a translucent wash over the field, because Lintel's text field has no tone), without a caption; dragging a marker pins that value (a manual change). A channel `Dropdown` (All · Red · Green · Blue) appears while Restore faded colour is on. Replaces the Levels dialog of the first plan (PLT-66) |
| J1 | Auto | `switch`, first under the scope row; Basic adds the measured values as its hint | Photo: on. Document: off | B | Measures black point, white point and midtone from the selection's own pixels (PLT-60) and shows them: in Advanced in the levels strip and its three fields (the label stays "Auto"), in Basic as "Auto · 12 · 1.08 · 243", the only place the numbers appear there. With no preview the hint is "Measured when scanning" |
| J2 | Brightness | Lintel's `Slider` −100 to 100 with a `NumberField` | 0 | B | A refinement on top of the levels. Double-click the slider, or its reset glyph, to return it to the layer below (auto, else the default) |
| J3 | Contrast | The same | 0 | B | |
| J4 | Saturation | The same | 0 | A, colour only | |
| J5 | Gamma | `Slider` 0.5 to 3.0, step 0.1 | 1.0 (no change) | A | |
| J6 | Threshold | `Slider` 0 to 255 with an "Automatic" `checkbox` | Automatic | B, when Colour is black and white | Automatic is measured per selection, like Auto, and the value found is shown on the slider |
| J7 | Sharpen | `Dropdown`: Off · Low · Medium · High | Photo: Low. Document: Off | B | Hint: "Approximate in preview" |
| J8 | Reduce print pattern | `Dropdown`: Off · Newspaper · Magazine · Fine print | Off | B | For printed originals that show moiré. Hint: "Approximate in preview" |
| J13 | Remove dust | `Dropdown`: Off · Low · Medium · High | Off | B, Photo kind; A otherwise | Hint: "Approximate in preview" |
| J12 | Fix backlighting | `Dropdown`: Off · Low · Medium · High | Off | B, Photo kind; A otherwise | |
| J9 | Remove background | `Dropdown`: Off · Standard · Strong | Off | B, Document kind; A otherwise | The paper colour is measured per selection |
| J10 | Enhance text | `Dropdown`: Off · Standard · Strong | Off | B, Document kind; A otherwise | |
| J11 | Restore faded colour | `switch` | Off | B, Photo kind; A otherwise; colour only | Per-channel levels, measured per selection |

J9 and J10 are mutually exclusive, as in the reference tool: choosing one sets the other to Off. J15 (the old "Reset adjustments" button) is now the Reset entries of J18.

#### Layout: dense in Advanced

Built in WP-PLT-30 (PLT-350 to PLT-359). Order: the scope row (Editing, Before, More), Auto, the levels strip and its three numbers (Advanced), the sliders, then the Corrections fold.

- **One row per slider.** J2 to J5 (and Quality in Output) are label 88 px · slider (flexible) · number 52 px · reset glyph 20 px on one 32 px row, rows touching. A label wider than 88 px puts itself above the track (Lintel's inline label does the fallback; `en-XA` goldens show both forms), and the number and glyph stay level with the track. The form does not depend on Basic or Advanced.
- **Corrections in a true two-column grid** under a sub-heading "Corrections" that folds. The sub-heading's summary lists what is not Off ("Sharpen Low", "All off" when nothing is). It starts open in a window at least 800 px high and folded under that; clicking it keeps the choice. J7, J8, J13, J12 and J9 (and J10 for documents) are cells of equal width, label above (the reset glyph at the end of the label's line), each dropdown filling its cell and sitting at the bottom of the row; J11 is a labelled switch in the last cell.
- **There is no "Reset all".** More has the Reset entries.
- **At 1120 × 720 the tone controls fit.** With Scan, Area and Output folded and an item active, the Adjustments heading, the scope row, Auto, the levels strip and its numbers, and the four sliders are in view with no scrolling, and the Corrections heading is one click away under them (a test asserts the sliders' bottom edge is inside the column's visible bounds). Corrections open below them scrolls in a short window and does not in a tall one.
- **In Advanced the section opens by itself** the first time a preview finishes in a session, and remembers its state after that.

#### How it is made unmistakable

- **The scope row** names the item: its chip (number, in the active selection's accent) and "Selection 2", or the hollow chip and "Default for every selection". It is announced as a polite live region when it changes.
- **The marquee chip carries an adjustment badge and the Items tile spells it out** (WP-PLT-31, PLT-362): `A` (Auto on, nothing changed by hand), `A+` (Auto on, with manual changes), `M` (Auto off, manual values), and no badge when the selection only follows a default that is itself neutral. The badge is text, never colour alone, and is in the selection's accessible description. A tile has no letters over its picture: its caption reads "Item 2 · Auto", "Item 2 · Auto, 1 change" or "Item 2 · Manual" (nothing after the number when the item only follows the defaults). The marquee chip is drawn by Lintel's viewer, so its tooltip, its always-dark look and its place outside a small selection wait for Lintel (`lintel-gaps.md`, G-PLT-31a).
- **A changed control is marked.** A control this selection has changed by hand shows a dot before its label and a reset glyph; a value supplied by Auto is drawn muted with "auto". In the Default scope there are no dots.
- **The scope row** names the item ("Item 2", or "Default for every item"), and the heading beside it carries the chip (number, in the active item's accent, or the hollow chip). It is announced as a polite live region when it changes.
- **The marquee chip and the Items tile carry an adjustment badge**: `A` (Auto on, nothing changed by hand), `A+` (Auto on, with manual changes), `M` (Auto off, manual values), and no badge when the selection only follows a default that is itself neutral. The badge is text, never colour alone, and is in the selection's accessible description.
- **A changed control is marked.** A control this selection has changed by hand shows a dot before its label and a reset glyph; a value supplied by Auto is drawn muted, with no caption. In the Default scope there are no dots.
- **Only the selection changes on screen.** In Glass view a change redraws that selection's rectangle and nothing else; the glass outside every selection is always the unadjusted scan, dimmed.

#### Basic

The same behaviour with fewer controls, in the same order: J0, the scope row (J16, J17, J18), Auto (J1) with its values as a hint, Brightness, Contrast, then the Corrections fold with Sharpen, Reduce print pattern and the kind's extras. No levels strip, no saturation or gamma. Photo has Auto on by default, so in Basic each detected photo is corrected on its own without anything being touched; Document has it off. A manual change made in Advanced is kept and applied when the window is switched to Basic, and the `A+` or `M` badge still shows it.

### Section "Output"

| # | Control | Widget | Default | Vis. | Behaviour |
|---|---|---|---|---|---|
| O1 | Format | `Dropdown` | Photo: JPEG. Document: PDF | B | JPEG · PNG · TIFF · PDF (P4) · "PDF, searchable" (P8, shown only when OCR is available). A format that cannot hold the current depth or mode is disabled with the reason |
| O2 | Quality | The same one-row slider as J2 (label · slider · number), 1 to 100, no reset glyph | 90 | B, JPEG and PDF with JPEG pages | Hint with the estimated size |
| O3 | Compression | `Dropdown` | TIFF: LZW. PNG: Balanced. PDF: Automatic | A | TIFF: None · LZW · Deflate · PackBits. PNG: Fast · Balanced · Smallest. PDF: Automatic (JPEG for colour and grey, lossless for black and white) · JPEG · Lossless |
| O4 | Pages | `radio` group: One file per item · All in one file | PDF: all in one file. Others: one file per item | B, when the format can hold several pages (PDF, TIFF) and the job can have more than one output (a feeder) | P7 (PLT-282) |
| O5 | Embed colour profile | `switch` | Off | A | sRGB tag in P6; a device profile is a later phase |
| O6 | Language of the text | `Dropdown` of installed OCR languages | The locale's, if installed | B, searchable PDF only | P8 |
| O7 | File name | `TextField` holding the template, with an "Insert" `Button` that opens a `context_menu` of tokens | `scan_{date}_{n}` | B | See "Naming". An invalid template marks the field invalid and says why under it |
| O8 | Resulting name | `label`, mono | — | B | The exact next file name, live: `scan_2026-12-12_001.jpg`. With several selections: `scan_2026-12-12_001.jpg … 003.jpg (3 files)`. Read by screen readers as a polite live region when it changes |
| O9 | Counter | `NumberField` "Next number", and a "Digits" `Dropdown` (2 to 6), both labels on one line over their controls | The next free number; 3 digits | A | |
| O10 | Save to | `FilePicker` (path field and "Browse…"), then, in Advanced, a clock icon `Button` for the recent folders (they list under the row) and a reset icon `Button` that shows only while the folder is not the default | The default destination: the XDG Pictures folder + `Scans` | B | See "Destination" |
| O11 | Use as default | `Button`, quiet, "Make default" | — | B, only while the folder differs from the default | |
| O12 | Open folder after scanning | `switch` | Off | B | |

### Section "Scanner options" (Advanced only, last)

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

An empty section says "This scanner reports no further options." A device's native brightness, contrast, threshold or sharpen appears here, named as the device names it, with a hint: "Applied by the scanner, before Platen's adjustments." It applies to the whole scan, not to a selection, and changing it after a preview marks the preview out of date (see "Live adjustments").

### Action footer (fixed)

| State | Content |
|---|---|
| Idle | `Button` "Preview" (default variant) and `Button` "Scan" (accent), side by side, each half the column. Under them, one muted line: what Scan will do — "Scan 2 items to ~/Pictures/Scans" |
| Preview or scan running | A `ProgressBar` (determinate when the device reports its length), a status line ("Previewing… 62%" · "Scanning item 2 of 3 · 41%" · "Page 5"), and `Button` "Cancel" |
| Cancelling | The bar goes indeterminate; "Cancelling…"; Cancel is disabled |
| Scan off | Whenever Scan is disabled the muted line gives the reason (WP-PLT-31, PLT-364): "Choose a scanner first" (no scanner, searching, no scanning system), "The scanner is not responding" (offline, lost, failed, opening), "Another program is using the scanner", "Platen is not allowed to use the scanner", "Fix the file name first", "Save or discard the pages first". The tooltip on Scan says the same, or the exact file-name problem |
| Feeder | The idle line reads "Scan the feeder to {folder}" |

Scan is enabled with no preview: it scans the Size chosen (the whole glass when Size is Automatic, with detection run on the result).

### Kinds

Kind only supplies defaults; every control stays editable.

| Setting | Photo | Document |
|---|---|---|
| Colour | Colour | Colour |
| Resolution | 300 dpi | 200 dpi |
| Size | Automatic | The locale's paper, else whole glass |
| Detect after preview | Yes, several items | Yes, one item (the largest) |
| Auto (per selection) | On | Off |
| Sharpen | Low | Off |
| Format | JPEG, quality 90 | PDF, all in one file |
| Extra adjustments in Basic | Restore faded colour, Fix backlighting, Remove dust | Remove background, Enhance text |

## The preview pane

### Tool strip

One row of icon buttons with tooltips (name, shortcut, and the reason when disabled), grouped by hairlines. The row never wraps (PLT-420): when the groups do not fit, Sensitivity goes first, then the zoom controls, then Rotate, then Duplicate and Remove all, into a "⋯" list ("More tools") that opens in rows under the strip with the same names, tooltips and messages. At 1120 px only Sensitivity is in it; below 900 px the zoom controls are too. Order from the start side:

| Group | Control | Widget | Behaviour |
|---|---|---|---|
| View | Glass · Items | `segmented` | Glass shows the whole scan area with selections. Items shows one tile per selection (see "Items view") |
| Detect | Detect items | `Button` with icon and label | Runs detection on the current preview and replaces the detected selections (hand-made ones are kept). Disabled without a preview |
| | Sensitivity | `Dropdown`: Low · Normal · High | A. Normal by default |
| Selections | Add | toggle `Button` | The next drag on the canvas draws a new selection. Dragging on empty glass always draws one too; the button is for the keyboard and for discoverability |
| | Duplicate | `Button` | Copies the active selection, offset by 5 mm, with its adjustments (Auto measures the copy's own pixels) |
| | Remove | `Button` | Removes the active selection |
| | Remove all | `Button` | With a confirmation toast that offers Undo (the one history: Ctrl+Z undoes it, Ctrl+Shift+Z and Ctrl+Y redo it; the app menu lists Undo and Redo, disabled when there is nothing to do) |
| Rotate | Rotate left · Rotate right | two `Button`s | Turns the active selection's output by 90°. With no selection, turns the whole preview's orientation (for a page laid sideways) |
| Zoom | Zoom out · level · Zoom in | `Button`, `Dropdown` (Fit · Fill · 50% · 100% · 200% · 400%), `Button` | |
| | Zoom to item | `Button` | Fits the active selection to the pane |

### Canvas (*app-local* `PreviewCanvas`; Lintel's image viewer when it exists)

- **Surround.** A neutral ground, never the accent. The glass is drawn as a rectangle in the device's proportions with a hairline border; before the first preview it is the "glass" tone with the empty-state text centred.
- **Zoom.** Fit by default and after each preview. Ctrl+wheel zooms about the pointer; steps of 1.25×; limits 10% to 1600%. Above 400% pixels are drawn hard (nearest), below, smooth.
- **Pan.** Wheel scrolls vertically, Shift+wheel horizontally, middle-button drag or Space+drag pans. Scroll bars appear when the glass is larger than the pane.
- **Selections (marquees).** Each is a rectangle in device millimetres with an angle and an output rotation. Drawn as a 1 px light line over a 1 px dark line so it shows on any picture; the active one in the accent with handles; the area outside every selection is dimmed 35% when at least one selection exists.
  - **Handles.** Four corners and four edges, 10 px squares with a 24 px hit area. A rotate handle on a short stem above the top edge, in Advanced only; it turns the rectangle itself (for an item lying askew), snapping at 0°, 90° and each 15° with Shift.
  - **Drag inside** moves; **drag a handle** resizes (Shift keeps proportions, Alt resizes from the centre); **drag on empty glass** draws a new one; **click** activates; **Escape** during a drag puts it back.
  - **Limits.** Kept inside the source's area; minimum size is the device's minimum or 5 mm; snapped to the device's step on release. At most 50 selections; the Add button says why when the limit is reached.
  - **Badge.** A small numbered chip at each selection's top start corner (1, 2, 3 — the output order) with a tick box: unticked selections stay on the glass but are not scanned. Every new selection is ticked (PLT-27). After the tick comes the adjustment badge (`A`, `A+` or `M`; see "Adjustments"), and "Before" while J17 is held.
  - **Deselect.** A click on empty glass that is not a drag, or Escape with nothing being dragged, leaves no selection active; the Adjustments section then edits the default.
  - **Overlap.** Selections may overlap. Each is adjusted on its own from all the pixels inside its own rectangle, shared ones included; in Glass view the overlap is drawn as the active selection renders it (else the higher number), and the Items view shows each in full.
  - **Output rotation** is shown by a small arrow on the chip pointing to the output's top edge.
- **Context menu** on a selection: Duplicate · Remove · Rotate left · Rotate right · Zoom to item · Set size ▸ (the size list) · Adjustments ▸ (Auto, ticked · Reset to auto · Copy · Paste · Copy to all selections) · Include when scanning (ticked). On empty glass: Add selection here · Detect items · Select whole glass · Zoom to fit.
- **While a preview runs** the picture fills in from the top; rows not yet scanned show the glass tone; a 2 px accent line marks the scan head. Selections from the previous preview are hidden until it ends.
- **After a preview** with Size "Automatic", detection runs by itself and proposes selections, which appear with a short fade (none under reduced motion). A toast says "2 items found" with an Undo that removes them.

### Items view

One tile per selection in output order (Lintel's `TileGrid`, PLT-260): the cropped, rotated, straightened, adjusted picture as it will be saved (the same pipeline the scan runs, on the preview's pixels), its number ("Item n"), a tick box, its adjustment badge, its output size in millimetres (the file name is in the tile's accessible description, PLT-264), and rotate and remove buttons that appear on hover and focus. Enter or a double-click on a tile switches to Glass view zoomed to that selection; Delete removes it. The tiles are not reorderable (PLT-263). Selecting a tile makes that selection active, so the Adjustments section edits it and the tile updates live; the other tiles do not change. With no selections the view says "No items yet. Preview, then detect or draw an item." This is the reference tool's thumbnail preview.

### Readout row

Under the canvas, one line, mono digits:

```text
Selection 2 of 3    X 112.0  Y 18.5    101.6 × 152.4 mm    1200 × 1800 px    about 6.2 MB    [mm ▾]
```

- Units `Dropdown` at the end: mm · in · px. It is the same setting as A3's and the View menu's.
- Pixels are at the chosen resolution; the size estimate uses the format and quality.
- With no selection: the whole glass's size and the pointer's position while it is over the glass.
- X and Y are always measured from the device's origin corner, in every locale.
- In Advanced, while the pointer is over an adjusted selection, the end of the row shows the pixel under it before and after: `R 201 G 188 B 160 → 224 211 186`. It is dropped first when the row is short of room.

## Live adjustments

A preview is made once and refined afterwards: every change to a selection's adjustments, and every move of a selection, is shown on the preview's pixels without scanning again. The final scan then runs the same pipeline on each selection's own full-resolution pixels (PLT-62).

### What is drawn

- **Glass view.** The unadjusted preview, dimmed outside selections, with each selection's rectangle drawn through that selection's own adjustments, in place. Straightening is not shown here (the glass shows items as they lie), so for a rotated selection the Glass view is the same adjustments on unrotated pixels.
- **Items view and the results.** The whole pipeline, geometry included: exactly the function the scan calls, on the preview's pixels.
- **No selections.** The whole scan area is the one item and is drawn adjusted, undimmed.

### When a control changes

1. The control moves at once (it is on the UI thread and never waits for pixels).
2. The change goes to the render worker ([architecture.md](architecture.md)) as the newest request for that selection. There is no fixed delay: an idle worker starts at once, and a request that arrives while one is running replaces any that is waiting and cancels the running one within a few rows. Only the newest ever finishes (latest wins).
3. **Draft, then full.** A selection of more than about an eighth of a megapixel at preview resolution is first drawn from a half-scale copy (a draft, stretched to fit), then replaced by the full preview-resolution result. Smaller selections skip the draft. There is no spinner under 150 ms; after that the selection's chip shows a small busy mark until the full result lands.
4. The levels strip's "after" line and the readout update with the same result, so numbers and picture never disagree.
5. While a slider is being dragged only the active selection renders. Changes in the Default scope, and "Copy to all selections", render the active or nearest visible selection first and the rest after, in output order.

Budgets (measured on the mock backend; see [work-packages.md](work-packages.md), WP-PLT-16): from a slider step to the adjusted selection on screen, 50 ms at the 95th percentile for a typical item (10 × 15 cm at 75 dpi, 295 × 443 pixels) with the Photo defaults; for a selection covering a 1-megapixel glass, 50 ms to the draft and 250 ms to the full result. A handle drag keeps its 16 ms redraw whatever the worker is doing.

### When a selection moves or resizes

- **During the drag** the rectangle is drawn with the values it already has, applied to the pixels now under it. Nothing is measured, so the exposure does not flicker while the hand is moving.
- **150 ms after the last change** (or on release) Auto measures the new pixels, if Auto is on for that selection, the chip shows `A…` for the moment that takes, and the levels strip, the Auto hint and the picture update together.
- **Manual changes are kept.** They sit on top of whatever Auto finds, before and after the move. A value pinned in the levels strip stays where it was put.
- **Auto ignores a thin margin.** It measures the inner 94% of the rectangle (3% in from each edge), so a sliver of lid or a white border at the edge does not set the white point. A selection smaller than 32 × 32 preview pixels, or one with almost no tonal range (blank paper), is left at neutral levels and its Auto hint says why: "Too small to measure" or "Nothing to measure".
- **Detected selections** are measured as they appear, the active one first; a new preview measures every selection with Auto on again and keeps every manual change.
- **Rotating by quarter turns** changes no values. Turning the rectangle itself (the free angle) counts as a move.

### The final scan agrees with the preview

Scan applies, to each selection, the same pipeline with the same values that the preview showed. What Platen does to keep them matched, and what can still differ:

| Topic | What Platen does | What can differ |
|---|---|---|
| Auto's values | They are **the ones on screen**: measured from the preview and carried into the scan, not measured again from the scan (PLT-62). With no preview, or one that is out of date, they are measured from the scan's own pixels in the selection, reduced to preview resolution first so the measurement is the same kind | The scan is a second pass of the lamp: noise and a few levels of exposure drift are the scanner's, and Platen does not chase them |
| Resolution (a 75 dpi preview, a 600 dpi scan) | Every size in a correction is in millimetres, not pixels, so the same setting covers the same amount of paper at any resolution. Tone controls (levels, brightness, contrast, gamma, saturation, threshold, faded colour) do not depend on resolution at all | Sharpen, Reduce print pattern and Remove dust work on detail finer than a preview pixel. They are drawn at preview scale and marked "Approximate in preview". Zooming in cannot show detail the preview did not scan |
| Bit depth | Values are fractions of the range, so a 16-bit scan takes the same curve as the 8-bit preview | A 16-bit result is smoother than the preview can show |
| Colour mode | The preview is scanned in the chosen mode. Changing the mode afterwards marks the preview out of date | Until a new preview, a colour preview is shown converted by software |
| The scanner's own options | The preview is scanned with them. Changing one afterwards marks the preview out of date | The same |
| Geometry | The scan's area is snapped outward to device steps and cropped back to the selection | Up to half a preview pixel at the edges |
| The item moved | Nothing can be done: the selection and its values describe where the item was. Preview again | Everything |

**Out of date.** When Source, Colour, or a scanner option changes after a preview, a quiet strip over the canvas says "The preview is out of date." with a Preview button. Adjustments stay editable and live on the old picture; Auto's values are then measured from the scan itself, and the footer line says so ("Auto is measured when scanning").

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
2. **Scan** makes the job plan ([architecture.md](architecture.md)), with each selection's adjustment values as they stand on screen, checks the destination (exists or can be made, writable, free space against the estimate) and starts. A problem found before the scanner moves is shown inline at the control it concerns, with the focus moved there.
3. **Progress** is in the action footer and, in short, in the status bar. For several items: the bar covers the whole job; the line names the item. Each finished output appears as a tile in a results strip that slides over the bottom of the preview: thumbnail, file name, and Open and Show in folder buttons.
4. **Cancel** (the button or Escape) asks nothing when no file has been written yet. When some outputs are already saved, they are kept and the toast says "Scan cancelled. 1 of 3 files were saved." Cancel never deletes a finished file.
5. **Done.** A success toast: "Saved 3 files to Scans" with the actions Open folder and (for one file) Open. The counter advances. If "Open folder after scanning" is on, the folder opens through the desktop's file manager. The preview and selections stay, so the next scan of the same layout is one press.
6. **Feeder.** Scan runs until the feeder is empty. Each page appears in the results strip. With "All in one file" the pages gather in the page strip and the file is written when the person chooses Save (PLT-280); a cancel or the jam dialog's Save keeps the pages for the same choice. One file a page writes as it goes and has no strip. Straighten is not applied to feeder pages (PLT-286).

Budgets: a click on Preview or Scan changes the footer within 100 ms; cancel returns to idle within 2 s on the mock backend; dragging a handle redraws within 16 ms at 1120 × 720 on the CPU renderer; an adjustment shows on a typical selection within 50 ms ("Live adjustments").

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
| Measuring | Auto is measuring a selection (after a move, a detect or a new preview) | Chip badge `A…`; Auto hint muted | "Measuring…" | — |
| Too small or flat | Auto is on and the selection is under 32 × 32 preview pixels, or has almost no tonal range | Auto hint, inline | "Too small to measure." · "Nothing to measure." | — |
| Rendering | A full result takes longer than 150 ms | A busy mark on the selection's chip; the draft stays on screen | — (accessible value "Updating") | — |
| Before | J17 or `\` is held | "Before" tag on the chip; the selection unadjusted | "Before" | Release |
| Default scope | Nothing is selected | Scope row with the hollow chip | "Default for every selection" | — |
| Adjustments hidden | J0 is off | Section heading; every badge muted | "Hidden in preview" | — |
| Preview out of date | Source, Colour or a scanner option changed after the preview | Inline strip over the canvas; footer line | "The preview is out of date." · "Auto is measured when scanning" | Preview |
| No preview yet | Adjustments edited before any preview | Auto hint | "Measured when scanning" | — |
| Copied to all | After "Copy to all selections" | Toast (neutral) | "Adjustments copied to {n} selections." | Undo |
| Reset | After a Reset entry of J18 | Toast (neutral) | "Selection {i} reset to auto." · "Selection {i} reset to the default." | Undo |
| Settings reset | A settings file could not be read | Toast (warning) | "Settings could not be read and were reset." | Details |

Errors never show a raw status code as the headline. "Details" opens a small dialog with the backend's text and a Copy button.

## Wireframes

Left-to-right locale, 1120 × 720, Basic view unless the heading says Advanced. `(•)` is a selected segment, `[x]` a ticked box, `▾` a dropdown, `━` the accent.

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

Selection 1 is inactive (dashed, muted); selection 2 is active (accent line, eight handles `■`). `[1 x]` is the numbered chip with its tick. With Auto on, as it is for Photo, each chip also carries its adjustment badge (`A`); the drawing leaves it out for room and the next one shows it.

### Adjusting a selection (Advanced)

```text
+--------------------------------+-----------------------------------------------------------------+
| [● Brother MFC-L8610CDW   ▾][↻]| (Glass) Items | Detect items | + ⧉ ✕ | ⟲ ⟳ | – [Fit ▾] + ⤢      |
| Preset [Last used  ▾] [Save…]  |-----------------------------------------------------------------|
| Detail [   Basic | Advanced  ] |          +---------------------------------------+              |
|--------------------------------|          |░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░|              |
|▸ Scan             Colour · 300 |          |░░[1 x A]┄┄┄┄┄┐░░░░░░░░░░░░░░░░░░░░░░░░|              |
|▸ [2] Area           60 × 80 mm |          |░░┆▒▒▒▒▒▒▒▒▒▒▒┆░░░░■━[2 x A+]━━━■━━━■░░|              |
|▾ [2] Adjustments            ⌕  |          |░░┆▒▒ photo ▒▒┆░░░░┃▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓┃░░|              |
| [Item 2        ▾] [Before] [⋯] |          |░░┆▒▒▒▒▒▒▒▒▒▒▒┆░░░░■▓▓▓▓ photo ▓▓▓▓▓■░░|              |
| [on] Auto                      |          |░░└┄┄┄┄┄┄┄┄┄┄┄┘░░░░┃▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓┃░░|              |
| ▁▂▄▆█▇▅▄▃▂▂▁▁▂▃▄▃▂▁▁▁▁▁▁▁▁     |          |░░░░░░░░░░░░░░░░░░░■━━━━━━━━■━━━━━━━■░░|              |
|   ▲          ▲            ▲    |          |░░░░░░░░ (unadjusted, dimmed) ░░░░░░░░░|              |
| [ 34 ]    [ 1.06 ]    [ 236 ]  |          +---------------------------------------+              |
| Brightness ───●─── [  0]       |                                                                 |
|• Contrast   ─────●─ [ 12] ↺    |   Each rectangle is drawn through its own adjustments:          |
| Saturation ───●─── [  0]       |   1 follows Auto (A); 2 has Auto and one change by hand (A+).   |
| Gamma      ──●──── [1.0]       |   Moving the Contrast slider redraws rectangle 2 only.          |
|▸ Corrections       Sharpen Low |                                                                 |
|▸ Output            JPEG · Scans|-----------------------------------------------------------------|
|--------------------------------| Selection 2 of 2  X 112.0 Y 18.5  152.4 × 101.6 mm  1800 × 1200 |
| [   Preview    ] [━━ Scan ━━━] | px  about 6.2 MB   R 201 G 188 B 160 → 224 211 186       [mm ▾] |
| Scan 2 items to Scans          |                                                                 |
+--------------------------------+-----------------------------------------------------------------+
| ● Brother MFC-L8610CDW · Ready                                 2 items · JPEG · 300 dpi · ~12 MB |
+--------------------------------------------------------------------------------------------------+
```

Item 2 is active, so the Area and Adjustments headings carry its chip `[2]` and the scope row reads "Item 2". The three level values are Auto's, measured from item 2's pixels and drawn muted (the numbers sit under the strip with no caption). Contrast was changed by hand: a dot before the label, a reset glyph `↺` after the number, and `A+` on the marquee chip. Item 1 keeps its own Auto values (`A`). Scan, Area and Output are folded to one line each, the chevron in the gutter and the summary at the end; the tone controls then fit in a 720 px window with no scrolling, and Corrections (folded under 800 px, open above) opens below the sliders:

```text
|▾ Corrections                   |
| Sharpen         Reduce print…  |
| [Low        ▾]  [Off        ▾] |
| Remove dust     Fix backlight… |
| [Off        ▾]  [Off        ▾] |
| Remove backgr…  [off] Restore  |
| [Off        ▾]        faded…   |
```

### Nothing selected: editing the default

```text
|▾ [ ] Adjustments            ⌕  |          |░░[1 x A]┄┄┄┄┄┐░░░░░░░░░░░░░░░░░░░░░░░░|
| [Default for every item ▾]     |          |░░┆▒▒ photo ▒▒┆░░░░┌┄[2 x A+]┄┄┄┄┄┄┄┐░░|
|            [Before]        [⋯] |          |░░└┄┄┄┄┄┄┄┄┄┄┄┘░░░░┆▒▒▒▒ photo ▒▒▒▒▒┆░░|
| [on] Auto                      |          |░░░░░░░░░░░░░░░░░░░└┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┘░░|
| Brightness ───●─── [  0]       |          |  (no item is active: both dashed)      |
```

The chip is hollow, the row says "Default for every item", there are no dots, and in Basic Auto's hint is "per item" because there is no one set of numbers to show. Moving Brightness here moves it on every item that has not set its own; item 2's hand-set Contrast is untouched. The levels strip shows the histogram of every item's pixels together, with no markers. Folded, the heading's summary is "Default".

### Items view with badges

```text
| (Glass)(Items) | Detect items | + ⧉ ✕ | ⟲ ⟳ | – [Fit ▾] + ⤢      |
|-----------------------------------------------------------------|
|   +----------------+    +━━━━━━━━━━━━━━━━━━━━━━+                |
|   |                |    ┃                      ┃                |
|   |    photo 1     |    ┃       photo 2        ┃                |
|   |  (as it will   |    ┃   (updates live as   ┃                |
|   |   be saved)    |    ┃   the sliders move)  ┃                |
|   +----------------+    +━━━━━━━━━━━━━━━━━━━━━━+                |
|   [x] 1  A              [x] 2  A+                               |
|   101.6 × 152.4 mm      152.4 × 101.6 mm                        |
|   1200 × 1800 px        1800 × 1200 px                          |
```

### Adjustments in Basic (Photo)

```text
|▾ [2] Adjustments            ⌕  |
| [Item 2        ▾] [Before] [⋯] |
| [on] Auto · 12 · 1.08 · 243    |
| Brightness ───●─── [  0]       |
|• Contrast   ─────●─ [ 12] ↺    |
|▾ Corrections                   |
| Sharpen         Reduce print…  |
| [Low        ▾]  [Off        ▾] |
| Remove dust     Fix backlight… |
| [Off        ▾]  [Off        ▾] |
| [off] Restore faded colour     |
```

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

- Follows the system: `afterglow-dark` (dark) or `afterglow-light`; the View menu and Preferences also list the rest of Lintel's ladder, lightest to darkest (Light, Charcoal, Dark, Afterglow), each with a hint ("warm paper", "neutral grey", "indigo", "near black"), then Classic. The change applies at once (`Command::SetTheme`). An optional `theme-override.toml` changes single colours ([theming.md](theming.md)).
- Every colour is a theme role. The only values Platen defines are relative ones: the 35% dim outside selections and the two-line (light over dark) selection stroke.
- The picture is never tinted. The preview surround is neutral in every theme so colour judgments are not skewed: the `bg-app` role in dark themes, a mid neutral from the panel family in light themes.
- Goldens for every wireframe state in `afterglow` and `afterglow-light`.

## Keyboard

Everything works without a pointer. Shortcuts are shown in tooltips and in the app menu, and listed in a "Keyboard shortcuts" window. One table (`apps/platen/src/shortcuts.rs`) is what the window dispatches from, what the menu shows and what the window lists (PLT-340).

**Keyboard shortcuts window** (menu, F1 or Ctrl+/; PLT-341): a modal window with a scroll area "Shortcuts" under six group headings (Scan, Selection, View, Adjustments, Presets, Window and app); each row is the action then its keys in a monospace column. The keys read left to right in every locale (PLT-346). Close or Escape returns the focus to what opened it.

**About window** (menu, "About Platen"; PLT-342): the icon, the name, "Version" with the Cargo version, the one-line tagline, "Licensed under Apache-2.0 OR MIT", the repository as plain text (no link) and "Built on Lintel", all start-aligned under the icon (PLT-345), and a Close button.

| Keys | Action |
|---|---|
| Ctrl+P | Preview (the strip's and the menu's New scan) |
| Ctrl+S | Save the pages a feeder scan is holding (the strip's and the menu's Save; does nothing with none) |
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
| Escape (nothing running, nothing dragged) | Deselect: the Adjustments section edits the default |
| `\` (held) | Before: show the selection unadjusted |
| Ctrl+U | Auto on or off for the selection |
| Ctrl+Shift+U | Reset the selection to auto |
| Ctrl+Alt+C, Ctrl+Alt+V | Copy and paste adjustments between selections |
| Ctrl+Shift+L | Copy adjustments to all selections |
| Ctrl+J | Focus the Adjustments section (opens it) |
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
| F1, Ctrl+/ | Keyboard shortcuts (F1 stays "Help" in name only: there is no in-app help yet, PLT-341) |
| Ctrl+Q | Quit (asks first if a scan is running) |

With no pointer, the arrow keys with no selection pan the canvas.

## Accessibility

- **Focus order** follows reading order: title bar's app menu → settings header (scanner, refresh, preset, detail) → each section's heading then its controls → footer (Preview, Scan or Cancel) → preview tool strip (one Tab stop; arrows move within it) → canvas → readout's units → status bar. The focus is always a visible 2 px accent ring.
- **Names.** Every control has a name from the catalogue; icon buttons are named by their action ("Rotate left"), never by their glyph. Controls generated from device options are named by the device's title. `assert_a11y` runs on every screen in the tests.
- **The canvas** is a group named "Preview". Each selection is a child named "Selection {i} of {n}" with a description of its place and size in the chosen units ("112 by 18.5 millimetres from the corner, 101.6 by 152.4 millimetres, included") its ticked state and its adjustments ("auto adjusted, 2 manual changes"). Moving or resizing by keyboard announces the new values politely, at most once a second; the values Auto finds after a move are announced once it settles.
- **The scope row** is a polite live region ("Editing selection 2 of 3" · "Editing the default for every selection"). The levels strip is a group of three `Slider`s named "Black point", "Midtone" and "White point", each with value text that says "automatic" when Auto supplied it; the histogram itself is decoration. "Before" is a button with a pressed state.
- **Live regions.** Progress is a `ProgressIndicator` with value text ("Scanning item 2 of 3, 41 percent"); state changes are announced politely; errors assertively. Toasts are announced by Lintel.
- **Sections** expose expanded and collapsed. Disabled controls say why in their description (the tooltip's reason).
- **Not colour alone.** The status dot is paired with text; the active selection differs by handles and line style, not only colour; invalid fields carry a message.
- **Reduced motion** removes the detection fade, the cross-fade from draft to full result, the results strip's slide and the scan-head animation's easing.
- **Text scale.** Layout is tested at 100%, 150% and 200% (goldens under `tests/golden/polish/`). The text scale does not reach the narrow rules through the window's logical width, which is the same at every scale. The width rules (Wide, Medium, Narrow, Stacked) use the window's width divided by the text scale, so a 1120 px window is laid out as 560 px wide at 200% (Stacked, with tabs) and as Medium at 150%; the settings column, the tool strip, the readout and status rows grow with the scale, and a dialog window opens larger by the scale (never past 860 px tall; Preferences and the shortcuts list then scroll). A scale under 100% changes nothing (PLT-343).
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
| `adjust` | Adjustments, the scope row, badges and the levels strip | `platen.adjust.sharpen.label`, `platen.adjust.sharpen.low`, `platen.adjust.approximate`, `platen.adjust.scope.selection`, `platen.adjust.scope.default`, `platen.adjust.auto.hint`, `platen.adjust.auto.too-small`, `platen.adjust.badge.auto.a11y`, `platen.adjust.command.copy-to-all`, `platen.adjust.levels.black.a11y` |
| `device` | The Scanner options section's own chrome | `platen.device.empty`, `platen.device.auto` |
| `output` | Format, options, naming, destination | `platen.output.format.jpeg`, `platen.output.name.token.date`, `platen.output.name.error.unknown-token`, `platen.output.folder.make-default` |
| `preview` | Tool strip, canvas, items view, readout | `platen.preview.tool.detect`, `platen.preview.selection.name`, `platen.preview.readout.size` |
| `job` | Footer, progress, results | `platen.job.preview`, `platen.job.scan`, `platen.job.progress.item`, `platen.job.saved.one`, `platen.job.saved.other` |
| `state` | Empty and error states | `platen.state.no-scanner.title`, `platen.state.no-scanner.body`, `platen.state.busy.title` |
| `dialog` | Dialog titles and buttons | `platen.dialog.jam.title`, `platen.dialog.large-scan.confirm` |
| `shortcut` | The shortcuts list | `platen.shortcut.preview` |

Parts: `.label`, `.hint`, `.tooltip`, `.title`, `.body`, `.action`, `.a11y` (a name or description that differs from the visible text), and `.one` and `.other` for plurals. Each entry has a `# translator:` note. Voice follows [house-style.md](house-style.md): sentence case, Canadian spelling, an ellipsis on what opens a dialog, errors as "X could not be Y: {reason}".

## Preferences

A custom dialog ("Preferences", 560 × 600, the body scrolls, 24 px between sections and 8 px under a heading; PLT-421). Built so far (WP-PLT-25, WP-PLT-27, PLT-151, PLT-156 and PLT-200 to PLT-206): one page with theme (Follow the system, Light, Charcoal, Dark, Afterglow, Classic), the active theme, the colour override (applied or why not, and Reset), default folder (`FilePicker` under a visible "Default folder" caption), default format and units, every change applied and saved at once, and a Done button. The tabs below are the plan for the rest:

- **Presets** (built, WP-PLT-20): the first four saved names, read-only, and Manage presets….
- **General**: theme (System · the ladder · Classic); units (mm · in); start in (Basic · Advanced); ask before quitting during a scan.
- **Saving**: default destination (`FilePicker`); default template; digits; open folder after scanning.
- **Preview**: preview resolution (Automatic · 50 · 75 · 100 · 150 dpi); detect items after preview (on); keep the last preview between runs (on); show adjustments in the preview (on).
- **Scanners**: show other connections and cameras (off); forget saved scanner settings (a danger button with a confirmation).

## Built in WP-PLT-31: chips, panels, the footer and the icons

- **The chip** (`preview::badge::chip`): radius 4, a number or short word in the mono face, accent fill when active, neutral when not. The headings adopt it with the settings column; the marquee's own chip is Lintel's.
- **One state panel** (`view/panel.rs`, PLT-361): no scanner, denied, offline, busy, lost, failed, a preview that failed, the empty Items view and a feeder before its first page. Everything centred, 420 px at the widest, 8 px between lines, 16 px above the buttons. Panels for a state with no scanner, and the feeder's, draw no glass outline; a failed preview on a scanner that is there keeps the glass.
- **A preview that failed** is the panel "The preview could not be finished." with the reason in plain words and the buttons Try again and Details; Details shows the scanner's own message under it and hides it again. Nothing is written in the settings column.
- **A feeder source** has no glass: the centred instruction before a scan, and once pages exist the highlighted page drawn large in the pane with the page strip under it. The "n pages are waiting" toast is gone; the strip is the message.
- **Unticked selections** are dimmed by a veil over them; the muted outline waits for Lintel.
- **Tool strip icons** are Lintel's: rotate left and right, zoom in and out, zoom to item, the bin for Remove and two bins for Remove all. The detection dropdown's closed value reads "Sensitivity: Normal". The app menu button is the icon alone.
- **Preset applied.** The toast says "Applied 'Office pages'. 2 settings were skipped." and the note under the Preset row says what the scanner lacks, made from the list.
- **Toasts** still sit at the window's bottom end over the readout and the status bar: Lintel's `toast_layer` anchors to the window with a fixed 16 px margin and has no inset (G-PLT-31b).
