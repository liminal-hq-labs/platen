# Packaging

How Platen is packaged, how to build each package, and what has been checked. Three packages exist: an AppImage, a Debian `.deb` and an Arch `PKGBUILD`. There is no Flatpak (SANE access from a sandbox is a project of its own, and no Liminal HQ product ships one). Nothing here is published or tagged; no workflow has been dispatched, and [release.md](release.md) says how a release is cut.

The app id is `hq.liminal.Platen` everywhere: the window's Wayland `app_id` and X11 class, the desktop file's name, the AppStream id and the icon name (owner decision 2). The version is the one in `apps/platen/Cargo.toml`; the AppStream `<release>` entry must carry the same one, and every build script stops when it does not.

## What goes in a package

The same files, laid out by `packaging/app/install-files.sh`:

| File | Where |
|---|---|
| The release binary `platen`, built without the `drive` feature | `/usr/bin/platen` |
| `packaging/app/hq.liminal.Platen.desktop` | `/usr/share/applications/` |
| `packaging/app/hq.liminal.Platen.metainfo.xml` | `/usr/share/metainfo/` |
| Icons: 16, 22, 24, 32, 48, 64, 128, 256 and 512 px, the scalable master and the symbolic icon, all named `hq.liminal.Platen` | `/usr/share/icons/hicolor/` |
| `LICENSE-APACHE` and `LICENSE-MIT` | `/usr/share/licenses/platen/` (Arch), `/usr/share/doc/platen/` (Debian) |

The icon rasters come from `bash scripts/render-icons.sh` (the SVG masters in `assets/icon/`); the script is deterministic, so a rebuild that changes a PNG means the SVG changed.

**SANE is never bundled** (PLT-5). Scanners need the system's SANE configuration, its udev rules and the vendor and `sane-airscan` backends. Platen opens `libsane.so.1` at run time. Without it the default `--backend auto` starts with demo scanners and says so in the status bar and on standard error; `--backend sane` shows the "Scanning support is not installed." panel (PLT-190).

**Why the packages are built from a Lintel clone.** The app reaches Lintel by a path three folders above `apps/platen`, so every build needs a Lintel checkout beside this repository (`../lintel` from the repository root). CI and the release check Lintel out there at the commit in `.github/lintel.rev` (PLT-451) and build both packages from source.

## The AppImage

```sh
bash packaging/app/build-appimage.sh OUTDIR [BINARY]
```

With no `BINARY` it runs `cargo build --release --locked` in `apps/platen` on the host first. It then pulls the pinned Arch container of `liminal-hq/.github`'s `package-arch-appimage.yml` and builds inside it with `quick-sharun`, as Remix Builder's script does. Needs Docker and the network; installs nothing on the host. Writes `OUTDIR/Platen-VERSION-x86_64.AppImage` and its `.sha256`.

The image carries its own C library, the windowing libraries the toolkit opens at run time and Mesa's Vulkan drivers (added automatically because the binary opens the Vulkan loader). It holds no libsane. Under the 30 MB budget at about 25.5 MB. Run it with `APPIMAGE_EXTRACT_AND_RUN=1` where FUSE is missing.

## The Debian package

```sh
bash packaging/deb/build-deb.sh OUTDIR [--binary PATH]
```

Builds the image `platen-pkg-deb` (Debian stable, currently `trixie`, with the toolchain from `rust-toolchain.toml`), compiles the release binary inside it, assembles the package tree, builds `OUTDIR/platen_VERSION-1_amd64.deb` with `dpkg-deb`, and runs `lintian` on it (every tag, pedantic; the report is `OUTDIR/lintian.txt`). The binary is built in the container because a binary built on a rolling distribution needs a newer C library than Debian stable has (the Arch-built one asks for glibc 2.44; trixie has 2.41). It also leaves the binary beside the package as `platen-VERSION-debian-trixie-x86_64`.

The package, and why:

- **Depends** on what `dpkg-shlibdeps` finds for the binary (`libc6`, `libgcc-s1`) and on the windowing libraries the toolkit opens at run time and no tool can see: `libx11-6`, `libxcursor1`, `libxi6`, `libxkbcommon0`, `libxkbcommon-x11-0`, `libxrandr2`, `libwayland-client0`, `libwayland-cursor0`.
- **Recommends** `libsane1` and `sane-airscan`. Platen runs without SANE (demo scanners), so SANE is not a hard dependency, but it is the point of the program: Recommends installs it by default and lets a person decline. `libsane1` brings the udev rules (through `libsane-common`); `sane-airscan` finds driverless network scanners.
- **Suggests** `mesa-vulkan-drivers`: the window draws on the GPU when an adapter works and on the CPU otherwise.
- `cargo-deb` is not used. It would need its metadata in `apps/platen/Cargo.toml`, and a plain `dpkg-deb` tree keeps the Debian packaging beside the other packaging.
- The package has a man page (`platen.1`), a `changelog.Debian.gz` and a DEP-5 `copyright`.

## The Arch package

```sh
bash packaging/arch/fill-pkgbuild.sh PLATEN_URL LINTEL_URL LINTEL_REF [OUTDIR] && (cd OUTDIR && makepkg -s)
```

`packaging/arch/PKGBUILD.in` builds from the tagged source tarball plus a tarball of Lintel at the commit Platen was tested with; `prepare()` names it `lintel` so the path dependency resolves. `depends` are `sane` (the program's reason to exist) and the C and windowing libraries; `sane-airscan` and `vulkan-icd-loader` are optional. The `PLATEN_URL` and `LINTEL_URL` can be `file://` addresses for a local build. Nothing is published to the AUR.

## The workflow

`.github/workflows/packages.yml` has a `deb` job and an `appimage` job. The first runs `build-deb.sh` (release binary compiled in the Debian stable container, lintian must exit 0) and uploads the package and the binary; the second packs that binary with `build-appimage.sh`. Dispatched by hand it leaves seven-day artefacts and never a release; `release.yml` calls it and attaches the files to a GitHub Release ([release.md](release.md), PLT-455). It replaces the earlier `appimage.yml`, which took a binary made elsewhere (PLT-330).

## `make package`

`make package` builds both into `dist/packages` (git-ignored). It is not part of `make validate`.

## What was checked and what was not

See the evidence README in `~/Documents/Liminal HQ/Platen/WP-PLT-22/` for the exact output of each check. In short, checked: the hero (`scripts/check-banner.sh` with frames), the icon sizes on light and dark, `desktop-file-validate`, `appstreamcli validate --pedantic`, `shellcheck`, `actionlint`, the AppImage starting in a Debian container with no SANE (both the demo scanners and the "Scanning support is not installed." panel), `lintian` on the `.deb`, the `.deb` installing in a clean Debian container with its dependencies, and the release binary holding no drive-interface strings.

Not checked: any package on a real desktop (no launcher, no icon in a shell, no Wayland session); any package with a real scanner or with SANE installed; the AppImage on a host with FUSE; the `.deb` on Ubuntu or older Debian releases; the screenshot addresses in the AppStream file (placeholders: the repository is not published, so `appstreamcli validate` runs with `--no-net`); third-party licence notices for the Rust crates and fonts linked into the binary (the About window's Third-party tab is where those live; the packages ship only Platen's own licences); reproducibility of the AppImage bytes.
