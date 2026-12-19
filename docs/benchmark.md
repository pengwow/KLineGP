# KLineGP 性能基线（P7–P17）

> P7 headless 基线：[p7-baseline.json](benchmarks/p7-baseline.json)；生成/门禁脚本：[bench_gate.sh](../scripts/bench_gate.sh)；基准示例：[p7_bench.rs](../crates/klinegp-gpui/examples/p7_bench.rs)；决策记录：[ADR 0002](adr/0002-p7-polish.md) D6。P8 真实窗口基线：[p8-frame-baseline.json](benchmarks/p8-frame-baseline.json)；门禁脚本：[frame_gate.sh](../scripts/frame_gate.sh)；真实窗口示例：[basic_candles.rs](../crates/klinegp-gpui/examples/basic_candles.rs)（`--frame-bench`）；1M 压力探针：[p8_scale_bench.rs](../crates/klinegp-gpui/examples/p8_scale_bench.rs)；P9 优化与复测：[P9 报告](superpowers/specs/2026-12-19-klinegp-p9-report.md)、[ADR 0004](adr/0004-p9-scale-lod.md)。P10 1M 真实窗口基线：[p10-fullview-baseline.json](benchmarks/p10-fullview-baseline.json)；门禁脚本：[fullview_gate.sh](../scripts/fullview_gate.sh)；真实窗口 1M 示例：[p10_fullview_bench.rs](../crates/klinegp-gpui/examples/p10_fullview_bench.rs)；P10 报告：[P10 报告](superpowers/specs/2026-12-19-klinegp-p10-report.md)、[ADR 0005](adr/0005-p10-fullview-window.md)。P11 1M 优化与基线刷新：[P11 报告](superpowers/specs/2026-12-19-klinegp-p11-report.md)、[ADR 0006](adr/0006-p11-series-blocks.md)。P12 指标精确列聚合（移除 P9 极端密度近似）：[P12 报告](superpowers/specs/2026-12-19-klinegp-p12-report.md)、[ADR 0007](adr/0007-p12-indicator-exact-columns.md)。P13 精确指标查询缓存与游标式列区间（P12 成本优化，不刷新基线）：[P13 报告](superpowers/specs/2026-12-19-klinegp-p13-report.md)、[ADR 0008](adr/0008-p13-block-query-cache.md)。P14 蜡烛价格自缩放复用 Series 64-bar 块摘要（刷新 1M 真实窗口基线）：[P14 报告](superpowers/specs/2026-12-19-klinegp-p14-report.md)、[ADR 0009](adr/0009-p14-series-autoscale-blocks.md)。P16 预校验 `PriceMapper` 与蜡烛/指标 builder 映射复用（不刷新基线）：[P16 报告](superpowers/specs/2026-12-19-klinegp-p16-report.md)、[ADR 0010](adr/0010-p16-price-mapper.md)。

## 1. 门禁口径与边界

P7 的性能门禁选择设计规格 §7.6 允许的 **场景构建 P95 退化 > 15% 阻断** 分支（headless）；P8 在同一 15% 规则下追加 **真实窗口帧工作 P95（`frame_work_us`）** 的固定机器门禁（§6）与 1M 全览压力探针（§6.1）；P9 优化了 1M 全览的 headless 场景构建，但不改变 P7/P8 的 100k 门禁与基线；P10 在 P9 基础上新增 1M 全览真实窗口帧基准与固定机器门禁（§6.2）；P11 为 Series 增加 64-bar 块摘要并让 Column LOD 精确按块聚合，刷新 1M 真实窗口基线（§6.3）；P12 移除 P9 的极端密度指标近似 LOD，改为摘要精确列聚合（正确性阶段，不刷新基线，§6.4）；P13 为 `OutputBlocks` 增加全局首/末非有限下标与有限 `min/max` 缓存，并把列区间改为游标式计算（成本优化，不刷新基线，§6.5）；P14 让蜡烛价格自缩放复用 Series 完整 64-bar 块的 `min_low`/`max_high` 摘要与增量全局极值缓存（`autoscale_price`/`autoscale_price_with_blocks`），清除每帧 1M bar 的 low/high 逐根扫描，并刷新 1M 真实窗口基线（§6.6）。

- 指标：`scene_build_us`，单位微秒（µs），只统计 **纯 core 场景构建**（无 GPUI 窗口、无 paint/encode、无 present、无 vsync）。
- 每一帧的完整构建链路：`solve_layout` → 指标 `sync_all` → `autoscale_price` / `autoscale_outputs` → 价格/时间刻度 → pane 背景/网格 → K 线 → 指标线/柱 → 轴 → 图例 → Overlay → `SceneBuilder::finish()`。布局、自缩放、刻度、图例、画线均计入。
- 不包含：`KLineChartView` 的 GPUI element prepaint/paint、文本 shaping cache 命中率、窗口 frame interval、GPU present、crosshair（基准未注入十字光标）与加载横幅。
- 这是 **headless 场景构建基线**，不是真实窗口的 frame P95；二者口径不同，不能直接拿绝对数比较（P7 历史窗口数据见 §7；P8 真实窗口门禁见 §6；P9 的 1M headless 结果见 §6.1；P10 的 1M 真实窗口结果见 §6.2；P11 优化后的 1M headless 与真实窗口结果见 §6.3；P12 的精确性修正、成本与门禁结果见 §6.4；P13 的查询缓存/游标优化、成本回收与门禁结果见 §6.5；P14 的 Series 块摘要自缩放、成本回收与基线刷新见 §6.6）。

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

## 6. 真实窗口帧门禁（P8–P10）

P7 的 headless 门禁不含 GPUI paint。P8 补齐真实窗口 `frame_work_us`（scene build + paint encode，不含 present/GPU）的固定机器 15% 门禁：

- 驱动：release `basic_candles --frame-bench`。真实 1280×720 窗口（`FrameStats` 报 1280×721、scale_factor=2.0）中，100,000 bar、默认 4 pane/5 指标、7 Overlay、`ChartConfig::default()` + dark；首帧完成后程序化平移 420 帧（每帧 `right -= 3 px / bar_width`，经 core `clamp_viewport`），逐帧读 `FrameStats.frame_work_us`；基准模式 `diagnostics=false` 避免控制台 I/O 干扰。Overlay 锚点位于末尾约 400 根 bar 内，覆盖平移全程中的绘制/裁剪路径。
- 统计：420 帧 nearest-rank P50/P95/P99/max/mean；健康条件为 text cache hit_rate ≥ 0.95、axis_overlaps/overflows=0、paint skipped_total=0 且 `pass=true`。
- 基线文件：[p8-frame-baseline.json](benchmarks/p8-frame-baseline.json)（`schema=klinegp.frame_bench.v1`、metric `frame_work_us`、unit `us`、machine、captured_on=2026-12-19 与完整字段）。
- 脚本：[frame_gate.sh](../scripts/frame_gate.sh)，**需要已登录且未锁屏的 GUI 会话**；`--update` 写基线，默认读 `p8-frame-baseline.json`，`--baseline PATH` 可指定基线。门限固定为 15%。

| 项 | 基线（2026-12-19，Apple M4 / macOS 27.2.1，release） |
|---|---:|
| 样本 / 平移 | 420 帧；每帧右边界左移 3 px（全程相当于 420 帧 × 3 / 8 ≈ 157.5 bar） |
| 规模 | 100,000 bar / 4 pane / 5 指标 / 7 Overlay；1280×721 logical，scale_factor 2.0 |
| P50 | 3516.54 µs |
| **P95（门禁值）** | **4110.96 µs** |
| P99 | 4254.08 µs |
| max | 4575.92 µs |
| mean | 3226.95 µs |
| P95 scene_build / paint | 362.21 / 3637.21 µs |
| text cache hit / misses | 0.996655 / 60 |
| axis_overlaps / overflows / skipped_total | 0 / 0 / 0 |
| 既有 60fps 帧工作预算（参考） | 16,700 µs；当前 P95 约为预算的 24.6% |

门限 = 4110.958 × 1.15 = 4727.60 µs。实测：

- 正向门禁（[frame-gate-pass.log](superpowers/evidence/2026-12-19-p8/frame-gate-pass.log)）：当前 P95 4097.83 µs（-0.32%），PASS，exit 0。
- 连续复测（[frame-gate-repeatability.log](superpowers/evidence/2026-12-19-p8/frame-gate-repeatability.log)）：P95 = 4074.50 / 4059.50 / 4110.42 µs（-0.89% / -1.25% / -0.01%），全部 PASS。
- 负向（同目录证据）：临时基线 P95=1000.00 µs → 当前 4081.50 > 1150.00，`gate=FAIL`，**exit 3**；machine 不同 **exit 4**；非法 JSON **exit 2**。
- 与 P4 的 3497 µs 历史数字不混用：P8 增加 7 个 Overlay 且关闭诊断输出，基线由当前二进制实测生成；构建/机器/环境见 §3。

### 6.1 百万 bar 全览压力探针（P8–P9，不设门禁）

[`p8_scale_bench.rs`](../crates/klinegp-gpui/examples/p8_scale_bench.rs) 是 headless 纯场景构建探针：1,000,000 根 1 分钟 bar、`MIN_BAR_WIDTH=0.001 px/bar`（全部 1,000,000 根可见，走 Column LOD/全览路径）、4 pane / 5 指标 / 7 Overlay；10 预热 + 60 采样，每帧 1 次构建（不做 best-of-N）。环境同 §3；P8 未优化的历史原始结果见 [scale-1m-probe.json](superpowers/evidence/2026-12-19-p8/scale-1m-probe.json)，P9 优化后的三次结果见 [run1](superpowers/evidence/2026-12-19-p9/scale-1m-p9-run1.json)、[run2](superpowers/evidence/2026-12-19-p9/scale-1m-p9-run2.json)、[run3](superpowers/evidence/2026-12-19-p9/scale-1m-p9-run3.json) 与 [P9 报告](superpowers/specs/2026-12-19-klinegp-p9-report.md)。

P9 在同一 workload/schema 上做了三项优化（详见 [ADR 0004](adr/0004-p9-scale-lod.md)）：

- 蜡烛 Column LOD 用按列下标的 `Vec<Option<Bucket>>` 替代逐 bar `BTreeMap`（极端超宽回退稀疏 `BTreeMap`，精确语义不变）；
- 指标输出新增 64 元素完整块摘要 `OutputBlocks`（只覆盖 committed closed 完整块，forming/边界/尾块回退逐值扫描），autoscale 新增带摘要 API；旧 API 保留且结果精确一致；
- 极端密度（`bar_width < 1.0` 且可见 bar 数 > 像素列数 × 16）折线/柱状图每列取**最右可见 bar**，为近似 LOD；阈值以内（含 100k 默认 bar_width=8）仍走原精确路径。

| 指标 | P8 未优化（单次） | P9 三次中位（范围） |
|---|---:|---:|
| P50 µs | 89,777.21 | 10,130.96（9,888.50–10,615.29） |
| **P95 µs** | **92,301.79** | **10,197.08（10,178.75–10,757.46）** |
| P99 µs | 92,871.13 | 10,422.50（10,330.42–10,789.38） |
| max µs | 92,871.13 | 10,422.50（10,330.42–10,789.38） |
| mean µs | 90,124.42 | 10,132.69（9,949.64–10,504.31） |
| 最后一帧可见 bar / prims | 1,000,000 / 3,129 | 1,000,000 / 3,129（三次均相同） |
| 进程峰值 RSS（`/usr/bin/time -l` maximum resident set size） | 179,912,704 B ≈ 171.58 MiB | 185,761,792 B ≈ 177.16 MiB（185,729,024–185,942,016 B） |
| 总进程耗时（含构造 1M 数据/指标初始化/预热） | 6.74 s | 0.76 s（0.75–1.16 s） |

最后帧分段计时（µs，仅用于定位；字段见 JSON `last_frame_breakdown_us`；P9 取 P95 等于中位的 run2 最后一帧）：

