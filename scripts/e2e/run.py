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
`phases`, a list of `{"steps"}`, each its own batch call; a phase with `"restart": true` first stops the app and starts it again
over the same environment, as a quit and a relaunch would), and
`expect` checks the results of `call` steps that carry an `as` (`{"as", "path", "equals"|"min"|"max"}`), which is how the
model is read through the `platen.state` action. `status: "pending"` marks a scenario written ahead of its package.
`{tmp}` anywhere in a scenario is the run's own temporary folder. `setup` may name folders to make (`mkdir`), files to write (`write`, path to text) and folders to
make read-only (`readonly`) before the session starts. `files` checks what the app wrote after the steps ran, by glob:
`{"glob", "count" or "min_count" and "max_count", "magic", "min_bytes", "min_size": [w, h]}` (`magic` is JPEG, PNG, TIFF or PDF; `min_size` is read from
a PNG's header or a JPEG's frame header). A PNG can also be decoded (8-bit grey, RGB or RGBA, not interlaced): `mean_luma` is `[min, max]` of its pixels' mean luma, `identical_to` and `different_from` name another file's path (bytes), and `brighter_than` names another PNG whose mean luma it must exceed by `brighter_by` (default 1).
In a scenario with `phases`, a string `"@name.path"` or `"@name.path+N"` in a later phase's steps is replaced by the number found at that path in the result of the earlier `call` step named `name` (plus N): how a step waits for "the stamp after this one" (`wait_for` `stamp_at_least`). An `expect` check may also say `same_as`, `differs_from` or `greater_than` (with `by`), each naming `{"as", "path"}` of another result.

