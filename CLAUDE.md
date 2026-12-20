# CLAUDE.md

A summary of [AGENTS.md](AGENTS.md), which is canonical. Keep the two in sync.

## What this is

Platen is a Liminal HQ Labs experiment: A scanning app for Linux in the spirit of Epson Scan, built on Lintel. Experimental, so anything may change. Behaviour lives in `SPEC.md`, decisions in `docs/decisions.md`.

## Rules to remember

- **Canadian English.** Real em dashes. Sentence case. No hard-wrapped markdown prose. Ship the result, not the journey: no "this PR" or reviewer names in code or docs.
- **Conventional Commits.** Body in markdown with bold labels and no headings, hard-wrapped, written to a file and committed with `git commit -F`. End with a `Co-Authored-By` trailer.
- **Git.** Topic branches, merge commits only, branches deleted on merge. Never push, tag, publish or dispatch workflows unless asked. Never `git add -A` or `git commit -a`. `PLAN.md` stays out of git.
- **Formatting.** Tabs everywhere except YAML. Rust uses rustfmt with hard tabs (`rustfmt.toml`).
- **Headers.** SPDX header on every source, script, YAML, TOML and SVG file: summary line, blank, "(c) Copyright 2026 Liminal HQ, Scott Morris", `SPDX-License-Identifier: Apache-2.0 OR MIT`.
- **CI.** One job per check, for the library crates and for `apps/platen`; the app jobs check out Lintel beside the repository at the commit in `.github/lintel.rev` (bump that one file). Shared images come from `liminal-hq/.github`. Dependabot is off unless the project opts in.
- **Releases.** `release.yml` runs on a `v*` tag or a dispatch (a dry run by default) and publishes a GitHub Release; steps in `docs/release.md`. Agents never push a tag or dispatch it with `dry_run` off. Actions cannot run locally, so check workflows with `actionlint` and say they were not run.
- **Docs.** Update `SPEC.md` and `docs/decisions.md` in the same change as the behaviour. The plan lives in `docs/` (`ui.md`, `architecture.md`, `work-packages.md`, `progress.md`, `owner-decisions.md` and one document per topic).
- **Toolchain.** Rust 1.98.0 (`rust-toolchain.toml`), edition 2024, hard tabs. `make validate` is the one local gate. The root workspace holds five library crates; `apps/platen` is a separate workspace (PLT-3).
- **Architecture.** Core crates have no UI or scanner dependency; only `platen-sane` touches SANE; capabilities are discovered, never assumed; every string is `UiText`; Lintel is read-only from here; no test moves a real scanner by default.

## Commands

```sh
make validate                    # fmt, clippy (root and apps/platen), nextest, headers, cargo deny, markdownlint
bash scripts/check-headers.sh
bash scripts/check-banner.sh     # add --shots /tmp/shots for review frames
docker run --rm -v "$PWD:/workdir" davidanson/markdownlint-cli2:v0.17.2 "**/*.md"
```
