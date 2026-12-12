# Progress

Phase log, newest first. A fresh agent should be able to resume from this file, [work-packages.md](work-packages.md) and [decisions.md](decisions.md) alone.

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

**Done.** `apps/platen` is its own workspace on Lintel by path. The window of "Idle" opens with the title bar and app menu, the settings column (header, collapsible sections, action footer), the empty preview with its tool strip and readout, and the status bar. Advanced shows the full set and Basic filters it; the three width layouts switch; F6 walks settings, preview and status. Goldens, accessibility trees, the catalogue test and the small-window tests are in `apps/platen/tests/`. Decisions PLT-40 to PLT-46.

**Next.** WP-PLT-4 fills `src/widgets/`; WP-PLT-5 replaces `fixture.rs` with the backend's capabilities.
