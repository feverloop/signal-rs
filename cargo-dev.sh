#!/usr/bin/env bash
# Run cargo inside a Rust container so no host-side toolchain is required.
# The fork checkout is bind-mounted at /work; cargo registry and target/
# live in named podman volumes for incremental compile + dep cache.
# Image: signal-rs-dev (built from Dockerfile.dev on first invocation),
# which is rust:1.96-slim-trixie + the apt deps libsignal-net's transitive
# crates (boring-sys, prost, etc.) need at build time (git, pkg-config,
# libssl-dev, protobuf-compiler, cmake, clang).
set -euo pipefail

IMAGE="localhost/signal-rs-dev:latest"
DOCKERFILE="$(cd "$(dirname "$0")" && pwd)/Dockerfile.dev"

if ! podman image exists "$IMAGE"; then
    echo "cargo-dev: building $IMAGE from Dockerfile.dev (one-time)" >&2
    podman build -t "$IMAGE" -f "$DOCKERFILE" "$(dirname "$DOCKERFILE")"
fi

# Auto-detect TTY so the wrapper works in scripts (piped output) and at
# the interactive shell (cargo prompts, colored output).
TTY_FLAGS=()
if [ -t 0 ] && [ -t 1 ]; then
    TTY_FLAGS=(-it)
fi

podman run --rm "${TTY_FLAGS[@]}" \
    -v "$(pwd):/work" -w /work \
    -v signal-rs-cargo-registry:/usr/local/cargo/registry \
    -v signal-rs-cargo-git:/usr/local/cargo/git \
    -v signal-rs-target:/work/target \
    -e CARGO_HOME=/usr/local/cargo \
    "$IMAGE" \
    cargo "$@"
