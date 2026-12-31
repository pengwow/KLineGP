# Charts & Panes

This page covers what the main price pane draws and how the chart is decomposed into panes: the six `ChartStyle` shapes, `ChartLayout` and `Pane` configuration, the optional last-price line, the crosshair and its OHLC tooltip, and the level-of-detail thresholds that keep large series responsive. Data, indicators and axis scales have their own guides; see the related links at the end.

## Chart styles

`ChartStyle` selects how the main series is drawn. It affects only the main-candlestick series: indicator outputs, axes, the volume pane and the underlying data are unchanged. `ChartStyle::CandleSolid` is the default and matches the historical rendering.

| Style | Drawing |
|---|---|
| `ChartStyle::CandleSolid` | Solid candles with full-height wicks; the default. |
| `ChartStyle::CandleStroke` | All candles are hollow outlines, with upper and lower wicks drawn separately around the body. |
| `ChartStyle::CandleUpStroke` | Rising candles (`close > open`) are hollow, the rest are solid. |
| `ChartStyle::CandleDownStroke` | Falling candles (`close < open`) are hollow, the rest are solid. |
| `ChartStyle::Ohlc` | Vertical high-low bar with a left open tick and a right close tick, without a body fill. |
| `ChartStyle::Area` | Close-price polyline with a translucent fill down to the plot bottom; isolated single points draw a small dot. |

- Colours come from the theme: `close >= open` uses `Theme::up` (flat bars are treated as rising), otherwise `Theme::down`; `Area` uses `Theme::series_palette[0]` for its line. There are no separate border, wick, flat-bar or gradient settings.
- `ChartStyle::ALL` lists the six styles in a fixed order: solid, full hollow, up hollow, down hollow, OHLC, area.
- `ChartStyle::as_str()` returns the stable snake_case name (`candle_solid`, `candle_stroke`, `candle_up_stroke`, `candle_down_stroke`, `ohlc`, `area`), identical to the serialized form, for host display or persistence.
- At runtime, `chart_style()` reads the current style and `set_chart_style(style, cx) -> bool` switches it. A real change only invalidates the scene cache and requests a repaint; it does not touch data or the viewport. `ChartConfig.chart_style` sets the initial style.

## Panes and layout

`ChartLayout { panes, x_axis_height, y_axis_width, gap }` describes the stacked panes from top to bottom plus the shared bottom time axis, the external price-axis width and the gap between panes. Layout solving is a pure function; it never panics and clamps degenerate space to zero.

| Constant | Default | Meaning |
|---|---|---|
| `DEFAULT_TIME_AXIS_HEIGHT` | 28.0 | Bottom shared time-axis height, logical px. |
| `DEFAULT_PRICE_AXIS_WIDTH` | 76.0 | Width of each external price axis, logical px. |
| `DEFAULT_PANE_GAP` | 0.0 | Gap between adjacent panes, logical px. |
| `MIN_PANE_HEIGHT` | 60.0 | Minimum height of each pane, logical px. |
| `DIVIDER_HIT_TOLERANCE` | 4.0 | Half-height of the divider hit band, logical px. |

