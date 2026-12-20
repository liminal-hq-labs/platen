# End-to-end scenarios

How Platen is driven as a user would, with no window on the owner's desktop: an agent (or `make e2e`) starts the app headless through Lintel's MCP server, uses it by name and by pointer, and checks the tree, the model and screenshots. Decisions PLT-160 to PLT-166, PLT-177, PLT-178 and PLT-195.

## The pieces

| Piece | Where | What it is |
|---|---|---|
| The hook | `apps/platen`, feature `drive` | Lintel's `lintel-drive` protocol, started only when `LINTEL_DRIVE=1`. Off by default; a release build refuses the feature. |
| The actions | `apps/platen/src/drive.rs` | The app's registry: one query and commands that each become one of the app's own messages. |
| The server | Lintel's `lintel-mcp` | A stdio MCP server. Build it with `CARGO_TARGET_DIR=~/source/liminal-hq-labs/lintel/target cargo build -p lintel-mcp` in Lintel. |
| The registration | `.mcp.json` | Names that binary as the `lintel` server, with `LINTEL_MCP_ROOTS=/home/scott/source`. A client that reads `.mcp.json` gets `lintel_session`, `lintel_batch`, `lintel_call_action` and the rest. Change the paths on another machine. |
| The scenarios | `scripts/e2e/*.json` | Replayable files. |
| The runner | `scripts/e2e/run.py` | Speaks MCP to `lintel-mcp` the way an agent's client does and replays the files. Standard library only. |

## Running

```sh
make e2e
```

