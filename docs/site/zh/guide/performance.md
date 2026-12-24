---
title: 性能
description: KLineGP 的 P7、P8 与 P10 性能门禁测量什么、15% P95 回归规则如何生效，以及它们使用的固定工作负载。
---

# 性能

KLineGP 的性能门禁是图表自身的回归检查。它们运行固定的合成工作负载，并把当前 P95 与在同一台机器上采集的基线比较。这些门禁不是跨库对比，不是 FPS 承诺，也不是移动端或多平台 SLA。

## 门禁测量什么

- **P7：离线纯 core 场景构建 P95。** headless 的 `scene_build_us` 只统计纯 core 场景构建：布局、指标同步与计算、自缩放、刻度、窗格、K 线、指标、坐标轴、图例、Overlay 以及 `SceneBuilder::finish()`。它不创建 GPUI 窗口，不包含 GPUI paint 与 encode、present、vsync 和窗口帧间隔。固定工作负载为 100,000 根一分钟合成 bar、1280×720 逻辑视口、四个窗格、五个指标绑定、七个 Overlay、30 帧预热与 600 个采样帧。
- **P8：100k 工作负载的真实窗口帧工作 P95。** `frame_work_us` 包含场景构建与 GPUI paint encode，不包含 present、vsync 或 GPU 帧间隔。固定工作负载为 100,000 根一分钟合成 bar、1280×720 真实窗口、默认四个窗格、五个指标绑定、七个 Overlay，由真实窗口示例 `basic_candles --frame-bench` 驱动 420 帧平移扫描。
- **P10：1M 全览工作负载的真实窗口帧工作 P95。** 该门禁使用同一 `frame_work_us` 口径，运行 1,000,000 根一分钟合成 bar，`bar_width = 0.001`（完全缩小，所有 bar 可见），四个窗格、五个指标、七个 Overlay，由 `p10_fullview_bench` 驱动 420 帧扫描。固定的全览工作负载覆盖 Column LOD 路径；完整说明描述了该工作负载以及后续的 LOD、块摘要与缓存探针。

P9、P11 及后续调查，以及其他探针（包括 1M headless、缩放、实时与替代窗口尺寸工作负载），不在本页重复为新的结果。请阅读[完整基准说明](https://github.com/pengwow/KLineGP/blob/main/docs/benchmark.md)。

## 基线与 15% 规则

基线是机器相关的，在固定的 macOS arm64 基线机器（Apple M4）上生成。更换 CPU、操作系统、工具链或关键依赖后，必须在对应机器上重新生成基线。P8 与 P10 还需要真实、已登录且未锁屏的 GUI 会话。托管 runner 上的数字不能与本地基线运行直接比较。

当当前 P95 高于基线 P95 乘以 `(1 + 0.15)`（即高出基线 15% 以上）时，门禁阻断；门禁不会自动放宽阈值。脚本会单独报告机器不匹配或基线无效，不会静默地当作通过。

`frame_work_us` 不包含 GPU present 与 vsync，因此不能证明端到端帧率。结果只属于采集时的固定环境与固定工作负载，不适用于其他硬件、其他工作负载，也不构成移动端或多平台目标。

## 运行门禁

基线 JSON 仅保留在本地，并被 git 忽略在 `docs/benchmarks/` 下。先在目标机器上生成基线，只在机器或操作系统变化后刷新，然后运行门禁：

```sh
# Regenerate on the fixed baseline machine
# after an OS or hardware change
bash scripts/bench_gate.sh --update
bash scripts/frame_gate.sh --update
bash scripts/fullview_gate.sh --update

# Run the 15% P95 regression gates
bash scripts/bench_gate.sh
bash scripts/frame_gate.sh
bash scripts/fullview_gate.sh
```

门禁脚本为 [bench_gate.sh](https://github.com/pengwow/KLineGP/blob/main/scripts/bench_gate.sh)、[frame_gate.sh](https://github.com/pengwow/KLineGP/blob/main/scripts/frame_gate.sh) 与 [fullview_gate.sh](https://github.com/pengwow/KLineGP/blob/main/scripts/fullview_gate.sh)。P7 使用 [p7_bench.rs](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p7_bench.rs)，P8 使用 [basic_candles.rs](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs)，P10 使用 [p10_fullview_bench.rs](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p10_fullview_bench.rs)。完整的工作负载定义、测量细节与后续探针见[基准说明](https://github.com/pengwow/KLineGP/blob/main/docs/benchmark.md)。