| 分段 | P8 单次 | P9 run2 |
|---|---:|---:|
| sync | 0.5 | 0.25 |
| layout | 0.375 | 0.25 |
| scales_ticks | 9,839.875 | 1,132.958 |
| candles_grid | 19,278.958 | 8,841.916 |
| indicators | 60,556.042 | 113.5 |
| axes_legend | 3.875 | 2.583 |
| overlays | 3.875 | 2.666 |
| finish | 31.291 | 30.375 |

结论：**P9 已把 headless 1M 全览 P95 降到中位 10,197.08 µs（最差一次 10,757.46 µs），为 16.7 ms 预算的 61.1%，全部低于预算；相对 P8 的 92,301.79 µs 降低 88.95%，约 9.05× 提升**。收益来自上述 Column 列桶、autoscale 分块摘要与极端密度列采样；1M 全览的剩余主要成本是蜡烛 Column 遍历（约 8.8 ms）。**边界**：该结果是 headless 纯场景构建，不含 GPUI paint/present，不构成 1M 真实窗口 60fps 承诺；极端密度指标列采样是近似（列内极值/NaN 可能被代表 bar 掩盖），仅用于全览几何，阈值内与 100k 默认路径精确。P9 这个 headless 探针本身仍**不设 CI 门禁/固定基线**（仅作定位与对照）；P10 已补充 1M 真实窗口帧基准与固定机器门禁（§6.2）。P7（headless 100k）与 P8（真实窗口 100k）门禁及各自基线继续有效；P8 报告/ADR 0003 保留为历史记录。

> P12 更新（2026-12-19）：上述 >16 bar/px 的最右代表 bar 近似已被移除；`build_indicator_*` 改为精确逐值语义，带 `OutputBlocks` 的 `*_with_blocks` 变体用摘要精确按列聚合（相同的列内最后有限值、NaN 断线与颜色语义），见 §6.4、[P12 报告](superpowers/specs/2026-12-19-klinegp-p12-report.md) 与 [ADR 0007](adr/0007-p12-indicator-exact-columns.md)。

### 6.2 百万 bar 全览真实窗口帧门禁（P10）

> P11 更新（2026-12-19）：P11 的 Series 块摘要已将本工作负载刷新为 **P95 6,925.041 µs**（门限 7,963.80 µs，见 §6.3）；下方 13,609.292 µs 与后续 P10 正向记录是**刷新前历史**。旧基线保存在 [p10-fullview-baseline-before.json](superpowers/evidence/2026-12-19-p11/p10-fullview-baseline-before.json)。

P10 新增 [`p10_fullview_bench.rs`](../crates/klinegp-gpui/examples/p10_fullview_bench.rs)：在真实 1280×720 窗口中用生产 `KLineChartView` 展示 1,000,000 根 1 分钟 bar，`bar_width = MIN_BAR_WIDTH = 0.001`、全览、默认 4 pane（主图 + VOL/MACD/RSI）、5 指标、7 Overlay（锚点位于末尾约 600 bar）、dark、默认 DisplayOptions。数据/种子/生成公式与 P9 `p8_scale_bench` 相同；实际 FrameStats 报 1280×721、scale_factor=2.0。

- 驱动：首帧完成后程序化推进 420 帧，`right -= 0.05 px / bar_width` = 50 bar/帧，共 21,000 bar / 21 px；起点右留白约 96,000 bar，因此全程主图可见 bar 数 `min = max = last = 1,000,000`（每帧用 core `visible_range` 校验）。小步长是为了在 `bar_width=0.001` 下不越出右留白、避免扫描后期只显示部分数据；P8 100k 的 3 px/帧工作负载不变。
- 指标：`frame_work_us` = render 入口到 paint 结束的 CPU 墙钟耗时（scene build + GPUI paint encode，不含 GPU present/vsync）；420 个扫描样本 nearest-rank P50/P95/P99/max/mean；同时输出 p95 scene_build / scene_shape / paint / indicator_sync、text cache、axis overlaps/overflows、skipped、visible、paint/indicator prims、窗口尺寸/scale。JSON schema **`klinegp.fullview_bench.v1`**（metric `frame_work_us`，unit `us`），输出前缀 `FULLVIEW_BENCH_JSON`。
- 健康/`pass`：frames=420、min visible=1,000,000、7 Overlay、4 pane、5 指标、text cache hit≥0.95、axis overlaps/overflows/skipped=0、`p95_us ≤ 16,700`。

P10 当时的基线（历史；当前基线见 §6.3；`captured_on=2026-12-19`、`threshold_pct=15.0`）：

| 指标 | P10 历史基线（Apple M4 / macOS 27.2.1 / release） |
|---|---:|
| P50 / P95 / P99 / max | 13,024.79 / **13,609.29** / 13,974.54 / 14,604.38 µs |
| mean | 13,133.13 µs |
| p95 scene_build / scene_shape / paint / indicator_sync | 10,855.17 / 10.50 / 2,769.00 / 1.00 µs |
| 最后一帧 visible / paint prims / indicator prims | 1,000,000 / 3,127 / 2,009 |
| text cache hit / misses | 0.998030 / 34 |
| axis overlaps / overflows / skipped_total | 0 / 0 / 0 |

P10 历史门限 = 13,609.292 × 1.15 = **15,650.69 µs**；`pass` 同时要求 p95 ≤ 16,700 µs。

- 正向门禁（[fullview-gate-pass.log](superpowers/evidence/2026-12-19-p10/fullview-gate-pass.log)）：最终二进制 P95 13,565.04 µs（-0.33%），PASS exit 0；复测（[repeat1](superpowers/evidence/2026-12-19-p10/fullview-gate-pass-repeat1.log)、[repeat2](superpowers/evidence/2026-12-19-p10/fullview-gate-pass-repeat2.log)）13,497.50 / 13,619.42 µs（-0.82% / +0.07%），均 PASS。
- 三次带 `/usr/bin/time -l` 的手动测量（[run1](superpowers/evidence/2026-12-19-p10/fullview-run1.json)、[run2](superpowers/evidence/2026-12-19-p10/fullview-run2.json)、[run3](superpowers/evidence/2026-12-19-p10/fullview-run3.json)）：P95 **13,614.50 / 13,552.25 / 13,649.96 µs**，中位 **13,614.50 µs**（16.7 ms 预算的 81.5%，余量 3,085.5 µs）；p95 paint **2,753.96 µs**（低于设计 <3 ms paint encode 参考预算），p95 scene_build 10,836.83 µs、scene_shape 9.92 µs；峰值 RSS 中位 **295,190,528 B ≈ 281.52 MiB**，进程 real 中位 7.29 s。最大样本三次为 14.06 / 15.22 / 19.15 ms（个别离群帧超 16.7 ms），门禁按 P95。
- 负向（同目录证据）：临时基线 p95=1000.00 → 当前 13,602.42 > 1150，`gate=FAIL` **exit 3**；machine 不同 **exit 4**；非法 JSON **exit 2**。
- 与 §6.1 的关系：P9 headless 1M 中位 P95 10,197.08 µs → P10 真实窗口 13,614.50 µs（+33.5%）；增量主要是 GPUI paint 2.75 ms，真实窗口 scene_build 10.84 ms 也略高于 headless 10.20 ms。**这是 headless 优化后的真实窗口测量，不代表 GPU present/vsync 或端到端 1M 60fps 承诺。**
- 门禁脚本 [fullview_gate.sh](../scripts/fullview_gate.sh) 与 [`.github/workflows/ci.yml`](../.github/workflows/ci.yml) 的 `fullview-benchmark` job（`[self-hosted, macOS, arm64, klinegp-baseline, klinegp-gui]`）已建立；只在同机基线与已登录未锁屏 GUI 会话下生效，未注册 runner 时不会假装通过。
- P10 只新增示例/脚本/基线/CI/文档；不改 core 或 P7/P8/P9 既有代码/基线/工作负载。完整限制见 [P10 报告](superpowers/specs/2026-12-19-klinegp-p10-report.md) 与 [ADR 0005](adr/0005-p10-fullview-window.md)。

### 6.3 P11 Series 块摘要与 Column 精确聚合（刷新 1M 基线）

P11 为 `Series` 增加 64-bar 完整 closed 块摘要 `BarBlock`（min_low/max_high/first_open/last_close），在 append/forming roll 时增量维护、`prepend_closed` 后重建；尾块与 forming 不入摘要。`build_candles` 的 Column LOD 在块对齐、整块落在一像素列、块极值可绘时用整块摘要聚合；非对齐/跨列/尾块/forming/非法 scale 回退逐 bar，输出与逐 bar 完全一致。详见 [P11 报告](superpowers/specs/2026-12-19-klinegp-p11-report.md) 与 [ADR 0006](adr/0006-p11-series-blocks.md)。

| 指标 | P9 历史 | P11 headless 三次（中位） | P10 历史真实窗口 | P11 真实窗口三次（中位） |
|---|---:|---:|---:|---:|
| P95 µs | 10,197.08 | **2,574.92**（2,766.21 / 2,544.25 / 2,574.92） | 13,614.50 | **6,910.25**（6,985.63 / 6,910.25 / 6,820.29） |
| P50 µs | 10,130.96 | 2,195.75 | 13,045.17 | 6,532.21 |
| P99 µs | 10,422.50 | 2,911.08（run1 13,304.08 离群） | 13,780.50 | 7,256.33 |
| max µs | 10,757.46 | 2,911.08（run1 13,304.08） | 15,218.79 | 8,170.04 |
| mean µs | 10,132.69 | 2,346.55 | 13,127.16 | 6,415.29 |
| p95 scene_build / paint µs | —（探针只测 core，中位 10,197.08） | — | 10,836.83 / 2,753.96 | 3,772.25 / 3,296.33（shape 12.0、sync 1.25） |
| 峰值 RSS | — | 188,104,704 B ≈ 179.39 MiB | 295,190,528 B ≈ 281.52 MiB | 295,469,056 B ≈ 281.78 MiB |
| 进程 real | — | 0.23 s | 7.29 s | 7.27 s |

- **P11 相对 P9**：1M headless P95 中位 **2,574.92 µs**，降低 **74.75%**（约 3.96×）；最后帧 `candles_grid` 约 **888 µs**（P9 约 8.84 ms），`scales_ticks` 约 1,169 µs。
- **P11 相对 P10**：1M 真实窗口 P95 中位 **6,910.25 µs**，相对旧基线 13,609.292 µs 降低 **49.22%**（约 1.97×），16.7 ms 预算占用 **41.4%**；p95 paint 约 3.25–3.30 ms（GPUI paint 未改，受环境波动；P10 当时约 2.75 ms）。
- 证据：[scale-1m-p11-run1.json](superpowers/evidence/2026-12-19-p11/scale-1m-p11-run1.json)（另 run2/run3）、[fullview-run1.json](superpowers/evidence/2026-12-19-p11/fullview-run1.json)（另 run2/run3 与 `.time`/`.log`）。
- **P11 当时刷新后的基线（历史；该文件现为 P14 的 6,125.292 µs，见 §6.6）** [p10-fullview-baseline.json](benchmarks/p10-fullview-baseline.json)：P95 **6,925.041 µs**（P50 6,531.709、P99 7,262.792、max 7,665.375、mean 6,323.14；p95 build 3,736.625 / shape 12.375 / paint 3,278.375 / sync 1.25 µs），门限 15% = **7,963.80 µs**；旧基线 13,609.292 µs 保存在 [p10-fullview-baseline-before.json](superpowers/evidence/2026-12-19-p11/p10-fullview-baseline-before.json)。
- 正向门禁：[fullview-gate-pass.log](superpowers/evidence/2026-12-19-p11/fullview-gate-pass.log) P95 **6,917.04 µs（-0.12%）PASS**；复测 [repeat1](superpowers/evidence/2026-12-19-p11/fullview-gate-pass-repeat1.log) 7,508.13 µs（+8.42%，max 41.02 ms 离群仍健康 PASS）、[repeat2](superpowers/evidence/2026-12-19-p11/fullview-gate-pass-repeat2.log) 6,941.13 µs（+0.23%）均 PASS。负向：临时基线 p95=1000 → 当前 6,891.92 > 1150，`gate=FAIL` **exit 3**（health_pass=true）；machine 不同 **exit 4**；非法 JSON **exit 2**。
- **精确性**：新增 Series 块摘要单测 + 65,536 bar Column reference 对拍（整块/non-aligned/forming/非法 scale 全跳过）；workspace **425 passed**（P10 423 + 2）、feature **69 passed**；P7/P8 门禁仍 PASS（P11 当轮 P7 37.04/复测 33.71 µs；P8 4,257.92/复测 2,885.96 µs）。
- **限制**：摘要只覆盖完整 closed 块，边界/forming/非法 scale 仍逐 bar；`prepend_closed` O(n) 重建；未改 GPUI paint/指标/autoscale 或公开 bar API；1M `frame_work_us` 不含 GPU present/vsync，P10 的离群 max、同机/同场景限制继续适用。