It builds the app with `--features drive`, then runs every scenario headless (on the mock backend, which `run.py` pins with `PLATEN_BACKEND=mock` unless a scenario names another; scenario 11 uses SANE's `test` device) and writes the pictures under `$TMPDIR/platen-e2e/<scenario>/`. Exit status is 0 when every ready scenario passed. `make e2e` is not part of `make validate`: it needs Lintel's checkout with `lintel-mcp` built beside this repository, and python3. CI runs it headless in the `End-to-end` job, building `lintel-mcp` at the pinned commit and passing it as `make e2e E2E_MCP=PATH` (PLT-453). What `make validate` and `cargo test` do cover is `apps/platen/tests/e2e.rs`: the files parse, each ready scenario has steps and checks the model, and with `--features drive` every action a scenario calls is registered and accepts its parameters.

By hand, with the `lintel` server registered, an agent does the same with tools: `lintel_session` (`start`, `command` the drive binary), `lintel_call_action`, `lintel_batch` with a scenario's steps, `lintel_screenshot`, then `lintel_session` (`stop`). `lintel_record` turns a hand session into a script.

```sh
cd apps/platen && cargo build --features drive
python3 scripts/e2e/run.py --bin target/debug/platen scripts/e2e/02-selection-by-pointer.json
```

Add `"display": "xvfb"` to a scenario's `session` to run the real window shell on a private X server instead of headless (it passes there too). It needs `xvfb-run` and `xauth`, and the X libraries winit opens at run time (`libxkbcommon-x11`, `libxcursor`, `libxi`, `libxrandr`); the `End-to-end` job installs them (PLT-471).

When a session does not start, `run.py` launches the app once more by hand and prints what it said, which tools and libraries are missing, and saves it as `<scenario>-start-failure.txt` in the output folder (CI uploads that folder as `e2e-pictures` on failure; PLT-470). `lintel-mcp`'s own message showed an empty standard error on the first runner.

## The actions

`lintel_list_actions` gives the live list with schemas.

| Action | Does |
|---|---|
| `platen.state` | Read-only JSON: `presets` (saved `names`, `selected` position, `applied` name or `photo`, `document`, `last-used`, `changed`, `note`, `deleted`), detail, view, pane, theme, `active_theme` (the theme id showing), `theme_override` (`status`: `none`, `applied`, `rejected`, `reset` or `reset-failed`, and `detail`), layout, the scanner list and state, the preview phase, percent and every selection, and the form's main settings. |
| `scanner.refresh` | Search again. The backend itself starts in `App::started` in every runner (PLT-400), so a scenario may begin with it only to be sure a search has run. |
| `scanner.choose` `{index}` | The Scanner dropdown. |
| `scanner.retry`, `scanner.chooser`, `scanner.use` `{value}` | Try again; Choose scanner… (opens a window, so nothing in a headless session); the dialog's Use scanner by device id. |
| `mock.unplug`, `mock.plug`, `mock.busy`, `mock.free` `{value}` | `flatbed`, `office` or `film`: pull or restore the mock's cable, or mark it in use by another program (PLT-177). Nothing on screen changes until the app next talks to the scanner or searches. |
| `option.set` `{id, value}` | One of the scanner's own options by its backend id (`test-picture`, `read-delay`), as its control does: `true`, `false`, a number or text (PLT-195). |
| `preview.start`, `preview.cancel`, `scan.start` | The buttons. `scan.start` does nothing until WP-PLT-12. |
| `detect.run`, `sensitivity.set` `{value}`, `selection.undo`, `selection.tick` `{index}` | Detect items (the answer comes a moment later: `preview.detect.running`); `low`, `normal` or `high`; Undo; tick or untick a selection by position. `platen.state` selections also carry `auto`, `manual`, `detected` and `measured`. |
| `adjust.set` `{selection, field, value}`, `adjust.clear`, `adjust.auto` `{selection, on}`, `adjust.revert` `{index}`, `adjust.undo` (an alias of `history.undo`), `history.redo`, `adjust.show`, `adjust.before` | For setting up and undoing; the section's controls send the same `Msg::Adjust` and the scenarios 18 and 19 use the controls themselves. `selection` is the position from 0; `field` is brightness, contrast, saturation, gamma, threshold, sharpen, backlight, dust, print_pattern, background, text, restore_colour or levels_black, levels_mid, levels_white. `platen.state` selections carry `adjust` (manual values, effective values, badge, changed count, levels) and `tile` (stage, generation, checksum, mean luma); the top level carries `render` (`stamp`, `idle`, counters) and `adjust` (scope, whether Before is held, the defaults, the histogram's totals). |
| `selection.add`, `selection.all`, `selection.none` | The tool strip's Add item, an item over the whole glass, and Remove all items (the tool strip's buttons read "Add item", "Duplicate item", "Remove item", "Remove all items" and "Zoom to item" since WP-PLT-31). |
| `setting.set` `{name, value}` | One of 28 named settings with its value as text (`kind`, `colour`, `source`, `depth`, `resolution`, `resolution.dpi`, `size`, `orientation`, `rotate`, `area.x`, `area.y`, `area.width`, `area.height`, `units`, `duplex`, `straighten`, `lock`, `embed`, `open_after`, `format`, `compression`, `quality`, `template`, `digits`, `counter`, `folder`). Lists are by position. |
| `theme.set`, `detail.set`, `view.set`, `pane.set` | The theme (`system`, `light`, `charcoal`, `dark`, `afterglow`, `classic`), Basic or Advanced, Glass or Items, the stacked layout's tab. |
| `mock.jam` `{value, count}`, `mock.unjam`, `mock.load` `{value, count}`, `mock.blank_backs` `{value, on}` | The mock's feeder: jam after that many more pages, clear it, put that many sheets in (a fresh stack gives the same pages), make duplex backs blank (WP-PLT-17). |
| `scan.jam` `{value}` | Answer the jam question (`continue`, `save`, `discard`, `dismiss`) in a headless session, which has no dialog window. |
| `prefs.open` | Opens the Preferences window. Closing it is a click on its Done button with `"window": 2` (PLT-163). |

## A scenario file

```json
{"scenario": "name", "description": "…", "status": "ready", "session": {"size": [1120, 720]},
 "steps": [ …lintel_batch steps… ], "expect": [{"as": "found", "path": "scanner.state", "equals": "ready"}]}
```

