# Examples & Recipes

This page indexes the runnable examples in the repository and collects short, copyable recipes for common host tasks. Examples live under `crates/klinegp-gpui/examples/` and are usually launched with `cargo run --release -p klinegp-gpui --example <name>` (drop `--release` for development debugging). They run entirely on deterministic synthetic data; none of them connects to a market feed or implements a trading terminal.

## Example index

| Example | What it shows | Common flags and notes |
|---|---|---|
| `basic_candles` | Real-window entry point with 100,000 synthetic one-minute bars. | Supports `--crosshair-demo`, `--p6-demo --showcase`, `--zoom-check`, `--frame-bench` (P8 real-window frame gate) and other modes. |
| `loader_demo` | Asynchronous `DataLoader` history loading, automatic paging and retry after failure. | `--delay-ms`, `--run-secs`, `--auto-retry`. |
| `realtime_feed` | Realtime tick pushes at 100 tick/s of synthetic data. | `--duration-secs`, `--ticks-per-sec`. |
| `p6_overlay_demo` | Overlay drawing and editing. | `basic_candles --p6-demo --showcase` is the showcase combination. |
| `custom_indicator` | Smallest compile-time custom indicator (`HighLowChannelDef` / `CHANNEL`, default window 20, range 2–240). | `cargo run -p klinegp-gpui --example custom_indicator`. |
| `p0_spike` | Self-contained early GPUI probe for 100,000 synthetic candles; it does not call the public library API and is not production code. | `--autodrive`, `--probes`. |
| `p7_bench` | Offline pure-core scene construction benchmark (P7). | `--json`, `--write-baseline`, `--baseline`. |
| `p8_scale_bench` | 1M-bar headless scene stress probe (not wired into CI gates). | `--json`, `--write-baseline`, optional `--baseline`. |
| `p10_fullview_bench` | 1M full-view frame-work benchmark (P10). | `--present-probe` requires the `p17-present-probe` feature. |
| `p17b_workloads` | Supplementary real-window workloads: zoom, realtime and wide. | `--workload` with `zoom`, `realtime` or `wide`. |
| `realtime_subscription` | Real-window `DataLoader::subscribe` flow after `set_loader` + `load_latest` with `RealtimeUpdate::Bar` pushes, `stop_realtime`, and `RealtimeStatusChanged` transitions printed via `subscribe_chart_events`. | `--run-secs`, `--interval-ms`; self-terminates after a few seconds. |
| `showcase_0_3` | Real-window tour of 0.3 host features: custom `Period` (`PeriodSpec`/`PeriodUnit`), tick subscription with `restart_realtime`/`stop_realtime`, `SymbolMeta` via `set_symbol_meta`, `create_overlay`/`remove_overlay`, `create_indicator_pane` plus pane height/maximize/remove, zoom/scroll switches, `push_bar`, and event tallies for `RealtimeStatusChanged`, `PanesChanged`, `ViewportAction`, `CandleBarClicked` and `PaneDividerDragged`. | Self-terminates after about five seconds and prints `[showcase-0.3]` logs; no network access. |
| `custom_extensions_0_4` | Two `KLineChartView`s sharing one `IndicatorCatalog`: per-output styles, `Step`/`Band` drawing, indicator snapshots, custom hotkey events, overlay batch filtering and big-number formatting. | `cargo run -p klinegp-gpui --example custom_extensions_0_4`; built-in synthetic data; focus a chart before pressing `b` / `Ctrl+C`. |

Note that the P8 regression gate runs the real-window `basic_candles --frame-bench` workload; `p8_scale_bench` is a separate 1M-bar headless scene stress probe and is not wired into the CI gates.

## Recipes

