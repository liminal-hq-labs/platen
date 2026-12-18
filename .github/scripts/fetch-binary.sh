#!/usr/bin/env bash
# Fetches the release binary into dist/ for the packaging jobs: from a URL, or from an artifact of an earlier run.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# Reads VERSION, BINARY_URL, BINARY_RUN_ID and BINARY_SHA256 from the environment (and GH_TOKEN and GH_REPO for a run's artifact).

set -euo pipefail

mkdir -p dist
name="platen-${VERSION}-debian-trixie-x86_64"
if [ -n "${BINARY_URL:-}" ]; then
	curl --fail --location --silent --show-error --retry 3 --output "dist/$name" -- "$BINARY_URL"
elif [ -n "${BINARY_RUN_ID:-}" ]; then
	gh run download "$BINARY_RUN_ID" --name release-binary --dir dist
else
	echo "::error::Give binary-url or binary-run-id; these jobs cannot build the app (Lintel has no remote)."
	exit 1
fi
[ -f "dist/$name" ] || {
	echo "::error::dist/$name was not found after the download"
	exit 1
}
if [ -n "${BINARY_SHA256:-}" ]; then
	echo "$BINARY_SHA256  dist/$name" | sha256sum --check
fi
chmod +x "dist/$name"
