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
python3 - "$target/debug/examples/channel_probe" <<'PY'
import subprocess
import sys

# Match the production child transport even when CI writes its log to a file.
result = subprocess.run([sys.argv[1]], stdin=subprocess.DEVNULL,
                        stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=8)
sys.stdout.buffer.write(result.stdout)
sys.exit(result.returncode)
PY
python3 -u scripts/test-tool-launch.py
