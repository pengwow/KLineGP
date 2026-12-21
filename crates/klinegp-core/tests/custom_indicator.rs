//! Rust 自定义指标：定义注册、参数校验、默认增量重放与弹窗协议集成测试。

use std::collections::VecDeque;
use std::ops::Range;
use std::sync::Arc;

use klinegp_core::indicator::{
    DialogKeyOutcome, Indicator, IndicatorBuildError, IndicatorDefId, IndicatorDefinition,
    IndicatorDefinitionError, IndicatorId, IndicatorParamSpec, IndicatorParams, IndicatorRegistry,
    IndicatorRuntime, IndicatorSpec, IndicatorState, OutputColor, OutputDraw, OutputId, OutputSpec,
    ParamDialog, SyncStats,
};
use klinegp_core::{Bar, Key, Locale, Period, Series, Tick, TickOutcome};

const DEF_ID: &str = "acme.window-range";
const STEP: i64 = 60_000;
const BASE_TS: i64 = 1_704_067_200_000;

const WINDOW_PARAMS: [IndicatorParamSpec; 1] = [IndicatorParamSpec::integer("周期", 3.0, 1.0, 8.0)];

fn outputs() -> Vec<OutputSpec> {
    vec![
        OutputSpec {
            id: OutputId(0),
            name: "RANGE".into(),
            draw: OutputDraw::Line,
            color: OutputColor::Palette(0),
        },
        OutputSpec {
            id: OutputId(1),
            name: "BIAS".into(),
            draw: OutputDraw::Histogram,
            color: OutputColor::Sign,
        },
        OutputSpec {
            id: OutputId(2),
            name: "MID".into(),
            draw: OutputDraw::Circle,
            color: OutputColor::Palette(1),
        },
    ]
}

/// 最近 n 根 close 的振幅、相对中价偏差与中价；用来覆盖三种既有输出绘制类型。
struct WindowRange {
    period: usize,
    outputs: Vec<OutputSpec>,
}

impl WindowRange {
    fn new(period: usize) -> Self {
        assert!(period > 0);
        Self {
            period,
            outputs: outputs(),
        }
    }
}

struct WindowRangeState {
    period: usize,
    closes: VecDeque<f64>,
}

impl Indicator for WindowRange {
    fn outputs(&self) -> &[OutputSpec] {
        &self.outputs
    }

    fn warmup(&self) -> usize {
        self.period - 1
    }

    fn create_state(&self) -> Box<dyn IndicatorState> {
        Box::new(WindowRangeState {
            period: self.period,
            closes: VecDeque::with_capacity(self.period),
        })
    }
}

impl IndicatorState for WindowRangeState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        self.closes.push_back(bar.close);
        if self.closes.len() > self.period {
            self.closes.pop_front();
        }
        if self.closes.len() < self.period {
            out.fill(f64::NAN);
            return;
        }
        let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
        for close in &self.closes {
            low = low.min(*close);
            high = high.max(*close);
        }
        let mid = (low + high) / 2.0;
        out[0] = high - low;
        out[1] = bar.close - mid;
        out[2] = mid;
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(Self {
            period: self.period,
            closes: self.closes.clone(),
        })
    }
}

struct StaticDef {
    id: &'static str,
    name: &'static str,
    specs: &'static [IndicatorParamSpec],
    always_fail: bool,
    reject_period: Option<f64>,
}

impl StaticDef {
    fn window() -> Self {
        Self {
            id: DEF_ID,
            name: "WINDOW",
            specs: &WINDOW_PARAMS,
            always_fail: false,
            reject_period: None,
        }
    }

    fn plain(id: &'static str, name: &'static str, specs: &'static [IndicatorParamSpec]) -> Self {
        Self {
            id,
            name,
            specs,
            always_fail: false,
            reject_period: None,
        }
    }

    fn failing(id: &'static str) -> Self {
        Self {
            id,
            name: "FAIL",
            specs: &[],
            always_fail: true,
            reject_period: None,
        }
    }
}

