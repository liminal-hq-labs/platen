#!/usr/bin/env python3
# Plans a release from its tag: the shape, the notes file and the version, printed as `key=value` lines for `$GITHUB_OUTPUT`.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT

"""usage: release-plan.py TAG [--root DIR] [--dry-run] [--tags FILE]

A release is `vMAJOR.MINOR.PATCH`; a release candidate is `vMAJOR.MINOR.PATCH-rc.N` (N from 1), which publishes as a pre-release
and is never the latest release. Nothing else is a release tag: no other pre-release word, no leading zeros, no build metadata.

The notes are `docs/releases/<version>.md`; a candidate may use the notes of the release it leads to. They must exist, not be
empty and not hold a `## Changelog` heading, because the release adds GitHub's generated changelog under that heading after them.
`previous_tag` is the closest earlier release tag in version order (a candidate sorts before its final), or empty for the first
release. Tags come from `git tag` in the root, or `--tags` (one per line, for tests).
The tag's `X.Y.Z` must equal the app's version, which `packaging/app/check-version.sh` reads from `apps/platen/Cargo.toml` and
checks against the AppStream file. `.github/lintel.rev` must hold a full commit hash.

A bad shape is always refused (exit 2, the reason on stderr). With `--dry-run`, a missing note or a version that disagrees is
reported on a `problems=` line instead, so a dry run on a branch that has not reached its version yet still shows the rest of the
plan. Every value printed is made here from a tag that matched the strict pattern, never copied from it. Standard library only.
"""

import argparse
import re
import subprocess
import sys
from pathlib import Path

NUMBER = r"(?:0|[1-9][0-9]*)"
TAG = re.compile(rf"v({NUMBER})\.({NUMBER})\.({NUMBER})(?:-rc\.([1-9][0-9]*))?")
NOTES = Path("docs") / "releases"
CHANGELOG_HEADING = re.compile(r"^ {0,3}#{1,6}[ \t]+changelog[ \t#]*$", re.IGNORECASE | re.MULTILINE)
COMMIT = re.compile(r"[0-9a-f]{40}")


class PlanError(ValueError):
	"""A tag that is not a release tag, or a release that cannot be made."""


def parse(tag: str) -> tuple[str, bool]:
	"""The `X.Y.Z` of the tag and whether it is a candidate, or `PlanError` that says what a tag looks like."""
	match = TAG.fullmatch(tag)
	if match is None:
		raise PlanError(f"'{tag}' is not a release tag: use vMAJOR.MINOR.PATCH (v0.1.0) or vMAJOR.MINOR.PATCH-rc.N (v0.1.0-rc.1)")
	major, minor, patch, candidate = match.groups()
	return f"{major}.{minor}.{patch}", candidate is not None


def find_notes(tag: str, final: str, candidate: bool, root: Path) -> Path | None:
	"""The first non-empty notes file, relative to `root`: a candidate's own, then those of the release it leads to."""
	choices = [NOTES / f"{tag[1:]}.md"] + ([NOTES / f"{final}.md"] if candidate else [])
	for choice in choices:
		file = root / choice
		if file.is_file() and file.stat().st_size > 0:
			return choice
	return None


def sort_key(tag: str) -> tuple[int, int, int, int]:
	"""Version order: a candidate sorts before the release it leads to, and candidates by number."""
	major, minor, patch, candidate = TAG.fullmatch(tag).groups()
	return int(major), int(minor), int(patch), int(candidate) if candidate else sys.maxsize


def previous_tag(tag: str, existing: list[str]) -> str:
	"""The closest earlier release tag among `existing` (anything not shaped like a release tag is ignored), or '' for the first."""
	parse(tag)
	earlier = [other for other in existing if TAG.fullmatch(other) and sort_key(other) < sort_key(tag)]
	return max(earlier, key=sort_key) if earlier else ""


def git_tags(root: Path) -> list[str]:
	try:
		out = subprocess.run(["git", "-C", str(root), "tag", "--list"], capture_output=True, text=True, check=True).stdout
	except (OSError, subprocess.CalledProcessError):
		return []
	return out.split()


def lintel_rev(root: Path) -> str:
	"""The commit `.github/lintel.rev` pins, or '' when the file is missing or does not hold one full hash."""
	try:
		lines = (root / ".github" / "lintel.rev").read_text(encoding="utf-8").splitlines()
	except OSError:
		return ""
	values = [line.strip() for line in lines if line.strip() and not line.lstrip().startswith("#")]
	return values[0] if len(values) == 1 and COMMIT.fullmatch(values[0]) else ""


def version_problems(root: Path, final: str) -> list[str]:
	"""What `packaging/app/check-version.sh` says is wrong with `final` as the app's version, one line per problem."""
	script = root / "packaging" / "app" / "check-version.sh"
	result = subprocess.run(["bash", str(script), final], capture_output=True, text=True, check=False)
	if result.returncode == 0:
		return []
	return [line.removeprefix("check-version: ") for line in result.stderr.strip().splitlines()] or ["the version check failed"]


def plan(tag: str, root: Path, dry_run: bool = False, tags: list[str] | None = None) -> list[str]:
	"""The plan's `key=value` lines. Raises `PlanError` for a bad shape, and for any other problem unless `dry_run`."""
	final, candidate = parse(tag)
	found = []
	notes = find_notes(tag, final, candidate, root)
	if notes is None:
		wanted = f"docs/releases/{tag[1:]}.md" + (f" or docs/releases/{final}.md" if candidate else "")
		found.append(f"release notes are missing or empty: write {wanted}")
	elif CHANGELOG_HEADING.search((root / notes).read_text(encoding="utf-8", errors="replace")):
		found.append(f"{notes.as_posix()} has a Changelog heading: the release adds the generated changelog under that heading, so remove it")
	found += version_problems(root, final)
	rev = lintel_rev(root)
	if not rev:
		found.append(".github/lintel.rev must hold one full 40-character Lintel commit hash")
	if found and not dry_run:
		raise PlanError("; ".join(found))
	return [
		f"tag={tag}",
		f"version={final}",
		f"prerelease={'true' if candidate else 'false'}",
		f"notes={notes.as_posix() if notes else ''}",
		f"previous_tag={previous_tag(tag, git_tags(root) if tags is None else tags)}",
		f"lintel={rev}",
		f"problems={'; '.join(found)}",
	]


def main() -> int:
	parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
	parser.add_argument("tag")
	parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parent.parent)
	parser.add_argument("--dry-run", action="store_true", help="report missing notes and a version mismatch instead of refusing")
	parser.add_argument("--tags", type=Path, help="a file of existing tags, one per line, instead of `git tag`")
	args = parser.parse_args()
	try:
		tags = args.tags.read_text(encoding="utf-8").split() if args.tags else None
		lines = plan(args.tag, args.root, args.dry_run, tags)
	except PlanError as error:
		print(f"release-plan: {error}", file=sys.stderr)
		return 2
	print("\n".join(lines))
	return 0


if __name__ == "__main__":
	sys.exit(main())
