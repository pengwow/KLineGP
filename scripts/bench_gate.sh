#!/usr/bin/env bash
# P7 场景构建性能门禁：release 基准示例 + 固定机器基线 + 15% P95 回归阻断。
# 用法：
#   scripts/bench_gate.sh                         # 用 docs/benchmarks/p7-baseline.json 门禁
#   scripts/bench_gate.sh --update                # 在本机重新生成基线文件
#   scripts/bench_gate.sh --baseline PATH         # 指定基线
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

MODE="gate"
BASELINE="docs/benchmarks/p7-baseline.json"
while [[ $# -gt 0 ]]; do
  case "$1" in
    --update) MODE="update"; shift ;;
    --baseline)
      [[ $# -ge 2 ]] || { echo "[bench-gate] --baseline requires a path" >&2; exit 2; }
      BASELINE="$2"; shift 2 ;;
    -h|--help) sed -n '2,8p' "${BASH_SOURCE[0]}"; exit 0 ;;
    *) echo "[bench-gate] unknown argument: $1" >&2; exit 2 ;;
  esac
done

TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
export CARGO_TARGET_DIR="$TARGET_DIR"

# 固定机器标识：OS/架构/内核 + macOS CPU 型号（Linux 取 /proc/cpuinfo model name）。
machine="$(uname -srm)"
if command -v sysctl >/dev/null 2>&1; then
  cpu="$(sysctl -n machdep.cpu.brand_string 2>/dev/null || true)"
  [[ -n "$cpu" ]] && machine="$machine $cpu"
elif [[ -r /proc/cpuinfo ]]; then
  cpu="$(awk -F': ' '/model name/ {print $2; exit}' /proc/cpuinfo)"
  [[ -n "$cpu" ]] && machine="$machine $cpu"
fi
export KLINE_GP_BENCH_MACHINE="$machine"

echo "[bench-gate] mode=$MODE machine=$machine"
cargo build --release -p klinegp-gpui --example p7_bench
BIN="$TARGET_DIR/release/examples/p7_bench"
if [[ "$MODE" == "update" ]]; then
  mkdir -p "$(dirname "$BASELINE")"
  exec "$BIN" --write-baseline "$BASELINE"
fi
if [[ ! -f "$BASELINE" ]]; then
  echo "[bench-gate] baseline missing: $BASELINE; run scripts/bench_gate.sh --update on the fixed baseline machine" >&2
  exit 2
fi
exec "$BIN" --baseline "$BASELINE" --max-regression 0.15
