# Platen app packaging

The desktop entry, the AppStream file and the AppImage script. [docs/packaging.md](../../docs/packaging.md) says how to build each package and what has and has not been checked.

- `hq.liminal.Platen.desktop` — the launcher entry. The icon is named by the app id, and `StartupWMClass` carries the same id the window sets (`APP_ID` in `apps/platen/src/main.rs`), so a Wayland or X11 shell matches the window to this file and its icon.
- `hq.liminal.Platen.metainfo.xml` — the AppStream data. Its `<release>` entry must match the version in `apps/platen/Cargo.toml`; `check-version.sh` stops a build when it does not. The screenshot addresses are placeholders until the repository is published.
- `install-files.sh` — lays the binary, the entry, the AppStream file, the icons and the licences out as an installed tree. The `.deb` and the Arch package both use it, so they cannot drift apart.
- `check-version.sh` — prints the version and checks it against the AppStream file.
- `build-appimage.sh` — `bash packaging/app/build-appimage.sh OUTDIR [BINARY]`, about 25 MB, no libsane.
