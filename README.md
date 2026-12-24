# KLineGP

[English](README.md) | [简体中文](README.zh-CN.md)

KLineGP is a desktop financial candlestick charting component written in Rust: `klinegp-core` handles pure computation such as data, coordinates, indicators, drawing tools, and scene construction; `klinegp-gpui` builds on GPUI 0.3 for offscreen preparation, painting, text caching, and input adaptation; and `klinegp` provides the unified facade and versioned Overlay JSON persistence.

It is a Rust library intended for embedding in desktop applications. In-repo demos render the same Rust/GPUI code: `demo/preview-web/` is a static GPUI Web (`wasm32-unknown-unknown`) preview in the browser, and `demo/preview-desktop/` is a native desktop preview whose window shell is built with gpui-kit. Neither fetches market data, connects to trading interfaces, or includes a full trading terminal. The host supplies `Bar`/`Tick`/turnover data and injects it into the chart through `Series`, `DataLoader`, and `Tick`.

The current release is `0.1.0`, licensed under Apache-2.0.

## UI Preview

> Web preview (GPUI Web / WebAssembly, synthetic demo data, desktop browser with WebGPU or WebGL2): [https://pengwow.github.io/KLineGP/](https://pengwow.github.io/KLineGP/) · source and local build: [demo/preview-web/](demo/preview-web/README.md).

The web preview demonstrates offline deterministic tick playback, a dashed last-price line, and a dynamic order book with recent trades. All market data—including bars, order-book levels, and trades—is synthetic; it is not a live market feed, real order book, or matching result.

The **single-chart workbench** in both previews also demonstrates a compile-time Rust custom indicator, `CHANNEL` (High-Low Channel, default window 20): the main-chart legend shows `CHANNEL(20)` with `UPPER` / `LOWER` / `MID` outputs, the main-chart group in the indicator sheet toggles it, and the legend's `Params` control edits `Window`. [custom_indicator.rs](demo/preview-data/src/custom_indicator.rs) provides the definition to both Web and desktop; the two **Performance Matrix** views keep their existing fixed built-in workloads and do not load CHANNEL.

![KLineGP web preview: KLINE-DEMO at 1m during 1× simulated tick playback, showing the dashed blue last-price line at 68.85 beside the dynamic order book and recent trades](demo/preview-web/assets/readme-overview.jpg)

<p align="center"><sub>Web preview: KLINE-DEMO · 1m · 1× simulated tick playback (Ticks 6, Bars 20,001, Last 68.85). The chart, order book, and recent trades all use deterministic synthetic data.</sub></p>

The Web preview also has a separate **Matrix** view for browser-side performance observation: `1×1`–`4×4` independent charts, `2,000`/`20,000`/`100,000` bars per cell within a 400,000-total-bar budget, Light/Standard/Analysis profiles, multi-symbol / multi-period dimensions, Pulse / Auto-pan drives, a 60-frame warm-up plus 600-frame sample, and raw JSON export. Its HUD reports main-thread rAF callback cadence and additive chart CPU work; it is not display FPS or GPU completion time, applies no fixed-60 Hz pass/fail gate, and does not compare with native numbers. Controls, definitions and limits: [demo/preview-web/README.md](demo/preview-web/README.md).

![KLineGP Web performance matrix: 16 independent candlestick charts in a 4×4 grid, each with 20,000 bars, a Light pulse workload and a completion HUD reporting callback cadence and chart CPU work](demo/preview-web/assets/matrix-overview.jpg)

<p align="center"><sub>Web performance matrix (local Chrome on WebGPU, 1280×720 CSS, DPR 2): 4×4 × 20,000 bars per cell, Light profile, synchronous pulse. The HUD is browser-side observation, not a native benchmark or display-FPS claim.</sub></p>

> Desktop preview (native desktop window, gpui-kit 1.0 shell + `KLineChartView`, deterministic synthetic data): run `cargo run --manifest-path demo/preview-desktop/Cargo.toml` · source and notes: [demo/preview-desktop/](demo/preview-desktop/README.md).

![KLineGP desktop preview: dark gpui-kit shell, collapsible watchlist sidebar, four-pane candlestick chart, resizable order book and recent trades, and a status bar](demo/preview-desktop/assets/readme-overview.jpg)

<p align="center"><sub>Desktop preview: KLINE-DEMO · 1m · Chinese UI · dark theme · MA/VOL/MACD/RSI (screenshot from before CHANNEL was added). The window shell, sidebar, resizable order-book panel and status bar come from gpui-kit; the chart is still KLineChartView.</sub></p>

The desktop preview has a second view, **Performance Matrix**: one screen of independent `KLineChartView`s (default 4×4 × 20,000 bars per cell, light profile, synchronous pulse) driven by one shared frame clock, with a real `FrameStats` HUD and JSON export. In this machine's release run (Apple M4, macOS arm64; median of three 600-frame runs of the default 4×4×20k workload): mean 60.00 FPS, frame-interval P95 16.68 ms, 0 long frames, and chart-core work P95 2.35 ms. The work figure is the exclusive scene-build + text-shape + paint stage sum, not the whole frame or GPU time. All eight measured workloads (W0–W5 plus 2×2 and 3×3 linearity points, three release runs each) averaged 60.00 FPS with frame-interval P95 between 16.676 and 16.699 ms; chart-core work P95 ranged from 0.89 ms (1×1) to 3.50 ms (3×3 four-pane analysis), and only 3 of 14,400 sampled frames exceeded 20 ms (21.6–24.1 ms, all in two runs). Other combinations and other machines were not measured. Switch views from the title bar; controls, definitions and limits: [demo/preview-desktop/README.md](demo/preview-desktop/README.md).

![KLineGP performance matrix in the desktop preview: a 4×4 grid of 16 independent candlestick charts under a real-time frame HUD](demo/preview-desktop/assets/matrix-overview.jpg)

The remaining screenshots below come from real GPUI example windows running from this repository (macOS 2x; dark and light themes use the same deterministic synthetic demo data, with no real market data):

![KLineGP four-pane analysis view: dark theme with main candlesticks and moving averages, volume, MACD, RSI, plus a crosshair and OHLC tooltip hovering on the right](docs/images/analysis-dark.webp)

<p align="center"><sub>Four-pane analysis view: main chart + volume + MACD + RSI, with crosshair and OHLC tooltip</sub></p>

| Drawing workbench · Dark | Drawing workbench · Light |
|:---:|:---:|
| ![KLineGP drawing workbench in dark theme: green-filled parallel channel, purple dashed parallel lines, blue trend line, and toolbar](docs/images/overlays-dark.webp) | ![KLineGP drawing workbench in light theme: the same parallel channel, parallel lines, and trend line, showing theme switching and the toolbar](docs/images/overlays-light.webp) |

<p align="center"><sub>Drawing workbench (P33 visual baseline): a parallel channel (3 anchors, optional fill) and parallel lines, plus dark/light theme switching; the brush, annotation, and tag tools added later are already in the toolbar, but this historical screenshot has not been retaken</sub></p>

## Key Capabilities

### Data and Loading

- `Series` supports closed bars, a forming bar, an optional turnover side column, and self-scaling summaries; `Period` provides fixed periods, with all times in UTC milliseconds.
- `DataLoader` provides asynchronous historical data loading, request tickets, and generations to reject stale responses; as the view approaches the left boundary it automatically requests an older page, with loading/failure/retry states and symbol/period switching.
- `push_tick` merges host-pushed ticks into the forming bar or rolls them into a new bar; the upstream feed is responsible for aligning ticks to period buckets.

### Charts, Indicators, and Drawing

- The default layout analyzes four panes (main chart, volume, MACD, RSI), and `ChartConfig::single_pane()` switches to a single pane; it supports dragging pane dividers, toggling indicator outputs from the legend, and indicator parameter dialogs.
- `ChartConfig::show_last_price_line` (off by default) draws a dashed horizontal line at the latest close across the main plot, with a matching price tag on the right axis; it follows `push_tick` / `set_data` updates, hides when the price is outside the visible range, and is a display primitive rather than an editable Overlay. In the native `KLineChartView` the tag is never dropped on a narrow price axis: the bubble keeps its right edge on the axis and extends left over the plot when needed (its width is reserved from the untrimmed text, so it does not jitter between ticks within the same magnitude); axis tick labels that vertically intersect the bubble are not drawn.
- Six main-chart styles: `CandleSolid`, `CandleStroke`, `CandleUpStroke`, `CandleDownStroke`, `Ohlc`, and `Area`; `KLineChartView::set_chart_style` switches them at runtime.
- 27 built-in indicators: `Ma`, `Ema`, `Vol`, `Macd`, `Boll`, `Kdj`, `Rsi`, `Sma`, `Bbi`, `Bias`, `Brar`, `Cci`, `Dmi`, `Cr`, `Psy`, `Dma`, `Trix`, `Obv`, `Vr`, `Wr`, `Mtm`, `Sar`, `Ao`, `Roc`, `Pvt`, `Emv`, `Avp`; output primitives are lines, histograms, and circles.
- Core and the View support compile-time Rust custom indicators: `IndicatorDefinition` / `IndicatorRegistry` register definitions per `KLineChartView`, while `Indicator` / `IndicatorState` provide incremental computation. After `register_indicator`, create instances with `create_registered_indicator` or `create_registered_indicator_on_axis`; they reuse legend output toggles, parameter dialogs, and Y-axis binding. The first version supports numeric parameters, the existing Line/Histogram/Circle outputs, and a single symbol/period only; it has no script/DSL/Python, dynamic library, hot reload, or arbitrary new primitives. Full example: [custom_indicator.rs](crates/klinegp-gpui/examples/custom_indicator.rs).
- 18 built-in Overlays: `TrendLine`, `Ray`, `HorizontalLine`, `VerticalLine`, `Rect`, `Fibonacci`, `FibRetracement`, `HorizontalRay`, `HorizontalSegment`, `VerticalRay`, `VerticalSegment`, `StraightLine`, `PriceLine`, `ParallelChannel`, `ParallelStraightLine`, `Brush`, `SimpleAnnotation`, `SimpleTag`.
- Overlays use data-coordinate anchors and support creation, hit testing, selection, whole-object dragging, anchor editing, snapping, locking, visibility, runtime style changes, and a configurable toolbar. `ParallelChannel`/`ParallelStraightLine` require three anchors placed in order: the first two define the direction and the third defines the other line in the same direction; when `style.fill = true` the channel is filled with a translucent band clipped to the main plot, and when `fill = false` only the two boundary lines are drawn. `Brush` is a freehand stroke sampled by press-and-drag, retaining 1..=1024 continuous-time, raw-price anchors with no OHLC/integer snapping by default; the whole stroke is one object and can be dragged, locked, hidden, or deleted as a unit, has no per-point handles, is drawn as an open polyline when solid, and is drawn segment by segment when dashed, ignoring fill. `SimpleAnnotation`/`SimpleTag` are single-anchor text tools; `text` must be a non-empty single line of at most 160 characters: a click creates the tool with placeholder `"Text"`, and the host can construct via `Overlay::with_text` or atomically replace text with `KLineChartView::set_overlay_text`; annotation uses a palette-colored dot, leader line, and unbacked text, while tag additionally uses a palette-colored rounded background and `theme.bg` text, with layout clamped inside the main plot. `klinegp::overlay_store` provides format-versioned JSON serialization/deserialization, rejection of unknown versions, and duplicate-id validation; legacy fixed-tool JSON omits `text`, while text tool content is stored in the same v1 envelope.

### Event Markers

- An optional read-only event-marker layer draws host-owned `ChartMarker` data on the main price pane: text bubbles anchored to a bar's high/low (`MarkerAnchor::Bar`) or to an exact time/price point (`MarkerAnchor::Point`), on the `Above` or `Below` side. Markers with the same side are laid out deterministically in host order: later bubbles move further away and are skipped for the frame when no space remains; anchors without an exact bar, outside the plot, or wider than the plot are also skipped for that frame only.
- The host supplies the complete list with `KLineChartView::replace_markers` (transactional validation via `ChartMarker::validate` / `validate_markers`; an identical list is a no-op) and withdraws it with `clear_markers`; `markers()` returns host order. Markers are pure display data, completely separate from `Overlay`, the drawing toolbar and `overlay_store`, with no built-in buy/sell, order or strategy semantics.
- Hovering a marker with `MarkerDetail` shows a summary card; left-click pins it and expands the full title/summary/lines card. Clicking another bubble switches the pinned marker, clicking the active bubble unpins back to hover, clicking the card consumes the click, and clicking outside or pressing Escape dismisses the detail. While a marker card is visible the OHLC tooltip is suppressed (crosshair lines, labels and axis bubbles remain), and the original `TooltipFormatter` behavior returns when the card closes.
- Marker interaction yields to an active drawing tool, Overlay objects/handles, drawing/dragging sessions, divider drags, parameter dialogs, the Overlay style panel and open grouped menus. Hovering clears on pointer leave or focus loss while the pinned detail stays; stale hover/active states are pruned when a marker is removed, loses its detail or becomes unrenderable, without changing the host list. Markers without `MarkerDetail` are non-interactive.
- The new types, constants and layout/hit helpers are exported through `klinegp::core` and re-exported at the `klinegp` facade root. See the preview-web single-chart workbench for synthetic example markers ("Example markers · not strategy signals").

### Axes, Display, and Host Integration

- A single pane can define multiple independent Y axes, with left/right placement, inversion, fixed ranges, per-axis indicator binding, independent autoscaling, and per-axis coordinate conversion.
- Localized Chinese/English UI text (`Locale`), dark/light themes, partial token overrides and reset via `ThemeOverrides`, and display precision/thousands grouping/timezone-offset options are available.
- Injectable `AxisTickFormatters` (price-axis and time-axis ticks) and `TooltipFormatter` (OHLC tooltip content callback) are supported, along with runtime axis-size/pane-spacing options in `AxisLayoutOptions`.
- `ChartEvent` and `ChartEventListener` subscribe to seven kinds of state changes: visible range, crosshair, Overlay list, current selection, active drawing tool, marker list (`MarkersChanged`) and marker interaction (`MarkerInteractionChanged`). The original five keep their relative order; the two marker events are appended in that order after `OverlayToolChanged`, and a new listener's baseline is the current state (history is not replayed).
- `HotkeyKey`, `HotkeyAction`, `HotkeyBinding`, and `HotkeyBindings` support overriding keys within a focused chart, disabling built-in keys, and executing predefined chart actions; `ChartConfig.hotkeys` supplies defaults, and `hotkeys()`/`set_hotkeys()` replace bindings at runtime.
- `KLineChartView::export_svg` currently exports a solved scene as an SVG string without relying on a window screenshot.
- Basic accessibility support: Tab focus traversal, keyboard operation, and `accessibility_summary()` summary text.

### Large Data and Performance Engineering

- Four LOD levels, Series 64-bar block summaries, incremental indicator synchronization, and exact column aggregation support interaction and full-view rendering from 100k to 1M bars.
- The repository includes fixed-workload offline scene-build benchmarks, real-window frame work benchmarks, and a 1M full-view benchmark; these are KLineGP regression gates, not cross-library comparisons.

## Repository Layout

```text
crates/
  klinegp-core/   Pure computation kernel; no GPUI dependency
  klinegp-gpui/   GPUI 0.3 adapter layer, KLineChartView/Element, painter, text cache, and input events
  klinegp/        Unified facade: re-exports core/gpui and provides overlay_store persistence
docs/
  benchmark.md    Performance methodology, historical baselines, and gates
  releasing.md    Manual Release workflow, SemVer bumps, and Trusted Publishing setup
  images/         Screenshots referenced by README.md
scripts/          Performance gates, release helpers, and supplemental workload scripts
demo/
  preview-web/    Static GPUI Web preview (independent Cargo workspace; Trunk + wasm32-unknown-unknown)
  preview-desktop/ Native desktop preview (independent Cargo workspace; gpui-kit 1.0 + KLineChartView)
  preview-data/   Shared deterministic synthetic market-data crate for both previews
```

Internal design records, ADRs, research notes, and machine-specific baseline JSON files are kept locally and are not part of the published Git history.

`klinegp-core` must remain decoupled from GPUI; CI checks that the core dependency tree contains no GPUI and that there is exactly one `gpui 0.3.0` version. Both `klinegp-gpui` features are optional:

- `gpui-test-support`: for tests only, enabling GPUI `TestAppContext`; it does not enter the production dependency tree.
- `p17-present-probe`: optional present/vsync/frame-interval diagnostic probe, disabled by default and not used by performance gates.

## Quick Start

Install from [crates.io](https://crates.io/crates/klinegp) (`0.1.0`):

```toml
[dependencies]
klinegp = "0.1.0"
gpui = "=0.3.0"
```

For data, indicators and scene construction without GPUI, depend on `klinegp-core = "0.1.0"` alone. See the API documentation at [docs.rs/klinegp](https://docs.rs/klinegp) / [docs.rs/klinegp-core](https://docs.rs/klinegp-core), and [CHANGELOG.md](CHANGELOG.md) for version history.

[rust-toolchain.toml](rust-toolchain.toml) pins the toolchain to Rust `1.100.0` (edition 2024, including rustfmt/clippy). A host that directly depends on the chart library must use the same `gpui 0.3.0` as `klinegp-gpui`. Real-window examples require an available desktop session; performance baselines use a fixed macOS arm64 machine.

```sh
# Compile checks and full tests
cargo check --workspace
cargo test --workspace --all-targets

# Full test suite with GPUI test support
cargo test -p klinegp-gpui --features gpui-test-support --tests

# Run a real-window example
cargo run --release -p klinegp-gpui --example basic_candles
```

More runnable entry points live under `crates/klinegp-gpui/examples/`: `loader_demo` (history loading and automatic pagination), `realtime_feed` (real-time ticks), `p6_overlay_demo` (Overlay drawing and editing), and benchmark examples such as `p7_bench`/`p8_scale_bench`/`p10_fullview_bench`. `basic_candles` provides CLI entry points such as `--crosshair-demo`, `--p6-demo --showcase` (the README drawing showcase combination), `--zoom-check`, and `--frame-bench`; refer to the example sources and stage reports for details.
`custom_indicator` is the smallest runnable compile-time Rust custom-indicator example.

### Embedding in a GPUI Host

The host creates the window and `Entity`, then mounts the chart entity in its layout inside `Render`. A minimal mounting example:

```rust
use gpui::{Context, Entity, Render, Window, div, prelude::*};
use klinegp::{ChartConfig, KLineChartView, Series, Theme};

struct ChartHost {
    chart: Entity<KLineChartView>,
}

impl ChartHost {
    fn new(series: Series, cx: &mut Context<Self>) -> Self {
        let chart = cx.new(|cx| {
            KLineChartView::new(series, ChartConfig::single_pane(), Theme::dark(), cx)
        });
        Self { chart }
    }
}

impl Render for ChartHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.chart.clone())
    }
}
```

`ChartConfig::default()` uses the four-pane analysis layout; to start from empty data, construct an empty `Series` and inject data with `set_data`. The example `ChartHost` only mounts the entity; a real application still needs to create a window and register the entity inside `gpui_platform::application()`.

### Compile-time Rust Custom Indicators

Implement and compile a custom indicator in the host's own Rust crate. `IndicatorDefinition` supplies a stable id, display name, parameter metadata, and the parameterized `build` factory; `Indicator` / `IndicatorState` supply output metadata, warmup length, incremental `step`, and constant-size `snapshot`. `Indicator::recompute_all` now has a default that replays the same state machine from an empty state; override it only when an independent mathematical reference is needed.

```rust
let id = chart.update(cx, |view, cx| {
    view.register_indicator(Arc::new(HighLowChannelDef))
        .expect("valid custom definition");
    view.create_registered_indicator(
        PaneId(0),
        CustomIndicatorKey::new("example.high-low-channel", [20.0]),
        cx,
    )
    .expect("registered key")
});
```

`IndicatorParamSpec::integer` / `decimal` describe numeric parameters: a compile-time `&'static str` label, default, inclusive range, and integer constraint. Registration first builds with defaults and validates output metadata; creation/update then validates actual parameters. `set_registered_indicator_params` is the non-dialog update entry: success preserves the pane, axis binding, and existing output visibility; failure leaves the old instance untouched. The custom dialog shares the built-in input/focus/error state machine and accepts a leading minus sign in an empty field.

Registration affects only the current `KLineChartView`; it is not automatically shared with other Views or existing instances. `IndicatorSpec` unifies built-in and custom runtime identity. The former `IndicatorRuntime::key` / `IndicatorEntry::key` / `IndicatorSet::key` getters migrate to `spec()`, `builtin_key()`, and `display_name()`. See [examples/custom_indicator.rs](crates/klinegp-gpui/examples/custom_indicator.rs) for the complete implementation (window-length parameter, three high/low/mid outputs, and window setup).

Preview integration: `demo/preview-data/src/custom_indicator.rs` provides the shared `HighLowChannelDef`. The Web `preview.rs` and desktop `app.rs` both call `register_indicator` and `create_registered_indicator` after creating the workbench `KLineChartView`, creating only the default `CHANNEL(20)` instance. The main-chart group of the indicator sheet defaults to `High-Low Channel · Rust custom (20)` (Chinese: `最高最低通道 · Rust 自定义 (20)`) checked; unchecking rebuilds without registering it, and rechecking registers and creates it again. The `Window` dialog field accepts only integers 2–240; confirming rebuilds the channel with the new window and updates the legend to `CHANNEL(…)`. The matrix views do not call this integration path.

First-version limits: numeric parameters only, the existing `OutputSpec` Line/Histogram/Circle drawing and color semantics, and the current chart series only (no cross-symbol/period). Arbitrary new primitives, script/DSL/Python, dynamic libraries, hot reload, and persistence/third-party serialization protocols are not supported.

## Tests and Quality Gates

CI static checks and test commands:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p klinegp-gpui --features gpui-test-support --all-targets -- -D warnings
cargo test --workspace --all-targets
cargo test -p klinegp-gpui --features gpui-test-support --tests
```

Performance gate scripts are local-only because the machine-specific baseline JSON files are not versioned. Generate baselines on the target machine first; the scripts write them to the gitignored `docs/benchmarks/` directory:

```sh
# Regenerate on the fixed baseline machine after an OS or hardware change
bash scripts/bench_gate.sh --update
bash scripts/frame_gate.sh --update
bash scripts/fullview_gate.sh --update

# Run the 15% P95 regression gates
bash scripts/bench_gate.sh
bash scripts/frame_gate.sh
bash scripts/fullview_gate.sh
```

P7 is the offline P95 for pure core scene construction, P8 is the real-window frame work P95 for 100k data, and P10 is the real-window frame work P95 for a 1M full view; the latter two require a fixed machine and a logged-in, unlocked GUI session, and hosted-runner numbers cannot be compared directly with local baselines. The regression threshold is 15% above the corresponding P95 baseline, and gates never relax thresholds automatically.

**Latest local verification record (0.1.0 release preparation, 2026-12-22)**: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo clippy -p klinegp-gpui --features gpui-test-support --all-targets -- -D warnings`, and the CI dependency guards passed; `cargo test --workspace --all-targets` passed 561 tests and the CI-equivalent `gpui-test-support` test selection passed 70 tests; `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps -p klinegp` passed. `cargo package --workspace --no-verify --allow-dirty` produced all three packages and `cargo publish --dry-run --allow-dirty -p klinegp-core` passed; the `klinegp-gpui` publish dry-run cannot resolve the not-yet-published `klinegp-core` dependency, as expected. All three crates (`klinegp-core`, `klinegp-gpui`, `klinegp`) were published to crates.io as 0.1.0 on 2026-12-22, and release tag `v0.1.0` and the GitHub Release were created. P7/P8/P10 performance gates were not rerun.

**Previous local verification record (preview custom-indicator integration, 2026-12-22)**: `cargo test --manifest-path demo/preview-data/Cargo.toml` passed 13 tests, and `cargo test --manifest-path demo/preview-desktop/Cargo.toml` passed 10 tests; `cargo check` passed for the desktop preview and for `demo/preview-web` on `wasm32-unknown-unknown`; `cargo fmt --all -- --check` passed for all three preview workspaces, and `git diff --check` passed. The desktop driver verified the default `CHANNEL(20) UPPER LOWER MID` legend, toggling CHANNEL off and back on in the indicator sheet, and a window edit from 20 to 30 that changed the legend to `CHANNEL(30)`. The Web preview was not clicked in a browser (no Trunk / wasm-bindgen CLI on this machine). Clippy still reports pre-existing warnings in the three preview crates (unchanged unrelated code); the root workspace tests and P7/P8/P10 performance gates were not rerun in this round.

**Earlier local verification record (custom indicators, 2026-12-21)**: `cargo test --workspace --all-targets` passed 561 tests (84 test result entries, including doc-tests) and `cargo test -p klinegp-gpui --features gpui-test-support --tests` passed 143 tests (31 test result entries); fmt, both strict clippy runs, and `git diff --check` passed; the `custom_indicator` example passed `cargo check`. P7/P8/P10 performance gates were not rerun in this round, so there is no new performance conclusion.

**P41 local verification record (2026-12-20)**: the workspace suite passed 552 tests (81 test binaries) and the GPUI feature suite passed 140 tests (30 binaries); fmt, both strict clippy runs, and `git diff --check` passed. Local gates were not all green: P7 first run/rerun FAILed at 54.709/58.375 µs (+96.56%/+109.73%); P8/P10 require an unlocked desktop and were not launched while the desktop session was locked in that round, so they have no result. Baselines, thresholds, and fixed workloads were unchanged; no claim of maintained performance or passing gates is made.

## Known Boundaries and Follow-up

- Performance: the latest two P7 runs failed, and P8/P10 were not executed because the desktop was locked, so there is no result. They must be rerun on an idle, unlocked fixed machine/runner to isolate resource noise and possible real regressions; manual pixel-by-pixel screenshot acceptance is also not replaced by the existing automated tests.
- Overlay: there are currently 18 built-in types, and every built-in type listed in the roadmap has a corresponding implementation. An optional selected-overlay style panel is available and disabled by default (`ChartConfig::overlay_style_editor`: 8 theme colors, solid/dashed, 1.5/3/6 px, fill, percentage labels, reset; 316×132 overlay, hidden when the chart area is smaller than 332×148 or a parameter dialog is open). A separate optional grouped toolbar is also disabled by default (`ChartConfig::overlay_toolbar_groups`: top-level Select/Lines/Levels/Shapes/Text/Delete/Lock/optional Theme, 7/8 buttons total, four dropdown groups covering all 18 drawing tools; at 600px including Theme it is one 30px row, and at 300px two 60px rows; clicking the same group again/Escape/clicking outside closes it; while the menu is open, hovering another group button switches menus (hovering does not open it when closed; after a hover switch, the first click pins it as normally open and a second click closes it); while the menu is open and the chart has focus, unmodified arrow keys/Home/End or Tab/Shift+Tab cycle the pending highlight within the menu (focus remains on the chart wrapper), Enter/Space commits the highlighted tool, Escape closes the menu, Enter/Space does not commit when there is no highlight, and mouse clicks on a group or menu item return focus to the chart). The default flat fixed toolbar still has 21/22 buttons and wraps to 3 rows at 600px. There is still no custom Overlay registration, custom grouping/reordering/search, hover auto-open while the menu is closed, submenus, scrolling, or a general focus trap for all child controls/programmatic focus; the style panel has no arbitrary RGB/opacity, arbitrary line-width input, multi-select, style copying, or undo stack. Text tools still lack an in-canvas input/dialog editor, IME composition, font/font-size/multiline/rich-text controls, and rotation; they support only single-line plain text at a fixed 12px size with theme colors, up to 160 characters, with content supplied by the host through creation or runtime APIs. The freehand brush is capped at 1024 points and has no distance throttling, smoothing, pressure sensitivity, eraser, or undo stack yet. New tools, the style panel, and the grouped toolbar are not part of performance gate workloads.
- Extension surface: View-level Rust custom-indicator definition registration and creation/parameter APIs are available (see Compile-time Rust Custom Indicators). Custom indicators remain compile-time only: no script/DSL/Python, dynamic libraries, hot reload, custom graphics, cross-symbol/period support, or third-party serialization protocol. Custom Overlay/graphic registration is still unavailable; hotkeys currently map predefined actions and do not provide arbitrary callback registration or global hotkeys.
- Export (library API): only scene-level SVG string export is available; the library provides no PNG/JPEG/BMP bitmap export, clipboard copy, or device scale-factor control. The Web preview's PNG button snapshots the current host canvas and is not a library API.
- Event markers: the first version is read-only and draws only on the main price pane. It does not support marker creation/editing/dragging/deletion, icons or images, custom shapes, arbitrary RGB, rich text, markers on indicator panes, per-marker keyboard navigation/Tab focus/accessibility semantics, animations, programmatic open/selection, or `overlay_store` persistence. Bubbles avoid only other bubbles (they may overlap candles, indicator lines, axes or the legend); dense markers may be skipped at the plot edge. Card text uses estimated widths with wrapping/truncation and no scrolling. After `Series` changes, hosts must re-supply markers by time semantics; stale anchors are skipped for the frame and stale hover/active states are cleared without altering the host list.
- Integration: `ChartEventListener` supports shared multi-callback synchronous broadcast in registration order, subscription-ID removal, and clearing; View provides dynamic subscription APIs with baseline semantics. It covers seven kinds of state events (the original five plus `MarkersChanged` and `MarkerInteractionChanged`) and does not yet provide finer interaction/theme/indicator event domains or priority/condition-filtered/asynchronous queues; time zones support only fixed UTC offsets, not IANA zones or daylight saving time.
- Data: the project includes no real market-data source or real-time subscription lifecycle; hosts must integrate those and call the loader/tick push APIs themselves.

## Documentation Index

- [Changelog](CHANGELOG.md): notable changes and compatibility for each release.
- [Performance benchmark notes](docs/benchmark.md): P7–P17 methodology, environment, historical baselines, and local rerun commands.
- [Release guide](docs/releasing.md): manual Release workflow, SemVer bump inputs, crates.io Trusted Publishing setup, and resuming a failed release.
- [Web preview guide](demo/preview-web/README.md): run, build, and deploy the static GPUI Web preview.
- [Desktop preview guide](demo/preview-desktop/README.md): run and explore the native gpui-kit desktop preview.

## License

Apache License 2.0; see [LICENSE](LICENSE).
