#!/usr/bin/env bash
# Times every program in benchmarks/ on both engines (release build).
# Usage: scripts/bench.sh [runs]   (default 3 runs; the best time is shown)
set -euo pipefail
cd "$(dirname "$0")/.."
runs="${1:-3}"
cargo build --release -q -p sapp_cli
printf "| Program | Tree-walker (s) | VM (s) | VM speed-up |\n|---|---|---|---|\n"
for f in benchmarks/*.sapp; do
  best() {
    local engine=$1 b=999
    for _ in $(seq "$runs"); do
      local s e
      s=$(date +%s.%N)
      ./target/release/sapp run "$engine" "$f" > /dev/null
      e=$(date +%s.%N)
      b=$(echo "t=$e - $s; if (t < $b) t else $b" | bc -l)
    done
    printf "%.3f" "$b"
  }
  ev=$(best --eval)
  vm=$(best --vm)
  printf "| \`%s\` | %s | %s | %.2f× |\n" "$(basename "$f")" "$ev" "$vm" "$(echo "$ev / $vm" | bc -l)"
done