### 6.4 P12 指标精确像素列聚合（正确性阶段，不刷新基线）

P12 删除 P9 极端密度（`bar_width < 1` 且可见 bar 数 > 像素列数 ×16）的近似分支：旧 `build_indicator_lines` / `build_indicator_histogram` 始终逐值精确列聚合；新增 `*_with_blocks` 接收 `OutputBlocks`，用新增 `first_nonfinite` / `last_nonfinite` 与既有 `last_finite` 摘要复现逐值像素列语义（折线在列内第一次/最后一次 NaN 处断线的点序、柱状图列内最后有限值/Sign/Volume 颜色代表 bar），`view` 与 `p8_scale_bench` 已接入。摘要不满足价格映射前提、尾部/forming 或非法输入时回退逐值精确路径。详见 [P12 报告](superpowers/specs/2026-12-19-klinegp-p12-report.md)、[ADR 0007](adr/0007-p12-indicator-exact-columns.md)。

| 指标 | P11 headless 中位 | P12 headless 三次（中位） | P11 真实窗口中位 | P12 真实窗口三次（中位） |
|---|---:|---|---:|---|
| P95 µs | 2,574.92 | **2,770.29**（3,246.33 / 2,770.29 / 2,521.08） | 6,910.25 | **7,284.13**（7,284.13 / 7,463.96 / 6,880.46） |
| P50 µs | 2,195.75 | 2,458.67 | 6,532.21 | 6,895.00 |
| P99 µs | 2,911.08 | 3,110.83 | 7,256.33 | 7,504.38 |
| max µs | 2,911.08 | 3,110.83 | 8,170.04 | 10,434.58 |
| mean µs | 2,346.55 | 2,507.67 | 6,415.29 | 6,783.96 |
| p95 scene build / paint µs | —（探针） | —（探针） | 3,772.25 / 3,296.33 | 4,259.42 / 3,179.67（shape 12.0、sync 1.25） |
| 最后帧 `indicators` / `candles_grid` µs | —（P11 `indicators` 115.42） | **398.21** / 863.08 | — | — |
| 峰值 RSS | — | 190,218,240 B ≈ 181.41 MiB | 295,469,056 B | 301,350,912 B ≈ 287.39 MiB |
| 进程 real | — | 0.24 s | 7.27 s | 7.28 s |

- **正确性**：旧精确 builder 与摘要 builder 的 Scene/count 逐位对拍（65,536 元素、极端/中等密度、非对齐 range、非整数 plot 宽度、全有限/NaN±Inf/全非有限/长 NaN 段、Log 回退、Volume 越界、只摘要前缀后改动 forming 尾部、invalid 输入）；极端密度 `indicator_scene` 测试原位改为精确语义（列末 NaN → 折线断线 + 柱图回退更早有限柱；列内早于末尾的 NaN 且最右 bar 有限 → 折线必须断为两段）。workspace **429 passed**（P11 425 + 4 项 `block_lod_tests`）、feature **69 passed**。
- **成本/不刷新基线**：1M headless P95 中位较 P11 **+7.59%**（约 +195 µs）；最后帧 `indicators` 中位 **398.21 µs**（P11 115.42 µs）。1M 真实窗口 P95 中位较 P11 **+5.41%**、较当前基线 6,925.041 µs **+5.18%**，仍为 16.7 ms 预算约 **43.6%**。这是用正确性换少量性能，**未刷新基线**：当前 P10 基线仍是 P11 写入的 **P95 6,925.041 µs / 门限 7,963.80 µs**。
- **门禁**：P10 正向 [pass](superpowers/evidence/2026-12-19-p12/fullview-gate-pass.log) **7,185.42 µs（+3.76%）PASS**、[repeat](superpowers/evidence/2026-12-19-p12/fullview-gate-repeat.log) **7,306.92 µs（+5.51%）PASS**（health_pass=true，均低于 7,963.80）；P7 **34.667 / 35.625 µs**（+3.74% / +6.61%，limit 38.43）PASS；P8 **3,413.54 / 4,169.33 µs**（-16.96% / +1.42%，limit 4,727.60）PASS。
- 证据：[p8-scale-run1.json](superpowers/evidence/2026-12-19-p12/p8-scale-run1.json)（另 run2/run3）、[p10-fullview-run1.log](superpowers/evidence/2026-12-19-p12/p10-fullview-run1.log)（另 run2/run3 与 `.time`）、[workspace-tests.log](superpowers/evidence/2026-12-19-p12/workspace-tests.log)、[feature-tests.log](superpowers/evidence/2026-12-19-p12/feature-tests.log)、[deps-guards.log](superpowers/evidence/2026-12-19-p12/deps-guards.log)。
- **限制**：摘要只覆盖 closed 完整块，forming/尾块逐值扫描；旧无摘要 builder 在极端密度下为 O(visible) 精确逐值（不再是 P9 近似快路径）；不改 GPUI paint、布局/autoscale 或依赖，`frame_work_us` 仍不含 present/vsync/GPU frame interval。

> P13 后续（2026-12-19）：P12 暴露的精确指标查询成本已在 P13 优化（`OutputBlocks` 全局首/末非有限下标 + 有限 `min/max` 缓存、完整前缀查询 fast path、游标式列区间）；headless `indicators` 中位从 398.21 µs 降至 142.75 µs，1M headless P95 中位 2,255.71 µs，真实窗口 P95 中位 6,876.71 µs。P13 **未刷新基线**：曾尝试 `fullview_gate.sh --update` 但捕获到 P95 9,887.375 µs 的负载离群，已拒绝并恢复 P11 基线 6,925.041 µs，详见 §6.5。

### 6.5 P13 精确指标查询缓存与游标式列区间（P12 成本优化，不刷新基线）

P13 针对 P12 精确列聚合的性能代价做两类内部优化：`OutputBlocks` 在 `refresh` 时增量维护已摘要完整块的全局首/末非有限下标与有限 `min/max`，`clear` 清空、`truncate` 后 O(blocks) 重建；`any_nonfinite` / `first_nonfinite` / `last_nonfinite` / `min_max` 在完整前缀（含未覆盖 forming 尾部）只读缓存 + 尾部，其他区间保留 P12 的逐块/边界精确扫描，因此 `min_max` 同时加速指标 builder 与 autoscale（`scales_ticks`）。指标 line/histogram 的列区间改为 `column_index_range_from(..., &mut cursor)`：上一列 end 即下一列候选 start，每列只对右边界做一次坐标换算，折线顶点复用当前列号。详见 [P13 报告](superpowers/specs/2026-12-19-klinegp-p13-report.md)、[ADR 0008](adr/0008-p13-block-query-cache.md)。

| 指标 | P12 headless 中位 | P13 headless 三次（中位） | P12 真实窗口中位 | P13 真实窗口三次（中位） |
|---|---:|---|---:|---|
| P95 µs | 2,770.29 | **2,255.71**（2,225.92 / 2,255.71 / 3,359.83） | 7,284.13 | **6,876.71**（6,877.50 / 6,876.71 / 6,810.29） |
| P50 µs | 2,458.67 | 2,136.71 | 6,895.00 | 6,019.42 |
| P99 µs | 3,110.83 | 2,359.88 | 7,504.38 | 7,832.92 |
| max µs | 3,110.83 | 2,359.88 | 10,434.58 | 9,756.58（run2 31,402.21 负载离群） |
| mean µs | 2,507.67 | 2,160.03 | 6,783.96 | 5,977.69 |
| p95 scene build / paint µs | —（探针） | —（探针） | 4,259.42 / 3,179.67（shape 12.0、sync 1.25） | 3,553.88 / 3,429.83（shape 39.42、sync 1.667） |
| 最后帧 `indicators` / `candles_grid` / `scales_ticks` µs | 398.21 / 863.08 / 1,144.88 | **142.75** / 868.63 / 1,052.38 | — | — |
| 峰值 RSS | 190,218,240 B ≈ 181.41 MiB | 190,251,008 B ≈ 181.44 MiB | 301,350,912 B ≈ 287.39 MiB | 301,662,208 B ≈ 287.69 MiB |
| 进程 real | 0.24 s | 0.23 s（run3 0.24 s） | 7.28 s | 7.33 s（run2 42.17 s 负载离群） |

- **收益**：1M headless P95 中位由 2,770.29 降至 **2,255.71 µs**（**-18.57%**，低于 P11 的 2,574.92 µs 约 12.40%，较 P9 的 10,197.08 µs 低 77.88%）；最后帧 `indicators` 由 398.21 降至 **142.75 µs（-64.15%）**，恢复到 P11 近似路径 115.42 µs 的约 1.24×；`min_max` fast path 使 `scales_ticks` 由 1,144.88 降至 **1,052.38 µs**。真实窗口 P95 中位由 7,284.13 降至 **6,876.71 µs**（**-5.59%**，较 P11 的 6,910.25 µs 低 0.49%，较当前基线 6,925.041 µs 低 0.70%，为 16.7 ms 预算约 **41.18%**）；p95 scene build 由 4,259.42 降至 3,553.88 µs，p95 paint 3,429.83 µs 未改但受环境波动。
- **精确性/回归**：新增 `cached_nonfinite_bounds_track_refresh_truncate_clear_and_tail`（refresh/追加/截断/clear/Clone、含未覆盖尾部、全有限区间）与 `cursor_column_ranges_match_naive_floor_mapping`（多密度、非整数 plot、部分 range 与 naive floor 分组逐列一致）；P12 的 4 项 `block_lod_tests` 与 `indicator_scene` 11 项保持通过。workspace **431 passed / 0 failed**（42 suites；P12 429 + 2）、feature **69 passed / 0 failed**；fmt、workspace/feature clippy、依赖守卫、release examples 全 PASS。
- **门禁**：P10 正向 [pass](superpowers/evidence/2026-12-19-p13/fullview-gate-pass.log) **6,826.21 µs（-1.43%）PASS**、[repeat](superpowers/evidence/2026-12-19-p13/fullview-gate-repeat.log) **6,790.88 µs（-1.94%）PASS**（health_pass=true，limit 7,963.80）；P7 **34.000 / 36.916 µs**（+1.75% / +10.47%，limit 38.43）PASS；P8 **3,575.33 / 3,736.92 µs**（-13.03% / -9.10%，limit 4,727.60）PASS。
- **基线不刷新（含被拒绝的更新尝试）**：当前基线 [p10-fullview-baseline.json](benchmarks/p10-fullview-baseline.json) 仍为 P11 的 **P95 6,925.041 µs / 门限 7,963.80 µs**，与 HEAD 无差异。本轮按流程执行 `bash scripts/fullview_gate.sh --update` 时系统 load average ≈19（Spotlight/CacheDelete/Chrome 等），捕获到 **P95 9,887.375 µs** 的明显离群（同次 P99 10,936.42、p95 scene build 5,274.96、paint 4,785.29，均较同期手动三测高约 40%）；脚本曾写入该值，但判读为不可复现的环境噪声后立即从 `p10-fullview-baseline-before.json` 恢复旧基线。离群更新日志保存在 [fullview-baseline-update-rejected-outlier.log](superpowers/evidence/2026-12-19-p13/fullview-baseline-update-rejected-outlier.log)，**不是已刷新**。相对旧基线真实窗口改善仅约 0.7%，在负载抖动下刷新会引入不稳定门槛。
- **限制**：fast path 只覆盖 `range.start == 0` 且到达已摘要前缀的完整前缀，非完整子区间仍走 P12 逐块扫描；截断时 O(blocks) 重建缓存；缓存开销为每输出固定小字段。高负载窗口下 headless run3 P95=3,359.83 µs、真实窗口 run2 max 31,402 µs / real 42.17 s 为离群，主口径为三次中位；`frame_work_us` 仍为 CPU scene build + paint encode，不含 present/vsync/GPU frame interval。
- 证据：[p8-scale-run1.json](superpowers/evidence/2026-12-19-p13/p8-scale-run1.json)（另 run2/run3 与 `.time`）、[p10-fullview-run1.log](superpowers/evidence/2026-12-19-p13/p10-fullview-run1.log)（另 run2/run3 与 `.time`）、[workspace-tests.log](superpowers/evidence/2026-12-19-p13/workspace-tests.log)、[feature-tests.log](superpowers/evidence/2026-12-19-p13/feature-tests.log)、[deps-guards.log](superpowers/evidence/2026-12-19-p13/deps-guards.log)、[fullview-baseline-update-rejected-outlier.log](superpowers/evidence/2026-12-19-p13/fullview-baseline-update-rejected-outlier.log)。

