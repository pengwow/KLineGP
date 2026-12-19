#!/usr/bin/env bash
# P17B supplemental real-window workloads (non-gating diagnostic; never changes P7/P8/P10 baselines).
#
# Usage:
#   scripts/p17b_workloads.sh [--out DIR] [--runs N]
#
# Runs release p17b_workloads for zoom, realtime and wide, writing per-run .stdout/.stderr/.time.
# Each workload is self-contained and prints one P17B_WORKLOAD_JSON line. This script only
# collects observations: health_pass is reported but is not used as a CI gate, and a live
# desktop/WindowServer session is required (like the existing fullview gate).
set -euo pipefail

ROOT="$(dirname "$0")/.."
cd "$ROOT"

OUT="target/p17b-workloads"
RUNS=1
while [[ $# -gt 0 ]]; do
  case "$1" in
    --out)
      [[ $# -ge 2 ]] || { echo "[p17b-workloads] --out requires a directory" >&2; exit 2; }
      OUT="$2"; shift 2 ;;
    --runs)
      [[ $# -ge 2 ]] || { echo "[p17b-workloads] --runs requires a positive integer" >&2; exit 2; }
      RUNS="$2"; shift 2 ;;
    -h|--help)
      sed -n '2,12p' "${BASH_SOURCE[0]}"; exit 0 ;;
    *)
      echo "[p17b-workloads] unknown argument: $1" >&2; exit 2 ;;
  esac
done
if ! [[ "$RUNS" =~ ^[1-9][0-9]*$ ]]; then
  echo "[p17b-workloads] --runs must be a positive integer: $RUNS" >&2
  exit 2
fi
mkdir -p "$OUT"

TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
export CARGO_TARGET_DIR="$TARGET_DIR"
machine="$(uname -srm)"
if command -v sysctl >/dev/null 2>&1; then
  cpu="$(sysctl -n machdep.cpu.brand_string 2>/dev/null || true)"
  [[ -n "$cpu" ]] && machine="$machine $cpu"
fi
export KLINE_GP_P17B_MACHINE="$machine"

echo "[p17b-workloads] building release example; out=$OUT runs=$RUNS machine=$machine"
cargo build --release -p klinegp-gpui --example p17b_workloads > "$OUT/build.log" 2>&1
BIN="$TARGET_DIR/release/examples/p17b_workloads"
if [[ ! -x "$BIN" ]]; then
  echo "[p17b-workloads] missing release binary: $BIN" >&2
  exit 2
fi

for workload in zoom realtime wide; do
  for ((i=1; i<=RUNS; i++)); do
    stdout="$OUT/${workload}-run${i}.stdout"
    stderr="$OUT/${workload}-run${i}.stderr"
    timing="$OUT/${workload}-run${i}.time"
    echo "[p17b-workloads] run workload=$workload run=$i/$RUNS"
    set +e
    /usr/bin/time -l -o "$timing" "$BIN" --workload "$workload" > "$stdout" 2> "$stderr"
    rc=$?
    set -e
    if [[ $rc -ne 0 ]]; then
      echo "[p17b-workloads] $workload run$i failed rc=$rc; stderr tail:" >&2
      tail -20 "$stderr" >&2 || true
      exit 2
    fi
    if ! grep -aq '^P17B_WORKLOAD_JSON ' "$stdout"; then
      echo "[p17b-workloads] $workload run$i produced no P17B_WORKLOAD_JSON" >&2
      exit 2
    fi
    grep -a '^P17B_WORKLOAD_JSON ' "$stdout" | tail -1 | python3 -c 'import json,sys
line = sys.stdin.read().strip()
if not line:
    raise SystemExit("missing JSON")
r = json.loads(line.split(" ", 1)[1])
print(f"[p17b-workloads] result workload={r["workload"]} actual={r["width"]:.0f}x{r["height"]:.0f} frames={r["frames"]} p50_us={r["p50_us"]:.1f} p95_us={r["p95_us"]:.1f} health_pass={r["health_pass"]}")'
  done
done
echo "[p17b-workloads] complete: $OUT"
