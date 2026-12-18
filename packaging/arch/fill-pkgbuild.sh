#!/usr/bin/env bash
# Fills in PKGBUILD.in and writes PKGBUILD beside it.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
#   bash packaging/arch/fill-pkgbuild.sh PLATEN_URL LINTEL_URL LINTEL_REF [OUTDIR]
#
# PLATEN_URL is the tagged source tarball (its top folder must be platen-VERSION), LINTEL_URL a tarball of Lintel at LINTEL_REF
# (the commit Platen was tested with), either one a file:// URL for a local build. The version comes from `apps/platen/Cargo.toml`.
# Run `makepkg` in OUTDIR afterwards. Nothing is built here.

set -euo pipefail

if [ "$#" -lt 3 ] || [ "$#" -gt 4 ]; then
	echo "usage: fill-pkgbuild.sh PLATEN_URL LINTEL_URL LINTEL_REF [OUTDIR]" >&2
	exit 2
fi
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
version="$(bash "$here/../app/check-version.sh")"
out="${4:-$here}"
mkdir -p "$out"
sed -e "s|@VERSION@|$version|g" -e "s|@PLATEN_URL@|$1|g" -e "s|@LINTEL_URL@|$2|g" -e "s|@LINTEL_REF@|$3|g" \
	"$here/PKGBUILD.in" >"$out/PKGBUILD"
echo "wrote $out/PKGBUILD for platen $version"
