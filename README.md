# Platen

<p align="center"><img src="assets/hero.svg" alt="Platen — A scanning app for Linux in the spirit of Epson Scan, built on Lintel" width="100%"></p>

<p align="center">
  <a href="https://github.com/liminal-hq-labs/platen/actions/workflows/ci.yml"><img src="https://github.com/liminal-hq-labs/platen/actions/workflows/ci.yml/badge.svg" alt="CI status"></a>
  <img src="https://img.shields.io/badge/status-experimental-a3e635" alt="Status: experimental">
  <img src="https://img.shields.io/badge/licence-Apache--2.0%20OR%20MIT-3fb950" alt="Licence: Apache-2.0 OR MIT">
</p>

A scanning app for Linux in the spirit of Epson Scan, built on Lintel.

Platen puts the scanner's settings right beside a preview of the glass. It finds the photos or pages you laid down, lets you adjust each selection, and saves every one as its own file, named and filed the way you chose. It is meant to work with any scanner SANE can drive — USB, network or multifunction — and to show only the controls your scanner really has.

> **Status:** experimental, and nothing is built yet. The repository holds the plan: the specification, the UI design, the architecture and the work packages. There is no code to run and there are no releases.

## What it's for

- **A stack of old prints.** Lay several on the glass, preview once, and get one straightened file per photo.
- **A page to send.** Scan from the glass or the feeder to a PDF, into the folder for that job.
- **A careful scan.** Pick the resolution, bit depth, exact area and format, and see the output size before you commit.
- **A network printer-scanner with no vendor software.** If SANE sees it, Platen lists it, with the options it reports.
- **A scanner that is off, busy or jammed.** Be told what happened and what to do, in plain words.

## Install and run

Packages are built by script from a checkout, and a release attaches the AppImage and the `.deb` once one is cut (none is published yet). [docs/packaging.md](docs/packaging.md) has the steps for each and [docs/release.md](docs/release.md) says how a release is made.

- **AppImage:** `bash packaging/app/build-appimage.sh dist`, then run `dist/Platen-VERSION-x86_64.AppImage`.
- **Debian and Ubuntu:** `bash packaging/deb/build-deb.sh dist`, then `sudo apt install ./dist/platen_VERSION-1_amd64.deb`.
- **Arch:** `packaging/arch/PKGBUILD.in` builds from a tagged source tarball.

Platen needs SANE (`sane` on Arch, `libsane1` on Debian, and `sane-airscan` for driverless network scanners) from your distribution to reach real scanners. Without it, Platen starts with demo scanners and says so.

## Documentation

- [SPEC.md](SPEC.md) — behaviour and interfaces
- [docs/ui.md](docs/ui.md) — the window, every control and state, with wireframes
- [docs/architecture.md](docs/architecture.md) — crates, threads, errors and testing
- [docs/scanner-capabilities.md](docs/scanner-capabilities.md) — how a scanner's report becomes the settings you see
- [docs/release.md](docs/release.md) — how a release is cut
- [docs/work-packages.md](docs/work-packages.md) — the build plan, and [docs/progress.md](docs/progress.md) — where it stands
- [docs/research.md](docs/research.md), [docs/house-style.md](docs/house-style.md), [docs/lintel-gaps.md](docs/lintel-gaps.md) — what the plan rests on
- [docs/decisions.md](docs/decisions.md) and [docs/owner-decisions.md](docs/owner-decisions.md) — decisions and why
- [AGENTS.md](AGENTS.md) — contributor and agent rules

## Contributing

Issues and pull requests are welcome. The house rules are in [AGENTS.md](AGENTS.md); run the checks it lists before opening a pull request.

## Part of Liminal HQ Labs

Platen is a [Liminal HQ Labs](https://github.com/liminal-hq-labs) experiment. Experiments from Liminal HQ — early, rough and open. If it proves itself, it [graduates](https://github.com/liminal-hq-labs/.github/blob/main/docs/labs-charter.md#graduation) to [Liminal HQ](https://github.com/liminal-hq).

## Licence

Licensed under either of the [Apache License, Version 2.0](LICENSE-APACHE) or the [MIT licence](LICENSE-MIT), at your option.
