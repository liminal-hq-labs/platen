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
| P6 | Adjustments, shown in the preview | WP-PLT-15, 16 | P4 |
| P7 | Feeder and duplex; multi-page PDF and TIFF; jam handling | WP-PLT-17, 18 | P4 |
| P8 | Searchable PDF, presets and preferences, polish, a screen-reader pass | WP-PLT-19, 20, 21 | P7 |
| Any time after P0 | Hero, app icon, desktop entry, AppStream data, AppImage | WP-PLT-22 | WP-PLT-3 for the packaging half |

## What can run together

| Wave | In parallel | Why it is safe |
|---|---|---|
| 1 | WP-PLT-1 alone | Everything else builds on its manifests |
| 2 | WP-PLT-2 · WP-PLT-3 · WP-PLT-4 · WP-PLT-22 (hero and icon half) | `crates/platen-core` and `platen-backend` · `apps/platen` shell · `apps/platen/src/widgets/` form widgets only · `assets/` |
| 3 | WP-PLT-5 · WP-PLT-9 · WP-PLT-11 · WP-PLT-13 (detection half) | `apps/platen/src/settings/` · `crates/platen-sane` · `crates/platen-output` and `platen-imaging/src/geometry.rs` · `platen-imaging/src/detect.rs` |
| 4 | WP-PLT-6 then WP-PLT-7 then WP-PLT-8 (in sequence: they share the canvas) · WP-PLT-15 beside them | `apps/platen/src/preview/` · `platen-imaging/src/adjust/` |
| 5 | WP-PLT-10 · WP-PLT-12 in sequence (both touch `app.rs` and the state model) | — |
| 6 | WP-PLT-14 · WP-PLT-16 · WP-PLT-17 in sequence in the app; WP-PLT-18 beside them | The three touch `apps/platen/src/app.rs`; WP-PLT-18 is `crates/platen-output` only |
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
- **Details.** `platen-core`: `Capabilities`, `SourceCaps`, `DeviceOption`, `OptionValue`, `Unit`, `Constraint`, `Area`, `Selection` (mm, angle, output rotation, included), `ScanSettings`, `ScanRequest`, `PageParams`, `Raster` (8 and 16 bit; grey, RGB, 1-bit), `ScanError`, validation and clamping, unit conversion, the paper-size table. `platen-backend`: the three traits, `BackendThread` with command and event enums and an event sink trait (so it does not depend on Lintel), event coalescing at about 15 a second, the cancel flag. `MockBackend`: at least three fixture devices — "Mock Flatbed" (A4 glass, list of resolutions, 8 and 16 bit), "Mock Office" (flatbed, feeder, duplex, modelled on the Brother worked example including its inactive options with nonsense ranges) and "Mock Film" (a transparency source, a resolution range, device options of every kind) — a deterministic synthetic glass (lid tone, two tilted photos, a card, optional document page with text-like lines) and scripted faults (busy, offline, access denied, jam after n pages, empty feeder, cover open, slow rows, I/O error mid-page).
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
- **Details.** `PreviewCanvas` is an app-local widget on Lintel's `Widget` trait: paints the glass and picture through `PaintCx::image_with`, clipped; owns no state the app cannot see (the app holds zoom, pan and the picture). Rows arrive at most 15 times a second; the picture is rebuilt each time (see [architecture.md](architecture.md)).
- **Budget.** A pan or zoom step redraws within 16 ms at 1120 × 720 on the CPU renderer with a 1 megapixel picture; idle makes no redraws; preview adds under 20 MB RSS.
- **Tests.** Goldens of "Previewing" at 62% and "preview done"; zoom about a point keeps that point fixed (unit test on `transform.rs`); cancel mid-preview returns to idle; drive-interface test of Ctrl+wheel.
- **If Lintel ships its image viewer first** (WP-UIK-PLT-1), use it and delete the canvas's paint and input code.

### WP-PLT-7 — Selections (the marquee)

