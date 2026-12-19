# KLineGP 性能基线（P7）

> 基线文件：[p7-baseline.json](benchmarks/p7-baseline.json)；生成/门禁脚本：[bench_gate.sh](../scripts/bench_gate.sh)；基准示例：[p7_bench.rs](../crates/klinegp-gpui/examples/p7_bench.rs)；决策记录：[ADR 0002](adr/0002-p7-polish.md) D6。

## 1. 门禁口径与边界

P7 的性能门禁选择设计规格 §7.6 允许的 **场景构建 P95 退化 > 15% 阻断** 分支：

- 指标：`scene_build_us`，单位微秒（µs），只统计 **纯 core 场景构建**（无 GPUI 窗口、无 paint/encode、无 present、无 vsync）。
- 每一帧的完整构建链路：`solve_layout` → 指标 `sync_all` → `autoscale_price` / `autoscale_outputs` → 价格/时间刻度 → pane 背景/网格 → K 线 → 指标线/柱 → 轴 → 图例 → Overlay → `SceneBuilder::finish()`。布局、自缩放、刻度、图例、画线均计入。
- 不包含：`KLineChartView` 的 GPUI element prepaint/paint、文本 shaping cache 命中率、窗口 frame interval、GPU present、crosshair（基准未注入十字光标）与加载横幅。
- 这是 **headless 场景构建基线**，不是真实窗口的 frame P95；二者口径不同，不能直接拿绝对数比较（历史窗口数据见 §6）。

## 2. 固定工作负载

| 项 | 取值 |
|---|---|
| 数据 | 100,000 根 1 分钟合成 bar（SplitMix64 固定种子 `0x4B4C494E45475000`，从 100 起随机游走，含 volume） |
| 视口 | 逻辑 1280×720，bar 宽 8.0，右留白 8%，每帧右边界左移 0.37 bar（模拟平移） |
| 布局 | `ChartLayout::analysis_default()`：1 主图 + 3 副图，共 4 pane |
| 指标 | `default_analysis_indicators()`：5 个指标绑定（与产品默认一致） |
| Overlay | 7 种全部可见（TrendLine / Ray / HorizontalLine / VerticalLine / Rect / Fibonacci / FibRetracement），锚点位于末尾 600 根 bar 内，其中 id=5 为选中态 |
| 主题/格式 | `Theme::dark()`，`DisplayOptions::default()`（千分位 + 小数折叠 + UTC） |
| 预热 | 30 帧（不计入统计） |
| 采样 | 600 帧（视口逐帧平移） |
| 重复 | 每个采样帧重复构建 16 次，取 **最小值 best-of-16** 作为一个样本（压低微秒级计时的调度/中断噪声，衡量计算成本而非主机抖动）；随后对 600 个样本取 nearest-rank P50/P95/P99 与 max、mean |

## 3. 环境

| 项 | 值 |
|---|---|
| 机器标识（写入基线） | `Darwin 27.2.0 arm64 Apple M4` |
| OS | macOS 27.2.1（Build 26B131），内核 Darwin 27.2.0 |
| CPU / 内存 / 逻辑核 | Apple M4 / 16 GiB / 10 |
| Rust | rustc 1.100.0（0ef1bc386 2026-11-09）/ cargo 1.100.0 |
| 构建 | `cargo build --release -p klinegp-gpui --example p7_bench` |
| 目标目录 | `CARGO_TARGET_DIR=$HOME/.cache/klinegp-target` |
| 采样时环境 | 本机开发桌面，存在并行开发/测试进程；因此用 best-of-16 并见 §5 复测离散度 |

## 4. 实测基线（2026-12-19，`docs/benchmarks/p7-baseline.json`）

| 指标 | 值（µs） |
|---|---:|
| P50 | 31.96 |
| **P95（门禁值）** | **33.42** |
| P99 | 33.83 |
| max | 34.21 |
| mean | 32.08 |

辅助字段：`frames=600`、`warmup_frames=30`、`repeats_per_frame=16`、`bars=100000`、`panes=4`、`indicators=5`、`overlays=7`、`last_frame_prims=750`、`aggregation="per-frame best-of-repeats (minimum), then nearest-rank percentiles"`。完整 JSON 见基线文件与 [bench-baseline-update.log](superpowers/evidence/2026-12-19-p7/bench-baseline-update.log)。

解读：在本机 release 下，一帧 100k 数据、4 pane、5 指标、7 Overlay 的纯场景构建约 32 µs（P95 33.42 µs）。这仅说明 core 场景生成成本很低；真实窗口开销主要在 GPUI prepaint/paint（见 §6）。

## 5. 门禁语义、命令与复跑证据

```sh
export CARGO_TARGET_DIR=$HOME/.cache/klinegp-target

# 1) 在本机重新生成基线（只有固定基线机器才应提交更新）
bash scripts/bench_gate.sh --update

# 2) 门禁：当前 P95 > 基线 P95 × (1 + 0.15) 即阻断
bash scripts/bench_gate.sh
# 或显式：
bash scripts/bench_gate.sh --baseline docs/benchmarks/p7-baseline.json
```

脚本会计算 `KLINE_GP_BENCH_MACHINE`（`uname -srm` + CPU 型号；macOS 取 `machdep.cpu.brand_string`，Linux 取 `/proc/cpuinfo` model name），导出给 `p7_bench`，后者把该标识写入基线/与基线比对。直接运行二进制时也可自行设置该环境变量。

