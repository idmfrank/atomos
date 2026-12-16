#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --locked --offline -p atomos-tools --bin atomos-tools
cargo build --locked --offline -p atomos-tasks --features local-tools-tests --example local_transport_fixture
target="$(realpath -m "${CARGO_TARGET_DIR:-$PWD/target}")"
export ATOMOS_TOOLS_TEST_BINARY="$target/debug/atomos-tools"
export ATOMOS_TRANSPORT_TEST_BINARY="$target/debug/examples/local_transport_fixture"
cargo test --locked --offline -p atomos-tasks --features local-tools-tests --lib local::
python3 -u scripts/test-tool-launch.py
export ATOMOS_WORKSPACE_BIN_DIR="$target/debug"
cargo test --locked --offline -p atomos-tasks --features local-tools --bin atomos-workspace
cargo build --locked --offline -p atomos-tasks --features local-tools --bin atomos-workspace --bin atomos-taskd
python3 -u scripts/test-workspace.py
