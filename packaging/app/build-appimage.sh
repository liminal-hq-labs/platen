#!/usr/bin/env bash
# Builds the Platen AppImage from the release binary, inside the pinned Arch container Liminal HQ uses for AppImages.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
#   bash packaging/app/build-appimage.sh OUTDIR [BINARY]
#
# BINARY is a release build of the app without the `drive` feature. When it is left out, the script builds one on the host in
# `apps/platen` (`cargo build --release`; it needs the Rust toolchain in `rust-toolchain.toml` and a Lintel clone beside this
# repository, as the app's path dependencies say). The version comes from `apps/platen/Cargo.toml`. Writes
# OUTDIR/Platen-VERSION-x86_64.AppImage and its SHA-256 beside it. Needs Docker (it pulls the container) and network access.
#
# The container and the setup are what liminal-hq/.github's `package-arch-appimage.yml` uses: the same image digest, and the
# steps of the `pkgforge-dev/anylinux-setup-action` commit repeated as they are written there (the packages, then `quick-sharun`
# and its two sister scripts). `quick-sharun` is fetched from pkgforge's `main`, as the action does, so only the image and the
# setup commit are pinned.
#
# What the image holds: the binary, the C library and the libraries it links, the windowing libraries the toolkit opens at
# run time, and the Vulkan loader with Mesa's drivers, which `quick-sharun` adds when it sees the binary open them (the app
# draws on the GPU when an adapter works and on the CPU otherwise). It holds no libsane and no scanner backend (PLT-5):
# scanners need the system's SANE configuration, udev rules and vendor backends. Without SANE on the host the app starts
# with demo scanners and says so.

set -euo pipefail

# The pinned image: the digest in liminal-hq/.github's package-arch-appimage.yml. Bump it there first, then here.
image="ghcr.io/pkgforge-dev/archlinux@sha256:f6fc7e14b0612a355d7ab50efb3cc40010ba28e4766860bd238d313b308f190b"
# pkgforge-dev/anylinux-setup-action v1, the commit the shared workflow pins.
setup_commit="8872fabe63f9a00b35e25b2f46da62a05afc9a7d"
tools_url="https://raw.githubusercontent.com/pkgforge-dev/Anylinux-AppImages/refs/heads/main/useful-tools"
tools=/usr/local/bin
appid="hq.liminal.Platen"

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

log() {
	printf '\033[1;36m==> %s\033[0m\n' "$1" >&2
}