The snippets below are host-side sketches: `view` is a `KLineChartView` created with a `ChartConfig` inside a GPUI entity, `cx` is its context, and `loaded_series` / `tick` are illustrative variables. Signatures match the crate source; the complete data semantics are in [Data Integration](https://pengwow.github.io/KLineGP/guide/data-integration.html).

### 1. Empty series startup, data injection and ticks

```rust
let series = Series::new("DEMO", Period::Min1);
// Create the view from an empty Series; replace it when data arrives.
view.set_data(loaded_series, cx);
// Realtime tick: a valid update only marks the view dirty and never calls cx.notify();
// the host triggers the redraw after applying the tick.
let outcome = view.push_tick(tick)?;
cx.notify();
```

`Series::new("DEMO", Period::Min1)` creates an empty series, `set_data` swaps in the loaded series, and `tick` is a `Tick` value. `push_tick` returns `Result<TickOutcome, SeriesError>`; valid updates only mark the view dirty, so the host calls `cx.notify()` after applying the tick.

### 2. Saving and restoring overlays

```rust
let json = serialize_overlays(view.overlays()).expect("valid overlays");
let restored = deserialize_overlays(&json).expect("v2 envelope");
view.replace_overlays(restored, cx).expect("valid overlays");
```

`serialize_overlays` and `deserialize_overlays` come from the `overlay_store` facade (re-exported by the `klinegp` crate) and wrap the list in a versioned document with `OVERLAY_FORMAT_VERSION = 2`. `serialize_overlays` writes v2; `deserialize_overlays` accepts versions `1` and `2` (`1..=2`) and upgrades v1 data to v2 on the next save. `replace_overlays` validates the whole list before replacing it, so an invalid envelope or Overlay leaves the current chart state untouched.

### 3. Registering and creating a custom indicator

```rust
view.register_indicator(Arc::new(HighLowChannelDef))
    .expect("valid custom indicator definition");
let id = view
    .create_registered_indicator(
        PaneId(0),
        CustomIndicatorKey::new("example.high-low-channel", [20.0]),
        cx,
    )
    .expect("registered indicator");
```

`register_indicator` stores the definition on this view's registry and rejects duplicate ids or invalid metadata; `create_registered_indicator` builds an instance on the given pane and returns its `IndicatorId`. The `HighLowChannelDef` implementation is shown in [Custom Indicators](https://pengwow.github.io/KLineGP/guide/custom-indicators.html) and in `examples/custom_indicator.rs`.

### 4. Subscribing to chart events

```rust
let subscription = view.subscribe_chart_events(|event| {
    if let ChartEvent::VisibleRangeChanged { bar_count, .. } = event {
        println!("bars: {bar_count}");
    }
});
view.unsubscribe_chart_events(subscription);
```

`subscribe_chart_events` appends a callback and returns a `ChartEventSubscriptionId` that `unsubscribe_chart_events` accepts back. Callbacks run synchronously and must not mutate the view; see [Events](https://pengwow.github.io/KLineGP/guide/events.html) for all event variants and ordering.

### 5. Theme overrides and formatters

```rust
let overrides = ThemeOverrides {
    up: Some(Color { r: 0xF8, g: 0x51, b: 0x49, a: 0xFF }),
    ..ThemeOverrides::new()
};
view.set_theme_overrides(overrides, cx);
```

`ThemeOverrides` only carries the tokens you want to change; `..ThemeOverrides::new()` leaves every other token at the base theme. `set_theme_overrides` returns `false` when the value is equal. `set_tick_formatters` and `set_tooltip_formatter` accept `AxisTickFormatters` and `TooltipFormatter`; see [Axes & Formatting](https://pengwow.github.io/KLineGP/guide/axes-and-formatting.html) and [Theming](https://pengwow.github.io/KLineGP/guide/theming.html).

### 6. Exporting SVG, switching style and theme

```rust
let svg = view
    .export_svg(&SvgExportOptions::default())
    .expect("rendered scene");
std::fs::write("chart.svg", svg).expect("write svg");
view.set_chart_style(ChartStyle::CandleStroke, cx);
view.toggle_theme(cx);
```

`export_svg` turns the most recently painted scene into a standalone SVG string and returns `SvgExportError::NotRendered` before the first paint. `set_chart_style` switches the main-chart shape and `toggle_theme` flips between the dark and light base themes; neither rebuilds the entity or drops data.

## Limits

- Examples use deterministic synthetic data only; they are not a real-time market feed or a trading terminal.
- The benchmark examples serve repository-local regression gates, not cross-library comparisons.
- Only real-window examples and the P8/P10 gates require an available desktop session (and fixed-machine baselines); `p7_bench` and `p8_scale_bench` are headless and need no desktop session.

## Related

- [Getting Started](https://pengwow.github.io/KLineGP/guide/getting-started.html) — install the crate and open a first window.
- [Data Integration](https://pengwow.github.io/KLineGP/guide/data-integration.html) — full `Series`, `DataLoader` and `Tick` semantics.
- [Custom Indicators](https://pengwow.github.io/KLineGP/guide/custom-indicators.html) — the `HighLowChannelDef` definition in full.
- [Overlays & Drawing](https://pengwow.github.io/KLineGP/guide/overlays.html) — overlay creation, editing and persistence.
- [Theming](https://pengwow.github.io/KLineGP/guide/theming.html) — theme tokens and overrides.
- [Events](https://pengwow.github.io/KLineGP/guide/events.html) — event subscription and variants.
- [View API Reference](https://pengwow.github.io/KLineGP/guide/api-view.html) — method list and return types.

---

Source: https://pengwow.github.io/KLineGP/guide/examples.html
