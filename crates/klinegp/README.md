# klinegp

`klinegp` is the facade for **KLineGP**, an embeddable desktop candlestick chart component for Rust applications built on [GPUI 0.3](https://crates.io/crates/gpui). It re-exports the pure-computation `klinegp-core` API and the `klinegp-gpui` rendering adapter, and adds versioned JSON persistence through `overlay_store` (Overlays) and `marker_store` (event markers).

> Pre-1.0: the API may change in minor releases. This release is tested with Rust 1.101.0 and GPUI 0.3.0 on macOS arm64.

## Installation

```toml
[dependencies]
klinegp = "0.10.0"
gpui = "=0.3.0"
```

The host must use the same `gpui` version as `klinegp-gpui`. For data, indicators, overlays and scene construction without GPUI, depend on `klinegp-core = "0.10.0"` instead.

- API documentation: <https://docs.rs/klinegp>
- Guide, previews and examples: <https://github.com/pengwow/KLineGP>
- Changelog: <https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md>

## Features

- 27 built-in indicators plus compile-time Rust custom indicators (`IndicatorDefinition` / `IndicatorState`)
- 18 built-in overlays with editing, snapping, styles, persistent JSON storage and optional grouped toolbars
- Read-only event markers on the main pane or any pane in the effective layout: `ChartMarker.pane`, `MarkerShape::{Bubble, Dot, Flag}`, palette or custom RGBA `OverlayColor`, hover summaries and pinned detail cards (GPUI), `[`/`]` `PreviousMarker`/`NextMarker` navigation (GPUI), `MarkerLayoutStats` and strict `marker_store` v1 JSON
- GPUI view linking through `ChartLinkGroup`: mirrors the main-pane visible time window and crosshair across views and periods by time, with weak members and silent peer application
- Creative workspace: multi-selection, marquee, grouped dragging, bulk edits, undo/redo transactions, versioned clipboard with paste offsets and duplication, and host-modal text editing with request/writeback events (IME gate has not passed; no inline editor)
- Versioned `workspace_store` v2 snapshots for Overlays, indicators, panes, chart style, display options, the chart time zone and theme overrides with atomic `Strict`/`SkipUnknown` restore (v1 documents still read)
- Chart-level time zones through `ChartTimeZone` (fixed UTC offset, host `TimeZoneResolver`, or opt-in `iana-timezone` IANA/DST), with `TimeZoneOffset`, `time_ticks_with_zone` and per-timestamp labels; `DisplayOptions` remains `Copy`. Enable the optional feature without changing the default dependency set:

```toml
klinegp = { version = "0.10.0", features = ["iana-timezone"] }
```
- Candlestick, OHLC and area chart styles; multiple panes and independent Y axes
- Incremental ticks, forming bars, asynchronous data loading and 100k-bar-friendly level of detail
- Keyboard and pointer input, crosshair, hotkeys, localized UI and light/dark themes
- Chart events, custom axis tick/tooltip formatters, and SVG scene export

## Minimal mounting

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

KLineGP does not fetch market data. The host supplies `Bar`/`Tick` data through `Series`, `DataLoader`, and `Tick` updates.

## License

Apache-2.0. See <https://github.com/pengwow/KLineGP/blob/main/LICENSE>.