Exit status: 0 when every ready scenario passed, 1 when one failed, 2 on a setup problem. Scenarios marked pending are
listed and skipped.
"""

import argparse
import glob
import json
import os
import re
import shutil
import zlib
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


def substitute(value, results):
	"""Replaces `"@name.path+N"` strings with the number a earlier `call` step found there (plus N)."""
	named = {r["as"]: r.get("result") for r in results if r.get("as")}
	if isinstance(value, list):
		return [substitute(v, results) for v in value]
	if isinstance(value, dict):
		return {k: substitute(v, results) for k, v in value.items()}
	if isinstance(value, str) and value.startswith("@"):
		match = re.fullmatch(r"@([\w-]+)\.([\w.]+?)(?:\+(\d+))?", value)
		if match:
			found = dig(named.get(match.group(1)), match.group(2))
			if not isinstance(found, (int, float)):
				raise ValueError(f"{value} found {found!r}, not a number")
			return int(found) + int(match.group(3) or 0)
	return value


def check_expectations(expect, results, shots=None):
	"""Each check names a `call` step by its `as` and a dotted path into its result, and compares it. A check with `sequence`
	collects every result of that name in the order they ran (a `repeat` of key press and `query`), compares the values at
	`path` with the list, and writes what it saw to `<shots>/<as>.txt` (the focus-order dump, WP-PLT-21)."""
	named = {r["as"]: r.get("result") for r in results if r.get("as")}
	problems = []
	for check in expect:
		if "sequence" in check:
			seen = [dig(r.get("result"), check["path"]) for r in results if r.get("as") == check["as"]]
			if shots:
				with open(os.path.join(shots, check["as"] + ".txt"), "w") as handle:
					handle.write("\n".join(f"{n:3d}  {value}" for n, value in enumerate(seen)) + "\n")
			if seen != check["sequence"]:
				at = next((n for n, (a, b) in enumerate(zip(seen, check["sequence"])) if a != b), min(len(seen), len(check["sequence"])))
				problems.append(f"{check['as']}.{check['path']} sequence differs at step {at}: wanted {check['sequence'][at:at + 1]!r}, got {seen[at:at + 1]!r} ({len(seen)} seen, {len(check['sequence'])} wanted)")
			continue
		got = dig(named.get(check["as"]), check["path"])
		for key in ("same_as", "differs_from", "greater_than"):
			if key in check:
				other = dig(named.get(check[key]["as"]), check[key]["path"])
				label = f"{check['as']}.{check['path']} ({got!r}) {key} {check[key]['as']}.{check[key]['path']} ({other!r})"
				if key == "same_as" and got != other:
					problems.append(label)
				if key == "differs_from" and got == other:
					problems.append(label)
				if key == "greater_than" and not (isinstance(got, (int, float)) and isinstance(other, (int, float)) and got >= other + check.get("by", 0)):
					problems.append(label + f" by {check.get('by', 0)}")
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


def decode_png(data):
	"""A PNG's pixels: (width, height, channels, bytes of the unfiltered rows). 8-bit, not interlaced."""
	width, height, depth, kind, _, _, interlace = (int.from_bytes(data[16:20], "big"), int.from_bytes(data[20:24], "big"), data[24], data[25], data[26], data[27], data[28])
	channels = {0: 1, 2: 3, 4: 2, 6: 4}.get(kind)
	if depth != 8 or channels is None or interlace:
		raise ValueError(f"PNG with depth {depth}, colour type {kind}, interlace {interlace} is not read here")
	at, packed = 8, b""
	while at < len(data):
		size = int.from_bytes(data[at:at + 4], "big")
		if data[at + 4:at + 8] == b"IDAT":
			packed += data[at + 8:at + 8 + size]
		at += 12 + size
	raw = zlib.decompress(packed)
	stride, out, previous = width * channels, bytearray(), bytearray(width * channels)
	for y in range(height):
		start = y * (stride + 1)
		mode, row = raw[start], bytearray(raw[start + 1:start + 1 + stride])
		for x in range(stride):
			left = row[x - channels] if x >= channels else 0
			up = previous[x]
			corner = previous[x - channels] if x >= channels else 0
			if mode == 1:
				row[x] = (row[x] + left) & 255
			elif mode == 2:
				row[x] = (row[x] + up) & 255
			elif mode == 3:
				row[x] = (row[x] + (left + up) // 2) & 255
			elif mode == 4:
				p = left + up - corner
				pa, pb, pc = abs(p - left), abs(p - up), abs(p - corner)
				row[x] = (row[x] + (left if pa <= pb and pa <= pc else up if pb <= pc else corner)) & 255
		out += row
		previous = row
	return width, height, channels, bytes(out)


def mean_luma(data):
	"""The mean of the red, green and blue (or the grey) of a PNG's pixels."""
	width, height, channels, pixels = decode_png(data)
	colour = channels >= 3
	total = 0
	for i in range(0, len(pixels), channels):
		total += (pixels[i] * 54 + pixels[i + 1] * 183 + pixels[i + 2] * 19) >> 8 if colour else pixels[i]
	return total / (width * height)


def has_magic(data, name):
	if name == "TIFF":
		return data[:4] in (b"II*\x00", b"MM\x00*")
	return data.startswith(MAGIC[name])


def pdf_pages(data):
	"""A written PDF's pages in page order, as `(width, height, digest of the page's picture)`, read without a PDF library: the
	page tree's `/Kids`, each page's `/MediaBox` and the first image stream of its resources, undone from Flate if it is."""
	import hashlib
	objects = {int(m.group(1)): m.group(2) for m in re.finditer(rb"(?s)(\d+) 0 obj(.*?)endobj", data)}

	def refs(text):
		return [int(n) for n in re.findall(rb"(\d+) 0 R", text)]

	def dictionary(body):
		return body.split(b"stream", 1)[0]

	def kids_of(number):
		head = dictionary(objects[number])
		if re.search(rb"/Type\s*/Pages", head):
			listed = re.search(rb"(?s)/Kids\s*\[(.*?)\]", head).group(1)
			return [page for kid in refs(listed) for page in kids_of(kid)]
		return [number]

	root = next(n for n, body in objects.items() if re.search(rb"/Type\s*/Pages", dictionary(body)) and not re.search(rb"/Parent", dictionary(body)))
	pages = []
	for number in kids_of(root):
		head = dictionary(objects[number])
		box = [float(v) for v in re.search(rb"/MediaBox\s*\[([^\]]*)\]", head).group(1).split()]
		picture = None
		reach = [number] + refs(head)
		seen = set()
		while reach and picture is None:
			current = reach.pop(0)
			if current in seen or current not in objects:
				continue
			seen.add(current)
			body = objects[current]
			if re.search(rb"/Subtype\s*/Image", dictionary(body)):
				picture = body
			else:
				reach += refs(dictionary(body))
		if picture is None:
			pages.append((box[2] - box[0], box[3] - box[1], None))
			continue
		raw = picture.split(b"stream", 1)[1].lstrip(b"\r\n").rsplit(b"endstream", 1)[0]
		if b"FlateDecode" in dictionary(picture):
			try:
				raw = zlib.decompress(raw)
			except zlib.error:
				raw = zlib.decompressobj().decompress(raw)
		pages.append((box[2] - box[0], box[3] - box[1], hashlib.sha1(raw.rstrip(b"\r\n")).hexdigest()[:12]))
	return pages


def check_pdf(path, check, scratch, problems):
	"""`pdf_pages`: how many pages; `pdf_order_of`: `{"glob", "pages": [index of the reference's page for each of ours]}`."""
	with open(path, "rb") as handle:
		pages = pdf_pages(handle.read())
	print(f"           pdf {os.path.basename(path)}: {len(pages)} pages {[digest for _, _, digest in pages]}")
	if "pdf_pages" in check and len(pages) != check["pdf_pages"]:
		problems.append(f"{path} has {len(pages)} pages, not {check['pdf_pages']}")
	if "pdf_order_of" in check:
		spec = check["pdf_order_of"]
		reference = sorted(glob.glob(spec["glob"].replace("{tmp}", scratch)))
		with open(reference[0], "rb") as handle:
			theirs = pdf_pages(handle.read())
		expected = [theirs[i][2] for i in spec["pages"]]
		if [digest for _, _, digest in pages] != expected:
			problems.append(f"{path}: page order {[d for _, _, d in pages]} is not the reference's pages {spec['pages']} ({expected})")
		if len(set(expected)) != len(expected):
			problems.append(f"{reference[0]}: its pages are not all different, so the order proves nothing")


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
			if "pdf_pages" in check or "pdf_order_of" in check:
				check_pdf(path, check, scratch, problems)
			if "mean_luma" in check:
				luma = mean_luma(data)
				if not (check["mean_luma"][0] <= luma <= check["mean_luma"][1]):
					problems.append(f"{path} has mean luma {luma:.2f}, outside {check['mean_luma']}")
			for key in ("identical_to", "different_from", "brighter_than"):
				if key in check:
					with open(check[key].replace("{tmp}", scratch), "rb") as other:
						theirs = other.read()
					if key == "identical_to" and data != theirs:
						problems.append(f"{path} is not byte for byte {check[key]}")
					if key == "different_from" and data == theirs:
						problems.append(f"{path} is byte for byte {check[key]}")
					if key == "brighter_than":
						ours, base = mean_luma(data), mean_luma(theirs)
						if ours < base + check.get("brighter_by", 1):
							problems.append(f"{path} (luma {ours:.2f}) is not brighter than {check[key]} ({base:.2f}) by {check.get('brighter_by', 1)}")
			print(f"           file {os.path.basename(path)}: {len(data)} bytes, {image_size(data) or 'size not read'}")
	return problems


def forget(function, path, _):
	"""Removal of a folder the scenario made read-only: make it writable again, then remove."""
	os.chmod(os.path.dirname(path), 0o755)
	function(path)


def diagnose_start(name, binary, session, env, scratch, out):
	"""Why did the app not start? `lintel-mcp` reports only the last lines of the app's standard error, and CI showed none (PLT-470), so
	launch the same binary once more by hand, as the server does (a private environment, `xvfb-run` for `display: xvfb`), keep
	everything it prints and what the machine lacks, print it and save it as `<name>-start-failure.txt` beside the pictures (CI uploads that folder)."""
	lines = []
	private = {"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "HOME": scratch, "XDG_SESSION_TYPE": "x11", "LINTEL_DRIVE": "1", "LINTEL_RENDERER": "auto"}
	for variable, folder in (("XDG_RUNTIME_DIR", "runtime"), ("XDG_CONFIG_HOME", "config"), ("XDG_DATA_HOME", "data"), ("XDG_STATE_HOME", "state"), ("XDG_CACHE_HOME", "cache")):
		private[variable] = os.path.join(scratch, "diagnose-" + folder)
		os.makedirs(private[variable], mode=0o700, exist_ok=True)
	private.update(env)
	command = [binary] + list(session.get("args", []))
	if session.get("display") == "xvfb":
		width, height = session.get("size", [1600, 1000])
		private.update({"LINTEL_CLIPBOARD": "x11", "WINIT_X11_SCALE_FACTOR": "1"})
		command = ["xvfb-run", "--auto-servernum", "--server-args", f"-screen 0 {int(width)}x{int(height)}x24 -nolisten tcp", "--"] + command
	else:
		private.update({"LINTEL_HEADLESS": "1", "LINTEL_CLIPBOARD": "memory"})
	lines.append("command: " + " ".join(command))
	for tool in ("xvfb-run", "Xvfb", "xauth"):
		lines.append(f"{tool}: {shutil.which(tool) or 'NOT FOUND'}")
	try:
		listed = subprocess.run(["ldd", binary], capture_output=True, text=True, timeout=30).stdout
		lines.append("libraries not found: " + (", ".join(row.split()[0] for row in listed.splitlines() if "not found" in row) or "none"))
	except (OSError, subprocess.SubprocessError) as error:
		lines.append(f"ldd failed: {error}")
	try:
		ran = subprocess.run(command, env=private, capture_output=True, text=True, timeout=10, stdin=subprocess.DEVNULL)
		lines.append(f"exit status: {ran.returncode}")
		lines.append("standard error:\n" + (ran.stderr or "(empty)"))
		lines.append("standard output:\n" + (ran.stdout or "(empty)"))
	except subprocess.TimeoutExpired as error:
		text = error.stderr.decode(errors="replace") if isinstance(error.stderr, bytes) else (error.stderr or "")
		lines.append("the app was still running after 10 s, so it started this time (a start-up race?)\nstandard error:\n" + (text or "(empty)"))
	except OSError as error:
		lines.append(f"could not run the command: {error}")
	report = "\n".join(lines)
	print("           start-up diagnosis:\n" + "\n".join("             " + line for line in report.splitlines()))
	try:
		os.makedirs(out, exist_ok=True)
		with open(os.path.join(out, f"{name}-start-failure.txt"), "w") as handle:
			handle.write(report + "\n")
	except OSError:
		pass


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
		diagnose_start(name, binary, session, env, scratch, out)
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
			# A phase with `"restart": true` closes the app and starts it again over the same environment (the same config
			# folder), as a person quitting and opening Platen would (WP-PLT-20).
			if phase.get("restart"):
				mcp.tool("lintel_session", {"action": "stop"})
				failed, data, _ = mcp.tool("lintel_session", start)
				if failed:
					break
			failed, data, _ = mcp.tool("lintel_batch", {"steps": substitute(phase["steps"], results), "shots": "named", "shots_dir": shots, "timeout_ms": scenario.get("timeout_ms", 120000)})
			if isinstance(data, dict):
				results += data.get("results", [])
				pictures += len(data.get("shots", []))
			if failed or not isinstance(data, dict) or data.get("ok") is not True:
				break
	finally:
		mcp.tool("lintel_session", {"action": "stop"})
	ok = not failed and isinstance(data, dict) and data.get("ok") is True
	problems = check_expectations(scenario.get("expect", []), results, shots) if ok else []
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
		last = data.get("results", []) if isinstance(data, dict) else []
		step = next((r for r in last if r.get("step") == failed_at), None)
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