impl IndicatorDefinition for StaticDef {
    fn id(&self) -> &str {
        self.id
    }

    fn name(&self) -> &str {
        self.name
    }

    fn parameters(&self) -> &'static [IndicatorParamSpec] {
        self.specs
    }

    fn build(&self, params: &IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError> {
        if self.always_fail {
            return Err(IndicatorBuildError::invalid(
                "factory rejected these parameters",
            ));
        }
        let period = if self.specs.is_empty() {
            3.0
        } else {
            params
                .as_slice()
                .first()
                .copied()
                .ok_or_else(|| IndicatorBuildError::invalid("missing period"))?
        };
        if !period.is_finite() || period.fract() != 0.0 || !(1.0..=8.0).contains(&period) {
            return Err(IndicatorBuildError::invalid(
                "period must be an integer in 1..=8",
            ));
        }
        if self
            .reject_period
            .is_some_and(|rejected| (rejected - period).abs() < f64::EPSILON)
        {
            return Err(IndicatorBuildError::invalid("period 5 is not supported"));
        }
        Ok(Box::new(WindowRange::new(period as usize)))
    }
}

fn registry_with_window() -> IndicatorRegistry {
    let mut registry = IndicatorRegistry::new();
    registry
        .register(Arc::new(StaticDef::window()))
        .expect("valid test definition");
    registry
}

fn bar_at(index: i64) -> Bar {
    let close = 100.0 + (index.rem_euclid(17) as f64 - 8.0) * 0.25 + index as f64 * 0.03;
    let open = close - if index.rem_euclid(2) == 0 { 0.2 } else { -0.15 };
    Bar {
        ts: BASE_TS + index * STEP,
        open,
        high: open.max(close) + 0.4 + index.rem_euclid(3) as f64 * 0.1,
        low: open.min(close) - 0.35 - index.rem_euclid(5) as f64 * 0.05,
        close,
        volume: 1_000.0 + index.rem_euclid(7) as f64 * 25.0,
    }
}

fn bars(range: Range<i64>) -> Vec<Bar> {
    range.map(bar_at).collect()
}

fn series_of(range: Range<i64>) -> Series {
    Series::from_closed("CUSTOM", Period::Min1, bars(range)).expect("valid fixture bars")
}

fn assert_same_values(actual: &[f64], expected: &[f64], context: &str) {
    assert_eq!(actual.len(), expected.len(), "{context}: output length");
    for (index, (actual, expected)) in actual.iter().zip(expected).enumerate() {
        if expected.is_nan() {
            assert!(actual.is_nan(), "{context}: index {index} should be NaN");
        } else {
            assert_eq!(
                actual.to_bits(),
                expected.to_bits(),
                "{context}: index {index} differs ({actual} vs {expected})"
            );
        }
    }
}

fn assert_runtime_matches_default_recompute(
    registry: &IndicatorRegistry,
    key: &klinegp_core::CustomIndicatorKey,
    runtime: &IndicatorRuntime,
    series: &Series,
    context: &str,
) {
    let definition = registry
        .definition(&key.definition)
        .expect("registered definition");
    let expected = definition
        .build(&key.params)
        .expect("valid indicator build")
        .recompute_all(series);
    assert_eq!(
        expected.len(),
        runtime.outputs().len(),
        "{context}: output count"
    );
    assert_eq!(runtime.len(), series.len(), "{context}: runtime length");
    for (output, expected) in expected.iter().enumerate() {
        assert_same_values(
            runtime.values(output).expect("valid output index"),
            expected,
            &format!("{context}: output {output}"),
        );
    }
}