> P14 后续（2026-12-19）：P14 已把 1M 真实窗口基线刷新为 **P95 6,125.292 µs / 15% 门限 7,044.09 µs**（旧 P11 基线 6,925.041 / 7,963.80 为历史，副本 [p10-fullview-baseline-before.json](superpowers/evidence/2026-12-19-p14/p10-fullview-baseline-before.json)）；§6.3–§6.5 中“当前基线 6,925.041”是各阶段当时的记录。P14 见 §6.6。

### 6.6 P14 蜡烛价格自缩放复用 Series 块摘要（刷新 1M 基线）

P13 后 1M headless 最大分段是 `scales_ticks`（中位 1,052.375 µs）：`compute_price_scales` 的主图 `autoscale_price_with_blocks` 仍逐根扫描可见 1M 个 bar 的 `low/high`，公开 `autoscale_price` 同样；P11 已有的 `Series::bar_blocks`（64-bar 完整块，含 `min_low`/`max_high`）只用于 Column LOD。P14 在 `Series` 增加完整块全局 `block_min_max: Option<(f64,f64)>`（refresh 新块 O(1) 合并；截断/rebuild O(blocks) 重建；Clone/PartialEq 包含），新增 crate 私有 `bar_price_bounds(range)`：`start == 0 && end >= covered` 的完整前缀从缓存起步、只扫未覆盖 closed 尾部与 forming；其他区间按“未对齐头逐 bar → 仅完全落在区间内的完整块摘要 → 尾部逐 bar → 必要时 forming”合并。`autoscale_price_with_blocks` 与 `autoscale_price` 的 bar 极值改用该查询（`extra_blocks`/`extra_series` 仍按原语义并入），`first_close` 直接取 `series.get(start)`（end 已截断到 len，保持 Percent 首可见 close/可取 forming）。详见 [P14 报告](superpowers/specs/2026-12-19-klinegp-p14-report.md)、[ADR 0009](adr/0009-p14-series-autoscale-blocks.md)。

| 指标 | P13 headless 中位 | P14 headless 三次（中位） | P13 真实窗口中位 | P14 真实窗口三次（中位） |
|---|---:|---|---:|---|
| P95 µs | 2,255.71 | **1,244.96**（1,156.17 / 2,901.63 / 1,244.96） | 6,876.71 | **6,094.79**（6,146.88 / 6,094.79 / 6,032.71） |
| P50 µs | 2,136.71 | 1,108.75 | 6,019.42 | 5,674.00 |
| P99 µs | 2,359.88 | 1,322.38 | 7,832.92 | 6,658.33 |
| max µs | 2,359.88 | 1,322.38（run2 2,958.71 负载尖峰） | 9,756.58 | 7,470.25 |
| mean µs | 2,160.03 | 1,127.79 | 5,977.69 | 5,496.19 |
| p95 scene build / paint µs | —（探针） | —（探针） | 3,553.88 / 3,429.83（shape 39.42、sync 1.667） | 2,227.25 / 3,878.08（shape 12.71、sync 1.500） |
| 最后帧 `scales_ticks` / `candles_grid` / `indicators` µs | 1,052.375 / 868.63 / 142.75 | **1.459** / 1,004.71 / 129.42 | — | — |
| 峰值 RSS | 190,251,008 B ≈ 181.44 MiB | 190,201,856 B ≈ 181.39 MiB | 301,662,208 B ≈ 287.69 MiB | 301,334,528 B ≈ 287.38 MiB |
| 进程 real | 0.23 s | 0.16 s（0.56 / 0.16 / 0.14） | 7.33 s | 7.28 s（9.02 / 7.28 / 7.25） |

- **收益**：1M headless P95 中位由 2,255.71 降至 **1,244.96 µs（-44.81%）**，最后帧 `scales_ticks` 由 1,052.375 降至 **1.459 µs**（约 -99.86%），与 P95 降幅约 1,010.75 µs 几乎完全对应；`candles_grid` 本轮约 1.00 ms（负载偏高，P13 868.63）成为 headless 最大项。真实窗口 P95 中位由 6,876.71 降至 **6,094.79 µs（-11.37%）**，较旧基线 6,925.041 **-11.99%**，为 16.7 ms 预算 **36.50%**；p95 scene build 由 3,553.88 降至 2,227.25 µs（-37.33%，-1,326.63 µs）；p95 paint 3,878.08 µs 未改代码但较 P13 高 448.25 µs（环境/encode 波动），总 P95 仍低 781.92 µs。手动三测与门禁期间 load average 约 15–19，headless run2 的 P95 2,901.63 为调度尖峰（P50 仍 1,159.96）；受控旧/新二进制同一时段 A/B 为 2,026.79→1,037.92 µs，方向一致。
- **旧基线门禁**：P10 旧基线 6,925.041 / limit 7,963.80 下 [pass](superpowers/evidence/2026-12-19-p14/fullview-gate-pass.log) **6,081.33 µs（-12.18%）PASS**、[repeat](superpowers/evidence/2026-12-19-p14/fullview-gate-repeat.log) **5,975.21 µs（-13.72%）PASS**（health true）；P7 **35.542 / 35.833 µs**（+6.36% / +7.23%，limit 38.43）PASS；P8 **4,194.96 / 4,248.58 µs**（+2.04% / +3.35%，limit 4,727.60）PASS；P7/P8 基线未改。
- **基线刷新（接受）**：保存旧基线到 [p10-fullview-baseline-before.json](superpowers/evidence/2026-12-19-p14/p10-fullview-baseline-before.json) 后运行 `bash scripts/fullview_gate.sh --update`，[日志](superpowers/evidence/2026-12-19-p14/fullview-baseline-update.log) 写入 **P95 6,125.292 µs**（P50 5,703.667、P99 6,360.041、max 6,697.917、mean 5,511.271；p95 build 2,234.458 / shape 17.541 / paint 3,911.417 / sync 1.542 µs；text cache 0.998030 / 34 misses；pass=true，无离群）。该值与手动三次（6.03–6.15 ms）、旧基线门禁两次（5.98–6.08 ms）一致，p95 build 2.20–2.29 ms 稳定，接受为 [p10-fullview-baseline.json](benchmarks/p10-fullview-baseline.json)；15% 门限 = **7,044.09 µs**（旧 7,963.80）。新基线两次门禁 [pass](superpowers/evidence/2026-12-19-p14/fullview-gate-refreshed-pass.log) **6,018.79 µs（-1.74%）PASS**、[repeat](superpowers/evidence/2026-12-19-p14/fullview-gate-refreshed-repeat.log) **6,144.71 µs（+0.32%）PASS**（health true、limit 7,044.09）。
- **正确性/回归**：新增 `bar_price_bounds_matches_naive_across_partial_blocks_tail_and_forming`、`block_extrema_cache_rebuilds_after_truncation_and_append`、`block_backed_price_autoscale_matches_naive_across_ranges_modes_and_extras`；workspace **434 passed / 0 failed**（42 suites；P13 431 + 3）、feature **69 passed**（7 suites）；fmt、workspace/feature clippy、依赖守卫（core 无 gpui；仅 gpui v0.3.0；无重复）、release examples 全 PASS；既有 output_blocks/price/autoscale 对拍保持通过。
- **限制**：O(1) 只覆盖 `start == 0 && end >= covered` 完整前缀；非零起点仍 O(完整块数约 15,625 + 首尾逐 bar)（比逐 bar 少约 64×）；`bar_price_bounds` 依赖 Series 仅含已校验有限 bar 的不变式；缓存每 Series 16 字节级，截断/前插 rebuild 时 O(blocks) 重建。public `autoscale_price` 的 `extra_series` 仍逐值扫描；副图 `autoscale_outputs_with_blocks`/指标 `OutputBlocks` 不变；未改 GPUI paint、present/vsync、其他窗口/缩放/实时场景；P14 后真实窗口最大项为 paint encode（约 3.9 ms，占 P95 约 64%），headless 最大项为 `candles_grid`（约 1.0 ms）。
- 证据：[p8-scale-run1.json](superpowers/evidence/2026-12-19-p14/p8-scale-run1.json)（另 run2/run3 与 `.time`）、[p10-fullview-run1.log](superpowers/evidence/2026-12-19-p14/p10-fullview-run1.log)（另 run2/run3 与 `.time`）、[workspace-tests.log](superpowers/evidence/2026-12-19-p14/workspace-tests.log)、[feature-tests.log](superpowers/evidence/2026-12-19-p14/feature-tests.log)、[deps-guards.log](superpowers/evidence/2026-12-19-p14/deps-guards.log)、[fullview-baseline-update.log](superpowers/evidence/2026-12-19-p14/fullview-baseline-update.log)。

### 6.7 P16 预校验 `PriceMapper` 与蜡烛/指标 builder 映射复用（不刷新 1M 基线）

P16A 在 `build_candles` Column 分支临时计时（保存日志并回退）显示：1M 全览每帧 `cols=1204`、`visible=1,000,000`、14,625 个完整 64-bar 块命中摘要、**64,000 次逐 bar 回退**（约 1,000 个跨列完整块）、1,001 桶/图元；fallback 占主循环约 **80–84%**（P8 约 0.68 ms、P10 约 1.11 ms，扣除计时开销估算），setup/sort/emit 合计仅约 15–25 µs。根因是每次 `price_to_y` 都重复 `PriceScale::validate`、`plot.is_valid` 与 `inner_bounds`。P16B 新增 crate 私有 `PriceMapper`（`scale/price.rs`）：一次预校验并保存 mode/min/max/Log 的对数/内部高度，`y()` 保持与公开 `price_to_y` 完全相同的公式、运算顺序与 NaN 行为；单测按 f64 位模式对多种模式/plot/价格域与非法输入逐位对拍。蜡烛四档 LOD 的映射全部改用同一 mapper，Column 回退另将 `block_limit` 提出循环并借用 `closed()`/`forming()` 切片（不再复制 48 字节 Bar）；**不改** `whole_block_column`、`ColumnBuckets`、输出顺序、skip 计数、LOD 阈值或图元/坐标公式。P16C 把同一 mapper 接入指标折线/柱状图 builder（`indicator.rs`），不改 `OutputBlocks` 查询/点序/断线/颜色；P15A 已确认真实 View 无外层重复构建，未改 View/painter/paint。详见 [P16 报告](superpowers/specs/2026-12-19-klinegp-p16-report.md) 与 [ADR 0010](adr/0010-p16-price-mapper.md)。

