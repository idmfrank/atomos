#!/usr/bin/env bash
# Disposable stores only. Keep the interactive owner utility out of test runs.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
node --check scripts/auth/atomos-auth.mjs
/usr/bin/systemd-ask-password --timeout=60 --echo=no --help >/dev/null
timeout --kill-after=5s 120s node --test --test-concurrency=3 \
  scripts/auth/protocol.test.mjs scripts/auth/diagnostic.test.mjs scripts/auth/stream-policy.test.mjs
