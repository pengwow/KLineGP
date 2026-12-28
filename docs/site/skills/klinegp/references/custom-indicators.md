# Custom Indicators

Custom indicators extend the fixed set of built-in indicators with plain Rust code compiled into the host crate. A definition implements `IndicatorDefinition`, supplies numeric parameter metadata and builds an incremental `Indicator`. The host registers the definition on a specific `KLineChartView`, creates instances from it, and can later replace an instance's parameters without rebuilding the view.

This page describes the extension contract, walks through the `HighLowChannelDef` example, and lists the view APIs and limits. Built-in indicator behaviour is covered in [Indicators](https://pengwow.github.io/KLineGP/guide/indicators.html).

## Positioning

- Custom indicators are compiled into the host's own Rust crate at compile time. There is no script, dynamic library, hot reload or runtime registration protocol.
- The registry belongs to a single `KLineChartView` instance, not to a global table. Registering a definition on one chart does not make it visible to another view.
- The first version supports numeric parameters only and reuses the existing output primitives (line, histogram and circle) together with the existing theme colour semantics.
- Registered instances behave like built-in instances: they join the pane legend, take part in axis auto-ranging, open the shared parameter dialog and bind to Y axes through the same view methods.

## Interfaces

### IndicatorDefinition

`IndicatorDefinition` is the compile-time description of one custom indicator. Its `id` is the stable identity stored in `IndicatorSpec`; its `name` is the base display name shown in the legend and parameter dialog, without the automatic parameter suffix.

| Method | Contract |
|---|---|
| `id(&self) -> &str` | Stable definition id. It must be a non-empty ASCII identifier of at most 128 bytes; `.`, `_`, `-` and `:` are allowed, for example `example.high-low-channel`. |
| `name(&self) -> &str` | Non-empty base display name. Parameter values are appended by the registry (`NAME(p1,p2)`), so the name must not include them. |
| `parameters(&self) -> &'static [IndicatorParamSpec]` | Numeric parameter metadata in instance order. The default implementation returns an empty slice. |
| `build(&self, params: &IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError>` | Builds one computation instance from already validated parameters. Return `IndicatorBuildError::Invalid` when the factory rejects the values. |

### Indicator

`Indicator` describes the outputs and creates the incremental state machine that computes them. The trait is `Send + Sync` and is shared by built-in and custom indicators.

| Method | Contract |
|---|---|
| `outputs(&self) -> &[OutputSpec]` | At least one output. `OutputId` values must start at 0 and be consecutive; output names must be non-empty and unique. |
| `warmup(&self) -> usize` | The first `warmup` bars (`0..warmup`) report missing values for every output. |
| `create_state(&self) -> Box<dyn IndicatorState>` | Creates an incremental state that starts from empty and advances one bar at a time. |
| `recompute_all(&self, series: &Series) -> Vec<Vec<f64>>` | Full reference result in output-major order. The default implementation replays the same incremental `step_with_turnover` and forming `snapshot` from a fresh state; override it only when you want an independent mathematical reference to cross-check against. |

### IndicatorState

`IndicatorState` is the incremental computation unit. The view advances it once per bar and uses a snapshot to recompute the forming bar without mutating committed state.

| Method | Contract |
|---|---|
| `step(&mut self, bar: &Bar, out: &mut [f64])` | Advances one bar. `out.len()` equals the number of outputs; write `f64::NAN` for a missing value. |
| `step_with_turnover(&mut self, bar: &Bar, turnover: Option<f64>, out: &mut [f64])` | Advances one bar with the optional known turnover sidecar value for that bar. The default implementation delegates to `step`, so turnover-agnostic indicators need not override it. |
| `snapshot(&self) -> Box<dyn IndicatorState>` | Constant-size copy of the state used to recompute a forming bar. It must not copy historical output arrays. |

### Outputs and colours

`OutputSpec` is one output declaration: `{ id: OutputId, name, draw: OutputDraw, color: OutputColor }`. `OutputId` is the zero-based index into `outputs()`.

- `OutputDraw::Line` draws a polyline through finite values.
- `OutputDraw::Histogram` draws bars measured from a zero baseline.
- `OutputDraw::Circle` draws one dot at the bar position for each finite value.

`OutputColor` is resolved against the active theme by the display layer:

| Value | Resolved colour semantic |
|---|---|
| `OutputColor::Palette(u8)` | Uses `theme.series_palette[index % 8]`. |
| `OutputColor::Volume` | Uses `theme.volume_up` when the bar closes at or above its open, otherwise `theme.volume_down`. |
| `OutputColor::Sign` | Uses `theme.up` when the value is `>= 0`, otherwise `theme.down`. |
| `OutputColor::Midpoint` | Uses `theme.up` when the value is below the bar's `(high + low) / 2`, otherwise `theme.down`; the point is skipped when the bar is missing. |
| `OutputColor::Rising` | Uses `theme.up` when the value is greater than the previous bar's raw output (missing or non-finite counts as negative infinity), otherwise `theme.down`. |

### Parameters

`IndicatorParamSpec` describes one numeric parameter. Its field table is shared by the parameter dialog and by validation:

| Field | Type | Meaning |
|---|---|---|
| `label` | `&'static str` | Field label in the parameter dialog. It must not be blank. |
| `default` | `f64` | Value used for new instances and when registering the definition prototype. |
| `min` | `f64` | Inclusive lower bound. |
| `max` | `f64` | Inclusive upper bound. |
| `integer` | `bool` | Whether values and metadata must be integers. |

Construct a specification with `IndicatorParamSpec::new(label, default, min, max, integer)`, `IndicatorParamSpec::integer(label, default, min, max)` or `IndicatorParamSpec::decimal(label, default, min, max)`.

- Registration validates the metadata: the label is non-blank, all bounds and the default are finite, `min <= max`, the default lies inside the inclusive range, and integer parameters carry integer metadata.
- Creating or updating an instance validates every value: it must be finite, must be an integer when required, and must fall inside the inclusive range.

### Identity, registry and errors

| Type | Role |
|---|---|
| `CustomIndicatorKey` | Instance key `{ definition: IndicatorDefId, params: IndicatorParams }`, built with `CustomIndicatorKey::new(def_id, params)`. |
| `IndicatorSpec` | Instance identity: `Builtin(IndicatorKey)` or `Custom(CustomIndicatorKey)`. |
| `IndicatorDefId` | Validated definition id; `is_valid()` checks the ASCII identifier rules. |
| `IndicatorRegistry` | Per-view definition table with `new`, `len`, `is_empty`, `definition`, `register`, and `build`. Built-ins are not listed. |
| `IndicatorDefinitionError` | Registration failure: `Invalid` metadata or `Duplicate` definition id. Nothing is stored when registration fails. |
| `IndicatorBuildError` | Instance creation or reconfiguration failure: `UnknownDefinition` or `Invalid` parameters. |

## Implementing a definition

The compilable example in [`crates/klinegp-gpui/examples/custom_indicator.rs`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs) builds a rolling high/low channel. Its shape is the recommended template for any custom indicator:

- The definition struct `HighLowChannelDef` returns id `example.high-low-channel` and display name `CHANNEL`.
- It declares one integer parameter, `Window`, with default `20` and inclusive range `2..=240`.
- The repository example uses the localized label `"窗口"`; the code block below uses `"Window"` so the code stays identical across languages. The label is a compile-time `&'static str` and is displayed verbatim.
- The computation `HighLowChannel` declares three outputs: `UPPER` (`Line`, `Palette(0)`), `LOWER` (`Line`, `Palette(1)`) and `MID` (`Circle`, `Palette(2)`).
- `warmup()` returns `period - 1`, so the first `period - 1` bars report missing values while the window fills.
- The state keeps a `VecDeque` of `(high, low)` pairs capped at the window length, and writes `UPPER`, `LOWER` and their midpoint once the window is full.
- `snapshot()` clones the constant-size state (the window plus its length), and `recompute_all` is left at the default implementation.

```rust
use std::collections::VecDeque;

use klinegp_core::{
    Bar, Indicator, IndicatorBuildError, IndicatorDefinition, IndicatorParamSpec,
    IndicatorParams, IndicatorState, OutputColor, OutputDraw, OutputId,
    OutputSpec,
};

const DEF_ID: &str = "example.high-low-channel";
const PARAMS: [IndicatorParamSpec; 1] =
    [IndicatorParamSpec::integer("Window", 20.0, 2.0, 240.0)];

struct HighLowChannel {
    period: usize,
    outputs: Vec<OutputSpec>,
}

impl HighLowChannel {
    fn new(period: usize) -> Self {
        let outputs = vec![
            OutputSpec {
                id: OutputId(0),
                name: "UPPER".into(),
                draw: OutputDraw::Line,
                color: OutputColor::Palette(0),
            },
            OutputSpec {
                id: OutputId(1),
                name: "LOWER".into(),
                draw: OutputDraw::Line,
                color: OutputColor::Palette(1),
            },
            OutputSpec {
                id: OutputId(2),
                name: "MID".into(),
                draw: OutputDraw::Circle,
                color: OutputColor::Palette(2),
            },
        ];
        Self { period, outputs }
    }
}

struct HighLowState {
    period: usize,
    window: VecDeque<(f64, f64)>,
}

impl Indicator for HighLowChannel {
    fn outputs(&self) -> &[OutputSpec] {
        &self.outputs
    }

    fn warmup(&self) -> usize {
        self.period - 1
    }

    fn create_state(&self) -> Box<dyn IndicatorState> {
        Box::new(HighLowState {
            period: self.period,
            window: VecDeque::with_capacity(self.period),
        })
    }
}

impl IndicatorState for HighLowState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        self.window.push_back((bar.high, bar.low));
        if self.window.len() > self.period {
            self.window.pop_front();
        }
        if self.window.len() < self.period {
            out.fill(f64::NAN);
            return;
        }
        let upper = self
            .window
            .iter()
            .map(|(high, _)| *high)
            .fold(f64::NEG_INFINITY, f64::max);
        let lower = self
            .window
            .iter()
            .map(|(_, low)| *low)
            .fold(f64::INFINITY, f64::min);
        out[0] = upper;
        out[1] = lower;
        out[2] = (upper + lower) / 2.0;
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(Self {
            period: self.period,
            window: self.window.clone(),
        })
    }
}

struct HighLowChannelDef;

impl IndicatorDefinition for HighLowChannelDef {
    fn id(&self) -> &str {
        DEF_ID
    }

    fn name(&self) -> &str {
        "CHANNEL"
    }

    fn parameters(&self) -> &'static [IndicatorParamSpec] {
        &PARAMS
    }

    fn build(&self, params: &IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError> {
        let period = match params.as_slice() {
            [period] => *period,
            _ => return Err(IndicatorBuildError::invalid("expected one period")),
        };
        if !period.is_finite() || period.fract() != 0.0 || !(2.0..=240.0).contains(&period) {
            return Err(IndicatorBuildError::invalid(
                "period must be an integer between 2 and 240",
            ));
        }
        Ok(Box::new(HighLowChannel::new(period as usize)))
    }
}
```

## Registering, creating and updating

| View method | Behaviour |
|---|---|
| `register_indicator(Arc<dyn IndicatorDefinition>)` | Registers the definition on this view's registry. Duplicate ids, invalid metadata, rejected default parameters or a failing default build return `IndicatorDefinitionError` and write nothing. Registration only makes the definition available for later creation; it does not touch existing indicators, layout or the scene. |
| `create_registered_indicator(pane, key, cx)` | Creates an instance on the pane's primary axis and returns `Result<IndicatorId, IndicatorBuildError>`. Unknown definitions, invalid parameters, unknown panes and exhausted ids return an error without leaving a partial instance. |
| `create_registered_indicator_on_axis(pane, key, y_axis_id: Option<YAxisId>, cx)` | Same as above, bound to a specific Y axis (`Some` id binds to that axis; `None` or an unknown axis id is normalized to the primary axis, matching built-in indicator creation). |
| `create_registered_indicator_pane(key, insert: PaneInsert, cx)` | Atomically creates a new indicator pane plus its registered instance and returns `Result<(PaneId, IndicatorId), IndicatorBuildError>`. An unknown definition or invalid parameters keep their original `IndicatorBuildError` (`UnknownDefinition` or `Invalid`); an unknown `PaneInsert::After` target or exhausted pane/indicator ids return `Invalid`. Failures leave no partial pane or instance, and success syncs the indicator against the current series immediately. |
| `set_registered_indicator_params(id, key, cx)` | Replaces an existing custom instance's parameters and returns `Result<bool, IndicatorBuildError>`. Only the same definition is accepted; identical parameters return `Ok(false)`. |
| `indicator_registry()` | Returns a reference to the view's `IndicatorRegistry`, so the host can inspect `len`, `is_empty` and registered definitions. |

- On success `set_registered_indicator_params` rebuilds the runtime from the current series, resets the incremental state, preserves the pane, axis binding and output visibility, closes that instance's parameter dialog and requests a repaint. Invalid parameters, a different definition id or an unknown indicator return an error and leave the old instance untouched.
- Registered instances reuse the built-in legend, output toggles, parameter dialog entry and Y-axis binding. On dialog confirmation the edited values are handed to the registry, which validates them against the `IndicatorParamSpec` metadata (finiteness, integer constraint and range); on failure the dialog stays open and shows the error while the old instance remains unchanged.
- The registry only affects the current view; other views keep their own definitions and instances.

```rust
use std::sync::Arc;

use klinegp_core::{CustomIndicatorKey, PaneId};

let indicator_id = chart.update(cx, |view, cx| {
    // The registry belongs to this view; registering the same id twice is an error.
    view.register_indicator(Arc::new(HighLowChannelDef))
        .expect("valid custom indicator definition");

    let id = view
        .create_registered_indicator(
            PaneId(0),
            CustomIndicatorKey::new("example.high-low-channel", [20.0]),
            cx,
        )
        .expect("registered definition and valid parameters");

    // Update the parameters outside the dialog; only the same definition is accepted.
    let changed = view
        .set_registered_indicator_params(
            id,
            CustomIndicatorKey::new("example.high-low-channel", [40.0]),
            cx,
        )
        .expect("same definition with valid parameters");
    assert!(changed);

    assert_eq!(view.indicator_registry().len(), 1);
    id
});
```

## Limits

- Numeric parameters only; there are no string, boolean or enum parameter types.
- Outputs are limited to `OutputDraw::Line`, `OutputDraw::Histogram` and `OutputDraw::Circle` with the existing `OutputColor` semantics. Custom drawing primitives are not supported.
- Indicators read the current chart series only. Cross-symbol or cross-period computation is not available, and the optional turnover sidecar is the only extra input.
- Custom indicators are compile-time Rust only: no scripting language, DSL or Python, no dynamic libraries, no hot reload, no custom graphics primitives and no third-party serialization protocol.
- The registry is isolated per `KLineChartView`. There is no shared global registry, and views are not synchronized with each other.
- Custom indicators are not persisted. Indicator layouts, parameters and visibility remain in memory and are the host's responsibility to store.

## Related

- [Indicators](https://pengwow.github.io/KLineGP/guide/indicators.html) — the 27 built-in indicators, legends, output toggles and parameter dialogs.
- [View API Reference](https://pengwow.github.io/KLineGP/guide/api-view.html) — grouped method tables for indicator management and Y-axis binding.
- [Getting Started](https://pengwow.github.io/KLineGP/guide/getting-started.html) — install the crates and run the `custom_indicator` example.

---

Source: https://pengwow.github.io/KLineGP/guide/custom-indicators.html
