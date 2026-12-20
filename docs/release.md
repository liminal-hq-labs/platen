# Releasing

How a Platen release is cut. The owner starts it: agents never push a tag, and never dispatch the workflow with `dry_run` off. The tag is the owner's act and the only gate, and nothing waits for a second approval once it is pushed (PLT-450). The pipeline is [`.github/workflows/release.yml`](../.github/workflows/release.yml) and [`packages.yml`](../.github/workflows/packages.yml); why it is built that way is PLT-450 to PLT-459 in [decisions.md](decisions.md), and what the packages hold is in [packaging.md](packaging.md).

## Table of contents

- [What a release carries](#what-a-release-carries)
- [Where Lintel comes from](#where-lintel-comes-from)
- [Before you start](#before-you-start)
- [The order: dry run, candidate, final](#the-order-dry-run-candidate-final)
- [The changelog](#the-changelog)
- [What a dry run shows](#what-a-dry-run-shows)
- [Cutting a release](#cutting-a-release)
- [What the pipeline checks](#what-the-pipeline-checks)
- [What CI runs](#what-ci-runs)
- [Checked by the owner](#checked-by-the-owner)

## What a release carries

Three files, and GitHub's automatic source archives of the tag:

- `Platen-X.Y.Z-x86_64.AppImage`: the AppImage, about 25 MB, no libsane.
- `platen_X.Y.Z-1_amd64.deb`: the Debian package, built on Debian stable so it links the oldest C library it supports.
- `SHA256SUMS`: the sum of the other two, written after they were copied and checked again.

The file names carry the app's version (`0.1.0`), not the tag's. A candidate `v0.1.0-rc.1` builds the `0.1.0` packages; the suffix lives in the tag alone. The release body is `docs/releases/X.Y.Z.md`, which must exist and not be empty. A candidate uses `docs/releases/X.Y.Z-rc.N.md` when it exists and the notes of the release it leads to otherwise, and its body begins by saying it is a release candidate. Every body ends with a **`## Changelog`** section nobody writes (see below); a hand-written file with a Changelog heading is refused.

The Arch package is not attached (PLT-459): `packaging/arch/PKGBUILD.in` builds from the tagged source and a Lintel tarball, and its Lintel ref is the pin below.

## Where Lintel comes from

The app reaches Lintel by a path three folders above `apps/platen`. CI, the packages and the release therefore check this repository out into `platen/` and Lintel into `lintel/` beside it (the composite action [`.github/actions/lintel`](../.github/actions/lintel/action.yml)), so the path resolves as it does on a desktop. Lintel is taken at the commit in [`.github/lintel.rev`](../.github/lintel.rev): one full 40-character hash, with comment lines.

**To bump it:** make the app build and pass `make validate` and `make e2e` against the new Lintel locally, replace the hash in `.github/lintel.rev` with that commit of `liminal-hq-labs/lintel`, and commit it in the pull request that adopts that Lintel. The release plan refuses a pin that is not a full hash, and a hash that is not on Lintel's GitHub repository fails the Lintel checkout step. The pin must be a commit that is pushed: until Lintel's `main` holds the commit the app was built against, no job can pass.

## Before you start

1. `main` holds the commit to release and CI is green on that very commit. The release looks for a successful `CI` run there and refuses without one.
2. The version is `X.Y.Z` everywhere: `apps/platen/Cargo.toml` and the AppStream `<release version="X.Y.Z">` entry in `packaging/app/hq.liminal.Platen.metainfo.xml`. Check it, the notes and the pin with `python3 -I scripts/release-plan.py vX.Y.Z-rc.1` (add `--dry-run` to list every disagreement instead of stopping at the first).
3. `docs/releases/X.Y.Z.md` is written, and says only what is in the build.
4. `.github/lintel.rev` names the Lintel commit the app was tested with, and that commit is pushed.
5. The [owner checks](#checked-by-the-owner) you want before a final release are done from the candidate's packages.

## The order: dry run, candidate, final

1. **Dry run.** Dispatch **Actions → Release → Run workflow** from `main` with `dry_run` on (its default) and the version you intend. Nothing is tagged or published.
2. **Draft (optional).** Dispatch from `main` with `dry_run` off and `leave_draft` on. Everything is built and attached to a draft release you can open and check; it is not published and the tag name is not spent.
3. **Candidate.** Push `vX.Y.Z-rc.1`. It publishes as a GitHub **pre-release**: not the latest release, with a body that says it is a candidate. A problem is fixed on `main` and the next candidate is `-rc.2`. A tag is never moved.
4. **Final.** Push `vX.Y.Z`, or dispatch with `dry_run` off. It publishes as the latest release.

## The changelog

- **Previous tag.** `scripts/release-plan.py` prints `previous_tag`: the closest earlier release tag in version order, where a candidate sorts before its final. `v0.1.0-rc.2` follows `v0.1.0-rc.1`; `v0.1.0` follows the latest candidate; `v0.2.0-rc.1` follows `v0.1.0` or a later patch release. Other tags are ignored.
- **First release.** With no earlier tag the section says "First release: no earlier tag" and links the history.
- **What it lists.** The job **Generate the changelog** calls GitHub's `releases/generate-notes` for the tag, the previous tag and the commit. It lists merged pull requests grouped by label, as `.github/release.yml` says: Enhancements (`enhancement`), Fixes (`bug`), Documentation, Testing, CI and Build (`ci`, `build`, `chore`) and Other Changes; a pull request labelled `skip-changelog` or `internal` is left out. **A pull request that is not labelled falls under Other Changes, so label every pull request.** A commit pushed straight to `main` is not listed.
- The call only returns text, but GitHub asks for `contents: write` to make it, so that job has the permission and does nothing else.

## What a dry run shows

A dry run runs the same jobs as a release and stops before the publish job, which it skips. It never creates a tag or a release. On a branch other than `main` it is allowed, to try a change to the release itself, and warns that the commit is not on `main`. It leaves:

- **The job summaries.** The plan (tag, version, notes, previous tag, Lintel commit), the generated changelog, whether CI is green on the commit, and the assembled files with their sizes and SHA-256 sums.
- **The workflow artefacts** `packages-deb`, `packages-appimage` (what each package job built), `changelog` and `release-assets` (the exact files and body a publish would attach), kept 7 days.

A dry run reports missing notes, a version that is not the tag's, a bad pin and a commit without a green CI run as warnings, so the rest of the pipeline can be seen before they are fixed. A publish is refused for each.

**It proves** that both packages build from source against the pinned Lintel, that the `.deb` passes lintian with exit status 0, that the AppImage passes `quick-sharun`'s own test, and that the files that would be attached exist and match their `SHA256SUMS`. **It does not prove** that the publish step works (`gh release create` with the token, the tag creation, the pre-release flag), that the repository's settings and any tag ruleset allow it, or any of the [owner checks](#checked-by-the-owner). **Nothing here has run on GitHub yet.**

## Cutting a release

1. **Push the tag.** From an up-to-date `main`: `git tag -s vX.Y.Z -m "Platen vX.Y.Z"` and `git push origin vX.Y.Z` (or `vX.Y.Z-rc.N`). The run starts by itself. Or dispatch it with `dry_run` off from `main`; the tag is created on that commit when the release is published.
2. Open the run. **Check the release** fails fast on a tag that is not `vX.Y.Z` or `vX.Y.Z-rc.N`, a commit that is not on `main`, missing or empty notes, a version that is not the tag's, a bad Lintel pin, and a commit without a green CI run.
3. Wait for **Packages** (the `.deb` compiles the app in a container: allow the better part of an hour on a cold cache). Read the job summary of **Assemble the release files**: the files, sizes and sums.
4. **Publish the release** runs when the files are assembled. It is the only job that changes anything. To stop a run, cancel it in Actions before that job starts. It makes a **draft**, attaches every file, checks that the count matches and only then publishes, so a failed upload leaves an invisible draft and no tag name is spent; **Re-run failed jobs** reuses that draft. With `leave_draft` it stops at the finished draft. A tag that already has a published release is refused: a published release is never changed, and a fix is the next candidate.
5. Open the new release and check `sha256sum -c SHA256SUMS` against a download.

## What the pipeline checks

| Check | Where |
|---|---|
| Tag shape, notes file (no Changelog heading), previous tag, tag version equals `apps/platen/Cargo.toml` and the AppStream release entry, full-hash Lintel pin | `scripts/release-plan.py`, `packaging/app/check-version.sh` (tested in `scripts/test_release_plan.py`) |
| Commit is on `main` | **Check the release** |
| `CI` is green on the commit | **Check CI on the commit** |
| Release binary compiled in Debian stable, package built, lintian exit status 0 | `packages.yml`, `packaging/deb/build-deb.sh` |
| AppImage built from that same binary and run through `quick-sharun --test` | `packages.yml`, `packaging/app/build-appimage.sh` |
| Sums of both packages re-checked after download, lintian report clean, three files, `SHA256SUMS` written and checked | **Assemble the release files** |
| Changelog since the previous tag | **Generate the changelog** (`contents: write`, to call the generator only) |
| Draft, upload, count check, publish; a published tag is refused | **Publish the release** (`contents: write`, here only) |

## What CI runs

`ci.yml` runs on every pull request and push to `main`, one job per check: `Markdown lint`, `Licence headers`, `Hero banner`, `Format`, `Clippy`, `Tests` and `Licences` for the library crates; `Release plan` (the plan's tests); `Format (app)`, `Clippy (app)` and `Tests (app)` for `apps/platen`; and `End-to-end`. The app jobs check out Lintel at the pin. `End-to-end` builds `lintel-mcp` at the pin and runs `make e2e` headless on the host runner, with `libsane1` installed for the scenario that uses SANE's `test` device; the pictures upload when it fails. Under `CI` the app's latency budgets and frame-rate-dependent render counts are reported, not asserted (`PLATEN_BUDGETS=enforce` asserts them; PLT-461); a release build on a desktop still enforces them. `publish-test-results.yml` posts `rust-test-results` and `app-test-results` to the pull request.

## Checked by the owner

The pipeline does not gate these. Record them in the release notes.

- **A real scan on a real scanner**, and the packages on a real desktop under Wayland and X11 (launcher, icon, window).
- **The AppImage on a host with FUSE**, and the `.deb` on Ubuntu and older Debian releases.
- **Third-party licence notices** beyond the About window's Third-party tab: the packages ship only Platen's own licences.
- **The AppStream screenshot addresses**, which are placeholders.
