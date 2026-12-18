# The Debian stable image that builds, packs and checks the Platen .deb. Nothing is installed on the host.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT

FROM debian:trixie-slim

ARG RUST_VERSION

# The C toolchain links the binary; dpkg-dev and fakeroot make the package; lintian checks it.
RUN apt-get update \
	&& apt-get install -y --no-install-recommends build-essential ca-certificates curl fakeroot gzip lintian \
	&& rm -rf /var/lib/apt/lists/*

# The toolchain that rust-toolchain.toml pins, without rustfmt or clippy. It lives outside any user's home so a build can
# run as the host user and still read it; the build sets RUSTUP_TOOLCHAIN, so rustup never tries to install anything.
ENV RUSTUP_HOME=/opt/rustup \
	PATH=/opt/cargo/bin:$PATH
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
	| CARGO_HOME=/opt/cargo sh -s -- -y --profile minimal --default-toolchain "$RUST_VERSION" --no-modify-path \
	&& chmod -R a+rX /opt/rustup /opt/cargo
