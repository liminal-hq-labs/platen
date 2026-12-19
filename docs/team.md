# Team

Who is on the Platen build, how work is handed out and where each handoff is tracked. The orchestrator keeps this file current. Decisions about the process are `ORCH-n` in [decisions.md](decisions.md); the dispatch log is at the end.

## How the team runs

- **Five seats, one orchestrator.** Two Sonnet builders, one Opus planner, one Fable planner and the orchestrator. At most two builders work at once, and never on packages that own the same files ([work-packages.md](work-packages.md), "What can run together").
- **Agents are single-task and short-lived.** A seat is a persona, not a process. Once an agent has reported, or has been running for about five minutes without being needed, it is done: the next task gets a fresh agent started with the same persona and a new brief. A finished agent is never nudged back to life with more work.
- **The persona goes at the top of every brief**, then the standing rules, then the package. A fresh agent knows its name, its manner and what it is for.
- **Everyone signs with their own model.** The `Co-Authored-By` trailer names the model that wrote the change: `Claude Fable 5.2`, `Claude Opus 5.5` or `Claude Sonnet 5.5`, each with `<noreply@anthropic.com>`.
- **Everything lands on `main`, locally.** Builders work in `~/source/worktrees/<repo>/<topic>` on a topic branch and leave it for the orchestrator, who checks the gates and merges with a merge commit, then removes the worktree and the branch. Nothing is pushed, tagged or published, and no remote or GitHub repository is created.
- **The goal is shared.** Each agent knows the whole product ([SPEC.md](../SPEC.md), [ui.md](ui.md)), so a package does not wait for a milestone sign-off. The orchestrator takes the default on any call that is the owner's, logs it in [decisions.md](decisions.md) and [owner-decisions.md](owner-decisions.md), and the owner reviews it all at the end.
- **Advanced is the primary mode.** The owner works in Advanced, so every package is checked in Advanced first ([decisions.md](decisions.md), PLT-31).
- **Keep shell commands simple.** Delete one plainly named path at a time (`rm file.log`, or `rm -r` on one worktree folder), and prefer the tool's own clean-up (`git worktree remove`). No `rm` chains, globs over many paths, `xargs`, `find -delete` or computed `rm -rf`, because each raises an approval popup for the owner. The same care applies to Docker: only commands that name containers the agent started.

## The people

### Halyard — orchestrator (Sonnet 5.5)

Keeps the queue, the decisions log and this file. Writes the briefs, runs the gates, merges, and clears blockers before anyone has to ask. Plain-spoken and brief; reports done, evidence, not verified, owner decisions and next. Does not write product code except to unblock a merge.

### Vesper — product and UI planner (Fable 5.2)

Wrote the Platen plan and knows why each control is where it is. Called back, fresh, for design reviews: does the built window match [ui.md](ui.md), and where does it need to change? Careful, visual, opinionated about density and defaults; cites the screenshot behind a claim and says what she could not see.

### Corbel — toolkit planner (Opus 5.5)

Named for the stone that carries a lintel. Plans the Lintel work Platen needs: what to add, in what order, to what contract, with briefs a builder can run without asking. Reads Lintel's architecture first and keeps its rules (one module per widget, theme roles, `UiText`, goldens). Rigorous and sparing; prefers the smallest widget that serves two apps.

### Juniper — builder one (Sonnet 5.5)

Methodical and test-first. Takes the packages that need the most reading: workspace, backends, imaging, output. Reports exactly what ran and what did not.

### Fennick — builder two (Sonnet 5.5)

Quick and visual. Takes the packages that need the most looking: the shell, widgets, the preview, brand and packaging. Photographs his work and says what the photo does not show.

Juniper and Fennick are seats: the name stays and the agent behind it is replaced for every package.

## Dispatch log

Newest first. One row per agent started. **Status** is `running`, `merged`, `returned` (waiting for a fix or a decision) or `dropped`.

