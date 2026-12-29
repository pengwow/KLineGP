# Indicators

KLineGP ships 27 built-in indicators and a compile-time Rust extension path for custom ones. Every indicator is an instance bound to a specific `PaneId`: it reads the current chart series, draws its outputs inside that pane, and owns its own legend entry, output visibility flags and parameter dialog. This page lists the built-in catalogue with defaults and outputs, then covers creating, managing, parameterizing and Y-axis-binding instances.

## Positioning

- `ChartConfig::default()` uses the four-pane analysis layout and binds five indicator instances: MA(20) and MA(60) on the main price pane (`PaneId(0)`), VOL on the volume pane, MACD(12, 26, 9) on the MACD pane, and RSI(6, 12, 24) on the RSI pane.
- `ChartConfig::single_pane()` starts with one pane and no indicators.
- Indicators are computed from the current chart series only. They do not span other symbols or periods; switch the series and every instance is rebuilt against the new data.
- Indicator instances are per chart view. The built-in set is fixed; custom indicators are registered in Rust per `KLineChartView` and created through the same view APIs.

## Core concepts

| Type | Role |
|---|---|
| `IndicatorKind` | Enum of the 27 built-in kinds. `IndicatorKind::ALL` lists all of them in table order; `default_params()` returns the default parameter array; `name()` returns the short display name (`MA`, `BOLL`, `MACD`, ...); `param_count()` and `param_labels_for(locale)` describe the parameters. |
| `IndicatorParams` | Ordered `f64` parameter array. |
| `IndicatorKey` | `{ kind: IndicatorKind, params: IndicatorParams }`. Build with `IndicatorKey::new(kind, params)` (not validated), `IndicatorKey::default_for(kind)`, or the shorthand constructors such as `IndicatorKey::ma(20)`, `IndicatorKey::macd(12, 26, 9)`, `IndicatorKey::rsi(&[6, 12, 24])`. `validate()` checks count, finiteness, integer constraints, ranges and relations; `display_name()` formats a label such as `MACD(12,26,9)`. |
| `IndicatorId` | `u32` identifier (`pub struct IndicatorId(pub u32)`) assigned by the view/`IndicatorSet`. |
| `IndicatorBinding` | Initial binding entry: `{ id, pane, key, y_axis_id }`, consumed at view construction. |
| `IndicatorSpec` | Instance identity: `Builtin(IndicatorKey)` or `Custom(CustomIndicatorKey)`. |
| `IndicatorSet` | The set held by the view: entries, output visibility and parameter keys. Read it with `view.indicators()` (`len`, `entries`, `entry(id)`, `spec(id)`, `builtin_key(id)`, `is_visible(id, output)`). |
| `Indicator` | Computation definition: `outputs()` (`OutputSpec` list), `warmup()`, `create_state()`, and a default `recompute_all()`. |
| `IndicatorState` | Incremental state machine: `step(&Bar, &mut [f64])`, optional `step_with_turnover`, and a constant-size `snapshot()`. |
| `OutputSpec` | One output: `id: OutputId`, `name`, `draw: OutputDraw`, `color: OutputColor`. |

`create_indicator(&IndicatorKey) -> Option<Box<dyn Indicator>>` builds a standalone built-in indicator from a valid key (invalid keys return `None`). The view APIs use the same validation internally, so an invalid key never creates or replaces an instance.

## Built-in indicators

The table lists all 27 kinds in `IndicatorKind::ALL` order. Default parameters are shown in `IndicatorKind::default_params()` order with the `param_labels_for` labels for that position; outputs are listed in output-index order.

