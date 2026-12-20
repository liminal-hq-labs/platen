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
| G1 | **(Closed: `ImageView`, PLT-140.) Image viewer with zoom, pan and a marquee layer**: several draggable, resizable, rotatable selection rectangles over a picture | `Picture` only: one bitmap, contain or stretch, no interaction | P2 | App-local `PreviewCanvas` widget (WP-PLT-6 and WP-PLT-7). This is the largest piece of app-local UI and the first thing to move into Lintel |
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
| G23 | **The viewer's empty-state text in the accessibility tree**: `ImageView::empty_text` is drawn but not announced, so a screen reader meets the group "Preview" with nothing in it | The text is drawn only | P2 | None: the readout and the tool strip say what can be done; ask Lintel to expose it as the viewer's description |
| G18 | **Image layers in the viewer**: several images placed in picture coordinates over the base picture and under the marquees, each replaceable on its own | `PaintCx::image_with` draws one image into an upright rectangle; the proposed viewer (G1) shows one picture | P6 if the viewer has replaced the app-local canvas by then | The app-local canvas draws the layers itself |
| G19 | **Cheap fast-changing images**: an image identified by a generation, not by hashing its bytes, and replaceable in a sub-rectangle (G8 asks for rows only) | As G8 | P6 at large selections | Selections are small images at preview resolution; drafts are half scale |
| G20 | **Key release, or a "held" state**, for hold-to-compare | Key events appear to be presses only (read from `lintel-core/src/event.rs`; not confirmed) | P6 polish | The key toggles; the held button uses pointer press and release |
| G21 | **Slider extras**: a change event while dragging and a commit on release, a double-click reset, and a marker for a reference value | No slider yet (G3) | P6 | App-local slider |
| G22 | **Input-to-frame timing in the harness**: the time at which a frame containing a given change was painted | `LINTEL_FRAME_STATS=1` reports frame times, not which change a frame holds | P6's latency gate | The app stamps messages and the harness test reads the stamps |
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

### For per-selection live adjustment (P6)

Platen now adjusts each selection on its own and redraws it live as a control moves ([ui.md](ui.md), "Live adjustments"; PLT-60 to PLT-66). None of this blocks Platen, which draws one small image per selection with what Lintel has today, but it changes what the image viewer and the image type should offer. Additions to the requests above:

- **WP-UIK-PLT-1 (image viewer): processed regions.** Beside the base picture, the viewer takes zero or more layers, each an id, a rectangle in picture coordinates and an `Image` with alpha, drawn over the base and under the marquees in the order given, moving with zoom and pan. The app replaces one layer without touching the others or the base. Optional per-layer opacity (for a cross-fade from a draft to the full result) and an optional dim of the base outside the marquees. Finish line addition: a gallery page where one of three regions is replaced 30 times a second while another is dragged, with the redraw under 8 ms.
- **WP-UIK-PLT-8 (mutable images): sub-rectangles and generations.** Replace a rectangle of an image, not only a row range; the cache key is a generation counter, never a hash of the bytes; replacing a 0.25-megapixel image 30 times a second must not allocate per frame on the CPU backend. A way to draw an image scaled up from a smaller one (the half-scale draft) is already there through the destination rectangle.
- **Rotated drawing is not needed.** Platen bakes a turned selection into an upright image with alpha. If the viewer ever draws a layer turned, Platen would drop that step, but it is not asked for.
- **WP-UIK-PLT-9 (click count and long press): key release.** A widget can learn that a key it took was released, or the event carries a held state, so "hold to compare" works from the keyboard.
- **WP-UIK-PLT-3 (slider).** `on_change` during a drag and `on_commit` on release; double-click resets to a given value; an optional marker at a reference value (where Auto put it); a compact one-row form (label, track, value) beside the label-above form.
- **Histogram.** Platen's levels strip is app-local (filled bars, a line, three markers). It needs only filled rectangles and a stroked path, which `lintel-scene` has (`Shape::Path`). No Lintel widget is asked for unless a second app wants one.
- **Messages from a worker.** Results arrive through `Proxy<Msg>` up to about 60 times a second. The need is only that several messages landing between two frames cause one redraw. Not checked whether this already holds.
- **Harness.** A way for a test to learn when a frame that contains a given state was painted (a frame counter or stamp readable through the drive interface), so input-to-frame latency can be a gate.

