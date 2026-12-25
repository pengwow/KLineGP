# KLineGP

[English](README.md) | [简体中文](README.zh-CN.md)

KLineGP is a Rust-native financial candlestick charting library for desktop applications built with GPUI. `klinegp-core` handles data, coordinates, indicators, drawing tools, and scene construction; `klinegp-gpui` provides offscreen preparation, painting, text caching, and input adaptation for GPUI 0.3; `klinegp` is the unified facade with versioned Overlay JSON persistence.

The library is embedded in a host application that owns the window and supplies market data through `Series`, `DataLoader`, and `Tick`. The in-repo Web and desktop previews render the same Rust/GPUI chart code with deterministic synthetic data; neither connects to a market feed or includes a full trading terminal.

The current release is `0.2.0`, licensed under Apache-2.0.

**Documentation center (site root):** [English docs](https://pengwow.github.io/KLineGP/) · [中文文档](https://pengwow.github.io/KLineGP/zh/)

**Full Web Demo:** [Open the full Demo](https://pengwow.github.io/KLineGP/preview-web/)

## Web preview

![KLineGP web preview: KLINE-DEMO at 1m during 1× simulated tick playback, showing the dashed blue last-price line at 68.85 beside the dynamic order book and recent trades](demo/preview-web/assets/readme-overview.jpg)

<p align="center"><sub>Web preview: KLINE-DEMO · 1m · 1× simulated tick playback (Ticks 6, Bars 20,001, Last 68.85). The chart, order book, and recent trades all use deterministic synthetic data; the screenshot predates the CHANNEL custom indicator.</sub></p>

The Web preview is a static GPUI Web/WebAssembly build for desktop browsers with WebGPU or WebGL2. It demonstrates offline deterministic tick playback, the dashed last-price line, a dynamic order book with recent trades, and a browser-side performance matrix. Source, build steps, and the embed protocol: [demo/preview-web/README.md](demo/preview-web/README.md).

## Highlights

- **Charting:** four-pane analysis or single-pane layout, six main-chart styles, 27 built-in indicators, compile-time Rust custom indicators, and 18 built-in Overlays with creation, editing, locking, visibility, and styling.
- **Event markers (unreleased, 0.2.0 target):** a read-only, host-owned marker layer on the main price pane — `ChartMarker` bubbles with bar or point anchors, hover and pinned detail cards, and separate `MarkersChanged` / `MarkerInteractionChanged` chart events. Not part of `Overlay` or `overlay_store`; see the Capabilities guide for behavior and limits.
- **Host integration:** multiple independent Y axes, English/Chinese UI, dark/light themes, injectable tick and tooltip formatters, chart events, hotkeys, and SVG export of the solved scene.
- **Data and scale:** closed and forming bars, asynchronous history loading through `DataLoader`, tick merging through `push_tick`, four LOD levels, and 64-bar block summaries for large series.
- **Persistence:** versioned `overlay_store` JSON for Overlays, rejecting unknown versions and duplicate ids.

## Install

Install from [crates.io](https://crates.io/crates/klinegp) (`0.2.0`):

```toml
[dependencies]
klinegp = "0.2.0"
gpui = "=0.3.0"
```

For data, indicators, and scene construction without GPUI, depend on `klinegp-core = "0.2.0"` alone. API documentation: [docs.rs/klinegp](https://docs.rs/klinegp) / [docs.rs/klinegp-core](https://docs.rs/klinegp-core). A host that directly depends on the chart library must use the same `gpui 0.3.0`. [rust-toolchain.toml](rust-toolchain.toml) pins Rust `1.100.0` (edition 2024, including rustfmt and clippy).

## Documentation

- **Docs center:** [English](https://pengwow.github.io/KLineGP/) · [简体中文](https://pengwow.github.io/KLineGP/zh/)
- **Guides:** [Getting Started](https://pengwow.github.io/KLineGP/guide/getting-started.html) · [Embedding](https://pengwow.github.io/KLineGP/guide/embedding.html) · [Capabilities](https://pengwow.github.io/KLineGP/guide/capabilities.html) · [Performance](https://pengwow.github.io/KLineGP/guide/performance.html) · [Web Demo](https://pengwow.github.io/KLineGP/guide/web-demo.html)
- **Previews:** [Full Web Demo](https://pengwow.github.io/KLineGP/preview-web/) · [Web preview guide](demo/preview-web/README.md) · [Desktop preview guide](demo/preview-desktop/README.md)
- **Project records:** [CHANGELOG.md](CHANGELOG.md) · [benchmark notes](docs/benchmark.md) · [release guide](docs/releasing.md) · [LICENSE](LICENSE)

## Development

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets
cargo test -p klinegp-gpui --features gpui-test-support --tests
# docs center unit checks (Node 22); install first with: npm --prefix docs/site ci
npm --prefix docs/site run test:unit
```

## License

Apache License 2.0. See [LICENSE](LICENSE).
