#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --locked --offline -p atomos-tools --bin atomos-tools --example channel_probe
cargo build --locked --offline -p atomos-tasks --features local-tools-tests --example local_transport_fixture
target="$(realpath -m "${CARGO_TARGET_DIR:-$PWD/target}")"
export ATOMOS_TOOLS_TEST_BINARY="$target/debug/atomos-tools"
export ATOMOS_TRANSPORT_TEST_BINARY="$target/debug/examples/local_transport_fixture"
cargo test --locked --offline -p atomos-tasks --features local-tools-tests --lib local::tests
cargo test --locked --offline -p atomos-web --features local-tools-tests local_browser
timeout --kill-after=2s 8s "$target/debug/examples/channel_probe"
python3 -u scripts/test-tool-launch.py
