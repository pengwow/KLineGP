---
title: Performance
description: What the P7, P8 and P10 performance gates measure, how the 15% P95 regression rule works, and the fixed workloads behind them.
---

# Performance

KLineGP's performance gates are regression checks for the chart itself. They run fixed synthetic workloads and compare a current P95 against a baseline captured on the same machine. They are not cross-library comparisons, FPS promises, or a mobile or multi-platform SLA.

## What the gates measure

- **P7 — offline pure-core scene construction P95.** The headless `scene_build_us` metric covers the pure-core scene build only: layout, indicator sync and calculation, autoscale, ticks, panes, candles, indicators, axes, legend, Overlays, and `SceneBuilder::finish()`. It runs without a GPUI window and excludes GPUI paint and encode, present, vsync, and the window frame interval. The fixed workload is 100,000 one-minute synthetic bars in a 1280×720 logical viewport, with four panes, five indicator bindings, seven Overlays, 30 warmup frames, and 600 sampled frames.
- **P8 — real-window frame-work P95 for the 100k workload.** `frame_work_us` covers scene build plus GPUI paint encode, but not present, vsync, or the GPU frame interval. The fixed workload is 100,000 one-minute synthetic bars in a 1280×720 real window, with the default four panes, five indicator bindings, seven Overlays, and a 420-frame pan sweep driven by the real-window `basic_candles --frame-bench` example.
- **P10 — real-window frame-work P95 for the 1M full-view workload.** This gate uses the same `frame_work_us` metric on 1,000,000 one-minute synthetic bars at `bar_width = 0.001` (fully zoomed out, all bars visible), with four panes, five indicators, seven Overlays, and a 420-frame sweep driven by `p10_fullview_bench`. The fixed full-view workload exercises the Column LOD path; the complete notes describe this workload and the follow-up LOD, block-summary, and caching probes.

P9, P11, and later investigations, as well as the other probes (including the 1M headless, zoom, realtime, and alternate-window workloads), are not restated here as new results. Read them in the [complete benchmark notes](https://github.com/pengwow/KLineGP/blob/main/docs/benchmark.md).

## Baselines and the 15% rule

Baselines are machine-specific and are generated on the fixed macOS arm64 baseline machine (Apple M4). Changing the CPU, OS, toolchain, or a key dependency requires new baselines on that machine. P8 and P10 additionally need a real, logged-in, unlocked GUI session. Numbers from hosted runners are not directly comparable with local baseline runs.

A gate blocks when the current P95 is above the baseline P95 multiplied by `(1 + 0.15)`: more than 15% above the baseline. Gates do not relax their thresholds automatically. The scripts report a machine mismatch or an invalid baseline separately instead of silently coercing the result.

`frame_work_us` excludes GPU present and vsync, so it does not prove an end-to-end frame rate. Results belong to the fixed environment and fixed workload where they were captured, not to other hardware, other workloads, or mobile and multi-platform targets.

## Running the gates

The baseline JSON files are local and git-ignored under `docs/benchmarks/`. Generate them on the target machine first, refresh them after a machine or OS change, and then run the gates:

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

The gate scripts are [bench_gate.sh](https://github.com/pengwow/KLineGP/blob/main/scripts/bench_gate.sh), [frame_gate.sh](https://github.com/pengwow/KLineGP/blob/main/scripts/frame_gate.sh), and [fullview_gate.sh](https://github.com/pengwow/KLineGP/blob/main/scripts/fullview_gate.sh). P7 uses [p7_bench.rs](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p7_bench.rs), P8 uses [basic_candles.rs](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs), and P10 uses [p10_fullview_bench.rs](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p10_fullview_bench.rs). Complete workload definitions, measurement details, and the later probes are in the [benchmark notes](https://github.com/pengwow/KLineGP/blob/main/docs/benchmark.md).
