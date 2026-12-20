# Owner decisions

Calls that are the owner's. Each has a default already taken so nothing waits, and a place where the swap is one change. Format: `OWNER DECISION: question | default taken | where to swap`.

## Open

- **2.** OWNER DECISION: App id `hq.liminal.Platen` (as Remix Builder, the other Lintel app) or `ca.liminalhq.platen` (as the Tauri products)? | `hq.liminal.Platen` | `WindowConfig::app_id` in `apps/platen/src/main.rs` and the file names under `packaging/app/`; PLT-18
- **3.** OWNER DECISION: Build the preview canvas and marquee app-local now, or wait for Lintel to ship an image viewer (WP-UIK-PLT-1)? | Build app-local in WP-PLT-6 and 7, shaped for a later swap | Order of P2 in `docs/work-packages.md`; PLT-21
- **4.** OWNER DECISION: Allow the IJG licence in `deny.toml` so `jpeg-encoder` can be used (progressive, smaller files)? | No: use `image`'s JPEG encoder | `deny.toml` and `crates/platen-output/Cargo.toml`; PLT-30
- **5.** OWNER DECISION: Default destination `~/Pictures/Scans`, or `~/Documents` as the reference tool has it? | The XDG Pictures folder + `Scans` | `platen-output`'s `default_destination()`; PLT-13
- **6.** OWNER DECISION: Does a destination override last until reset (across restarts), or only for the session? | Until reset, with a "not the default" marker | `settings.toml` key `destination_override` handling in `apps/platen/src/settings/output.rs`; PLT-13
- **7.** OWNER DECISION: Default file name `scan_{date}_{n}` or the reference tool's prefix + date + time? | `scan_{date}_{n}`, three digits | `platen-output`'s `DEFAULT_TEMPLATE`; PLT-12
- **8.** OWNER DECISION: Offer an "overwrite existing files" switch? | No; Platen never overwrites | `platen-output`'s collision rule; PLT-12
- **9.** OWNER DECISION: Default Kind: Photo or Document? | Photo | `ScanSettings::default()` in `platen-core`
- **10.** OWNER DECISION: Preview on Ctrl+P (which other apps use for Print) and Scan on Ctrl+Enter? | Yes; Platen does not print | `apps/platen/src/keys.rs`
- **11.** OWNER DECISION: One pass over the union of selections or one pass per selection? | Union when it is at most 1.5 times the summed area, else separate passes | `UNION_RATIO` in `apps/platen/src/job/plan.rs`; PLT-10
- **12.** OWNER DECISION: The repository's tagline names the reference tool ("in the spirit of Epson Scan", from the template's init). Keep it in the README, hero and AGENTS.md? | Kept in the README and repository documents; not used in the app UI, desktop entry or AppStream data, which say "Scan photos and documents" | `README.md`, `assets/hero.svg`, `AGENTS.md`, `CLAUDE.md`; PLT-19
- **13.** OWNER DECISION: Use `imageproc` (MIT, brings `nalgebra` and others) for detection, or write the few routines by hand? | `imageproc` with default features off | `crates/platen-imaging/Cargo.toml`; PLT-15
- **15.** OWNER DECISION: Which adjustments are on by default for Photo? | Auto exposure and Sharpen (low); everything else off | The Photo kind table in `apps/platen/src/settings/kinds.rs`
- **16.** OWNER DECISION: When may a builder run a real scan on the Brother (WP-PLT-9's hardware test, WP-PLT-12's evidence)? | Never without the owner's go in the brief; reported as not run | The package briefs in `docs/work-packages.md`; PLT-23

## Answered

- **1.** ANSWERED 2026-12-12: Basic and Advanced, and Advanced must work well because it is the owner's daily mode (PLT-31).
- **14.** ANSWERED 2026-12-12: AppImage, an Arch package and a `.deb` later (PLT-32); no Flatpak.
- **17.** ANSWERED 2026-12-12: fill the Lintel gaps in Lintel itself, planned by Corbel (ORCH-5); the requests in `docs/lintel-gaps.md` are the input to that plan.

## Open (from the build)

- **18.** ANSWERED 2026-12-12: create it, public (ORCH-10). Done: `liminal-hq-labs/lintel`, `main` pushed. The stacked PRs are opened as layers land.

