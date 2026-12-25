#!/usr/bin/env bash
# Every check of the Windows app that can run on any computer: types, build,
# unit tests, the Rust side, and the browser stories against the real server.
set -uo pipefail
cd "$(dirname "$0")/.."
[ -d /opt/homebrew/opt/rustup/bin ] && export PATH="/opt/homebrew/opt/rustup/bin:$PATH"

logs=$(mktemp -d)
trap 'rm -rf "$logs"' EXIT
names=()
pids=()
failed=0

start() {
  local name=$1 folder=$2
  shift 2
  (cd "$folder" && "$@") >"$logs/$name" 2>&1 &
  names+=("$name")
  pids+=($!)
}
finish() {
  for i in "${!pids[@]}"; do
    if wait "${pids[$i]}"; then
      echo "PASS ${names[$i]}"
    else
      failed=1
      echo "FAIL ${names[$i]}"
      grep -vE '^ +(Compiling|Checking|Downloaded|Downloading|Blocking)' "$logs/${names[$i]}"
    fi
  done
  names=()
  pids=()
}

app=apps/windows
start format $app/src-tauri cargo fmt --check
start build $app/ui npm run build
start unit $app/ui npm test
start server . cargo build --locked -p ha-server
finish
# The browser needs a quiet computer, so it shares only with the small Rust build.
start stories $app/ui npm run e2e -- --workers=3
start rust $app/src-tauri bash -c 'cargo clippy --locked --all-targets -j 2 -- -D warnings && cargo test --locked -j 2'
finish
exit "$failed"
