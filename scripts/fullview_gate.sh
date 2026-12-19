#!/usr/bin/env bash
# P10 真实窗口 1M 全览帧工作门禁：release `p10_fullview_bench`（1,000,000 bar、bar_width=MIN_BAR_WIDTH=0.001、
# 默认 4 pane/5 指标、7 Overlay、420 帧小步平移）→ FULLVIEW_BENCH_JSON；固定机器基线 + P95 退化 >15% 阻断。
# 需要已登录且未锁屏的 macOS 桌面/WindowServer（与 headless p7_bench / p8_scale_bench 不同）。
# 用法：
#   scripts/fullview_gate.sh                         # 用 docs/benchmarks/p10-fullview-baseline.json 门禁
#   scripts/fullview_gate.sh --update                # 在本机重新生成 1M 真实窗口基线
#   scripts/fullview_gate.sh --baseline PATH         # 指定基线
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

MODE="gate"
BASELINE="docs/benchmarks/p10-fullview-baseline.json"
while [[ $# -gt 0 ]]; do
  case "$1" in
    --update) MODE="update"; shift ;;
    --baseline)
      [[ $# -ge 2 ]] || { echo "[fullview-gate] --baseline requires a path" >&2; exit 2; }
      BASELINE="$2"; shift 2 ;;
    -h|--help) sed -n '2,10p' "${BASH_SOURCE[0]}"; exit 0 ;;
    *) echo "[fullview-gate] unknown argument: $1" >&2; exit 2 ;;
  esac
done

TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
export CARGO_TARGET_DIR="$TARGET_DIR"

# 与 scripts/bench_gate.sh / frame_gate.sh 相同的固定机器标识（OS/架构 + CPU 型号）。
machine="$(uname -srm)"
if command -v sysctl >/dev/null 2>&1; then
  cpu="$(sysctl -n machdep.cpu.brand_string 2>/dev/null || true)"
  [[ -n "$cpu" ]] && machine="$machine $cpu"
elif [[ -r /proc/cpuinfo ]]; then
  cpu="$(awk -F': ' '/model name/ {print $2; exit}' /proc/cpuinfo)"
  [[ -n "$cpu" ]] && machine="$machine $cpu"
fi
export KLINE_GP_FULLVIEW_BENCH_MACHINE="$machine"

echo "[fullview-gate] mode=$MODE machine=$machine"
cargo build --release -p klinegp-gpui --example p10_fullview_bench
BIN="$TARGET_DIR/release/examples/p10_fullview_bench"
LOG="$(mktemp "${TMPDIR:-/tmp}/klinegp-fullview-bench.XXXXXX")"
trap 'rm -f "$LOG"' EXIT
if ! "$BIN" > "$LOG" 2>&1; then
  echo "[fullview-gate] p10_fullview_bench failed; tail of output:" >&2
  tail -30 "$LOG" >&2 || true
  exit 2
fi
line="$(grep -a '^FULLVIEW_BENCH_JSON ' "$LOG" | tail -1 || true)"
if [[ -z "$line" ]]; then
  echo "[fullview-gate] no FULLVIEW_BENCH_JSON in output; tail:" >&2
  tail -30 "$LOG" >&2 || true
  exit 2
fi
json="${line#FULLVIEW_BENCH_JSON }"
python3 - "$json" "$MODE" "$BASELINE" <<'PY'
import datetime, json, math, os, sys

raw, mode, baseline_path = sys.argv[1:4]
try:
    report = json.loads(raw)
except Exception as error:
    print(f'[fullview-gate] malformed FULLVIEW_BENCH_JSON: {error}', file=sys.stderr)
    sys.exit(2)
if report.get('schema') != 'klinegp.fullview_bench.v1' or report.get('metric') != 'frame_work_us' or report.get('unit') != 'us':
    print('[fullview-gate] unexpected schema/metric/unit in fullview benchmark output', file=sys.stderr)
    sys.exit(2)
p95 = report.get('p95_us')
if not isinstance(p95, (int, float)) or not math.isfinite(p95) or p95 <= 0:
    print(f'[fullview-gate] invalid current p95_us: {p95!r}', file=sys.stderr)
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
    print(f'FULLVIEW_BENCH_JSON {flat}')
    print(f'[fullview-gate] wrote baseline {baseline_path} machine={report.get("machine")} p95_us={p95:.2f}')
    sys.exit(0)
try:
    with open(baseline_path, encoding='utf-8') as handle:
        baseline = json.load(handle)
except FileNotFoundError:
    print(f'[fullview-gate] baseline missing: {baseline_path}; run scripts/fullview_gate.sh --update on the fixed baseline machine', file=sys.stderr)
    sys.exit(2)
except Exception as error:
    print(f'[fullview-gate] invalid baseline JSON {baseline_path}: {error}', file=sys.stderr)
    sys.exit(2)
if baseline.get('schema') != 'klinegp.fullview_bench.v1' or baseline.get('metric') != 'frame_work_us' or baseline.get('unit') != 'us':
    print(f'[fullview-gate] baseline schema/metric/unit mismatch in {baseline_path}', file=sys.stderr)
    sys.exit(2)
if baseline.get('machine') != report.get('machine'):
    print(f'[fullview-gate] baseline machine mismatch: baseline={baseline.get("machine")!r} current={report.get("machine")!r}; generate a fixed baseline on this machine', file=sys.stderr)
    sys.exit(4)
base_p95 = baseline.get('p95_us')
if not isinstance(base_p95, (int, float)) or not math.isfinite(base_p95) or base_p95 <= 0:
    print(f'[fullview-gate] baseline p95_us invalid: {base_p95!r}', file=sys.stderr)
    sys.exit(2)
limit = base_p95 * 1.15
regression_pct = (p95 / base_p95 - 1.0) * 100.0
health = bool(report.get('pass'))
passed = p95 <= limit and health
print(f'FULLVIEW_BENCH_JSON {flat}')
print(
    f'[fullview-gate] gate={"PASS" if passed else "FAIL"} baseline_p95_us={base_p95:.2f} current_p95_us={p95:.2f} '
    f'limit_us={limit:.2f} regression_pct={regression_pct:+.2f} max_regression_pct=15.00 health_pass={health} path={baseline_path}'
)
sys.exit(0 if passed else 3)
PY