- `Pane { id: PaneId, kind: PaneKind, height_ratio, y_axes, indicators }` holds the pane id, its semantic kind, its height weight before normalisation, its price axes and the indicator instance ids it displays (in legend order).
- `PaneKind` has three variants: `Main` (candles and main-chart indicators), `Volume` (volume sub-pane) and `Indicator(IndicatorId)` (an indicator sub-pane tied to that instance). `PaneId` is an opaque zero-based identifier. Initial layouts assign ids in order; a runtime-created pane takes the current maximum id checked + 1, and deleting a pane does not renumber the rest.
- `ChartLayout::analysis_default()` builds the four-pane analysis layout with ratios `[0.52, 0.16, 0.16, 0.16]`: `PaneId(0)` is `Main` bound to MA20/MA60, `PaneId(1)` is `Volume` bound to VOL, `PaneId(2)` is the MACD pane and `PaneId(3)` is the RSI pane. Every pane uses a single `YAxis::right_linear()` axis.
- `ChartLayout::single_main()` builds one `Main` pane with ratio 1.0 and no indicators; `ChartConfig::single_pane()` uses it together with an empty indicator list.
- Dragging a divider: a press within `DIVIDER_HIT_TOLERANCE` (4.0 logical px) of the boundary between two panes begins a drag that adjusts the height ratios of those two adjacent panes only. Each pane keeps at least `MIN_PANE_HEIGHT` (60 logical px); a pair whose combined height is too small is split evenly.
- The view exposes `layout()`, `solved_layout()` (the layout solved from the most recent frame, `None` before the first paint) and `resizing_divider()` (the index of the divider currently being dragged).
- Runtime panes: `create_indicator_pane(key, PaneInsert, cx)` and `create_registered_indicator_pane(key, PaneInsert, cx)` atomically add an indicator pane plus its instance. `PaneInsert::After(PaneId)` inserts after an existing pane and fails with no changes when the target is unknown; `PaneInsert::End` appends to the full layout. A new pane defaults to height ratio 0.16 with a single right-side linear axis, existing ratios are untouched, and any validation failure leaves no empty pane, indicator set, layout or cache change.
- Pane ids are stable: initial layouts assign them in order, a runtime-created pane takes the current maximum id checked + 1, and deleting a pane never renumbers the rest. `remove_pane(pane, cx)` removes a non-main pane together with its indicators (the main pane is rejected); `remove_indicator` still removes a non-main pane once its last indicator is gone. Deleting the maximized pane, including through that automatic removal, restores the full layout first.
- `set_pane_height_ratio(pane, ratio, cx)` changes only the configured weight (finite and `> 0`); it does not resolve geometry or reset interaction. `set_pane_maximized(pane, cx)` / `maximized_pane()` maximize one pane or restore the full layout with `None`: only a temporary single-pane layout is solved, while `layout()` keeps the full configuration. Hidden panes return `None` from `visible_range`, pixel conversion, `y_axis_layouts`, `axis_scales` and `price_scale`, and `x_axis` follows the maximized pane's bottom.
- When the main pane is hidden by maximizing another pane, main-pane Overlays, main-pane event markers, marker detail cards and the last-price line/bubble are not drawn or hit-tested (`overlay_hit_at` and `overlay_handle_rects` return empty, and an active Overlay tool cannot start on an indicator pane); markers whose `pane` is the maximized pane are laid out and hit-tested in that pane's plot, and restoring the main pane or cancelling the maximize rebuilds those layers.
- `PanesChanged` is emitted when the configured layout actually changes: pane count or order, any pane's `id`, `kind` or `height_ratio`, or the maximized pane; the payload carries the full configured layout even while maximized and reports `maximized` separately, while `y_axes` or `indicators`-only changes are ignored. `set_pane_height_ratio` emits it on success, as do pane creation/removal, `set_pane_maximized`, `remove_indicator` when it removes a pane, and the end of a divider drag when a ratio changed.
- A divider drag emits no `PanesChanged` while dragging; when the user releases, leaves with a drag that ends, or loses focus, it emits `PanesChanged` first only if a ratio actually changed and then exactly one `PaneDividerDragged` (`divider_index` matches `resizing_divider()` and the adjacent pane ids are captured at drag start). A zero-movement release emits only `PaneDividerDragged`; a programmatic end or cancel emits no `PaneDividerDragged` (a ratio change during the drag may still surface in a later or immediate `PanesChanged`).

