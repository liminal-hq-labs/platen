# Platen design review 2

Vesper, 2026-12-18. Based on 63 evidence pictures and goldens (every screen and state listed in the brief, dark, light, Charcoal, Classic, `ar-XB`, `en-XA`, 480, 720 and 1120 wide). Nothing was run. File names are under `~/Documents/Liminal HQ/Platen/` (WP folders) or `apps/platen/tests/golden/` (goldens).

## 1. Verdict

It reads as one app: the chrome, type, themes, dialogs and voice are consistent and calm, and the Glass view with per-selection chips and live adjustment is the real thing, not a mock-up. It is not yet a comfortable Advanced daily driver. The settings column wastes about a third of its width and height, so the Adjustments section, the headline feature, is twice as tall as planned and scrolls even in a 1300 px window. The rest is polish: toasts sit on top of the readout and status bar, badges and chips differ between Glass, Items and the headings, and the error states are laid out unevenly. There are no blockers for an en-CA user; there are about a dozen should-fix items, and the right-to-left and long-text goldens hide real breakage.

## 2. Working well

- **Glass view with selections.** Tilted marquee, white handles, rotate stem, dashed inactive rectangles, dark chip with tick, number and badge: `golden/detect/found-three.1x.png`, `golden/adjust/advanced-selection-dark.1x.png`.
- **Only the selection changes.** The adjusted rectangle over the dimmed, unadjusted glass is unmistakable: `WP-PLT-24/e2e/18-adjustments-advanced/09-light-theme-one-change.png`.
- **Changed-control marking.** Dot before the label, reset glyph, `A` becoming `A+`: same picture. "Before" swaps the badge for a "Before" tag: `golden/adjust/before-held.1x.png`.
- **Levels strip.** Before fill, after line, three markers and fields in 100 px: `golden/adjust/advanced-selection-dark.1x.png`.
- **Folded summaries.** "Colour · 300 dpi", "60 × 80 mm", "PNG · Scans" do what was planned (the layout is the problem, see P2).
- **Footer.** Preview and Scan pinned, one line saying what Scan will do; progress with Cancel in the same place: `golden/preview/previewing-62.1x.png`, `golden/scan/scanning.1x.png`. The scan head line is good.
- **Dialogs.** Jam, Save preset, Manage presets and the chooser are small, plain and correct in `en-XA` and mirrored in `ar-XB`: `golden/feeder/jam-en-xa.1x.png`, `golden/feeder/jam-ar-xb.1x.png`, `golden/presets/manage-ar-xb.1x.png`, `golden/scanner/chooser.1x.png`.
- **Voice.** "Put something on the glass, then choose Preview.", "This folder no longer exists." with "Create it", "Drag a page to move it. The file is written when you choose Save.", "A preset named 'Receipts' already exists. Replace it with the settings now showing?" all match house style.
- **Themes.** Dark, Light, Charcoal and Classic all hold together; the picture is never tinted: `golden/themes/afterglow-charcoal-window.1x.png`, `afterglow-classic-window.1x.png`, `afterglow-light-window.1x.png`.
- **Main window mirroring.** Column on the right, tool strip reversed, rotate icons kept: `golden/locales/ar-xb/1120x720-advanced.1x.png`.
- **Narrow layout.** Settings and Preview tabs with the footer pinned: `golden/idle/480x480-advanced-dark.1x.png`, `golden/items/narrow-480x720-5.1x.png`.

## 3. Problems

Owner is Platen unless marked Lintel.

### Settings column and Adjustments

**P1. Sliders take two rows each. Should fix.** `golden/adjust/advanced-selection-dark.1x.png`. Brightness, Contrast, Saturation and Gamma are label-above with a 128 px slider, an 88 px field and about 60 px of dead space: 64 px each, 256 px for four. ui.md asked for one 28 px row. Fix in `src/view/adjust.rs`: one row per slider: label 88 px, slider flexible, number field 52 px, reset glyph 20 px, row height 32 px. Fall back to label-above only when the label is wider than 88 px. Saves 128 px.

