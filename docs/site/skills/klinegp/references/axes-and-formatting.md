# Axes & Formatting

Every pane owns an ordered list of Y axes and one shared bottom time axis. A pane can display a primary axis plus additional external or inside axes on either side, each with its own price scale mode, direction and fixed range. Formatting is layered on top: `DisplayOptions` controls precision, grouping, trailing zeros and the fixed UTC offset, while optional callbacks replace axis tick labels and OHLC tooltip lines.

## Multiple Y axes

A `YAxis` value configures one axis. Panes store them in `y_axes` in draw order.

| Field | Type | Meaning |
|---|---|---|
| `id` | `YAxisId` | Stable pane-local identifier. `YAxisId::PRIMARY` is `YAxisId(0)` and is the default. |
| `side` | `YAxisSide` | `Left` or `Right`. For external axes it selects the side; for inside axes it selects which plot edge carries the label band. |
| `inside` | `bool` | Draws the axis in a label band inside the plot instead of reserving external width. |
| `mode` | `PriceScaleMode` | Price mapping mode: `Linear`, `Log` or `Percent`. |
| `reverse` | `bool` | Reverses the vertical price direction when `true` (higher prices appear lower). |
| `range` | `AxisRange` | `Auto` or a fixed raw price range. |

`YAxis::right_linear()` is the default and the template used for every pane created by the default layouts: id `YAxisId::PRIMARY`, side `Right`, external (`inside = false`), `Linear`, `reverse = false` and `AxisRange::Auto`. `YAxis::new(id, side, mode)` creates an additional axis with the same defaults except for the given id, side and mode. Chain `with_inside`, `with_reverse`, `with_range` and `with_auto_range` to adjust it.

## Axis semantics

- Within one pane the first entry of `y_axes` is the primary axis. An indicator bound with `None`, or bound to an id that does not exist, falls back to that primary axis.
- An axis with `inside = true` only occupies a label band inside the plot and does not shrink the plot width.
- Each external axis on the same side takes its own copy of the configured Y-axis width; left and right external axes consume width from their respective sides.
- The axis layout is resolved again whenever axes, bindings, modes or layout options change; indicator bindings are stored separately from the axis definitions.

## Axis ranges

- `AxisRange` has two forms: `Auto` (the default) and `Fixed { min, max }`. Auto scales from the visible bound data; Fixed uses the given raw price domain and disables automatic range calculation.
- A fixed range takes effect only when both bounds are finite and `min < max`. Any other fixed range falls back to `Auto`.
- Combining a fixed range with `PriceScaleMode::Log` additionally requires `min > 0`.
- `Percent` still runs auto-scaling to obtain a positive reference price, then applies the fixed lower and upper bounds to the resulting scale.

## Price scale modes

| Mode | Mapping and label semantics |
|---|---|
| `PriceScaleMode::Linear` | Maps the raw price linearly onto the plot height. Ticks and tooltips show raw price values. |
| `PriceScaleMode::Log` | Maps the natural logarithm of the price linearly. Prices at or below zero cannot be mapped and the fixed range requires `min > 0`. |
| `PriceScaleMode::Percent` | Position mapping is identical to `Linear`. `reference_price` is the first visible bar's close and is used for percentage labels and conversions. |

`ChartConfig.price_scale_mode` overrides the mode of the main pane's primary axis; every other axis continues to use its own `YAxis.mode`. Use `update_y_axis` to change a non-primary axis or an axis on another pane.

## Axis view APIs

