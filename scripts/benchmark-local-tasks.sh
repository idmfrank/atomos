#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
umask 077
cargo build --locked --offline --release -p atomos-tools --bin atomos-tools
cargo build --locked --offline --release -p atomos-tasks --features local-tools --example local_task_bench
target="$(realpath -m "${CARGO_TARGET_DIR:-$PWD/target}")"
fixture="$(mktemp -d)"
filesystem="$(findmnt -n -o FSTYPE -T "$fixture")"
[[ "$filesystem" != tmpfs ]] || { echo "Persistent TMPDIR required." >&2; exit 1; }
echo "LOCAL_TASK_BENCH filesystem=$filesystem"
trap 'rm -rf -- "$fixture"' EXIT
"$target/release/examples/local_task_bench" "$fixture" "$target/release/atomos-tools"