**P2. Section bodies are indented 24 px on both sides. Should fix.** `golden/idle/1120x720-advanced-dark.2x.png`. Header controls span x 16 to 324; section controls span 40 to 300. That is 48 of 308 px lost in the narrowest part of the app. Fix in `src/view/column.rs`: section content starts at the column padding (16 px), the same edge as the header; only the chevron hangs in the gutter.

**P3. Folded headings are two lines and the fixed header is 200 px. Should fix.** `WP-PLT-24/e2e/18-adjustments-advanced/01-advanced-selection-2-dark.png`. Each folded section is 54 px (title, then summary underneath); ui.md had the summary at the end of the title line. The header stacks three labels over three rows. Fix: (a) folded heading on one 32 px line, title at the start, muted summary at the end, ellipsis when short of room; (b) header rows with the label inline at the start ("Preset [Last used ▾] [Save…]", "Detail [Basic | Advanced]") and no label line over the scanner dropdown (keep its accessible name). Saves about 140 px together.

**P4. Adjustments order and redundancy. Should fix.** Same picture. The measured values appear three times: in the three fields, as three "auto" captions, and again in "Auto · 34 · 1.20 · 236". Fix in `src/view/adjust.rs` for Advanced: order is scope row, Auto switch (label "Auto" only), levels strip, fields, sliders, corrections. Drop the three "auto" captions and draw Auto-supplied field values in `text-muted` instead. Keep the numbers in the Auto hint in Basic only, where there is no strip.

**P5. Corrections grid is ragged and should fold. Should fix.** Same picture. Dropdowns hug their text (83, 92, 101, 161 px), the second column starts at x 167 in one row and 176 in the next, and Remove background sits alone. Fix: a true two-column grid, each cell half the width, dropdowns filling their cell; Restore faded colour goes in the sixth cell as a labelled switch. Put the grid under a sub-heading "Corrections" that folds, with a summary of what is not Off ("Sharpen Low"), open by default in tall windows, folded under 800 px. With P1 to P5 the tone controls fit at 720 px with the corrections one click away.

**P6. "Reset all" floats at the bottom and reads as a label. Should fix.** Same picture. It is quiet text 40 px below the last control, and More already has the Reset entries. Remove it. Saves 56 px.

**P7. Scope row buttons. Should fix.** Same picture. "Before" has no border and no visible pressed state (`golden/adjust/before-held.1x.png`): it reads as a caption. "More" is drawn muted with its chevron jammed against the text, so it looks disabled. Fix: Before as a bordered quiet button with a pressed fill while held; More as the "⋯" icon button ui.md specified, in `text-primary`.

**P8. "Show" switch in the heading. Should fix.** `golden/scanner/none.1x.png`, `golden/column/flatbed-basic.1x.png`. "Show" does not say what. Folded, it squeezes the summary into three lines ("Adjustments / Default for every / selection"). Fix: replace switch and label with an eye toggle icon button, tooltip "Show adjustments in the preview"; folded summary for the default scope becomes "Default".