| Method | Behaviour |
|---|---|
| `y_axes(pane)` | Configured Y axes of the pane in draw order; the first one is the primary axis. `None` for an unknown pane. |
| `y_axis(pane, axis_id)` | Looks up one configured axis by its stable id. |
| `y_axis_layouts(pane)` | Solved rectangles of every axis of the pane in the most recent layout; `None` before the first layout or for an unknown pane. |
| `axis_scales(pane)` | Per-axis resolved price scales from the most recently built scene; `None` when nothing has been built or the scene cache is stale. |
| `price_scale(pane)` | Resolved `PriceScale` of the pane's primary axis. |
| `add_y_axis(pane, axis, cx)` | Appends an axis at runtime. A duplicate id or unknown pane returns `false`. If `y_axes` was empty the new axis becomes primary. |
| `update_y_axis(pane, axis, cx)` | Replaces the axis with the same id. An unknown id or an equal value returns `false`. |
| `remove_y_axis(pane, axis_id, cx)` | Removes one axis. Indicators explicitly bound to the removed axis are reset to the primary axis (`None`). When the primary axis is removed, `None` bindings follow the new first axis automatically; when no axis remains, the pane uses the implicit `YAxisId::PRIMARY` again. |
| `set_indicator_axis(id, y_axis_id, cx)` | Binds an indicator to one axis of its pane; `None` or an unknown id means the primary axis. Returns `false` when the binding is unchanged. |
| `convert_to_pixel_on_axis(pane, axis_id, data_index, price)` | Converts a continuous data index and raw price to scene-local logical pixels using the given axis. There is no unknown-axis fallback: unknown axes, unpainted scenes, invalidated caches and non-finite input return `None`. |
| `convert_timestamp_to_pixel_on_axis(pane, axis_id, timestamp_ms, price)` | Same conversion starting from a UTC-millisecond timestamp on the given axis. |
| `convert_from_pixel_on_axis(pane, axis_id, position)` | Inverse conversion on the given axis. |

The `*_on_axis` conversions use that axis's resolved scale, so `reverse` and a fixed range are reflected in the returned y coordinate. The plain `convert_to_pixel` and `convert_from_pixel` methods always use the pane's primary axis.

## Axis layout options

`AxisLayoutOptions` holds the three shared dimensions used by layout solving. Its defaults are the layout constants:

| Field | Type | Default constant |
|---|---|---|
| `x_axis_height` | `f64` | `DEFAULT_TIME_AXIS_HEIGHT` (28 logical px) |
| `y_axis_width` | `f64` | `DEFAULT_PRICE_AXIS_WIDTH` (76 logical px) |
| `gap` | `f64` | `DEFAULT_PANE_GAP` (0 logical px) |

- `AxisLayoutOptions::new(x_axis_height, y_axis_width, gap)` constructs a value without validation; `is_valid()` requires all three values to be finite and non-negative (zero is legal).
- Chain `with_x_axis_height`, `with_y_axis_width` and `with_gap` to adjust individual fields.
- `axis_layout_options()` reads the current options and `set_axis_layout_options(options, cx)` replaces them atomically. An invalid value or an unchanged value returns `false` without modifying the layout, cache or state; a successful call re-solves the layout with the most recent available rectangle and requests a repaint.
- `x_axis_height` is shared by the bottom time axis, `y_axis_width` is the width of each external price axis, and `gap` separates adjacent panes.

## Display options

`DisplayOptions` controls numeric and time presentation. Its defaults are `price_precision = None`, `volume_precision = None`, `group_thousands = true`, `trim_trailing_zeros = true`, `timezone = TimeZoneOffset::UTC` and `show_timezone_suffix = false`.

| Field | Type | Default | Meaning |
|---|---|---|---|
| `price_precision` | `Option<u8>` | `None` | `None` adapts 2..=12 decimals from the tick step or tooltip value; `Some` forces that many decimals, clamped to `0..=MAX_PRICE_PRECISION`. |
| `volume_precision` | `Option<u8>` | `None` | `None` keeps the legacy two-decimal volume format; `Some` forces that many decimals, clamped to `0..=MAX_PRICE_PRECISION`. |
| `group_thousands` | `bool` | `true` | Inserts `,` thousands separators into the integer part only. |
| `trim_trailing_zeros` | `bool` | `true` | Folds trailing fractional zeros and a trailing decimal point. |
| `timezone` | `TimeZoneOffset` | `TimeZoneOffset::UTC` | Fixed UTC offset used for time-axis labels and tooltip times. |
| `show_timezone_suffix` | `bool` | `false` | Appends the time zone label (for example ` UTC+8`) to tooltip times. |

