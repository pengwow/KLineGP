# Configuration & Layout

`ChartConfig` is the construction-time configuration of `KLineChartView`. It carries the initial main-chart style, the price mode override for the main pane's primary axis, viewport parameters, pane layout, indicator bindings, display options, the chart time zone, the responsive price axis option, theme overrides, formatters and hotkeys. This page lists every field with its default, then describes the default analysis layout and how configuration is split between construction time and runtime setters.

## ChartConfig fields

| Field | Type | Default | Purpose |
|---|---|---|---|
| `chart_style` | `ChartStyle` | `ChartStyle::CandleSolid` | Main series drawing shape. |
| `price_scale_mode` | `PriceScaleMode` | `PriceScaleMode::Linear` | Overrides the price scale mode of the main pane's primary axis; other axes keep their own `YAxis.mode`. |
| `bar_width` | `f64` | `DEFAULT_BAR_WIDTH` (8.0) | Initial bar spacing in logical px per bar. |
| `right_padding_ratio` | `f64` | `DEFAULT_RIGHT_PADDING_RATIO` (0.08) | Right padding as a ratio of the plot width. |
| `font_family` | `Option<SharedString>` | `None` | Font family; `None` uses the GPUI default `.SystemUIFont`. |
| `diagnostics` | `bool` | `false` | Prints first-frame and every-60-frame rendering diagnostics; it does not change rendering semantics. |
| `layout` | `ChartLayout` | `ChartLayout::analysis_default()` | Initial pane layout, including the indicator ids referenced by each pane. |
| `indicators` | `Vec<IndicatorBinding>` | `default_analysis_indicators()` | Initial indicator bindings consumed at construction. |
| `load_page_size` | `usize` | `DEFAULT_LOAD_LIMIT` (500) | Number of bars requested by `load_latest` and older-page requests. |
| `overlay_toolbar` | `bool` | `false` | Renders the wrapping Overlay toolbar above the chart when `true`. |
| `display` | `DisplayOptions` | `DisplayOptions::default()` | Global price and volume precision, grouping, trailing zeros and tooltip suffix; per-symbol precision is a runtime override, not a `ChartConfig` field. |
| `time_zone` | `ChartTimeZone` | `ChartTimeZone::default()` (`Fixed(TimeZoneOffset::UTC)`) | Chart-level time zone used for time-axis labels, crosshair bubbles, tooltip times and suffixes. Set it to `ChartTimeZone::fixed(offset)`, `ChartTimeZone::resolver(Arc<dyn TimeZoneResolver>)`, or with the `iana-timezone` feature `ChartTimeZone::iana(identifier)`. |
| `theme_toggle` | `bool` | `false` | Appends a theme button when `overlay_toolbar` is also `true`. |
| `overlay_toolbar_groups` | `bool` | `false` | Folds the 18 drawing tools into four grouped menus when the toolbar is shown. |
| `overlay_style_editor` | `bool` | `false` | Shows the `316 × 166` selected-overlay style panel at the top-right of the chart (8 palette swatches, Solid / Dashed / Dotted, width presets, hex custom color input, fill, labels, reset, close). |
| `show_last_price_line` | `bool` | `false` | Draws a dashed horizontal line at the last close with a matching price tag on the right axis. |
| `responsive_price_axis` | `bool` | `false` | Enables responsive price-axis switching by window viewport width. When the viewport width is below `COMPACT_PRICE_AXIS_BREAKPOINT` (1280 logical px), the price axis uses the compact style: `COMPACT_PRICE_AXIS_WIDTH` (56 logical px), 11px price tick and bubble text, 6px label inset and 18px bubble height; otherwise `layout.y_axis_width` and the standard style (12px/8px/20px) are kept. Only price ticks, the last-price tag and the crosshair price bubble change; the time axis, OHLC tooltip, grid lines and other primitives are unchanged. `layout.y_axis_width` remains the wide-screen baseline, and `axis_layout_options()` returns the configured value rather than the compact width. |
| `locale` | `Locale` | `Locale::ZhCn` | UI language. |
| `tick_formatters` | `AxisTickFormatters` | empty | Optional price and time axis tick label callbacks. |
| `tooltip_formatter` | `TooltipFormatter` | empty | Optional OHLC tooltip line callback. |
| `theme_overrides` | `ThemeOverrides` | empty | Partial token overrides applied on top of the base theme. |
| `hotkeys` | `HotkeyBindings` | default | Built-in navigation keys enabled, with no `with_binding` overrides and no `with_custom_binding` application hotkeys. The implicit default layer includes the unmodified `[` (PreviousMarker) and `]` (NextMarker) marker-navigation keys; `with_builtin_enabled(false)` disables them together with the other built-in defaults, while an explicit `with_binding` for those keys still wins. |
| `zoom_enabled` | `bool` | `true` | Allows user gestures and shortcuts to zoom (wheel, keyboard zoom and `ZoomIn`/`ZoomOut`); programmatic `zoom_at_*` stays available. |
| `scroll_enabled` | `bool` | `true` | Allows user gestures and shortcuts to pan (left-drag, keyboard navigation and `Scroll*`); programmatic `scroll_*` and `set_viewport` stay available. |
| `history_capacity` | `usize` | `DEFAULT_HISTORY_CAPACITY` (100) | Overlay edit history capacity; `0` disables history recording. See [Overlays & Drawing](https://pengwow.github.io/KLineGP/guide/overlays.html). |

`display` is the global fallback, including for `price_precision` and `volume_precision`. `SymbolMeta` is not part of `ChartConfig`; install it at runtime with `set_symbol_meta(meta, cx)`. Symbol precision overrides the matching global precision, while unset symbol fields fall back to `display`.

## Constructors

| Constructor | Result |
|---|---|
| `ChartConfig::default()` | The four-pane analysis layout with the five default indicator bindings and every other field at its default. |
| `ChartConfig::single_pane()` | A single main pane with no indicators; every other field equals `ChartConfig::default()`. |

## Default analysis layout

`ChartLayout` holds `panes: Vec<Pane>` plus the shared `x_axis_height`, `y_axis_width` and `gap`. Its defaults are `DEFAULT_TIME_AXIS_HEIGHT` (28 logical px), `DEFAULT_PRICE_AXIS_WIDTH` (76 logical px) and `DEFAULT_PANE_GAP` (0 logical px); `MIN_PANE_HEIGHT` is 60 logical px. `AxisLayoutOptions` uses the same three defaults.

`ChartLayout::analysis_default()` builds four panes with height ratios `[0.52, 0.16, 0.16, 0.16]`:

| Pane | Kind | Height ratio | Indicators | Y axes |
|---|---|---|---|---|
| `PaneId(0)` | `PaneKind::Main` | 0.52 | `IndicatorId(0)`, `IndicatorId(1)` | `vec![YAxis::right_linear()]` |
| `PaneId(1)` | `PaneKind::Volume` | 0.16 | `IndicatorId(2)` | `vec![YAxis::right_linear()]` |
| `PaneId(2)` | `PaneKind::Indicator(IndicatorId(3))` | 0.16 | `IndicatorId(3)` | `vec![YAxis::right_linear()]` |
| `PaneId(3)` | `PaneKind::Indicator(IndicatorId(4))` | 0.16 | `IndicatorId(4)` | `vec![YAxis::right_linear()]` |

`ChartLayout::single_main()` builds one `PaneId(0)` main pane with ratio 1.0 and no indicators. `PaneKind` has three variants: `Main` for the candlestick pane, `Volume` for the volume pane, and `Indicator(IndicatorId)` for an indicator sub-pane carrying its leading indicator id.

Each `Pane` has the following fields:

| Field | Type | Meaning |
|---|---|---|
| `id` | `PaneId` | Zero-based pane identifier. |
| `kind` | `PaneKind` | Pane semantic type. |
| `height_ratio` | `f64` | Height weight normalized when the layout is solved. |
| `y_axes` | `Vec<YAxis>` | Pane price axes; the first one is the primary axis. |
| `indicators` | `Vec<IndicatorId>` | Indicator instance ids referenced by the pane, in legend order. |

`default_analysis_indicators()` returns the five `IndicatorBinding` entries used by the default layout. Each binding is `{ id, pane, key, y_axis_id }`; every default binding has `y_axis_id = None`.

| Binding id | Indicator key | Pane | Y axis |
|---|---|---|---|
| `IndicatorId(0)` | MA(20) | `PaneId(0)` | `None` |
| `IndicatorId(1)` | MA(60) | `PaneId(0)` | `None` |
| `IndicatorId(2)` | VOL() | `PaneId(1)` | `None` |
| `IndicatorId(3)` | MACD(12,26,9) | `PaneId(2)` | `None` |
| `IndicatorId(4)` | RSI([6,12,24]) | `PaneId(3)` | `None` |

## Construction-time versus runtime

Some fields only take effect at construction or must be changed through a dedicated method:

- `font_family` has no runtime setter; it is fixed for the lifetime of the view.
- `bar_width` and the viewport are updated through `set_viewport` and the zoom APIs rather than through `ChartConfig` again.
- `price_scale_mode` overrides the mode of the main pane's primary axis; every other axis uses its own `YAxis.mode`. Change other axes individually with `update_y_axis`.
- `responsive_price_axis` is a construction-time option with no runtime setter, so choose it when creating the view.
- `load_page_size` is consumed at construction by the loading controller.
- `layout` can be adjusted at runtime with `add_y_axis`, `update_y_axis`, `remove_y_axis` and the indicator create/remove methods.
- `chart_style`, `display`, `time_zone`, `locale`, `tick_formatters`, `tooltip_formatter`, `theme_overrides` and `hotkeys` have runtime setters; see the grouped method tables in [View API Reference](https://pengwow.github.io/KLineGP/guide/api-view.html). `set_time_zone(zone, cx)` invalidates the scene and notifies only when the zone actually changes.
- `zoom_enabled` and `scroll_enabled` can be toggled at runtime through the View getters and setters (`zoom_enabled()`, `set_zoom_enabled(enabled)`, `scroll_enabled()`, `set_scroll_enabled(enabled)`); a change does not repaint and only gates user gestures and shortcuts, leaving programmatic APIs, the crosshair, selection and scene cache intact.

## Markers and view linking

`ChartConfig` carries no marker list and no link group; both are runtime, host-owned state shared across views:

- Markers are supplied with `view.replace_markers(list, cx)` and cleared with `clear_markers(cx)`; `ChartMarker::pane` defaults to `PaneId(0)`, so single-pane hosts keep the 0.7 behavior without extra fields. Marker lists are not part of `workspace_store` or `ChartConfig`; use `klinegp::marker_store` if host persistence is required.
- `ChartLinkGroup` is created by the host (`ChartLinkGroup::new()`) and shared by cloning the handle to each view through `view.set_link_group(Some(group), cx)`; it is not a `ChartConfig` field, is not serialized and does not enter workspace snapshots. Only GPUI views support it.
- Marker keyboard navigation uses the `hotkeys` configuration above: the default `[`/`]` bindings can be replaced with `with_binding`, disabled with `with_builtin_enabled(false)`, or changed at runtime with `set_hotkeys`.

## Limits

- Field types and defaults follow the source code; this page does not list `KLineChartView` method signatures.
- `diagnostics` only controls diagnostic printing and does not change rendering semantics.
- `load_page_size` affects the view's own loading controller; a host that applies results manually decides its own page size.
- `single_pane()` changes only `layout` and `indicators`; every other field equals `ChartConfig::default()`.
- `theme_overrides` are layered on top of the theme passed to `KLineChartView::new` and remain in effect across `set_theme`.
- Marker lists, marker interaction state and link-group membership are not configuration and are not restored by `workspace_store`; see [Event Markers](https://pengwow.github.io/KLineGP/guide/markers.html) and [Interaction & Hotkeys](https://pengwow.github.io/KLineGP/guide/interaction.html).

## Related

- [View API Reference](https://pengwow.github.io/KLineGP/guide/api-view.html) — runtime setters and the complete method tables.
- [Core Data Types](https://pengwow.github.io/KLineGP/guide/api-types.html) — field-level reference for `ChartLayout`, `Pane`, `YAxis` and indicator bindings.
- [Axes & Formatting](https://pengwow.github.io/KLineGP/guide/axes-and-formatting.html) — axis modes, layout options and display options.
- [Theming](https://pengwow.github.io/KLineGP/guide/theming.html) — theme tokens, overrides and chart styles.

---

Source: https://pengwow.github.io/KLineGP/guide/api-config.html
