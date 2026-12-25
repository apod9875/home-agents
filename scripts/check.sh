#!/usr/bin/env bash
# Format check, lint and every Rust test. Lint and tests run side by side, and
# each test file runs as its own process. Uses about half the CPU cores for each.
set -uo pipefail
cd "$(dirname "$0")/.."
[ -d /opt/homebrew/opt/rustup/bin ] && export PATH="/opt/homebrew/opt/rustup/bin:$PATH"

cores=$(getconf _NPROCESSORS_ONLN)
jobs=$((cores > 1 ? cores / 2 : 1))
logs=$(mktemp -d)
trap 'rm -rf "$logs"' EXIT
failed=0

cargo fmt --all --check || failed=1

# A separate target folder, so lint and build don't wait for each other.
CARGO_TARGET_DIR=target/lint cargo clippy --locked --workspace --all-targets -j "$jobs" -- -D warnings \
  >"$logs/lint" 2>&1 &
lint=$!

if cargo test --locked --workspace --no-run -j "$jobs" >"$logs/build" 2>&1; then
  names=(unit)
  cargo test --locked --workspace --lib --bins >"$logs/unit" 2>&1 &
  pids=($!)
  for file in server/tests/*.rs crates/*/tests/*.rs e2e/tests/*.rs; do
    name=$(basename "$file" .rs)
    folder=$(dirname "$(dirname "$file")")
    names+=("$name")
    cargo test --locked --manifest-path "$folder/Cargo.toml" --test "$name" >"$logs/$name" 2>&1 &
    pids+=($!)
  done
  for i in "${!pids[@]}"; do
    if wait "${pids[$i]}"; then
      echo "PASS ${names[$i]}: $(grep -c '^test .* ok$' "$logs/${names[$i]}") tests"
    else
      failed=1
      echo "FAIL ${names[$i]}"
      grep -vE '^test .* ok$|^ +(Compiling|Finished|Running)' "$logs/${names[$i]}"
    fi
  done
else
  failed=1
  echo "FAIL build"
  grep -vE '^ +(Compiling|Downloaded|Downloading|Blocking)' "$logs/build"
fi

if wait "$lint"; then
  echo "PASS lint"
else
  failed=1
  echo "FAIL lint"
  grep -vE '^ +(Compiling|Checking|Downloaded|Downloading|Blocking)' "$logs/lint"
fi
exit "$failed"
