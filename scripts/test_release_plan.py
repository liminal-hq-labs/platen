# Tests for release-plan.py: tag shapes, notes, previous tags and the version and Lintel pin checks.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT

"""Run with `python3 -I -m unittest discover -s scripts -p 'test_*.py'`. Standard library only."""

import importlib.util
import shutil
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
SPEC = importlib.util.spec_from_file_location("release_plan", HERE / "release-plan.py")
plan = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(plan)

HASH = "0123456789abcdef0123456789abcdef01234567"


def fake_repo(version="0.1.0", notes=True, rev=HASH, release_entry=True) -> Path:
	"""A temporary repository root with the files the plan reads. The real check-version.sh runs against it."""
	root = Path(tempfile.mkdtemp())
	(root / "apps" / "platen").mkdir(parents=True)
	(root / "apps" / "platen" / "Cargo.toml").write_text(f'[package]\nname = "platen"\nversion = "{version}"\n')
	app = root / "packaging" / "app"
	app.mkdir(parents=True)
	shutil.copy(ROOT / "packaging" / "app" / "check-version.sh", app / "check-version.sh")
	entry = f'<release version="{version}" date="2026-01-01"/>' if release_entry else ""
	(app / "hq.liminal.Platen.metainfo.xml").write_text(f"<component>{entry}</component>\n")
	(root / ".github").mkdir()
	(root / ".github" / "lintel.rev").write_text(f"# pin\n{rev}\n")
	if notes:
		(root / "docs" / "releases").mkdir(parents=True)
		(root / "docs" / "releases" / f"{version}.md").write_text("Notes.\n")
	return root


class Shape(unittest.TestCase):
	def test_accepts_releases_and_candidates(self):
		self.assertEqual(plan.parse("v0.1.0"), ("0.1.0", False))
		self.assertEqual(plan.parse("v10.20.30-rc.4"), ("10.20.30", True))

	def test_refuses_everything_else(self):
		for tag in ["0.1.0", "v1", "v1.2", "v01.2.3", "v1.2.3-rc.0", "v1.2.3-rc.01", "v1.2.3-beta.1", "v1.2.3+build", "v1.2.3-rc.1\nx", "v1.2.3 "]:
			with self.subTest(tag=tag), self.assertRaises(plan.PlanError):
				plan.parse(tag)


class PreviousTag(unittest.TestCase):
	TAGS = ["v0.1.0-rc.1", "v0.1.0-rc.2", "v0.1.0", "v0.2.0-rc.1", "not-a-release", "v0.1.1"]

	def test_order(self):
		self.assertEqual(plan.previous_tag("v0.1.0-rc.1", self.TAGS), "")
		self.assertEqual(plan.previous_tag("v0.1.0-rc.2", self.TAGS), "v0.1.0-rc.1")
		self.assertEqual(plan.previous_tag("v0.1.0", self.TAGS), "v0.1.0-rc.2")
		self.assertEqual(plan.previous_tag("v0.2.0-rc.1", self.TAGS), "v0.1.1")
		self.assertEqual(plan.previous_tag("v0.1.0", []), "")


class Plan(unittest.TestCase):
	def run_plan(self, tag, root, **kwargs):
		self.addCleanup(shutil.rmtree, root, ignore_errors=True)
		return dict(line.split("=", 1) for line in plan.plan(tag, root, tags=[], **kwargs))

	def test_good_release(self):
		values = self.run_plan("v0.1.0", fake_repo())
		self.assertEqual(values["prerelease"], "false")
		self.assertEqual(values["version"], "0.1.0")
		self.assertEqual(values["notes"], "docs/releases/0.1.0.md")
		self.assertEqual(values["lintel"], HASH)
		self.assertEqual(values["problems"], "")

	def test_candidate_uses_the_notes_of_its_final(self):
		values = self.run_plan("v0.1.0-rc.1", fake_repo())
		self.assertEqual(values["prerelease"], "true")
		self.assertEqual(values["notes"], "docs/releases/0.1.0.md")

	def test_missing_notes(self):
		root = fake_repo(notes=False)
		self.addCleanup(shutil.rmtree, root, ignore_errors=True)
		with self.assertRaises(plan.PlanError):
			plan.plan("v0.1.0", root, tags=[])
		self.assertIn("notes are missing", self.run_plan("v0.1.0", root, dry_run=True)["problems"])

	def test_changelog_heading_is_refused(self):
		root = fake_repo()
		self.addCleanup(shutil.rmtree, root, ignore_errors=True)
		(root / "docs" / "releases" / "0.1.0.md").write_text("Notes.\n\n## Changelog\n")
		with self.assertRaises(plan.PlanError):
			plan.plan("v0.1.0", root, tags=[])

	def test_version_disagreement(self):
		root = fake_repo(version="0.2.0")
		self.addCleanup(shutil.rmtree, root, ignore_errors=True)
		with self.assertRaises(plan.PlanError):
			plan.plan("v0.1.0", root, tags=[])

	def test_appstream_without_a_release_entry(self):
		root = fake_repo(release_entry=False)
		self.addCleanup(shutil.rmtree, root, ignore_errors=True)
		with self.assertRaises(plan.PlanError):
			plan.plan("v0.1.0", root, tags=[])

	def test_bad_lintel_pin(self):
		for rev in ["main", "24c5c8b", HASH.upper()]:
			with self.subTest(rev=rev):
				root = fake_repo(rev=rev)
				self.addCleanup(shutil.rmtree, root, ignore_errors=True)
				with self.assertRaises(plan.PlanError):
					plan.plan("v0.1.0", root, tags=[])

	def test_the_real_pin_is_one_full_hash(self):
		self.assertNotEqual(plan.lintel_rev(ROOT), "")


if __name__ == "__main__":
	unittest.main()