`ChartConfig.responsive_price_axis` (default `false`) switches the price axis to a compact style when the viewport width is below 1280 logical px, including a 56 px axis width and smaller tick and bubble text; the configured `layout.y_axis_width` stays the wide-screen baseline. See [Configuration & Layout](https://pengwow.github.io/KLineGP/guide/api-config.html) for the exact thresholds and sizes.

## Last-price line

`ChartConfig.show_last_price_line` defaults to `false`. When enabled, the main pane draws a horizontal dashed line at the latest close and shows a same-colour label on the right price axis.

- The line follows the last bar's close and is updated by `push_tick` and `set_data`; when the price leaves the visible range, both the line and the label are hidden instead of being clamped to an edge.
- It is a display primitive drawn over the plot, not an editable Overlay: it is not in the Overlay list and cannot be selected, dragged, restyled or deleted.
- The label bubble's right edge sits on the price axis's right edge and its width is never smaller than the axis width. When the axis is too narrow, the bubble extends left into the main plot; its width is estimated from the reserved text before trailing-zero folding, so it does not jitter between ticks within the same value range.
- Price-axis tick labels that vertically intersect the bubble are not drawn, so the bubble never shows partial or duplicated values.

## Crosshair and tooltips

Moving the pointer updates the crosshair, which snaps to the nearest bar and emits `CrosshairChanged`. Hovering a bar shows the OHLC tooltip, seven lines by default.

- `TooltipFormatter` replaces only the tooltip line text and line count; it does not change the crosshair, axis bubbles, hit pane, data or viewport.
- A formatter may return at most `MAX_TOOLTIP_LINES = 32` lines; extra lines are truncated to the first 32. Returning an empty list hides the tooltip. If any kept line is blank or contains control characters (including newlines or tabs), the whole result falls back to the built-in seven lines.
- While an event marker's pinned detail card is visible, the OHLC tooltip is suppressed; closing the card restores the original `TooltipFormatter` behaviour.

## LOD and large data

`LodLevel` picks a drawing strategy from `bar_width` (logical px per bar). `decide_lod(bar_width)` maps the value to a level; NaN, negative values and 0 map to `Column`.

| Level | `bar_width` (logical px per bar) | Drawing |
|---|---|---|
| `LodLevel::Full` | `>= 3.0` | Entity quad plus wick line per bar. |
| `LodLevel::Thin` | `[1.5, 3.0)` | One-pixel entity plus wick line. |
| `LodLevel::Line` | `[0.6, 1.5)` | High-low vertical line only. |
| `LodLevel::Column` | `< 0.6` (also NaN, negative or 0) | Aggregate per pixel column; one vertical line per column. |

- `ChartStyle` fallback: every style except `Area` falls back to the thin entity in `Thin`; all styles fall back to high-low vertical lines or per-column aggregation in `Line` and `Column`.
- `Area` draws the close polyline and fill in `Full` and `Thin`, and uses the same dense fallback in `Line` and `Column` so high density never pays per-bar outline or fill costs.
- `Series` keeps `64-bar` block summaries (global extremes and per-block min/max/open/close) for closed bars. Together with incremental indicator synchronisation and exact per-column aggregation, they keep large series fast; see [Performance](https://pengwow.github.io/KLineGP/guide/performance.html) for the fixed workloads and gates.

## Example: initial style, runtime switch and queries

Set the initial shape in `ChartConfig`, then switch it at runtime after the view exists:

```rust
let config = ChartConfig {
    chart_style: ChartStyle::CandleStroke,
    show_last_price_line: true,
    ..ChartConfig::default()
};
// Switch styles at runtime: only the scene cache is invalidated and a repaint requested.
view.set_chart_style(ChartStyle::Ohlc, cx);
```

`chart_style()` returns the current value, `set_chart_style` returns `false` when the style is unchanged, and neither call changes data, indicators, Overlays or the viewport. Pane geometry can be queried through `layout()` and `solved_layout()`, and divider drags through `resizing_divider()`.

## Limits

- Candle colours are fixed to `Theme::up` and `Theme::down`, and `Area` to `Theme::series_palette[0]`; there are no separate border, wick, flat-bar or gradient settings.
- The last-price line is display-only: it is not an Overlay, cannot be edited, and disappears when the latest price is outside the visible axis range.
- Minimum pane height is 60 logical px; when the available height is too small, panes degrade to an even split rather than panicking.
- While a marker detail card is pinned, the OHLC tooltip is suppressed.

## Related

- [Configuration & Layout](https://pengwow.github.io/KLineGP/guide/api-config.html) — `ChartConfig` fields including `chart_style`, `show_last_price_line`, `layout` and `single_pane`.
- [Axes & Formatting](https://pengwow.github.io/KLineGP/guide/axes-and-formatting.html) — `YAxis`, price scale modes and label formatters.
- [Theming](https://pengwow.github.io/KLineGP/guide/theming.html) — the theme tokens that colour candles, the area fill and the last-price line.
- [Performance](https://pengwow.github.io/KLineGP/guide/performance.html) — the LOD tiers, 64-bar block summaries and regression gates.
- [Overlays & Drawing](https://pengwow.github.io/KLineGP/guide/overlays.html) — how the last-price line differs from editable Overlays.
- [View API Reference](https://pengwow.github.io/KLineGP/guide/api-view.html) — the full method list for layout, style and export queries.

---

Source: https://pengwow.github.io/KLineGP/guide/charts.html
