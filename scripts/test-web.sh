#!/usr/bin/env bash
set -euo pipefail
# The disposable login fixture runs separately in the deployment workflow.
cd "$(dirname "${BASH_SOURCE[0]}")/.."
cargo build --locked --offline -p atomos-tools --bin atomos-tools
cargo test --locked --offline -p atomos-web
cargo build --locked --offline -p atomos-web -p atomos-tasks --bin atomos-web --bin atomos-taskd
node --test scripts/test-web-ui.mjs
python3 -m py_compile scripts/test-web-pam.py
echo 'PASS: local HTTPS and browser-state checks (excludes real PAM login and Chromium).'
