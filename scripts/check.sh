#!/usr/bin/env bash
# Single check command: mirrors CI (fmt, then workspace tests with doctests).
# Prints one line per step; on failure prints the last 30 lines of that step.
set -u
cd "$(dirname "$0")/.."

run() {
  local name=$1; shift
  local log
  log=$(mktemp)
  if "$@" >"$log" 2>&1; then
    echo "ok   $name"
    rm -f "$log"
  else
    echo "FAIL $name"
    tail -n 30 "$log"
    rm -f "$log"
    exit 1
  fi
}

run "cargo fmt --all -- --check" cargo fmt --all -- --check
run "cargo test --locked --workspace" cargo test --locked --workspace