| Kind | Name | Default parameters | Outputs (primitive) |
|---|---|---|---|
| `Ma` | MA | `[20]` (Period) | `MA` (Line) |
| `Ema` | EMA | `[20]` (Period) | `EMA` (Line) |
| `Vol` | VOL | `[]` | `VOL` (Histogram, Volume color) |
| `Macd` | MACD | `[12, 26, 9]` (Fast, Slow, Signal) | `DIF` (Line), `DEA` (Line), `MACD` (Histogram, Sign color) |
| `Boll` | BOLL | `[20, 2]` (Period, Multiplier) | `MID`, `UPPER`, `LOWER` (Line) |
| `Kdj` | KDJ | `[9, 3, 3]` (Period, K Smoothing, D Smoothing) | `K`, `D`, `J` (Line) |
| `Rsi` | RSI | `[6, 12, 24]` (Period 1, Period 2, Period 3) | `RSI6`, `RSI12`, `RSI24` (Line, names follow the parameters) |
| `Sma` | SMA | `[12, 2]` (Period, Weight) | `SMA` (Line) |
| `Bbi` | BBI | `[3, 6, 12, 24]` (Period 1, Period 2, Period 3, Period 4) | `BBI` (Line) |
| `Bias` | BIAS | `[6, 12, 24]` (Period 1, Period 2, Period 3) | `BIAS6`, `BIAS12`, `BIAS24` (Line, names follow the parameters) |
| `Brar` | BRAR | `[26]` (Period) | `BR`, `AR` (Line) |
| `Cci` | CCI | `[20]` (Period) | `CCI` (Line) |
| `Dmi` | DMI | `[14, 6]` (Period, ADX Period) | `PDI`, `MDI`, `ADX`, `ADXR` (Line) |
| `Cr` | CR | `[26, 10, 20, 40, 60]` (Period, MA1 Period, MA2 Period, MA3 Period, MA4 Period) | `CR`, `MA1`, `MA2`, `MA3`, `MA4` (Line) |
| `Psy` | PSY | `[12, 6]` (Period, MA Period) | `PSY`, `MAPSY` (Line) |
| `Dma` | DMA | `[10, 50, 10]` (Period 1, Period 2, MA Period) | `DMA`, `AMA` (Line) |
| `Trix` | TRIX | `[12, 9]` (Period, MA Period) | `TRIX`, `MATRIX` (Line) |
| `Obv` | OBV | `[30]` (MA Period) | `OBV`, `MAOBV` (Line) |
| `Vr` | VR | `[26, 6]` (Period, MA Period) | `VR`, `MAVR` (Line) |
| `Wr` | WR | `[6, 10, 14]` (Period 1, Period 2, Period 3) | `WR1`, `WR2`, `WR3` (Line) |
| `Mtm` | MTM | `[12, 6]` (Period, MA Period) | `MTM`, `MAMTM` (Line) |
| `Sar` | SAR | `[2, 2, 20]` (Start Factor, Acceleration Step, Max Factor) | `SAR` (Circle, Midpoint color) |
| `Ao` | AO | `[5, 34]` (Short Period, Long Period) | `AO` (Histogram, Rising color) |
| `Roc` | ROC | `[12, 6]` (Period, MA Period) | `ROC`, `MAROC` (Line) |
| `Pvt` | PVT | `[]` | `PVT` (Line) |
| `Emv` | EMV | `[14, 9]` (Period, MA Period) | `EMV`, `MAEMV` (Line) |
| `Avp` | AVP | `[]` | `AVP` (Line) |

Parameter rules enforced by `IndicatorKey::validate`:

- `Ma`, `Ema`: period is an integer in `1..=1000`. `Vol`: no parameters. `Pvt`, `Avp`: no parameters.
- `Macd`: all three parameters are integers in `1..=1000` and `fast < slow`.
- `Boll`: period is an integer in `2..=1000`, multiplier is a finite decimal in `0.1..=10.0`.
- `Kdj`, `Rsi`: three integers, each in `1..=1000`.
- `Sma`: period and weight are integers in `1..=1000`, and weight must not exceed the period.
- `Ao`: short and long periods are integers in `1..=1000`, and short must be less than long.
- `Sar`: three finite decimals in `0.01..=100.0`, and the start factor must not exceed the max factor.
- All remaining period-style parameters (`Bbi`, `Bias`, `Brar`, `Cci`, `Dmi`, `Cr`, `Psy`, `Dma`, `Trix`, `Obv`, `Vr`, `Wr`, `Mtm`, `Roc`, `Emv`) are integers in `1..=1000`.

Output draw primitives are `OutputDraw::Line` (polyline), `OutputDraw::Histogram` (bars from a zero baseline) and `OutputDraw::Circle` (one dot per finite value at the bar position). Colors are resolved by the display layer against the active theme:

