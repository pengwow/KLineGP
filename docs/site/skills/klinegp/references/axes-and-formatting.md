# Axes & Formatting

Every pane owns an ordered list of Y axes and one shared bottom time axis. A pane can display a primary axis plus additional external or inside axes on either side, each with its own price scale mode, direction and fixed range. Formatting is layered on top: `DisplayOptions` controls precision, grouping and trailing zeros, the chart-level `ChartTimeZone` controls time-axis labels, bubbles and tooltip times per timestamp, and optional callbacks replace axis tick labels and OHLC tooltip lines.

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

`DisplayOptions` controls numeric and time-suffix presentation and remains `Copy`. Its defaults are `price_precision = None`, `volume_precision = None`, `group_thousands = true`, `trim_trailing_zeros = true` and `show_timezone_suffix = false`. Time zone rules live in the chart-level `ChartTimeZone`, not in `DisplayOptions`; the removed `timezone` field and `format_tooltip_time` method migrate as described in [Versions & Compatibility](https://pengwow.github.io/KLineGP/guide/migration.html).

| Field | Type | Default | Meaning |
|---|---|---|---|
| `price_precision` | `Option<u8>` | `None` | `None` adapts 2..=12 decimals from the tick step or tooltip value; `Some` forces that many decimals, clamped to `0..=MAX_PRICE_PRECISION`. |
| `volume_precision` | `Option<u8>` | `None` | `None` keeps the legacy two-decimal volume format; `Some` forces that many decimals, clamped to `0..=MAX_PRICE_PRECISION`. |
| `group_thousands` | `bool` | `true` | Inserts `,` thousands separators into the integer part only. |
| `trim_trailing_zeros` | `bool` | `true` | Folds trailing fractional zeros and a trailing decimal point. |
| `show_timezone_suffix` | `bool` | `false` | Appends the resolved time zone label (for example ` UTC+8`, or ` UTC-5` / ` UTC-4` across a DST transition) to tooltip times. |

Both precision fields are clamped to `0..=MAX_PRICE_PRECISION` (12): for example, `Some(255)` formats with 12 decimal places. `SymbolMeta` has priority over the global `DisplayOptions`; an unset per-symbol precision falls back to the global value. `DisplayOptions::with_symbol_meta(meta)` is the only merge entry point and applies `meta.price_precision.or(display.price_precision)` and `meta.volume_precision.or(display.volume_precision)`. Views merge the current symbol metadata in their effective display options, so hosts normally set one or the other instead of combining them manually.

`TimeZoneOffset` stores a fixed offset in minutes, positive east of UTC. `TimeZoneOffset::new(minutes)` accepts `-840..=840` and returns `None` outside that range; `TimeZoneOffset::UTC` is the zero offset. Its `label()` produces `UTC`, `UTC+8`, `UTC+5:30` or `UTC-3` style labels. All data timestamps remain UTC milliseconds; an offset is applied only when formatting a time text.

## Chart time zones

The time zone is a chart-level `ChartTimeZone`, not a `DisplayOptions` field. `DisplayOptions` remains `Copy`; `ChartTimeZone` is `Clone` but not `Copy` and has two forms: a fixed offset (`ChartTimeZone::fixed(offset)`) or a host resolver (`ChartTimeZone::resolver(Arc<dyn TimeZoneResolver>)`). `ChartTimeZone::default()` is `ChartTimeZone::fixed(TimeZoneOffset::UTC)`.

| Method | Behaviour |
|---|---|
| `fixed(offset)` | Wraps a `TimeZoneOffset`; every timestamp resolves to the same offset. |
| `resolver(Arc<dyn TimeZoneResolver>)` | Resolves each timestamp through the host resolver. |
| `iana(identifier)` | Feature-gated constructor returning `Result<ChartTimeZone, IanaTimeZoneError>`; requires the `iana-timezone` feature. |
| `offset_at(utc_ms)` | Resolved `TimeZoneOffset` at that UTC timestamp. |
| `label_at(utc_ms)` | Display label for that timestamp: the offset label for fixed zones or the resolver's `label_at`. |
| `format_tooltip_time(ts_ms, show_suffix)` | Formats `YYYY-MM-DD HH:mm` in the zone and appends a space plus `label_at(ts_ms)` when `show_suffix` is true. |
| `fixed_offset()` | Returns `Some(TimeZoneOffset)` for fixed zones and `None` for resolvers. |
| `identifier()` | Returns the resolver's IANA identifier when available; `None` for fixed zones and custom resolvers without one. |

`TimeZoneResolver` is a host-implemented trait (`Send + Sync + 'static`): `offset_at(&self, utc_ms: i64) -> TimeZoneOffset` is required, `label_at(&self, utc_ms: i64) -> String` defaults to the offset label, and `identifier(&self) -> Option<&str>` defaults to `None`. The resolver is queried once per displayed timestamp while formatting, so it should be deterministic and cheap; the library never reads the system time zone or current time. `TimeZoneOffset` guarantees the returned offset is within `-840..=840`.

Time-axis tick labels, crosshair time-axis bubbles, OHLC tooltip times, `show_timezone_suffix` labels and `TimeLabelContext.timezone` all resolve at the timestamp of the bar or tick they display. A visible range spanning a DST transition therefore formats each side with its own offset: for `America/New_York`, 2024-03-10 07:00Z switches from `UTC-5` to `UTC-4` (local labels read 01:xx and then 03:xx, skipping 02:xx), and 2024-11-03 06:00Z switches back from `UTC-4` to `UTC-5` (the local 01:xx hour repeats for two consecutive UTC hours; the bars keep their own timestamps and are not de-duplicated or reordered). `Period::Day1` and longer labels use the local date at each bar's own timestamp.

### IANA time zones and DST

The optional `iana-timezone` feature is off by default on `klinegp-core`, `klinegp-gpui`, `klinegp-tui` and `klinegp`. When enabled it adds `IanaTimeZone`, `IanaTimeZoneError` and `ChartTimeZone::iana(identifier)`, backed by the time zone database bundled with `jiff 0.2.46`. No system zoneinfo or network access is used, and default builds do not compile or depend on `jiff`.

```toml
[dependencies]
klinegp = { version = "0.8.0", features = ["iana-timezone"] }
# or, for the computation kernel only:
# klinegp-core = { version = "0.8.0", features = ["iana-timezone"] }
```

```rust
use klinegp::{ChartConfig, ChartTimeZone, DisplayOptions};

let zone = ChartTimeZone::iana("America/New_York")?;
let options = DisplayOptions {
    show_timezone_suffix: true,
    ..DisplayOptions::default()
};
// 06:45Z = 01:45 local (UTC-5); 07:00Z = 03:00 local (UTC-4).
assert_eq!(zone.format_tooltip_time(1_710_053_100_000, options.show_timezone_suffix), "2024-03-10 01:45 UTC-5");
assert_eq!(zone.format_tooltip_time(1_710_054_000_000, options.show_timezone_suffix), "2024-03-10 03:00 UTC-4");
let config = ChartConfig {
    time_zone: zone.clone(),
    display: options,
    ..ChartConfig::single_pane()
};
// Runtime change; returns false when the zone is unchanged.
view.set_time_zone(zone, cx);
```

- `IanaTimeZone::new(identifier)` and `ChartTimeZone::iana(identifier)` validate the name and return `IanaTimeZoneError::UnknownIdentifier` for an empty or unknown identifier; `IanaTimeZone::identifier()` and `ChartTimeZone::identifier()` return the IANA name.
- Default labels are numeric offsets such as `UTC-5` or `UTC+5:30`, not ambiguous abbreviations such as EST/EDT. Override `TimeZoneResolver::label_at` on a custom resolver if abbreviations are required.
- `IanaTimeZone` truncates historical sub-minute offsets toward zero (only relevant to 19th-century local mean time) and falls back to UTC for timestamps outside the representable range; it never panics.
- The feature supplies IANA rules only. Custom calendars, trading sessions, local-time bar alignment and online tzdb updates are out of scope; `Bar.ts` remains UTC milliseconds.

In GPUI, set `ChartConfig.time_zone` at construction or call `view.set_time_zone(zone, cx)` at runtime; the TUI exposes `TuiApp::time_zone()` and `set_time_zone(zone)`. Both renderers resolve the zone per timestamp and neither adds an interactive time zone selector.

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
| `timezone` | `TimeZoneOffset` | Resolved local offset at this tick's timestamp under the chart time zone. |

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

- Time zones never change data: `Bar.ts` is always UTC milliseconds, and time zones affect only display text, crosshair bubbles, tooltips and `TimeLabelContext.timezone`. Bucketing, sorting and `Period` semantics stay UTC, and locale-specific date patterns are not supported.
- IANA/DST display requires the `iana-timezone` feature or a host `TimeZoneResolver`; default builds support fixed offsets only. Historical DST rules come from the bundled tzdb; system zoneinfo, online time zone databases, trading sessions and local-time bar alignment are not used. A DST fall-back repeats one local wall-clock hour, so two distinct UTC bars can show the same local label; crosshair positioning and data indexing still use UTC timestamps and series indices.
- Formatters replace display text only; they cannot change tick positions, scales, ranges, grid lines, the crosshair, hit testing, data or the viewport.
- While a marker detail card is visible, the OHLC tooltip is suppressed; the original `TooltipFormatter` returns after the card closes.
- `MAX_TOOLTIP_LINES` caps custom tooltip rows, and any blank or control-character row discards the whole custom result in favour of the built-in rows.
- `DisplayOptions.price_precision` is capped at `MAX_PRICE_PRECISION`; a forced precision cannot exceed 12 decimals, and `Log` axes cannot map prices at or below zero.

## Related

- [View API Reference](https://pengwow.github.io/KLineGP/guide/api-view.html) — grouped method tables for axis, display and formatter setters.
- [Configuration & Layout](https://pengwow.github.io/KLineGP/guide/api-config.html) — `ChartConfig` fields and the default pane layout.
- [Core Data Types](https://pengwow.github.io/KLineGP/guide/api-types.html) — field-level reference for `YAxis`, `DisplayOptions`, `ChartTimeZone`, `TimeZoneResolver`, `TimeZoneOffset` and formatter contexts.
- [Theming](https://pengwow.github.io/KLineGP/guide/theming.html) — theme tokens that colour axes, grid lines, tooltips and the crosshair.

---

Source: https://pengwow.github.io/KLineGP/guide/axes-and-formatting.html
