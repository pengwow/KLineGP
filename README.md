# KLineGP

[English](README.md) | [简体中文](README.zh-CN.md)

KLineGP is a high-performance, Rust-native financial charting library with two rendering targets: GPUI for desktop applications and a TUI for terminals. `klinegp-core` handles data, coordinates, indicators, drawing tools, and scene construction; `klinegp-gpui` provides offscreen preparation, painting, text caching, and input adaptation for GPUI 0.3; `klinegp` is the unified facade with versioned Overlay JSON persistence; `klinegp-tui` rasterizes the same core scenes for terminals and, with its optional `app` feature, holds the platform-neutral terminal state and input shared by the native `klinegp-cli` binary and the browser demo; `klinegp-agg` is an independent crate that aggregates trade ticks into multi-period OHLCV bars.

The library is embedded in a host application that owns the window or terminal and supplies market data through `Series`, `DataLoader`, and `Tick`. The in-repo Web, desktop, and terminal previews render the same Rust chart semantics with deterministic synthetic data; none of them connects to a market feed or includes a full trading terminal.

The current release is `0.10.0`, licensed under Apache-2.0.

**Documentation center (site root):** [English docs](https://pengwow.github.io/KLineGP/) · [中文文档](https://pengwow.github.io/KLineGP/zh/)

**Full Web Demo:** [Open the full Demo](https://pengwow.github.io/KLineGP/preview-web/)

## Web preview

![KLineGP web preview: KLINE-DEMO at 1m during 1× simulated tick playback, showing the dashed blue last-price line at 68.85 beside the dynamic order book and recent trades](demo/preview-web/assets/readme-overview.jpg)

<p align="center"><sub>Web preview: KLINE-DEMO · 1m · 1× simulated tick playback (Ticks 6, Bars 20,001, Last 68.85). The chart, order book, and recent trades all use deterministic synthetic data; the screenshot predates the CHANNEL custom indicator.</sub></p>

The Web preview is a static GPUI Web/WebAssembly build for desktop browsers with WebGPU or WebGL2. It demonstrates offline deterministic tick playback, the dashed last-price line, a dynamic order book with recent trades, and a browser-side performance matrix. Source, build steps, and the embed protocol: [demo/preview-web/README.md](demo/preview-web/README.md).

## Highlights

- **Charting:** four-pane analysis or single-pane layout, six main-chart styles, 27 built-in indicators, compile-time Rust custom indicators, and 18 built-in Overlays with creation, editing, locking, visibility, and styling.
- **Creative workspace:** multi-selection with platform-modifier toggles, Shift marquee selection, grouped dragging, bulk lock/visibility/style/delete, in-memory undo/redo with host transactions (`history_capacity`), versioned clipboard copy/cut/paste (`PasteOffset::{Auto, None, Data}`), duplication, and host-modal text editing via request/writeback events (the IME gate has not passed, so no inline editor is shipped).
- **Event markers:** a read-only, host-owned marker layer that can target the main price pane or any pane in the effective layout — `ChartMarker.pane`, `MarkerShape` `Bubble`/`Dot`/`Flag`, palette or custom RGBA `OverlayColor`, bar or point anchors, hover summaries and pinned detail cards (GPUI), `[`/`]` keyboard navigation (GPUI), per-frame `MarkerLayoutStats` and strict `marker_store` v1 JSON. Separate `MarkersChanged` / `MarkerInteractionChanged` chart events; not part of `Overlay`, `overlay_store` or `workspace_store`; see the Capabilities guide for behavior and limits.
- **View linking (GPUI):** `ChartLinkGroup` mirrors the main-pane visible time window and crosshair across member `KLineChartView` entities by time, including cross-period views; members are weak references, attach is passive, and peers apply silently without feedback loops. Not supported in the TUI.
- **Time zones:** a chart-level `ChartTimeZone` (fixed offset, host `TimeZoneResolver`, or the opt-in `iana-timezone` feature with bundled tzdb and DST rules) resolves axis labels, crosshair bubbles, tooltip times and `TimeLabelContext.timezone` per timestamp. `DisplayOptions` remains `Copy` and keeps `show_timezone_suffix`; GPUI and TUI expose `time_zone()` / `set_time_zone()` without an interactive time zone picker. Default builds add no time zone dependency.
- **Host integration:** multiple independent Y axes, English/Chinese UI, dark/light themes, injectable tick and tooltip formatters, chart events, hotkeys, and SVG export of the solved scene.
- **Data and scale:** closed and forming bars, asynchronous history loading through `DataLoader`, tick merging through `push_tick`, four LOD levels, and 64-bar block summaries for large series.
- **Tick aggregation:** the optional `klinegp-agg` crate turns `TradeTick` trades into multi-period OHLCV bars with fixed UTC-aligned or calendar buckets, a `ChartTimeZone` (UTC by default, fixed offsets, or IANA/DST via the `iana-timezone` feature), deterministic issue reporting, seeded history and snapshots. It is headless: no trading calendar, network feed, persistence or `Series` writes.
- **Terminal charts:** `klinegp-tui` maps shared core scenes to `ratatui-core` buffers with truecolor/256/16/mono palettes, CJK-aware text and mono shape redundancy; `klinegp-cli` adds a two-pane chart, synthetic/CSV input, keyboard pan/zoom/follow/reset, a keyboard crosshair with legend values and tooltips, read-only pointer hover and overlay selection, playback/speed/theme/period/reset controls, and `--once`/`--ansi` snapshots. Hosts can pass read-only Overlays and Markers via `replace_overlays`/`replace_markers` and push updates with `apply_tick`/`apply_bar`. The TUI renders and hit-tests multi-pane markers with `Bubble`/`Dot`/`Flag` shapes and palette or custom RGBA colours from the shared core scene; fixed marker detail cards, keyboard marker navigation and `ChartLinkGroup` linking are GPUI-only, and `marker_store` is a host-side persistence facade. Overlays and markers remain host-owned: editing, parameter dialogs and built-in live feeds are not supported.
- **Persistence:** versioned `overlay_store` v2 JSON for Overlays (reading v1), `marker_store` v1 JSON for event markers, and `workspace_store` v2 snapshots for Overlays, indicators, panes/Y axes, chart style, display options, the chart time zone and theme overrides with `Strict`/`SkipUnknown` atomic restore (v1 documents still read and map to a fixed zone); all reject unknown versions and duplicate ids.

## Install

Install the library from [crates.io](https://crates.io/crates/klinegp) (`0.10.0`):

```sh
cargo add klinegp
```

Or add it to `Cargo.toml` directly. A host that renders with GPUI must use the same `gpui` version as `klinegp-gpui`:

```toml
[dependencies]
klinegp = "0.10.0"
gpui = "=0.3.0"
```

For data, indicators, and scene construction without GPUI, depend on `klinegp-core = "0.10.0"` alone:

```sh
cargo add klinegp-core
```

For trade-tick aggregation without either renderer, depend on `klinegp-agg = "0.10.0"`; enable `iana-timezone` for IANA zones and DST:

```sh
cargo add klinegp-agg
```

For terminal rendering without GPUI, depend on `klinegp-tui = "0.10.0"`. Its default build is a pure `ratatui-core` rasterizer; enable `app` for the platform-neutral terminal state, keyboard actions, and synthetic tick playback:

```sh
cargo add klinegp-tui
```

```toml
[dependencies]
klinegp-tui = { version = "0.10.0", features = ["app"] }
```

API documentation: [docs.rs/klinegp](https://docs.rs/klinegp) / [docs.rs/klinegp-core](https://docs.rs/klinegp-core) / [docs.rs/klinegp-agg](https://docs.rs/klinegp-agg) / [docs.rs/klinegp-tui](https://docs.rs/klinegp-tui). [rust-toolchain.toml](rust-toolchain.toml) pins Rust `1.101.0` (edition 2024, including rustfmt and clippy).

### Terminal CLI

`klinegp-cli` is not published to crates.io (`publish = false`). Install the `klinegp` binary from the repository:

```sh
cargo install --git https://github.com/pengwow/KLineGP.git --locked klinegp-cli
```

Or install it from a local checkout:

```sh
cargo install --path crates/klinegp-cli --locked
```

Cargo installs the `klinegp` binary into its bin directory (`$CARGO_HOME/bin`, `~/.cargo/bin` by default).

## Terminal charts

`klinegp-tui` is a `ratatui-core` rasterizer for shared core scenes; its optional `app` feature owns the platform-neutral terminal application state, input, and deterministic data, and `klinegp-cli` adds the native crossterm loop installed as `klinegp`. It covers CSV and deterministic synthetic data, main + volume panes, MA(20)/MA(60)/VOL, keyboard pan/zoom/follow/reset, a keyboard crosshair with legend values and tooltip, read-only pointer hover and overlay selection, playback/speed/theme/period/reset controls, host-driven `apply_tick`/`apply_bar` updates, and `--once` / `--ansi` single-frame output whose default bytes stay stable. The same state and renderer also run in a browser through WASM in the [browser TUI demo](demo/preview-tui-web/README.md), which adds its own host bridge for overlays and markers. The TUI is a read-only analysis renderer: Overlays and Markers are host-owned, and overlay/marker editing, parameter dialogs, fixed marker detail cards, runtime symbol changes, built-in live feeds, and persisted settings are not included.

```sh
cargo run -p klinegp-cli --release -- --once --stats --cols 110 --rows 34
cargo run -p klinegp-cli --release -- --csv crates/klinegp-cli/examples/sample.csv --once
cargo run -p klinegp-cli --release -- --play --speed 4x --theme light
cargo run -p klinegp-cli --release --
```

See [klinegp-cli/README.md](crates/klinegp-cli/README.md) and [klinegp-tui/README.md](crates/klinegp-tui/README.md). The interactive [browser TUI demo](demo/preview-tui-web/README.md) runs the same application in WebAssembly; the docs homepage TV switches between the GPUI and TUI previews.

## Documentation

- **Docs center:** [English](https://pengwow.github.io/KLineGP/) · [简体中文](https://pengwow.github.io/KLineGP/zh/)
- **Guides:** [Getting Started](https://pengwow.github.io/KLineGP/guide/getting-started.html) · [Embedding](https://pengwow.github.io/KLineGP/guide/embedding.html) · [Capabilities](https://pengwow.github.io/KLineGP/guide/capabilities.html) · [Tick Aggregation](https://pengwow.github.io/KLineGP/guide/aggregation.html) · [Performance](https://pengwow.github.io/KLineGP/guide/performance.html) · [Web Demo](https://pengwow.github.io/KLineGP/guide/web-demo.html)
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