- `OutputColor::Palette(i)` uses `theme.series_palette[i % 8]`.
- `OutputColor::Volume` uses `theme.volume_up` when the bar closes at or above its open, otherwise `theme.volume_down`.
- `OutputColor::Sign` uses `theme.up` when the value is `>= 0`, otherwise `theme.down`.
- `OutputColor::Midpoint` uses `theme.up` when the value is below the bar's `(high + low) / 2`, otherwise `theme.down`; the point is skipped when the bar is missing.
- `OutputColor::Rising` uses `theme.up` when the value is greater than the previous bar's raw output (a missing or non-finite previous value counts as negative infinity), otherwise `theme.down`; the first bar is therefore coloured as rising.

## Adding and managing instances in the view

| Method | Behavior |
|---|---|
| `create_indicator(pane, key, cx) -> Option<IndicatorId>` | Creates an instance on the pane's primary axis. Fails (returns `None`) for an invalid key or unknown pane, without modifying state. |
| `create_indicator_on_axis(pane, key, y_axis_id: Option<YAxisId>, cx) -> Option<IndicatorId>` | Same, bound to a specific Y axis; an unknown axis id is normalized to the primary axis. |
| `remove_indicator(id, cx) -> bool` | Removes the instance and its legend/auto-range binding. If a non-main pane has no indicators left, that pane is removed too (the main pane is always kept). |
| `create_indicator_pane(key, insert: PaneInsert, cx) -> Option<(PaneId, IndicatorId)>` | Validates the built-in key like `create_indicator`, then atomically creates a new indicator pane and its instance. `PaneInsert::After(pane)` inserts after an existing pane (an unknown target fails), `PaneInsert::End` appends to the layout. The new pane defaults to height ratio 0.16 with one right-side linear axis; the indicator immediately syncs against the current series and belongs to that new pane; failures change nothing. |
| `remove_pane(pane, cx) -> bool` | Removes a non-main pane together with its indicators; `false` for the main pane or an unknown id. Remaining pane ids are not renumbered, and the auto-remove rule for `remove_indicator` (a non-main pane left without indicators is removed too) is preserved. |
| `indicators() -> &IndicatorSet` | Reads the current entries, parameter keys, outputs and per-output visibility. |
| `toggle_indicator_output(id, output_index, cx) -> bool` | Flips one output's visibility; identical to clicking that output in the legend. |

```rust
let id = view
    .create_indicator(
        PaneId(1),
        IndicatorKey::default_for(IndicatorKind::Macd),
        cx,
    )
    .expect("valid key and existing pane");

// Toggle the visibility of output index 1 (DEA), then change the parameters.
view.toggle_indicator_output(id, 1, cx);
view.set_indicator_key(id, IndicatorKey::macd(8, 21, 5), cx);

// Removing the last indicator of a non-main pane also removes that pane.
view.remove_indicator(id, cx);
```

New instances sync against the current series immediately and all outputs start visible. `create_indicator` / `create_indicator_on_axis` leave selection, active drawing tool and viewport unchanged.

## Legend, outputs and parameters

- **Legend:** each pane shows the indicator short name (`MA(20)`, `MACD(12,26,9)`, `VOL`, ...) together with its outputs. Clicking an output entry toggles that output, which is equivalent to calling `toggle_indicator_output`; hidden outputs are skipped when drawing and when auto-scaling the pane's axis. When the crosshair is over the chart, each visible output appends its value at the hovered bar (for example `MA(20): 1203.45`, `DIF: 0.153`); values follow the bar and return to bare labels when the pointer leaves. Warm-up, missing, or out-of-range bars omit the value.
- **Parameter dialog:** `open_param_dialog(id, cx)` opens the dialog for a built-in or registered custom instance (returns `false` for an unknown id or a parameterless indicator such as `Vol`). `confirm_param_dialog(cx)` validates and applies the edited values (invalid values keep the dialog open and show the error); `cancel_param_dialog(cx)` closes it without changes; `param_dialog()` returns the current dialog state, or `None`.
- **Non-dialog parameter update:** `set_indicator_key(id, key, cx)` replaces the parameter key outside the dialog. It validates the new key, rebuilds the runtime, syncs against the current series, preserves existing output visibility (new outputs default to visible), and closes that instance's dialog if open. An invalid key or unknown id returns `false` and leaves the old instance untouched.

## Y-axis binding

