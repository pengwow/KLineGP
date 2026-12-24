---
title: Capabilities
description: Data loading, chart styles, indicators, overlays, axes, events, persistence, and the known boundaries of KLineGP 0.1.0.
---

# Capabilities

This page describes the public surface of KLineGP `0.1.0`, plus the read-only event-marker layer that is on `main` for the next 0.2.0 release (not yet published to crates.io). For installation and a first window, start with [Getting Started](getting-started.md); for wiring details, see [Embedding](embedding.md).

## Data and loading

- **`Series`** holds closed bars, a forming bar, an optional turnover side column, and self-scaling summaries.
- **`Period`** provides nine fixed periods — `1m`, `5m`, `15m`, `30m`, `1h`, `4h`, `1d`, `1w`, and `1M` — with all times in UTC milliseconds.
- **`DataLoader`** performs asynchronous historical loading with request tickets and generations to reject stale responses. As the view approaches the left boundary it requests an older page automatically, exposes loading, failure, and retry states, and supports switching symbol and period.
- **`push_tick`** merges host-pushed ticks into the forming bar or rolls them into a new bar. The upstream feed is responsible for aligning ticks to period buckets.
- The host supplies all market data; the library includes no market-data feed. See Known boundaries below.

## Charts, indicators, and drawing

- Six main-chart styles: `CandleSolid`, `CandleStroke`, `CandleUpStroke`, `CandleDownStroke`, `Ohlc`, and `Area`; `KLineChartView::set_chart_style` switches them at runtime.
- `ChartConfig::default()` uses the four-pane analysis layout (main chart, volume, MACD, RSI); `ChartConfig::single_pane()` switches to one pane. Panes support dragging dividers, toggling indicator outputs from the legend, and indicator parameter dialogs.
- `ChartConfig::show_last_price_line` (off by default) draws a dashed horizontal line at the latest close with a matching price tag on the right axis. It follows `push_tick` and `set_data` updates, hides when the price leaves the visible range, and is a display primitive rather than an editable Overlay.
- 27 built-in indicators: `Ma`, `Ema`, `Vol`, `Macd`, `Boll`, `Kdj`, `Rsi`, `Sma`, `Bbi`, `Bias`, `Brar`, `Cci`, `Dmi`, `Cr`, `Psy`, `Dma`, `Trix`, `Obv`, `Vr`, `Wr`, `Mtm`, `Sar`, `Ao`, `Roc`, `Pvt`, `Emv`, and `Avp`. Output primitives are lines, histograms, and circles.
- 18 built-in Overlays: `TrendLine`, `Ray`, `HorizontalLine`, `VerticalLine`, `Rect`, `Fibonacci`, `FibRetracement`, `HorizontalRay`, `HorizontalSegment`, `VerticalRay`, `VerticalSegment`, `StraightLine`, `PriceLine`, `ParallelChannel`, `ParallelStraightLine`, `Brush`, `SimpleAnnotation`, and `SimpleTag`.
- Overlays use data-coordinate anchors and support creation, hit testing, selection, whole-object dragging, anchor editing, snapping, locking, visibility, runtime style changes, and a configurable toolbar. `ParallelChannel` and `ParallelStraightLine` take three anchors in order; the first two set the direction and the third places the parallel line. With `style.fill = true` the channel is filled with a translucent band clipped to the main plot. `Brush` keeps 1 to 1024 freehand anchors as one object; `SimpleAnnotation` and `SimpleTag` are single-anchor text tools with single-line text of up to 160 characters.
- Optional, off by default: the selected-overlay style panel (`ChartConfig::overlay_style_editor`) and the grouped toolbar (`ChartConfig::overlay_toolbar_groups`), which folds the 18 drawing tools into four dropdown groups. The flat fixed toolbar remains the default.
- `klinegp::overlay_store` saves and restores Overlays as versioned JSON: `serialize_overlays` / `deserialize_overlays` enforce `OVERLAY_FORMAT_VERSION` (1), validate each Overlay, and reject unknown versions and duplicate ids.

## Axes, display, and host integration

- A single pane can define multiple independent Y axes: left/right placement, inversion, fixed ranges, per-axis indicator binding, independent autoscaling, and per-axis coordinate conversion.
- Localized Chinese/English UI text (`Locale`), dark and light themes, partial token overrides and reset via `ThemeOverrides`, and display precision, thousands grouping, and timezone-offset options.
- Injectable `AxisTickFormatters` for price- and time-axis ticks and a `TooltipFormatter` for OHLC tooltip content, plus runtime axis-size and pane-spacing options in `AxisLayoutOptions`.
- **Event markers (unreleased, 0.2.0 target):** an optional read-only marker layer draws host-owned `ChartMarker` data on the main price pane. `MarkerAnchor::Bar` anchors a text bubble to a bar's high/low on the `MarkerSide::Above` or `MarkerSide::Below` side; `MarkerAnchor::Point` anchors it to an exact time/price point. Same-side bubbles are laid out deterministically in host order and skipped for the frame when no space remains.
- The host submits the complete list with `KLineChartView::replace_markers` (transactional validation via `ChartMarker::validate` / `validate_markers`; an identical list is a no-op), withdraws it with `clear_markers`, and reads it back in host order with `markers()`. Hovering a marker with `MarkerDetail` shows a summary card; left-click pins the full detail card, and an outside click or Escape dismisses it. While a marker card is visible, the OHLC tooltip is suppressed and the original `TooltipFormatter` returns when the card closes. Markers are pure display data, separate from `Overlay`, the drawing toolbar, and `overlay_store`, with no buy/sell, order, or strategy semantics. The new types and helpers are exported from `klinegp::core` and re-exported at the `klinegp` facade root.
- `ChartEvent` and `ChartEventListener` cover seven kinds of state changes: visible range (`VisibleRangeChanged`), crosshair (`CrosshairChanged`), Overlay list (`OverlaysChanged`), current selection (`SelectionChanged`), active drawing tool (`OverlayToolChanged`), marker list (`MarkersChanged`), and marker interaction (`MarkerInteractionChanged`). The original five keep their relative order; the two marker events are appended in that order after `OverlayToolChanged`, and a new listener's baseline is the current state (history is not replayed).
- `HotkeyKey`, `HotkeyAction`, `HotkeyBinding`, and `HotkeyBindings` support overriding keys within a focused chart, disabling built-in keys, and executing predefined chart actions. `ChartConfig.hotkeys` supplies defaults; `hotkeys()` and `set_hotkeys()` replace bindings at runtime.
- `KLineChartView::export_svg` exports a solved scene as an SVG string without relying on a window screenshot.
- Basic accessibility: Tab focus traversal, keyboard operation, and the `accessibility_summary()` text.

