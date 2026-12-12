# What Platen needs from Lintel

Platen is built on Lintel (`liminal-hq-labs/lintel`). This page compares what Platen's UI ([ui.md](ui.md)) needs with what Lintel has, as read from Lintel's `SPEC.md`, its `docs/` and `crates/lintel-widgets/src/` in December 2026. Lintel is experimental and anything here may have changed.

**The proposals below are requests to Lintel's owner. They are not Platen's to build.** Platen never patches Lintel. Where a gap would block a phase, Platen ships an app-local widget in `apps/platen/src/widgets/` built on `lintel-core`'s public `Widget` trait (the route Remix Builder took for its table and image widgets), and drops it when Lintel's version lands. The `WP-UIK-PLT-*` names are suggestions; Lintel's lead numbers its own packages.

## What exists and is enough

| Need | Lintel has | Where |
|---|---|---|
| App loop, worker threads, messages from any thread | `App::update` and `view`, `Task::spawn`, `Proxy<Msg>` | `lintel-core` |
| Layout with right-to-left mirroring | `Row`, `Column`, `Stack`, `Grid`, `Scroll`, `Spacer` over taffy; `Row` and alignment mirror | `lintel-core/src/layout.rs` |
| Window width for responsive layout | `App::width_changed` | `lintel-core` |
| Title bar, window buttons, window menu, status bar | `title_bar`, `window_buttons`, `window_menu`, `status_bar` | `lintel-widgets` |
| Menus | `menu_bar`, `app_menu`, `context_menu`, popup surfaces | `lintel-widgets`, `docs/popups.md` |
| Buttons, checkbox, switch, radio, dropdown, segmented control, text field, badge, card, heading, label, separator | All present | `lintel-widgets` |
| Tabs, sidebar, list (single, multi, tick; virtual rows), tree, vertical scroll view | All present | `docs/lists.md` |
| Folder field with a Browse button, native chooser | `FilePicker`, `dialog_window::pick_in_background` (the XDG portal through `rfd`) | `file_picker.rs`, `lintel-shell` |
| Message, confirm, danger and custom dialogs as child windows; the About window | `DialogSpec`, `AboutDialog` | `dialog.rs`, `about.rs` |
| Toasts with an action, announced politely | `ToastQueue`, `toast_layer` | `toast.rs` |
| Progress, determinate and indeterminate, and a step list | `ProgressBar`, `Steps` | `progress.rs` |
| Tooltips with shortcut, description and "why it is off" | `tooltip` | `tooltip.rs` |
| Drawing a bitmap, smooth or nearest, clipped | `Picture`, `PaintCx::image_with`, `Image::from_rgba8` | `picture.rs`, `lintel-scene` |
| A widget of the app's own that paints and takes pointer and key events | `Widget` trait: `measure`, `paint`, `event`, `access`; `EventCx::modifiers`, `state_mut`; a consumed press keeps receiving moves until release | `lintel-core/src/widget.rs` |
| Animation frames | `Command::RequestFrame`, the frame clock | `lintel-core` |
| Themes, light and dark following the system, changed at run time | `afterglow`, `afterglow-dark`, `afterglow-light`, `afterglow-classic`; `Command::SetTheme` | `docs/theming.md` |
| Focus regions and F6 | `Element::region`, `Command::FocusRegion` | `lintel-core/src/region.rs` |
| Accessibility tree, names enforced | AccessKit roles; `assert_a11y` | `docs/accessibility.md` |
| Headless goldens and scripted driving | `lintel-test` harness, drive interface | `docs/testing.md`, `docs/drive.md` |
| Window icon and app id | `WindowConfig::icon`, `app_id` | `lintel-shell` |
| A ribbon | Present. Platen does not use one (PLT-2) | `ribbon.rs` |

## Gaps

"Blocks" is the Platen phase that cannot look right without it. "Fallback" is what Platen does meanwhile.

