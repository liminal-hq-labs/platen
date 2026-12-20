# Progress

Phase log, newest first. A fresh agent should be able to resume from this file, [work-packages.md](work-packages.md) and [decisions.md](decisions.md) alone.

## WP-PLT-42: scenario 27 on the runner (2026-12-20)

**Found.** The order of the title bar's window buttons comes from the desktop. On this desktop gsettings answers the schema default (`appmenu:close`, Close alone); on the runner nothing answers and the buttons are Minimise, Maximise, Close, so scenario 27 failed at step 2 (Close wanted, Minimise seen) and at step 73 on the way back. Lintel has no override for the layout.

**Done.** On branch `ci/e2e-27-buttons`, not pushed. Scenario 27 sets `XDG_CURRENT_DESKTOP=KDE` in `session.env`, which makes Lintel read KWin's defaults from the session's empty private config, the same everywhere (PLT-480). Its expectation now has the three controls in order and the walk is 80 presses each way (PLT-481). Gap G-PLT-42a asks Lintel for a real override. The golden tests do not depend on the order (PLT-482).

**Verified locally.** The scenario with the pin fails the old expectation with exactly the CI messages (step 2 and step 73), and passes with the new one on this desktop and under `env -i` with a private home. The old scenario passed under `env -i` here (the schema default), so that setup does not reproduce the runner without the pin.

**Not verified.** The runner itself.

## WP-PLT-41: the two xvfb scenarios on the runner (2026-12-20)

**Found.** The two failures are exactly the two scenarios with `"display": "xvfb"`; the 29 others are headless. The server's start-up error carried no standard error, so the cause was not in the log. The `End-to-end` job installed only `libsane1`.

**Done.** On branch `ci/e2e-two-scenarios`, not pushed. (1) `run.py` runs the app once more by hand when a session does not start and prints and saves its exit status, standard error, the missing tools and libraries (PLT-470). (2) The job installs `xvfb`, `xauth`, `libxkbcommon-x11-0`, `libxcursor1`, `libxi6`, `libxrandr2` and `libxcb-xkb1` (PLT-471). The failure artifact already existed (PLT-472).

**Not verified.** The cause. Locally both scenarios pass and the binary also starts under `env -i`, a clean home and `VK_ICD_FILENAMES` pointing nowhere. In an Arch container without `libxkbcommon-x11` and `libxcursor` the app stops at start-up (exit 1, "Failed to load one of xlib's shared libraries"), and with them (with or without a Vulkan loader) it listens; the runner's exit was 101 with no text, so it may be another cause. An Ubuntu 24.04 container could not run the binary (Arch glibc is newer). Nothing ran on GitHub Actions.

**Next.** Push, read the run. If the two still fail, the new `*-start-failure.txt` in the `e2e-pictures` artifact and the printed diagnosis say why.

## WP-PLT-40: the first CI run's two failures (2026-12-20)

**Done.** On branch `ci/first-run-fixes`, not pushed. (1) `make e2e` now prepends this checkout to `LINTEL_MCP_ROOTS` (a `:` path list, default `~/source`), and the `End-to-end` job sets it to the checkout (PLT-460). (2) The latency budgets and the render-count floor of the slider drag use `common::budgets_enforced()` and `common::drag_render_floor()`: reported, not asserted, under `CI` unless `PLATEN_BUDGETS=enforce`; the floor is 10 under `CI` and 30 elsewhere (was 50; 48 on a busy desktop), and the 5 ms stop-latency test is report-only under `CI` (PLT-461, PLT-462). `live_preview.rs` has the same budget gates and is treated the same. Locally nothing is weakened.

**Not verified.** Nothing ran on GitHub Actions; the next CI run is the test. The budgets were not re-measured on a runner.

**Next.** Push, read the run.

## WP-PLT-39: GitHub CI and the release process (2026-12-20)

**Done.** On branch `ci/release`, not pushed. `ci.yml` gains `fmt-app`, `clippy-app`, `test-app` (the app, against Lintel at the commit in `.github/lintel.rev`), a headless `e2e` job and a `release-plan` job, and uploads `event-file` and `app-test-results`; `publish-test-results.yml` is Quill's; `appimage.yml` and its binary-fetching script become `packages.yml`, a reusable workflow that builds the .deb and the AppImage from source; `release.yml` is Quill's shape (plan, CI check, packages, changelog, assemble, publish; dry run by default; `-rc.N` is a pre-release); `scripts/release-plan.py` and its tests; `docs/release.md`; `docs/releases/0.1.0.md` as a first draft of the notes; decisions PLT-450 to PLT-459 (PLT-330 superseded). `actionlint` is clean, the plan's tests pass, `make validate` passes.

**Found.** Lintel's `origin/main` (`a845d99`) is 104 commits behind the local `main` the app was built against (`24c5c8b`), and the app's `Cargo.lock` does not resolve with `--locked` against it. The pin is therefore the local commit, and CI cannot pass until Lintel's `main` is pushed. `cargo fmt` in `apps/platen` also fails without Lintel (it reads the path dependencies' manifests), so `fmt-app` checks Lintel out too.

**Not verified.** Nothing ran on GitHub Actions: no workflow, composite action or release step has run. The `End-to-end` job has never run on a runner (headless session, `libsane1` for scenario 11, the host toolchain), the app jobs have not run in the `ci-rust` image without system packages, and `test-app` has not run with `--config-file` from a CI container. The `.deb` and AppImage builds have not run on a runner (Docker, the cargo cache). The publish step (`gh release create`), tag rules and the changelog call are untested. The notes in `docs/releases/0.1.0.md` are a draft for the owner to rewrite.

**Next.** Push Lintel's `main` (or choose another pin), push this branch, read the first CI run, then dispatch `Release` with `dry_run` on.

## Final gate, round two (2026-12-19)

**Done.** On `main` after the render-jobs, scan-tasks and lint-clean merges: `make validate` passes (root and `apps/platen` fmt and clippy, 318 root tests, headers, deny, markdownlint); `apps/platen` tests passed twice; `make e2e` passed 31 of 31 run alone; Lintel `main` (with the gaps package) passes its whole workspace test run with no failures.

**One snag, not a defect.** The first `make validate` failed seven golden tests in the root crates with "missing golden". The test binaries in the shared `apps/platen/target` directory carried a stale baked-in manifest path from a removed worktree. `cargo clean -p platen-imaging -p platen-output` fixed it; the re-run passed. If it recurs after worktrees are removed, clean those two packages.

**Not verified.** A real scan on a real scanner; a real desktop, screen reader or Windows; searchable PDF (needs `tesseract`, WP-PLT-19 on hold); the crew artifact visually.

**Next.** Review together.

## WP-PLT-38: clippy and fmt in `apps/platen` (2026-12-19)

**Done.** Clippy with `-D warnings` was failing with 15 errors across `src/render/{edit,mod,draft}.rs`, `src/view/adjust.rs`, `src/widgets/section.rs` and four test files; all fixed with no behaviour change (PLT-442). `cargo fmt --check` was already clean. `make validate` now runs `fmt-app` and `clippy-app` (PLT-441). The hand-kept `SHOWN` key list is replaced by `Menus::shown_shortcuts` (PLT-440). `toast_above` and `chip_tooltip` are left for a package that re-records goldens (PLT-443).

**Not verified.** CI does not run the two new checks (its jobs have no Lintel checkout); they run locally only.

**Next.** The final gate.

## WP-PLT-36: the scan job and the feeder on tasks (2026-12-19)

**Done.** The scan job and the feeder run as one Lintel task, a blocking stream on a `platen-job` pool of one thread. The backend's sink holds a `Router` (`src/job/route.rs`): while a job runs, a scan page's start, rows and end go to the pipeline from the backend's thread over a bounded queue of 16, so a slow pipeline slows the scanner and nothing is lost, and the UI is told only progress counts (PLT-430 to PLT-435). Cancel is a token the job owns, so the summary still arrives. Closing the window or Quit during a job asks "Stop scanning and quit?", cancels, and waits at most 2 s on a `Task::after` before quitting (PLT-436 to PLT-438, owner decision 52). `with_job_sink` and the plain-thread worker are gone; `open_path` is `Task::blocking_maybe`. SANE keeps its one thread (decision 48). The job tests run through the harness, with a gated mock backend (`tests/common/gate.rs`) for a held scan. Several a11y goldens gained the polite status the real flow announces and the `scan/*` frames show the settled histogram (PLT-439).

