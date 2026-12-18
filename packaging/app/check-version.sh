#!/usr/bin/env bash
# Prints the app's version from apps/platen/Cargo.toml and stops when the AppStream release entry or the version given as
# an argument does not match it.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
#   bash packaging/app/check-version.sh [EXPECTED]

set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
version="$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/apps/platen/Cargo.toml" | head -1)"
[ -n "$version" ] || {
	echo "check-version: no version in apps/platen/Cargo.toml" >&2
	exit 1
}
if [ -n "${1:-}" ] && [ "$1" != "$version" ]; then
	echo "check-version: asked for $1 but apps/platen/Cargo.toml says $version" >&2
	exit 1
fi
if ! grep -q "<release version=\"$version\"" "$root/packaging/app/hq.liminal.Platen.metainfo.xml"; then
	echo "check-version: the AppStream file has no <release version=\"$version\"> entry" >&2
	exit 1
fi
echo "$version"
