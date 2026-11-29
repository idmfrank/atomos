#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
cargo test --locked --offline -p atomos-tools
cargo build --locked --offline -p atomos-tools --bin atomos-tools --example sandbox_probe
python3 -u scripts/test-tools.py
if [[ "${GITHUB_ACTIONS:-}" == true ]]; then
  python3 -u scripts/test-tools-mount.py
else
  echo 'PASS: local tool fixtures; privileged mount/capability proofs require isolated hosted CI.'
fi