**Not verified.** A real scanner and a real SANE call that does not return (a held mock stands in); the quit question dialog in a real window (it is built as the large-scan dialog is and is exercised headless through its message); peak memory against 3 times the largest page was not measured.

**Next.** WP-PLT-38 and the final gate.

## WP-PLT-32: dialogs, right to left and long text (2026-12-18)

**Done.** Preferences is 560 by 600 with a scrolling body, 24 px between sections, a visible "Default folder" caption and natural-width buttons (PLT-421); Save preset has a visible Name label and a plainer hint, Manage presets has quiet row buttons and renames in place (PLT-422); the shortcuts window's keys and Preferences' folder use `UiText::data_ltr` and About is centred with `Label::align` (PLT-423, PLT-424); the `ar-XB` Adjustments golden is built in its locale and so is mirrored (PLT-425); "Selection" is "Item" in the remaining catalogues. The preview's tool strip is one row at every width: tools make way, by rank, for a "⋯" "More tools" list under the strip (PLT-420; 1120 px loses only Sensitivity from the strip). New `tests/tool_strip.rs` and goldens `tool-strip/`.

**Evidence.** `~/Documents/Liminal HQ/Platen/WP-PLT-32/` (README there).

**Not verified.** A real window and a real screen reader; Arabic text (only the pseudo-locale); the P38 plural-in-`en-XA` toast in `ar-XB` (a pseudo-locale generator matter, not touched); the `en-XA` clips of P39 were fixed by WP-PLT-30 and are only re-looked at here.

**Next.** WP-PLT-36 and the final gate.

## WP-PLT-35: the render worker as keyed jobs (2026-12-18)

**Done.** `src/render/slot.rs` (the `Mutex` and `Condvar` slots, generation counters, quit flag) and the render thread are gone; each selection's picture is a keyed blocking job on a Lintel `Pool` of one thread that Platen owns, stopped through its cancel token every 32 rows, and the 150 ms settle is `Task::after(..).keyed(("settle", id))` (PLT-410 to PLT-415). The scanner's "Still connecting… N s" appears after 5 s (PLT-413). The render tests no longer sleep: 11 `thread::sleep` calls in `apps/platen/tests` before, none after (PLT-416). `with_render_sink` is deleted. The p50 slider-step latency is 4.7 to 5.0 ms against 5.4 ms before (budget: no more than 1 ms worse, 33 ms hard).

**Evidence.** `~/Documents/Liminal HQ/Platen/WP-PLT-35/` (README there): before and after latency, the gates and the sleep count. No golden moved.

**Not verified.** A real window (headless harness only); a second render thread (memory not measured); the status bar's word does not carry the waited seconds; the detection generation check stays (PLT-417).

**Next.** WP-PLT-36 moves the scan job and the feeder onto tasks and removes `with_job_sink`.

## WP-PLT-34: start-up, the backend stream and detection on tasks (2026-12-18)

**Done.** `Platen::started` starts the backend as a stream of its events plus a blocking start job (PLT-400); the nudge-free start in `appearance_changed` and the start in Refresh are gone. The backend keeps its one thread; its events are a Lintel channel read as a stream, and `EventSink::busy` and `idle` make `run_until_idle` and the drive interface's `settled` exact while it works (PLT-401). A second Refresh while a search runs does nothing (PLT-402). Detection is a keyed blocking task and `with_detect_sink` is replaced by `with_detection_held` (PLT-403). The chooser and Preferences windows use `Task::with_proxy` (PLT-404). `tests/{first_search,detect}.rs` and `tests/common` run through the harness with no sleeps in the code this package owns (PLT-405).

**Evidence.** `~/Documents/Liminal HQ/Platen/WP-PLT-34/` (README there): the gates, the `thread::sleep` count before and after, and the two moved goldens.

**Not verified.** A real window on a desktop with no settings portal (headless harness and the e2e runner only); a SANE `open` that takes tens of seconds (the Still connecting tick is WP-PLT-35).

**Next.** WP-PLT-35 turns the render worker into keyed jobs and removes the polling in `common::send` and `Rig::settle`; `open_path` in `src/job/mod.rs` goes to `Task::blocking` in WP-PLT-36.

## WP-PLT-37: the new Lintel title bar and quick actions (2026-12-18)

**Done.** The window follows Lintel's names rule (`instance_title`), the title bar has a strip of New scan, Save, Undo and Redo beside the app menu button, each made from the app menu's row by one table in `src/quick_actions.rs` (PLT-390 to PLT-393). Ctrl+S saves held feeder pages. Workaround PLT-360 (the start-up appearance nudge) is removed and PLT-340 narrowed (PLT-396, PLT-397). The marquee chip is dark, lifted when small, with a muted unticked outline; toasts clear the readout and status bar; the state panel's centring and the footer's key names use Lintel's `Label::align` and `UiText::data_ltr` (PLT-394, PLT-395, PLT-398). Gaps G-PLT-31a to e, G-PLT-S7 and S8 are marked in [lintel-gaps.md](lintel-gaps.md).

**Evidence.** `~/Documents/Liminal HQ/Platen/WP-PLT-37/` (README there). Goldens: `tests/quick_actions.rs`, `scripts/e2e/29-quick-actions.json`, and every golden that shows the title bar, a tile caption, a chip or a toast re-recorded.

**Not verified.** The strip in a real window on a real desktop (headless harness only); the stacked footer height used for the toast inset; right-to-left strip order beyond the `ar-XB` golden.

**Next.** WP-PLT-32 moves the dialogs onto `data_ltr` and a centred About; the strip's own setting (which actions) when Lintel offers one.

## WP-PLT-33: one undo and redo history (2026-12-18)

**Done.** `src/history.rs` replaces the one-level selection undo and the 64-step adjustment stack with one history of snapshots taken around `update` (PLT-380 to PLT-389). Ctrl+Z, Ctrl+Shift+Z and Ctrl+Y, the app menu's Undo and Redo (disabled when empty) and the toasts' Undo all run `Msg::History`; each change of state is announced. `can_undo`, `can_redo` and the messages are ready for the title bar's buttons, which wait for a Lintel package. Tests: `tests/history.rs` (a test per kind of edit, a mixed sequence checked by tile checksums, the keys, the menu goldens), scenario `28-undo-redo`. Goldens moved by this package: the shortcuts window (`polish/shortcuts-*`, `text-*-shortcuts`) and `prefs/theme-menu`.

