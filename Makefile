# Local gate: the same checks CI runs, one target per CI job.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT

.PHONY: validate fmt clippy fmt-app clippy-app test headers deny markdown actionlint banner e2e package

validate: fmt clippy fmt-app clippy-app test headers deny markdown

fmt:
	cargo fmt --all -- --check

clippy:
	cargo clippy --workspace --all-targets --locked -- -D warnings

# The app is its own workspace (apps/platen), so the two checks above do not see it (PLT-441). It shares the app target
# directory with `e2e` (see below), so a worktree does not build its own copy.
fmt-app:
	cd apps/platen && cargo fmt --all -- --check

clippy-app:
	cd apps/platen && CARGO_TARGET_DIR=$(E2E_TARGET) CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 cargo clippy --all-targets --locked -- -D warnings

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
# with `lintel-mcp` built (`cargo build -p lintel-mcp` there) and python3. `E2E_MCP` names another `lintel-mcp` binary (CI builds the
# one at its pinned Lintel commit and passes it).
# The app's build output is large (about 20 GB with debug builds), so by default every worktree shares the main checkout's
# `apps/platen/target` (found through the common git directory) instead of making its own (PLT-207). `CARGO_TARGET_DIR` overrides it.
SHARED_TARGET := $(abspath $(shell git rev-parse --git-common-dir)/../apps/platen/target)
E2E_TARGET ?= $(if $(CARGO_TARGET_DIR),$(CARGO_TARGET_DIR),$(SHARED_TARGET))
e2e:
	cd apps/platen && CARGO_TARGET_DIR=$(E2E_TARGET) CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 cargo build --features drive
	# The shared target is rebuilt by whichever worktree builds last, so run a private copy of the binary (PLT-272).
	rm -rf $(CURDIR)/.e2e-bin && mkdir -p $(CURDIR)/.e2e-bin && cp $(E2E_TARGET)/debug/platen $(CURDIR)/.e2e-bin/platen
	# lintel-mcp only launches binaries under its roots (`~/source` by default, which a CI runner does not have), so name this checkout (PLT-460).
	LINTEL_MCP_ROOTS="$(CURDIR):$${LINTEL_MCP_ROOTS:-$$HOME/source}" python3 -I $(CURDIR)/scripts/e2e/run.py --bin $(CURDIR)/.e2e-bin/platen $(if $(E2E_MCP),--mcp $(E2E_MCP)); status=$$?; rm -rf $(CURDIR)/.e2e-bin; exit $$status

# The .deb and the AppImage into dist/packages (docs/packaging.md). Not part of `validate`: it needs Docker, the network and
# Lintel's checkout beside this one, and compiles the app inside a container. CI builds the same two with `packages.yml`.
PACKAGE_VERSION = $(shell bash packaging/app/check-version.sh)
package:
	bash packaging/deb/build-deb.sh dist/packages
	bash packaging/app/build-appimage.sh dist/packages dist/packages/platen-$(PACKAGE_VERSION)-debian-trixie-x86_64