#[test]
fn registry_validates_metadata_and_default_build_before_registering() {
    let mut registry = IndicatorRegistry::new();
    assert!(registry.is_empty());
    assert_eq!(registry.len(), 0);
    registry
        .register(Arc::new(StaticDef::window()))
        .expect("valid definition");
    assert_eq!(registry.len(), 1);
    assert!(!registry.is_empty());
    let stored = registry
        .definition(&IndicatorDefId::from(DEF_ID))
        .expect("stored definition");
    assert_eq!(stored.name(), "WINDOW");
    assert_eq!(stored.parameters(), &WINDOW_PARAMS);

    assert_eq!(
        registry
            .register(Arc::new(StaticDef::window()))
            .unwrap_err(),
        IndicatorDefinitionError::Duplicate(IndicatorDefId::from(DEF_ID))
    );

    let invalid_id = StaticDef::plain("bad id", "BAD", &[]);
    assert!(matches!(
        registry.register(Arc::new(invalid_id)).unwrap_err(),
        IndicatorDefinitionError::Invalid(message) if message.contains("definition id")
    ));
    let empty_name = StaticDef::plain("acme.empty-name", "", &[]);
    assert!(matches!(
        registry.register(Arc::new(empty_name)).unwrap_err(),
        IndicatorDefinitionError::Invalid(message) if message.contains("name")
    ));

    static BAD_DEFAULT: [IndicatorParamSpec; 1] =
        [IndicatorParamSpec::integer("周期", 0.0, 1.0, 8.0)];
    let bad_default = StaticDef::plain("acme.bad-default", "BAD", &BAD_DEFAULT);
    assert!(matches!(
        registry.register(Arc::new(bad_default)).unwrap_err(),
        IndicatorDefinitionError::Invalid(message) if message.contains("default")
    ));
    static BAD_INTEGER: [IndicatorParamSpec; 1] =
        [IndicatorParamSpec::integer("周期", 2.5, 1.0, 8.0)];
    let bad_integer = StaticDef::plain("acme.bad-integer", "BAD", &BAD_INTEGER);
    assert!(matches!(
        registry.register(Arc::new(bad_integer)).unwrap_err(),
        IndicatorDefinitionError::Invalid(message) if message.contains("non-integer")
    ));
    static EMPTY_LABEL: [IndicatorParamSpec; 1] = [IndicatorParamSpec::decimal(" ", 1.0, 0.0, 2.0)];
    let empty_label = StaticDef::plain("acme.empty-label", "BAD", &EMPTY_LABEL);
    assert!(matches!(
        registry.register(Arc::new(empty_label)).unwrap_err(),
        IndicatorDefinitionError::Invalid(message) if message.contains("label")
    ));

    let failing = StaticDef::failing("acme.failing");
    assert!(matches!(
        registry.register(Arc::new(failing)).unwrap_err(),
        IndicatorDefinitionError::Invalid(message) if message.contains("default build failed")
    ));
    assert_eq!(
        registry.len(),
        1,
        "failed registrations must leave the registry untouched"
    );

    let valid_zero_param = StaticDef::plain("acme.constant", "CONSTANT", &[]);
    registry
        .register(Arc::new(valid_zero_param))
        .expect("zero parameters are valid");
    let constant = registry
        .build(&klinegp_core::CustomIndicatorKey::new("acme.constant", []))
        .expect("zero-parameter build");
    assert_eq!(constant.display_name(), "CONSTANT");
}

