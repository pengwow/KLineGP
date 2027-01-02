---
title: 快速开始
description: 安装 KLineGP，匹配固定的 Rust 与 GPUI 版本，运行第一个窗口或终端图表并浏览示例。
---

# 快速开始

KLineGP 是高性能的 Rust 原生金融图表引擎，提供 GPUI 与终端 TUI 两种渲染端。它是一个嵌入宿主应用的库：窗口或终端、数据和布局由宿主负责，KLineGP 提供图表视图、指标、画线工具与场景构建。

工作区包含六个 crate：

- `klinegp`：统一门面，重导出 core 与 GPUI 适配层，并提供带版本号的 Overlay JSON 持久化。
- `klinegp-core`：纯计算内核，负责数据、坐标、指标、画线工具与场景构建；不依赖 GPUI，可单独用于数据、指标或场景工作。
- `klinegp-agg`：独立的逐笔转 OHLCV 聚合 crate：`TradeTick` 输入、多周期 `Period` 桶、可选的时区/DST 日历边界与预置历史。它只依赖 `klinegp-core`，不依赖 GPUI、TUI 或网络；见[逐笔聚合](aggregation.md)。
- `klinegp-gpui`：GPUI 0.3 适配层，负责离屏准备、绘制、文本缓存与输入适配。
- `klinegp-tui`：面向共享 core 场景的 ratatui 栅格化库，支持 truecolor/256/16/mono 调色板与盲文子格几何；可选的 `app` feature 提供平台无关的终端应用状态、键盘动作与合成 Tick 播放，供原生 CLI 与浏览器演示共用。
- `klinegp-cli`：原生终端事件循环，安装为 `klinegp` 二进制；支持 CSV/合成数据与 `--once` / `--ansi` 单帧输出。

## 环境要求

