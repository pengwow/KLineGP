#!/usr/bin/env bash
# P8 真实窗口帧工作门禁：release `basic_candles --frame-bench`（100k bar、默认 4 pane/5 指标、7 Overlay、
# 420 帧程序化平移）→ FRAME_BENCH_JSON；固定机器基线 + P95 退化 >15% 阻断。
# 需要已登录且未锁屏的 macOS 桌面/WindowServer（与 headless p7_bench 不同）。
# 用法：
#   scripts/frame_gate.sh                         # 用 docs/benchmarks/p8-frame-baseline.json 门禁
#   scripts/frame_gate.sh --update                # 在本机重新生成基线
#   scripts/frame_gate.sh --baseline PATH         # 指定基线
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

MODE="gate"
BASELINE="docs/benchmarks/p8-frame-baseline.json"
while [[ $# -gt 0 ]]; do
  case "$1" in
    --update) MODE="update"; shift ;;
    --baseline)
      [[ $# -ge 2 ]] || { echo "[frame-gate] --baseline requires a path" >&2; exit 2; }
      BASELINE="$2"; shift 2 ;;
    -h|--help) sed -n '2,8p' "${BASH_SOURCE[0]}"; exit 0 ;;
    *) echo "[frame-gate] unknown argument: $1" >&2; exit 2 ;;
  esac
done

TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
export CARGO_TARGET_DIR="$TARGET_DIR"

# 与 scripts/bench_gate.sh 相同的固定机器标识（OS/架构 + CPU 型号）。
machine="$(uname -srm)"
if command -v sysctl >/dev/null 2>&1; then
  cpu="$(sysctl -n machdep.cpu.brand_string 2>/dev/null || true)"
  [[ -n "$cpu" ]] && machine="$machine $cpu"
elif [[ -r /proc/cpuinfo ]]; then
  cpu="$(awk -F': ' '/model name/ {print $2; exit}' /proc/cpuinfo)"
  [[ -n "$cpu" ]] && machine="$machine $cpu"
fi
export KLINE_GP_FRAME_BENCH_MACHINE="$machine"

echo "[frame-gate] mode=$MODE machine=$machine"
cargo build --release -p klinegp-gpui --example basic_candles
BIN="$TARGET_DIR/release/examples/basic_candles"
LOG="$(mktemp "${TMPDIR:-/tmp}/klinegp-frame-bench.XXXXXX")"
trap 'rm -f "$LOG"' EXIT
if ! "$BIN" --frame-bench > "$LOG" 2>&1; then
  echo "[frame-gate] basic_candles --frame-bench failed; tail of output:" >&2
  tail -30 "$LOG" >&2 || true
  exit 2
fi
line="$(grep -a '^FRAME_BENCH_JSON ' "$LOG" | tail -1 || true)"
if [[ -z "$line" ]]; then
  echo "[frame-gate] no FRAME_BENCH_JSON in output; tail:" >&2
  tail -30 "$LOG" >&2 || true
  exit 2
fi
json="${line#FRAME_BENCH_JSON }"
python3 - "$json" "$MODE" "$BASELINE" <<'PY'
import datetime, json, math, os, sys

raw, mode, baseline_path = sys.argv[1:4]
try:
    report = json.loads(raw)
except Exception as error:
    print(f'[frame-gate] malformed FRAME_BENCH_JSON: {error}', file=sys.stderr)
    sys.exit(2)
if report.get('schema') != 'klinegp.frame_bench.v1' or report.get('metric') != 'frame_work_us' or report.get('unit') != 'us':
    print('[frame-gate] unexpected schema/metric/unit in frame benchmark output', file=sys.stderr)
    sys.exit(2)
p95 = report.get('p95_us')
if not isinstance(p95, (int, float)) or not math.isfinite(p95) or p95 <= 0:
    print(f'[frame-gate] invalid current p95_us: {p95!r}', file=sys.stderr)
    sys.exit(2)
report['threshold_pct'] = 15.0
flat = json.dumps(report, ensure_ascii=False, separators=(',', ':'))
if mode == 'update':
    report['captured_on'] = datetime.date.today().isoformat()
    parent = os.path.dirname(baseline_path)
    if parent:
        os.makedirs(parent, exist_ok=True)
    with open(baseline_path, 'w', encoding='utf-8') as handle:
        json.dump(report, handle, ensure_ascii=False, indent=2)
        handle.write('\n')
    print(f'FRAME_BENCH_JSON {flat}')
    print(f'[frame-gate] wrote baseline {baseline_path} machine={report.get("machine")} p95_us={p95:.2f}')
    sys.exit(0)
try:
    with open(baseline_path, encoding='utf-8') as handle:
        baseline = json.load(handle)
except FileNotFoundError:
    print(f'[frame-gate] baseline missing: {baseline_path}; run scripts/frame_gate.sh --update on the fixed baseline machine', file=sys.stderr)
    sys.exit(2)
except Exception as error:
    print(f'[frame-gate] invalid baseline JSON {baseline_path}: {error}', file=sys.stderr)
    sys.exit(2)
if baseline.get('schema') != 'klinegp.frame_bench.v1' or baseline.get('metric') != 'frame_work_us' or baseline.get('unit') != 'us':
    print(f'[frame-gate] baseline schema/metric/unit mismatch in {baseline_path}', file=sys.stderr)
    sys.exit(2)
if baseline.get('machine') != report.get('machine'):
    print(f'[frame-gate] baseline machine mismatch: baseline={baseline.get("machine")!r} current={report.get("machine")!r}; generate a fixed baseline on this machine', file=sys.stderr)
    sys.exit(4)
base_p95 = baseline.get('p95_us')
if not isinstance(base_p95, (int, float)) or not math.isfinite(base_p95) or base_p95 <= 0:
    print(f'[frame-gate] baseline p95_us invalid: {base_p95!r}', file=sys.stderr)
    sys.exit(2)
limit = base_p95 * 1.15
regression_pct = (p95 / base_p95 - 1.0) * 100.0
health = bool(report.get('pass'))
passed = p95 <= limit and health
print(f'FRAME_BENCH_JSON {flat}')
print(
    f'[frame-gate] gate={"PASS" if passed else "FAIL"} baseline_p95_us={base_p95:.2f} current_p95_us={p95:.2f} '
    f'limit_us={limit:.2f} regression_pct={regression_pct:+.2f} max_regression_pct=15.00 health_pass={health} path={baseline_path}'
)
sys.exit(0 if passed else 3)
PY
