# Getting Started

KLineGP is a high-performance, Rust-native financial charting engine with GPUI and terminal TUI renderers. It is a library that you embed in your own app: the host owns the window or terminal, the data, and the layout, while KLineGP supplies the chart view, indicators, drawing tools, and scene construction.

The workspace contains six crates:

- `klinegp` — the unified facade. It re-exports the core and GPUI layers and provides versioned Overlay JSON persistence.
- `klinegp-core` — the pure computation kernel: data, coordinates, indicators, drawing tools, and scene construction. It has no GPUI dependency and can be used on its own for data, indicators, and scene work.
- `klinegp-agg` — the independent tick-to-OHLCV aggregation crate: `TradeTick` input, multi-period `Period` buckets, optional time-zone/DST calendar boundaries and seeded history. It depends only on `klinegp-core` and has no GPUI, TUI or network dependency; see [Tick Aggregation](https://pengwow.github.io/KLineGP/guide/aggregation.html).
- `klinegp-gpui` — the GPUI 0.3 adapter: offscreen preparation, painting, text caching, and input adaptation.
- `klinegp-tui` — the ratatui rasterizer for shared core scenes (truecolor/256/16/mono palettes and Braille sub-cell geometry), plus an optional `app` feature with platform-neutral terminal state, keyboard actions, and synthetic tick playback shared by the native CLI and browser demo.
- `klinegp-cli` — the native terminal loop installed as the `klinegp` binary, with CSV/synthetic input and `--once` / `--ansi` snapshots.

## Requirements

- **Rust 1.101.0** — the repository pins the toolchain in [`rust-toolchain.toml`](https://github.com/pengwow/KLineGP/blob/main/rust-toolchain.toml), uses edition 2024, and includes rustfmt and clippy.
- **GPUI 0.3.0, exactly** — a host that directly depends on the chart library must use the same `gpui 0.3.0` as `klinegp-gpui`; pin it with `gpui = "=0.3.0"`.
- **A desktop session** — the real-window examples require an available desktop session.

## Install

KLineGP is published on [crates.io](https://crates.io/crates/klinegp) under Apache-2.0. Add the facade and the matching GPUI dependency to your host's `Cargo.toml`:

```toml
[dependencies]
klinegp = "0.10.0"
gpui = "=0.3.0"
```

For data, indicators, and scene construction without GPUI, depend on `klinegp-core` alone:

```toml
[dependencies]
klinegp-core = "0.10.0"
```

For tick-to-OHLCV aggregation independent of the renderers, depend on `klinegp-agg = "0.10.0"`; enable its `iana-timezone` feature when calendar buckets should follow IANA zones and DST rules. See [Tick Aggregation](https://pengwow.github.io/KLineGP/guide/aggregation.html).

API reference: [docs.rs/klinegp](https://docs.rs/klinegp), [docs.rs/klinegp-core](https://docs.rs/klinegp-core) and [docs.rs/klinegp-agg](https://docs.rs/klinegp-agg). Version history: [CHANGELOG.md](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md).

## The first window

A minimal host builds a `Series` from a few valid `Bar` values, creates the chart inside `gpui_platform::application()`, and mounts it in a host entity that implements `Render`. Bar timestamps are UTC milliseconds and increase strictly; each bar must satisfy `high >= max(open, close)`, `low <= min(open, close)`, and `volume >= 0`:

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

A real native window also needs `gpui_platform` pinned to the same version with the features used by the examples: `gpui_platform = { version = "=0.3.0", default-features = false, features = ["font-kit", "wayland", "runtime_shaders", "x11", "multithreaded"] }`. The `klinegp-gpui` examples import from `klinegp_core` and `klinegp_gpui`; a host that depends on the `klinegp` facade imports the same types from `klinegp`. For the complete real-window entry point, including the titlebar, synthetic data and CLI modes, see [`basic_candles`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs) and run it with `cargo run --release -p klinegp-gpui --example basic_candles`.

## Build and test

From the root of the repository:

```sh
# Compile checks and full tests
cargo check --workspace
cargo test --workspace --all-targets

# Full test suite with GPUI test support
cargo test -p klinegp-gpui --features gpui-test-support --tests

# Run a real-window example
cargo run --release -p klinegp-gpui --example basic_candles
```

## Examples

Runnable examples live under `crates/klinegp-gpui/examples/`. Run any of them with `cargo run --release -p klinegp-gpui --example <name>`; the previous section runs `basic_candles`.

| Example | Purpose | Command |
| --- | --- | --- |
| [`basic_candles`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs) | Real-window entry point; also provides modes such as `--crosshair-demo`, `--p6-demo --showcase`, `--zoom-check`, and `--frame-bench`. | `cargo run --release -p klinegp-gpui --example basic_candles` |
| [`loader_demo`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/loader_demo.rs) | Asynchronous history loading, automatic pagination, and retry after failure. | `cargo run --release -p klinegp-gpui --example loader_demo` |
| [`realtime_feed`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/realtime_feed.rs) | Real-time tick pushes. | `cargo run --release -p klinegp-gpui --example realtime_feed` |
| [`p6_overlay_demo`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p6_overlay_demo.rs) | Overlay drawing and editing. | `cargo run --release -p klinegp-gpui --example p6_overlay_demo` |
| [`custom_indicator`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs) | Smallest compile-time Rust custom indicator. | `cargo run --release -p klinegp-gpui --example custom_indicator` |
| [`p0_spike`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p0_spike.rs) | Initial prototype and validation. | `cargo run --release -p klinegp-gpui --example p0_spike` |
| [`p7_bench`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p7_bench.rs) | Offline pure-core scene construction benchmark. | `cargo run --release -p klinegp-gpui --example p7_bench` |
| [`p8_scale_bench`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p8_scale_bench.rs) | 100k scale workload example. | `cargo run --release -p klinegp-gpui --example p8_scale_bench` |
| [`p10_fullview_bench`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p10_fullview_bench.rs) | 1M full-view benchmark. | `cargo run --release -p klinegp-gpui --example p10_fullview_bench` |
| [`p17b_workloads`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p17b_workloads.rs) | Example for the supplementary workload scripts. | `cargo run --release -p klinegp-gpui --example p17b_workloads` |

## Next steps

- [Embedding](https://pengwow.github.io/KLineGP/guide/embedding.html) — mount `KLineChartView` in a GPUI host, choose a layout, inject data, and connect events and Overlay persistence.
- [Data Integration](https://pengwow.github.io/KLineGP/guide/data-integration.html) — feed the chart with `Series`, `DataLoader` and `Tick`, push ticks, and switch symbols or periods.
- [Custom Indicators](https://pengwow.github.io/KLineGP/guide/custom-indicators.html) — implement, register and configure compile-time Rust custom indicators.
- [Capabilities](https://pengwow.github.io/KLineGP/guide/capabilities.html) — data loading, chart styles, indicators, overlays, axes, events, and the current boundaries.
- [Web Demo](https://pengwow.github.io/KLineGP/guide/web-demo.html) — the browser preview and how to run it locally.
- <a href="https://pengwow.github.io/KLineGP/preview-web/" target="_blank" rel="noopener">Full Web demo</a> — the complete preview with the GPUI header and its own controls.

---

Source: https://pengwow.github.io/KLineGP/guide/getting-started.html