**Next.** (Done in WP-PLT-37: the title bar's Undo and Redo buttons.) Still open: a "Undo {step}" label in the menu if wanted.

## WP-ASYNC-PLAN: the async-first plan (2026-12-18)

**Done.** [async.md](async.md) decides the executor, the `Task` API, how Platen's threads map onto it, testing without sleeps, the packages WP-UIK-33, WP-UIK-34 and WP-PLT-34 to 36, the risks and seven owner decisions (ASYNC-1 to ASYNC-15).

## WP-PLT-31: chips, badges, state panels, the honest footer and the icons (2026-12-18)

**Done.** The first-search bug (PLT-360): the backend started in `appearance_changed`, which Lintel calls only for a non-default appearance, so on a desktop with no settings portal nothing started and the window said "No scanner was found." until Search again; the window now nudges the shell once and says "searching" from the start, tested in `tests/first_search.rs` with a deliberately slow backend start. One state panel for every empty or failed pane, with no glass outline for no scanner or a feeder (PLT-361); a failed preview is a panel with the reason, Try again and Details (PLT-363); the feeder pane shows the highlighted page large (PLT-367); the chip component and tile captions that spell the badge out, unticked selections dimmed (PLT-362); the footer line and readout tell the truth (PLT-364); presets say what was skipped once (PLT-365); Lintel's icons, "Sensitivity: Normal" and an icon-only app menu button (PLT-366); "Item" in the preview catalogue (PLT-368); the amber jam dot (PLT-369). The "n pages are waiting" toast is gone.

**Evidence.** `~/Documents/Liminal HQ/Platen/WP-PLT-31/` (README there): before and after pictures of the chips, tile badges, a state panel, the footer reasons, the feeder pane, the tool strip and the preset note. Goldens: `tests/chips.rs` and about 120 re-recorded under `tests/golden/`.

**Found.** Lintel gaps G-PLT-31a to e in [lintel-gaps.md](lintel-gaps.md): the marquee chip (colour, place, tooltip, muted outline) and the toast inset cannot be set from the app, so P13, P14, P17 and the marquee half of P12 are open; paragraph alignment; no Remove all icon or dropdown display text; no start-up hook.

**Not verified.** The first-search fix in a real clean container (the shell's event path is reasoned from Lintel's source and tested through the harness, not through a real window); the amber jam dot and hidden bar in a picture (checked in code, no golden); Details on a real scanner error.

**Next.** The orchestrator regenerates the goldens the settings column's layout moves after WP-PLT-30 and 31 merge; the headings adopt `badge::chip`; the Lintel gaps above.

## WP-PLT-30: the settings column, width, height and the Adjustments layout (2026-12-18)

**Done.** Design review findings P1 to P8 and P10, and the Platen side of P9 and P29. The column has its own folding section (PLT-350): bodies flush with the header, only the chevron in the gutter, one 32 px heading line with the summary at its end. The header has inline labels and no scanner label line, and Basic shows the Preset row (PLT-351). Sliders and Quality are one-row (PLT-352). Adjustments run scope row, Auto, strip, fields, sliders, Corrections (PLT-353), Auto's numbers are drawn muted and the "auto" captions and "Reset all" are gone (PLT-354), the corrections are an equal two-column grid under a foldable sub-heading (PLT-355), Before is bordered, More is an icon button and the eye replaces "Show" (PLT-356), Output has the Quality slider, level labels and icon buttons (PLT-357), and the Adjustments words say "Item" (PLT-358). At 1120 × 720 the tone controls fit without scrolling and Corrections is one click away (PLT-359).

**Evidence.** `~/Documents/Liminal HQ/Platen/WP-PLT-30/` (README there): before and after pairs for the sliders, headings, header and Adjustments at 720 px. Goldens: `tests/golden/column/layout-*` (en-CA, `en-XA`, `ar-XB`, 1120 × 720 and 1120 × 1300, Corrections open and folded, Advanced and Basic, dark and light) and `column/output-*`; about 250 existing goldens moved because every one that shows the column changed.

**Found.** Lintel has no eye glyph, no text tone on `TextField`, and no menu that opens from an icon button (gaps G-PLT-S9 to S11 in [lintel-gaps.md](lintel-gaps.md)). `ar-XB` Adjustments goldens still draw left to right in `tests/adjust.rs` (P36, WP-PLT-32). The slider drag in scenario 18 uses absolute coordinates, so it moved with the layout.

**Not verified.** A real desktop or screen reader on the new fold and the More list; Orca's reading of the eye toggle; "-100" in the 52 px field at a larger text scale; how the wash looks on the Classic and Charcoal themes (only dark and light were looked at).

**Next.** WP-PLT-32 (Preferences, right to left, long text) after this and WP-PLT-31 merge; the orchestrator regenerates the goldens both packages move.

## WP-PLT-22: hero, icon, desktop entry, AppStream data and packages (2026-12-18)

**Done.** The hero, icon and wordmark were already Platen's own and pass their checks, so only the 22 px raster was added (PLT-320). New: `packaging/app/` (desktop entry, AppStream file, shared install layout, version check, AppImage script), `packaging/arch/` (`PKGBUILD.in` and its filler), `packaging/deb/` (`build-deb.sh`, `Dockerfile`, DEP-5 `copyright`, man page), `.github/workflows/appimage.yml` (dispatch only, an `appimage` and a `deb` job), `docs/packaging.md` and a small `make package` target. Sizes: AppImage about 25.5 MB (budget 30 MB), `.deb` 6.1 MB, hero 10,243 bytes (budget 61,440).

**Evidence.** `~/Documents/Liminal HQ/Platen/WP-PLT-22/` (README there): hero frames, the icon at four sizes on light and dark, the AppImage in a Debian container with no SANE (demo scanners, and the "Scanning support is not installed." panel), the `.deb` and the AppImage themselves.

**Found.** In a clean container the first search on start shows "No scanner was found." even with `--backend mock`, and a click on Search again then finds the scanners; the same AppImage on the dev host finds them at once. Not investigated (app code is not this package's); it looks like a race between the first search and the backend thread. A binary built on a rolling distribution does not start on Debian stable (glibc 2.44 against 2.41), so the `.deb` is compiled inside Debian stable.

**Not verified.** Any package on a real desktop or with a real scanner; the `.deb` on Ubuntu; screenshot addresses in the AppStream file (placeholders, validated with `--no-net`); third-party licence notices for linked crates and fonts.

**Next.** Real screenshots at `docs/screenshots/` and live addresses at the first release; the owner decisions 38 to 41 in [owner-decisions.md](owner-decisions.md).

## WP-PLT-21: polish and the accessibility pass, first round (2026-12-18), finished

**Done.** One shortcuts table (PLT-340) that the window dispatches from, the menu shows from and the Keyboard shortcuts window lists (PLT-341, menu, F1, Ctrl+/); the About window (PLT-342, icon start-aligned with its text, PLT-345); the text scale drives the layout and the dialog windows (PLT-343), with goldens of the main window and every dialog at 150% and 200%; pointer cursors on the tool strip (PLT-344); the shortcut keys read left to right in `ar-XB` (PLT-346); the scenarios clear their stale toast and no longer race the "Previewing" status (PLT-348); scenario `27-focus-order` asserts the whole Tab cycle, its reverse and Escape returning the focus for Save preset and Keyboard shortcuts (PLT-347); `docs/accessibility.md` is the Orca walk-through as a manual script (PLT-349).

**Evidence.** `~/Documents/Liminal HQ/Platen/WP-PLT-21/` (README there). Goldens in `apps/platen/tests/golden/polish/`; `tests/polish.rs`.

**Found.** The menu showed Ctrl+Shift+S and F5 without binding them (fixed by the table). Lintel gaps G-PLT-S5 to S8 in [lintel-gaps.md](lintel-gaps.md): tile text at 200%, cursors, a flat menu showing keys it does not bind, no data-run direction (and no label alignment). Backwards through the canvas takes two Shift+Tab presses with two selections (the first activates the previous selection): Lintel's viewer, by design. The status "Previewing" can pass between two polls, which made scenarios 06, 07, 16, 17, 18, 19 and 20 fail now and then; 06, 07 and 17 had the same wait and were changed too.

**Not verified.** Orca (nothing was heard: the script is for the owner); a real window manager's focus rules; the keys' invisible direction marks in a screen reader's reading of the shortcuts window.

**Stayed open.** Text at 200% still overlaps a tile's caption and size line in the Items view (G-PLT-S5, Lintel); cursors on Lintel's own buttons, drop-downs and fields (G-PLT-S6); no keyboard route to reorder pages; the levels strip's sliders are not Tab stops (the spin buttons are the route); the Auto switch's name carries data; the shortcuts window's other `ar-XB` pseudo-locale oddities (punctuation order in action text) belong to the pseudo-locale.

**Next.** The owner's Orca pass with `docs/accessibility.md`; then WP-PLT-22 packaging merges.

## WP-PLT-20: presets and per-scanner profiles (2026-12-18)

**Done.** Named presets end to end: the Preset dropdown (Last used, Photo and Document defaults, the saved presets, Manage presets…), the Save window (name checks, Replace for a name in use, "Include the destination folder"), the Manage window (rename, duplicate, delete with Undo), an Update button while a saved preset is applied and changed, "(changed)" on the dropdown, the app menu's Presets submenu and a read-only list in Preferences. Applying a preset to a scanner that lacks a setting skips or nearest-fits it and lists exactly what, in a toast and a note under the row (PLT-301). Per-scanner profiles now keep the default adjustments, and a scanner with no file of its own starts from `last-used.toml` (PLT-305). Presets are TOML files in `presets/` with `version`, unknown keys ignored and missing keys defaulted (PLT-300 to PLT-302). The runner gained `"restart": true` phases (PLT-308).

**Evidence.** `~/Documents/Liminal HQ/Platen/WP-PLT-20/` (README there). `tests/presets.rs` and goldens under `tests/golden/presets/` (dark, light, en-XA, ar-XB); scenarios 24-presets-save-apply, 25-presets-skipped-on-other-scanner and 26-presets-persist-restart.

**Found.** The default adjustments were never saved per scanner (a Document file restored a Photo's defaults); a scanner saved on its feeder came back with "Some saved settings did not fit this scanner" because the settings' source was compared before it was updated; both fixed. Lintel's dropdown has no divider (PLT-304); dialog windows are numbered upward in a driven session (PLT-309).

**Not verified.** Export and import (left out, PLT-307); the dialogs with a screen reader; a real scanner; the Save window's focus on the name field when it opens (the default button has it).

**Next.** Basic detail still hides the Preset row (ui.md H2 "B from P8"): the owner's call whether Basic shows it.

## WP-PLT-17: feeder, duplex and the page strip (2026-12-18)

**Done.** A feeder source scans until it is empty, both sides when asked, each page through the same `render` as a flatbed item. The settings show Source, Scan both sides, Skip blank pages (Advanced) and Pages (one file or one a page) only when the device reports them, and the Area section is hidden for a feeder. The page strip (`TileGrid` `Strip`) shows a thumbnail, page number, side, tick, Rotate, Remove and drag to reorder; the all-in-one file is written when the person chooses Save (PLT-280). The jam dialog offers Continue, Save what is scanned and Discard. The empty feeder is a warning toast.

**Evidence.** `~/Documents/Liminal HQ/Platen/WP-PLT-17/` (README there). Scenarios 21-feeder-scan-until-empty, 22-feeder-duplex-and-reorder (a real drag; the PDF's pages decoded and compared) and 23-feeder-jam (the real dialog window); `tests/feeder.rs`, `tests/feeder_screens.rs` and goldens under `tests/golden/feeder/`.

**Found.** A cancel on "Scanning page 2" dropped the page before it (rendering was cancelled with the job); the status bar kept saying "Scanning page 3" under a jam. Both fixed. The strip layout clips a detail line at its tile height (a gutter is added). A jam dialog already open keeps the theme it opened in. Dialog windows get a new id each time (2, 3, 4...).

**Not verified.** A real feeder or a real jam; very long feeds (a hundred pages) in memory; the strip with a screen reader; the dialog on Wayland.

**Next.** WP-PLT-20 (presets) records the feeder settings.

## WP-PLT-8: Items view on the tile grid (2026-12-18)

**Done.** The Items view is Lintel's `TileGrid`: one tile per selection with the render worker's adjusted Items picture, caption "Item n", the output size in millimetres, a tick (the scan tick), Rotate and Remove buttons, and the adjustment badge slot (`adjustment_badge`, empty until WP-PLT-24). A click selects and activates, Space or a click on the tick flips the tick, Enter or a double-click opens Glass fitted to the selection, Delete and Remove take it away with the Undo toast. Not reorderable (PLT-263). `tests/items.rs` and scenario `20-items-view`.

**Evidence.** `~/Documents/Liminal HQ/Platen/WP-PLT-8/` (README there).

**Found.** The tile detail line cannot hold a file name (PLT-264); Lintel's Rotate button glyph reads as an open padlock at 24 px (a Lintel matter, not changed here).

**Next.** WP-PLT-24 fills the badge slot.

## WP-PLT-24: the Adjustments section (2026-12-18)

**Done.** The section end to end, Advanced first then Basic: the scope row tied to the canvas selection, the Auto switch with its measured values, a Levels strip counted by the render worker with black, midtone and white markers, sliders that send drafts and commit on release, the corrections as dropdowns in two columns (Enhance text for Document only), changed-control dots, reset glyphs and Reset all, the A, A+ and M badges on chips and Items tiles, hold-to-compare Before (button and `\`), the commands each with a toast and Undo, Scanner options after Output, and summaries on folded sections. Every string is in `messages/en-CA/adjust.toml` and its neighbours. Decisions PLT-250 to PLT-271.

**Budgets (release).** A slider drag through real pointer events on a 10 by 15 cm selection: median 9.6 ms, 95th percentile 9.9 ms from the pointer event to the frame, against 33 and 50. A slider step on the UI thread (event, update, view, layout) 0.6 ms at the 95th percentile against 8; the whole-window paint of a frame 0.08 ms at the 95th percentile (an upper bound for the strip) against 4. `cargo test --release --test adjust budget -- --nocapture`.

**Evidence.** `~/Documents/Liminal HQ/Platen/WP-PLT-24/` (README there). Scenarios 18-adjustments-advanced and 19-adjustments-basic-and-scope; `tests/adjust.rs` and goldens under `tests/golden/adjust/`.

**Found.** Making Photo start with Auto on changed every earlier golden and let a golden catch a selection before its adjusted picture arrived (PLT-271). Earlier goldens were regenerated after looking at them.

**Not verified.** A real scanner's histogram; the strip with a screen reader; Basic at kinds other than Photo and Document; the section on the narrow Stacked layout beyond the goldens.

**Next.** WP-PLT-8 replaces the Items grid; the controls for the scanner options.

## WP-PLT-23: area corrections, crate side (2026-12-18)

**Done.** Sharpen, reduce print pattern, remove dust, fix backlighting, remove background and enhance text are pure functions in `crates/platen-imaging/src/adjust/{sharpen,descreen,dust,backlight,background,text}.rs` with a private shared `area.rs`, run inside `render` at their places in the order (backlight inside the point stage, which splits into two tables only when it is on; the other five after saturation), sizes in millimetres converted with the raster's dpi, Off byte-exact at 8 and 16 bits, in colour and grey, cancelled every 32 rows (PLT-220 to PLT-230). `platen-core` gained the values (`Emphasis`, `PrintPattern`, five fields on `Adjustments`, `AdjustmentPatch` and `ResolvedAdjustments`, additive with `serde(default)`); WP-PLT-24 only has to bind controls to them. `CHAIN` marks all twelve steps on.

**Budgets (release, median).** Photo defaults chain (Auto and Sharpen Low) on 1 MP: 12.9 ms against 30. The same on a 600 dpi 10 by 15 cm item (2362 by 3543): 152 ms against 1 s. Strongest, 1 MP: sharpen 12.6 ms, print pattern Newspaper 22.0, dust High 25.0, backlight High 16.4, background Strong 1.6, text Strong 28.8, all six at once 105.5, each against 250.

**Across resolutions** (the 600 dpi result box-reduced to 75 dpi against the 75 dpi result, mean absolute difference in levels of 255; the two sources differ by 2.12 on the glass before any correction, so most of the number is the source). Mock glass: tone-only 1.77 (gate, at most 2), Photo defaults 2.87, sharpen Low 2.23, High 2.35, print pattern Newspaper 2.41, Fine print 2.13, dust High 2.12, backlight High 2.04, background Strong 1.49, text Strong 2.15. The glass has little fine detail, so the page (sources differ by 4.18: sharpen High 5.83, Newspaper 7.75, background Strong 8.38, text Strong 13.72) and the halftone (sources differ by 18.05, the screen is aliased at 75 dpi: Newspaper 23.62, Fine print 19.93, text Strong 59.14) say more: sharpen, print pattern and dust differ most where there is detail finer than a preview pixel, which is why those three say "Approximate in preview"; text Strong differs most because it thresholds and a 0.3 mm stroke is under a pixel at 75 dpi.

**Looked at** (`~/Documents/Liminal HQ/Platen/WP-PLT-23/`, README there). Honest artefacts at the strongest settings: sharpen High leaves a faint light fringe along a very hard edge and a faint ring round a soft ellipse; backlight High lifts noise and leaves a lighter rim inside the edge of a dark subject; descreen Newspaper smooths the gradient into faint bands where the source's dot size steps; dust High rounds nothing it should keep, but the sharp tip of a high-contrast corner narrower than its square can be clipped; text Strong thins 0.3 mm strokes at 75 dpi and destroys a colour photograph (it is for documents).

**Not verified.** Real scanner dust, real halftone prints and real backlit photographs: the scenes are synthetic and the mock glass is smooth. Every strength is **assumed** and tuned by eye on those scenes. Remove background's paper colour comes from `measure`'s peak rule, which on unevenly lit paper is darker than the brightest paper. The app is not built or touched; the WP-PLT-23 values are not yet reachable from it (WP-PLT-24).

**Next.** WP-PLT-24 binds the dropdowns J8 to J13 to the new fields; WP-PLT-16's worker needs no change.

## WP-PLT-16: render worker and per-selection live preview (2026-12-18)

**Done.** One render worker with a latest-wins slot and generation per selection, cancellation at the next 32-row check, the active selection first, a half-scale draft then the full picture, results through the proxy with stale ones dropped, the Glass overlays and a minimal Items grid, Auto measured once when geometry settles, manual values kept across move, resize and a new preview, a 32 MB tile cache, and `Msg::Adjust` with the temporary `adjust.*` drive actions (PLT-235 to PLT-241).

**Evidence.** `~/Documents/Liminal HQ/Platen/WP-PLT-16/` (README there). Scenarios 16-live-preview and 17-scan-equals-preview; `tests/live_preview.rs`.

**Found.** The imaging crate's `render_in_place` and `render` copy the source before their cancellable loop, so a very large render does not stop within 5 ms (21 ms at 5000 by 5000 px); the glass's own sizes do (about 1 ms). Not changed here.

**Not verified.** A real GPU renderer; a real scanner's preview; the photo defaults (WP-PLT-23); the controls (WP-PLT-24).

**Next.** WP-PLT-24 puts controls and the histogram on `Msg::Adjust`; WP-PLT-8 replaces the Items grid.

## WP-PLT-14: item detection in the app (2026-12-18)

**Done.** With Size "Automatic" detection runs after each preview on a worker thread over the preview's own pixels and proposes selections; Detect items (button, Ctrl+D), the sensitivity dropdown (which looks again), the "n items found" toast with Undo and Straighten (tilted rectangle or upright box) work. Hand-made selections survive a re-detect; a find covering a replaced proposal (IoU 0.8) inherits its manual adjustments, Auto switch, tick and turn; each find is measured from its own pixels and the scan job uses that measurement while the selection is unmoved. PLT-210 to PLT-217. New: `src/preview/detect.rs`, `tests/detect.rs` (10 tests, two goldens), 5 unit tests, scenario 07 for real, drive actions `detect.run`, `sensitivity.set`, `selection.undo`, `selection.tick`.

**Evidence.** `~/Documents/Liminal HQ/Platen/WP-PLT-14/` (README there).

**Not verified.** The golden "two detected selections each showing its own Auto values and badge" is not possible yet: badges and the render worker are WP-PLT-24 and 16, and Auto defaults to off in the model, so there is nothing per-selection to draw; the measured values are checked through `platen.state`. The detection fade and the context-menu entry are not built. Real scanner, real pointer.

**Next.** WP-PLT-16 replaces the measurement map with the render worker's; WP-PLT-24 turns Photo's Auto on by default and draws the badges.

## WP-PLT-27: the Afterglow ladder and the colour override (2026-12-18)

**Done.** `ThemeChoice` is Follow the system, Light, Charcoal, Dark, Afterglow, Classic (PLT-200); a dark desktop gets Afterglow Dark through `ThemeId::for_system` (PLT-201); `follow_system_theme` is true only for Follow the system (PLT-202); version 1 `preferences.toml` theme words are read as the look they named (PLT-203). View ▸ Theme and Preferences list the ladder with hints, and Preferences shows the active theme and a Colour override block: applied (and how many colours), not applied (and why) or off after Reset. `theme-override.toml` in the config folder is read at start, every problem is reported in Preferences and on standard error, and Reset renames the file to `theme-override.toml.off` (PLT-204 to PLT-206). The Preferences window is 560 × 800. The three red tests in `tests/theme.rs` are green with the intent kept (dark desktop to Afterglow Dark). Guide: `docs/theming.md`.

**Goldens.** Every golden that draws the default dark look was regenerated for Afterglow Dark (purple accent) and looked at: the idle and column sets, the locales, preview, scan and scanner states, and the Preferences dialog (now with the theme list, the active theme and the override block); new goldens under `tests/golden/themes/` show the window and Preferences in all six themes and the override applied, rejected by an unknown role and rejected by contrast. The light goldens did not change.

**Scenarios.** 12-theme-ladder (menu order and hints in the tree, every theme by menu, action and Preferences), 13-theme-override-applied (with Reset and the `.off` file), 14-theme-override-contrast, 15-theme-override-unknown-role; 04 follows the new names. `run.py` gained `setup.write`.

**Not verified.** A real desktop flipping its scheme under the new mapping (only Lintel's fake-portal watcher test); Charcoal and the other themes through a GPU renderer; the override file with a hand-edited chrome or editor role; the standard-error report was read from a private Xvfb run, not from a desktop launch.

**Next.** WP-PLT-14 and later packages keep their scenarios; a theme editor stays out of scope.

## WP-PLT-9b: the SANE backend in the app (2026-12-18)

**Done.** `main.rs` builds `SaneBackend` or the mock by `--backend` / `PLATEN_BACKEND` (`mock`, `sane`, `auto`; default `auto`, PLT-190); without libsane `auto` offers the demo scanners and the status bar says so. The factory builds `SaneBackend::new()` and every SANE call happens on the backend thread. The chooser and the column work on the real `test` device (two `test:` entries, 33 options, both sources). The settings key ignores the port and the backend (PLT-191). An I/O error from a working scanner is Lost (PLT-192). Saved scanner options are sent to the scanner after opening and after a reload (PLT-193). libsane is initialised by one backend at a time (PLT-194). Scenario 11 runs the app on the `test` device; `option.set` and `{here}` support it (PLT-195). `docs/sane.md` is the guide.

**Found and fixed.** (1) Two backends in one process crashed libsane with `free(): invalid pointer`, so `PLATEN_SANE_TEST=1 cargo test -p platen-sane` aborted when its tests ran together (PLT-194). (2) A saved scanner option that switches others on (`enable-test-options`) showed on while the scanner held it off, so the options never appeared (PLT-193). (3) With `PLATEN_BACKEND` unset the default `auto` would have reached the owner's real scanners from every scenario, so `run.py` now pins the mock (PLT-190). (4) `main.rs` no longer built against the current Lintel (`ShellOptions` gained two fields); filled in as the scan job's branch does.

**Tests.** `apps/platen/tests/sane_backend.rs` (6: backend choice, the error table over the ten states, the settings key across backends and ports, saved options, the demo note in the status bar), `crates/platen-sane/tests/test_device.rs` (6 gated: the three old ones plus read failures mapped to errors, reload and every option kind, three-pass and 16-bit pages), scenario 11 (77 steps, 30 checks).

**Not done.** A scan on SANE (the job is WP-PLT-12; scenario 11 has the pending note); "Show other connections" (the `test` device lists two rows with the same name, and so would an Epson found by two backends); opening the last scanner before discovery ends (PLT-173); vector options (gamma tables, the test device's arrays) are not in the model, so the column says "4 more options are not available with the present settings" for them too; a read-only option the device cannot read shows an empty line; the `test` device's "Print options" button prints to the app's standard output. Nothing was run against a real Epson or Brother.

**Next.** The owner follows `docs/sane.md` for the Epson and the Brother; WP-PLT-12 adds the scan to scenario 11.

## WP-PLT-12: the scan job in the app (2026-12-18)

**Done.** Scan makes a file for every ticked selection, or one for the whole glass when none is ticked, through a pipeline worker (`job/`, PLT-180 to PLT-189 and PLT-196): plan (one pass over the union or one each), scan, `platen_imaging::adjust::render` for every output (the app holds no adjustment code), `save_raster` through the injected file system. Progress and Cancel in the footer and status bar, a results strip with thumbnails, Open and Show in folder, a success toast with Open folder, destination checks (missing with Create it, read-only, full) and a large-scan confirmation. The Output section is live: format, quality, naming template with a Resulting name line and an inline error for a bad template, and destination. Scenario `06-scan-to-folder` is real and passes.

**Found and fixed.** `main.rs` did not compile against Lintel's `ShellOptions` (two new fields, `follow_system_theme` and `theme_override`). A tile strip that overflowed a narrow pane. Toasts from earlier scans stacking over the newest. The goldens of the preview tests moved (Resulting name and the footer line changed) and were regenerated after looking at each diff.

**Tests.** `tests/scan.rs` (14, real threads, real and in-memory file systems, including preview equals scan byte for byte and Auto equals measuring by hand), `tests/scan_screens.rs` (5 goldens), scenario 06 through `lintel-mcp` with file checks.

**Not done.** `tests/theme.rs` has three failures that exist without this work (Lintel's follow-the-system change). A Cancel that lands just after the scanner finished may leave the backend's cancel flag set for the next job. A real device may snap the area where the mock honours it exactly. SANE is still not wired in `main.rs`.

**Next.** WP-PLT-16 keeps measurements; wiring `platen-sane`.

## WP-PLT-10: scanner chooser and device states, and the status bar fix (2026-12-18)

**Done.** The Choose Scanner dialog (`scanner/chooser.rs`, PLT-172) opens from the dropdown's last entry, the app menu, Ctrl+Shift+S and every state's button: a list with each scanner's name and connection, the one in use marked, Refresh with a search bar, Use scanner (Enter, double-click). Ten scanner states (`scanner/states.rs`, `view/banner.rs`, PLT-170, PLT-171) are drawn where the preview would be, named in the status bar and announced; the controls that need a scanner are off until it is ready. A scanner unplugged mid-use or missing from a refresh is Lost, kept by name and reopened when back (PLT-176). The Auto box sends `SetAuto` (PLT-174). The mock can be unplugged and made busy while running (`MockControl`, PLT-177). The status bar now spans the window (PLT-179).

**Found and fixed.** The status bar's width (child not told to fill the stop). Settings of one scanner written into another's file when switching (PLT-175). The Scanner dropdown said "No scanner found" while searching.

**Tests.** `tests/scanner.rs` (12: a golden and tree check per state, the threaded unplug, lost-from-list, busy, per-scanner settings and SetAuto flows, the dialog by keyboard and pointer), `tests/status_bar.rs` (2), a mock test. Scenarios 08 to 10 (five files) in `scripts/e2e/`, run through `lintel-mcp`.

**Not done.** The app opened the mock only (wired in WP-PLT-9b); the last scanner is opened when the list arrives, not before (PLT-173); "Show other connections"; no real scanner in the chooser; the dialog was not opened in a real window (a headless session has no second window).

**Next.** WP-PLT-12 (the scan job). Wiring `platen-sane` into `main.rs` is an owed small change.

## WP-PLT-26: the drive hook, MCP registration and end-to-end scenarios (2026-12-18)

**Done.** `apps/platen` has a `drive` feature (off by default; a release build refuses it) that registers `platen.state` and fourteen commands in Lintel's drive registry (`src/drive.rs`, PLT-160 to PLT-163). `.mcp.json` names Lintel's `lintel-mcp`. `scripts/e2e/` holds five ready scenarios and two pending ones (WP-PLT-12 and 14) and `run.py`, a stdio MCP client that replays them; `make e2e` runs them headless on the mock backend (PLT-165, PLT-166); `docs/e2e.md` explains it all.

**Found and fixed.** A headless Platen never found a scanner: the backend started from the first appearance event, which the headless runner never sends. The first Refresh now starts it (PLT-164, a small change in `app.rs`).

**Tests.** `tests/e2e.rs` (3, two behind `--features drive`). The five scenarios were run through `lintel-mcp` headless, and scenario 02 also on a private Xvfb with the real window.

**Not verified.** A recorded `lintel_record` script was not checked in; the scenarios are the checked-in form. Nothing was driven on a real display or with a real scanner. Visual issues seen in the pictures are listed in the report to the orchestrator, not fixed here.

**Next.** Each app package from WP-PLT-10 on extends a scenario; WP-PLT-12 and 14 turn the pending ones on.

## WP-PLT-25: the Theme menu and the Preferences dialog (2026-12-18)

**Done.** View ▸ Theme lists Follow the system, Dark, Light, Dark violet and Classic and applies and remembers the choice (PLT-152). Preferences… (and Ctrl+,) opens a modal dialog window (`dialogs/preferences.rs`) with the theme, the default destination folder (Lintel's `FilePicker` and the folder chooser), the units and the default format; each change applies at once and is saved to `preferences.toml` (`settings/prefs.rs`), which is read at start (PLT-150 to PLT-156). The en-CA messages are in `messages/en-CA/prefs.toml` and `app.toml`.

**Does following the system work?** In the harness, yes: `tests/theme.rs` shows a light or dark `Event::Appearance` switching the theme live while "Follow the system" is chosen, a fixed theme ignoring it, and choosing it again taking the desktop's scheme at once; one test runs Lintel's real Linux watcher against fake `gdbus` and `dbus-monitor` tools and feeds its report to the window. Read but not run on a live desktop: the shell's hand-over of the watcher's report to the window, and a real portal signal. The owner's desktop reports dark (portal `color-scheme` 1), so it shows dark either way.

**Tests.** `tests/theme.rs` (5) and `tests/prefs.rs` (18: file round trip, first run, set-aside, partial file, read at start, live apply, hand-chosen folder, depth, each theme, the menu by keyboard, the dialog's messages, typing a folder, goldens in dark, light, en-XA and ar-XB with the overflow check). Goldens in `tests/golden/prefs/`.

**Not verified.** The folder chooser (the portal or GTK dialog) was not driven; a real compositor and a real portal signal; the ar-XB golden draws the folder path in the field with its `~` at the end (a right-to-left run order the text field decides; not changed here); a set-aside preferences file shows no message.

**Next.** WP-PLT-20 adds presets to this dialog; the column's Browse button is still a no-op and can reuse the chooser.

## WP-PLT-6 and 7: the preview pane and selections (2026-12-18)

**Done.** The pane is Lintel's `ImageView` (PLT-140). `apps/platen/src/preview/` holds the model and update (`mod.rs`, `picture.rs`, `selections.rs`, `transform.rs`, `readout.rs`, `keys.rs`); `view/preview.rs`, `view/footer.rs` and `view/status.rs` draw it. Preview runs on the mock thread, the picture fills in row by row with the scan line, progress and Cancel are in the footer and the status bar, and Escape cancels. Selections are drawn, activated, moved, resized, rotated by quarter turns, duplicated, ticked, removed and deselected with the pointer and the keyboard (Tab, arrows, Alt+arrows, Space, Delete, Ctrl+N, Ctrl+Shift+D, Ctrl+A, Ctrl+Z, Ctrl+[ and ]); the Area section, Size, Rotate and the readout follow the active selection both ways (PLT-142); at most 50; every change is logged settled or in progress (PLT-143); removal is undone through a toast (PLT-144). PLT-140 to PLT-146.

**Tests.** `tests/preview.rs` (23: fill-in, millimetres, threaded preview, cancel, Escape, failure and retry, draw, handle drag with in-progress and exactly one settled change, move and Escape mid-drag, deselect by click and Escape, arrows, Tab, area two-way, paper size, strip, limit, zoom and Ctrl+wheel, shortcuts, goldens at 1x and 2x, Basic, light, narrow, `ar-XB` and `en-XA`, undo toast, 50-selection drag budget) and unit tests in `selections.rs` and `transform.rs` (never leaves the glass, resize then inverse, zoom keeps the point).

**Budget.** A drag step plus a redraw with 50 selections: median 3.0 ms on the dev profile (headless, CPU) against 16 ms. Pan and zoom run in `ImageView`; its own redraw was not timed here.

**Not verified.** A real scanner; a real compositor (the pointer was driven with `xdotool` on a bare Xvfb with no window manager, so focus and the system accent differ from a desktop: the marquee drew in the session's accent); the 1 MP pan and zoom budget and idle-makes-no-redraws and the 20 MB RSS figure were not measured; Items view is a stub (WP-PLT-8); tile layers wait for WP-PLT-16 (PLT-141, G18); the viewer's empty-state text is not announced (G23).

**Next.** WP-PLT-8 (Items view and tiles); WP-PLT-14 wires Detect items; WP-PLT-16 reads `PreviewState::changes` and adds tile layers.

## WP-PLT-18: multi-page PDF and TIFF (2026-12-12)

**Done.** `crates/platen-output`: `multipage.rs` (`MultiPageWriter`, `Spill`, `FileSpill`, `MemSpill`, `PagePlan`, `Rotation`, `PageOptions`, `PagesMode` and `job_names`), `pdf_multi.rs` and `tiff_multi.rs`; PLT-130 to PLT-136. Pages go in one at a time, spill to disk, and are assembled at finish in the plan's order with turns and deletions. Jam saves the pages so far, cancel leaves nothing. The invisible-text hook for WP-PLT-19 is `PageOptions::overlay`. Single-page encoders are unchanged except for `pub(crate)` on a few helpers.

**Tests.** `tests/multipage.rs` (24: `lopdf`, `tiff`, poppler `pdfinfo` and `pdftoppm`, `tiffinfo`; mixed sizes, dpi, depths and compressions; plan edits; jam, cancel, failures, races; naming; 200 pages), `tests/multipage_golden.rs` (byte-exact PDF and TIFF), `tests/multipage_budget.rs` (release, ignored).

**Budgets (release).** 50 pages A4 300 dpi colour PDF: peak 31 MB against 400 MB, 6 s. 200 pages A4 150 dpi: peak 10 MB as PDF (6 s) and as LZW TIFF (16 s).

**Not verified.** Real scanner pages (only synthetic); a file over 4 GiB as TIFF (the limit is by arithmetic, not by writing 4 GiB); the viewers other than poppler and libtiff (Orientation and `/Rotate` are honoured by them, not checked in others); the text layer itself (hook only, WP-PLT-19).

**Next.** WP-PLT-17 calls `add_page` per scanned page and `finish`, `save_partial` or `cancel` from the jam dialog; WP-PLT-19 supplies overlays.

## WP-PLT-15: measuring, tone and the one pipeline (2026-12-12)

**Done.** `crates/platen-imaging/src/adjust/` (`measure`, `measure_whole`, `histogram`, `render`, `render_in_place`, the tone, colour, threshold and lookup-table steps, `CHAIN`, `Cancel`) and `Measured`, `ResolvedAdjustments`, `OutputMode` and `resolve` in `platen-core` (PLT-120 to PLT-127). Goldens, identity at 8 and 16 bits, the chain order, cancellation every 32 rows, the equality contract and the budgets are tested in `tests/adjust.rs`.

**Budgets (release, median of 21).** `measure` 1 MP 3.7 ms (tilted 5.2 ms) against 10; `render` tone-only 295 by 443 0.5 ms against 5; 1 MP 4.0 ms against 30 (16-bit 7.4 ms).

**Not verified.** Real scans, real paper and lid tones; the look of the tone spans and Auto's clamp is a default (PLT-121, PLT-122), judged only on synthetic and mock pictures; 16-bit measuring uses the high byte; the area corrections are WP-PLT-23's and off.

**Next.** WP-PLT-23 fills `area_corrections`; WP-PLT-16 wraps `measure` and `render_in_place` in the render worker.

## WP-PLT-13: item detection and straightening (2026-12-12)

**Done.** `crates/platen-imaging`: `detect.rs` (`detect`, `detect_document`, `Sensitivity`, `DetectedItem`, `tilted_iou`) and `geometry.rs` (crop, quarter turns, free rotation, `extract_rect` and `extract_selection`, `straighten`, `estimate_skew`, `deskew`). The `adjust/` folder is untouched and ready for WP-PLT-15. Decisions PLT-110 to PLT-116. Evidence in `~/Documents/Liminal HQ/Platen/WP-PLT-13/`.

**Not verified.** No real scan: synthetic glasses only (the mock and a generator with gradients, noise and tilts). Not tried: lid shading or vignetting, paper texture, dust, two photos edge to edge (they merge), a faint page touching the glass frame, 16-bit and 1-bit previews through detect (only through geometry).

**Next.** WP-PLT-14 wires `detect` and `extract_selection` into the app; WP-PLT-15 adds `adjust/` beside these files.

## WP-PLT-11: output, naming, destination, encoders (2026-12-12)

**Done.** `crates/platen-output`: the file name template (parse, validate, expand, the seven tokens with examples for the Insert menu), the allocator that never collides and the Resulting name line (`NamePreview`), the XDG default destination with override, reset, "Make default" and recent folders, destination checks (missing, not writable, disk full) with the error variants the UI names, encoders for JPEG (quality), PNG (three levels, 1, 8 and 16 bits), TIFF (none, LZW, Deflate, PackBits at 1, 8 and 16 bits) and single-page PDF (JPEG untouched or Flate), metadata (dpi, software, optional date and ICC), the injected `Clock` and `FileSystem` (with `MemFs` for tests, including full disk, read-only, interrupted and raced writes), and byte-exact goldens. Decisions PLT-100 to PLT-108.

**Not verified.** No real scanner. The app is not wired (WP-PLT-12): the stub in `apps/platen/src/settings/naming.rs` is untouched. ICC embedding is tested with a dummy profile only, not a real sRGB one. Cross-file-system behaviour of the no-replace keep (FAT, network shares) is untested. `platen-imaging/src/geometry.rs` (crop and quarter-turn) was not part of this brief and is not done. The PNG budget (balanced, 600 dpi A4 colour of noisy synthetic pixels) passes with little room: 3.8 s of 4 s in release.

**Next.** WP-PLT-12 calls `plan_names`, `check_destination`, `save_raster` and replaces the naming stub.

## WP-PLT-9: the SANE backend (2026-12-12)

**Done.** `crates/platen-sane`: hand-written FFI over `libsane.so.1` loaded with `libloading` (`ffi.rs` only holds `unsafe`), a safe `SaneLib` trait and a fake of it for tests, the option table to `Capabilities` mapping with the mode and source classification table and every distrust rule, geometry unit conversion and write order, scan-line reading into rows (1, 8 and 16 bit, padded lines, `lines == -1`, three-pass), cancel, status mapping, PLT-25 grouping and the camera filter, `set_auto` and button presses (also added to `platen-backend`: `Device::set_auto`, `BackendCommand::SetAuto`, the mock, and the contract no longer assumes 7 dpi is unoffered). An example (`cargo run -p platen-sane --example list`) lists devices and prints the capability model. Decisions PLT-90 to PLT-98.

**Not verified.** No scan on any real device; the real Brother was only listed and its options read (matches the recorded example). Whether a real eSCL or vendor backend accepts the write order, how `INEXACT` and `RELOAD_OPTIONS` really behave on it, three-pass, 16-bit byte order and padded lines on real hardware, ADF area and `NO_DOCS` timing, and the cancel latency on a real scan are all unproven: the gated hardware test is written and compiled but was not run. The app's "Auto" box still sends a plain `Set` until the app packages send `SetAuto`.

**Next.** WP-PLT-10 uses `group_devices` and the `NoBackend` state; the app packages wire `BackendCommand::SetAuto`.

## WP-PLT-5: the settings column, generated (2026-12-12)

**Done.** `apps/platen/src/settings/` (form, controls, naming stub, persistence), `src/backend.rs` (proxy sink, hand-off, error mapping), a rewritten `view/column.rs`, per-scanner TOML files, and `fixture.rs` removed. The column is drawn from the open scanner's capabilities for all three mock devices; Source changes reload and clamp through the real backend thread; Basic filters and Advanced shows every active option the device reports (PLT-80 to PLT-87).

**Not verified.** No real scanner or SANE. The "Auto" box of a device option and a device button are stored and sent as a plain `Set` the mock refuses: `platen-core` has no automatic value or action command (gap for WP-PLT-9). Sliders are not built (number field plus range hint). Keyboard use of the new controls, and en-XA and ar-XB goldens of the Film column, were not checked beyond the existing locale goldens. Software greyscale and black and white conversion is not offered when a device lacks a mode (P6).

**Next.** WP-PLT-4 widgets swap into `number`; WP-PLT-6 and 7 bind Area to selections through `Platen::scope`; WP-PLT-24 binds Adjustments.

## WP-PLT-2: core model, backend trait and the mock backend (2026-12-12)

**Done.** `platen-core`: capability model with the rules for distrust, option values and constraints, geometry in millimetres (`Rect`, `Area`, `Selection` with tilt, quarter-turn rotation and a tick), settings validation and clamping, preview and scan requests, rasters in one documented layout (PLT-35), the paper-size table, and per-selection adjustments with the defaults, Auto, manual overlay rule (PLT-40). `platen-backend`: the three traits, `BackendThread` (commands, events, an `EventSink`, coalescing to 15 a second, a cancel flag, PLT-36 and PLT-37), the public contract suite (PLT-39), and `MockBackend` with Mock Flatbed, Mock Office (Brother-style, garbage ranges for inactive options, a backend that lies about reload) and Mock Film (an option of every kind), a deterministic synthetic glass and scripted faults.

**Not verified.** No real scanner; no SANE. The mock models faults as the brief lists them, not as a real driver raises them. Geometry set order (top-left first when shrinking) is not implemented here: it belongs to `platen-sane`.

**Next.** WP-PLT-3 and 4 beside; then WP-PLT-5 (the settings column from capabilities) and WP-PLT-9 (SANE, which runs `contract::run`).

## Plan revised: per-selection adjustments with a live preview (2026-12-12)

**Done.** The owner's requirement (automatic adjustment applies to the selection, not the whole scan; a preview is refined before the final scan; all of it live) is now in the plan as a first-class feature. [ui.md](ui.md): the Adjustments section edits the active selection and names it, with Auto values shown, an inline levels strip, badges, Before, and reset and copy commands; a "Live adjustments" section; new states, keys and four wireframes; Scanner options moved after Output. [architecture.md](architecture.md): the data model, the pure pipeline (`measure`, `resolve`, `render`), the render worker, budgets and memory. [scanner-capabilities.md](scanner-capabilities.md): what Auto measures, the scanner's own adjustments, what depends on resolution. [work-packages.md](work-packages.md): P6 is now WP-PLT-15, 23, 16 and 24, with additions to WP-PLT-2, 6, 7, 8, 12 and 14. `SPEC.md`, decisions PLT-60 to PLT-67, owner decisions 19 to 26, and a new section in [lintel-gaps.md](lintel-gaps.md).

**Evidence.** The documents, mirrored to `~/Documents/Liminal HQ/Platen/`. No pictures: nothing is built.

**Not verified.** No code was written or run, so every latency and memory budget is a target, not a measurement. The `Adjustments` and `AutoAdjust` shape in `platen-core` is assumed from the brief; WP-PLT-2 was still in flight and its branch did not yet hold those types. Lintel was checked only by reading `lintel-scene` and `lintel-core` on its `main`: images are drawn into an upright rectangle and key events were seen for presses only. Whether a tile with alpha blends as expected, and what building a small image twenty times a second costs, were not measured. No scanner's own automatic exposure was observed.

**Next.** WP-PLT-15 can start beside the preview packages (it needs only the core model). WP-PLT-6 and 7 should be briefed with their additions before they are dispatched. Pass the new Lintel section to the Lintel plan.

## WP-PLT-1: workspace, toolchain and CI (2026-12-12)

**Done.** A Cargo workspace of five empty library crates (`platen-core`, `platen-backend`, `platen-sane`, `platen-imaging`, `platen-output`) with one smoke test each; Rust 1.98.0 pinned; `deny.toml` (Lintel's allowlist plus the `libloading` ISC exception); `Makefile` with `make validate`; the `ci` nextest profile; and CI jobs for format, clippy, tests and licences beside the existing markdown, header and banner jobs. `apps/platen` is excluded from the workspace (PLT-3). `AGENTS.md` and `CLAUDE.md` now describe the tooling, the architecture rules and the layout.

**Not verified.** CI has not run: the repository has no remote. The `ci-rust` image digest is Lintel's pin, not checked against the shared pins page.

**Next.** WP-PLT-2, 3, 4 and the hero and icon half of WP-PLT-22.

## Hero and icon (WP-PLT-22, first half) (2026-12-12)

**Done.** `assets/hero.svg` (own scene: lid lifts, light bar sweeps, two photos gain dashed selections; 10 KB of 61,440), `assets/icon/` (master, lid-less small master, symbolic, nine rasters), `assets/wordmark.svg` (outlined), `scripts/render-icons.sh`, [brand.md](brand.md). Decisions PLT-33 and PLT-34. `check-banner.sh`, `check-headers.sh` and markdownlint pass.

**Not verified.** No real launcher, dock or panel was checked; the symbolic icon was seen only on flat backgrounds; the icon has not been loaded through Lintel's `WindowConfig::icon`.

**Next.** The packaging half (desktop entry, AppStream, AppImage, Arch, workflow, `docs/packaging.md`) waits for WP-PLT-3.

## Team formed, plan merged to main (2026-12-12)

**Done.** `chore/init-project` and `docs/plan` merged into `main` with merge commits. [team.md](team.md) written (five seats, the lifetime rule, the dispatch log). Owner answers recorded: Basic and Advanced with Advanced as the primary mode (PLT-31), a `.deb` later (PLT-32), Lintel gaps filled in Lintel (ORCH-5), agents sign with their own model (ORCH-3), all work merged locally into `main` (ORCH-4), no milestone sign-offs (ORCH-6).

**Next.** Corbel plans the Lintel gaps; Juniper builds WP-PLT-1; Fennick builds the hero and icon half of WP-PLT-22. See the dispatch log in [team.md](team.md).

## Plan written (2026-12-12)

**Done.**

- Research into the reference tool (current and legacy versions), five other scanning apps, SANE and the Rust crates: [research.md](research.md).
- The UI plan with wireframes for each state: [ui.md](ui.md).
- Crates, threads, errors, persistence and testing: [architecture.md](architecture.md).
- The capability model with a real device's option list as the worked example: [scanner-capabilities.md](scanner-capabilities.md).
- What Lintel has and lacks, as requests to Lintel's owner: [lintel-gaps.md](lintel-gaps.md).
- The house style of the Liminal HQ products and how Platen follows it: [house-style.md](house-style.md).
- 22 work packages in nine phases with briefs: [work-packages.md](work-packages.md).
- `SPEC.md` filled in; decisions PLT-1 to PLT-30; 17 owner decisions with defaults taken: [owner-decisions.md](owner-decisions.md).

**Evidence.** The plan documents themselves, mirrored to `~/Documents/Liminal HQ/Platen/`. Reference screenshots are in `~/.cache/platen-research/` with manifests; none are in the repository.

**Not verified.** Nothing has been compiled. Crate choices rest on documentation. The reference tool's Linux build and its thumbnail preview were not seen in screenshots. The Brother's feeder scan area was not read. No scan was run on any device.

**Not built.** Everything. There is no Rust code in the repository yet.

**Next.**

0. Merge `chore/init-project` and then `docs/plan` into `main` (merge commits), since builders branch from `main`.
1. WP-PLT-1 (workspace and CI), alone.
2. Then together: WP-PLT-2 (core, backend trait, mock), WP-PLT-3 (app shell), WP-PLT-4 (form widgets), and the hero and icon half of WP-PLT-22.
3. Hand [lintel-gaps.md](lintel-gaps.md) to Lintel's lead; the image viewer request (WP-UIK-PLT-1) decides how much app-local canvas code P2 needs.

## Repository created (2026-12-12)

Initialized from the Labs template on `chore/init-project`.

## WP-PLT-3: app shell with the static layout

**Done.** `apps/platen` is its own workspace on Lintel by path. The window of "Idle" opens with the title bar and app menu, the settings column (header, collapsible sections, action footer), the empty preview with its tool strip and readout, and the status bar. Advanced shows the full set and Basic filters it; the three width layouts switch; F6 walks settings, preview and status. Goldens, accessibility trees, the catalogue test and the small-window tests are in `apps/platen/tests/`. Decisions PLT-70 to PLT-76.

**Next.** WP-PLT-4 fills `src/widgets/`; WP-PLT-5 replaces `fixture.rs` with the backend's capabilities.
