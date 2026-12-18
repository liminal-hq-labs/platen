#!/usr/bin/env python3
# Replays the end-to-end scenarios through Lintel's MCP server (`lintel-mcp`) on the mock backend (or SANE's `test` device).
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT

"""Runs scenario files (`scripts/e2e/*.json`) the way an agent would: it speaks MCP over stdio to `lintel-mcp`, starts
the app headless with `lintel_session`, sends the scenario's steps with `lintel_batch` and stops the session. Standard
library only. See `docs/e2e.md`.

    run.py --bin apps/platen/target/debug/platen [--mcp PATH] [--out DIR] [scenario.json ...]

A scenario is `{"scenario", "description", "status", "session", "setup", "steps", "expect", "files"}`: `steps` are `lintel_batch` steps (or
`phases`, a list of `{"steps"}`, each its own batch call), and
`expect` checks the results of `call` steps that carry an `as` (`{"as", "path", "equals"|"min"|"max"}`), which is how the
model is read through the `platen.state` action. `status: "pending"` marks a scenario written ahead of its package.
`{tmp}` anywhere in a scenario is the run's own temporary folder. `setup` may name folders to make (`mkdir`), files to write (`write`, path to text) and folders to
make read-only (`readonly`) before the session starts. `files` checks what the app wrote after the steps ran, by glob:
`{"glob", "count" or "min_count" and "max_count", "magic", "min_bytes", "min_size": [w, h]}` (`magic` is JPEG, PNG, TIFF or PDF; `min_size` is read from
a PNG's header or a JPEG's frame header).

Exit status: 0 when every ready scenario passed, 1 when one failed, 2 on a setup problem. Scenarios marked pending are
listed and skipped.
"""

import argparse
import glob
import json
import os
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
DEFAULT_MCP = os.path.expanduser("~/source/liminal-hq-labs/lintel/target/debug/lintel-mcp")