**P9. Segmented controls look half-empty. Should fix, Lintel.** `golden/idle/1120x720-advanced-dark.2x.png`, `golden/prefs/dialog-dark.1x.png`. Kind, Colour, Detail, Rotate, Default format and Units draw a full-width track with segments bunched at the start. Fix: segments share the track equally (a `fill` option on Lintel's `segmented` if it has none), or the track shrinks to its content. Pick fill in the column, shrink in Preferences.

**P10. Output section. Should fix.** `WP-PLT-20/e2e/24-presets-save-apply/dark-05-dropdown-open.png`, `WP-PLT-12/02-folder-missing-inline.png`. (a) Quality is a bare number field; ui.md had slider plus field: use the P1 row. (b) "Next number" and "Digits" labels sit at different heights: put both labels on one baseline. (c) Under Save to there is a second full-width dropdown showing a path (the recent folders) which reads as a second destination, with "Reset" as bare text. Fix: recent folders becomes a clock icon button at the end of the path row; Reset becomes an icon button beside it, shown only when the folder is not the default.

### Chips, badges and names

**P11. Three different chips. Should fix.** Heading: a muted purple circle "2". Marquee: a dark rounded rectangle with tick, number and badge. Tile: a tick and a thin circled "A" over the picture, no number. `golden/adjust/items-badges.1x.png`. ui.md says one chip. Fix: one chip component in `src/preview/badge.rs` (radius 4, tabular number, accent fill when active, neutral when not) used in the section headings, on the marquee and on the tile.

**P12. Tile badge is hard to read and unexplained. Should fix.** `golden/adjust/items-badges.1x.png`, `golden/items/keyboard-5.1x.png`. The outlined "A" and the grey "A+" pill sit on white picture areas; in light theme they nearly vanish (`golden/items/ar-xb-light-5.1x.png`). Nothing tells a first-time user what A, A+ and M mean. Fix in `src/preview/items.rs`: take the badge off the picture and spell it out in the caption: "Item 2 · Auto", "Item 2 · Auto, 1 change", "Item 2 · Manual". On the marquee keep the letters and add a tooltip with the same words. I did not see any tooltip on a badge in the pictures.

**P13. Marquee chip is themed. Should fix.** `WP-PLT-24/e2e/18-adjustments-advanced/09-light-theme-one-change.png`. In light themes the chip is pale on a white picture and the "1 A" is faint. The chip sits on the picture, not on chrome. Fix: the chip is always dark with light text (the dark theme's look) in every theme.

**P14. Chip covers small selections. Should fix.** `golden/scan/saved.1x.png`, `golden/preview/two-narrow.1x.png`. The chip is larger than the selection and hides the item and a handle. Fix in the canvas: when the selection is under about 96 × 48 screen px, draw the chip outside, above the top start corner.

**P15. Unticked selections look scanned. Nice to have.** `golden/preview/one-unticked.1x.png`. Only the empty tick box differs. Fix: draw an unticked selection dimmed like the surrounding glass with a muted outline.

**P16. "Selection" and "Item" for the same thing. Nice to have, owner's call.** Scope row, readout and toast say "Selection 2"; tiles, Detect, the found toast and the footer say "Item". Default I recommend: "Item" everywhere a person reads it.

### Toasts

**P17. Toasts cover the readout row and the status bar. Should fix.** Every e2e picture with a toast, clearest in `WP-PLT-8/e2e/10-first-tile-removed-with-undo-toast.png` and `golden/detect/found-three.1x.png`: the units dropdown, the size estimate and the status bar's output summary are hidden. Fix at `src/view/mod.rs:107`: bottom inset of the toast layer is status bar plus readout row plus 8 px (about 72 px), so toasts sit over the canvas as ui.md says.

**P18. Leftover toasts in the evidence. Should fix (tests).** "Selection removed" is in every picture of scenarios 18 and 19; "Saved 2 files" in WP-PLT-8 07 to 12; a stray "Approximate in preview" tooltip in WP-PLT-20 `dark-05-dropdown-open.png`. Fix: each scenario dismisses toasts and moves the pointer off the column before a screenshot that is not about the toast.

**P19. "4 pages are waiting. Save or discard them." Nice to have.** `WP-PLT-17/e2e/22-feeder-duplex-and-reorder/01-duplex-four-pages-dark.png`. It repeats the strip directly above it. Remove the toast; the strip is the message.

**P20. Preset skipped note is said twice and reads badly. Should fix.** `golden/presets/skipped-note-dark.1x.png`. The same four-line sentence is in the note and the toast, with "Skipped: Source: Document feeder (not available on this scanner); Scan both sides (not available on this scanner)". Fix in `messages/en-CA`: toast "Applied 'Office pages'. 2 settings were skipped."; note "This scanner has no document feeder or two-sided scanning, so those were left as they were."

### States

**P21. State panels are unevenly aligned and drawn inside a glass outline. Should fix.** `golden/scanner/none.1x.png`, `golden/scanner/denied.1x.png`, `golden/preview/failed.1x.png`, `golden/items/en-ca-dark-0.1x.png`. Headline centred, body left-aligned at a different indent, buttons left-aligned; "No items yet. Preview, then detect or draw an item." wraps with one orphan word. Fix: one state panel layout: everything centred, 420 px maximum width, 8 px between lines, 16 px above the buttons. With no scanner, draw no glass outline at all (there is no glass to show proportions for).

**P22. Literal backticks in text. Should fix.** `golden/scanner/denied.1x.png` ("in the \`scanner\` group"), `golden/themes/preferences-override-rejected.1x.png`. Fix in `messages/en-CA/state.toml` and the Preferences strings: remove the backticks or render the word in the mono face.

**P23. Footer line and readout lie when Scan cannot run. Should fix.** With no scanner, offline, busy and denied the footer still says "Scan the whole glass to Scans" and the readout shows a glass size (`golden/scanner/none.1x.png`, `offline.1x.png`). With an invalid template Scan is disabled and nothing on screen says why (`golden/scan/template-invalid.1x.png`). For a feeder the footer says "Scan the whole glass to ref" and the readout "Whole glass" (`WP-PLT-17/e2e/22-.../01-duplex-four-pages-dark.png`). Fix in `src/view/footer.rs` and `src/preview/readout.rs`: the footer line gives the reason whenever Scan is disabled ("Choose a scanner first", "The scanner is not responding", "Fix the file name first", "Save or discard the pages first"); feeder wording "Scan the feeder to {folder}" and "Sheet"; readout empty with no scanner.

**P24. Preview failure is an orphan red line. Should fix.** `golden/preview/failed.1x.png`. "The scanner reported a problem." sits between Detail and Scan with no action, while the status bar says "Ready". ui.md: an error toast that stays, with Details and Try again. Fix: remove the column line; show the state panel with headline "The preview could not be finished.", body the plain reason, buttons Try again and Details.

**P25. Jam: green dot and odd progress bar. Nice to have.** `WP-PLT-17/e2e/23-feeder-jam/01-jam-dialog-dark.png`. Status "Paper jam" beside a green dot; the bar shows a stray chip at its end. Fix: amber dot; bar hidden or paused while the dialog is open.

**P26. Feeder pane shows an empty glass. Should fix.** Same feeder pictures. A feeder has no glass, yet a tall outline with wrapped, left-aligned text fills the upper half while the pages are 72 px thumbnails below. Fix in `src/view/pages.rs` and the preview view: no outline for a feeder source; before a scan, the centred instruction; once pages exist, the highlighted page drawn large in the pane with the strip under it.

**P27. Disabled tool-strip buttons barely differ from enabled. Nice to have, Lintel.** Compare Detect items in `golden/idle/1120x720-advanced-dark.2x.png` (disabled) and `golden/detect/found-three.1x.png` (enabled). Fix: disabled drops the border to `border-subtle` and text to 40%.

### Tool strip and icons

**P28. Rotate on tiles looks like an open padlock. Should fix, Lintel.** `WP-PLT-8/e2e/10-first-tile-removed-with-undo-toast.png`, `golden/items/keyboard-5.1x.png`. `RibbonIcon::RotateRight` at 24 px. Fix in Lintel: redraw as a three-quarter circular arrow with an open arrowhead, no closed body; until then Platen passes the same rotate glyph the tool strip uses.

**P29. Icons are catalogue strings. Should fix.** `golden/adjust/advanced-selection-en-xa.1x.png`: rotate left, rotate right, refresh and the reset glyph are pseudo-localized ("[↺ ·]") and wrap to two lines. They are `platen.preview.tool.rotate-left.glyph`, `rotate-right.glyph`, `platen.scanner.refresh.glyph` and `platen.adjust.reset.glyph`. Fix: remove the four keys and use Lintel icons.

**P30. Ambiguous strip icons. Should fix.** Two "+" (add selection, zoom in), "×" and "×ₓ" for remove and remove all while tiles use a trash can, and an unlabelled "Normal" dropdown that nobody will read as detection sensitivity. Fix in `src/view/preview.rs`: Remove uses the trash icon, Remove all the trash with lines; zoom uses magnifier plus and minus; the dropdown's value reads "Sensitivity: Normal".

**P31. Title bar says "Platen" twice. Nice to have.** Every window picture: app-menu button "Platen" and the centred title. Fix: the menu button is the icon only.

### Dialogs

**P32. Preferences is 880 px tall. Should fix.** `golden/prefs/dialog-dark.1x.png`. Taller than the main window, with 180 px empty at the bottom and Done out of reach on a 768 px screen. Headings sit 10 px under the previous section's hint. The folder field has no label; Reset override is a full-width button unlike any other. Fix in the Preferences dialog: 560 × 600, body scrolls, 24 px above each heading and 8 px below, label "Default folder", Reset override at natural width.

**P33. Save preset: no field label; hint is cryptic. Nice to have.** `WP-PLT-20/e2e/24-presets-save-apply/dark-02-save-dialog.png`. Fix: label "Name" above the field; hint "When this is off, applying the preset leaves the folder as it is."

**P34. Manage presets: nine bordered buttons for three rows; rename shows two Rename buttons. Nice to have.** `golden/presets/manage-dark.1x.png`, `manage-rename-error-en-xa.1x.png`. Fix: row buttons become quiet (no border until hover); while renaming, the field replaces the name in place and the row's own buttons are hidden.

**P35. Preset dropdown wraps and overflows. Should fix, Lintel plus Platen.** `WP-PLT-20/e2e/24-.../dark-05-dropdown-open.png` ("Photos 600 / (changed)" on two lines in a 28 px control) and `golden/presets/changed-mark-en-xa.1x.png` (four lines over the Preset and Detail labels). Fix: Lintel's `Dropdown` label is one line with an ellipsis; Platen makes Update an icon button so the dropdown keeps its width.

### Right to left and long text

**P36. The Adjustments, presets-in-window and readout goldens for `ar-XB` are not mirrored. Should fix (tests).** `golden/adjust/advanced-selection-ar-xb.1x.png` has the column on the left and the strip in left-to-right order with only the words reversed; `golden/locales/ar-xb/1120x720-advanced.1x.png` is mirrored correctly. So the Adjustments section has never been looked at mirrored. Fix: `tests/adjust.rs` sets the layout direction the way the locales test does; regenerate and look.

**P37. Data runs reorder in right to left. Should fix.** `golden/locales/ar-xb/1120x720-advanced.1x.png`: "Pictures/Scans/~", "px 3508 × 2551" (reads height by width), "Scans Scan the whole glass to". ui.md: numbers, paths and names stay left-to-right runs. I cannot tell from a still whether this is the pseudo-locale reversing words or a real bidi fault. Fix: wrap every `UiText::data` run and every "n × n unit" group in a left-to-right isolate, then check these three strings.

**P38. A plural string in `ar-XB` comes out in `en-XA` accents. Nice to have (tests).** Toast in `golden/feeder/strip-duplex-ar-xb.1x.png`.

**P39. `en-XA` clipping. Should fix.** `golden/adjust/advanced-selection-en-xa.1x.png`: the scope dropdown wraps to two lines; More runs past the column edge under the scroll bar; "Normal" wraps inside its dropdown; the readout text runs under the units dropdown; "Reduce print pattern" wraps and pushes its dropdown 18 px below its neighbour. Fix: P35's one-line dropdown; P7's icon More; the readout drops its last items before it reaches the dropdown; grid cells align controls to the bottom of the row.

**P40. 720 px wide: the strip wraps to two rows. Nice to have.** `golden/idle/720x560-advanced-dark.1x.png`. ui.md had the zoom group collapse to one dropdown on one row. Fix: move Duplicate, Remove all and Sensitivity into an overflow "⋯" menu under 900 px.

## 4. Top 12 fixes, in order

1. **Column width and rows** (P1, P2): section bodies flush with the header; one-row sliders (label 88, slider, field 52, reset 20; 32 px high), used for Quality as well.
2. **Column height** (P3): one-line folded headings with the summary at the end; inline labels in the header.
3. **Adjustments order** (P4, P6, P7, P8): Auto above the strip, no triple values, no "Reset all", bordered Before with a pressed state, "⋯" More, eye toggle instead of "Show".
4. **Corrections grid** (P5): equal two columns, six cells, foldable "Corrections" sub-heading with a summary.
5. **Toast inset** (P17) at `src/view/mod.rs:107`, and clean scenario screenshots (P18).
6. **One chip, readable badges** (P11, P12, P13, P14): shared chip, always dark on the picture, outside small selections, words on tiles, tooltip on the marquee.
7. **State panel** (P21, P22, P24): one centred layout, no glass outline without a scanner, no backticks, preview failure as a panel with Try again and Details.
8. **Honest footer and readout** (P23): reason line whenever Scan is disabled; feeder wording.
9. **Icons** (P28, P29, P30): glyphs out of the catalogue; trash for Remove; magnifiers for zoom; "Sensitivity: Normal"; Lintel's rotate icon redrawn.
10. **Dropdown and segmented in Lintel** (P9, P35): one-line ellipsis label; equal-width segments.
11. **Right to left and long text** (P36, P37, P39): mirror the adjust goldens, isolate data runs, fix the listed clips.
12. **Preferences and feeder pane** (P32, P26): 560 × 600 scrolling Preferences with proper spacing; feeder shows the highlighted page large, no glass.

## 5. ui.md: not built, or built differently

- **Built differently, change the build:** one-row sliders and the two-column grid; summary at the end of the folded heading; "⋯" More; Quality slider; recent folders as an icon button; app-menu button without a label; tile with its number chip and pixel size; the 640 to 899 px strip.
- **Built differently, change ui.md:** Busy, Offline and No permission are full-pane panels with an accent "Try again", not a toast or a banner over a dimmed preview. The panel is clearer; ui.md should adopt it, keep the last preview dimmed behind it, add "Details" for No permission, and relax "Scan is the only accent button" to "one accent button per surface" (it is already broken by Save n pages, Continue and Done).
- **ui.md was wrong:** "everything on one screen at 720" (PLT-269). With fixes 1 to 4 the tone controls fit and the corrections fold; rewrite that paragraph to say so.
- **No scanner:** ui.md hides Scan, Area and Adjustments; the build shows Scan (Kind only) and Adjustments. Hide them as planned.
- **Scope row:** planned as chip plus "Default for every selection", pinned while scrolling. Built as a plain dropdown; pinning not visible in any picture.
- **Preset row in Basic:** hidden as planned ("B from P8"). I now think Basic should show it: presets are the most Basic-friendly feature. Owner's call.
- **Not seen in any picture, so not judged:** the out-of-date strip, the readout's before and after pixel, the output-rotation arrow on the chip, `A…` measuring and the busy mark, "Too small to measure", the More menu's contents, context menus, the Insert tokens menu, the large-scan dialog, cover open, the Details dialog, Keyboard shortcuts, About, "Show other connections" in the chooser, the Preferences tabs beyond the one page, Threshold in black and white, Enhance text for Document, and the tool-strip labels in wide windows.

## 6. Not judgeable from stills: try by hand

- **Latency and feel:** slider drag to picture, draft then full result, Auto re-measure after a move (does exposure jump?), handle drag, the rotate stem and its snapping.
- **Motion:** detection fade, results strip slide, toast entry and how long an Undo toast stays, reduced motion.
- **Hover and focus:** focus rings (I saw two; the Save preset field's ring looks doubled), hover on tiles and strip buttons, tooltips on every icon and badge, disabled-reason tooltips.
- **Scrolling:** whether the scope row stays pinned, whether focus moves to Save to on a folder error, the column scroll bar next to the More button.
- **Before:** whether holding it feels immediate and whether `\` works with focus in a field.
- **Real pictures:** the mock glass is flat grey, so Auto turns every selection's background white; judge Auto, the histogram and the corrections on real photos and paper.
- **Popups:** every dropdown list other than Preset, the Theme menu on a light theme, dialogs on Wayland.
- **Text scale** at 150% and 200%, HiDPI beyond the two 2x goldens, and a screen reader pass.
- **Drag to reorder** in the page strip, and a hundred-page feed.