#[test]
fn registry_build_rejects_unknown_definition_bad_parameters_and_factory_errors() {
    let registry = registry_with_window();
    assert!(
        IndicatorDefId::from("a").is_valid(),
        "single-character ASCII ids are allowed"
    );
    assert!(!IndicatorDefId::from("").is_valid());
    assert!(!IndicatorDefId::from("bad id").is_valid());
    assert!(!IndicatorDefId::from("x".repeat(129)).is_valid());

    match registry.build(&klinegp_core::CustomIndicatorKey::new(
        "acme.missing",
        [3.0],
    )) {
        Err(IndicatorBuildError::UnknownDefinition(id)) => assert_eq!(id.as_str(), "acme.missing"),
        Ok(_) => panic!("unknown definition unexpectedly built"),
        Err(other) => panic!("unexpected error: {other}"),
    }

    let invalid_cases: Vec<(Vec<f64>, &str)> = vec![
        (vec![], "expected 1 parameters"),
        (vec![3.0, 4.0], "expected 1 parameters"),
        (vec![f64::NAN], "finite"),
        (vec![f64::INFINITY], "finite"),
        (vec![2.5], "integer"),
        (vec![0.0], "out of range"),
        (vec![9.0], "out of range"),
    ];
    for (params, needle) in invalid_cases {
        let key = klinegp_core::CustomIndicatorKey::new(DEF_ID, params.clone());
        match registry.build(&key) {
            Err(IndicatorBuildError::Invalid(message)) => {
                assert!(message.contains(needle), "{params:?}: {message}");
            }
            Ok(_) => panic!("invalid parameters {params:?} unexpectedly built"),
            Err(other) => panic!("unexpected error for {params:?}: {other}"),
        }
    }
    let low = registry
        .build(&klinegp_core::CustomIndicatorKey::new(DEF_ID, [1.0]))
        .expect("inclusive lower bound");
    assert_eq!(low.warmup(), 0);
    let high = registry
        .build(&klinegp_core::CustomIndicatorKey::new(DEF_ID, [8.0]))
        .expect("inclusive upper bound");
    assert_eq!(high.warmup(), 7);

    let mut rejecting = registry_with_window();
    rejecting
        .register(Arc::new(StaticDef {
            id: "acme.reject-five",
            name: "REJECT",
            specs: &WINDOW_PARAMS,
            always_fail: false,
            reject_period: Some(5.0),
        }))
        .expect("default parameter 3 is accepted");
    for params in [[3.0], [5.0]] {
        match rejecting.build(&klinegp_core::CustomIndicatorKey::new(
            "acme.reject-five",
            params,
        )) {
            Ok(_) => assert_eq!(params[0], 3.0),
            Err(IndicatorBuildError::Invalid(message)) => {
                assert_eq!(params[0], 5.0);
                assert!(message.contains("period 5 is not supported"));
            }
            Err(other) => panic!("unexpected error: {other}"),
        }
    }
}