- **Rust 1.101.0**：仓库通过 [`rust-toolchain.toml`](https://github.com/pengwow/KLineGP/blob/main/rust-toolchain.toml) 固定工具链，使用 edition 2024，并包含 rustfmt 与 clippy。
- **GPUI 恰好为 0.3.0**：直接依赖图表库的宿主必须使用与 `klinegp-gpui` 一致的 `gpui 0.3.0`，以 `gpui = "=0.3.0"` 固定版本。
- **可用的桌面会话**：真实窗口示例需要可用的桌面会话。

## 安装

KLineGP 以 Apache-2.0 许可证发布在 [crates.io](https://crates.io/crates/klinegp)。在宿主的 `Cargo.toml` 中加入门面与匹配的 GPUI 依赖：

```toml
[dependencies]
klinegp = "0.10.0"
gpui = "=0.3.0"
```

只使用数据、指标与场景构建而不使用 GPUI 时，可只依赖 `klinegp-core`：

```toml
[dependencies]
klinegp-core = "0.10.0"
```

如需独立于渲染端的逐笔转 OHLCV 聚合，依赖 `klinegp-agg = "0.10.0"`；当日历桶需要遵循 IANA 时区与 DST 规则时，启用其 `iana-timezone` feature。见[逐笔聚合](aggregation.md)。

API 文档：[docs.rs/klinegp](https://docs.rs/klinegp)、[docs.rs/klinegp-core](https://docs.rs/klinegp-core) 与 [docs.rs/klinegp-agg](https://docs.rs/klinegp-agg)。版本历史见 [CHANGELOG.md](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md)。

## 第一个窗口

最小宿主用少量合法 `Bar` 构造 `Series`，在 `gpui_platform::application()` 中创建图表，并把它挂载到实现 `Render` 的宿主 Entity 上。`Bar` 的时间戳为 UTC 毫秒且严格递增；每根 bar 必须满足 `high >= max(open, close)`、`low <= min(open, close)` 与 `volume >= 0`：

```rust
use gpui::{
    Bounds, Context, Entity, Render, Window, WindowBounds, WindowOptions, div, prelude::*, px, size,
};
use klinegp_core::{Bar, Period, Series, Theme};
use klinegp_gpui::{ChartConfig, KLineChartView};

struct ChartHost {
    chart: Entity<KLineChartView>,
}

impl Render for ChartHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.chart.clone())
    }
}

fn main() {
    // ts in UTC milliseconds, strictly increasing; high >= max(open, close), low <= min(open, close), volume >= 0.
    let bars = [
        Bar { ts: 1_704_067_200_000, open: 100.0, high: 101.2, low: 99.4, close: 100.8, volume: 1_200.0 },
        Bar { ts: 1_704_067_260_000, open: 100.8, high: 102.0, low: 100.1, close: 101.5, volume: 980.0 },
        Bar { ts: 1_704_067_320_000, open: 101.5, high: 101.9, low: 100.6, close: 101.0, volume: 1_450.0 },
    ];
    let series = Series::from_closed("DEMO", Period::Min1, bars).expect("valid bars");

    gpui_platform::application().run(move |cx| {
        let bounds = Bounds::centered(None, size(px(960.0), px(600.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |_window, cx| {
                // Hand the series and single-pane config to the view and mount it in the Render host.
                let chart = cx.new(|cx| {
                    KLineChartView::new(series, ChartConfig::single_pane(), Theme::dark(), cx)
                });
                cx.new(|_cx| ChartHost { chart })
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
```

真实原生窗口还需要同版本的 `gpui_platform`，并使用示例一致的 features：`gpui_platform = { version = "=0.3.0", default-features = false, features = ["font-kit", "wayland", "runtime_shaders", "x11", "multithreaded"] }`。`klinegp-gpui` 的示例从 `klinegp_core` 与 `klinegp_gpui` 导入；只依赖 `klinegp` 门面的宿主则从 `klinegp` 导入同一批类型。完整真实窗口入口（含标题栏、合成数据与命令行模式）见 [`basic_candles`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs)，使用 `cargo run --release -p klinegp-gpui --example basic_candles` 运行。

## 构建与测试

在仓库根目录执行：

```sh
# Compile checks and full tests
cargo check --workspace
cargo test --workspace --all-targets

# Full test suite with GPUI test support
cargo test -p klinegp-gpui --features gpui-test-support --tests

# Run a real-window example
cargo run --release -p klinegp-gpui --example basic_candles
```

## 示例

可运行示例位于 `crates/klinegp-gpui/examples/`。统一使用 `cargo run --release -p klinegp-gpui --example <name>` 启动；上一节运行的就是 `basic_candles`。

| 示例 | 用途 | 运行命令 |
| --- | --- | --- |
| [`basic_candles`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs) | 真实窗口入口，同时提供 `--crosshair-demo`、`--p6-demo --showcase`、`--zoom-check` 与 `--frame-bench` 等模式。 | `cargo run --release -p klinegp-gpui --example basic_candles` |
| [`loader_demo`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/loader_demo.rs) | 异步历史数据加载、自动翻页与失败重试。 | `cargo run --release -p klinegp-gpui --example loader_demo` |
| [`realtime_feed`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/realtime_feed.rs) | 实时 tick 推送。 | `cargo run --release -p klinegp-gpui --example realtime_feed` |
| [`p6_overlay_demo`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p6_overlay_demo.rs) | Overlay 画线与编辑。 | `cargo run --release -p klinegp-gpui --example p6_overlay_demo` |
| [`custom_indicator`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs) | 最小的编译期 Rust 自定义指标示例。 | `cargo run --release -p klinegp-gpui --example custom_indicator` |
| [`p0_spike`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p0_spike.rs) | 初始原型与验证。 | `cargo run --release -p klinegp-gpui --example p0_spike` |
| [`p7_bench`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p7_bench.rs) | 离线纯 core 场景构建基准。 | `cargo run --release -p klinegp-gpui --example p7_bench` |
| [`p8_scale_bench`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p8_scale_bench.rs) | 100k 规模工作负载示例。 | `cargo run --release -p klinegp-gpui --example p8_scale_bench` |
| [`p10_fullview_bench`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p10_fullview_bench.rs) | 1M 全览基准。 | `cargo run --release -p klinegp-gpui --example p10_fullview_bench` |
| [`p17b_workloads`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p17b_workloads.rs) | 补充负载脚本对应的示例。 | `cargo run --release -p klinegp-gpui --example p17b_workloads` |

## 下一步

- [嵌入](embedding.md)：在 GPUI 宿主中挂载 `KLineChartView`，选择布局，注入数据，并接入事件与 Overlay 持久化。
- [数据接入](data-integration.md)：用 `Series`、`DataLoader` 与 `Tick` 向图表注入数据、推送 tick，并切换品种或周期。
- [自定义指标](custom-indicators.md)：实现、注册并配置编译期 Rust 自定义指标。
- [能力](capabilities.md)：数据加载、图表形态、指标、画线、坐标轴、事件与当前边界。
- [Web 演示](web-demo.md)：浏览器预览及本地运行方式。
- <a href="../../preview-web/" target="_blank" rel="noopener">完整 Web Demo</a>：带 GPUI 顶栏与完整控件的完整预览。