Both precision fields are clamped to `0..=MAX_PRICE_PRECISION` (12): for example, `Some(255)` formats with 12 decimal places. `SymbolMeta` has priority over the global `DisplayOptions`; an unset per-symbol precision falls back to the global value. `DisplayOptions::with_symbol_meta(meta)` is the only merge entry point and applies `meta.price_precision.or(display.price_precision)` and `meta.volume_precision.or(display.volume_precision)`. Views merge the current symbol metadata in their effective display options, so hosts normally set one or the other instead of combining them manually.

`TimeZoneOffset` stores a fixed offset in minutes, positive east of UTC. `TimeZoneOffset::new(minutes)` accepts `-840..=840` and returns `None` outside that range; `TimeZoneOffset::UTC` is the zero offset. Its `label()` produces `UTC`, `UTC+8`, `UTC+5:30` or `UTC-3` style labels. All data timestamps remain UTC milliseconds; the offset is applied only when formatting.

## Tick and tooltip formatters

`AxisTickFormatters` carries up to two optional callbacks and is empty by default; unset callbacks keep the built-in labels. Callbacks only replace display text and never change tick positions, ranges, grid lines, the crosshair or data values.

- `AxisTickFormatters::with_price(F)` installs a `Fn(PriceLabelContext, &str) -> String` callback that receives the read-only context and the built-in label text.
- `AxisTickFormatters::with_time(F)` installs a `Fn(TimeLabelContext, &str) -> String` callback.
- A callback result that is empty, whitespace-only or contains control characters falls back to the built-in label.

`PriceLabelContext` describes one price tick:

| Field | Type | Meaning |
|---|---|---|
| `pane` | `PaneId` | Pane that owns the tick. |
| `axis_id` | `YAxisId` | Axis that owns the tick; the implicit primary axis is `YAxisId::PRIMARY`. |
| `mode` | `PriceScaleMode` | Final scale mode used by that axis. |
| `value` | `f64` | Raw price value; `Percent` mode also passes the raw price, not the percentage. |

`TimeLabelContext` describes one time tick:

| Field | Type | Meaning |
|---|---|---|
| `period` | `Period` | Current series period. |
| `index` | `usize` | Global zero-based bar index of the tick. |
| `timestamp_ms` | `i64` | UTC-millisecond timestamp of that bar. |
| `timezone` | `TimeZoneOffset` | Fixed UTC offset currently used by display options. |

`TooltipFormatter` wraps the OHLC tooltip content callback. `TooltipFormatter::new()` starts empty and keeps the built-in seven rows; `with_lines(F)` installs a `Fn(TooltipContext, &[String]) -> Vec<String>` callback that receives the context and the current built-in lines.

| Field | Type | Meaning |
|---|---|---|
| `pane` | `PaneId` | Hit pane; single-pane builders use `PaneId(0)`. |
| `index` | `usize` | Zero-based index of the snapped bar. |
| `period` | `Period` | Current series period. |
| `bar` | `Bar` | Snapped bar with raw OHLCV values. |
| `previous_close` | `Option<f64>` | Previous bar's close when it exists and is finite. |
| `change_percent` | `Option<f64>` | Change percentage relative to the previous close when computable and finite. |

- A returned empty `Vec` hides the tooltip; a non-empty result keeps at most `MAX_TOOLTIP_LINES` (32) lines.
- If any kept line is blank or contains control characters, the whole result falls back to the built-in seven rows.
- The formatter does not change the crosshair, axis bubbles, hit pane, data or viewport.

| View method | Behaviour |
|---|---|
| `tick_formatters()` | Current axis tick formatters. |
| `set_tick_formatters(formatters, cx)` | Replaces tick formatters; returns `false` for an equal value or the same shared callbacks. |
| `tooltip_formatter()` | Current OHLC tooltip formatter. |
| `set_tooltip_formatter(formatter, cx)` | Replaces the tooltip formatter; returns `false` for an equal value or the same shared callback. |
| `display_options()` | Current display options. |
| `set_display_options(options, cx)` | Replaces display options; returns `false` when nothing changed. |