#[test]
fn registered_runtime_uses_default_recompute_and_survives_forming_and_rebuild() {
    let registry = registry_with_window();
    let key = klinegp_core::CustomIndicatorKey::new(DEF_ID, [3.0]);
    let mut runtime = registry.build(&key).expect("valid runtime");
    assert_eq!(runtime.spec(), &IndicatorSpec::Custom(key.clone()));
    assert!(runtime.builtin_key().is_none());
    assert_eq!(runtime.display_name(), "WINDOW(3)");
    assert_eq!(runtime.warmup(), 2);
    assert_eq!(runtime.outputs().len(), 3);
    assert_eq!(runtime.outputs()[0].draw, OutputDraw::Line);
    assert_eq!(runtime.outputs()[1].draw, OutputDraw::Histogram);
    assert_eq!(runtime.outputs()[2].draw, OutputDraw::Circle);

    let mut series = series_of(0..20);
    assert_eq!(
        runtime.sync(&series),
        SyncStats {
            appended_closed: 20,
            forming_recomputed: false,
            rebuilt: false,
        }
    );
    assert_runtime_matches_default_recompute(&registry, &key, &runtime, &series, "closed");
    let range = runtime.values(0).expect("range output");
    assert!(range[0].is_nan() && range[1].is_nan());
    assert!(range[2..].iter().all(|value| value.is_finite()));
    let closes: Vec<f64> = series.closed()[0..3].iter().map(|bar| bar.close).collect();
    let low = closes.iter().copied().fold(f64::INFINITY, f64::min);
    let high = closes.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    assert_eq!(range[2], high - low);
    assert_eq!(runtime.values(2).unwrap()[2], (low + high) / 2.0);

    let tick = Tick {
        ts: bar_at(20).ts,
        price: bar_at(20).close,
        volume_delta: 20.0,
    };
    assert_eq!(series.apply_tick(tick), Ok(TickOutcome::StartedForming));
    let committed_before = runtime.values(0).unwrap()[..20].to_vec();
    assert_eq!(
        runtime.sync(&series),
        SyncStats {
            appended_closed: 0,
            forming_recomputed: true,
            rebuilt: false,
        }
    );
    assert_eq!(runtime.len(), 21);
    assert_eq!(runtime.closed_len(), 20);
    assert!(runtime.has_forming());
    assert_same_values(
        &runtime.values(0).unwrap()[..20],
        &committed_before,
        "forming sync preserves committed prefix",
    );
    assert_runtime_matches_default_recompute(&registry, &key, &runtime, &series, "forming");

    let forming_before = runtime.values(0).unwrap()[20];
    assert_eq!(
        series.apply_tick(Tick {
            ts: tick.ts,
            price: tick.price + 1.75,
            volume_delta: 5.0,
        }),
        Ok(TickOutcome::UpdatedForming)
    );
    assert_eq!(
        runtime.sync(&series),
        SyncStats {
            appended_closed: 0,
            forming_recomputed: true,
            rebuilt: false,
        }
    );
    assert_same_values(
        &runtime.values(0).unwrap()[..20],
        &committed_before,
        "committed output must not absorb the prior forming row",
    );
    assert_ne!(runtime.values(0).unwrap()[20], forming_before);
    assert_runtime_matches_default_recompute(&registry, &key, &runtime, &series, "updated forming");

    series
        .append_closed(bar_at(21))
        .expect("closing the forming bar");
    assert_eq!(
        runtime.sync(&series),
        SyncStats {
            appended_closed: 2,
            forming_recomputed: false,
            rebuilt: false,
        }
    );
    assert_eq!(runtime.len(), 22);
    assert_eq!(runtime.closed_len(), 22);
    assert!(!runtime.has_forming());
    assert_runtime_matches_default_recompute(
        &registry,
        &key,
        &runtime,
        &series,
        "closed after forming",
    );

    let mut prepended = series_of(20..40);
    let mut rebuilt = registry.build(&key).expect("valid runtime");
    rebuilt.sync(&prepended);
    assert_eq!(prepended.prepend_closed(bars(16..20)), Ok(4));
    let stats = rebuilt.sync(&prepended);
    assert!(stats.rebuilt);
    assert_eq!(stats.appended_closed, 0);
    assert_eq!(rebuilt.len(), 24);
    assert_runtime_matches_default_recompute(&registry, &key, &rebuilt, &prepended, "prepend");

    let mut rewritten = series_of(0..20);
    let mut rewritten_runtime = registry.build(&key).expect("valid runtime");
    rewritten_runtime.sync(&rewritten);
    let mut rewritten_bars = rewritten.closed().to_vec();
    let last = rewritten_bars.last_mut().expect("non-empty fixture");
    last.close += 6.0;
    let high = last.high.max(last.open).max(last.close) + 0.5;
    let low = last.low.min(last.open).min(last.close) - 0.5;
    last.high = high;
    last.low = low;
    rewritten = Series::from_closed("CUSTOM", Period::Min1, rewritten_bars).expect("valid rewrite");
    let stats = rewritten_runtime.sync(&rewritten);
    assert!(stats.rebuilt);
    assert_runtime_matches_default_recompute(
        &registry,
        &key,
        &rewritten_runtime,
        &rewritten,
        "tail rewrite",
    );

    let shortened = series_of(0..12);
    let stats = rewritten_runtime.sync(&shortened);
    assert!(stats.rebuilt);
    assert_eq!(rewritten_runtime.len(), shortened.len());
    assert_runtime_matches_default_recompute(
        &registry,
        &key,
        &rewritten_runtime,
        &shortened,
        "shrink",
    );
}

fn replace_field(dialog: &mut ParamDialog, index: usize, text: &str) {
    assert!(dialog.activate_field(index));
    while dialog.backspace() {}
    for ch in text.chars() {
        assert!(dialog.input_char(ch), "input rejected {ch:?}");
    }
}

