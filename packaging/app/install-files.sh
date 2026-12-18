#!/usr/bin/env bash
# Lays Platen's files out as an installed tree: one place that the .deb, the Arch package and the AppImage all use.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
#   bash packaging/app/install-files.sh BINARY DESTDIR [PREFIX]
#
# Installs the release binary, the desktop entry, the AppStream file, the icons (hicolor PNG sizes, the scalable master
# and the symbolic icon) and the licences under DESTDIR/PREFIX (PREFIX defaults to /usr). Licences go to
# share/licenses/platen, which a package may move (the .deb puts them in share/doc/platen).

set -euo pipefail

if [ "$#" -lt 2 ] || [ "$#" -gt 3 ]; then
	echo "usage: install-files.sh BINARY DESTDIR [PREFIX]" >&2
	exit 2
fi
binary="$1"
dest="$2"
prefix="${3:-/usr}"

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
appid="hq.liminal.Platen"
base="$dest$prefix"

[ -x "$binary" ] || {
	echo "install-files: $binary is not an executable file" >&2
	exit 1
}

install -Dm755 "$binary" "$base/bin/platen"
install -Dm644 "$root/packaging/app/$appid.desktop" "$base/share/applications/$appid.desktop"
install -Dm644 "$root/packaging/app/$appid.metainfo.xml" "$base/share/metainfo/$appid.metainfo.xml"

# The PNGs are rendered from the SVG masters by scripts/render-icons.sh. 20 px is not a hicolor size and is skipped.
for size in 16 22 24 32 48 64 128 256 512; do
	install -Dm644 "$root/assets/icon/png/$size.png" "$base/share/icons/hicolor/${size}x${size}/apps/$appid.png"
done
install -Dm644 "$root/assets/icon/icon.svg" "$base/share/icons/hicolor/scalable/apps/$appid.svg"
install -Dm644 "$root/assets/icon/icon-symbolic.svg" "$base/share/icons/hicolor/symbolic/apps/$appid-symbolic.svg"

install -Dm644 "$root/LICENSE-APACHE" "$base/share/licenses/platen/LICENSE-APACHE"
install -Dm644 "$root/LICENSE-MIT" "$base/share/licenses/platen/LICENSE-MIT"
