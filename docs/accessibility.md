# Accessibility and the Orca walk-through

This document is a manual test script for the owner. Orca itself cannot run in the build environment (no AT-SPI bus, no speech), so nothing here has been heard: every "announced" line below is what Platen's accessibility tree says Orca should read, taken from the tree the tests dump (`apps/platen/tests/golden/**/*.a11y.txt`) and from the live tree the end-to-end scenarios query. The first job of this script is to find where Orca says something different. Record each difference as a bug against the screen, the step and the name in the tree.

## How to run it

1. Start Platen on the mock scanners, not a real one: `PLATEN_BACKEND=mock cargo run` in `apps/platen`. Use a throwaway `PLATEN_CONFIG_DIR` so your settings are untouched.
2. Start Orca (`orca`), keep its default keys.
3. For every screen below, do the steps in order. After each step, compare what Orca says with the "Should be announced" line. The name is the first thing Orca says, then the role, then the value or state.
4. Names, roles and states are the ones the tree reports. Orca's own wording for a role ("combo box", "tab", "spin button", "switch") may differ from the AccessKit role name used here.

The Tab order is already asserted by scenario `27-focus-order`; this script is about what is heard. The dump of that order is in the evidence folder (`WP-PLT-21/focus-order`).

## Keys used throughout

| Key | Does |
|---|---|
| Tab, Shift+Tab | Next and previous control. The canvas is one stop; inside it Tab and Shift+Tab walk the selections, then leave. |
| F6, Shift+F6 | Next and previous region: settings column, preview, status bar. |
| F1 or Ctrl+/ | Keyboard shortcuts window. |
| Escape | Closes a dialog window and returns to the control that opened it; in the main window it cancels a running preview or scan, or a drag, or deselects. |
| Space, Enter | Press a button or switch; Space on the canvas ticks or unticks the active selection; Enter on an item opens it in Glass. |
| `\` held | Before: shows the active selection unadjusted while held. |

## The main window

Landmarks, in order: the title bar, the navigation "Settings" (scanner, preset, detail, the settings scroll area and the Preview and Scan buttons), the main region "Preview" (view tabs, tool strip, canvas or items, readout), the content info "Status bar", then two live regions.

### Chooser and the empty states

1. Start with no scanner: the window opens. Should be announced: "Platen" window; focus on the title bar. Press Tab until "Search again".
2. In the preview region there is a group named "No scanner was found." holding the buttons "Search again" and "Choose scanner…". Should be announced: group name, then each button by name.
3. Press Enter on "Choose scanner…" (or Ctrl+Shift+S). A window "Choose scanner" opens. Should be announced: dialog "Choose scanner". The list is named "Scanners" with one list item per scanner by name ("Platen Mock Flatbed", "Platen Mock Office", "Platen Mock Film"). Buttons: "Refresh", "Cancel", "Use scanner".
4. Arrow down the list, press Enter. Should be announced: the selected item, then the dialog closes and focus returns to the control that opened it.
5. With SANE missing the group is named "Scanning support is not installed." with one button, "Try again".

### The settings column

1. Tab from the title bar: "Menu", then the toolbar "Quick actions" (one Tab stop; arrows, Home and End move among "New scan (Ctrl+P)", "Save (Ctrl+S)", "Undo (Ctrl+Z)" and "Redo (Ctrl+Shift+Z)"; a dimmed one is still found and says it is off; the toolbar is absent in a narrow window), then the window controls, then combo box "Scanner" (its value is the scanner's name), button "Refresh scanners", combo box "Preset" (value "Last used"), button "Save preset", tab list "Detail" (tabs "Basic" and "Advanced").
2. Left and Right move between the two tabs of the Detail tab list; the tab list is one Tab stop.
3. Tab into the scroll area "Settings". Each section starts with a heading button named for the section ("Scan", "Area", "Adjustments", "Output", "Scanner options") that is announced as expanded or collapsed. Space or Enter toggles it.
4. In "Scan": tab list "Kind" (tabs "Photo", "Document"), tab list "Colour" (tabs "Colour", "Greyscale", "B&W"), combo box "Bit depth", combo box "Resolution". The line under Resolution ("Whole glass: 2551 × 3508 px") is a label read in browse mode only.
5. In "Area": combo box "Size", text inputs "X", "Y", "Width", "Height", combo box "Units", check box "Lock proportions", tab list "Rotate", switch "Straighten".
6. In "Output": combo box "Format", slider "Quality" and spin button "Quality", switch "Embed colour profile", text input "File name" with button "Insert token", text input "Next number", combo box "Digits", text input "Save to", button "Browse…", button "Recent folders", and, once the folder is not the default, button "Reset to the default folder", switch "Open folder after scanning".
7. Every control that is unavailable is announced as dimmed or unavailable (a disabled node): with no scanner every section control is.
8. The buttons "Preview" and "Scan" close the column. The hint under them ("Scan 2 items to Scans") is a label.

### The Adjustments section (Advanced, a preview and a selection)

1. Heading button "Adjustments" (a number badge before it shows how many selections have changes), then the toggle button "Show adjustments in the preview" (pressed).
2. Scope row: combo box "Editing" with the value "Item 2" (the scope: an item or "Default"); button "Hold to compare with the unadjusted picture" (this is Before: hold Space, or press `\`, and release; it lets go when focus leaves); button "More" (it opens a list of buttons under the row: Reset to auto and the rest).
3. Switch "Auto" (in Basic the name carries the measured values); toggled on means the picture is levelled automatically.
4. Levels strip: the group "Levels" holds three sliders named "Black point", "Midtone" and "White point", each announcing its value and range. The strip's markers are not Tab stops; the same three values are the spin buttons "Black point value", "Midtone value" and "White point value".
5. Sliders "Brightness", "Contrast", "Saturation", "Gamma", each followed by a spin button ("Brightness value" and so on). A slider whose value was changed by hand has a bullet in its name ("• Contrast") and a button "Reset Contrast to Auto" after its spin button.
6. Heading button "Corrections" (expanded in a tall window, collapsed in a short one), then combo boxes "Sharpen", "Reduce print pattern", "Remove dust", "Fix backlighting", "Remove background" and switch "Restore faded colour". There is no "Reset all": the reset is in "More".
7. The arrow keys change a slider or spin button. Should be announced: the new value each time.
8. In Basic detail the section is shorter (no levels strip, no saturation or gamma): check that the list above loses exactly those names and that "Auto · per item" replaces the Auto switch when the scope is "Default".

### The canvas and selections

1. Tab to group "Preview" in the main region. Should be announced: "Preview", group. Inside are an image "Preview scan" and a list box "Selections" with options "Selection 1 of 2", "Selection 2 of 2" (each toggled when its tick is on).
2. Tab inside the canvas moves to the next selection and announces its option; after the last, Tab leaves for "Units". Shift+Tab from the first leaves backwards (it takes two presses from the canvas when the second selection is active: the first activates the previous selection).
3. Arrow keys move the active selection by a small step, Shift by a large step, Ctrl by a fine one, Alt with an arrow resizes. The readout under the canvas is a label: "Selection 2 of 2", "X 120.0  Y 120.0", "59.4 × 67.9 mm", "175 × 200 px", "about 184 KB". A live region named "Editing Selection 2" announces the change of the active selection.
4. Space ticks and unticks the active selection; Delete or Backspace removes it and a toast offers Undo.
5. The tool strip: tab list "View" (tabs "Glass", "Items"), button "Detect items", combo box "Sensitivity", buttons "Add selection", "Duplicate selection", "Remove selection", "Remove all selections", "Rotate left", "Rotate right", "Zoom out", combo box "Zoom level", buttons "Zoom in", "Zoom to item".

### The Items view

1. Choose the "Items" tab. The canvas becomes a list box named "Items" with one option per selection ("Item 1 of 5", ...), each toggled when ticked, and two buttons inside each: "Remove Item 1 of 5" and "Rotate Item 1 of 5".
2. Arrow keys move between items; Space ticks; Enter opens the item in Glass; Delete removes it. Should be announced: the option name and whether it is ticked; each tile also has a description (its size and its adjustment, as the tests' `tile description` check asserts) that Orca may read after the name.

### The page strip (feeder)

1. With the Office scanner and its document feeder, scan both sides. A region "Scanned pages" appears: label "Pages", buttons "Discard" and "Save 4 pages", a list box "Pages" with options "Page 1 of 4" and so on, each with "Remove Page 1 of 4" and "Rotate Page 1 of 4", and the label "Drag a page to move it. The file is written when you choose Save."
2. Should be announced: each page option with its position. Reordering is by drag only for now; there is no keyboard move (listed as open).

### Toasts and the status bar

1. A toast is a status node whose name is its message ("Saved 2 files to Scans", "3 items found", "Selection removed"), followed by its buttons ("Open folder", "Undo", "Dismiss"). Should be announced once, politely, when it appears, and not again when focus passes over it.
2. Dismiss it with its "Dismiss" button. A second toast is announced once as well.
3. The status bar is the content info "Status bar" holding a status named for its text ("Platen Mock Flatbed · Ready. JPEG · 300 dpi · ~/Pictures/Scans"). It is a Tab stop (and an F6 region) so it can be read on demand. A scan in progress shows a progress indicator "Scan progress" with its percentage, and a button "Cancel".

## The dialogs

Every dialog is its own window, modal over the main one. Each opens with focus on its default button or its first field, announces its title as the dialog name, and Escape closes it and returns the focus to the control that opened it (scenario 27 checks this for Save preset and Keyboard shortcuts).

| Dialog | Opened by | Should be announced and reachable |
|---|---|---|
| Save preset | "Save preset" button, or Ctrl+Shift+P | Dialog "Save preset"; text input "Name"; check box "Include the destination folder" with a hint under it; buttons "Cancel" and "Save". A name already in use adds "A preset named 'Receipts' already exists. Replace it with the settings now showing?" and the button becomes "Replace". An empty name keeps focus on the field. |
| Manage presets | Preset drop-down, "Manage presets…" | Dialog "Manage presets"; for each preset its name then buttons "Rename Photos 600", "Duplicate Photos 600", "Delete Photos 600"; after a delete the label "Deleted preset 'Receipts'." and button "Undo"; button "Done". |
| Paper jam | A jam during a feeder scan | Dialog "Paper jam"; "A page is stuck in the feeder."; "Clear it, then continue. 3 pages are scanned so far."; buttons "Discard", "Save what is scanned", "Continue" (the default). Escape or the title bar's Close keeps the pages in the strip. |
| Preferences | Menu, "Preferences…", or Ctrl+, | Dialog "Preferences"; radio group "Theme" with six radio buttons; tab lists "Default format" and "Units"; text input "Default destination folder" with "Browse…"; a read-only list of presets as labels; button "Done". Each choice applies and is saved at once. |
| Tool strip "⋯" | Preview pane | Button "More tools" (toggled), after the controls that fit; when open, the controls that did not fit follow it as the same buttons, with the same names and tooltips (PLT-420). |
| Keyboard shortcuts | Menu, F1 or Ctrl+/ | Dialog "Keyboard shortcuts"; a scroll area "Shortcuts" with a heading label per group (Scan, Items, View, Adjustments, Presets, Window and app) and for each row the action label then its keys ("Ctrl+P"). Button "Close". The key text is `UiText::data_ltr`, so it carries invisible direction marks (U+2066 and U+2069); Orca should skip them silently, and if it announces them that is a bug to log. |
| About | Menu, "About Platen" | Dialog "About Platen"; image "Platen icon"; labels "Platen", "Version 0.1.0", the tagline, "Licensed under Apache-2.0 OR MIT", "Source: github.com/liminal-hq-labs/platen", "Built on Lintel"; button "Close". |

## What to log

For every difference, record the screen, the key you pressed, what Orca said and what this document says it should. Particular things to watch:

- Names that carry data (the Auto switch "Auto · 34 · 1.06 · 236", the status text): are they too long to listen to?
- The levels strip sliders are not Tab stops: does Orca's browse mode reach them, and is the spin button route enough?
- A toast heard twice or not at all.
- The canvas: is the selection's description read after Tab, and does "Editing Selection 2" interrupt it?
- Reordering pages: there is no keyboard route yet.
- Focus after Escape from each dialog (checked by the tests, not by ear).
- Any control with no name or an unexpected role.

## What the tests cover and do not

Covered: every control above has a non-empty name (`assert_a11y` runs on every golden, and the drive interface's `named` check on the live tree); the Tab order and Shift+Tab are asserted by scenario 27; Escape returns focus for Save preset and Keyboard shortcuts. Not covered: speech, braille, Orca's own navigation commands, high-contrast modes, and the real window manager's focus rules.
