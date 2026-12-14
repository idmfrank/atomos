#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
cargo test --locked --offline -p atomos-tools
cargo build --locked --offline -p atomos-tools --bin atomos-tools --example sandbox_probe
python3 -u scripts/test-tools.py
python3 -m py_compile scripts/test-tools-mount.py
echo 'PASS: local tool checks (excludes privileged mount and capability tests).'
