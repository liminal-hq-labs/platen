#!/usr/bin/env bash
# Renders the Platen icon rasters from the SVG masters in assets/icon/.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT

set -euo pipefail

# Usage: render-icons.sh [OUTDIR]
#
# Writes OUTDIR/<size>.png (default assets/icon/png) for 16, 20, 22, 24, 32, 48, 64, 128, 256 and
# 512 px, with the lid-less small master for 16 to 24 px and the full master above. Uses
# rsvg-convert, then Inkscape, then ImageMagick, then Docker (an Alpine container with
# rsvg-convert), whichever is found first; it needs no network unless it falls back to Docker
# and the image is not cached. Nothing is installed on the host. The output is deterministic.

cd "$(dirname "${BASH_SOURCE[0]}")/.."

icons=assets/icon
out="${1:-$icons/png}"
mkdir -p "$out"

render() { # svg size png
	local svg="$1" size="$2" png="$3"
	if command -v rsvg-convert >/dev/null 2>&1; then
		rsvg-convert -w "$size" -h "$size" "$svg" -o "$png"
	elif command -v inkscape >/dev/null 2>&1; then
		inkscape "$svg" --export-type=png --export-width="$size" --export-height="$size" --export-filename="$png" >/dev/null 2>&1
	elif command -v magick >/dev/null 2>&1; then
		magick -background none -density 384 "$svg" -resize "${size}x${size}" "$png"
	elif command -v docker >/dev/null 2>&1; then
		docker run --rm -v "$PWD:/w" -w /w alpine:3 sh -c "apk add --no-cache librsvg >/dev/null && rsvg-convert -w $size -h $size $svg -o $png"
	else
		echo "render-icons: need rsvg-convert, inkscape, ImageMagick or Docker" >&2
		exit 1
	fi
}

for size in 16 20 22 24 32 48 64 128 256 512; do
	if [ "$size" -le 24 ]; then
		render "$icons/icon-small.svg" "$size" "$out/$size.png"
	else
		render "$icons/icon.svg" "$size" "$out/$size.png"
	fi
done
echo "render-icons: wrote 10 sizes to $out"