class Mcp:
	"""A minimal MCP client over the server's stdio."""

	def __init__(self, path):
		self.proc = subprocess.Popen([path], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
		self.next_id = 0
		reply = self.request("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "platen-e2e", "version": "0"}})
		self.server = reply["result"]["serverInfo"]
		self.notify("notifications/initialized")

	def send(self, message):
		self.proc.stdin.write(json.dumps(message) + "\n")
		self.proc.stdin.flush()

	def notify(self, method):
		self.send({"jsonrpc": "2.0", "method": method})

	def request(self, method, params):
		self.next_id += 1
		self.send({"jsonrpc": "2.0", "id": self.next_id, "method": method, "params": params})
		while True:
			line = self.proc.stdout.readline()
			if not line:
				raise RuntimeError("lintel-mcp closed its output")
			message = json.loads(line)
			if message.get("id") == self.next_id:
				return message

	def tool(self, name, arguments):
		"""Calls a tool; returns (is_error, parsed JSON text of the first text part or None, all parts)."""
		reply = self.request("tools/call", {"name": name, "arguments": arguments})
		if "error" in reply:
			return True, reply["error"], []
		result = reply["result"]
		parts = result.get("content", [])
		data = None
		for part in parts:
			if part.get("type") == "text":
				try:
					data = json.loads(part["text"])
				except ValueError:
					data = part["text"]
				break
		return bool(result.get("isError")), data, parts

	def close(self):
		try:
			self.proc.stdin.close()
			self.proc.wait(timeout=10)
		except Exception:
			self.proc.kill()


def dig(value, path):
	"""Follows a dotted path through objects and arrays (`preview.selections.0.w`)."""
	for part in path.split("."):
		if isinstance(value, list):
			value = value[int(part)] if part.isdigit() and int(part) < len(value) else None
		elif isinstance(value, dict):
			value = value.get(part)
		else:
			return None
	return value


def check_expectations(expect, results):
	"""Each check names a `call` step by its `as` and a dotted path into its result, and compares it."""
	named = {r["as"]: r.get("result") for r in results if r.get("as")}
	problems = []
	for check in expect:
		got = dig(named.get(check["as"]), check["path"])
		if "equals" in check and got != check["equals"]:
			problems.append(f"{check['as']}.{check['path']} == {check['equals']!r}, got {got!r}")
		if "min" in check and not (isinstance(got, (int, float)) and got >= check["min"]):
			problems.append(f"{check['as']}.{check['path']} >= {check['min']!r}, got {got!r}")
		if "max" in check and not (isinstance(got, (int, float)) and got <= check["max"]):
			problems.append(f"{check['as']}.{check['path']} <= {check['max']!r}, got {got!r}")
	return problems


MAGIC = {"JPEG": b"\xff\xd8\xff", "PNG": b"\x89PNG\r\n\x1a\n", "PDF": b"%PDF-"}


def image_size(data):
	"""The width and height of a PNG or JPEG from its header, or None."""
	if data.startswith(MAGIC["PNG"]):
		return int.from_bytes(data[16:20], "big"), int.from_bytes(data[20:24], "big")
	if data.startswith(MAGIC["JPEG"]):
		at = 2
		while at + 9 < len(data):
			if data[at] != 0xFF:
				return None
			marker = data[at + 1]
			size = int.from_bytes(data[at + 2:at + 4], "big")
			if 0xC0 <= marker <= 0xCF and marker not in (0xC4, 0xC8, 0xCC):
				return int.from_bytes(data[at + 7:at + 9], "big"), int.from_bytes(data[at + 5:at + 7], "big")
			at += 2 + size
	return None


def has_magic(data, name):
	if name == "TIFF":
		return data[:4] in (b"II*\x00", b"MM\x00*")
	return data.startswith(MAGIC[name])


def check_files(checks, scratch):
	"""What the app wrote: how many files match, that each is the format it says and no smaller than it should be."""
	problems = []
	for check in checks:
		pattern = check["glob"].replace("{tmp}", scratch)
		found = sorted(glob.glob(pattern))
		if "count" in check and len(found) != check["count"]:
			problems.append(f"{pattern}: {check['count']} files, found {len(found)}")
		if "min_count" in check and len(found) < check["min_count"]:
			problems.append(f"{pattern}: at least {check['min_count']} files, found {len(found)}")
		if "max_count" in check and len(found) > check["max_count"]:
			problems.append(f"{pattern}: at most {check['max_count']} files, found {len(found)}")
		for path in found:
			with open(path, "rb") as handle:
				data = handle.read()
			if "magic" in check and not has_magic(data, check["magic"]):
				problems.append(f"{path} is not {check['magic']}: starts {data[:8]!r}")
			if "min_bytes" in check and len(data) < check["min_bytes"]:
				problems.append(f"{path} is {len(data)} bytes, under {check['min_bytes']}")
			if "min_size" in check:
				size = image_size(data)
				if size is None or size[0] < check["min_size"][0] or size[1] < check["min_size"][1]:
					problems.append(f"{path} is {size}, under {check['min_size']}")
			print(f"           file {os.path.basename(path)}: {len(data)} bytes, {image_size(data) or 'size not read'}")
	return problems


def forget(function, path, _):
	"""Removal of a folder the scenario made read-only: make it writable again, then remove."""
	os.chmod(os.path.dirname(path), 0o755)
	function(path)


def run_scenario(mcp, path, binary, out):
	with open(path) as handle:
		scenario = json.load(handle)
	name = scenario["scenario"]
	if scenario.get("status") == "pending":
		print(f"PENDING  {name}: {scenario.get('pending_reason', '')}")
		return "pending"
	session = scenario.get("session", {})
	# `{tmp}` in an env value is a fresh folder for this scenario (removed after), so a scenario that keeps settings starts clean.
	scratch = tempfile.mkdtemp(prefix="platen-e2e-")
	for folder in scenario.get("setup", {}).get("mkdir", []):
		os.makedirs(folder.replace("{tmp}", scratch), exist_ok=True)
	# `write` maps a path to the text of a file made before the session starts (`{tmp}` works in both).
	for target, text in scenario.get("setup", {}).get("write", {}).items():
		made = target.replace("{tmp}", scratch)
		os.makedirs(os.path.dirname(made), exist_ok=True)
		with open(made, "w") as handle:
			handle.write(text)
	for folder in scenario.get("setup", {}).get("readonly", []):
		made = folder.replace("{tmp}", scratch)
		os.makedirs(made, exist_ok=True)
		os.chmod(made, 0o555)
	scenario = json.loads(json.dumps(scenario).replace("{tmp}", scratch.replace("\\", "\\\\")))
	# Every scenario runs on the mock unless it says otherwise: the app's default is `auto`, which would use the machine's real
	# SANE scanners (PLT-190). A SANE scenario sets `PLATEN_BACKEND` and a private `SANE_CONFIG_DIR` itself.
	env = {"PLATEN_BACKEND": "mock"}
	# `{here}` is this folder (`scripts/e2e`), where `sane-test-config/dll.conf` enables only SANE's software `test` device.
	env.update({key: value.replace("{tmp}", scratch).replace("{here}", HERE) for key, value in session.get("env", {}).items()})
	start = {"action": "start", "command": binary, "args": session.get("args", []), "env": env}
	for key in ("size", "scale", "display"):
		if key in session:
			start[key] = session[key]
	failed, data, _ = mcp.tool("lintel_session", start)
	if failed:
		print(f"FAIL     {name}: session did not start: {data}")
		shutil.rmtree(scratch, onerror=forget)
		return "fail"
	shots = os.path.join(out, name)
	os.makedirs(shots, exist_ok=True)
	# A batch cannot wait for work that needs the app's event loop (a second window opening), so a scenario may be
	# split into `phases`, each its own `lintel_batch` call on the same session.
	phases = scenario.get("phases") or [{"steps": scenario["steps"]}]
	results, pictures, failed, data = [], 0, False, None
	try:
		for phase in phases:
			failed, data, _ = mcp.tool("lintel_batch", {"steps": phase["steps"], "shots": "named", "shots_dir": shots, "timeout_ms": scenario.get("timeout_ms", 120000)})
			if isinstance(data, dict):
				results += data.get("results", [])
				pictures += len(data.get("shots", []))
			if failed or not isinstance(data, dict) or data.get("ok") is not True:
				break
	finally:
		mcp.tool("lintel_session", {"action": "stop"})
	ok = not failed and isinstance(data, dict) and data.get("ok") is True
	problems = check_expectations(scenario.get("expect", []), results) if ok else []
	if ok:
		problems += check_files(scenario.get("files", []), scratch)
	if os.environ.get("PLATEN_E2E_KEEP"):
		print(f"           kept {scratch}")
	else:
		shutil.rmtree(scratch, onerror=forget)
	ok = ok and not problems
	print(f"{'PASS' if ok else 'FAIL'}     {name}: {len(results)} steps, {len(scenario.get('expect', []))} state checks, {pictures} screenshots in {shots}")
	for problem in problems:
		print(f"           expected {problem}")
	if not ok and not problems:
		failed_at = data.get("failed_at") if isinstance(data, dict) else None
		step = next((r for r in results if r.get("step") == failed_at), None)
		print("           failed step:", json.dumps(step if step else data)[:1500])
	return "pass" if ok else "fail"


def main():
	parser = argparse.ArgumentParser()
	parser.add_argument("--bin", required=True, help="the Platen binary built with `--features drive`")
	parser.add_argument("--mcp", default=os.environ.get("LINTEL_MCP", DEFAULT_MCP))
	parser.add_argument("--out", default=os.path.join(os.environ.get("TMPDIR", "/tmp"), "platen-e2e"))
	parser.add_argument("scenarios", nargs="*")
	args = parser.parse_args()
	binary = os.path.abspath(args.bin)
	if not os.path.exists(binary) or not os.path.exists(args.mcp):
		print(f"missing binary: {binary if not os.path.exists(binary) else args.mcp}", file=sys.stderr)
		return 2
	files = args.scenarios or sorted(glob.glob(os.path.join(HERE, "*.json")))
	mcp = Mcp(args.mcp)
	results = []
	try:
		for path in files:
			results.append(run_scenario(mcp, path, binary, args.out))
	finally:
		mcp.close()
	print(f"{results.count('pass')} passed, {results.count('fail')} failed, {results.count('pending')} pending")
	return 1 if "fail" in results else 0


if __name__ == "__main__":
	sys.exit(main())
