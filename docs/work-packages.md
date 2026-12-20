# Work packages

The build order for Platen. Each phase ends with an app that runs and can be photographed. One builder per package; packages that own the same files never run together. Decisions are in [decisions.md](decisions.md), the UI in [ui.md](ui.md), the crates in [architecture.md](architecture.md), Lintel's gaps in [lintel-gaps.md](lintel-gaps.md).

## Phases at a glance

| Phase | Outcome you can see | Packages | Needs |
|---|---|---|---|
| P0 | A window with the static layout: column, empty preview, footer, status bar. CI green | WP-PLT-1, 2, 3 | — |
| P1 | The settings column is generated from the mock scanner's capabilities and changes with the source | WP-PLT-4, 5 | P0 |
| P2 | Preview fills in from the mock; selections can be drawn, moved, resized; Items view | WP-PLT-6, 7, 8 | P1 |
| P3 | Real scanners through SANE; the chooser; no-scanner, busy and offline states | WP-PLT-9, 10 | P1 (10 needs P2 for the banner over the preview) |
| P4 | Scan to JPEG, PNG, TIFF and PDF with naming and destination; cancel; results | WP-PLT-11, 12 | P2, P3 |
| P5 | Items are found automatically; straighten | WP-PLT-13, 14 | P4 |
| P6 | Each selection adjusted on its own, Auto measured from its own pixels, shown live in the preview and matched by the scan | WP-PLT-15, 23, 16, 24 | P4 (WP-PLT-15 and 23 need only P0) |
| P7 | Feeder and duplex; multi-page PDF and TIFF; jam handling | WP-PLT-17, 18 | P4 |
| P8 | Searchable PDF, presets and preferences, polish, a screen-reader pass | WP-PLT-19, 20, 21 | P7 |
| Any time after P0 | Hero, app icon, desktop entry, AppStream data, AppImage | WP-PLT-22 | WP-PLT-3 for the packaging half |

## What can run together

| Wave | In parallel | Why it is safe |
|---|---|---|
| 1 | WP-PLT-1 alone | Everything else builds on its manifests |
| 2 | WP-PLT-2 · WP-PLT-3 · WP-PLT-4 · WP-PLT-22 (hero and icon half) | `crates/platen-core` and `platen-backend` · `apps/platen` shell · `apps/platen/src/widgets/` form widgets only · `assets/` |
| 3 | WP-PLT-5 · WP-PLT-9 · WP-PLT-11 · WP-PLT-13 (detection half) | `apps/platen/src/settings/` · `crates/platen-sane` · `crates/platen-output` and `platen-imaging/src/geometry.rs` · `platen-imaging/src/detect.rs` |
| 4 | WP-PLT-6 then WP-PLT-7 then WP-PLT-8 (in sequence: they share the canvas) · WP-PLT-15 then WP-PLT-23 beside them (in sequence: they share `adjust/mod.rs`) | `apps/platen/src/preview/` · `platen-imaging/src/adjust/` |
| 5 | WP-PLT-10 · WP-PLT-12 in sequence (both touch `app.rs` and the state model). WP-PLT-12 starts after WP-PLT-15 is merged, because the job calls its `render` | — |
| 6 | WP-PLT-16 · WP-PLT-24 · WP-PLT-14 · WP-PLT-17 in sequence in the app; WP-PLT-18 beside them | The four touch `apps/platen/src/app.rs`; WP-PLT-18 is `crates/platen-output` only. WP-PLT-16 goes first in Advanced (PLT-31): it is the owner's daily feature, and WP-PLT-14 then measures each item it finds |
| 7 | WP-PLT-19 (output crate first, then its small UI) · WP-PLT-20 · WP-PLT-21 last | — |

**The shared files.** `apps/platen/src/app.rs` (the model and `update`), `apps/platen/src/msg.rs` and `apps/platen/messages/en-CA/*.toml` are touched by every app package. Rule: an app package adds its own module and its own catalogue file, and touches `app.rs` and `msg.rs` only to register them. Two app packages still do not run at once unless the table above says so.

## Rules for every builder

Paste this above the package's own brief.

```text
You are the builder named in the persona above, for Platen (/home/scott/source/liminal-hq-labs/platen, local only: no remote, never push, never add a remote, never create a GitHub repository). Do not touch the main checkout except to create and remove your worktree: work in ~/source/worktrees/platen/<topic> on branch <type>/<topic> from main.
Read AGENTS.md, SPEC.md, docs/architecture.md, docs/ui.md, docs/decisions.md and the package section in docs/work-packages.md first. Build exactly that package. Lintel (/home/scott/source/liminal-hq-labs/lintel) is read-only for a Platen package: change it only in a package briefed for Lintel, in its own worktree under ~/source/worktrees/lintel/<topic>, under Lintel's AGENTS.md. If something is missing there and no Lintel package covers it, write an app-local widget and add a line to docs/lintel-gaps.md.
Rules: Canadian English; tabs; SPDX header on every source file; every visible string through the catalogue; no unsafe outside crates/platen-sane; no Python; no new dependency whose licence is outside deny.toml without an OWNER DECISION line. Never `git add -A` or `commit -a`; stage explicit paths; Conventional Commit written to a file and committed with `git commit -F`; trailer `Co-Authored-By: <your own model, for example Claude Sonnet 5.5> <noreply@anthropic.com>`. Do not merge; leave the branch for the orchestrator.
No real scanner is used unless the brief says so: tests run on the mock backend. Never start a scan on a real device in a test that runs by default. Tests that need a display use your own Xvfb with DISPLAY set in every command and WAYLAND_DISPLAY unset. Cap tests: (ulimit -v 4000000; timeout 300 cargo nextest run ...). Small files only in /tmp; build output stays in target/.
Check your work in Advanced first (PLT-31). Update SPEC.md, docs/decisions.md (next free PLT-n) and docs/progress.md in the same change when behaviour or a decision changes.
Evidence: screenshots in ~/Documents/Liminal HQ/Platen/<WP-ID>/ with a README saying what each shows and what it does not verify.
Report: branch name, what was built, tests run and their result, sizes or timings against the budget, not verified, and "OWNER DECISION: question | default taken | where to swap" lines.
```

## P0 — Skeleton

### WP-PLT-1 — Workspace, toolchain and CI

