#!/usr/bin/env bash
# Builds the Platen .deb in a Debian stable container (Docker), builds the release binary there too unless one is given,
# and checks the package with lintian. Nothing is installed on the host.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
#   bash packaging/deb/build-deb.sh OUTDIR [--binary PATH]
#
# Without --binary the script compiles `apps/platen` inside the container (a Lintel clone must sit beside this repository, as
# the app's path dependencies say), so the binary links the container's C library, the oldest the package supports. A binary
# built on another distribution would need a newer C library than Debian stable has: pass one with --binary only when it was
# built on a system with a C library no newer than Debian stable's. The version comes from `apps/platen/Cargo.toml`.
# Writes OUTDIR/platen_VERSION-1_amd64.deb, its SHA-256 and the lintian report beside it; a build from source also leaves the
# binary it made as OUTDIR/platen-VERSION-debian-trixie-x86_64, which `build-appimage.sh` and the workflow can reuse.
#
# Docker images made here are tagged `platen-pkg-deb`; remove one with `docker rmi platen-pkg-deb`.
# Cargo's download cache is kept in ~/.cache/platen-pkg (set PLATEN_PKG_CACHE to move it); the compiled output goes in
# `apps/platen/target/deb-build`, which `cargo clean` removes.

set -euo pipefail

tag="platen-pkg-deb"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../.." && pwd)"

log() {
	printf '\033[1;36m==> %s\033[0m\n' "$1" >&2
}

# Inside the container, as the host user: compile the release binary.
inside_build() {
	cd /work/platen/apps/platen
	export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
	cargo build --release --locked
	install -m 755 /target/release/platen /out/platen
}

# Inside the container, as the host user: lay the files out, write the control data, build and check the package.
inside_pack() {
	local version="$1" binary="$2" out="$3"
	local pkg="/tmp/pkg/platen_${version}-1_amd64" root=/work/platen
	rm -rf /tmp/pkg
	mkdir -p "$pkg/DEBIAN"
	bash "$root/packaging/app/install-files.sh" "$binary" "$pkg" /usr
	# The release profile already strips symbols; this drops the compiler's comment and note sections too (lintian).
	strip --remove-section=.comment --remove-section=.note "$pkg/usr/bin/platen"
	# Debian keeps licence texts under share/doc, with a `copyright` file that names them.
	mkdir -p "$pkg/usr/share/doc/platen"
	mv "$pkg/usr/share/licenses/platen/"* "$pkg/usr/share/doc/platen/"
	rmdir "$pkg/usr/share/licenses/platen" "$pkg/usr/share/licenses"
	install -m 644 "$here/copyright" "$pkg/usr/share/doc/platen/copyright"
	printf 'platen (%s-1) unstable; urgency=low\n\n  * Packaged from the upstream release.\n\n -- Liminal HQ <noreply@users.noreply.github.com>  %s\n' \
		"$version" "$(date -R -d "@${SOURCE_DATE_EPOCH:-1}")" | gzip -9n >"$pkg/usr/share/doc/platen/changelog.Debian.gz"
	mkdir -p "$pkg/usr/share/man/man1"
	sed "s/@VERSION@/$version/" "$here/platen.1" | gzip -9n >"$pkg/usr/share/man/man1/platen.1.gz"
	# The shared-library dependencies of the binary itself, as dpkg works them out.
	local shlibs
	mkdir -p /tmp/shlibs/debian
	printf 'Source: platen\n\nPackage: platen\nArchitecture: amd64\n' >/tmp/shlibs/debian/control
	shlibs="$(cd /tmp/shlibs && dpkg-shlibdeps -O -e"$pkg/usr/bin/platen" 2>/dev/null | sed 's/^shlibs:Depends=//')"
	local size
	size="$(du -sk --exclude=DEBIAN "$pkg" | cut -f1)"
	cat >"$pkg/DEBIAN/control" <<CONTROL
Package: platen
Version: ${version}-1
Architecture: amd64
Maintainer: Liminal HQ <noreply@users.noreply.github.com>
Installed-Size: ${size}
Depends: ${shlibs}, libx11-6, libxcursor1, libxi6, libxkbcommon-x11-0, libxkbcommon0, libxrandr2, libwayland-client0, libwayland-cursor0
Recommends: libsane1, sane-airscan
Suggests: mesa-vulkan-drivers
Section: graphics
Priority: optional
Homepage: https://github.com/liminal-hq-labs/platen
Description: scan photos and documents with any scanner SANE can drive
 Platen puts the scanner's settings beside a preview of the glass. It finds
 the photos or pages you laid down, lets you adjust each selection and saves
 every one as its own file, named and filed the way you chose.
 .
 It reaches scanners through SANE, which it loads at run time: install
 libsane1, and sane-airscan for driverless network scanners. Without SANE
 it starts with demo scanners and says so. Platen is experimental.
CONTROL
	find "$pkg" -type d -exec chmod 755 {} +
	(cd "$pkg" && find usr -type f -exec md5sum {} + | sort -k2 >DEBIAN/md5sums)
	chmod 644 "$pkg/DEBIAN/md5sums"
	fakeroot dpkg-deb --root-owner-group --build "$pkg" "$out/platen_${version}-1_amd64.deb" >&2
	log "lintian"
	# Every tag, informational ones included; the exit status is kept so the caller sees it.
	local status=0
	lintian --display-info --info --pedantic "$out/platen_${version}-1_amd64.deb" >"$out/lintian.txt" 2>&1 || status=$?
	cat "$out/lintian.txt" >&2
	echo "lintian exit status: $status" | tee -a "$out/lintian.txt" >&2
}