| 指标（同机紧邻 P14 未插桩 A/B，三次中位） | P14 中位 | P16 中位 | 变化 |
|---|---:|---:|---:|
| headless 1M P95（µs） | 1,021.375 | **512.333** | **-49.84%** |
| headless `candles_grid` 最后帧（µs） | 862.000 | **377.833** | **-56.17%** |
| headless `indicators` 最后帧（µs） | 105.750 | 82.333 | -22.14% |
| 真实窗口 P95（µs） | 6,037.833 | **5,838.959** | **-3.29%** |
| 真实窗口 P50（µs） | 5,705.125 | 5,406.166 | -5.24% |
| 真实窗口 p95 scene build（µs） | 2,165.958 | **1,543.208** | **-28.75%** |
| 真实窗口 p95 paint（µs，未改代码） | 3,924.167 | 4,366.125 | +11.26%（环境波动） |

- **结果与限制**：headless 三次 P95 为 528.125 / 512.333 / 486.708，P99/max 517.916 µs；`indicators` 三次 82.333/85.250/82.042。真实 P95 三次 5,896.292 / 5,838.959 / 5,813.709，p95 scene build 稳定 1,542.875/1,544.166/1,543.208；同期 paint 波动 +442 µs，总 P95 改善被部分抵消；未改的 paint 与 finish 受环境波动，图元数（last_frame_paint_prims 3,127、last_frame_indicator_prims 2,009）不变。`frame_work_us` 仍不含 present/vsync；P16 未做更细子块摘要（约 1,000 个跨列块仍逐 bar），P15B paint 优化继续暂停。
- **基线与门禁（不刷新）**：保留 P14 的 [p10-fullview-baseline.json](benchmarks/p10-fullview-baseline.json) **P95 6,125.292 µs / limit 7,044.09 µs**。P16 门禁 [P10 run1](superpowers/evidence/2026-12-19-p16/p10-gate-run1.log) **6,073.792 µs（-0.84%）PASS**、[run2](superpowers/evidence/2026-12-19-p16/p10-gate-run2.log) **5,974.042 µs（-2.47%）PASS**（health true，p95 scene build 1,581.375/1,583.208、paint 4,464.791/4,449.042）；P7 **33.084 / 32.709 µs**（-0.99% / -2.12%，limit 38.43）、P8 **4,124.417 / 4,164.292 µs**（+0.33% / +1.30%，limit 4,727.60）均 PASS。P10 总 P95 的 A/B 改善仅 3.29% 且受 paint 波动主导，刷新会在较优环境收紧门槛并增加误报，故不改基线；P7/P8 基线亦不改。
- **正确性/回归**：新增 2 项 `PriceMapper` 单测（与 `price_to_y` 逐位相等、非法 scale/plot）与 `candles_column_noninteger_plot_and_varied_widths_match_naive`（非整数 plot、Linear/Log、0.001/0.59 px/bar、全览/partial、forming 与跨约 38 列宽块、逐项 stats 与图元序列对拍）；workspace **437 passed / 0 failed**（42 suites；P14 434 + 3）、feature **69 passed / 0 failed**（7 suites）；fmt、workspace/feature clippy `-D warnings`、依赖守卫（core 无 gpui；仅 gpui v0.3.0；无重复）、release examples 全 PASS。
- **证据**：[summary.json](superpowers/evidence/2026-12-19-p16/summary.json)、[analyze_results.py](superpowers/evidence/2026-12-19-p16/analyze_results.py)、P8/P10 原始 new 与 P14 A/B 文件（`p8-new-run*`、`p8-p14-ab-run*`、`p10-new-run*`、`p10-p14-ab-run*`）、探针原始日志与临时 patch（`probe/`）、门禁/测试/lint/依赖日志均在 [2026-12-19-p16](superpowers/evidence/2026-12-19-p16/)。


### 6.8 P17A 真实 present/vsync/帧间隔诊断（非门禁，不刷新基线）

P17A 为 `p10_fullview_bench` 增加默认关闭的 `p17-present-probe` feature（启用 `gpui/profiler`，仅此时引入 `hdrhistogram 7.6.0`）与 `--present-probe` 选项；复用 P10 的 1M 全览 420 帧 workload，不改变 P10 `frame_work_us` 口径、`FULLVIEW_BENCH_JSON` 或门禁/基线。显式传入 flag 时在 sweep 结束后另打印 `PRESENT_PROBE_JSON`（`diagnostic_only: true`、`gate: false`，不设 pass/limit）。GPUI `FrameTiming`/`PresentTiming` 的 `present_start/end` 是平台提交的 CPU 计时，**不是真实 scanout/上屏确认**，也没有 GPU timestamp。详见 [P17A 报告](superpowers/specs/2026-12-19-klinegp-p17a-report.md)、[ADR 0011](adr/0011-p17-present-probe.md) 与 [证据](superpowers/evidence/2026-12-19-p17a/)。

五次最终 release 运行（2026-12-19 15:22–15:23，Darwin 27.2.0 arm64/Apple M4/Rust 1.100.0，load 约 6.62→6.02；每次 exit 0、stderr 空）结果如下，均为五次运行分位数的中位（逐次值见报告与 `summary.json`）：

| 指标（µs，除计数外） | P50 | P95 | P99 | max | 说明 |
|---|---:|---:|---:|---:|---|
| `frame_work_us`（P10 口径） | 4,987.04 | **5,427.79** | 5,764.42 | 6,143.58 | 420 帧，含启动 2 帧，不含 present |
| `frame_interval_us` | 16,669.08 | **17,008.88** | 17,796.00 | 21,742.38 | 418 个相邻 Present 间隔，含启动过渡；index≥8 敏感性 P95 17,006.4 |
| `signal_interval_us` | 16,666.58 | 16,678.46 | 16,687.96 | 21,409.71 | 418 个；index≥8 时 P95 16,677.5、max <16,715 |
| `present_duration_us` | 397.88 | **547.12** | 676.46 | 849.58 | 419 个；平台提交 CPU 时间，非 scanout |
| `work_start_to_present_start_us` | 5,098.79 | 5,543.75 | 5,903.88 | 6,270.46 | 419 个；GPUI `max(signal_at,dirty_at)` 到 `present_start` |
| `draw_to_present_start_us` | 1.21 | 3.75 | 4.92 | 6.00 | 419 个 |
| `frame_interval_minus_work_us` | 11,697.29 | 12,938.13 | 13,052.17 | 17,618.83 | 同帧 `frame_interval - frame_work`，418 行 |

- **对齐**：每次 420 个 `frame_work_us`、419 个 Draw+Present 对（`missing_draw=0`、首帧 `missing_present=1`、`extra_events=0`）、418 个有效帧间隔；`refresh_interval_us` 恒 **16,666.667（60 Hz）**。`dirty_frames=418`（index 0–1 启动缺失，`signal_before_or_at_dirty=418`、`dirty_before_signal=0`）；`signal_frames=420`。`dirty→draw_start` P95 3.21 µs、`signal→draw_start` P95 17.0 µs。帧节拍由约 60 Hz display-link/信号支配；`frame_work_us` P95 占刷新周期约 32.6%，同帧间隔减 work P50 余量约 11.70 ms。
- **missed（诊断定义）**：五次全部 `work_missed_frames=0`（0/419）、`interval_missed_frames=0`（0/418）、`interval_missed_slots=0`、`cpu_work_over_refresh_frames=0`。原始 `interval_over_refresh_frames` 每轮 200–215 / 418（跨运行中位 213，约一半），是略超过标称周期的 present_end 抖动；按 `max(0, round(interval/refresh)-1)` 未达一个完整漏刷，故**不要把它当作 missed 计数或门禁**。`work` 定义用 GPUI `FrameTiming::missed_refreshes(present_start)`（`ceil(work/refresh)-1`），不同于 `sample.frame_work_us`。启动早期 index 2–3 与 6–7 有短/长过渡，分布含这些点；报告给出 index≥8 的敏感性视图。
- **隔离/对照**：默认无 feature 的 `p10_fullview_bench` P95 **5,400.916 µs**（P50 4,987.625、p95 paint 3,964.29、pass=true），feature 构建但不传 flag 最终对照 P95 **4,588.125 µs**（P50 3,808.834、pass=true；该次环境较轻），两者都只有原 `FULLVIEW_BENCH_JSON`、无 `PRESENT_PROBE_JSON`。探针五次 P95 5,368.9–5,531.4 µs，与对照同量级，非严格同帧 A/B，不量化 profiler 开销。
- **决定**：不设门禁、不刷新基线（仍 P14 规格 **6,125.292 / limit 7,044.09**；P7/P8 亦不变）。只作诊断；不能区分 nextDrawable 等待/GPU encode/WindowServer/scanout，也未覆盖 P17B 缩放/实时/其他窗口尺寸。证据：[probe-run1–5](superpowers/evidence/2026-12-19-p17a/)、[summary.json](superpowers/evidence/2026-12-19-p17a/summary.json)、[默认对照](superpowers/evidence/2026-12-19-p17a/default-p10.stdout)、[feature 无 flag 对照](superpowers/evidence/2026-12-19-p17a/feature-no-flag.stdout)、测试/lint/门禁日志同目录。

### 6.9 P17B 补充真实窗口工作负载（非门禁，不刷新基线）

P17B 新增独立示例 `p17b_workloads` 与非阻断 runner `scripts/p17b_workloads.sh`，在不改 P10 示例、P7/P8/P10 基线/门禁脚本及 `frame_work_us` 口径的前提下补齐三类真实窗口模式：**zoom_transition**（1M bars、1280×720、420 帧几何缩放：210 帧 ×1.01 放大后 210 帧 ×1/1.01 缩小，锚定主图右边界，bar_width 0.001→0.008081435→0.001，可见 bar 1,000,000→137,067→1,000,000）、**realtime_tick**（1M closed bars、1280×720、100 tick/s 持续 10 s，每次 1000 ticks 全部应用，实际 ~99.965 tick/s，桶完成 1 Started + 9 Rolled + 990 Updated，最后可见 1,000,010 bars）、**wide_pan**（与 P10 相同的 1M/420 帧小步平移，但请求其他逻辑窗口尺寸 1440×800、实测 scene 1440×801；当前内置屏逻辑桌面 1470×956，1920×1080 放不下，示例可用 `--window-width/--window-height` 在更大桌面指定）。详见 [P17B 报告](superpowers/specs/2026-12-19-klinegp-p17b-report.md)、[ADR 0012](adr/0012-p17b-supplemental-workloads.md) 与 [证据](superpowers/evidence/2026-12-19-p17b/)。

最终三次 release 运行（2026-12-19 15:33–15:35，Darwin 27.2.0 arm64/M4/Rust 1.100.0，load average 5.49/7.41/7.20→5.20/6.85/7.00；9 次 exit 0、stderr 空、9/9 health_pass=true）的跨运行分位中位（各 workload 3 次）如下；`P17B_WORKLOAD_JSON` 的 `diagnostic_only=true`、`gate=false`，health 只查结构/完整性，不含耗时阈值：