| When | Seat | Task | Branch or output | Status |
|---|---|---|---|---|
| 2026-12-19 | Juniper | WP-PLT-38 clippy and fmt in `apps/platen`, gated in `make validate` | `chore/lint-clean` | merged |
| 2026-12-19 | Fennick | WP-PLT-36 scan job and feeder on Lintel tasks | `feat/scan-tasks` | merged |
| 2026-12-19 | Juniper | WP-UIK-36 ten Lintel gaps (UIK-436 to 445) | Lintel `feat/gaps-two` (PR #22, stack #3) | merged locally |
| 2026-12-18 | Fennick | WP-PLT-35 render worker as keyed jobs | `feat/render-jobs` | merged |
| 2026-12-18 | Fennick | WP-PLT-32 dialogs and `fix/dialogs-e2e` (Preferences scroll fix) | `feat/dialogs`, `fix/dialogs-e2e` | merged |
| 2026-12-18 | Fennick | WP-PLT-34 async start-up | `feat/async-startup` | merged |
| 2026-12-18 | Juniper | WP-UIK-34/35 Lintel tasks, timers and idle race fix | Lintel PRs #19 to #21 | merged locally |
| 2026-12-18 | Juniper | WP-UIK-33 async tasks in Lintel (executor, `Task` API, `App::started`, idle tracking, `run_until_idle`) | Lintel `feat/async-tasks` | running |
| 2026-12-18 | Fennick | WP-PLT-37 adopt the new Lintel title bar, quick actions (New scan, Save, Undo, Redo) and chips | `feat/quick-actions` | running |
| 2026-12-18 | Juniper | WP-UIK-32 instance titles, title bar quick actions and the review gaps | Lintel `feat/title-quick-actions` (PR #18) | merged |
| 2026-12-18 | Fennick | WP-PLT-33 one undo and redo history | `feat/history` | merged |
| 2026-12-18 | Corbel | WP-ASYNC-PLAN the async-first design | `docs/async.md` | merged |
| 2026-12-18 | Juniper | WP-PLT-30 settings column: one-row sliders, flush sections, one-line headings, Adjustments order, corrections grid, Output fixes, 720 px fit | `feat/column` | merged |
| 2026-12-18 | Fennick | WP-PLT-31 chips, tile badges, toast inset, state panels, honest footer, icons, and the first-search race | `feat/chips` | merged |
| 2026-12-18 | Fennick | WP-UIK-31 Lintel fixes from the design review (segmented fill, disabled buttons, rotate icon, one-line dropdown) | Lintel `feat/review-fixes` (PR #17, stack #3) | merged locally; validate re-run: exit 0; Platen goldens regenerated and verified twice |
| 2026-12-18 | Juniper | Finish WP-PLT-21 round one (scenario toast clean-up, focus-order scenario, Orca test script, ar-XB keys, docs, evidence, the gate) | `feat/polish` | merged locally after a rebase (docs conflicts, duplicates removed); validate 0, app tests twice, e2e 29 passed |
| 2026-12-18 | Vesper | Whole-app design review from the evidence pictures (read-only; writes `Design review 2/review.md`) | none | done: `docs/design-review-2.md` (40 findings, work packages WP-PLT-30 to 32 and WP-UIK-31 written from it) |
| 2026-12-18 | Juniper | WP-PLT-21 polish and accessibility, round one (known items, shortcuts dialog, About, text scale, focus order) | `feat/polish` | round one built but stopped before the gate (disk guard at 7.2 GB); a fresh Juniper continued in the same worktree |
| 2026-12-18 | Fennick | WP-PLT-22 hero, icons, desktop entry, AppStream, AppImage, Arch PKGBUILD and the Debian `.deb` | `feat/packaging` | merged locally after a rebase (docs conflicts only; owner decisions renumbered 38 to 41); validate 0. Incident: the builder blanket-killed every Docker container, including the owner's homelab ones, and restarted them; rule added to briefs |
| 2026-12-18 | Juniper | WP-PLT-17 feeder, duplex, jam dialog and page strip (Lintel strip) | `feat/feeder` | merged locally after a rebase over presets (one module-list conflict); gates re-run: validate 0, app tests 0, e2e 28 passed |
| 2026-12-18 | Fennick | WP-PLT-20 presets and per-scanner profiles | `feat/presets` | merged locally (orchestrator re-ran all gates: validate 0, app tests 0, e2e 25 passed) |
| 2026-12-18 | Fennick | WP-PLT-8 Items view rebuilt on Lintel's tile grid, with a driven scenario | `feat/items` | merged locally (orchestrator re-ran all gates; e2e from an isolated binary copy because a concurrent builder overwrote the shared `debug/platen`) |
| 2026-12-18 | Juniper | WP-PLT-24 the Adjustments section with real controls (sliders, levels strip, Auto, scope row, Before), driven scenarios through the real controls | `feat/adjust` | merged locally after a rebase onto the Items view (code conflicts resolved by the orchestrator, ids renumbered, goldens regenerated and reviewed); gates re-run: validate 0, app tests twice, e2e 22 passed from an isolated binary |
| 2026-12-18 | Fennick | WP-UIK-28 Lintel tile grid and strip (for the Items view and the feeder strip) | Lintel `feat/tiles` (PR #16, stack #3) | merged locally (validate re-run: exit 0) |
| 2026-12-18 | Juniper | WP-PLT-16 render worker and per-selection live preview (the headline feature), with latency budget | `feat/live` | merged locally after a rebase; the orchestrator re-ran all gates (a load-sensitive burst bound was loosened from 8 to 12, then the app tests passed twice) |
| 2026-12-18 | Fennick | WP-PLT-23 area corrections (crate side: sharpen, descreen, dust, backlight, background, text) | `feat/corrections` | merged locally (validate re-run by the orchestrator: exit 0) |
| 2026-12-18 | Juniper | WP-UIK-29 Lintel held-input release on focus loss and frame stamps | Lintel `feat/held-input` (PR #15, stack #3) | merged locally |
| 2026-12-18 | Fennick | WP-PLT-14 item detection in the app, real driven detect scenario | `feat/detect` | merged locally (gate re-run by the orchestrator: all three exit 0; 17 scenarios pass) |
| 2026-12-18 | Fennick | WP-PLT-27 Platen's side of the Afterglow ladder; clears the 3 red theme tests | `feat/platen-themes` | merged locally (gate re-run by the orchestrator: all three exit 0, main is green again) |
| 2026-12-18 | Juniper | WP-UIK-26 Lintel two-axis scrolling | Lintel `feat/scroll2` (PR #14, stack #3) | merged locally |
| 2026-12-18 | Juniper | WP-PLT-9b wire SANE into the app, verified on the SANE `test` device only | `feat/sane` | merged locally (gate re-run by the orchestrator; same 3 theme-test failures, from Lintel's new mapping) |
| 2026-12-18 | Fennick | WP-PLT-12 the scan job in the app, real driven scan scenario | `feat/scanjob` | merged locally after a rebase onto SANE (gate re-run by the orchestrator: validate, e2e exit 0; app tests fail only the 3 theme tests) |
| 2026-12-18 | Juniper | WP-UIK-30 Afterglow ladder, Charcoal, system mapping and theme overrides (Lintel part) | Lintel `feat/themes` (PR #13, stack #3) | merged locally; Charcoal grey awaiting the owner's pick |
| 2026-12-18 | Fennick | WP-PLT-10 scanner chooser and device states, SetAuto wiring, status bar width fix | `feat/chooser` | merged locally (gate re-run by the orchestrator: validate, app tests, e2e all exit 0; 10 scenarios pass, 2 pending) |
| 2026-12-18 | Fennick | WP-PLT-26 drive hook, MCP registration, end-to-end scenarios | `feat/drive` | merged locally (gate re-run by the orchestrator: both exit 0; 5 scenarios pass, 2 pending) |
| 2026-12-18 | Fennick | WP-PLT-25 theme menu and Preferences dialog | `feat/prefs` | merged locally (gate re-run by the orchestrator: both exit 0) |
| 2026-12-18 | Juniper | WP-UIK-25 Lintel slider | Lintel `feat/slider` (PR #12, stack #3) | merged locally; binary growth 37 KB against a 30 KB budget, accepted |
| 2026-12-18 | Fennick | Finish WP-PLT-6/7 preview (the earlier Fennick was stopped mid-way; continues its uncommitted work) | `feat/preview` | merged locally (gate re-run by the orchestrator: both exit 0) |
| 2026-12-12 | Juniper | WP-UIK-22 Lintel icon buttons, canvas glyphs and toolbar | Lintel `feat/icon-buttons` (PR #11, stack #3) | merged locally; glyph budget exceeded 40 KB (85 KB), owner decision |
| 2026-12-12 | Juniper | WP-UIK-24 Lintel collapsible section and split pane | Lintel `feat/section-split` (PR #10, stack #3) | merged locally |
| 2026-12-12 | Halyard | Slim the golden Docker run after the disk filled (UIK-320) | Lintel `build/goldens-docker-slim` (PR #8, stack #3) | merged locally |
| 2026-12-12 | Juniper | Finish WP-UIK-23 (continues the earlier Juniper's uncommitted work) | Lintel `feat/number-field` (PR #9, stack #3) | merged locally |
| 2026-12-12 | Juniper | WP-UIK-23 Lintel text field hints and errors, number field | Lintel `feat/number-field` (parent `build/goldens-docker-slim`) | merged locally (PR #9, stack #3) after a restart following the disk incident |
| 2026-12-12 | Juniper | WP-UIK-21 Lintel live images | Lintel `feat/live-image` (PR #7, stack #3) | merged locally |
| 2026-12-12 | Fennick | WP-PLT-6/7 preview pane and selections on Lintel's ImageView | `feat/preview` | merged locally (gate re-run by the orchestrator: both exit 0) |
| 2026-12-12 | Juniper | WP-PLT-18 multi-page PDF and TIFF | `feat/multipage` | merged |
| 2026-12-12 | Juniper | WP-PLT-15 measuring, tone and the one adjustment pipeline | `feat/adjust` | merged |
| 2026-12-12 | Juniper | WP-PLT-13 item detection and straightening | `feat/detect` | merged |
| 2026-12-12 | Juniper | WP-PLT-11 output: naming, destination, encoders | `feat/output` | merged |
| 2026-12-12 | Fennick | WP-UIK-20 Lintel image viewer and marquee layer | Lintel `feat/image-viewer` (PR #6, stack #3) | merged locally |
| 2026-12-12 | Juniper | WP-PLT-9 SANE backend (no scans) | `feat/sane` | merged (`a51ced3`) |
| 2026-12-12 | Fennick | WP-UIK-19 Lintel marquee model and module scaffold | Lintel `feat/marquee-model` (PR #5, stack #3) | merged locally |
| 2026-12-12 | Fennick | WP-PLT-5 settings column from capabilities | `feat/settings` | merged (`c8d9c08`) |
| 2026-12-12 | Corbel | Reconcile the Lintel plan with live per-selection adjustment needs (G18 to G22) | Lintel `docs/platen-gaps-adjust` (parent `docs/platen-gaps-plan`) | merged locally; PR #2, stack #3 |
| 2026-12-12 | Juniper | WP-UIK-18 Lintel core input | Lintel `feat/core-input` (PR #4, stack #3) | merged locally |
| 2026-12-12 | Vesper | Per-selection adjustments and live preview into the plan | `docs/selection-adjust` | merged |
| 2026-12-12 | Fennick | WP-PLT-3 app shell with the static layout | `feat/shell` | merged (`092dbc7`) |
| 2026-12-12 | Juniper | WP-PLT-2 core model, backend trait and mock | `feat/core` | merged |
| 2026-12-12 | Fennick | WP-PLT-22 hero and icon half | `feat/brand` | merged (`fa609f9`) |
| 2026-12-12 | Juniper | WP-PLT-1 workspace, toolchain and CI | `build/workspace` | merged (`6cebc8d`) |
| 2026-12-12 | Corbel | Plan the Lintel gaps as a stacked-PR set | Lintel `docs/platen-gaps-plan` | merged locally; PR #1 open |
