# klinegp-gpui

`klinegp-gpui` is the GPUI 0.3 rendering, text, input and event adapter for **KLineGP** candlestick charts. It provides `KLineChartView` as a GPUI `Entity` plus `KLineChartElement`, the painter, text cache, chart events and hotkey bindings.

Most applications should depend on the `klinegp` facade, which re-exports this crate's public types alongside `klinegp-core`.

Highlights: multi-selection, Shift marquee selection and grouped overlay dragging; bulk lock/visibility/style/delete; undo/redo history with host transactions; versioned Overlay clipboard with `PasteOffset::{Auto, None, Data}` and duplication; host-modal text editing via `OverlayTextEditRequested`/`OverlayTextEditClosed` (IME gate has not passed, no inline editor); `workspace_store` v2 capture (reading v1) and atomic restore; and chart event subscriptions including `HistoryChanged` and text-edit events.

0.8 adds multi-pane event markers on `KLineChartView` (`ChartMarker.pane`, `MarkerShape::{Bubble, Dot, Flag}`, `OverlayColor` palette/custom colours, hover and pinned detail cards, `marker_layout_stats()`, and the default `[`/`]` `PreviousMarker`/`NextMarker` keyboard navigation) plus `ChartLinkGroup`, a shared handle that mirrors the main-pane visible time window and crosshair across member views by time. Link groups hold weak entity references only, attach passively, skip members whose time window cannot be represented, and apply peer updates silently without emitting `ViewportAction` or feedback loops.

0.9 adds chart-level time zones: `ChartConfig.time_zone` (default `ChartTimeZone::fixed(TimeZoneOffset::UTC)`), `KLineChartView::time_zone()` and `set_time_zone(zone, cx) -> bool`. A real change invalidates the scene cache, increments `ui_revision` and notifies; equal values return `false` (fixed offsets compare by value, resolvers by `Arc::ptr_eq`). `DisplayOptions` remains `Copy` and keeps `show_timezone_suffix`; the removed `timezone` field is replaced by the chart-level zone. With the opt-in `iana-timezone` feature, `ChartTimeZone::iana("America/New_York")` resolves axis labels, bubbles and tooltips per timestamp across DST; default builds add no dependency. Workspace snapshots write v2 (`WorkspaceTimeZone::{Fixed, Iana}`), still read v1, reject custom resolvers with `WorkspaceError::UnsupportedTimeZone`, and `capture_workspace` returns `Result`. No time zone selector UI is added.

## Installation

```toml
[dependencies]
klinegp = "0.10.0"
gpui = "=0.3.0"
```

The host must use the same `gpui` version as this crate. This release is tested with Rust 1.101.0 on macOS arm64.

- API documentation: <https://docs.rs/klinegp-gpui>
- Guide and examples: <https://github.com/pengwow/KLineGP>
- Changelog: <https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md>

## License

Apache-2.0. See <https://github.com/pengwow/KLineGP/blob/main/LICENSE>.