# Inside the container: everything from the setup to the tested AppImage. The repository is mounted read-only at /repo.
inside() {
	local version="$1" binary="$2" out="$3"
	log "Installing the AnyLinux tools (what the setup action at ${setup_commit:0:12} runs)"
	pacman -Syu --noconfirm curl wget >&2
	pacman-key --init >&2
	pacman -Syy --noconfirm archlinux-keyring >&2
	pacman -Syu --noconfirm base-devel git libx11 libxrandr libxss pulseaudio pulseaudio-alsa xorg-server-xvfb zsync >&2
	mkdir -p "$tools"
	local tool
	for tool in quick-sharun get-debloated-pkgs make-aur-package; do
		wget --retry-connrefused --tries=30 -q -O "$tools/$tool" "$tools_url/$tool.sh"
		chmod +x "$tools/$tool"
	done
	sha256sum "$tools"/* >&2
	pacman -S --noconfirm --needed patchelf >&2
	# -S --needed, never a second -Syu: it knocks patchelf out of the container (see the shared workflow's notes).
	pacman -S --noconfirm --needed libxcursor libxi libxkbcommon libxkbcommon-x11 libxcb libxrandr wayland >&2
	get-debloated-pkgs --add-mesa --prefer-nano >&2

	log "Assembling the AppDir from the binary"
	local work=/tmp/platen-appimage app
	rm -rf "$work"
	mkdir -p "$work"
	app="$work/AppDir"
	mkdir -p "$app/bin" "$app/share/metainfo"
	install -m 755 "$binary" "$app/bin/platen"
	install -m 644 "/repo/packaging/app/$appid.metainfo.xml" "$app/share/metainfo/$appid.metainfo.xml"
	install -m 644 "/repo/packaging/app/$appid.desktop" "$work/$appid.desktop"
	install -m 644 /repo/assets/icon/png/256.png "$work/$appid.png"

	cd "$work"
	# quick-sharun maps /usr paths to random names under /tmp and writes them into the binaries; fixed names, derived from the
	# version, keep the files the same on every run and still differ between versions.
	local id
	id="$(printf '%s' "$version" | sha256sum | tr -dc '[:lower:]' | head -c 11)"
	export _tmp_bin="${id:0:3}" _tmp_lib="${id:3:3}" _tmp_share="${id:6:5}"
	export APPDIR="$app" OUTPATH="$work/dist" VERSION="$version" MAIN_BIN=platen
	export DESKTOP="$work/$appid.desktop" ICON="$work/$appid.png"
	# The windowing libraries are loaded at run time (winit uses dlopen), so ldd cannot see them: they are passed by name.
	local lib libs=()
	for lib in libX11.so.6 libX11-xcb.so.1 libXcursor.so.1 libXi.so.6 libXrandr.so.2 libxcb.so.1 libxkbcommon.so.0 \
		libxkbcommon-x11.so.0 libwayland-client.so.0 libwayland-cursor.so.0; do
		libs+=("/usr/lib/$lib")
	done
	log "Deploying the libraries with quick-sharun"
	quick-sharun "$app/bin/platen" "${libs[@]}" >&2
	log "Building the AppImage"
	quick-sharun --make-appimage >&2
	local built
	built="$(find "$work/dist" -maxdepth 1 -name '*.AppImage' | head -1)"
	[ -n "$built" ] || {
		echo "build-appimage.sh: quick-sharun made no AppImage" >&2
		exit 1
	}
	log "Testing the AppImage"
	quick-sharun --test "$built" >&2
	install -m 755 "$built" "$out/Platen-${version}-x86_64.AppImage"
	if [ -n "${HOST_UID:-}" ]; then
		chown "$HOST_UID:${HOST_GID:-$HOST_UID}" "$out/Platen-${version}-x86_64.AppImage"
	fi
}

if [ "${1:-}" = "--inside" ]; then
	shift
	inside "$@"
	exit 0
fi

if [ "$#" -lt 1 ] || [ "$#" -gt 2 ]; then
	echo "usage: build-appimage.sh OUTDIR [BINARY]" >&2
	exit 2
fi
command -v docker >/dev/null || {
	echo "build-appimage.sh: Docker is needed" >&2
	exit 1
}
root="$(cd "$here/../.." && pwd)"
version="$(bash "$here/check-version.sh")"
mkdir -p "$1"
outdir="$(cd "$1" && pwd)"

if [ -n "${2:-}" ]; then
	binary="$(cd "$(dirname "$2")" && pwd)/$(basename "$2")"
else
	log "Building the release binary (no drive feature)"
	(cd "$root/apps/platen" && CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 cargo build --release --locked)
	binary="$root/apps/platen/target/release/platen"
fi
[ -x "$binary" ] || {
	echo "build-appimage.sh: $binary is not an executable file" >&2
	exit 1
}

log "Pulling $image"
docker pull "$image" >&2

# The repository and the binary go in read-only; only OUTDIR is writable. The container is removed when it exits.
log "Running the build in the container"
docker run --rm \
	-e "HOST_UID=$(id -u)" -e "HOST_GID=$(id -g)" \
	-e "SOURCE_DATE_EPOCH=${SOURCE_DATE_EPOCH:-$(git -C "$root" log -1 --format=%ct 2>/dev/null || echo 1)}" \
	-v "$root:/repo:ro" -v "$binary:/in/platen:ro" -v "$outdir:/out" \
	"$image" bash /repo/packaging/app/build-appimage.sh --inside "$version" /in/platen /out

appimage="$outdir/Platen-${version}-x86_64.AppImage"
(cd "$outdir" && sha256sum "$(basename "$appimage")" >"$(basename "$appimage").sha256")
echo "built $appimage ($(wc -c <"$appimage") bytes)"
cat "$appimage.sha256"