- `steps` are `lintel_batch` steps (`call`, `act`, `wait_for`, `assert`, `query`, `screenshot`). `phases` (a list of `{"steps"}`) split a scenario into several batch calls on one session.
- `expect` checks the result of a `call` step that has an `as`, by a dotted path (`preview.selections.0.w`), with `equals`, `min` or `max`. This is how the model, which is not on screen, is checked.
- `status: "pending"` marks a scenario written ahead of its package. It has `pending_reason` and `intended_steps` and is listed, not run.
- `session.env` values may contain `{tmp}`, a fresh folder for the run (PLT-178); the scenarios that change settings point `PLATEN_CONFIG_DIR` at it. `{here}` is `scripts/e2e` (PLT-195). Every session starts with `PLATEN_BACKEND=mock` unless `session.env` sets it.
- `lintel-mcp` only starts programs under `LINTEL_MCP_ROOTS` (`.mcp.json` sets `/home/scott/source`); a binary copied elsewhere needs that variable widened. `make e2e` puts this checkout (where it copies the binary to `.e2e-bin`) in front of the variable's value (or of `~/source` when unset), so a CI runner, which has no `~/source`, needs nothing else; the `End-to-end` job also sets it to the checkout (PLT-460). The pictures go under `$TMPDIR`, which `lintel-mcp` may always write to.
- Wait for the scanner with a `wait_for` on the status line (`Status`, name contains `Ready`), not on the Scanner dropdown's value: the name appears while the scanner is still opening.
- A batch cannot wait for work that needs the app's event loop, so opening a window (Preferences) and closing it are separate phases. Each dialog window opened in a session takes the next number (`window: 2`, then 3, 4…, PLT-309), the runner does not wait for a window that is not there yet, so end the phase that opens one with a settle of a second, and typing into a window is a `keys` step with `window`.
- A phase with `"restart": true` stops the app and starts it again over the same environment, so a scenario can show what survives a quit (PLT-308).

## The scenarios