`set_indicator_axis(id, y_axis_id: Option<YAxisId>, cx)` binds an instance to a Y axis of its pane. `None` means the pane's primary axis (the first configured axis, right-side linear by default); an unknown axis id is normalized to `None`. The binding only invalidates the scene cache and requests a repaint — it does not recompute indicator data. Multi-axis layout and custom axis configuration are described with the axis APIs in [View API Reference](https://pengwow.github.io/KLineGP/guide/api-view.html).

## Custom indicators

Custom indicators are plain Rust code compiled into the host crate and registered per view. No script, dynamic library or hot reload is involved.

- `IndicatorDefinition` supplies a stable `id()` (non-empty ASCII up to 128 bytes; `.`, `_`, `-`, `:` allowed), a display `name()`, `parameters() -> &'static [IndicatorParamSpec]`, and `build(&IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError>`.
- `IndicatorParamSpec::integer(label, default, min, max)` and `IndicatorParamSpec::decimal(label, default, min, max)` describe numeric parameters (inclusive range, finite metadata, default inside the range).
- `Indicator` provides `outputs()` (`OutputSpec` with `OutputDraw::Line` / `Step` / `Histogram` / `Circle` / `Band` and `OutputColor` semantics), `warmup()`, and `create_state()` (`IndicatorState` with `next(&IndicatorInput)` incremental update and optional `compute_batch` parallel support).
- `IndicatorRegistry` holds the definitions registered on a `KLineChartView`. `register_indicator(Arc<dyn IndicatorDefinition>)` validates metadata, builds the prototype with the default parameters and validates its outputs before storing anything; duplicates and invalid definitions are rejected.
- After registering, create instances with `create_registered_indicator(pane, CustomIndicatorKey::new(id, params), cx)` or `create_registered_indicator_on_axis(pane, key, y_axis_id, cx)`; both return `Result<IndicatorId, IndicatorBuildError>` and leave no partial instance on failure. Registered instances reuse legend output toggles, parameter dialogs and Y-axis binding exactly like built-ins. `set_registered_indicator_params(id, key, cx)` updates an existing custom instance's parameters (same definition only; other definitions, invalid parameters or unknown ids return an error and keep the old instance).
- `indicator_registry()` returns the current view's registry. Registration affects only that view and does not modify existing indicators, layout or scene.
- Beyond per-view `IndicatorRegistry`, a read-only `IndicatorCatalog` built with `IndicatorCatalogBuilder` can be shared across views via `view.set_indicator_catalog(Some(Arc<IndicatorCatalog>))` (local registry wins). `Step` adds step lines and `Band { other }` adds two-boundary band fill; `set_indicator_output_style` overrides per-output colour/width, and `view.indicator_snapshots()` captures serializable specs, axis bindings, visibility and styles (capture only, no restore API yet). See [Custom Indicators](https://pengwow.github.io/KLineGP/guide/custom-indicators.html).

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

The complete compilable example (definition, state, registration and window setup) lives in [`crates/klinegp-gpui/examples/custom_indicator.rs`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs).

## Limits

- Numeric parameters only; there are no string, boolean or enum parameters.
- Output drawing uses the `OutputSpec` primitives (Line, Step, Histogram, Circle, Band); `Band` fills between two `Line`/`Step` boundaries and there is no arbitrary custom drawing callback.
- Indicators read the current chart series only — no cross-symbol or cross-period computation and no extra data sources beyond the optional turnover sidecar.
- Custom indicators are compile-time Rust only: no scripts, DSL or Python, no dynamic libraries, no hot reload, no custom primitives, and no third-party serialization protocol.
- The built-in set is fixed at 27 kinds; custom kinds are addressed through `CustomIndicatorKey` and are not added to `IndicatorKind`.
- Indicator and output visibility live in memory. `view.indicator_snapshots()` captures them for host storage (capture only in this release; workspace persistence is deferred to a later version).

## Related

- [Getting Started](https://pengwow.github.io/KLineGP/guide/getting-started.html) — install the crate and open the first window.
- [Capabilities](https://pengwow.github.io/KLineGP/guide/capabilities.html) — the full public surface and known boundaries.
- [Overlays & Drawing](https://pengwow.github.io/KLineGP/guide/overlays.html) — the drawing layer that shares the panes and style model.
- [View API Reference](https://pengwow.github.io/KLineGP/guide/api-view.html) — grouped method tables for indicator management and Y axes.

---

Source: https://pengwow.github.io/KLineGP/guide/indicators.html