| 条件 | 行为 / 退出码 | 证据 |
|---|---|---|
| 当前 P95 ≤ 基线 × 1.15 | `gate=PASS`，exit 0 | [bench-gate-pass.log](superpowers/evidence/2026-12-19-p7/bench-gate-pass.log) |
| 当前 P95 > 基线 × 1.15 | `gate=FAIL`，exit 3（例：临时把基线 P95 改为 20.00 µs → 上限 23.00 µs，当前 33.38 µs，+66.88%） | [bench-gate-regression-exit3.log](superpowers/evidence/2026-12-19-p7/bench-gate-regression-exit3.log) |
| 基线 machine 与当前 machine 不同 | 提示重新生成基线，exit 4 | [bench-gate-machine-exit4.log](superpowers/evidence/2026-12-19-p7/bench-gate-machine-exit4.log) |
| 基线 JSON 非法 / schema/metric/unit 不匹配 / 缺数值 p95 | exit 2（例：截断 JSON） | [bench-gate-invalid-exit2.log](superpowers/evidence/2026-12-19-p7/bench-gate-invalid-exit2.log) |
| 参数非法（未知参数、缺值、`--max-regression` 非有限或为负） | usage/错误，exit 2 | `p7_bench --help`、源码 `main` 参数解析 |

基线生成：`bash scripts/bench_gate.sh --update`（日志 [bench-baseline-update.log](superpowers/evidence/2026-12-19-p7/bench-baseline-update.log)）。`--update` 不跑门禁，只写当前测量并打印 `BENCH_JSON`。

复测离散度（同一二进制/同一基线，开发桌面并行负载下）：连续 4 次 `bash scripts/bench_gate.sh` 的当前 P95 分别为 **33.62 / 35.42 / 33.75 / 35.83 µs**（相对基线 +0.63% / +5.99% / +1.00% / +7.24%），全部 PASS；最终保存的 pass 日志为 33.46 µs（+0.13%）。注意这些数字是门禁值，不是新基线。

## 6. 与其他性能数据的口径区别（历史/互补）

| 数据 | 口径 | 数值 | 说明 |
|---|---|---|---|
| P0（ADR 0001） | 真实窗口 release，100k bar，拖动 361 帧（6 s），`frame_work_us`（scene build + paint encode，不含 present） | P95 ≈ 1.03 ms（复测 0.526 ms） | 单 pane、无 P4 多 pane/P6 Overlay；仅作 GPUI 渲染成本量级参考 |
| P4 报告 | release `--pan-sweep-only`，420 帧，4 pane，`frame_work_us` | P95 3.50 ms（阈值 16.7 ms）；scene build 0.332 ms；paint 3.06 ms | 真实窗口/自动驱动，paint 占主导；与 P7 headless 场景构建不可直接比 |
| P5 报告 | release 真实窗口 60 s 实时 100 tick/s，`frame_work_us` | P95 3189.6 µs（阈值 18 ms） | 含实时指标重算与 paint；见 P5 报告与证据 |
| **P7 本文件** | release headless core 场景构建，100k bar、4 pane、5 指标、7 Overlay、600 帧，best-of-16 后 P95 | **33.42 µs** | 只测场景生成；不含 GPUI paint、present、窗口事件；作为可阻断的快速回归门禁 |

结论：P7 的 33 µs 与 P0/P4/P5 的毫秒级 `frame_work_us` **不矛盾也不可相互替代**。P7 门禁擅长快速发现 core 场景构建/布局/指标/刻度代码的计算回归；真实帧率的 P95 门禁（`frame_work_us`）仍需固定硬件上的真实窗口基准，列入后续工作。

## 7. CI

`.github/workflows/ci.yml` 含两个 job：

- `test`（`macos-latest`）：`cargo fmt --all -- --check`、workspace clippy、gpui feature clippy、workspace 测试、gpui feature 测试（含 `p7_polish`）、依赖守卫（core 不得依赖 gpui；仅单一 `gpui v0.3.0`；无重复 gpui）。
- `benchmark`（`runs-on: [self-hosted, macOS, arm64, klinegp-baseline]`）：在带有已登记标签的固定硬件 runner 上执行 `bash scripts/bench_gate.sh --baseline docs/benchmarks/p7-baseline.json`。基线机器不同不能比较（脚本会 exit 4），所以不能用托管 runner 冒充；未注册该 runner 时此 job 只是等待/不运行，不会显示通过。

说明：本次交付在本地完成脚本/工作流与负向/正向门禁实测，未在 GitHub 远端触发 Actions（无远端 runner 与推送）；CI 的实际运行结果需推送后由托管/自托管 runner 产生。

## 8. 重新生成基线与限制

- 仅在同一固定机器、同一工具链下 `bash scripts/bench_gate.sh --update` 并提交 `docs/benchmarks/p7-baseline.json`；更换 CPU/OS/编译器/关键依赖后必须重新基线。
- 采样应在机器相对空闲时进行；best-of-16 已能抵抗一般调度噪声，但严重后台负载/降频仍可能让门禁误报。复测时若接近 15% 边界，先确认无并行构建再复跑。
- 合成数据是固定种子的随机游走，不代表所有真实行情（跳空、稀疏、极端值）；视口 1280×720、bar 宽 8 只覆盖默认平移，不覆盖缩放/极小 bar 宽 LOD 压力。
- 工作负载覆盖 7 种 Overlay 的可见绘制路径、4 pane、默认 5 指标；不覆盖参数对话框、图例交互命中、加载横幅、主题 light、显式 symbol 精度/非 UTC 时区选项（这些由功能测试覆盖）。
- 指标已用 `black_box` 防止 finish/读数被优化掉；未启用 PGO/LTO/CPU 特定 flags，与默认 release 构建一致。
- 本门禁不替代真实窗口帧率门禁；后者（`frame_work_us` P95、固定硬件）仍是后续工作，见 ADR 0002 限制。
