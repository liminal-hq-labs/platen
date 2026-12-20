# AGENTS.md

## Table of contents

- [Project status](#project-status)
- [Spelling and writing](#spelling-and-writing)
- [Markdown formatting](#markdown-formatting)
- [Authoring voice](#authoring-voice)
- [Commit messages](#commit-messages)
- [Pull requests](#pull-requests)
- [Git workflow](#git-workflow)
- [Local tooling](#local-tooling)
- [Licence headers](#licence-headers)
- [Architecture rules](#architecture-rules)
- [Testing](#testing)
- [Documentation](#documentation)
- [Repository layout](#repository-layout)

## Project status

Platen is a [Liminal HQ Labs](https://github.com/liminal-hq-labs) experiment: A scanning app for Linux in the spirit of Epson Scan, built on Lintel. It is **experimental**, so interfaces, file formats and behaviour may change between any two commits. `SPEC.md` is the source of truth for behaviour, and `docs/decisions.md` records why. The [Labs charter](https://github.com/liminal-hq-labs/.github/blob/main/docs/labs-charter.md) covers what that status means and how a project graduates.

## Spelling and writing

**REQUIREMENT:** Use **Canadian English** in UI strings, comments, commit messages, pull request text and documentation: `colour`, `centre`, `behaviour`, `cancelled`, `licence` (noun) and `license` (verb), and `-ize` endings such as `customize`. Keep American spellings where an API, crate, CSS property or protocol requires them (`color`, `background-color`).

- Use a real em dash (`—`) in prose, never `--`. A command-line flag such as `--check` is not prose.
- Sentence case in the UI and in headings. Title Case for window titles.
- Write tight. No padding, no restating the heading.

## Markdown formatting

**REQUIREMENT:** Do not hard-wrap markdown prose. Write each paragraph or bullet as one line and let the renderer reflow it. This applies to `README.md`, `SPEC.md`, `docs/` and pull request descriptions. Commit message bodies are the one exception: hard-wrap them at roughly 72 characters. Code comments wrap normally.

## Authoring voice

**REQUIREMENT:** Ship the result, not how it was arrived at. Write comments, identifiers, docs and pull request text as the author of the artifact, for the person who meets it later.

- No "this PR", reviewer names or commit hashes in comments or docs. State the fact or the reasoning directly.
- When a comment has been edited more than once, rewrite it as one clean explanation.
- Commit messages and a pull request's `## Test plan` are the exceptions: they are the right place to record why a change happened and how it was checked.

## Commit messages

**Format:** Conventional Commits (`feat`, `fix`, `docs`, `test`, `ci`, `build`, `chore`, `refactor`, `perf`, `style`), with an optional scope.

- The body explains what and why, not how. Use markdown with **bold labels** and no headings. Hard-wrap.
- Backtick every code-level reference (identifiers, paths, config keys, flags, crate names). User-facing strings use quotes.
- End with a `Co-Authored-By:` trailer for the model that wrote the change.
- Write the message to a file with a single-quoted heredoc and commit with `git commit -F <file>`, so backticks and `$()` are not expanded. Check the result with `git log -1 --pretty=fuller`.

## Pull requests

- **Title:** capitalized, imperative, about 70 characters, no Conventional Commit prefix, outcome-focused.
- **Body:** `## Summary` with flat bullets that open with a **bold lead-in**, then `## Test plan` with `- [x]` or `- [ ]` items naming the commands run. Finish with what was not verified.
- **Labels:** one of `enhancement`, `bug`, `documentation`, `testing`, `ci`, `build`, `chore`, plus scope labels where useful.
- Fix a bug with a test that fails before the fix, and state exactly what was and was not run.

## Git workflow

- `main` is the default branch. Work on topic branches (`feat/`, `fix/issue-<n>-…`, `docs/`, `chore/`, `ci/`, `build/`). Never commit to `main`.
- **Merge commits only.** No squash and no rebase merges. Branches are deleted on merge.
- **Never** push, tag, publish or dispatch workflows unless asked.
- **Never** run `git add -A` or `git commit -a`, because checkouts may be shared. Stage explicit paths.
- Prefer the `gh` CLI for GitHub work.
- Planning files such as `PLAN.md` stay out of git.

## Local tooling

- **Editor settings:** `.editorconfig` is authoritative: tabs everywhere except YAML, which uses spaces.
- **Rust**, if the project uses it, is formatted with rustfmt using hard tabs (`rustfmt.toml`). Strictness comes from CI: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` and the test suite.
- **CI** has one job per check, for the root workspace and for `apps/platen`. The app's jobs, the packages and the release check Lintel out beside the repository, at the commit in `.github/lintel.rev` (PLT-451): to move to a newer Lintel, replace that one hash in the pull request that adopts it. `make e2e` runs headless in CI too (PLT-453).
- **Releases** are the owner's act: `.github/workflows/release.yml` starts on a pushed `v*` tag or a dispatch, which is a dry run unless `dry_run` is turned off, and publishes a GitHub Release with the AppImage, the `.deb` and `SHA256SUMS` (`-rc.N` is a pre-release). **Agents never push a tag or dispatch it with `dry_run` off** (PLT-450). The steps are in `docs/release.md`. Actions cannot be run locally: check workflows with `actionlint`, and report that they were not run.
- **Shared CI images** come from [`liminal-hq/.github`](https://github.com/liminal-hq/.github) (`ci-rust`, `ci-web`, `tauri-ci-desktop` and others). Pick the leanest tier that fits and pin it by digest. A project image belongs here only when no shared tier covers it.
- **Dependabot** is off. Add `.github/dependabot.yml` only when the project opts in (see `docs/new-project.md`).

- **Toolchain:** Rust 1.98.0, the same release as Lintel, pinned in `rust-toolchain.toml` with rustfmt and clippy. Edition 2024. Workspace lints forbid `unsafe` everywhere except `platen-sane` (`deny`, with an allow at its FFI module) and warn on missing docs.
- **The single local gate:** `make validate` runs `cargo fmt --all -- --check`, clippy with `-D warnings` (each also inside `apps/platen`, `fmt-app` and `clippy-app`), `cargo nextest run` (capped at 4 GB of address space and five minutes), `scripts/check-headers.sh`, `cargo deny check licenses bans sources` and markdownlint in Docker. Each check is also its own `make` target and its own CI job. `make actionlint` and `make banner` are separate. It needs `cargo-nextest`, `cargo-deny` and Docker.
- **Workspaces:** the root workspace holds the five library crates and is what CI builds. `apps/platen` is a workspace of its own, excluded from the root (PLT-3).
- **Dependencies:** none beyond `serde` and `thiserror` without a reason recorded in `docs/decisions.md`, and a licence inside `deny.toml`. Build output stays in `target/`.

## Licence headers

Every source, script, YAML, TOML and SVG file starts with a one-line summary, a blank comment line and the copyright block:

```rust
// One-line summary of the file.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT
```

Use `#` comments for shell, YAML, TOML and Dockerfiles, and an XML comment for SVG and `.ui` files. Markdown, JSON and lockfiles don't need one. `scripts/check-headers.sh` enforces it. The project is licensed `Apache-2.0 OR MIT`.

## Architecture rules

The rules from [docs/architecture.md](docs/architecture.md), "Rules that keep it honest":

- **Core first.** `platen-core`, `platen-imaging` and `platen-output` have no UI and no scanner dependency.
- **One trait, many backends.** Only `platen-sane` names a SANE type; everything else sees `platen-backend`'s traits. The mock backend is a first-class backend.
- **Capabilities are discovered, never assumed.** No resolution, source or area is hard-coded outside the mock's fixtures.
- **Text is `UiText`.** Every visible string comes from the catalogue; the reference tool's name and artwork never appear in the app.
- **`unsafe` lives in `platen-sane` only.** Every other crate forbids it.
- **No Python, no OpenCV.** Imaging is plain Rust (PLT-15).
- **Lintel is read-only from here.** A missing widget is built app-local and listed in `docs/lintel-gaps.md`.
- **No scan without being asked.** No test moves a real scanner by default.
- **SPEC first.** A change to behaviour, interfaces, settings or defaults updates `SPEC.md` in the same change.

## Testing

- `bash scripts/check-headers.sh` — SPDX headers
- `bash scripts/check-banner.sh` — hero banner rules and text fit (needs `xmllint`, `rsvg-convert`, `python3` and Chromium; `--shots DIR` writes frames to look at)
- `docker run --rm -v "$PWD:/workdir" davidanson/markdownlint-cli2:v0.17.2 "**/*.md"` — markdown
- `docker run --rm -v "$PWD:/mnt" -w /mnt koalaman/shellcheck:stable scripts/*.sh` — shell scripts
- `docker run --rm -v "$PWD:/repo" -w /repo rhysd/actionlint` — workflows
- `python3 -I -m unittest discover -s scripts -p 'test_*.py'` — the release plan's tests (the `Release plan` CI job)

State exactly what was and was not run when reporting results.

## Documentation

- **Where things are.** `docs/release.md` (how a release is cut), `docs/decisions.md` (numbered `PLT-n`, one line each with why), `docs/owner-decisions.md` (calls that are the owner's, each with the default taken), `docs/progress.md` (phase log, newest first), `docs/work-packages.md` (the packages, `WP-PLT-n`, and who owns which files), and one document per topic: `ui.md`, `architecture.md`, `scanner-capabilities.md`, `lintel-gaps.md`, `house-style.md`, `research.md`. A fresh agent can resume from these alone.
- Update `SPEC.md` when behaviour changes, and add or amend a `docs/decisions.md` entry when a decision is made. A change that alters behaviour without touching the doc that describes it is incomplete.
- `README.md` is for people who want to use or understand the project: short, scannable, no padding. Keep architecture and history out of it, and keep the `> **Status:**` line honest.
- `CLAUDE.md` is a summary of this file. Keep them in sync.

## Repository layout

```text
README.md SPEC.md AGENTS.md CLAUDE.md LICENSE-APACHE LICENSE-MIT
.editorconfig .markdownlint.jsonc .gitignore rustfmt.toml
Cargo.toml Cargo.lock rust-toolchain.toml deny.toml Makefile
.config/       cargo-nextest profiles
crates/        platen-core, platen-backend, platen-sane, platen-imaging, platen-output
apps/platen/   the app, a workspace of its own (WP-PLT-3); needs Lintel in `../lintel`
packaging/     desktop entry, AppStream, AppImage, .deb and Arch package scripts
assets/        hero banner
docs/          decisions and project notes
scripts/       header check, banner check and its Chromium text-fit harness, e2e runner, release plan and its tests
.github/       CI, packages, release and test-results workflows, the Lintel pin (`lintel.rev`) and its checkout action, issue and pull request templates, release notes configuration
```