- **Finish line.** Selections can be drawn, activated, moved, resized by eight handles, duplicated, removed, ticked and rotated by quarter turns, with the mouse and the keyboard; the Area section and the readout stay in step both ways; limits and snapping hold.
- **Files owned.** `apps/platen/src/preview/{selections,handles,keys}.rs`, edits to `preview/canvas.rs` (so: after WP-PLT-6, never beside it), `src/settings/area.rs`.
- **Details.** All geometry is in device millimetres in `platen-core`; the canvas converts through the view transform. The free-angle rotate handle is drawn in Advanced only. Undo for remove and remove all (one level, through the toast).
- **Budget.** A handle drag redraws within 16 ms with 50 selections.
- **Tests.** Property tests on geometry (a selection never leaves the area; resize then inverse resize is the identity within a step); golden of "preview with two selections"; drive tests: drag a handle, arrow-key move, Tab between selections, Delete; accessibility tree of the canvas with names and descriptions.

### WP-PLT-8 — Items view and tiles

- **Finish line.** The Items view shows one tile per selection, cropped and rotated from the preview, with tick, rotate and remove; Enter returns to Glass zoomed to it.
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
- **Details.** The plan rule of PLT-10 (one pass over the union or one per selection). Files already finished survive a cancel.
- **Tests.** End-to-end on the mock into a temporary folder: one item, three items, cancel after the first; names as predicted by the Resulting name line; destination missing, read-only and full (through the injected file system); goldens of "Scanning with progress" and the saved toast.
- **Evidence.** A real scan on the owner's go: one photo from the Brother's glass to a JPEG, with the file's metadata shown.

## P5 — Detection

### WP-PLT-13 — Item detection and straightening

- **Finish line.** `detect(&Raster, Sensitivity) -> Vec<DetectedItem>` finds the mock's items with intersection over union of at least 0.9 and angle within one degree, and `geometry.rs` gains free-angle rotation and deskew.
- **Files owned.** `crates/platen-imaging/src/detect.rs`, tests and fixtures; then (after WP-PLT-11) additions to `geometry.rs`.
- **Details.** On the preview raster: estimate the lid tone from the border, difference and Otsu threshold, close small gaps, connected components, drop components under a minimum area or touching nothing but noise, minimum-area rectangle of each hull, merge overlapping rectangles, sort in reading order. A page-like single item (document kind) takes the largest component. `imageproc` with default features off. Light items on a white lid are the hard case: use edge strength as a second cue and say honestly in the report how well it does.
- **Budget.** Under 100 ms on a 1 megapixel preview.
- **Tests.** The mock's glass at several layouts, tones and tilts (scored); a white-on-white fixture with the expected, lower, score written down; nothing found on an empty glass.

### WP-PLT-14 — Detection in the app

- **Finish line.** With Size "Automatic", detection runs after each preview and proposes selections; Detect items, sensitivity, the "n items found" toast with Undo, and Straighten work.
- **Files owned.** `apps/platen/src/preview/detect.rs`, registrations in `app.rs`.
- **Tests.** Golden of two detected selections; hand-made selections survive a re-detect; Undo; a straightened output matches the mock's known rectangle.

## P6 — Adjustments

### WP-PLT-15 — Adjustment functions

- **Finish line.** Every adjustment in [scanner-capabilities.md](scanner-capabilities.md) is a pure function with golden outputs, and `apply_chain` runs them in the fixed order on 8-bit and 16-bit rasters.
- **Files owned.** `crates/platen-imaging/src/adjust/**`.
- **Budget.** The Photo defaults chain on a 600 dpi 10 × 15 cm item under 1 s; on a 1 megapixel preview under 30 ms.
- **Tests.** Golden PNGs per function at two strengths; identity at neutral settings is exact; chain order is asserted.

### WP-PLT-16 — Adjustments in the app

- **Finish line.** The Adjustments section is live, "Show in preview" runs the chain on the preview without blocking input, and the Levels dialog works.
- **Files owned.** `apps/platen/src/settings/adjust.rs`, `src/dialogs/levels.rs`, `src/preview/adjusted.rs`.
- **Details.** The chain runs on a worker, debounced 50 ms, cancelling stale runs.
- **Tests.** Goldens with adjustments on; slider drag stays within the frame budget; a saved file matches the chain applied to the mock raster.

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