- **19.** OWNER DECISION: At scan time, use Auto's values as measured from the preview (what was on screen), or measure again from the full-resolution scan? | The preview's values; the scan is measured only when there is no current preview | `OutputPlan::adjust` (`Resolved` or `MeasureAtScan`) in `apps/platen/src/job/plan.rs`; PLT-62
- **20.** OWNER DECISION: With nothing selected, does an edit change the default that every selection follows live, or only what new selections start from? | Followed live, for each control a selection has not set by hand | `resolve` in `platen-core` (make new selections copy the default instead of following it); PLT-61
- **21.** OWNER DECISION: What does Auto cover: levels only (black, mid, white, with brightness and contrast as refinements on top at 0), or does it also move the brightness and contrast sliders? | Levels only; the sliders stay refinements | `measure` in `platen-imaging` and the fields `resolve` takes from `Measured`; PLT-61
- **22.** OWNER DECISION: When a selection is moved or resized, measure Auto again when the change settles (150 ms), live during the drag, or only on request? | When it settles; manual values are always kept; "Keep these values" freezes a selection | `AUTO_SETTLE_MS` in `apps/platen/src/render/measure.rs`; PLT-65
- **23.** OWNER DECISION: Levels as an inline strip with a histogram in the Advanced column, or a separate dialog as first planned? | Inline, Advanced only | `apps/platen/src/settings/adjust.rs` and `src/widgets/levels_strip.rs`; PLT-66
- **24.** OWNER DECISION: Move "Scanner options" after "Output" so the daily sections stay together in Advanced? | Yes: Scan, Area, Adjustments, Output, Scanner options | The section list in `apps/platen/src/view/column.rs`; PLT-66
- **25.** OWNER DECISION: Is a 3% margin right for what Auto ignores at a selection's edges, and 0.1% for the clip at each end of the histogram? | 3% and 0.1% | `MEASURE_INSET` and `CLIP_FRACTION` in `crates/platen-imaging/src/adjust/measure.rs`; PLT-65
- **26.** OWNER DECISION: Do a selection's own adjustments outlive its preview (saved with presets or per scanner)? | No: they are kept with the cached last preview only; the default is kept per scanner | `apps/platen/src/settings/` persistence and the preview cache; PLT-67
- **27.** OWNER DECISION: Is a file name allowed to be any template under 200 bytes, with a path separator or control character refused, or should Platen also strip characters other file systems dislike (`:` `?` `*`)? | Only `/`, `\` and control characters are refused | `Template::parse` in `crates/platen-output/src/template.rs`
- **28.** OWNER DECISION: A typed destination that is not absolute (`projects/taxes`): refuse it, or take it as under the home folder? | Under the home folder | `UserDirs::resolve_typed` in `crates/platen-output/src/destination.rs`
- **29.** OWNER DECISION: A JPEG of a black-and-white page: refuse (like 16 bits), or write 8-bit grey? | Write 8-bit grey | `Format::can_hold` in `crates/platen-output/src/format.rs`
- **30.** ANSWERED (owner, 2026-12-18): which theme does a dark desktop get? | **`afterglow-dark`** (the indigo one the owner calls the Dark theme), not plain `afterglow` | Not built yet, held with the themes package (WP-UIK-30): Lintel's `ThemeRequest::System` mapping and `apps/platen/src/theme.rs` `resolved`. The theme ladder the owner chose: Afterglow (near black, the darkest, kept), Afterglow Dark (the Dark theme), a new Afterglow Charcoal between Dark and Light (accent and grey still open), Afterglow Light. Midnight Black and a VS Code blue are dropped: true black is an app-level override.
- **31.** ANSWERED (owner, 2026-12-18): accents and greys for the theme ladder, and where Platen lives | A dark desktop keeps Afterglow Dark's **purple** accent; Afterglow Charcoal takes the **orange** accent; both Charcoal greys (`#1f1f1f`, `#2b2b2b`) are rendered side by side first and the owner picks (default `#1f1f1f`); **Platen stays local** (no GitHub or Forgejo repository yet, packages merge locally) | Palette file `themes/afterglow-charcoal.json` in Lintel; `themes.rs` mapping; no remote until the owner says
- **32.** OWNER DECISION: With no libsane, should Platen show demo (mock) scanners or only the "Scanning support is not installed" panel? | Demo scanners, said so in the status bar, for the default `auto`; `--backend sane` shows the panel | `Choice::Auto` in `apps/platen/src/backend.rs` and `resolve`; PLT-190
- **33.** OWNER DECISION: Should the default backend be `auto`, which on a machine with SANE opens the real scanners the moment the app starts? | `auto` (the brief's default); tests and `make e2e` pin the mock | `Choice::default()` in `apps/platen/src/backend.rs`; PLT-190
- **34.** OWNER DECISION: An I/O error from a scanner that was working: lost ("disconnected", Try again) or a notice only? | Lost | `backend::explain` in `apps/platen/src/backend.rs`; PLT-192
- **35.** ANSWERED (owner, 2026-12-18): which Charcoal grey? | The darker one, **`#1f1f1f`** (candidate A, as shipped); `#2b2b2b` is not used | Nothing to swap: `bg-app` in Lintel's `themes/afterglow-charcoal.json` is already `#1f1f1f`
- **36.** OWNER DECISION: Item or Selection in the words a person reads? | Item everywhere (design review P16) | the strings in `messages/en-CA/`
- **37.** OWNER DECISION: Show the Preset row in Basic? | Yes, presets are the most Basic-friendly feature (design review, section 5) | `header` in `src/view/column.rs`
- **42.** ANSWERED (owner, 2026-12-18): should the app menu button carry the app name? | **Yes**: the name stays attached to the app menu button in the title bar, even though the title also says it in the middle (this overrides design review P31) | `app_button` in `src/view/menu.rs`
- **43.** ANSWERED (owner, 2026-12-18): where do the app's name and the instance name go? | The title bar's centre and the window's own title (task bar, Alt+Tab) are for the **document or instance name**, falling back to the app's name for the window title when there is none; the **app menu** holds the app's name. A Lintel convention (WP-UIK-32); Platen's instance name is the open scanner (PLT-370) | `Platen::instance_name` in `src/app.rs`
- **44.** ANSWERED (owner, 2026-12-18): should Lintel's title bar offer quick-action buttons to the right of the app menu? | **Yes**, as in the Liminal Installer and Folio: a strip of icon buttons running the same commands as the menu (WP-UIK-32). Which actions Platen puts there is still open (default: none until the Lintel strip lands) | a Platen quick-action table, once built
- **45.** ANSWERED (owner, 2026-12-18): which quick actions does Platen put beside the app menu? | **New scan, Save, Undo and Redo.** Defaults taken for the rest: New scan runs Preview (Ctrl+P); Save saves the pages a feeder scan is holding and is disabled with none (the Save preset button stays in the Preset row); Undo and Redo run one history over selection and adjustment edits (WP-PLT-33) | the quick-action table in Platen, once WP-UIK-32 lands
- **46.** ANSWERED (owner, 2026-12-18): should the app be async first so it scales as more is built on it? | **Yes.** Lintel gets a first-class async story (`Task::future`, streams, cancellation by drop, blocking and CPU work off the UI thread) and Platen moves onto it. Defaults taken until the plan lands: no runtime is forced on apps (a small executor in Lintel, runtime-agnostic futures), SANE's blocking calls go to a blocking pool, CPU-bound rendering keeps its worker but is awaitable, and the UI thread still owns all state (WP-UIK-33, WP-PLT-34) | `docs/async.md`
- **47.** OPEN (defaults taken, 2026-12-18): Own small executor in Lintel, or a runtime (tokio, smol)? | own, std-only plus `futures-core`; a `tokio` feature adapter can follow | `docs/async.md`, executor section
- **48.** OPEN (defaults taken, 2026-12-18): Do SANE calls move to the blocking pool? | **no**: SANE is not thread-safe (PLT-6), so it keeps its one thread and its events become a stream (this corrects decision 46's default) | `docs/async.md`, Platen mapping
- **49.** OPEN (defaults taken, 2026-12-18): How many threads render previews? | 1, as today | the render pool size in Platen
- **50.** OPEN (defaults taken, 2026-12-18): Must futures be `Send`? | yes, so a threaded executor can replace Lintel's later | `docs/async.md`, Task API
- **51.** OPEN (defaults taken, 2026-12-18): Size of the shared blocking pool | cores minus one, between 1 and 4 | the pool setting in Lintel
- **52.** OPEN (defaults taken, 2026-12-18): Closing the window mid-scan | ask first; on Quit cancel and wait up to 2 s, then exit | built in WP-PLT-36 (PLT-436 to PLT-438); the wait is `QUIT_GRACE` in `src/job/quit.rs`, the question's strings are `platen.job.quit.*` in `messages/en-CA/job.toml`
- **53.** OPEN (defaults taken, 2026-12-18): Deprecate `Task::spawn`? | no, it keeps working | `docs/async.md`, compatibility
- **54.** OWNER DECISION: Is the tool strip's "⋯" list inline under the strip, or a floating menu? | Inline rows under the strip (as the Adjustments "More" list), toggled by the button | `strip` in `src/view/preview.rs`; PLT-420
- **55.** OWNER DECISION: In what order do tools make way for "⋯"? | Sensitivity, then the zoom group, then Rotate, then Duplicate and Remove all; Add and Remove stay | `rank` in `groups` in `src/view/preview.rs`
- **56.** OWNER DECISION: Is Sensitivity (and not the zoom controls) the one tool off the strip at 1120 px? | Yes: it is the least used, and the zoom controls fit | its `rank` in `groups`
- **57.** OWNER DECISION: Preferences' size and body | 560 × 600, always scrolling (the review's numbers) | `SIZE` in `src/dialogs/preferences.rs`; PLT-421
- **58.** OWNER DECISION: What is the rename confirm button called in Manage presets? | "Save" (it was "Rename", which twinned the row's own button) | `platen.presets.manage.rename.ok` in `messages/en-CA/presets.toml`
- **59.** OWNER DECISION: Is a preset's name isolated left to right like keys and paths? | No: it is the person's own text and may be Arabic | the label in `name_row` in `src/dialogs/manage_presets.rs`; PLT-423
- **Backlog (orchestrator):** edge-to-edge photos merge into one detected rectangle (PLT-114); a splitter (watershed or line-based) is a possible later package if it matters in daily use. PNG and lossless PDF encode times and memory sit close to their budgets (PLT-100 to PLT-108): revisit with real scans.

## Open (from packaging, WP-PLT-22)

- **38.** OWNER DECISION: Should `libsane1` be a hard `Depends` of the `.deb` rather than a `Recommends`? | `Recommends: libsane1, sane-airscan` (Platen starts with demo scanners without it, and apt installs recommends by default) | `Recommends:` in `packaging/deb/build-deb.sh`; PLT-327
- **39.** OWNER DECISION: What contact address goes in the `.deb`'s `Maintainer` field? | `Liminal HQ <noreply@users.noreply.github.com>` | `Maintainer:` in `packaging/deb/build-deb.sh` and the changelog line beside it; PLT-328
- **40.** OWNER DECISION: Should the AppImage carry Mesa's Vulkan drivers (about 70 MB uncompressed) so the GPU path works on any host? | Yes, `quick-sharun` adds them on its own; the image is still about 25.5 MB | `packaging/app/build-appimage.sh` (the deploy step); PLT-326
- **41.** OWNER DECISION: Which Lintel commit does the Arch package pin, and where do the two tarballs live until the repositories are published? | Placeholders in `PKGBUILD.in` filled by `fill-pkgbuild.sh`; local `file://` addresses for a test build | `packaging/arch/fill-pkgbuild.sh` arguments; PLT-329

## Open (from CI and release, WP-PLT-39)

- **60.** OWNER DECISION: Which Lintel commit do CI and the release build against, given Lintel's `origin/main` is 104 commits behind the local `main` the app needs? | `24c5c8bcaf9a22835b1990be4049cbba2a40804c`, Lintel's local `main`; push Lintel's `main` before pushing this branch | `.github/lintel.rev`; PLT-451
- **61.** OWNER DECISION: Does a release need a second approval after the tag? | No: the tag is the gate, as in Quill | a required reviewer on a `release` environment for the `publish` job in `.github/workflows/release.yml`; PLT-450
- **62.** OWNER DECISION: What do the first release's notes say? | A short draft in `docs/releases/0.1.0.md` (what is in the two packages, what was not checked) | `docs/releases/0.1.0.md`; a candidate may have its own `docs/releases/0.1.0-rc.1.md`
- **63.** OWNER DECISION: Is the end-to-end job a required check from its first run? | It runs on every pull request but has never run on a runner, so do not make it required until it has passed once | branch protection, and the `e2e` job in `.github/workflows/ci.yml`; PLT-453