| File | Status | Covers |
|---|---|---|
| `01-launch-and-preview` | ready | Headless start, the three mock scanners, names and enabled states of the main controls, a preview filling the glass. |
| `02-selection-by-pointer` | ready | A pointer drag on the glass makes one selection; the tool strip enables; Select all; Remove all. |
| `03-change-settings` | ready | Settings by name and by clicking a tab; the model, the status line and the file name field agree. |
| `04-theme-and-preferences` | ready | Three themes by action; the Preferences window opened, read (six theme choices), a theme chosen in it, closed with Done; the main window works again. |
| `12-theme-ladder` | ready | View, Theme in the tree: Follow the system, Light, Charcoal, Dark, Afterglow, Classic in that order with their hints; each theme chosen by the menu, by action and in Preferences, with the main window and the Preferences window photographed under all six (WP-PLT-27). |
| `13-theme-override-applied` | ready | A valid `theme-override.toml` in a temporary config folder is applied at start; Preferences says how many colours; Reset turns it off and renames the file to `theme-override.toml.off` (`files` checks both names). |
| `14-theme-override-contrast` | ready | An override that breaks contrast is rejected at start and reported in Preferences, the file untouched. |
| `15-theme-override-unknown-role` | ready | An unknown role is reported by name; Reset sets the file aside. |
| `05-detail-and-view` | ready | Basic shows Preset (owner decision 37) and hides Bit depth, Advanced shows both; Glass and Items. |
| `08-choose-each-scanner` | ready | Each of the three scanners chosen: name, state, enabled controls and the scanner's own options in the tree; a setting kept per scanner (a scanner never used starts from the last settings used, PLT-305: the Office takes the Flatbed's 75 dpi as the nearest it has, 100); the Auto box accepted (`SetAuto`). |
| `09-unplug-and-replug` | ready | Lost mid-use, not responding, replugged; gone from the list, found again; busy then free. The controls that need a scanner are off in each state. |
| `10-status-bar-spans-480`, `-720`, `-1120` | ready | The status bar's box is the window's full width and 28 px, dark and light. |
| `11-sane-test-device` | ready | The real libsane, with only SANE's software `test` device enabled (`scripts/e2e/sane-test-config/dll.conf`, `SANE_CONFIG_DIR`, `PLATEN_BACKEND=sane`): both `test:` devices in the list; the column generated from its real options (Source, depth, 1 to 1200 dpi, the test picture list, a switch, a button, a read-only and an inactive option); a preview of the Grid and the Colour pattern; the test options switched on (every option kind, the odd `-42.17 to 32768` range); the feeder; a preview cancelled part-way with slow reads and previewed again; an I/O error from the device shown as Lost and Try again. **Pending for the scan job (WP-PLT-12):** scan the Grid to `{tmp}` and check the file's size, a three-pass colour scan and a hand-scanner page of unknown height (the `pending` note in the file). |
| `06-scan-to-folder` | ready | Preview, draw three selections, scan to PNG, JPEG, TIFF and PDF in temporary folders and check the files; cancel part way; a missing, a read-only folder and a bad template. |
| `07-detect-items` | ready | Preview the mock flatbed's glass: three selections (7 and -12 degrees, and the card) with measured values, Undo by the toast's button, Detect items by its button, a hand-made selection kept, the sensitivity, then Straighten on and off with one item scanned each way into temporary folders. Touching photos are covered by `tests/detect.rs` (the mock cannot lay them edge to edge). |
| `16-live-preview` | ready | Two selections on two mock photos; `adjust.set` brightness and contrast on one only; `platen.state` shows only its tile changed (checksum, mean luma, generation) after the next frame stamp; the Glass and Items views; `adjust.undo` returns the pixels. |
| `17-scan-equals-preview` | ready | Scan two selections plain, adjust one, scan again: the untouched selection's PNG is byte for byte the same, the other differs and is brighter (decoded here). |
| `20-items-view` | ready | Three selections drawn; the Items view by a real click on its toggle; clicks on tiles make the selection active (`preview.active`, the form's area); a tick clicked off and Scan writes two files; Rotate on a tile; Enter then Glass zoomed (`preview.canvas.zoom` is `scale`); a double-click does the same; Remove then Undo; Delete. `platen.state` gained `preview.canvas` and each selection's `rotation`. |
| `18-adjustments-advanced` | ready | Window 1120 by 1300. Two selections; the Brightness slider thumb is dragged by pointer, a Contrast number is typed, the reset glyph, the Auto switch, Before (pressed and released), and More with Reset to auto are clicked. The slider drag uses absolute coordinates, so it moves with the column's layout. Only the active selection's tile changes each time; each reset returns the earlier checksum. Dark and light screenshots. |
| `24-presets-save-apply` | ready | Photo, 600 dpi, Remove background Strong and Remove dust Low set by clicks (default scope), saved from the Save… window under a name typed in it; settings changed (the dropdown reads "(changed)", Update appears); the preset chosen in the Preset dropdown and the settings return. Dark and light. Then the Save window's duplicate (Replace) and empty-name states and the Manage window's duplicate, delete and Undo. `files` checks the preset files. |
| `25-presets-skipped-on-other-scanner` | ready | A preset made on Mock Office (feeder, both sides, 600 dpi) by clicks, applied from the dropdown on Mock Flatbed and on Mock Film: `platen.state` `presets.note` equals the exact sentence listing what was skipped, the column and the toast show it; back on the Office its own settings return. |
| `26-presets-persist-restart` | ready | A preset saved through the window, the app stopped and started again over the same config folder (`restart`), the dropdown lists it, the scanner's own last settings came back, and choosing it applies it. |
| `19-adjustments-basic-and-scope` | ready | The scope row picks Item 1, Item 2 and Default; a default contrast reaches only the selection without its own; Basic and back change no picture and lose no value. Dark and light screenshots. |
| `21-feeder-scan-until-empty` | ready | The mock Office and its document feeder by real clicks; five sheets scan to five PNGs and the feeder runs empty; an empty feeder gives the "The feeder is empty." toast; a cancel in a thirty-sheet feed keeps the pages already written. |
| `22-feeder-duplex-and-reorder` | ready | Scan both sides by a real click; four pages in the strip with Front and Back; a real drag moves the last page first, a tick is cleared, Save writes a PDF whose pages are decoded and compared with an untouched scan (`pdf_pages`, `pdf_order_of`). |
| `23-feeder-jam` | ready | Display `xvfb`. A jam after three of eight sheets opens the dialog window (each dialog is a new window id: 2, 3, 4, 5); Continue gives eight pages in one PDF, Save what is scanned a three-page PDF, Discard no file, closing the dialog keeps the pages in the strip. Dark and light. |

Scenarios 02 and 06 remove the three proposals detection makes after their preview (`selection.none`) before they draw their own.

| `28-undo-redo` | ready | Preview with three items found; a fourth drawn by pointer, its Auto switched (Ctrl+U) and turned (Ctrl+]). Ctrl+Z four times takes back the turn, the switch, the drawing and the detection (`can_undo` and `can_redo` checked each time); Ctrl+Shift+Z and Ctrl+Y bring them all back to the same item with the same tile checksum; Undo and Redo from the app menu by real clicks do the same. |
| `27-focus-order` | ready | Display `xvfb`. From the Menu button in Advanced with a preview and two selections: Tab 80 times and Shift+Tab 80 times (the window controls are Minimise, Maximise and Close in that order, pinned by the scenario with `XDG_CURRENT_DESKTOP=KDE`, PLT-480), the focused node recorded each time (`tab-forward.txt` and `tab-back.txt` beside the pictures) and asserted by node path with the runner's `sequence` check: settings column top to bottom (Adjustments scope, Before, More, levels numbers, Auto, sliders), Preview and Scan, tool strip, canvas, Units, status bar, Quick actions and the three window controls, round to Menu; no node twice in a cycle. Escape closes Save preset (real click on its button) and Keyboard shortcuts (menu clicks, then F1) and the opener has the focus again. |