## Which Platen phase waits on what

| Phase | Needs | Blocked without Lintel work? |
|---|---|---|
| P0 Skeleton and static layout | G10, G11 (copies), G6 (fixed column) | No |
| P1 Settings from capabilities | G4, G5, G3, G12 | No: app-local `NumberField`, `Section`, `Slider` |
| P2 Preview and marquee | G1, G2, G7, G9, G15 | No, but it is the costliest fallback: about 1,200 lines of app-local widget. If WP-UIK-PLT-1 is scheduled within the same month, wait for it instead (see the owner decision in [owner-decisions.md](owner-decisions.md)) |
| P3 SANE and the chooser | Nothing new | No |
| P4 Scan to file | G13 | No |
| P5 Detection | G1's overlay | No |
| P6 Adjustments, per selection and live | G3, G18, G19, G20, G21, G22 | No: one small image per selection through today's `image_with`; app-local slider and levels strip |
| P7 Feeder and PDF | G15 | No |
| P8 OCR, presets, polish | G14, G8 | No |

No phase is hard-blocked. The honest cost of not waiting is app-local widget code that duplicates what Lintel should own, and goldens that change when the swap happens.

## Found by WP-PLT-3

- **G-PLT-S1: window height.** `App::width_changed` reports only the width, so the height rule of "Narrow windows" cannot be driven by the window. Ask: `App::size_changed(width, height)` or a height beside the width.
- **G-PLT-S2: segmented fit.** `segmented` options keep their padding and do not shrink, so four options overflow a 300 px column in the longer pseudo-locale. Ask: equal-width options that fill the track and ellipsize.
- **G-PLT-S3: icons for small buttons.** No icon button and no icon set; the tool strip draws its own marks. Ask: an `IconButton` with the Ribbon icons plus duplicate, remove-all and zoom-to-selection.
- **G-PLT-S4: a section widget.** `SectionHeader` in `apps/platen/src/view/parts.rs` is the app-local collapsible heading (G5 still stands).
- **G15 (picture-tile grid): met** by Lintel's `TileGrid` (WP-PLT-8, PLT-260). One observation for Lintel: the Rotate button's glyph (`RibbonIcon::RotateRight`) reads as an open padlock at 24 px.
- **Observation (WP-PLT-17): `TileGrid` `Strip` text.** The strip lays its caption and detail lines out from the tile height, and clips the second line when the element is no taller than the tiles (a scroll bar's room is taken from it). Platen makes the strip 16 px taller than its tiles (PLT-288). Ask: a strip that adds the scroll bar's room itself.
- **Observation (WP-PLT-17): dialog windows.** A dialog window keeps the theme it opened in when the app's theme changes, and each dialog window gets a new id (2, 3, 4), so a scenario cannot use one id for every dialog.

## Found by WP-PLT-21

- **G-PLT-S5: tile text at a larger text scale.** `TileGrid` sizes a tile's caption and detail lines from the theme's type styles without the appearance's text scale (`tile_grid.rs`, `Metrics::new`, `line_height`), so at 200% the "Item 1" line and the "50 × 60 mm" line overlap. Seen in `apps/platen/tests/golden/polish/text-200-main-advanced-items-preview.1x.png`. Ask: the tile's measure uses the scaled style, as `Label` does.
- **G-PLT-S6: cursors for the common controls.** `Button`, `Dropdown`, `TextField`, `Tabs`, checkboxes and `section` name no cursor, so they show the arrow (no pointer hand, no I-beam over a field). Platen sets the pointer on its own tool buttons only. Ask: the pointer on enabled buttons, tabs, drop-downs, checkboxes and section headings, and the I-beam on text fields.
- **G-PLT-S7 (resolved, UIK-409; WP-PLT-37, PLT-396): a flat app menu shows keys it does not bind.** `Menus::app_entries` items' shortcuts are shown but only the (empty) model's are in `shortcut_table`, so an app must bind them again itself. Platen does, from one table (PLT-340). Ask: bind them, or say so in the docs.
- **Observation: dialog windows and the text scale.** The shell feeds the appearance to dialog windows, so their text grows, but a dialog's window size is the app's: Platen opens them larger by the scale (PLT-343).
- **G-PLT-S8 (resolved in Lintel by UIK-410 and `UiText::data_ltr`; Platen's views adopted it in WP-PLT-37, PLT-390 and PLT-398. Adopted in the dialogs by WP-PLT-32, PLT-423 and PLT-424; `text.rs` keeps its paragraph-direction rule, PLT-399, because the shaper still does not apply isolates): no way to mark a data run's direction.** `UiText::data` carries no direction, the shaper ignores Unicode isolates (U+2066 to U+2069), and `Shortcut::label()` wraps its modifier names in right-to-left embeddings (U+202B) in a right-to-left locale, so "Ctrl+P" drew as "+CtrlP" in `ar-XB`. Platen strips the embeddings from the key text and starts it with U+2066, and its text shaper (`apps/platen/src/text.rs`) shapes a paragraph that starts with U+2066 left to right. Ask: a data-run direction on `UiText::data` (or honouring isolates in `lintel-text`), and a `Shortcut::label` that is one isolated left-to-right run. Also: `Label` has no text alignment, so the About window left-aligns its icon with its text (PLT-345).

## Found by WP-PLT-31

- **G-PLT-31a (resolved, UIK-406; adopted in PLT-395, the chip's tooltip is still not built): the marquee chip.** `ImageView` draws the chip (`paint_chip`, `image_view/paint.rs`) in the raised surface colour of the theme, at the top start corner, whatever the size of the selection. The review asked for a chip that is always dark with light text, drawn outside and above a selection under about 96 by 48 px, with a tooltip of the badge in words, and an unticked selection with a muted outline. None of these can be set from the app. Ask: `Marquee` gets a chip style (dark or themed) and a placement (inside, or outside when the selection is small), a tooltip text, and an `outline` tone.
- **G-PLT-31b (resolved, UIK-407; adopted in PLT-394): toast inset.** `toast_layer` anchors its column to the window (`Anchor::Window`) with a fixed 16 px padding, and the queue's entries are private, so an app can neither lift the toasts above its status bar and readout row nor draw its own. Ask: `toast_layer` takes an inset (`Padding`) or an anchor rectangle.
- **G-PLT-31c (resolved, UIK-407; adopted in PLT-398): centred paragraphs.** `Label` and `PaintCx::draw_text` align every line of a wrapped paragraph to the start whatever the `TextAlign` says (the alignment argument only places the block). Platen's state panel breaks its lines itself. Ask: text style with an alignment, or `Label::align`.
- **G-PLT-31d: icons.** There is no bin with lines (Remove all), so Remove all draws two bins. A dropdown shows the chosen option's own text, so "Sensitivity: Normal" is the placeholder with nothing selected, and the open list shows no tick on the current level. Ask: `RibbonIcon::RemoveAll`; `Dropdown::display(UiText)`.
- **G-PLT-31e (resolved, UIK-408 and UIK-420 `App::started`; the nudge is gone, PLT-397, and the backend starts in `started`, PLT-400): no start-up hook.** The runtime tells the app the appearance only when it differs from `Appearance::default()` (`Runtime::take_appearance`), so an app that starts its work in `appearance_changed` never starts on a desktop with no settings portal. Platen sends the shell one appearance a millionth of a text scale off the default from its first layout. Ask: tell the app the first appearance always, or add `App::started`.

## Found by WP-PLT-42

- **G-PLT-42a: no deterministic window button layout override.** The title bar's button order and side come from the desktop (portal, then gsettings, kwinrc or xfconf), so a scenario's Tab order depends on the machine (this desktop: Close alone; a bare runner: Minimise, Maximise, Close). Platen pins it today by starting the app with `XDG_CURRENT_DESKTOP=KDE` and an empty private config, which gives KWin's defaults (PLT-480). Ask: an environment variable such as `LINTEL_BUTTON_LAYOUT` (a GNOME-style string) that wins over the desktop, and the same for the title bar actions. Not blocking.

## Found by WP-PLT-37

- **Observation: the strip's fit is an estimate.** `quick_actions_fit` doubles the start group when a centred title must stay clear, so with a scanner open the strip goes at about 600 px, a little before the stacked layout starts at 640. Platen follows it (PLT-392). Ask only if the owner wants the strip kept longer: a fit that measures the title.
- **G-PLT-37a (resolved by PLT-440, `Menus::shown_shortcuts`): no accessor for a menu item's shortcut.** `MenuItem::shortcut` and `Menu::entries` are not readable from an app, so Platen lists the rows its menu shows by hand (`SHOWN` in `view/menu.rs`) to leave them out of its own binding. Ask: `MenuItem::shortcut_key()` or `Menus::shown_shortcuts()`.
- **G-PLT-37b (Lintel has `toast_above` and `chip_tooltip`; not yet adopted, PLT-443): the chip's tooltip and the stacked footer's height.** UIK-406 leaves the chip's tooltip unbuilt; the toast inset for the stacked layout uses an estimated footer height, since an app cannot ask a laid-out element for its size. Ask: the chip tooltip; or `toast_layer` anchored above a named element.
- **Observation: `Label` centring needs the width.** Platen's `Centred` is `Label::align(Center)` with a 420 px cap and works; nothing asked.

## Found by WP-PLT-30

- **G-PLT-S9: a text tone for `TextField` and `NumberField`.** The text is always `text.primary`, so a number Auto supplied cannot be drawn muted. Platen lays a 45% wash of the column's colour over such a field (`widgets/wash.rs`), which also dims its border. Ask: a `tone` (or a `muted` flag) on the field.
- **G-PLT-S10: an eye glyph.** `RibbonIcon` has no eye, so the "Show adjustments in the preview" toggle draws the magnifier (`Scale`). Ask: an `Eye` (and perhaps `EyeOff`) glyph.
- **G-PLT-S11: a menu that opens from an icon button.** A `Dropdown`'s list is as wide as its field, and `Menus` holds its model in the window's menu, so an icon button cannot open a short list of commands. Platen lists More's commands and the recent folders as quiet buttons under their row. Ask: an icon `Dropdown` (a button face, a list that is as wide as its content) or a popup anchored to any element.
- **G-PLT-S4 stands.** `widgets/section.rs` is now the column's folding section (PLT-350); Lintel's `section` indents its body 24 px and puts the summary on a second line. Ask: an `indent` option and a summary-at-the-end layout, and the app-local fold goes.
- **Observation: `slider_with_field`.** Its number field is a fixed 88 px and its reset slot 28 px, and the field's natural height is 38 px, taller than the slider's 28 px row. Platen composes the row itself (`adjust::slider_row`) with a 52 px by 28 px field. Ask: widths and a compact height as options.

## Found by WP-PLT-34

- **G-PLT-34a: the harness has no read-write access to the app.** `Harness::app` is shared only, so a test cannot set model state the way a message cannot (the detection tests moved a selection and a brightness through messages instead). Not blocking; ask only if a test needs state no message reaches.
- **Observation: a task that counts a quiet channel.** `Task::stream(rx).untracked()` leaves a woken stream uncounted until it is polled, so a producer that sends and then drops its `Busy` can be reported settled with the item still queued. Platen leaves its backend stream tracked (PLT-401); the plan's `.untracked()` advice for an endless watcher would suit only a stream whose producer holds a guard until its item is delivered. Ask: say so in `Task::untracked`'s documentation.

## Found by WP-PLT-35

- **G-PLT-35a: `Task::blocking` cannot answer "nothing".** A blocking job must return a `Msg`, so a job that is cancelled (or has nothing to say) cannot return without one. Platen uses `Task::blocking_stream` for the histogram, which sends its one message only when it finishes. Ask: `Task::blocking_opt`, whose closure returns `Option<Msg>`, or say in the docs that `blocking_stream` is the form for it. Not blocking.
- **G-PLT-35b: `Harness::dispatch` starts the tasks it returns at once.** The 50-change burst test cannot make input faster than the runtime, as a real drag is (the shell batches a frame's events before a pump), so every render starts and is stopped at its first check. The test asserts on renders finished and cancelled instead. Ask: `Harness::dispatch_many(messages)` (one pump for the lot) or a `dispatch_unpumped`. Not blocking.
- **G-PLT-35c: no repeating timer task.** The "Still connecting" count re-arms a `Task::after` on every tick; a stall in the loop under-counts the seconds. Ask: `Task::every(period, f)` (a stream on `interval`) with the same `keyed` and `in_group`, or a monotonic `Runtime::now` an app can read. Not blocking.
- **G-PLT-35d: a queued job's priority is fixed when it is asked for.** The render queue's order (active selection first) was re-sorted while a request waited; now a selection that becomes active while its job waits keeps its old rank until its own next change (a new job is not asked for just because the rank moved). Ask: `TaskHandle::set_priority`. Not blocking.