| 指标（µs，除特别注明） | zoom_transition | realtime_tick | wide_pan |
|---|---:|---:|---:|
| 请求逻辑窗口 → 实测 scene | 1280×720 → 1280×721 | 1280×720 → 1280×721 | 1440×800 → 1440×801 |
| 样本帧数（中位） | 420 | 562（逐次 566/562/562） | 420 |
| `frame_work_us` P50 | 4,363.54 | 4,734.33 | 5,137.17 |
| `frame_work_us` P95 | **4,845.50**（逐次 4,671.96/5,633.54/4,845.50） | **5,644.88**（3,920.92/5,644.88/5,662.00） | **5,588.33**（5,588.33/5,724.46/5,545.29） |
| `frame_work_us` P99 | 4,984.92 | 6,389.71 | 6,022.25 |
| p95 scene build / paint | 1,639.71 / 3,285.00 | 1,491.04 / 4,254.38 | 1,507.12 / 4,107.33 |
| p95 scene shape / indicator sync | 12.29 / 1.42 | 13.25 / 4.46 | 12.46 / 1.58 |
| text cache 命中率 / misses | 0.995837 / 65 | 0.998562 / 34 | 0.998030 / 34 |
| last paint / indicator prims | 3127 / 2009 | 3132 / 2009 | 3127 / 2009 |
| 峰值 RSS 中位（`/usr/bin/time -l`） | 393.8 MiB（389.3/393.8/420.0） | 285.4 MiB | 287.1 MiB |
| health_pass（结构/完整性，非门禁） | 3/3 true | 3/3 true | 3/3 true |

- **结构/完整性**：9 次每次 4 pane、5 指标、7 Overlay、`axis_overlaps=0`、`axis_overflows=0`、`skipped_total=0`、`evictions=0`。realtime 每次 scheduled/emitted/applied=1000/1000/1000、0 drop/0 tick error、帧内 updates 合计=1000、dirty 帧 564/560/560；wide 每次全程 1,000,000 visible bars、bar_width 恒定 0.001；zoom 轨迹逐次完全一致。
- **方差与决定**：三次的 P95 轮间波动明显（例如 zoom 4.67–5.63 ms、realtime 3.92–5.66 ms），仍为非受控环境；因此仅作非阻断补充记录，不建立独立门禁、不刷新 P10（6,125.292 / 7,044.09 µs）/P7/P8 基线、不接入 CI。`frame_work_us` 仍不含 present/vsync/scanout，zoom/RSS 393.8 MiB 尚未做内存归因，不能据此判泄漏；当前 1920×1080 逻辑窗口未测。
- **证据**：[summary.json](superpowers/evidence/2026-12-19-p17b/summary.json)、[analyze_results.py](superpowers/evidence/2026-12-19-p17b/analyze_results.py)、原始 `zoom/realtime/wide-run{1..3}.{stdout,stderr,time}`、runner/load/build 日志、验证/测试/既有门禁日志均在 [2026-12-19-p17b](superpowers/evidence/2026-12-19-p17b/)。

### 6.10 P18A 当前 P10 基线的负向门禁证据（不改基线）

P18A 对当前 P14 规格的 P10 基线（**6,125.292 µs / limit 7,044.09 µs**、15%、machine `Darwin 27.2.0 arm64 Apple M4`）补齐负向 exit-code 证据。本轮只新增证据/文档与证据目录内夹具，没有改动 `scripts/fullview_gate.sh`、基线 JSON、产品/Rust 代码或 CI；夹具不是正式基线，未调用 `--update`。

| case（`scripts/fullview_gate.sh --baseline ...`） | 期望 exit | 实际 exit | 结果 | 本次当前 P95 | 基线 P95 / limit | 相对基线 | health |
|---|---:|---:|---|---:|---:|---:|---|
| 正式基线正向 run1 | 0 | 0 | `gate=PASS` | 5,618.583 µs | 6,125.29 / 7,044.09 | -8.27% | true |
| 正式基线正向 run2 | 0 | 0 | `gate=PASS` | 5,668.125 µs | 6,125.29 / 7,044.09 | -7.46% | true |
| 临时过低基线（p95=1000、limit=1150） | 3 | **3** | `gate=FAIL`，benchmark 自身 pass=true | 5,649.334 µs | 1000.00 / 1150.00 | +464.93% | true |
| 临时 machine 不匹配（`P18A Other Machine`） | 4 | **4** | `baseline machine mismatch`，无 PASS/FAIL 回退 | — | — | — | — |
| 临时非法 JSON | 2 | **2** | `invalid baseline JSON ... Expecting property name...` | — | — | — | — |

- 基线未改：正式 [p10-fullview-baseline.json](benchmarks/p10-fullview-baseline.json) 运行前后 SHA-256 均为 `7fa925f9a72a7cca8d9d0c242500ce03b91dc64769d7d1760558dba54c6b8ba9`，git diff clean；P95 仍 6,125.292、threshold 15.0、machine 不变。
- P18A 驱动脚本 [run_negative_checks.sh](superpowers/evidence/2026-12-19-p18a/run_negative_checks.sh) 只在退出码全部与预期一致且哈希未变时返回 0；负向 case 自身实测退出 3/4/2。[summary.json](superpowers/evidence/2026-12-19-p18a/summary.json) 的 13 项 checks 全 true；`driver.log`、各 case `.log`/`.exitcode` 与夹具可复现。
- 回归：无代码改动；fmt、workspace/feature clippy、workspace tests **437 passed / 43 suites**、feature tests **69 passed / 7 suites**、`git diff --check` 全 PASS；P10 正向两次在本轮重验，P7/P8 本轮未重跑（无代码变化，沿用 P17B 的两次 PASS）。未逐一复测缺文件/schema 不匹配/baseline `pass=false`/`--update` 等其它分支；P18B runner 未做。
- 证据：[2026-12-19-p18a](superpowers/evidence/2026-12-19-p18a/)；报告 [P18A 报告](superpowers/specs/2026-12-19-klinegp-p18a-report.md)、[ADR 0013](adr/0013-p18a-negative-gate-evidence.md)。

### 6.11 P18B 自托管 runner 与远端 CI 核验（2026-12-19，P18B 结束时未全绿/阻塞；后续 P18C 已全绿）

