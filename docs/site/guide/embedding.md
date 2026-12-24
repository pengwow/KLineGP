---
title: Embedding
description: Mount KLineChartView in a GPUI host, configure panes and themes, inject data, listen to chart events, and persist overlays.
---

# Embedding

KLineGP is embedded as a GPUI entity inside an application that owns the window. The host creates the `Entity<KLineChartView>`, keeps it in its own state, and mounts it in its layout from `Render`. KLineGP paints the chart into the bounds it is given.

## Minimal host

The host creates the window and the `Entity`, then mounts the chart entity in its layout inside `Render`. A minimal mounting example:

```rust
use gpui::{Context, Entity, Render, Window, div, prelude::*};
use klinegp::{ChartConfig, KLineChartView, Series, Theme};

struct ChartHost {
    chart: Entity<KLineChartView>,
}

impl ChartHost {
    fn new(series: Series, cx: &mut Context<Self>) -> Self {
        let chart = cx.new(|cx| {
            KLineChartView::new(
                series,
                ChartConfig::single_pane(),
                Theme::dark(),
                cx,
            )
        });
        Self { chart }
    }
}

impl Render for ChartHost {
    fn render(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div().size_full().child(self.chart.clone())
    }
}
```

This example only mounts the entity. A real application still creates its platform window and application inside `gpui_platform::application()` and arranges the host in its layout. For a runnable window that does this, see the [`basic_candles` example](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs).

## Configuration

`ChartConfig::default()` builds the four-pane analysis layout: main chart, volume, MACD, and RSI. `ChartConfig::single_pane()` keeps the other defaults but uses a single main pane with no indicators bound.

The same config controls the chart style, initial indicators, the optional Overlay toolbar and selected-overlay style panel, display formatting, locale, tick and tooltip formatters, theme overrides, and hotkeys. Many fields can also be changed through runtime methods on the view.

## Data

The host supplies all market data. To start from empty data, construct an empty `Series`, pass it to `KLineChartView::new`, and inject the loaded bars with `set_data` when they are ready.

`Series` supports closed bars, a forming bar, an optional turnover column, and self-scaling summaries. `Period` provides the fixed periods, with all times in UTC milliseconds.

For incremental history loading, `DataLoader` provides asynchronous loading with request tickets and generations to reject stale responses, automatic requests for older pages near the left boundary, loading/failure/retry states, and symbol and period switching. `push_tick` merges a host-pushed tick into the forming bar or rolls it into a new bar; the upstream feed is responsible for aligning ticks to period buckets. KLineGP ships no market-data feed or subscription lifecycle — the host integrates its own and calls the loader and tick-push APIs.

## Theme and locale

The `Theme` argument chooses the chart palette: `Theme::dark()` or `Theme::light()`. `Locale` chooses the chart's own UI strings: `Locale::ZhCn` for Simplified Chinese or `Locale::EnUs` for English. Both belong to the chart, and the host controls them — for example by calling `set_theme` or `set_locale` at runtime. `ThemeOverrides` applies partial token overrides and can reset them; `DisplayOptions` covers display precision, thousands grouping, and timezone offsets.

## Chart events

`ChartEvent` and `ChartEventListener` cover seven kinds of state changes: visible range (`VisibleRangeChanged`), crosshair (`CrosshairChanged`), the Overlay list (`OverlaysChanged`), the current selection (`SelectionChanged`), the active drawing tool (`OverlayToolChanged`), the marker list (`MarkersChanged`), and marker interaction (`MarkerInteractionChanged`). The original five keep their relative order; the two marker events are appended after `OverlayToolChanged`, and a new listener's baseline is the current state (history is not replayed). A listener supports shared multi-callback synchronous broadcast in registration order, subscription-ID removal, and clearing; the view exposes dynamic subscription APIs with baseline semantics.

On `main` for the next 0.2.0 release (unreleased), the view also accepts a read-only event-marker layer on the main price pane. Call `KLineChartView::replace_markers` with a complete list of `ChartMarker` values (transactional validation via `ChartMarker::validate` / `validate_markers`; an identical list is a no-op), `clear_markers` to withdraw it, and `markers()` to read it back in host order. Markers use `MarkerAnchor::Bar` or `MarkerAnchor::Point` with `MarkerSide::Above` / `MarkerSide::Below`; an optional `MarkerDetail` adds a hover summary and a click-pinned detail card, and an open marker card suppresses the OHLC tooltip until it closes. Markers are display-only and separate from `Overlay`, the drawing toolbar, and `overlay_store`; see [Capabilities](capabilities.md) for the full behavior and limits.

## Overlay persistence

`klinegp::overlay_store` turns a list of Overlays into versioned JSON. `serialize_overlays` validates and writes the current `OVERLAY_FORMAT_VERSION` (1); `deserialize_overlays` rejects unknown versions, invalid Overlays, and duplicate ids. Overlays keep their data-coordinate anchors and styles in the document.

## Next steps

- [Capabilities](capabilities.md) — the complete feature list and the known boundaries.
- [Web Demo](web-demo.md) — the browser preview and its local build.
- [Web preview guide](https://github.com/pengwow/KLineGP/blob/main/demo/preview-web/README.md) and [Desktop preview guide](https://github.com/pengwow/KLineGP/blob/main/demo/preview-desktop/README.md) — the two in-repository previews and their controls.