From WP-PLT-26 on, each app package adds or extends a scenario here.

**The toast convention.** A scenario that clears the detected proposals with `selection.none` gets an "Item removed" toast; before any picture that is not about a toast it clicks the real Dismiss button (target role Button, name Dismiss) and waits for the button to go, and keeps the pointer off the settings column so no tooltip is showing. A preview is awaited by its "3 items found" toast, not by the status line's "Previewing", which can pass between two polls at 75 dpi (PLT-348).

**The sequence check.** An `expect` entry `{"as", "path", "sequence": [...]}` collects every result with that `as` in order (a `repeat` of key press and `query` of the focused node: `{"select": {"state": {"focused": true}}}`), compares the values at `path` and writes them to `<as>.txt`. A `repeat` is at most 50 times, so a long walk is two repeats.

## What it does not show

The pictures are Lintel's CPU rasteriser, exact and independent of the GPU, so they say nothing about the GPU path, the compositor's shadow or real window chrome. Input goes in at Lintel's event boundary, not through X11 or Wayland, so a real pointer, the keyboard layout and the system's focus rules are not exercised. The backend is the mock, except scenario 11, which is libsane's software `test` device: nothing here has touched a real Epson or Brother.
The pictures are Lintel's CPU rasteriser, exact and independent of the GPU, so they say nothing about the GPU path, the compositor's shadow or real window chrome. Input goes in at Lintel's event boundary, not through X11 or Wayland, so a real pointer, the keyboard layout and the system's focus rules are not exercised. The backend is the mock.

## File checks and setup

A `files` check may also decode a PNG: `mean_luma` `[min, max]`, `identical_to`, `different_from`, `brighter_than` (with `brighter_by`), the other path with `{tmp}`. A later phase may use `"@name.render.stamp+1"` in a `stamp_at_least` wait, and an `expect` may say `same_as`, `differs_from` or `greater_than`.

A `files` check on a PDF may also say `pdf_pages` (the page count) and `pdf_order_of` (`{glob, pages}`: for each of its pages, the index of the reference file's page with the same picture), read by `run.py` without a PDF library. A scenario may have `setup` (`mkdir` and `readonly`, lists of folders made before the session, and `write`, a map of file path to text written first) and `files`, checked after the steps: `{"glob", "count" or "min_count" and "max_count", "magic" (JPEG, PNG, TIFF, PDF), "min_bytes", "min_size": [w, h]}`. `{tmp}` is expanded everywhere. `PLATEN_E2E_KEEP=1` keeps the folder. Drive actions added by the scan job: `scan.cancel`, `scan.confirm`, `folder.create`, `results.dismiss`, `section.toggle`.