P18B 在固定 M4 机注册自托管 GitHub Actions runner `self-hosted-macos-arm64`（v2.339.1；标签 `self-hosted, macOS, ARM64, klinegp-baseline, klinegp-gui`，由本机自托管 runner 承载），并 push `cda5925` 触发远端 run [50462633141](https://github.com/pengwow/KLineGP/actions/runs/50462633141)。**最新 attempt 4 conclusion 为 `failure`，不是全绿**；三份基线、`bench_gate.sh`/`frame_gate.sh`/`fullview_gate.sh` 与 `.github/workflows/ci.yml` 均未修改。

**重启后后续（17:02–17:04 CST）**：主机 16:42 重启并升级到 **macOS 27.3 Build 26C62 / Darwin 27.3.0**；swap 0、内存空闲 49%，runner 自动恢复 online。09:02:38Z `rerun-failed-jobs`（attempt 4）最终 `completed/failure`：P7 scene exit **4**（实测 P95 34.25 µs，低于旧 limit 38.43 µs，但 `baseline machine mismatch` 不做 gate 比较）；P10 fullview exit **4**（同样 mismatch）。三份基线 machine 均为 `Darwin 27.2.0 arm64 Apple M4`，当前机器为 `Darwin 27.3.0 arm64 Apple M4`。hosted test 与 P8 success 是沿用旧结果，P8 未在 27.3 重跑。当前阻塞为固定机基线不匹配；按路线图 §6 重生成基线需用户授权，P18B 未改基线/门禁/workflow。

下表为 **attempt 3 历史对照（旧内核 Darwin 27.2.0，宿主内存压力下）**：

| workflow job | runner | 远端结论 | 基线 P95 | 本次当前 P95 | limit | 相对基线 | health | exit |
|---|---|---|---:|---:|---:|---:|---|---:|
| `test` (`fmt-clippy-tests-deps`) | `macos-latest` 托管 | **success** | — | 506 passed / 0 failed（50 条 test_result） | — | — | — | 0 |
| `benchmark` (`scene-build-p95-gate`) | `self-hosted-macos-arm64` | **failure** | 33.42 µs (P7) | **43.75 µs** | 38.43 µs | **+30.93%** | n/a（P7 无该字段） | **3** |
| `frame-benchmark` (`real-window-frame-p95-gate`) | `self-hosted-macos-arm64` | **success** | 4,110.96 µs (P8) | **4,366.75 µs** | 4,727.60 µs | +6.22% | true | 0 |
| `fullview-benchmark` (`real-window-fullview-1m-p95-gate`) | `self-hosted-macos-arm64` | **failure** | 6,125.29 µs (P10) | **7,961.88 µs** | 7,044.09 µs | **+29.98%** | true | **3** |

- **尝试历史**：attempt 1 checkout 慢取消；attempt 2 Git HTTP/1.1 后 hosted test 成功（506 passed / 0 failed），P7 70.12 µs FAIL 后取消；attempt 3 交互调度等得到上表（run `completed/failure`）；宿主 16:42 重启升级后 attempt 4 因基线 machine 不匹配 exit 4（见上方后续）。
- **阻塞演变**：attempt 2–3 是真实性能失败，宿主 swap 已用约 14.18–14.58 GB / 15.36 GB、load avg 约 5–15，普通 shell 的 13 个 P7 样本 P95 41.92–71.00 µs 全 exit 3（`taskpolicy` 变体 42.62–64.79 µs 也全失败）。重启后 swap=0，本地 P7 恢复至 27.75/29.88/28.17 µs、远端 attempt 4 实测 34.25 µs，旧性能阻塞已解除；新阻塞为 macOS 27.3 / Darwin 27.3.0 与三份 Darwin 27.2.0 基线不匹配 exit 4。按验收保留红灯、不伪装绿灯、不通过刷新基线/放宽门限制造通过。
- **证据**：[P18B 报告](superpowers/specs/2026-12-19-klinegp-p18b-report.md)、[ADR 0014](adr/0014-p18b-self-hosted-runner.md)、[summary.json](superpowers/evidence/2026-12-19-p18b/summary.json)（23 项证据检查 true、`all_required_jobs_green=false`、`acceptance=blocked_not_green_evidence_recorded`）、[证据目录](superpowers/evidence/2026-12-19-p18b/)、[重启后环境](superpowers/evidence/2026-12-19-p18b/environment-after-reboot.txt)、[attempt 4 P7 日志](superpowers/evidence/2026-12-19-p18b/ci-logs/scene-build-p95-gate-attempt4.log)、[attempt 4 P10 日志](superpowers/evidence/2026-12-19-p18b/ci-logs/real-window-fullview-1m-p95-gate-attempt4.log)。后续若用户授权按路线图 §6 在 Darwin 27.3.0 重新基线，需保留旧值副本/update 日志/前后门禁/负载并重跑四个 job。

### 6.12 P18C macOS 27.3 固定机基线刷新与远端 CI 全绿（2026-12-19）

用户明确授权后，在 **macOS 27.3 Build 26C62 / Darwin 27.3.0 arm64 Apple M4** 上按 §6 流程用官方 `bench_gate.sh --update`、`frame_gate.sh --update`、`fullview_gate.sh --update` 重新捕获三份固定机基线，并推送 `2094990`（只改三份基线 JSON；未改门禁脚本、15% 阈值、workload、workflow 或产品代码）。

| 门禁 | 旧 P95 (µs) / machine | 新 P95 (µs) / machine | 新 limit (µs) | 新捕获时 P50 / P99 / max (µs) | 刷新后门禁两次当前 P95 (µs) |
|---|---:|---:|---:|---|---|
| P7 headless scene build | 33.416 / Darwin 27.2.0 | **27.833** / Darwin 27.3.0 | 32.01 | 26.875 / 30.334 / 32.042 | 28.83 (+3.60%)、29.29 (+5.24%)，均 PASS exit 0 |
| P8 100k real window | 4110.958 / Darwin 27.2.0 | **2179.667** / Darwin 27.3.0 | 2506.62 | 1914.583 / 2417.208 / 2772.584 | 2208.04 (+1.30%)、2196.42 (+0.77%)，health true，均 PASS exit 0 |
| P10 1M full view real window | 6125.292 / Darwin 27.2.0 | **5265.041** / Darwin 27.3.0 | 6054.80 | 5002.25 / 5400.584 / 6677.541 | 5226.33 (-0.74%)、5198.38 (-1.27%)，health true，均 PASS exit 0 |

- 旧基线 SHA-256 逐字副本、三次刷新前原始 P95（P7 30.00/25.958/29.959、P8 2186.25/2201.00/2143.708、P10 5266.25/5315.917/5240.209）、刷新前 gate 全 exit 4 machine mismatch、三次 update exit 0、refresh 后两次 gate 与 load/swap 证据均在 [2026-12-19-p18c-baseline-refresh](superpowers/evidence/2026-12-19-p18c-baseline-refresh/)。捕获时 swap=0、load avg 约 2.39–3.21，新 P95 均落在刷新前三次样本范围内。P8/P10 `pass=true`、`captured_on=2026-12-19`。
- **远端全绿**：push `2094990` 自动触发 run [50470077616](https://github.com/pengwow/KLineGP/actions/runs/50470077616)。attempt 1–9 期间依次遇到 runner 代理缺失导致 git fetch 超时、桌面锁屏导致 P10 等待约 2h57m（attempt 3 FAIL 14214.92 µs）、解锁后 runner 调度优先级低于交互会话（attempt 4–9 P10 FAIL 7547.25–8043.08 µs，含一次被诊断采样干扰的 19570.17 µs）。修复仅限自托管 runner 的本地运行环境配置；仓库 workflow/gate/阈值未改。**attempt 10 最终 `completed/success`**：hosted test 506 passed/0 failed；P7 28.00 µs PASS（+0.60%）；P8 2471.62 µs PASS（+13.39%，health true）；P10 **5911.83 µs PASS**（+12.28%，limit 6054.80，health true，exit 0）。
- 最终 `summary.json` 的 **24 项检查全 true**（18 本地 + 6 远端），`all_checks_passed=true`、`acceptance=all_green`。最终 P10/P8 余量较窄（+12.28%/+13.39%，门限 15%）；后续重负载仍可能误报，应保持有效解锁/亮屏并避免并行构建。详见 [P18C 报告](superpowers/specs/2026-12-19-klinegp-p18c-baseline-refresh-report.md)、[ADR 0015](adr/0015-p18c-macos-273-baseline-refresh.md)。

## 7. 与其他性能数据的口径区别（历史/互补）

| 数据 | 口径 | 数值 | 说明 |
|---|---|---|---|
| P0（ADR 0001） | 真实窗口 release，100k bar，拖动 361 帧（6 s），`frame_work_us`（scene build + paint encode，不含 present） | P95 ≈ 1.03 ms（复测 0.526 ms） | 单 pane、无 P4 多 pane/P6 Overlay；仅作 GPUI 渲染成本量级参考 |
| P4 报告 | release `--pan-sweep-only`，420 帧，4 pane，`frame_work_us` | P95 3.50 ms（阈值 16.7 ms）；scene build 0.332 ms；paint 3.06 ms | 真实窗口/自动驱动，paint 占主导；与 P7 headless 场景构建不可直接比 |
| P5 报告 | release 真实窗口 60 s 实时 100 tick/s，`frame_work_us` | P95 3189.6 µs（阈值 18 ms） | 含实时指标重算与 paint；见 P5 报告与证据 |
| **P7 本文件** | release headless core 场景构建，100k bar、4 pane、5 指标、7 Overlay、600 帧，best-of-16 后 P95 | **33.42 µs** | 只测场景生成；不含 GPUI paint、present、窗口事件；作为可阻断的快速回归门禁 |
| **P8 本文件 §6** | release 真实窗口 `basic_candles --frame-bench`，100k bar、4 pane、5 指标、7 Overlay、420 帧平移，`frame_work_us`（scene build + paint encode，不含 present） | **4110.96 µs**（P95；P95 paint 3637.21 µs） | 固定机器 15% 可阻断门禁；基线 [p8-frame-baseline.json](benchmarks/p8-frame-baseline.json)；见 §6 |
| **P8 本文件 §6.1（历史）** | release headless 1M bar 全览（bar_width=0.001），4 pane、5 指标、7 Overlay，60 帧，单次构建 scene_build_us | **92,301.79 µs**（P95） | P8 未优化历史基线；仅压力探针，不设门禁 |
| **P9 本文件 §6.1** | 同 P8 探针/workload，P9 优化后连续 3 次 release 运行 | **10,197.08 µs**（三次中位 P95；最差 10,757.46） | headless 1M 达到 16.7 ms 预算内；探针本身不设门禁；P11 进一步降至 2.57 ms，见 §6.3 |
| **P10 本文件 §6.2（历史）** | release 真实窗口 `p10_fullview_bench`，1M bar、bar_width=0.001，4 pane、5 指标、7 Overlay，420 帧小步平移，`frame_work_us`（scene build + paint encode，不含 present） | **13,614.50 µs**（三次手动中位 P95；p95 paint 2,753.96 µs） | P10 历史；P11 已刷新基线为 6,925.041 µs，见 §6.3 |
| **P11 本文件 §6.3** | 同 P10 真实窗口 workload + Series 64-bar 块摘要 Column 精确聚合（刷新 P10 基线） | **6,910.25 µs**（三次手动中位 P95；p95 paint 3,296.33 µs；P11 当时新基线 6,925.04 µs） | 固定机器 15% 可阻断门禁；当时基线 6,925.04 µs（P14 已刷新为 6,125.292 µs，见 §6.6）；见 §6.3 |
| **P12 本文件 §6.4** | 同 P10 真实窗口 workload + `OutputBlocks` 指标精确像素列聚合（移除 P9 近似；正确性阶段，不刷新基线） | 真实窗口 **7,284.13 µs**（三次手动中位 P95；p95 paint 3,179.67 µs；当时基线 6,925.041 µs）；headless **2,770.29 µs**（中位 P95） | 性能在 15% 门限内，成本约 +5.4%（真实窗口）；当时基线不变，见 §6.4 & [P12 报告](superpowers/specs/2026-12-19-klinegp-p12-report.md) |
| **P13 本文件 §6.5** | 同 P10 真实窗口 workload + `OutputBlocks` 全局首/末非有限与有限 `min/max` 缓存 + 游标式指标列区间（P12 成本优化，不刷新基线） | 真实窗口 **6,876.71 µs**（三次手动中位 P95；p95 paint 3,429.83 µs；当时基线 6,925.041 µs）；headless **2,255.71 µs**（中位 P95；`indicators` 中位 142.75 µs） | 真实窗口较 P12 -5.59%、较当时基线 -0.70%，headless -18.57%；在 15% 门限内，当时基线不变（update 离群尝试已拒绝；P14 后已刷新），见 §6.5 & [P13 报告](superpowers/specs/2026-12-19-klinegp-p13-report.md) |
| **P14 本文件 §6.6** | 同 P10 真实窗口 workload + Series 64-bar 块摘要（`min_low`/`max_high`）与增量全局极值缓存，`bar_price_bounds` 接入 `autoscale_price`/`autoscale_price_with_blocks`（刷新 1M 真实窗口基线） | 真实窗口 **6,094.79 µs**（三次手动中位 P95；p95 build 2,227.25、paint 3,878.08 µs；新基线 **6,125.292 µs** / limit 7,044.09）；headless **1,244.96 µs**（中位 P95；`scales_ticks` 中位 1.459 µs） | 真实窗口较 P13 -11.37%、较旧基线 -11.99%，headless -44.81%；p95 build -37.33%，paint 受环境波动；基线已刷新，新门禁 6,018.79/6,144.71 µs PASS，见 §6.6 & [P14 报告](superpowers/specs/2026-12-19-klinegp-p14-report.md) |
| **P16 本文件 §6.7** | 同 P10 workload + crate 私有 `PriceMapper`（一次校验复用）接入蜡烛四档 LOD/Column 回退与指标 builder；Column 回退借用切片（不刷新基线） | 真实窗口 **5,838.96 µs**（三次中位 P95；p95 scene build **1,543.21 µs**、paint 4,366.13 µs；基线仍 **6,125.292 µs** / limit 7,044.09）；headless **512.33 µs**（中位 P95；`candles_grid` **377.83 µs**、`indicators` 82.33 µs） | 真实窗口较同窗 P14 A/B -3.29%、scene build -28.75%（paint +11.26% 未改/环境波动），headless P95 -49.84%、candles_grid -56.17%；P7/P8/P10 两次门禁均 PASS，基线不刷新，见 §6.7 & [P16 报告](superpowers/specs/2026-12-19-klinegp-p16-report.md) |
| **P17A 本文件 §6.8** | 同 P10 真实窗口 workload 复用 + 可选 `--present-probe` 读取 GPUI frame signal/draw/present 时间戳（诊断，不设门禁）；不改变 `frame_work_us` | 帧间隔 P95 **17,008.88 µs**（P50 16,669.08；n=418 含启动）；CPU `frame_work_us` P95 **5,427.79 µs**（P50 4,987.04）；`present_duration` P95 547.12 µs；5 次 work/interval missed 均 0（原始 interval>refresh 约一半，按 round 定义无完整漏刷） | 60 Hz 刷新间隔 16,666.667 µs；帧节拍由约 60 Hz signal 支配，P95 工作占周期约 32.6%；present 仅为平台提交 CPU 时间，不是 scanout；不设门禁、不刷新 P10 基线 6,125.292 µs；未做 P17B，见 §6.8、[P17A 报告](superpowers/specs/2026-12-19-klinegp-p17a-report.md) 与 [ADR 0011](adr/0011-p17-present-probe.md) |
| **P17B 本文件 §6.9** | 新增独立 `p17b_workloads`：1M 几何缩放 420 帧、100 tick/s 实时 10 s、其他窗口尺寸 1440×800 的 1M 平移 420 帧（非门禁，不刷新基线） | 跨 3 次中位 P95：**zoom 4,845.50 µs**（P50 4,363.54，420 帧，可见 bars 1,000,000→137,067→1,000,000）；**realtime 5,644.88 µs**（P50 4,734.34，562 帧，1000/1000 ticks 全部应用）；**wide 5,588.33 µs**（P50 5,137.17，420 帧，请求 1440×800 实测 1440×801，全程 1M 可见） | 9/9 health=true（仅结构/完整性）；realtime 实际 99.965 tick/s；paint 仍是分项主导；方差较大，不设门禁、不改 P7/P8/P10 基线；1920×1080 超出本机逻辑桌面未测；详见 §6.9、[P17B 报告](superpowers/specs/2026-12-19-klinegp-p17b-report.md) 与 [ADR 0012](adr/0012-p17b-supplemental-workloads.md) |

结论：P7 的 33 µs headless 场景构建、P9/P11/P12/P13/P14 的约 10.2→2.57→2.77→2.26→1.24 ms headless 1M 场景构建与 P0/P4/P5/P8/P10/P11/P12/P13/P14 的毫秒级真实窗口 `frame_work_us` **不矛盾也不可相互替代**。P7 门禁擅长快速发现 core 场景构建/布局/指标/刻度代码的计算回归；P8 门禁在固定硬件真实窗口阻断 100k 默认平移完整 build+paint 的 15% 回归（基线 P95 4.11 ms，约 16.7 ms 预算的 24.6%）；P10 门禁在固定硬件真实窗口阻断 1M 全览 build+paint 的 15% 回归（P14 刷新后基线 6.125 ms，旧 P11 基线 6.925 ms 为历史；P11 P95 6.91 ms，P12 为 7.28 ms、P13 为 6.88 ms、P14 为 6.09 ms，约预算 43.6%/41.2%/36.5%，均 PASS）。P0/P4/P5 是一次性历史实测（环境/负载/功能集/口径不同），仅作量级参考；当前可阻断基线以 P7、P8、P10（P11 写入 6.925 ms，P12/P13 未改，P14 刷新为 6.125 ms）的 JSON 为准。P9/P11/P12/P13/P14 的 headless 结果只说明场景构建降到预算内，P10/P11/P12/P13/P14 的真实窗口结果也不含 present/vsync，均不是端到端 60fps 承诺。 P16 复用预校验 `PriceMapper` 后，同窗 A/B 的 headless P95 中位为 512.33 µs（-49.84%，candles_grid 377.83 µs），真实窗口 p95 scene build 1,543.21 µs（-28.75%）、总 P95 5,838.96 µs（-3.29%）；真实总 P95 改善受未改 paint 波动抵消，基线保持 6,125.292 µs，详见 §6.7。 P17A 的可选 present/帧间隔探针不改变 `frame_work_us` 或基线：五次真实窗口运行 frame interval P95 中位 17,008.88 µs、CPU frame_work P95 中位 5,427.79 µs、present_duration P95 547.12 µs，按诊断定义 work/interval missed 均为 0（不等同 scanout 漏帧），详见 §6.8。 P17B 又新增独立的缩放/实时 tick/其他窗口尺寸补充负载（非门禁）：三次中位 P95 分别为 zoom 4,845.50 µs、realtime 5,644.88 µs、wide 5,588.33 µs，9/9 结构 health=true；P10 基线和工作负载未改，轮间方差大故暂不评估门禁，详见 §6.9。 P18A 对当前 P10 基线补齐负向门禁证据：正向两次 exit 0/PASS，临时过低基线 exit 3、机器不匹配 exit 4、非法 JSON exit 2，基线 SHA-256 未变，详见 §6.10。

## 8. CI

`.github/workflows/ci.yml` 含四个 job：

- `test`（`macos-latest`）：`cargo fmt --all -- --check`、workspace clippy、gpui feature clippy、workspace 测试、gpui feature 测试（含 `p7_polish`）、依赖守卫（core 不得依赖 gpui；仅单一 `gpui v0.3.0`；无重复 gpui）。
- `benchmark`（`runs-on: [self-hosted, macOS, arm64, klinegp-baseline]`）：在带有已登记标签的固定硬件 runner 上执行 `bash scripts/bench_gate.sh --baseline docs/benchmarks/p7-baseline.json`。基线机器不同不能比较（脚本会 exit 4），所以不能用托管 runner 冒充；未注册该 runner 时此 job 只是等待/不运行，不会显示通过。
- `frame-benchmark`（`runs-on: [self-hosted, macOS, arm64, klinegp-baseline, klinegp-gui]`）：执行 `bash scripts/frame_gate.sh --baseline docs/benchmarks/p8-frame-baseline.json`。真实窗口帧测量需要已登录且未锁屏的 WindowServer/GUI 会话，所以额外要求 `klinegp-gui` 标签；同样只有同一固定机器基线可比。
- `fullview-benchmark`（`runs-on: [self-hosted, macOS, arm64, klinegp-baseline, klinegp-gui]`）：执行 `bash scripts/fullview_gate.sh --baseline docs/benchmarks/p10-fullview-baseline.json`，对 1M 全览真实窗口 `frame_work_us` P95 做 15% 回归门禁；同样依赖固定机器 + 已登录未锁屏 GUI。

说明：P18B（2026-12-19）已注册带 `klinegp-baseline`/`klinegp-gui` 标签的自托管 runner，并 push `cda5925` 触发远端 run [50462633141](https://github.com/pengwow/KLineGP/actions/runs/50462633141)。**P18B 结束时 attempt 4 为 `completed/failure`，当时未全绿**：hosted `test` 与旧内核的 `frame-benchmark` 沿用 PASS；宿主重启升级到 macOS 27.3 / Darwin 27.3.0 后，attempt 4 的 `benchmark`（P7 实测 34.25 µs 后因 baseline machine 不匹配 exit 4）与 `fullview-benchmark`（同样 exit 4）FAIL，三份基线仍为 Darwin 27.2.0，未改基线或 gate 脚本。详见 [§6.11](#611-p18b-自托管-runner-与远端-ci-核验2026-12-19未全绿阻塞) 与 [P18B 报告](superpowers/specs/2026-12-19-klinegp-p18b-report.md)。

**P18C 最终状态（2026-12-19）**：用户授权刷新并 push `2094990` 后，run [50470077616](https://github.com/pengwow/KLineGP/actions/runs/50470077616) 在 **attempt 10 `completed/success`**，四个 required job 全绿：hosted test 506 passed/0 failed；P7 28.00 µs PASS；P8 2471.62 µs PASS（health true）；P10 **5911.83 µs PASS**（+12.28%，limit 6054.80，health true，exit 0）。中间 attempts 1–9 的真实失败、锁屏阻塞及 runner 调度对齐过程完整保留在 [§6.12](#612-p18c-macos-273-固定机基线刷新与远端-ci-全绿2026-12-19) 与 [P18C 报告](superpowers/specs/2026-12-19-klinegp-p18c-baseline-refresh-report.md)；基线 machine 已匹配 Darwin 27.3.0，未改 workflow/gate 脚本或 15% 阈值。

## 9. 重新生成基线与限制

- 仅在同一固定机器、同一工具链下 `bash scripts/bench_gate.sh --update` 并提交 `docs/benchmarks/p7-baseline.json`；P8 真实窗口基线用 `bash scripts/frame_gate.sh --update` 提交 `docs/benchmarks/p8-frame-baseline.json`；P10 1M 真实窗口基线用 `bash scripts/fullview_gate.sh --update` 提交 `docs/benchmarks/p10-fullview-baseline.json`。更换 CPU/OS/编译器/关键依赖后必须重新基线；P8/P10 还需已登录未锁屏的 GUI 会话。
- 采样应在机器相对空闲时进行；best-of-16 已能抵抗一般调度噪声，但严重后台负载/降频仍可能让门禁误报。复测时若接近 15% 边界，先确认无并行构建再复跑。
- 合成数据是固定种子的随机游走，不代表所有真实行情（跳空、稀疏、极端值）；视口 1280×720。P7/P8 的 bar 宽 8 覆盖 100k 默认平移；P10 的 bar_width=0.001 覆盖 1,000,000 bar 全览下 420 帧小步平移，但不覆盖缩放过渡、实时 tick 或 1M 下其他视口尺寸。
- 工作负载覆盖 7 种 Overlay 的可见绘制路径、4 pane、默认 5 指标；不覆盖参数对话框、图例交互命中、加载横幅、主题 light、显式 symbol 精度/非 UTC 时区选项（这些由功能测试覆盖）。
- 指标已用 `black_box` 防止 finish/读数被优化掉；未启用 PGO/LTO/CPU 特定 flags，与默认 release 构建一致。
- P7 headless 门禁不替代 P8/P10 真实窗口帧门禁；三者互补（P7 基线 P95 33.42 µs、P8 基线 4.11 ms、P10 基线经 P11 刷新为 6.925 ms、P14 再刷新为 6.125 ms；P11/P14 复跑均 PASS）。P8 门禁只覆盖 100k 默认平移 + 7 Overlay；P10 门禁只覆盖 1M 全览 bar_width=0.001 的 420 帧小步平移；两者都不含缩放过渡、实时 tick、跨屏缩放、系统重负载、GPU present/vsync。1M 全览：P8 历史 headless P95 92.30 ms 未达标，P9 headless 优化到中位 10.20 ms（61.1% 预算），P11 headless 进一步到 2.57 ms；P10 真实窗口 P95 中位 13.61 ms（81.5% 预算），P11 真实窗口降到 6.91 ms（41.4% 预算）并刷新 1M 门禁基线；P12 移除极端密度指标近似，真实窗口 7.28 ms（43.6%，仍在门限内），headless 2.77 ms，不刷新基线；P13 为精确查询加全局缓存与游标式列区间，真实窗口 6.88 ms（41.2%，较 P12 -5.6%）、headless 2.26 ms（较 P12 -18.6%），同样不刷新基线（update 捕获的 P95 9,887 µs 离群已拒绝并恢复 6,925.041 µs）；P14 用 Series 块摘要清除 1M bar 自缩放扫描，真实窗口 6.09 ms（36.5%，较 P13 -11.4%）、headless 1.24 ms（较 P13 -44.8%），p95 scene build 2.23 ms、paint 3.88 ms，并把 1M 基线刷新为 **P95 6,125.292 µs / limit 7,044.09 µs**（旧 6,925.041 副本保存在 P14 证据）；详见 §6.1/§6.2/§6.3/§6.4/§6.5/§6.6、P9/P10/P11/P12/P13/P14 报告与 ADR 0004/0005/0006/0007/0008/0009。
- `p8_scale_bench` 的峰值 RSS 是整进程 `/usr/bin/time -l` maximum resident set size（含 1M 数据、指标数组、场景及分配器保留）；P10 `p10_fullview_bench` 的 RSS 同样包含 GPUI 窗口/字体/绘制场景，两者不能直接比较，也不等同于设计 §9.3 的单 bar 内存预算口径；仅作压力参考。P11 的 Series 摘要约 0.6 MB/1M bars，只覆盖完整 closed 块；边界/forming/非法 scale 仍逐 bar，`prepend_closed` O(n) 重建摘要；p95 paint 在 P11 约 3.30 ms、P12 约 3.18 ms，受环境波动且未改 GPUI paint；P12 的 `OutputBlocks` 新增首/末非有限值块摘要，精确列聚合使 headless `indicators` 中位约 0.40 ms（P11 约 0.12 ms），真实窗口 P95 +5.4% 但仍在未刷新的 P10 基线 15% 门限内，详见 §6.4。 P13 保留 P12 的精确语义与原块摘要，为 `OutputBlocks` 增加全局首/末非有限下标及有限 `min/max` 缓存（每输出固定小字段，截断时 O(blocks) 重建），并把指标列区间改为游标式；headless `indicators` 中位回落到约 0.14 ms，headless/真实窗口 P95 分别较 P12 降低 18.6%/5.6%，真实窗口较旧基线仅低约 0.7%，故不刷新基线；`frame_work_us` 仍不含 present/vsync，且本轮处于高负载窗口（update 尝试的 9,887 µs 离群已拒绝），详见 §6.5 与 P13 报告。 P14 为 `Series` 增加完整块全局 `min_low`/`max_high` 缓存（`Option<(f64,f64)>`，每 Series 固定小字段；refresh O(1) 合并、截断/前插 rebuild O(blocks) 重建），`bar_price_bounds` 让 0..len 完整前缀 O(1)、其他区间按完整块摘要（1M 约 15,625 块）+ 首尾逐 bar；`autoscale_price`/`autoscale_price_with_blocks` 不再逐根扫描 1M low/high，p95 scene build 约 3.55→2.23 ms。`frame_work_us` 仍不含 present/vsync；本轮 load average 约 15–19，headless run2 P95 2.90 ms 为调度尖峰，真实窗口 p95 paint 3.88 ms 受环境波动但总 P95/基线样本一致；1M 基线已刷新为 6,125.292 µs / 7,044.09 µs。P14 后 headless 最大项为 `candles_grid`（约 1.0 ms）、真实窗口最大项为 paint encode（约 3.9 ms，占 P95 约 64%）；P16 为蜡烛/指标的价格映射新增一次预校验的 `PriceMapper`，并让 Column 回退借用 closed/forming 切片；同窗 A/B 下 headless P95 1,021.38→512.33 µs（candles_grid 862.00→377.83 µs）、真实总 P95 6,037.83→5,838.96 µs（p95 scene build 2,165.96→1,543.21 µs；paint 3,924.17→4,366.13 µs 属环境波动），基线不刷新；详见 §6.7 与 P16 报告。 2026-12-19 P18C 在 macOS 27.3 上刷新固定机基线后，当前可阻断基线为 P7 **27.833 µs**、P8 **2179.667 µs**、P10 **5265.041 µs**（均 Darwin 27.3.0，threshold 15%）；旧 Darwin 27.2.0 数值保留为历史对照，见 §6.12。
