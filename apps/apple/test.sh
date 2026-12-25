#!/usr/bin/env bash
# Tests the shared Swift package against the real server. Needs Rust and Swift 6.2 or later.
set -euo pipefail
cd "$(dirname "$0")/../.."
[ -d /opt/homebrew/opt/rustup/bin ] && export PATH="/opt/homebrew/opt/rustup/bin:$PATH"
cargo build --locked -q -p ha-server
flags=()
tools=$(xcode-select -p)
if [[ $tools == */CommandLineTools ]]; then
  # Without Xcode, Swift doesn't look for its testing library where it is.
  flags=(-Xswiftc -F"$tools/Library/Developer/Frameworks" -Xlinker -F"$tools/Library/Developer/Frameworks"
    -Xlinker -rpath -Xlinker "$tools/Library/Developer/Frameworks" -Xlinker -rpath -Xlinker "$tools/Library/Developer/usr/lib")
fi
swift test --package-path apps/apple/HomeAgentsKit ${flags[@]+"${flags[@]}"}
