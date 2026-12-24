---
title: Getting Started
description: Install KLineGP 0.1.0, match its pinned Rust and GPUI versions, and run the first examples.
---

# Getting Started

KLineGP is a Rust-native K-line chart engine for desktop applications built with GPUI. It is a library that you embed in your own app: the host owns the window, the data, and the layout, while KLineGP supplies the chart view, indicators, drawing tools, and scene construction.

The workspace contains three crates:

- `klinegp` — the unified facade. It re-exports the core and GPUI layers and provides versioned Overlay JSON persistence.
- `klinegp-core` — the pure computation kernel: data, coordinates, indicators, drawing tools, and scene construction. It has no GPUI dependency and can be used on its own for data, indicators, and scene work.
- `klinegp-gpui` — the GPUI 0.3 adapter: offscreen preparation, painting, text caching, and input adaptation.

## Requirements

- **Rust 1.100.0** — the repository pins the toolchain in [`rust-toolchain.toml`](https://github.com/pengwow/KLineGP/blob/main/rust-toolchain.toml), uses edition 2024, and includes rustfmt and clippy.
- **GPUI 0.3.0, exactly** — a host that directly depends on the chart library must use the same `gpui 0.3.0` as `klinegp-gpui`; pin it with `gpui = "=0.3.0"`.
- **A desktop session** — the real-window examples require an available desktop session.

## Install

KLineGP `0.1.0` is published on [crates.io](https://crates.io/crates/klinegp) under Apache-2.0. Add the facade and the matching GPUI dependency to your host's `Cargo.toml`:

```toml
[dependencies]
klinegp = "0.1.0"
gpui = "=0.3.0"
```

For data, indicators, and scene construction without GPUI, depend on `klinegp-core` alone:

```toml
[dependencies]
klinegp-core = "0.1.0"
```

API reference: [docs.rs/klinegp](https://docs.rs/klinegp) and [docs.rs/klinegp-core](https://docs.rs/klinegp-core). Version history: [CHANGELOG.md](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md).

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

- [`basic_candles`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs) — the real-window entry point; it also provides CLI modes such as `--crosshair-demo`, `--p6-demo --showcase`, `--zoom-check`, and `--frame-bench`.
- [`loader_demo`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/loader_demo.rs) — history loading and automatic pagination.
- [`realtime_feed`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/realtime_feed.rs) — real-time ticks.
- [`p6_overlay_demo`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p6_overlay_demo.rs) — Overlay drawing and editing.
- [`custom_indicator`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs) — the smallest runnable compile-time Rust custom indicator.

## Next steps

- [Embedding](embedding.md) — mount `KLineChartView` in a GPUI host, choose a layout, inject data, and connect events and Overlay persistence.
- [Capabilities](capabilities.md) — data loading, chart styles, indicators, overlays, axes, events, and the current boundaries.
- [Web Demo](web-demo.md) — the browser preview and how to run it locally.
- <a href="../preview-web/" target="_blank" rel="noopener">Full Web demo</a> — the complete preview with the GPUI header and its own controls.