| # | Gap | Have today | Blocks | Fallback in Platen |
|---|---|---|---|---|
| G1 | **Image viewer with zoom, pan and a marquee layer**: several draggable, resizable, rotatable selection rectangles over a picture | `Picture` only: one bitmap, contain or stretch, no interaction | P2 | App-local `PreviewCanvas` widget (WP-PLT-6 and WP-PLT-7). This is the largest piece of app-local UI and the first thing to move into Lintel |
| G2 | **Pointer cursor shapes** from a widget (resize arrows, move, crosshair, grab) | The shell sets cursors only for the window's own resize edges; core has no cursor request | P2 polish | Handles are drawn large (10 px, 24 px hit area) and change fill on hover, so the affordance does not depend on the cursor |
| G3 | **Slider** (a range with keyboard steps, optional tick marks, an accessible value) | None | P6; P1 for device options with a range | App-local `Slider` (WP-PLT-4), or a number field alone |
| G4 | **Number field (spin field)**: typed number with unit suffix, step buttons, arrow keys, wheel, min and max, validation | `TextField` only | P1 | App-local `NumberField` composed from `TextField` and two small buttons (WP-PLT-4); validation in the app |
| G5 | **Collapsible section** (a disclosure heading that shows or hides its body, with the expanded state in the tree) | None. The tree's rows expand, and the ribbon folds, but there is no general disclosure | P1 | App-local `Section`: a button-like heading row and a conditional child (WP-PLT-4) |
| G6 | **Split pane** with a draggable divider and a keyboard resize | None. The sidebar is a fixed 220 px | P0 polish | A fixed 340 px settings column; no user resize until this lands |
| G7 | **Horizontal scrolling** in the scroll view | Vertical only | P2 (thumbnail strip), narrow windows | The thumbnail strip wraps into a grid and scrolls vertically |
| G8 | **Partial image updates**: change rows of an `Image` without building a new one, and a resample cache that does not hash every byte of a changing picture | `Image::from_rgba8` builds a new image each time; the down-scale cache is keyed by source bytes and size | P2 at high preview resolutions | Preview is capped at about 1 megapixel and updated at most 15 times a second, which a full rebuild affords |
| G9 | **Double-click and press-and-hold** as widget events | Press, release, click, move; no click count | P2 polish | The canvas times clicks itself with the frame clock |
| G10 | **An app catalogue hook in `lintel-i18n`** so an app's own `messages/*.toml` generate `msg::` keys | Lintel's build script reads only Lintel's own catalogue | P0 | The Remix Builder pattern: the app's `build.rs` compiles `apps/platen/messages/en-CA/*.toml` with a marked copy of Lintel's catalogue code and passes resolved strings as `UiText::data` |
| G11 | **An exported text adapter** (`TextMeasure` over `lintel-text`) | Lives in the gallery and the harness | P0 | A marked copy in `apps/platen/src/text.rs`, as Remix Builder has |
| G12 | **A dropdown with an editable value** (combo box), for resolution on devices that report a range | `Dropdown` picks from a list | P1 polish | A dropdown of common values plus "Custom…" that reveals a number field |
| G13 | **Text field `description` drawn on screen** and an inline validation message | The description reaches assistive technology only | P4 (naming template errors) | A muted label under the field, placed by the app |
| G14 | **Drag and drop of files out of the window**, to drop a finished scan onto another app | None | P8 only | "Open folder" and "Copy path" actions on the result toast |
| G15 | **A thumbnail grid**: selectable picture tiles with a caption and a tick | `List` rows are text; `card` is static | P2 (thumbnail preview), P7 (page list) | App-local tiles in a `Grid`, each a focusable widget (WP-PLT-8) |
| G16 | **Wrapping a label at its container's width** | A label has no width of its own (UIK-189) | Empty and error states | Give long text an explicit width, as the gallery does |
| G17 | **GPU frames presented by the shell** | The shell draws on the CPU backend today | None; the budget in [ui.md](ui.md) assumes CPU | Keep the preview bitmap small on screen; measure with `LINTEL_FRAME_STATS=1` |

## Proposed Lintel work packages

Each is a request, with the finish line Platen needs. Order is by how much Platen gains.

### WP-UIK-PLT-1 — Image viewer and marquee (`image_view.rs`)

- **What.** A widget that shows an `Image` in a viewport with zoom (fit, fill, 100%, steps from 10% to 1600%, Ctrl+wheel about the pointer) and pan (wheel, drag with the middle button or Space held, arrow keys), and a controlled marquee layer: zero or more rectangles in image coordinates, each with a position, size, angle and id, drawn with eight handles and a rotate handle, one of them active.
- **Controlled.** The app owns the rectangles and the view transform; the widget reports `on_change(MarqueeChange)` (moved, resized, rotated, created by dragging on empty space, removed, activated) and `on_view(ViewChange)`. Constraints (bounds, minimum size, snap step, aspect lock with Shift) are parameters.
- **Keyboard.** Tab reaches the viewer; within it, arrow keys move the active rectangle by a step (Shift for ten), Alt+arrows resize, Delete removes, Tab and Shift+Tab move between rectangles, Escape cancels a drag.
- **Accessibility.** The viewer is a group named by the app; each rectangle is a child node with a name ("Selection 2 of 3") and a description of its position and size from the app, and it takes the standard move and resize actions where AccessKit has them.
- **Finish line.** A gallery page with three rectangles over a test picture; goldens at 1x and 2x in en-CA, en-XA and ar-XB; a drive-interface test that drags a handle and reads the new rectangle; a redraw while dragging under 8 ms at 1280 × 800 on the CPU backend with a 1 megapixel image.
- **Unblocks.** Platen P2 without the app-local canvas; P5's detection overlay.

### WP-UIK-PLT-2 — Cursor shapes (`Command::SetCursor` or a `cursor()` on the widget)

- **Finish line.** A widget names a cursor for a region of itself (default, pointer, text, crosshair, move, grab, grabbing, the eight resize directions, not-allowed); the shell applies it on Wayland, X11 and Windows; the harness records it so a test can assert it.
- **Unblocks.** P2 polish. The text field's I-beam would use it too.

### WP-UIK-PLT-3 — Slider (`slider.rs`)

