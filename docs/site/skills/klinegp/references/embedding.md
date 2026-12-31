# Embedding

KLineGP is embedded as a GPUI entity inside an application that owns the window. The host creates the `Entity<KLineChartView>`, keeps it in its own state, and mounts it in its layout from `Render`; KLineGP paints the chart into the bounds it is given.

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

The config also controls the chart style, initial indicators, the optional Overlay toolbar and style panel, display formatting, locale, formatters, theme overrides, and hotkeys. Every field and default is listed in [Configuration & Layout](https://pengwow.github.io/KLineGP/guide/api-config.html); the runtime setters are in [View API Reference](https://pengwow.github.io/KLineGP/guide/api-view.html).

## Data

The host supplies all market data. To start from empty data, construct an empty `Series`, pass it to `KLineChartView::new`, and inject the loaded bars with `set_data` when they are ready.

For incremental history loading, `DataLoader` provides asynchronous loading with request tickets and generations, automatic requests for older pages near the left boundary, and loading/failure/retry states. `push_tick` merges a host-pushed tick into the forming bar or rolls it into a new bar. KLineGP ships no market-data feed or network client. The host integrates its own feed and calls the loader, tick-push and bar-push APIs; it may also implement `DataLoader::subscribe`, after which the view manages the real-time subscription session automatically. The loader, tick, bar-push and paging APIs are covered in [Data Integration](https://pengwow.github.io/KLineGP/guide/data-integration.html).

## Theme and locale

The `Theme` argument chooses the chart palette: `Theme::dark()` or `Theme::light()`. `Locale` chooses the chart's own UI strings: `Locale::ZhCn` for Simplified Chinese or `Locale::EnUs` for English. Both belong to the chart, and the host controls them — for example by calling `set_theme` or `set_locale` at runtime.

`ThemeOverrides`, `DisplayOptions`, `ChartStyle` and the formatters are described in [Theming](https://pengwow.github.io/KLineGP/guide/theming.html) and [Axes & Formatting](https://pengwow.github.io/KLineGP/guide/axes-and-formatting.html).

## Indicators and overlays

Indicators keep their own guides: [Indicators](https://pengwow.github.io/KLineGP/guide/indicators.html) covers the 27 built-ins, legend output toggles, parameter dialogs and Y-axis binding, and [Custom Indicators](https://pengwow.github.io/KLineGP/guide/custom-indicators.html) covers compile-time Rust indicators. Overlays, the drawing toolbar, the style panel and `overlay_store` are covered in [Overlays & Drawing](https://pengwow.github.io/KLineGP/guide/overlays.html).

## Chart events and markers

`ChartEvent` has 16 variants: `ChartEventListener` delivers the ten state-batch events (including `HistoryChanged`) and the gesture/action events, plus the standalone `CustomHotkey` and the two host-modal text-edit events, with synchronous broadcast in registration order, subscription-ID removal and a new listener's baseline set to the current state. The variant list, payloads and dispatch order are in [Events](https://pengwow.github.io/KLineGP/guide/events.html).

Since 0.2.0 the view also accepts a read-only event-marker layer, and since 0.8.0 `ChartMarker.pane` targets any pane in the effective layout (default `PaneId(0)`, the main price pane) with `Bubble`/`Dot`/`Flag` shapes and `OverlayColor` colours. Call `KLineChartView::replace_markers` with a complete list of `ChartMarker` values, clear it with `clear_markers`, and read it back with `markers()`; `marker_layout_stats()` reports per-frame skip counts. Markers are display-only and separate from `Overlay`, the drawing toolbar and `overlay_store`; the data model, layout, `marker_store` persistence and interaction rules are in [Event Markers](https://pengwow.github.io/KLineGP/guide/markers.html).

## Overlay persistence

`klinegp::overlay_store` turns a list of Overlays into versioned JSON. `serialize_overlays` validates and writes the current `OVERLAY_FORMAT_VERSION` (`2`); `deserialize_overlays` accepts versions `1` and `2` (`1..=2`) and rejects other versions, invalid Overlays, and duplicate ids. The JSON format is described in [Overlays & Drawing](https://pengwow.github.io/KLineGP/guide/overlays.html).

## Next steps

- [Capabilities](https://pengwow.github.io/KLineGP/guide/capabilities.html) — the capability map and the global boundaries.
- [Web Demo](https://pengwow.github.io/KLineGP/guide/web-demo.html) — the browser preview and its local build.
- [Web preview guide](https://github.com/pengwow/KLineGP/blob/main/demo/preview-web/README.md) and [Desktop preview guide](https://github.com/pengwow/KLineGP/blob/main/demo/preview-desktop/README.md) — the two in-repository previews and their controls.

---

Source: https://pengwow.github.io/KLineGP/guide/embedding.html