#[test]
fn custom_param_dialog_parses_values_while_registry_validates_range() {
    let registry = registry_with_window();
    let key = klinegp_core::CustomIndicatorKey::new(DEF_ID, [3.0]);
    let definition = registry.definition(&key.definition).expect("definition");
    let mut dialog = ParamDialog::new_custom_with_locale(
        IndicatorId(9),
        key.clone(),
        definition.name(),
        definition.parameters(),
        Locale::ZhCn,
    );
    assert_eq!(dialog.indicator(), IndicatorId(9));
    assert_eq!(dialog.title(), "指标参数 · WINDOW");
    assert_eq!(dialog.labels(), &["周期"]);
    assert_eq!(
        dialog
            .fields()
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["3"]
    );
    assert_eq!(dialog.active_field(), Some(0));
    assert_eq!(dialog.original_custom_key(), Some(&key));
    assert!(dialog.original_key().is_none());
    assert!(dialog.kind().is_none());

    let mut builtin_confirm = dialog.clone();
    assert!(builtin_confirm.confirm().is_err());
    assert!(builtin_confirm.error().is_some());

    replace_field(&mut dialog, 0, ".");
    assert_eq!(
        dialog.key_input(Key::Enter, None),
        DialogKeyOutcome::Changed
    );
    assert!(dialog.error().is_some());
    replace_field(&mut dialog, 0, "99");
    let parsed = dialog.confirm_custom().expect("dialog only parses numbers");
    assert_eq!(
        parsed,
        klinegp_core::CustomIndicatorKey::new(DEF_ID, [99.0])
    );
    assert!(dialog.error().is_none());
    assert!(matches!(
        registry.build(&parsed),
        Err(IndicatorBuildError::Invalid(message)) if message.contains("out of range")
    ));

    replace_field(&mut dialog, 0, "5");
    let submitted = dialog.key_input(Key::Enter, None);
    assert_eq!(
        submitted,
        DialogKeyOutcome::SubmittedCustom(klinegp_core::CustomIndicatorKey::new(DEF_ID, [5.0]))
    );
    assert_eq!(
        dialog.labels(),
        &["周期"],
        "custom labels do not change with locale"
    );
    assert!(dialog.set_locale(Locale::EnUs));
    assert_eq!(dialog.title(), "Indicator Settings · WINDOW");
    assert_eq!(dialog.labels(), &["周期"]);
    assert_eq!(dialog.original_custom_key(), Some(&key));
    assert!(!dialog.set_locale(Locale::EnUs));

    dialog.set_error("registry rejected this value");
    assert_eq!(dialog.error(), Some("registry rejected this value"));
    assert!(dialog.input_char('1'));
    assert!(dialog.error().is_none());

    assert!(
        ParamDialog::try_new_custom_with_locale(
            IndicatorId(9),
            key.clone(),
            definition.name(),
            definition.parameters(),
            Locale::ZhCn,
        )
        .is_some()
    );
    assert!(
        ParamDialog::try_new_custom_with_locale(
            IndicatorId(9),
            klinegp_core::CustomIndicatorKey::new(DEF_ID, []),
            definition.name(),
            definition.parameters(),
            Locale::ZhCn,
        )
        .is_none()
    );

    // 自定义数值参数可为负数：只在自定义弹窗的空字段首位接受 `-`，已有内容后不允许再插入。
    static SIGNED: [IndicatorParamSpec; 1] = [IndicatorParamSpec::decimal("偏移", 0.5, -2.0, 2.0)];
    let mut signed = ParamDialog::new_custom_with_locale(
        IndicatorId(10),
        klinegp_core::CustomIndicatorKey::new("acme.signed", [0.5]),
        "SIGNED",
        &SIGNED,
        Locale::ZhCn,
    );
    replace_field(&mut signed, 0, "-0.25");
    assert_eq!(
        signed.confirm_custom().expect("signed decimal parses"),
        klinegp_core::CustomIndicatorKey::new("acme.signed", [-0.25])
    );
    assert!(signed.activate_field(0));
    assert!(!signed.input_char('-'), "minus is only valid at the start");
}