- **Finish line.** `make validate` passes on a workspace of five empty library crates, and CI has one job per check.
- **Files owned.** `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` (the same Rust as Lintel, 1.98.0), `deny.toml` (Lintel's allowlist plus the `libloading` ISC exception), `Makefile`, `.config/nextest.toml`, `crates/platen-{core,backend,sane,imaging,output}/Cargo.toml` and a `src/lib.rs` stub in each, `.github/workflows/ci.yml` (uncomment and adapt the Rust jobs), `AGENTS.md` and `CLAUDE.md` (local tooling, architecture rules, repository layout), `.gitignore`.
- **Must not touch.** `apps/`, `docs/ui.md`, `assets/`.
- **Details.** Edition 2024, `publish = false`, workspace lints: `unsafe_code = "forbid"` everywhere except `platen-sane` (`deny`, with an allow at the FFI module), `missing_docs = "warn"`. `exclude = ["apps/platen"]` (PLT-3). `make validate` runs fmt, clippy `-D warnings`, nextest, headers, `cargo deny check licenses bans sources`, markdownlint in Docker.
- **Budget.** CI wall time under 10 minutes. No dependency beyond `serde` and `thiserror` yet.
- **Tests.** One smoke test per crate. `make validate` output in the report.

### WP-PLT-2 — Core model, backend trait and the mock backend

- **Finish line.** A test opens the mock scanner, reads its capabilities, changes the source and sees the area change, runs a preview and a scan through `BackendThread` with progress events, and cancels a slow scan within two seconds.
- **Files owned.** `crates/platen-core/**`, `crates/platen-backend/**`.
- **Must not touch.** Any other crate, `apps/`.
- **Details.** `platen-core`: `Capabilities`, `SourceCaps`, `DeviceOption`, `OptionValue`, `Unit`, `Constraint`, `Area`, `Selection` (mm, angle, output rotation, included, and its own `Adjustments` of optional manual values and `AutoAdjust` state: PLT-60, PLT-61), `ScanSettings` (with the default adjustments), `ScanRequest`, `PageParams`, `Raster` (8 and 16 bit; grey, RGB, 1-bit), `ScanError`, validation and clamping, unit conversion, the paper-size table. `platen-backend`: the three traits, `BackendThread` with command and event enums and an event sink trait (so it does not depend on Lintel), event coalescing at about 15 a second, the cancel flag. `MockBackend`: at least three fixture devices — "Mock Flatbed" (A4 glass, list of resolutions, 8 and 16 bit), "Mock Office" (flatbed, feeder, duplex, modelled on the Brother worked example including its inactive options with nonsense ranges) and "Mock Film" (a transparency source, a resolution range, device options of every kind) — a deterministic synthetic glass (lid tone, two tilted photos, a card, optional document page with text-like lines) and scripted faults (busy, offline, access denied, jam after n pages, empty feeder, cover open, slow rows, I/O error mid-page).
- **Budget.** Mock preview of an A4 glass at 75 dpi in under 50 ms with delays off. `platen-core` has no dependency beyond `serde` and `thiserror`.
- **Tests.** Unit tests for validation, clamping, snapping and conversion; `tests/contract.rs`, generic over `Backend`, run against the mock; the distrust rules of [scanner-capabilities.md](scanner-capabilities.md) as tests; cancel latency.

### WP-PLT-3 — App shell with the static layout

- **Finish line.** `cargo run` in `apps/platen` opens the window of [ui.md](ui.md) "Idle" with placeholder values: title bar with the app menu, settings column with static sections, empty preview with the empty-state text, action footer, status bar; F6 walks the regions; the three width layouts switch; goldens exist.
- **Files owned.** `apps/platen/**` except `src/widgets/` (WP-PLT-4). Create: `Cargo.toml` (own workspace, Lintel by path, the winit patch, `[profile.dev.package."*"] opt-level = 2`), `build.rs` and `messages/en-CA/{app,scan,area,output,preview,job,state}.toml`, `src/{main,lib,app,msg,i18n,text,layout,theme}.rs`, `src/view/{column,preview,footer,status}.rs`, `tests/{screens,a11y,locales,small_windows}.rs`, `tests/golden/`.
- **Must not touch.** `crates/`, Lintel.
- **Details.** Follow Remix Builder's app (`remix-builder/apps/remix-app`) for the manifest, the catalogue build, the text adapter copy and the harness tests. App id `hq.liminal.Platen`. Theme follows the system. No backend yet: the view reads a hard-coded fixture struct that WP-PLT-5 replaces.
- **Budget.** Cold start to first frame under 300 ms; release binary under 16 MB (measure and record; the gate is set from the measurement plus 25%); idle makes no redraws.
- **Tests.** Goldens at 1x and 2x for 1120 × 720, and at 1x for 480 × 480, 720 × 560 and 1600 × 1000; `en-XA` and `ar-XB` at 1120 × 720; `afterglow` and `afterglow-light`; `assert_a11y`; a catalogue test (no unused key, pseudo-locales in step).
- **Evidence.** A screenshot of the real window on a private X display, and the goldens.

## P1 — Settings from capabilities

### WP-PLT-4 — Form widgets the toolkit lacks

- **Finish line.** `Section`, `NumberField` and `Slider` exist as app-local widgets with goldens and keyboard tests, behaving as the proposed Lintel widgets in [lintel-gaps.md](lintel-gaps.md) (WP-UIK-PLT-3, 4, 5) so the later swap is mechanical.
- **Files owned.** `apps/platen/src/widgets/{mod,section,number_field,slider}.rs`, `apps/platen/tests/widgets.rs`, `apps/platen/tests/golden/widgets/`.
- **Must not touch.** `app.rs`, the views, `crates/`.
- **Budget.** A slider drag redraws within 8 ms.
- **Tests.** Goldens (rest, focus, disabled, invalid; right-to-left); keys (arrows, Shift, Home, End, Page keys, Enter and Space on a section); accessibility roles (`Slider`, `SpinButton`, expanded state) and names.
- **Skip if** Lintel has shipped the widget by the time this starts: use Lintel's and note it in `docs/lintel-gaps.md`.

### WP-PLT-5 — The settings column, generated

- **Finish line.** With each of the three mock devices the column shows exactly the controls its capabilities allow, in the order and with the defaults of [ui.md](ui.md); changing Source reloads and clamps; Basic and Advanced filter; Kind applies defaults; the Scanner options section is generated; values persist per scanner in `scanners/<slug>.toml`.
- **Files owned.** `apps/platen/src/settings/**` (the form model, generation from `Capabilities`, kinds, persistence), `apps/platen/src/view/column.rs`, `apps/platen/src/backend.rs` (starting `BackendThread`, the `Proxy` sink), `messages/en-CA/{scan,area,device,scanner}.toml`.
- **Must not touch.** `src/preview/`, `crates/platen-sane`, `crates/platen-output`.
- **Details.** The scanner dropdown lists what `discover` returns from the mock. Output section controls are present but only Format, File name (with the live resulting name from a stub) and Save to are live; the real naming comes with WP-PLT-11.
- **Tests.** A golden of the column for each mock device in Basic and Advanced; a table-driven test that maps capabilities to the set of visible control ids; persistence round trip; re-validation when a saved value does not fit a new device; a corrupt file is set aside.
- **Evidence.** The three devices side by side.

## P2 — Preview and selections

### WP-PLT-6 — Preview flow and the canvas view

- **Finish line.** Preview runs on the mock, the picture fills in row by row with the scan-head line, progress and Cancel work in the footer, and the canvas zooms and pans as specified, with the readout row.
- **Files owned.** `apps/platen/src/preview/{mod,canvas,transform,readout,toolstrip}.rs`, `src/view/preview.rs`, `src/view/footer.rs`, `messages/en-CA/{preview,job}.toml`.
- **Details.** `PreviewCanvas` is an app-local widget on Lintel's `Widget` trait: paints the glass and picture through `PaintCx::image_with`, clipped; owns no state the app cannot see (the app holds zoom, pan and the picture). It also takes a list of tile layers (`id`, a rectangle in glass millimetres, an `Image` with alpha), drawn over the picture and under the marquees, empty until WP-PLT-16: this is how each selection is later shown through its own adjustments without rebuilding the glass picture. Rows arrive at most 15 times a second; the picture is rebuilt each time (see [architecture.md](architecture.md)).
- **Budget.** A pan or zoom step redraws within 16 ms at 1120 × 720 on the CPU renderer with a 1 megapixel picture; idle makes no redraws; preview adds under 20 MB RSS.
- **Tests.** Goldens of "Previewing" at 62% and "preview done"; zoom about a point keeps that point fixed (unit test on `transform.rs`); cancel mid-preview returns to idle; drive-interface test of Ctrl+wheel; a golden with two tile layers placed over the picture, one overlapping the other.
- **If Lintel ships its image viewer first** (WP-UIK-PLT-1), use it and delete the canvas's paint and input code.

### WP-PLT-7 — Selections (the marquee)

- **Finish line.** Selections can be drawn, activated, moved, resized by eight handles, duplicated, removed, ticked and rotated by quarter turns, with the mouse and the keyboard; the Area section and the readout stay in step both ways; limits and snapping hold.
- **Files owned.** `apps/platen/src/preview/{selections,handles,keys}.rs`, edits to `preview/canvas.rs` (so: after WP-PLT-6, never beside it), `src/settings/area.rs`.
- **Details.** All geometry is in device millimetres in `platen-core`; the canvas converts through the view transform. The free-angle rotate handle is drawn in Advanced only. Undo for remove and remove all (one level, through the toast). **For per-selection adjustments (PLT-60):** a selection can be deselected (a click on empty glass that is not a drag; Escape with nothing dragged), and "no active selection" is a state the app model holds; Duplicate copies the selection's `Adjustments` and Auto switch; the chip leaves room after the tick for a two-character badge and a tag, drawn from a field the app supplies (empty until WP-PLT-24); every geometry change raises one message that says which selection changed and whether the change is still in progress (a drag) or settled (release, a typed value, a key step), because WP-PLT-16 measures Auto again only on settled changes; overlapping selections are allowed and drawn with the active one on top.
- **Budget.** A handle drag redraws within 16 ms with 50 selections.
- **Tests.** Property tests on geometry (a selection never leaves the area; resize then inverse resize is the identity within a step); golden of "preview with two selections"; drive tests: drag a handle, arrow-key move, Tab between selections, Delete, deselect by click and by Escape; a drag raises in-progress messages and exactly one settled message; a duplicate carries the manual adjustments; accessibility tree of the canvas with names and descriptions.

### WP-PLT-8 — Items view and tiles

- **Finish line.** The Items view shows one tile per selection, cropped and rotated from the preview, with tick, rotate and remove; Enter returns to Glass zoomed to it. Selecting a tile makes that selection active. Each tile's picture comes from a per-selection image the app supplies, so WP-PLT-16 can replace it with the adjusted one, and the tile has a slot for the adjustment badge.
- **Files owned.** `apps/platen/src/preview/items.rs`, `src/widgets/tile.rs`.
- **Tests.** Goldens with zero, one and five items; keyboard walk; narrow layout.

## P3 — Real scanners

### WP-PLT-9 — The SANE backend

- **Finish line.** With libsane installed, `PLATEN_SANE_TEST=1` runs the contract suite against sane-backends' `test` device and passes; without libsane, opening the backend returns `NoBackend` and nothing crashes. A small example binary lists devices and prints the capability model for one.
- **Files owned.** `crates/platen-sane/**`.
- **Must not touch.** Anything else. The traits are fixed by WP-PLT-2; a needed change goes through the orchestrator.
- **Details.** Declarations written by hand from `sane.h` (no bindgen); `libsane.so.1` loaded with `libloading`; every call on the backend thread; `sane_init` once, `sane_exit` at shutdown; the option table → `Capabilities` mapping with the classification table for `mode` and `source` strings and every distrust rule; three-pass frames assembled; `lines == -1` handled; status codes mapped one to one; the authorization callback answers "no credentials" and maps to `AccessDenied`. `unsafe` is confined to one module with a safety comment on each block.
- **Budget.** Listing options of an open device under 200 ms on the `test` device; no leak across 100 open and close cycles (checked by a counter of open handles).
- **Tests.** Unit tests of the mapping from recorded descriptor tables (the Brother list in [scanner-capabilities.md](scanner-capabilities.md) as a fixture, plus two synthetic ones); the gated `test`-device suite; the gated hardware test (`PLATEN_HW_TEST=1`, `PLATEN_HW_DEVICE=...`): options, one preview-resolution scan, one cancel. **The builder does not run the hardware test** unless the owner says the glass is ready; it reports it as not run.

### WP-PLT-10 — Scanner chooser and device states

- **Finish line.** The app uses SANE when present and the mock when `PLATEN_BACKEND=mock`; the chooser dialog works; searching, no scanner, no scanning system, busy, offline, no permission and cover-open states look and behave as in [ui.md](ui.md) "States".
- **Files owned.** `apps/platen/src/scanner/{mod,chooser,states}.rs`, `src/view/banner.rs`, `messages/en-CA/{scanner,state,dialog}.toml`, small registrations in `app.rs`.
- **Tests.** A golden per state, driven by the mock's scripted faults; the chooser's keyboard path; duplicate grouping; the last-used scanner is opened before discovery ends.
- **Evidence.** The real Brother in the chooser and its generated column (listing and options only; no scan).

## P4 — Scan to file

### WP-PLT-11 — Output: naming, destination, encoders

- **Finish line.** A library call takes rasters and an output plan and writes correctly named JPEG, PNG, TIFF and single-page PDF files, never overwriting, atomically; the template expands and validates as specified.
- **Files owned.** `crates/platen-output/**`, `crates/platen-imaging/src/geometry.rs` (axis-aligned crop and quarter-turn rotation only).
- **Details.** `image` (PNG, JPEG), `tiff`, `pdf-writer` (the page's JPEG embedded as it is; lossless pages with Flate), `dirs`. Resolution written into every format's metadata. A clock and a file-system trait are injected for tests. 16-bit for TIFF and PNG; 1-bit pages as CCITT-free Flate in PDF and as PackBits or LZW in TIFF.
- **Budget.** Encoding a 600 dpi A4 colour page: JPEG under 1.5 s, PNG (balanced) under 4 s on this machine; peak memory under 3 times the raster.
- **Tests.** Template table tests (every token, collisions, invalid input, length limit); encode then decode with an independent decoder and compare (exact for lossless; PSNR above 35 dB for JPEG at 90); PDF structure (one page, media box in points equal to the scan's physical size, image filter); an interrupted write leaves no file under the final name.

### WP-PLT-12 — The scan job in the app

- **Finish line.** Scan produces files for every ticked selection through the pipeline worker with progress, cancel, the results strip, the success toast, "Open folder", destination checks and the large-scan confirmation; the Output section is fully live.
- **Files owned.** `apps/platen/src/job/{mod,plan,pipeline,results}.rs`, `src/settings/output.rs`, `src/view/results.rs`, `messages/en-CA/{output,job}.toml`.
- **Details.** The plan rule of PLT-10 (one pass over the union or one per selection). Files already finished survive a cancel. **Each output carries its own adjustments (PLT-62):** the plan takes every ticked selection's `ResolvedAdjustments` from the model as it stands when Scan is pressed, or `MeasureAtScan` when the selection has no current measurement (no preview, or the preview is out of date). The pipeline worker produces each output only by calling `platen_imaging::adjust::render` (and `measure` then `resolve` first for `MeasureAtScan`); the app holds no adjustment code of its own. Until WP-PLT-24 gives the values a UI, they are the defaults, and the path is the same.
- **Tests.** End-to-end on the mock into a temporary folder: one item, three items, cancel after the first; names as predicted by the Resulting name line; destination missing, read-only and full (through the injected file system); goldens of "Scanning with progress" and the saved toast. **Preview equals scan:** with the mock set to return the same pixels for the scan as for the preview (same resolution), each saved lossless file is byte-identical to `render` on the preview's pixels with the selection's resolved values; two selections with different values in one pass each get their own; a `MeasureAtScan` output equals measuring the same pixels by hand.
- **Evidence.** A real scan on the owner's go: one photo from the Brother's glass to a JPEG, with the file's metadata shown.

## P5 — Detection

### WP-PLT-13 — Item detection and straightening

- **Finish line.** `detect(&Raster, Sensitivity) -> Vec<DetectedItem>` finds the mock's items with intersection over union of at least 0.9 and angle within one degree, and `geometry.rs` gains free-angle rotation and deskew.
- **Files owned.** `crates/platen-imaging/src/detect.rs`, tests and fixtures; then (after WP-PLT-11) additions to `geometry.rs`.
- **Details.** On the preview raster: estimate the lid tone from the border, difference and Otsu threshold, close small gaps, connected components, drop components under a minimum area or touching nothing but noise, minimum-area rectangle of each hull, merge overlapping rectangles, sort in reading order. A page-like single item (document kind) takes the largest component. `imageproc` with default features off. Light items on a white lid are the hard case: use edge strength as a second cue and say honestly in the report how well it does.
- **Budget.** Under 100 ms on a 1 megapixel preview.
- **Tests.** The mock's glass at several layouts, tones and tilts (scored); a white-on-white fixture with the expected, lower, score written down; nothing found on an empty glass.

### WP-PLT-14 — Detection in the app

- **Finish line.** With Size "Automatic", detection runs after each preview and proposes selections; Detect items, sensitivity, the "n items found" toast with Undo, and Straighten work. Each proposed selection starts from the default adjustments and, where Auto is on, is measured from its own pixels as it appears, the active one first, so four photos found on the glass come up as four separately corrected pictures.
- **Files owned.** `apps/platen/src/preview/detect.rs`, registrations in `app.rs`.
- **Details.** A re-detect keeps hand-made selections with their adjustments. A newly detected rectangle that covers the same item as one it replaces (intersection over union of at least 0.8) inherits that one's manual adjustments and Auto switch; Auto is measured again from the new rectangle.
- **Tests.** Golden of two detected selections, a dark and a pale mock photo, each showing its own Auto values and badge; hand-made selections survive a re-detect; manual adjustments survive a re-detect of the same item; Undo; a straightened output matches the mock's known rectangle.

## P6 — Adjustments, per selection and live

The owner's requirement, which these four packages deliver and WP-PLT-7, 12 and 14 carry: when a selection is made, automatic adjustment is applied to the selection rather than the whole scan, so a preview can be made and then refined before the final scan, with a live preview as far as possible. The design is in [ui.md](ui.md) ("Adjustments", "Live adjustments") and [architecture.md](architecture.md) ("Per-selection adjustments and the live preview"); decisions PLT-60 to PLT-66. Check everything in Advanced first (PLT-31).

### WP-PLT-15 — Measuring, tone and the one pipeline

- **Finish line.** `measure`, `resolve`, `render`, `render_in_place` and `histogram` exist as pure functions; the tone steps (levels, brightness, contrast, gamma, saturation, restore faded colour, colour-mode conversion and threshold) have golden outputs; `render` runs the fixed order on 8-bit and 16-bit rasters and can be cancelled; the equality contract below passes.
- **Files owned.** `crates/platen-imaging/src/adjust/{mod,measure,levels,tone,colour,threshold,render,lut}.rs` and their tests and fixtures; `crates/platen-core/src/adjust.rs` only to add `Measured`, `ResolvedAdjustments` and `resolve` if WP-PLT-2 did not ship them (ask the orchestrator before changing anything WP-PLT-2 did ship).
- **Must not touch.** `apps/`, `detect.rs`, `geometry.rs` beyond calling it.
- **Details.** `measure` reads the inner 94% of the region (inside the turned rectangle for a turned selection), reduces input above preview resolution to about 75 dpi first, and returns black and white points at 0.1% from each end per channel, the midtone from the median, the Otsu threshold, the paper colour and a quality (`Good`, `TooSmall` under 32 × 32 pixels, `Flat` under 16 levels of range). All values are fractions of the range. The point steps compose into one lookup table per channel plus a saturation mix. Every function is deterministic: no clock, no randomness, no threads that change a result. The area corrections are WP-PLT-23's and run inside `render`.
- **Budget.** `measure` on a 1-megapixel selection under 10 ms; `render` tone-only on 295 × 443 pixels under 5 ms and on a 1-megapixel preview under 30 ms; cancel answered within 32 rows. Measured in a test built with the release profile and reported.
- **Tests.** A golden PNG per function at two strengths; identity at neutral values is exact, at 8 and 16 bits; the chain order is asserted; `measure` on synthetic rasters with known black and white points, on a region with a white border (the margin keeps the border out), on a turned region, on a too-small and a flat region; `measure` of a raster and of the same raster enlarged eight times agree within one level; `resolve` as a table test (default only; Auto over default; manual over Auto; a manual value survives a new measurement). **Equality contract:** `render` is the only function that produces an output, and a test proves that the path the scan job uses and the path the preview's Items view uses are the same call: same pixels, same resolution, same resolved values, identical bytes. `render_in_place` on an unturned region equals `render` without the crop, byte for byte.

### WP-PLT-23 — Area corrections

- **Finish line.** Sharpen, reduce print pattern, remove dust, fix backlighting, remove background and enhance text are pure functions with golden outputs, take their sizes in millimetres, and run inside `render` at their places in the order.
- **Files owned.** `crates/platen-imaging/src/adjust/{sharpen,descreen,dust,backlight,background,text}.rs`, their registration in `adjust/mod.rs` and `render.rs` (so: after WP-PLT-15, never beside it), tests and fixtures.
- **Details.** Every radius, window and speck size is a physical size converted with the resolution argument (PLT-64). Remove background takes the paper colour from `Measured`.
- **Budget.** The Photo defaults chain (Auto and Sharpen low) on a 1-megapixel preview under 30 ms and on a 600 dpi 10 × 15 cm item under 1 s; every correction at its strongest on a 1-megapixel preview under 250 ms.
- **Tests.** A golden PNG per function at two strengths, at 75 dpi and at 600 dpi; identity when off is exact. **Across resolutions:** the mock glass is rendered at 600 dpi and at 75 dpi, both go through `render` with the same resolved values, the 600 dpi result is reduced to 75 dpi and compared with the 75 dpi result: mean absolute difference at most 2 levels of 255 for tone-only chains (a gate), and the measured difference written down for each area correction (the basis for which controls say "Approximate in preview").

### WP-PLT-16 — The render worker and the per-selection preview

- **Finish line.** With a preview and several selections on the mock, each selection is drawn in the Glass view and in the Items view through its own resolved adjustments; changing a value in the model (from a test or a temporary debug key; the controls are WP-PLT-24's) re-renders only that selection, draft then full, without blocking input; moving or resizing a selection re-measures Auto once the change settles and keeps manual values; the budgets below hold.
- **Files owned.** `apps/platen/src/render/{mod,worker,slot,cache,measure}.rs`, `src/preview/adjusted.rs`, `apps/platen/tests/live_preview.rs`, registrations in `app.rs` and `msg.rs`.
- **Must not touch.** `crates/` (a missing function there is WP-PLT-15's or 23's), `src/settings/adjust.rs`.
- **Details.** One long-lived render worker with a latest-wins slot per selection, a generation counter per selection, cancellation of a superseded render, the active selection first, then visible ones, then the rest ([architecture.md](architecture.md), "The render worker"). Results come back through `Proxy<Msg>` and stale generations are dropped in `update`. The preview raster is shared behind an `Arc`, never copied per selection. Tiles are the canvas's tile layers (WP-PLT-6) and the Items tiles' images (WP-PLT-8). A selection over an eighth of a megapixel gets a half-scale draft first. During a drag the selection is drawn with the values it has; 150 ms after the last change, or on release, Auto is measured and the tile redrawn. Overlap: the active selection's tile is drawn last. The tile cache is capped at 32 MB, least recently shown first, never the active one. "Show adjustments" off and "Before" held are both "draw no tile for these selections". Source, Colour or a device option changing after the preview marks it out of date. No GPU is used or needed.
- **Budget (live preview latency).** From the message that changes a value to the frame in which that selection's adjusted pixels are on screen: **50 ms at the 95th percentile, 33 ms median**, for a typical preview-size selection (10 × 15 cm at 75 dpi, 295 × 443 pixels) with the Photo defaults; for a selection covering the whole 1-megapixel glass, 50 ms to the draft and 250 ms to the full result. A superseded render stops within 5 ms. A handle drag keeps its 16 ms redraw while a render is running. Per-selection adjustment adds at most 48 MB RSS over the plain preview with 50 selections.
- **How it is measured.** `tests/live_preview.rs`, on the mock backend ("Mock Flatbed", fixed seed, delays off, the mock's 10 × 15 cm photo as the selection), CPU renderer, headless harness, built with the release profile. The app stamps each value-changing message with `Instant::now()` and its generation; the harness records the time of the first painted frame whose tile for that selection has that generation or a newer one. 200 slider steps are driven through the drive interface at 60 a second; the test fails over the budget and prints median, 95th percentile and maximum, which go in the report. The same test counts renders started and finished to show that superseded ones were cancelled, not queued.
- **Tests.** The latency test above; latest wins (a burst of 50 changes ends with exactly the last value on screen and at most a handful of full renders); a stale result is never shown; moving a selection re-measures once after it settles and not during the drag; a manual value survives a move, a resize and a new preview; two overlapping selections each use all of their own pixels; goldens of the Glass view and the Items view with two selections that resolve to visibly different values; the memory budget with 50 selections; **preview equals scan** end to end with WP-PLT-12's job: after changing one selection's values, the saved file equals the Items tile's pixels when the mock returns the preview's pixels.
- **Evidence.** A screen recording or a frame sequence of a slider drag on one of two selections, and the latency numbers.

### WP-PLT-24 — The Adjustments section

- **Finish line.** The Adjustments section of [ui.md](ui.md) is live in Basic and Advanced: the scope row that names what is being edited, Auto with its measured values, the levels strip with its histogram, the sliders and corrections, the changed-control dots and resets, the badges on chips and tiles, Before, and the commands (reset to auto, keep these values, copy to all, copy and paste, reset to default), each with Undo.
- **Files owned.** `apps/platen/src/settings/adjust.rs`, `src/widgets/{levels_strip,scope_row,hold_button}.rs`, `src/preview/badge.rs`, `messages/en-CA/adjust.toml`, the Adjustments part of `src/view/column.rs`, registrations in `app.rs`; the move of "Scanner options" after "Output" and the collapsed-section summaries (PLT-66).
- **Must not touch.** `src/render/` beyond sending it requests; `crates/`.
- **Details.** The section edits the active selection, or the default when none is active; the scope row and the canvas selection are one piece of state. Controls write manual values; the reset glyph removes one. Advanced: one-row sliders when the label fits, corrections in two columns, the whole section visible at 1120 × 720 with the other sections folded. Basic: Auto's values as a hint, no levels strip. "Before" is a held button and a held `\` key; if Lintel cannot report a key release, `\` toggles instead and the report says so. There is no Levels dialog.
- **Budget.** A slider drag keeps the column's redraw within 8 ms; the latency budget of WP-PLT-16 holds when driven from the real controls; the levels strip redraws within 4 ms.
- **Tests.** Goldens of the section in Advanced and Basic, with a selection active (Auto values, one manual change) and in the Default scope, in en-CA, en-XA and ar-XB and both themes; the scope row follows the canvas selection and drives it; a change in the Default scope reaches every selection that has not set that control and no other; each command and its Undo; badges for the four cases; Before shows the unadjusted selection and releases; `assert_a11y`, with the scope row announced and the levels strip exposed as three sliders; keyboard: every control reachable, Ctrl+U, Ctrl+Shift+U, Ctrl+Alt+C and V, Ctrl+Shift+L, Ctrl+J.
- **Evidence.** The "Adjusting a selection (Advanced)" wireframe as a real screenshot, the Default scope, Basic, and the Items view with badges.

## P7 — Feeder and multi-page

### WP-PLT-17 — Feeder, duplex and the page strip

- **Finish line.** With the mock office device: scan until empty, duplex, skip blank pages, the page strip with rotate, remove and reorder, the jam dialog and "save what is scanned".
- **Files owned.** `apps/platen/src/job/feeder.rs`, `src/view/pages.rs`, `src/dialogs/jam.rs`.
- **Tests.** Jam after three pages (continue, save, discard); empty at start; cancel mid-feed; goldens.

### WP-PLT-18 — Multi-page PDF and TIFF

- **Finish line.** "All in one file" writes one PDF or TIFF with every page at its own size, streaming so memory stays at one page.
- **Files owned.** `crates/platen-output/src/{pdf,tiff}_multi.rs` and tests.
- **Budget.** A 50-page 300 dpi colour PDF with peak memory under 400 MB.
- **Tests.** Page count and sizes read back; mixed page sizes; cancel leaves no partial file.

## P8 — OCR, presets, polish

### WP-PLT-19 — Searchable PDF

- **Finish line.** When the `tesseract` command is present, "PDF, searchable" adds an invisible text layer placed from Tesseract's TSV; when it is absent the format is not offered and nothing else changes.
- **Files owned.** `crates/platen-output/src/ocr.rs`, `apps/platen/src/settings/ocr.rs`.
- **Tests.** A fixture page with known words: text extraction from the PDF returns them; placement within 2 mm; the absent-command path; a child process that hangs is killed on cancel.

### WP-PLT-20 — Presets and preferences

- **Finish line.** Named presets (save, apply, manage), the Preferences dialog, and per-scanner profiles complete.
- **Files owned.** `apps/platen/src/presets/**`, `src/dialogs/preferences.rs`.
- **Tests.** Applying a preset to a device that lacks a setting lists what was skipped; round trips; goldens.

### WP-PLT-25 — Theme menu and the Preferences dialog (pulled forward by the owner, 2026-12-18)

- **Finish line.** View ▸ Theme (Follow the system, Dark, Light, with the Afterglow themes as Lintel offers them) switches the window live and is remembered; Preferences… opens a dialog with the theme, the default destination folder, the units (mm, in, px) and the default format; every value persists in the app config and is read at start. The system colour scheme is followed live while "Follow the system" is chosen.
- **Files owned.** `apps/platen/src/dialogs/preferences.rs`, `src/view/menu.rs` (the Theme submenu and the Preferences entry), `src/theme.rs`, `src/settings/**` for the stored values, their messages and goldens. WP-PLT-20 later adds presets to the same dialog.
- **Needs.** Lintel's dialog window and the Section, Switch, number and file-picker widgets that are already merged.
- **Tests.** Choosing each theme changes the theme and persists; "Follow the system" reacts to a changed desktop scheme through the harness; the dialog's values round-trip; goldens in both schemes and en-XA and ar-XB.
- **Not in scope.** Translucent or blurred windows, desktop accent colour and high-contrast support (OWNER DECISION: not planned | not built | a Lintel feature first).

### WP-UIK-30 — The Afterglow ladder, Afterglow Charcoal and app-level overrides (owner, 2026-12-18)

- **Agreed ladder** (owner decisions 30 and 31 in [owner-decisions.md](owner-decisions.md)): **Afterglow** (`afterglow`, near black, the darkest, kept), **Afterglow Dark** (`afterglow-dark`, the Dark theme, indigo with a purple accent), **Afterglow Charcoal** (new, `afterglow-charcoal`, a neutral grey ground with the orange accent) and **Afterglow Light** (`afterglow-light`); `afterglow-classic` stays opt-in. No Midnight Black and no blue theme: true black is an override. **A dark desktop gets Afterglow Dark** (Lintel's `ThemeRequest::System` mapping and Platen's `theme.rs`), a light desktop gets Afterglow Light; the purple accent on a dark desktop is accepted.
- **Finish line.**
  - The Charcoal palette file under Lintel's `themes/` using the existing roles (no widget changes), with full role coverage and the same contrast checks the other themes pass (text, muted text, focus ring, status tints); `ThemeId`, `docs/theming.md`, the gallery theme picker and goldens (at least Form controls and Canvas in every theme).
  - **A swatch sheet first**: Afterglow, Afterglow Dark, Afterglow Light and two Charcoal candidates, `#1f1f1f` and `#2b2b2b`, drawn side by side on the gallery's Form controls page (`~/Documents/Liminal HQ/Rust UI toolkit/WP-UIK-30/`), so the owner chooses by eye. The shipped default is `#1f1f1f` until the owner picks; the other value is a one-line swap in the palette file.
  - Menu labels in Platen's View ▸ Theme and Preferences, lightest to darkest: Light, Charcoal, Dark, Afterglow, with short hints ("near black", "indigo"); Platen's Theme menu is data-driven so each theme is one entry.
  - **App-level overrides.** A theme is a base plus an optional override: Lintel gets a `ThemeOverride` (a partial map of roles to colours, validated against the same role names, applied over any theme, re-applied when the theme changes), settable by the app at start and at run time (`Command::set_theme_override`). Contrast checks run on the resolved result, and an override that breaks the minimum for text or the focus ring is reported (to the log and the caller) and not silently accepted. In Platen the override comes from an optional `theme-override.toml` in the app config folder (role names and hex values, with a short guide); Preferences shows the active theme and whether an override is applied, and can reset it. No colour picker or theme editor.
- **Files owned.** Lintel: `themes/*.json`, `crates/lintel-tokens/**`, the gallery theme picker, `docs/theming.md`, goldens, decisions. Platen (a second, small package after the Lintel PR merges locally): `apps/platen/src/theme.rs`, `src/view/menu.rs`, `src/dialogs/preferences.rs`, their messages and goldens (the dark-desktop goldens are regenerated).
- **Tests.** Every role resolves in every theme; contrast ratios meet the thresholds the existing themes meet; the system mapping gives Afterglow Dark on a dark desktop and Afterglow Light on a light one; an override applies, survives a theme change and is rejected when it breaks contrast; goldens; Platen's Theme menu shows every theme and switching repaints.
- **Not in scope.** Translucency, a theme editor, following the desktop accent colour.
- **Order.** Runs in Juniper's lane after the slider (WP-UIK-25) and before WP-PLT-9.

### WP-PLT-27 — Platen's side of the Afterglow ladder (follows WP-UIK-30)

- **Finish line.** `apps/platen/src/theme.rs` uses `ThemeId::for_system` (a dark desktop gets Afterglow Dark, a light one Afterglow Light); `main.rs` passes the new `ShellOptions` fields (`follow_system_theme`: true only for "Follow the system", false for a fixed choice; `theme_override`); View ▸ Theme and Preferences list `ThemeId::LADDER` lightest to darkest (Light, Charcoal, Dark, Afterglow) with short hints ("near black", "indigo"), plus Classic as opt-in; `theme-override.toml` in the config folder is read at start (dotted role names and hex values, errors reported in Preferences and the log, never silently dropped) and Preferences shows the active theme and whether an override is applied, with a Reset; goldens regenerated for the new default look (purple accent on a dark desktop).
- **Files owned.** `apps/platen/src/theme.rs`, `src/main.rs` (the options literal only), `src/view/menu.rs`, `src/dialogs/preferences.rs`, `messages/en-CA/prefs.toml`, `docs/theming.md` if present, goldens.
- **Needs.** Lintel's `feat/themes` merged locally (done). The Charcoal grey the owner picks, as a one-line swap in Lintel's palette file.
- **Tests.** The mapping, the menu list and its order, an override file that is valid, one with an unknown role and one that breaks contrast (reported), Reset; a driven scenario that switches through every theme and screenshots each.

### WP-PLT-26 — Drive hook, MCP registration and end-to-end scenarios (added at the owner's request, 2026-12-18)

- **Finish line.** Platen builds with a `drive` feature (Lintel's `lintel-drive` protocol, `LINTEL_DRIVE=1`), registers its actions (choose scanner, preview, scan, select, set a value, open Preferences) in the drive action registry, ships a checked-in `.mcp.json` naming Lintel's `lintel-mcp`, and has a documented set of end-to-end scenarios (`docs/e2e.md`) that an agent runs through the MCP server on the mock backend: start the app, preview, draw a selection, change a setting, scan to a temp folder, check the file; each with screenshots and tree checks. The scenarios are a script an agent can replay (`lintel_record`), and the gate runs the headless ones.
- **Files owned.** `apps/platen/src/drive.rs`, `apps/platen/Cargo.toml` (the feature), `.mcp.json`, `docs/e2e.md`, `scripts/e2e/**`.
- **Needs.** Lintel's `docs/drive.md` and `docs/drive-mcp.md`; `lintel-mcp` built from the local Lintel (`cargo build -p lintel-mcp`, never into a new target dir).
- **Tests.** A headless scenario that runs without a window; the scenario files parse and replay.

## The queue, round one (done)

Two builders at a time (ORCH-1). Packages that touch `apps/platen/src/app.rs` run one after another; crate-only and Lintel packages run beside them. Evidence for each phase is looked at, and from WP-PLT-26 onward each app package also leaves a replayable driven scenario.

| Order | App lane (Fennick) | Beside it (Juniper) |
|---|---|---|
| 1 | WP-PLT-25 theme menu and Preferences (running) | WP-UIK-25 slider (running) |
| 2 | WP-PLT-26 drive hook, MCP and end-to-end scenarios | WP-UIK-30 the Afterglow ladder, Charcoal and overrides the SANE backend wiring in `platen-sane` and the app's backend choice behind a flag |
| 3 | WP-PLT-10 scanner chooser and device states, `SetAuto` wiring | WP-UIK-26 two-axis scrolling, WP-UIK-29 held-input release |
| 4 | WP-PLT-12 the scan job: Preview and Scan really scan on the mock | WP-UIK-27 catalogue hook and text adapter |
| 5 | WP-PLT-14 detection wired in the app (Detect items) | WP-UIK-28 tile grid and strip |
| 6 | WP-PLT-16 render worker and per-selection live preview | the edge-to-edge photo splitter (PLT-114) in `platen-imaging` |
| 7 | WP-PLT-24 the Adjustments section (needs the slider) | WP-PLT-23 area corrections (crate side) |
| 8 | WP-PLT-8 Items view and tiles | WP-PLT-19 searchable PDF (output crate first) |
| 9 | WP-PLT-17 feeder, duplex and the page strip | WP-PLT-20 presets (store, then UI) |
| 10 | WP-PLT-21 polish and the accessibility pass | WP-PLT-22 packaging: desktop entry, AppStream, AppImage, Arch, `.deb` |

Every Lintel package goes into the stacked PR chain with `gh stack` (ORCH-9). Platen has no remote, so its packages merge locally with merge commits (ORCH-3) until the owner chooses a host.

### WP-PLT-21 — Polish and the accessibility pass

- **Finish line.** The shortcuts dialog, the About window, cursors where Lintel allows, every state's golden in every locale and theme, a text-scale pass at 150% and 200%, and a written Orca walk-through.
- **Files owned.** Small edits across `apps/platen/src/`; `docs/accessibility.md`.
- **Tests.** The full golden matrix; `assert_a11y` everywhere; focus-order checks through the drive interface.

## Any time — Brand and packaging

### WP-PLT-22 — Hero, app icon, desktop entry, AppStream data and AppImage

- **Finish line.** The README shows Platen's own hero; the app has an icon in the family style at every size; an AppImage built by script launches on a clean Arch container and shows its icon and name in a launcher.
- **Files owned.** `assets/hero.svg`, `assets/icon/**`, `assets/wordmark.svg`, `scripts/render-icons.sh`, `packaging/app/**` (`hq.liminal.Platen.desktop`, `hq.liminal.Platen.metainfo.xml`, `build-appimage.sh`, `README.md`), `packaging/arch/PKGBUILD.in`, `.github/workflows/appimage.yml`, `docs/packaging.md`.
- **Must not touch.** `crates/`, `apps/platen/src/` except the icon bytes the window loads.
- **Details.** The plan is in [house-style.md](house-style.md), "Hero, icon and packaging plan". Models to read (do not copy artwork): `remix-builder/packaging/app/` for the desktop entry, AppStream file and AppImage script; `planboard/assets/icon/` and `spindle/apps/spindle/src-tauri/icons/icon.svg` for the icon family; `planboard/packaging/arch/` for the PKGBUILD. The hero and icon half can be done before any code exists; the packaging half needs WP-PLT-3. The AppImage must not bundle libsane or any backend (PLT-5).
- **Budget.** Hero at most 61,440 bytes; AppImage under 30 MB.
- **Tests.** `bash scripts/check-banner.sh`; `desktop-file-validate`; `appstreamcli validate`; the release binary holds no drive-interface strings; the AppImage starts with the mock backend in a container with no SANE installed and shows the "Scanning support is not installed" state.
- **Evidence.** The hero frames from `check-banner.sh --shots`, the icon at 16, 32, 128 and 512 px on light and dark, the launcher entry.

## First brief, in full

Paste after "Rules for every builder".

```text
Package: WP-PLT-1 — Workspace, toolchain and CI. Worktree ~/source/worktrees/platen/workspace, branch build/workspace from main.
Goal: `make validate` passes on a Cargo workspace of five empty library crates (platen-core, platen-backend, platen-sane, platen-imaging, platen-output), and .github/workflows/ci.yml has one job per check. apps/platen does not exist yet and is excluded from the workspace (decision PLT-3).
Create: Cargo.toml (resolver 3, edition 2024, publish false, license "Apache-2.0 OR MIT", rust-version 1.98, [workspace.dependencies] with serde and thiserror only, [workspace.lints] with unsafe_code forbid and missing_docs warn, exclude ["apps/platen"]); rust-toolchain.toml pinned to 1.98.0 with rustfmt and clippy; deny.toml copied in spirit from ../lintel/deny.toml (allow Apache-2.0, MIT, BSD-3-Clause, OFL-1.1, Unicode-3.0, Zlib; exception ISC for libloading); Makefile with `validate` (fmt check, clippy -D warnings, nextest, scripts/check-headers.sh, cargo deny check licenses bans sources, markdownlint in Docker) and one target per check; .config/nextest.toml with a ci profile; crates/<name>/Cargo.toml and src/lib.rs (a doc comment and one smoke test) for each crate, with platen-sane overriding unsafe_code to deny; the Rust jobs in .github/workflows/ci.yml (format, clippy, tests, deny), each its own job, on the shared ci-rust image pinned by digest if you can read the digest locally, otherwise on ubuntu-24.04 with the toolchain action and an OWNER DECISION line.
Update: AGENTS.md and CLAUDE.md (Local tooling: toolchain, `make validate`; Architecture rules from docs/architecture.md "Rules that keep it honest"; Repository layout), .gitignore if needed, docs/progress.md.
Do not create apps/, do not touch docs/ui.md or assets/.
Budget: CI under 10 minutes; no dependency beyond serde and thiserror.
Tests: `make validate` (paste its tail), `cargo deny check licenses bans sources`, markdownlint and actionlint through Docker.
Report as the rules say.
```

Every other package's brief is its section above, pasted under the rules with a worktree name and branch (`feat/<topic>`).

## Round two: the design review ([design-review-2.md](design-review-2.md))

Vesper's review of the built app (2026-12-18) found no blockers. The packages below carry its 40 findings (P1 to P40) in four lanes that touch different files. Each builder works from the review's text for the findings named, which gives the exact change.

### WP-PLT-30 — The settings column: width, height and the Adjustments layout

- **Finish line.** P1 to P8 and P10: sections flush with the header, one-row sliders (also Quality), one-line folded headings with the summary at the end, inline header labels, Adjustments in the order the review gives (Auto above the strip, no triple values, no "Reset all"), a bordered Before with a pressed state, a "⋯" More, an eye toggle in place of "Show", the corrections as an equal two-column grid under a foldable "Corrections" sub-heading, and the Output section fixes. At 720 px high the tone controls fit without scrolling.
- **Files owned.** `apps/platen/src/view/{column,adjust,options}.rs`, `src/widgets/{scope_row,levels_strip,hold_button}.rs`, `messages/en-CA/adjust.toml`, the goldens they move.
- **Must not touch.** `src/preview/**`, `src/view/{preview,footer,mod}.rs`, `src/dialogs/**`, `crates/`.

### WP-PLT-31 — Chips, badges, toasts, state panels, footer and icons

- **Finish line.** P11 to P15, P17 to P24, P26, P28 to P31 (the Platen side): one chip component, a dark chip on the picture in every theme, a chip outside small selections, badges spelled out on tiles with a tooltip on the marquee, the toast inset, clean scenario screenshots, one centred state panel with no backticks, the honest footer and readout, a feeder pane that shows the highlighted page large, glyphs out of the catalogue, the trash icon for Remove and magnifiers for zoom, "Sensitivity: Normal", and an icon-only app menu button.
- **Files owned.** `apps/platen/src/preview/**`, `src/view/{preview,footer,mod,pages}.rs`, `src/dialogs/jam.rs`, `messages/en-CA/{state,preview,pages,presets}.toml`, the scenarios for P18.
- **Must not touch.** `src/view/{column,adjust,options}.rs`, `crates/`.

### WP-PLT-32 — Dialogs, right to left and long text

- **Finish line.** P32 to P34, P36 to P40: Preferences at 560 by 600 with a scrolling body and proper spacing, labelled Save preset field, quiet Manage rows, the `ar-XB` Adjustments golden really mirrored, data runs isolated left to right, the `en-XA` clips fixed, the overflow menu under 900 px. Starts after WP-PLT-30 and 31 merge, because its goldens depend on theirs.
- **Files owned.** `apps/platen/src/dialogs/{preferences,save_preset,manage_presets}.rs`, `tests/adjust.rs` locale set-up, small edits named in the review.

### WP-UIK-31 — Lintel fixes from the review

- **Finish line.** P9 (segmented controls share the track, with a `fill` option), P27 (disabled buttons drop their border and dim the text), P28 (a redrawn rotate icon, three-quarter circle with an open arrowhead), P35 (a one-line dropdown label with an ellipsis). Existing goldens that change are looked at and listed.
- **Files owned.** Lintel `crates/lintel-widgets/src/{segmented,button,dropdown}.rs` and the icon set, stacked on `feat/tiles` as the next layer.

### WP-UIK-32 — The title bar's names and quick actions, and the gaps the review found

- **Finish line.** Lintel follows two rules the owner set (2026-12-18), and closes the gaps WP-PLT-31 found.
  - **Names.** The title bar's centre and the window's own title (task bar, Alt+Tab) are for the document or instance name. The app's name lives on the app menu button. An app gives the window's title as the instance name, falling back to the app's name when there is none; the bar's centre shows the instance name only and stays empty without one. Split `App::title()` (the OS title, with the fallback) from an optional bar title, and keep the accessible window name. Update the gallery, `AboutDialog` and `SPEC.md`.
  - **Quick actions.** A strip of icon buttons to the right of the app menu button, in the title bar's start group. The model is the strip in the Liminal Installer (`~/source/liminal-hq-labs/liminal-installer/apps/studio/src/chrome/QuickActions.tsx`, `menuModel.ts`) and in Folio (`~/source/liminal-hq/folio/apps/folio/src/app/{quickActions.tsx,titlebarConfig.ts,AppTitleBar.tsx}` and `packages/chrome/src/TitleBar/QuickActions.tsx`). Read both. A `QuickAction` has an id, a label, an icon, an optional shortcut, `disabled`, `pressed` (for a toggle), an optional badge dot with its own label, and `on_select`. The strip is one Tab stop with arrow keys, Home and End, Escape handing focus back; a disabled action stays focusable so it can be found; the tooltip reads "Label (Ctrl+S)" and adds the badge's words; the title bar collapses the strip when there is no room; the list is one table the app can let people configure later, and each action runs the same command as the matching menu entry.
  - **Gaps from WP-PLT-31.** G-PLT-31a: the marquee chip's colours and placement (always dark on the picture in every theme, drawn outside a small selection, a tooltip); G-PLT-31b: a bottom inset for `toast_layer`; G-PLT-31c: centred paragraph text in `Label`; G-PLT-31e: always give the app its first appearance (Platen carries a workaround, PLT-360, to remove afterwards). From WP-PLT-21: G-PLT-S5 (tile captions at large text scale), S6 (cursors for buttons, dropdowns, text fields and section headings), S7 (a flat app menu binds the keys it shows), S8 (a direction isolate for data runs).
- **Files owned.** Lintel `crates/lintel-core`, `lintel-shell`, `lintel-widgets` (title bar, app menu, image viewer overlay, toast, label, tile grid), the gallery, goldens, docs. Stacks on `feat/review-fixes`.
- **Tests.** Goldens of the title bar with and without an instance name, with quick actions (enabled, disabled, pressed, badged, collapsed, right to left, large text), keyboard and tooltip tests, the OS title fallback through the shell, each gap's own test.

### WP-PLT-33 — One undo and redo history

- **Finish line.** Undo and Redo cover everything a person does to the items: drawing, moving, resizing, turning, removing and ticking a selection, and every adjustment change (a slider drag is one step, as are Auto, a reset and a correction). One history, not two. Ctrl+Z undoes, Ctrl+Shift+Z and Ctrl+Y redo, both in the shortcuts table and the menu, and a change of state is said aloud. A new preview clears the history. The existing selection undo and the adjustment undo stack of 64 (PLT-238) become parts of it. Disabled when there is nothing to do. This is what the title bar's Undo and Redo buttons will run (owner decision 45).
- **Files owned.** `apps/platen/src/preview/**` (selection edits), `src/render/edit.rs` (adjustments), a new `src/history.rs`, `src/shortcuts.rs` and `src/view/menu.rs` entries.
- **Tests.** Goldens of the menu with Undo and Redo enabled and disabled; a mixed sequence (draw, adjust, turn, remove) undone and redone back to the same pixels, checked by tile checksums; a scenario `28-undo-redo` through real keys and menu clicks.

### WP-ASYNC-PLAN — Plan the async-first design (document only)

- **Finish line.** `docs/async.md` says how Lintel and Platen become async first, so a fresh builder can do WP-UIK-33 and WP-PLT-34 from it alone. It decides the executor (own small one or a runtime, and why, with the size and dependency cost against the 24 MB and 12 MB budgets), the `Task` API (`Task::future`, `Task::stream`, `Task::blocking`, cancellation by drop or by handle, ordering and latest-wins helpers), how the render worker and the backend thread fit, how tests drive futures deterministically (no sleeps), and the migration order with a risk list. No code.
- **Files owned.** `docs/async.md`, the two package entries below.

### WP-UIK-33 — Async tasks in Lintel

- Lintel's own executor, the `Task` API (`future`, `stream`, `blocking`, `blocking_stream`, `after`, keyed and grouped cancellation), `App::started`, idle tracking, and harness `run_until_idle`. Stacks on WP-UIK-32. The finish line, files and tests are in `docs/async.md`.

### WP-UIK-34 — Timers and virtual time in Lintel

- Timers, virtual time in the harness, and the shell waking at a deadline. Stacks on WP-UIK-33. Details in `docs/async.md`.

### WP-PLT-34 — Platen start-up, backend stream and detection on async tasks

- After WP-UIK-33 and WP-PLT-33. May run alongside WP-UIK-34. Details in `docs/async.md`.

### WP-PLT-35 — The render worker as keyed jobs

- After WP-PLT-34 and WP-UIK-34. The preview latency must not regress by more than 1 ms. Details in `docs/async.md`.

### WP-PLT-36 — Scan job and feeder, rows off the UI thread, quit mid-scan

- After WP-PLT-35. Details in `docs/async.md`. **Done** (PLT-430 to PLT-439): the scan job and the feeder run as a Lintel task on a `platen-job` pool; rows go from the backend's thread to the pipeline through a bounded queue and only progress reaches `update`; quit mid-scan asks, cancels and waits at most 2 s; `with_job_sink` is gone and `open_path` is a task.

### WP-PLT-37 — Adopt the new Lintel title bar and quick actions

- **Finish line.** Platen follows Lintel's WP-UIK-32 (stack PR #18, now in Lintel's local `main`). The window title is `instance_title` (the open scanner, none otherwise) with `title()` as the app name; the bar's centre uses `TitleBar::instance_title`; the PLT-370 plumbing in `src/view/mod.rs` and `src/app.rs` moves to the new API. A quick-action strip beside the app menu (owner decision 45): **New scan** (runs Preview), **Save** (saves the pages a feeder scan is holding; disabled with none), **Undo** and **Redo** (`Msg::History`, `can_undo`, `can_redo`; PLT-380 to PLT-389), each from one table in a new `src/quick_actions.rs` that is built from the same menu items (`QuickAction::from_item`) so a button and its menu row are one command, with tooltips and shortcuts. Pass `TitleBar::available_width` from `App::width_changed`. Remove the workarounds Lintel now makes unnecessary: PLT-360 (the first-search start workaround; move the start into whatever Lintel now guarantees, with the first-search tests still passing) and PLT-340 (the flat app menu's own key binding). Adopt `ImageView::chip_style(Dark)`, `chip_placement(OutsideWhenSmall)` and `muted_unticked(true)` for the marquee chip, `toast_layer_inset` so toasts clear the footer, and `Label::align` / `UiText::data_ltr` where a data run or centred paragraph needs them (the G-PLT-S8 and 31c places named in `docs/lintel-gaps.md`; mark each gap resolved there).
- **Files owned.** `src/view/{mod,menu,preview,footer}.rs`, `src/app.rs` (title and start-up only), a new `src/quick_actions.rs`, `src/preview/chip*` if present, the catalogues for the new strings, goldens, `docs/lintel-gaps.md`.
- **Must not touch.** `src/view/{column,adjust,options}.rs`, `dialogs/**` (WP-PLT-32), `src/history.rs`, `src/render/**`, the Lintel tree.
- **Tests.** Title bar goldens with and without a scanner, the strip enabled and disabled at 1120 and at a narrow width (collapsed), keys and tooltips, a test that each button sends the same message as its menu row, the first-search tests unchanged, a scenario `29-quick-actions` through real clicks. Regenerate the goldens Lintel's changes moved (verify twice, no flag), and look at a sample.

### WP-PLT-39 — GitHub CI and the release process

- **Finish line.** Platen's CI and release match the Liminal HQ Labs siblings (Quill, Liminal Installer) now the repository and Lintel are public. `ci.yml` has one job per check for the library crates and for `apps/platen` (`fmt-app`, `clippy-app`, `test-app`) plus the headless `e2e` and a `release-plan` test job, the app jobs checking out Lintel beside the repository at the commit in `.github/lintel.rev` (PLT-451 to PLT-454). `publish-test-results.yml` posts the suites to pull requests. `packages.yml` builds the .deb and the AppImage from source; `release.yml` plans, checks CI, builds, assembles sums and publishes a GitHub Release from a `v*` tag or a dispatch, a dry run by default (PLT-450, PLT-455 to PLT-459). `docs/release.md` has the steps.
- **Files owned.** `.github/**`, `scripts/release-plan.py`, `scripts/test_release_plan.py`, `docs/release.md`, `docs/releases/`, the `E2E_MCP` line in the `Makefile`, the Lintel comments in the manifests, `docs/packaging.md`, AGENTS.md and CLAUDE.md.
- **Must not touch.** `crates/**`, `apps/platen/src/**`, the packaging scripts' behaviour, the Lintel tree.
- **Tests.** `scripts/test_release_plan.py` (the `Release plan` job); `actionlint` on every workflow. **Actions cannot run here**, so nothing was run on GitHub: the first CI run on the branch is the real test, and the first dry run of `release.yml` after it.
- **Done** on branch `ci/release`, not pushed. It needs Lintel's `main` pushed first (PLT-451).

### WP-PLT-40 — fix the first CI run's two failures

- **Finish line.** The `End-to-end` job passes its 31 scenarios (it failed all with "outside the allowed roots") and `Tests (app)` passes `budget_a_slider_drag_to_adjusted_pixels_through_real_pointer_events` (31 renders started against a floor of 50) on a shared runner, with the budgets unchanged locally.
- **Files owned.** The `Makefile` `e2e` recipe, the `End-to-end` env in `ci.yml`, `apps/platen/tests/{common/mod,adjust,live_preview}.rs`, `docs/e2e.md`, `docs/release.md`.
- **Must not touch.** The Lintel link mechanism, `apps/platen/src/**`, the scenarios.
- **Decisions.** PLT-460 to PLT-462.
- **Done** on branch `ci/first-run-fixes`, not pushed. Actions cannot run here.

## The queue, round two (current)

The order the remaining work runs in, at most two builders at once and never two on the same files. The orchestrator takes each package in turn without waiting for the owner; the owner reviews at the end.

| Step | Packages (run together) | Why this order |
|---|---|---|
| 1 | WP-PLT-35 render worker as keyed jobs; WP-PLT-32 dialogs, right-to-left, long text, tool strip overflow | Disjoint files: `src/render/**` and the test helpers, against `dialogs/**` and the preview tool strip |
| 2 | WP-PLT-36 scan job, feeder and quit mid-scan; WP-UIK-36 Lintel gaps found since (G-PLT-37a menu item shortcut accessor, G-PLT-37b toast anchor and the marquee chip's tooltip, G-PLT-34a harness model access, the harness showing the newest announcement, quick-action collapse measured instead of estimated, the `untracked` warning) | PLT-36 follows PLT-35 (shared test helpers); the Lintel package is a different repo |
| 3 | WP-PLT-38 (done) clean up clippy and fmt in `apps/platen` and add it to `make validate` | Touches many files, so it runs alone after the others settle |
| 4 | Final gate on `main`: full validate, the app tests, e2e, a Lintel check, the golden re-record if the Lintel gaps package moved any, evidence pictures, docs synchronised, the end report | One last look before the owner's review |

Later, on the owner: a real scan on a real scanner, installing `tesseract` for the searchable PDF (WP-PLT-19), and the owner decisions with defaults taken.

### WP-PLT-42 — scenario 27's window button order on the runner

- **Finish line.** `27-focus-order` passes on this desktop and on a bare runner, with the walk still visiting every control once in order and Shift+Tab reversing it.
- **Files owned.** `scripts/e2e/27-focus-order.json`, `docs/e2e.md`, `docs/lintel-gaps.md`.
- **Must not touch.** `apps/platen/src/**`, the Lintel tree.
- **Decisions.** PLT-480 to PLT-482.
- **Done** on branch `ci/e2e-27-buttons`, not pushed.

### WP-PLT-41 — fix the two xvfb scenarios on the runner

- **Finish line.** `End-to-end` passes 31 of 31 on a runner (run 50656310206 passed 29: `23-feeder-jam` and `27-focus-order` died with "session did not start: the app exited (exit status: 101) before it listened" and an empty standard error), and a start-up failure shows its cause.
- **Files owned.** `scripts/e2e/run.py`, the `End-to-end` job in `ci.yml`, `docs/e2e.md`.
- **Must not touch.** The scenarios, `apps/platen/src/**`, the Lintel tree.
- **Decisions.** PLT-470 to PLT-472.
- **Done** on branch `ci/e2e-two-scenarios`, not pushed. The cause is not proven (see progress).