case "${1:-}" in
--inside-build)
	inside_build
	exit 0
	;;
--inside-pack)
	shift
	inside_pack "$@"
	exit 0
	;;
esac

if [ "$#" -lt 1 ]; then
	echo "usage: build-deb.sh OUTDIR [--binary PATH]" >&2
	exit 2
fi
command -v docker >/dev/null || {
	echo "build-deb.sh: Docker is needed" >&2
	exit 1
}
mkdir -p "$1"
outdir="$(cd "$1" && pwd)"
shift
binary=""
while [ "$#" -gt 0 ]; do
	case "$1" in
	--binary)
		binary="$(cd "$(dirname "$2")" && pwd)/$(basename "$2")"
		shift
		;;
	*)
		echo "build-deb.sh: unknown argument $1" >&2
		exit 2
		;;
	esac
	shift
done
version="$(bash "$root/packaging/app/check-version.sh")"
rust_version="$(sed -n 's/^channel = "\(.*\)"$/\1/p' "$root/rust-toolchain.toml")"
cache="${PLATEN_PKG_CACHE:-$HOME/.cache/platen-pkg}"
mkdir -p "$cache/cargo" "$cache/stage"
user=(--user "$(id -u):$(id -g)" -e HOME=/tmp/home)

log "Building the image $tag (Debian stable, Rust $rust_version)"
docker build --quiet --build-arg "RUST_VERSION=$rust_version" -t "$tag" "$here" >&2

stage="$(mktemp -d "$cache/stage/XXXXXX")"
trap 'rm -rf "$stage"' EXIT
if [ -z "$binary" ]; then
	lintel="$(readlink -f "$root/../lintel")"
	[ -d "$lintel/crates" ] || {
		echo "build-deb.sh: no Lintel clone at $root/../lintel" >&2
		exit 1
	}
	target="$root/apps/platen/target/deb-build"
	mkdir -p "$target"
	log "Compiling the release binary in the container"
	docker run --rm "${user[@]}" \
		-e RUSTUP_TOOLCHAIN="$rust_version" -e CARGO_HOME=/cache/cargo -e CARGO_TARGET_DIR=/target \
		-v "$root:/work/platen:ro" -v "$lintel:/work/lintel:ro" -v "$target:/target" -v "$cache/cargo:/cache/cargo" -v "$stage:/out" \
		-v "$here/build-deb.sh:/build-deb.sh:ro" "$tag" bash /build-deb.sh --inside-build
	binary="$stage/platen"
	install -m 755 "$binary" "$outdir/platen-${version}-debian-trixie-x86_64"
fi

log "Packing and checking the .deb"
docker run --rm "${user[@]}" -e "SOURCE_DATE_EPOCH=${SOURCE_DATE_EPOCH:-$(git -C "$root" log -1 --format=%ct 2>/dev/null || echo 1)}" \
	-v "$root:/work/platen:ro" -v "$binary:/in/platen:ro" -v "$outdir:/out" \
	"$tag" bash /work/platen/packaging/deb/build-deb.sh --inside-pack "$version" /in/platen /out

deb="$outdir/platen_${version}-1_amd64.deb"
(cd "$outdir" && sha256sum "$(basename "$deb")" >"$(basename "$deb").sha256")
echo "built $deb ($(wc -c <"$deb") bytes)"
