#!/usr/bin/env bash
set -euo pipefail
# The hosted real-file browser journey uses the mandatory production tool.
cd "$(dirname "${BASH_SOURCE[0]}")/.."
cargo build --locked --offline -p atomos-tools --bin atomos-tools
# Exercise the broker's production build under its production CPU quota.
if [[ "${GITHUB_ACTIONS:-}" == true ]]; then
  cargo build --release --locked --offline -p atomos-tools --bin atomos-admin --example managed_service_probe
fi
cargo test --locked --offline -p atomos-web
cargo build --locked --offline -p atomos-web -p atomos-tasks --bin atomos-web --bin atomos-taskd
node --test scripts/test-web-ui.mjs
python3 -m py_compile scripts/test-web-pam.py
if [[ "${GITHUB_ACTIONS:-}" == true ]]; then
  export WEB_BIN="${CARGO_TARGET_DIR:-target}/debug/atomos-web"
  export TASKD_BIN="${CARGO_TARGET_DIR:-target}/debug/atomos-taskd"
  python3 -u scripts/test-web-pam.py
else
  echo 'PASS: web Rust/TLS and browser-state fixtures; real PAM account/browser tests require isolated hosted CI.'
fi
