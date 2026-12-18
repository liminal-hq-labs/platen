# Local gate: the same checks CI runs, one target per CI job.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT

.PHONY: validate fmt clippy test headers deny markdown actionlint banner e2e

validate: fmt clippy test headers deny markdown

fmt:
	cargo fmt --all -- --check

clippy:
	cargo clippy --workspace --all-targets --locked -- -D warnings

# Capped at 4 GB of address space and 5 minutes, so a runaway test cannot take the machine with it.
test:
	ulimit -v 4000000 && timeout 300 cargo nextest run --workspace --locked

headers:
	bash scripts/check-headers.sh

# The licence allowlist in deny.toml. Advisories need the network and are not part of the gate.
deny:
	cargo deny --locked check licenses bans sources

markdown:
	docker run --rm -v "$$PWD:/workdir" davidanson/markdownlint-cli2:v0.17.2 "**/*.md"

# The workflow files. Not part of `validate`, as it is its own CI-side concern; run it when editing them.
actionlint:
	docker run --rm -v "$$PWD:/repo" -w /repo rhysd/actionlint:latest

# The hero banner rules and text fit. Needs xmllint, rsvg-convert, python3 and Chromium. Not part of
# `validate`: it needs tools a plain checkout lacks.
banner:
	bash scripts/check-banner.sh

# The end-to-end scenarios (docs/e2e.md): builds the app with the `drive` feature, then replays scripts/e2e/*.json through
# Lintel's `lintel-mcp` on the mock backend, headless. Not part of `validate`: it needs Lintel's checkout beside this one
# with `lintel-mcp` built (`cargo build -p lintel-mcp` there) and python3.
E2E_TARGET ?= $(if $(CARGO_TARGET_DIR),$(CARGO_TARGET_DIR),$(CURDIR)/apps/platen/target)
e2e:
	cd apps/platen && cargo build --features drive
	python3 -I $(CURDIR)/scripts/e2e/run.py --bin $(E2E_TARGET)/debug/platen