- **Finish line.** Horizontal slider with minimum, maximum, step, optional tick marks and a centre detent, a value label, arrow and Page keys, Home and End, wheel only when focused, right-to-left mirrored, the `Slider` role with value text; disabled and invalid states; goldens.
- **Unblocks.** P6 (adjustments), device options with a range in P1.

### WP-UIK-PLT-4 — Number field (`number_field.rs`)

- **Finish line.** A text field that holds a number: a unit suffix (`dpi`, `mm`, `in`, `px`, `%`), step buttons, Up and Down (Shift for ten steps), minimum and maximum with clamping on commit, locale decimal separator, the `SpinButton` role; `on_commit(f64)` separate from `on_change`.
- **Unblocks.** P1 (resolution, custom size), P2 (selection position and size).

### WP-UIK-PLT-5 — Collapsible section (`section.rs`)

- **Finish line.** A heading row with a chevron that shows or hides its body; controlled (`open`, `on_toggle`); Enter and Space toggle; the expanded state in the accessibility tree; an optional trailing element in the heading (a switch or a reset button); the chevron mirrors in right-to-left.
- **Unblocks.** P1 (the settings column's sections).

### WP-UIK-PLT-6 — Split pane (`split.rs`)

- **Finish line.** Two children with a draggable divider; controlled position with minimum sizes for each side; keyboard resize when the divider has the focus; a double-click resets; mirrors in right-to-left; a collapsed state for one side.
- **Unblocks.** A resizable settings column (P0 polish).

### WP-UIK-PLT-7 — Horizontal and two-axis scrolling (`scroll.rs`)

- **Finish line.** `scroll_view` takes an axis (vertical, horizontal, both); Shift+wheel scrolls sideways; the thumb can be dragged on each axis. Remix Builder asked for the same.
- **Unblocks.** The thumbnail strip (P2), wide content in narrow windows.

### WP-UIK-PLT-8 — Mutable images (`lintel-scene`)

- **Finish line.** An image handle whose pixels can be replaced for a row range, with a generation counter as the cache key in place of a hash of the bytes; both backends upload only the changed rows.
- **Unblocks.** Smooth progressive preview at more than about 1 megapixel.

### WP-UIK-PLT-9 — Click count and long press (`lintel-core`)

- **Finish line.** `WidgetEvent::Click` carries a count using the desktop's double-click time (the `Appearance` already has a `double_click` field).
- **Unblocks.** Double-click to fit a selection or reset zoom.

### WP-UIK-PLT-10 — App catalogue hook and exported text adapter (`lintel-i18n`, `lintel-text`)

- **Finish line.** An app's build script calls one function to compile its own catalogue into `msg::` keys with the pseudo-locales, and `cargo xtask check-i18n` (or a library form of it) runs over an app; `lintel-text` exports the `TextMeasure` adapter. Already requested by Remix Builder.
- **Unblocks.** Removes two copied files from every app on Lintel.

### WP-UIK-PLT-11 — Combo box, drawn field descriptions, thumbnail grid, file drag-out

Smaller requests, each its own package if taken: an editable dropdown (G12); a `description` and an error message drawn under a text field (G13); a selectable picture-tile grid (G15); dragging a file out of the window (G14).

## Which Platen phase waits on what

| Phase | Needs | Blocked without Lintel work? |
|---|---|---|
| P0 Skeleton and static layout | G10, G11 (copies), G6 (fixed column) | No |
| P1 Settings from capabilities | G4, G5, G3, G12 | No: app-local `NumberField`, `Section`, `Slider` |
| P2 Preview and marquee | G1, G2, G7, G9, G15 | No, but it is the costliest fallback: about 1,200 lines of app-local widget. If WP-UIK-PLT-1 is scheduled within the same month, wait for it instead (see the owner decision in [owner-decisions.md](owner-decisions.md)) |
| P3 SANE and the chooser | Nothing new | No |
| P4 Scan to file | G13 | No |
| P5 Detection | G1's overlay | No |
| P6 Adjustments | G3 | No |
| P7 Feeder and PDF | G15 | No |
| P8 OCR, presets, polish | G14, G8 | No |

No phase is hard-blocked. The honest cost of not waiting is app-local widget code that duplicates what Lintel should own, and goldens that change when the swap happens.

## Found by WP-PLT-3

- **G-PLT-S1: window height.** `App::width_changed` reports only the width, so the height rule of "Narrow windows" cannot be driven by the window. Ask: `App::size_changed(width, height)` or a height beside the width.
- **G-PLT-S2: segmented fit.** `segmented` options keep their padding and do not shrink, so four options overflow a 300 px column in the longer pseudo-locale. Ask: equal-width options that fill the track and ellipsize.
- **G-PLT-S3: icons for small buttons.** No icon button and no icon set; the tool strip draws its own marks. Ask: an `IconButton` with the Ribbon icons plus duplicate, remove-all and zoom-to-selection.
- **G-PLT-S4: a section widget.** `SectionHeader` in `apps/platen/src/view/parts.rs` is the app-local collapsible heading (G5 still stands).
