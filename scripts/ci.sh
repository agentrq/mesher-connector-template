#!/usr/bin/env bash
# Runs the checks CI runs, for the connector at the root and every crate
# under examples/:
#
#   scripts/ci.sh [fmt|clippy|test|build]...   (no job: all of them)
#
# fmt: cargo fmt --check. clippy: on the host and on wasm32-wasip2, warnings
# are errors. test: cargo test on the host. build: the wasm32-wasip2 release
# build, which also checks manifest.json (mesher_sdk::manifest! fails the
# build on a broken manifest). Every crate shares one target directory.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"

crates=(.)
for manifest in examples/*/Cargo.toml; do
  [ -f "$manifest" ] && crates+=("$(dirname "$manifest")")
done

# each <subcommand> [args...]: runs it for every crate.
each() {
  local command="$1"
  shift
  for crate in "${crates[@]}"; do
    echo "== $crate: cargo $command $*" >&2
    cargo "$command" --manifest-path "$crate/Cargo.toml" "$@"
  done
}

job() {
  case "$1" in
    fmt) each fmt --check ;;
    clippy)
      each clippy --locked --all-targets -- -D warnings
      each clippy --locked --target wasm32-wasip2 -- -D warnings
      ;;
    test) each test --locked ;;
    build) each build --locked --release --target wasm32-wasip2 ;;
    *) echo "unknown job $1: use fmt, clippy, test or build" >&2; exit 2 ;;
  esac
}

[ $# -gt 0 ] || set -- fmt clippy test build
for name in "$@"; do job "$name"; done