```rust
use klinegp_core::{
    AxisTickFormatters, PriceLabelContext, PriceScaleMode, TooltipContext, TooltipFormatter,
};

let tick_formatters = AxisTickFormatters::new()
    .with_price(|context: PriceLabelContext, text| match context.mode {
        PriceScaleMode::Percent => text.to_owned(),
        PriceScaleMode::Linear | PriceScaleMode::Log => format!("{text} CNY"),
    })
    .with_time(|_context, text| text.to_owned());

view.set_tick_formatters(tick_formatters, cx);

let tooltip_formatter = TooltipFormatter::new().with_lines(|context: TooltipContext, lines| {
    let mut next = lines.to_vec();
    next.push(format!("Range: {:.2}-{:.2}", context.bar.low, context.bar.high));
    next
});

view.set_tooltip_formatter(tooltip_formatter, cx);
```

## Big number formatting

`format_big_number(value: f64, decimals: u8, style: BigNumberStyle) -> String` formats large magnitudes with suffixes using `BigNumberStyle::{International, Chinese}` (`Clone`, `Copy`, `Debug`, `PartialEq`, `Eq`). `format_decimal` remains the fixed-point formatter with optional grouping/trimming.

- `decimals` is clamped to `MAX_PRICE_PRECISION` (`12`). `NaN`, `inf` and `-inf` match `format_decimal` (`"NaN"`, `"inf"`, `"-inf"`). Zero, `-0.0` and small negatives that round to zero output fixed decimals without a minus sign (`"0.00"`). No thousands commas are added.
- A suffix applies only once `|value|` reaches its tier threshold: `International` `K` (1e3) / `M` (1e6) / `B` (1e9) / `T` (1e12); `Chinese` `万` (1e4) / `亿` (1e8) / `万亿` (1e12). Below the smallest tier it returns plain fixed decimals, e.g. `format_big_number(999.0, 2, BigNumberStyle::International) == "999.00"`.
- Promotion checks the **rounded display value** (adjacent ratio 1000 for `International`, 10000 for `Chinese`; can skip multiple tiers) and never passes the top tier: `99_999_996.0` (2, `Chinese`) -> `"1.00亿"`, `1.5e16` (`Chinese`) -> `"15000.00万亿"`. Negatives keep `-` and scale by magnitude (`-1234.5` -> `"-1.23K"`).

```rust
use klinegp_core::{BigNumberStyle, format_big_number};

assert_eq!(format_big_number(999_999.6, 2, BigNumberStyle::International), "1.00M");
assert_eq!(format_big_number(99_999_996.0, 2, BigNumberStyle::Chinese), "1.00亿");
assert_eq!(format_big_number(1.5e15, 2, BigNumberStyle::International), "1500.00T");
assert_eq!(format_big_number(-1234.5, 2, BigNumberStyle::International), "-1.23K");
```

## Limits

- Time zones are fixed UTC offsets only. IANA zones, daylight saving time and locale-specific date patterns are not supported.
- Formatters replace display text only; they cannot change tick positions, scales, ranges, grid lines, the crosshair, hit testing, data or the viewport.
- While a marker detail card is visible, the OHLC tooltip is suppressed; the original `TooltipFormatter` returns after the card closes.
- `MAX_TOOLTIP_LINES` caps custom tooltip rows, and any blank or control-character row discards the whole custom result in favour of the built-in rows.
- `DisplayOptions.price_precision` is capped at `MAX_PRICE_PRECISION`; a forced precision cannot exceed 12 decimals, and `Log` axes cannot map prices at or below zero.

## Related

- [View API Reference](https://pengwow.github.io/KLineGP/guide/api-view.html) — grouped method tables for axis, display and formatter setters.
- [Configuration & Layout](https://pengwow.github.io/KLineGP/guide/api-config.html) — `ChartConfig` fields and the default pane layout.
- [Core Data Types](https://pengwow.github.io/KLineGP/guide/api-types.html) — field-level reference for `YAxis`, `DisplayOptions`, `TimeZoneOffset` and formatter contexts.
- [Theming](https://pengwow.github.io/KLineGP/guide/theming.html) — theme tokens that colour axes, grid lines, tooltips and the crosshair.

---

Source: https://pengwow.github.io/KLineGP/guide/axes-and-formatting.html
