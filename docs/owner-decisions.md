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

- **18.** OWNER DECISION: Create the public GitHub repository `liminal-hq-labs/lintel`, add it as Lintel's remote and open the stacked PRs? | Not done: Lintel has no remote and its `AGENTS.md` says GitHub comes on the owner's go; the PRs are prepared as stack-ready branches with `PR.md` text | Lintel's `AGENTS.md` ("Local only"), then `gh repo create` and `gh stack push` per `docs/platen-gaps.md`