## Large data and performance

- Four LOD levels, Series 64-bar block summaries, incremental indicator synchronization, and exact column aggregation support interaction and full-view rendering from 100k to 1M bars.
- Measurement methodology, workloads, and limits are in [Performance](performance.md); this page does not repeat benchmark tables.

## Compile-time Rust custom indicators

Implement and compile a custom indicator in the host's own Rust crate. `IndicatorDefinition` supplies a stable id, display name, parameter metadata, and the parameterized `build` factory; `Indicator` / `IndicatorState` supply output metadata, warmup length, incremental `step`, and a constant-size `snapshot`. `Indicator::recompute_all` has a default that replays the same state machine from an empty state; override it only when an independent mathematical reference is needed.

`IndicatorDefinition` / `IndicatorRegistry` register definitions per `KLineChartView`. After `register_indicator`, create instances with `create_registered_indicator` or `create_registered_indicator_on_axis`; they reuse legend output toggles, parameter dialogs, and Y-axis binding.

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

`IndicatorParamSpec::integer` / `decimal` describe numeric parameters: a compile-time `&'static str` label, default, inclusive range, and integer constraint. Registration first builds with defaults and validates output metadata; creation or update then validates the actual parameters. `set_registered_indicator_params` is the non-dialog update entry: success preserves the pane, axis binding, and existing output visibility, and failure leaves the old instance untouched. Registration affects only the current `KLineChartView`. The complete example is [`crates/klinegp-gpui/examples/custom_indicator.rs`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs).

First-version limits: numeric parameters only, the existing `OutputSpec` Line/Histogram/Circle drawing and color semantics, and the current chart series only (no cross-symbol or cross-period). Scripts/DSL/Python, dynamic libraries, hot reload, arbitrary new primitives, and persistence or third-party serialization protocols are not supported.

## Known boundaries

- **Time zones:** only fixed UTC offsets are supported — not IANA zones or daylight saving time.
- **Data:** there is no real market-data source and no real-time subscription lifecycle; hosts must integrate those and call the loader and tick-push APIs themselves.
- **Extensibility:** custom indicators are compile-time only. There is no script/DSL/Python, dynamic library, hot reload, custom graphics, cross-symbol or cross-period support, or third-party serialization protocol. Custom Overlay/graphic registration is unavailable. Hotkeys map predefined actions only — no arbitrary callback registration or global hotkeys. The optional grouped toolbar does not add custom grouping, reordering, or search.
- **Export:** the library exports only a scene-level SVG string via `export_svg`. It has no PNG/JPEG/BMP bitmap export, clipboard copy, or device scale-factor control. The Web preview's PNG button snapshots the host canvas; that is preview-host behavior, not a library API.
- **Events:** `ChartEventListener` covers seven kinds of state events (the original five plus `MarkersChanged` and `MarkerInteractionChanged`). It has no finer interaction, theme, or indicator event domains, and no priority, condition-filtered, or asynchronous queues. Listeners broadcast synchronously in registration order.
- **Event markers (unreleased, 0.2.0 target):** the first version is read-only and draws only on the main price pane. It does not support marker creation, editing, dragging, or deletion; icons or images; custom shapes; arbitrary RGB; rich text; markers on indicator panes; per-marker keyboard navigation, Tab focus, or accessibility semantics; animations; programmatic open or selection; or `overlay_store` persistence. Bubbles avoid only other bubbles (they may overlap candles, indicator lines, axes, or the legend); dense markers may be skipped at the plot edge. Card text uses estimated widths with wrapping/truncation and no scrolling. After `Series` changes, hosts must re-supply markers by time semantics; stale anchors are skipped for the frame and stale hover/active states are cleared without altering the host list.
- **Overlay editing limits:** the style panel offers theme colors, solid/dashed lines, preset widths, fill, percentage labels, and reset; it has no arbitrary RGB/opacity or arbitrary line width, multi-select, style copy, or undo stack. Text tools use single-line plain text at a fixed 12px size (up to 160 characters) with no in-canvas editor, IME composition, font or size controls, rich text, or rotation. `Brush` keeps at most 1024 anchors and has no per-point handles, pressure, eraser, or undo stack.
