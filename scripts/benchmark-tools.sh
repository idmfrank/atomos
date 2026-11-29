#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
cargo build --release --locked --offline -p atomos-tools --bin atomos-tools --example read_reference
python3 -u scripts/benchmark-tools.py
