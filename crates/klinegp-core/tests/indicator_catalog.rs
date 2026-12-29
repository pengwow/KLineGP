//! 跨实例共享只读目录 `IndicatorCatalog` 与基础类型 serde 集成测试。

use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use klinegp_core::indicator::{
    Indicator, IndicatorBuildError, IndicatorCatalog, IndicatorCatalogBuilder, IndicatorDefId,
    IndicatorDefinition, IndicatorDefinitionError, IndicatorKind, IndicatorParamSpec,
    IndicatorParams, IndicatorRegistry, IndicatorRuntime, IndicatorSpec, IndicatorState,
    OutputColor, OutputDraw, OutputId, OutputSpec,
};
use klinegp_core::{
    AxisRange, Bar, CustomIndicatorKey, PaneId, Period, PriceScaleMode, Series, YAxis, YAxisId,
    YAxisSide,
};
use serde_json::json;

const BASE_TS: i64 = 1_704_067_200_000;
const STEP_MS: i64 = 60_000;

const LINE_PARAMS: [IndicatorParamSpec; 1] = [IndicatorParamSpec::decimal("系数", 1.0, 0.5, 4.0)];
const BAD_DEFAULT_PARAMS: [IndicatorParamSpec; 1] =
    [IndicatorParamSpec::decimal("系数", 9.0, 0.5, 4.0)];

fn line_outputs() -> Vec<OutputSpec> {
    vec![OutputSpec {
        id: OutputId(0),
        name: "SCALED".into(),
        draw: OutputDraw::Line,
        color: OutputColor::Palette(0),
    }]
}

struct LineIndicator {
    scale: f64,
    bias: f64,
    outputs: Vec<OutputSpec>,
}

impl Indicator for LineIndicator {
    fn outputs(&self) -> &[OutputSpec] {
        &self.outputs
    }

    fn warmup(&self) -> usize {
        0
    }

    fn create_state(&self) -> Box<dyn IndicatorState> {
        Box::new(LineState {
            scale: self.scale,
            bias: self.bias,
        })
    }
}

struct LineState {
    scale: f64,
    bias: f64,
}

impl IndicatorState for LineState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        out[0] = bar.close * self.scale + self.bias;
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(Self {
            scale: self.scale,
            bias: self.bias,
        })
    }
}

/// 测试定义：`bias` 不进参数列表，用来区分“同名 id 的不同定义来源”。
struct LineDef {
    id: &'static str,
    name: &'static str,
    bias: f64,
    specs: &'static [IndicatorParamSpec],
    fail_build: bool,
}

impl LineDef {
    fn new(id: &'static str, name: &'static str, bias: f64) -> Self {
        Self {
            id,
            name,
            bias,
            specs: &LINE_PARAMS,
            fail_build: false,
        }
    }
}

impl IndicatorDefinition for LineDef {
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
        if self.fail_build {
            return Err(IndicatorBuildError::invalid("factory rejected parameters"));
        }
        let scale = params
            .as_slice()
            .first()
            .copied()
            .ok_or_else(|| IndicatorBuildError::invalid("missing scale"))?;
        Ok(Box::new(LineIndicator {
            scale,
            bias: self.bias,
            outputs: line_outputs(),
        }))
    }
}

fn make_series(count: usize) -> Series {
    let bars: Vec<Bar> = (0..count)
        .map(|index| {
            let close = 100.0 + (index % 13) as f64 * 0.75;
            Bar {
                ts: BASE_TS + index as i64 * STEP_MS,
                open: close - 0.2,
                high: close + 0.5,
                low: close - 0.5,
                close,
                volume: 800.0 + index as f64,
            }
        })
        .collect();
    Series::from_closed("CATALOG-TEST", Period::Min1, bars).expect("valid deterministic series")
}

#[test]
fn builder_and_catalog_expose_len_ids_get_and_unknown_errors() {
    let empty = IndicatorCatalog::default();
    assert!(empty.is_empty());
    assert_eq!(empty.len(), 0);
    assert_eq!(empty.ids().count(), 0);

    let mut builder = IndicatorCatalogBuilder::new();
    for (id, name) in [
        ("demo.beta", "BETA"),
        ("demo.alpha", "ALPHA"),
        ("demo.gamma", "GAMMA"),
    ] {
        builder
            .register(Arc::new(LineDef::new(id, name, 0.0)))
            .expect("distinct valid ids register");
    }
    let catalog = builder.build();

    assert_eq!(catalog.len(), 3);
    assert!(!catalog.is_empty());
    assert_eq!(
        catalog.ids().map(|id| id.as_str()).collect::<Vec<_>>(),
        vec!["demo.alpha", "demo.beta", "demo.gamma"],
        "ids() 按 BTreeMap 键字典序返回"
    );
    let alpha = catalog
        .get(&IndicatorDefId::from("demo.alpha"))
        .expect("registered definition is returned");
    assert_eq!(alpha.name(), "ALPHA");
    assert!(catalog.get(&IndicatorDefId::from("demo.missing")).is_none());

    assert!(
        matches!(
            catalog.build(&CustomIndicatorKey::new("demo.missing", [1.0])),
            Err(IndicatorBuildError::UnknownDefinition(ref id)) if id.as_str() == "demo.missing"
        ),
        "目录未命中时返回 UnknownDefinition"
    );
    assert!(format!("{catalog:?}").contains("IndicatorCatalog"));

    let mut via_method = IndicatorCatalog::builder();
    via_method
        .register(Arc::new(LineDef::new("demo.only", "ONLY", 0.0)))
        .expect("builder() creates usable builder");
    assert_eq!(via_method.build().len(), 1);
}

#[test]
fn builder_rejects_duplicates_and_invalid_definitions_without_losing_existing() {
    let mut builder = IndicatorCatalog::builder();
    builder
        .register(Arc::new(LineDef::new("demo.alpha", "ALPHA", 10.0)))
        .expect("first definition registers");

    assert_eq!(
        builder
            .register(Arc::new(LineDef::new("demo.alpha", "OTHER", 99.0)))
            .unwrap_err(),
        IndicatorDefinitionError::Duplicate(IndicatorDefId::from("demo.alpha"))
    );

    let empty_name = LineDef {
        name: "   ",
        ..LineDef::new("demo.empty-name", "", 0.0)
    };
    assert!(matches!(
        builder.register(Arc::new(empty_name)),
        Err(IndicatorDefinitionError::Invalid(_))
    ));

    let failing_default_build = LineDef {
        fail_build: true,
        ..LineDef::new("demo.fail-default", "FAIL", 0.0)
    };
    assert!(matches!(
        builder.register(Arc::new(failing_default_build)),
        Err(IndicatorDefinitionError::Invalid(message)) if message.contains("default build failed")
    ));

    let bad_default = LineDef {
        specs: &BAD_DEFAULT_PARAMS,
        ..LineDef::new("demo.bad-default", "BAD", 0.0)
    };
    assert!(matches!(
        builder.register(Arc::new(bad_default)),
        Err(IndicatorDefinitionError::Invalid(_))
    ));

    assert!(matches!(
        builder.register(Arc::new(LineDef::new("bad id", "BAD", 0.0))),
        Err(IndicatorDefinitionError::Invalid(_))
    ));

    let catalog = builder.build();
    assert_eq!(catalog.len(), 1, "失败注册不破坏也不追加定义");
    assert_eq!(
        catalog.ids().map(|id| id.as_str()).collect::<Vec<_>>(),
        vec!["demo.alpha"]
    );

    // 原定义保留：bias 仍是首次注册的 10.0，而不是重复 id 尝试写入的 99.0。
    let series = make_series(8);
    let mut runtime = catalog
        .build(&CustomIndicatorKey::new("demo.alpha", [2.0]))
        .expect("original definition still builds");
    runtime.sync(&series);
    let expected: Vec<f64> = series
        .closed()
        .iter()
        .map(|bar| bar.close * 2.0 + 10.0)
        .collect();
    assert_eq!(runtime.values(0).expect("output 0"), expected.as_slice());
}

#[test]
fn catalog_build_uses_non_default_params_and_validates_values() {
    let mut builder = IndicatorCatalog::builder();
    builder
        .register(Arc::new(LineDef::new("demo.line", "LINE", 5.0)))
        .expect("valid definition");

    let catalog = builder.build();
    let key = CustomIndicatorKey::new("demo.line", [2.5]);
    let mut runtime = catalog.build(&key).expect("non-default params build");
    assert_eq!(runtime.spec(), &IndicatorSpec::Custom(key.clone()));
    assert_eq!(runtime.display_name(), "LINE(2.5)");
    assert_eq!(runtime.spec().params().as_slice(), &[2.5]);

    let series = make_series(24);
    runtime.sync(&series);
    assert_eq!(runtime.len(), series.len());
    let expected: Vec<f64> = series
        .closed()
        .iter()
        .map(|bar| bar.close * 2.5 + 5.0)
        .collect();
    assert_eq!(runtime.values(0).expect("output 0"), expected.as_slice());

    assert!(matches!(
        catalog.build(&CustomIndicatorKey::new("demo.line", [])),
        Err(IndicatorBuildError::Invalid(_))
    ));
    assert!(matches!(
        catalog.build(&CustomIndicatorKey::new("demo.line", [4.5])),
        Err(IndicatorBuildError::Invalid(_))
    ));
}

struct CountingDef {
    id: &'static str,
    fail_build: bool,
    build_calls: Arc<AtomicUsize>,
}

impl IndicatorDefinition for CountingDef {
    fn id(&self) -> &str {
        self.id
    }

    fn name(&self) -> &str {
        "COUNTING"
    }

    fn parameters(&self) -> &'static [IndicatorParamSpec] {
        &LINE_PARAMS
    }

    fn build(&self, params: &IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError> {
        self.build_calls.fetch_add(1, Ordering::SeqCst);
        if self.fail_build {
            return Err(IndicatorBuildError::invalid(
                "duplicate factory must not run",
            ));
        }
        let scale = params.as_slice()[0];
        Ok(Box::new(LineIndicator {
            scale,
            bias: 0.0,
            outputs: line_outputs(),
        }))
    }
}

#[test]
fn duplicate_id_short_circuits_before_default_build_in_registry_and_catalog() {
    fn assert_duplicate_short_circuits(
        register: &mut dyn FnMut(
            Arc<dyn IndicatorDefinition>,
        ) -> Result<(), IndicatorDefinitionError>,
    ) {
        register(Arc::new(CountingDef {
            id: "demo.dup",
            fail_build: false,
            build_calls: Arc::new(AtomicUsize::new(0)),
        }))
        .expect("initial definition registers");

        let duplicate_calls = Arc::new(AtomicUsize::new(0));
        let error = register(Arc::new(CountingDef {
            id: "demo.dup",
            fail_build: true,
            build_calls: Arc::clone(&duplicate_calls),
        }))
        .unwrap_err();
        assert_eq!(
            error,
            IndicatorDefinitionError::Duplicate(IndicatorDefId::from("demo.dup")),
            "重复 id 必须优先于默认参数 build 失败返回 Duplicate"
        );
        assert_eq!(
            duplicate_calls.load(Ordering::SeqCst),
            0,
            "重复 id 不允许触发默认试建 build 副作用"
        );

        // 阳性对照：非重复 id 仍会进入默认试建，失败返回 Invalid 且计数为 1。
        let fresh_calls = Arc::new(AtomicUsize::new(0));
        assert!(matches!(
            register(Arc::new(CountingDef {
                id: "demo.fresh",
                fail_build: true,
                build_calls: Arc::clone(&fresh_calls),
            })),
            Err(IndicatorDefinitionError::Invalid(_))
        ));
        assert_eq!(fresh_calls.load(Ordering::SeqCst), 1);
    }

    let mut registry = IndicatorRegistry::new();
    assert_duplicate_short_circuits(&mut |definition| registry.register(definition));

    let mut builder = IndicatorCatalogBuilder::new();
    assert_duplicate_short_circuits(&mut |definition| builder.register(definition));
}

#[test]
fn indicator_kind_serializes_snake_case_and_roundtrips_all_27() {
    assert_eq!(
        serde_json::to_value(IndicatorKind::Ma).expect("serialize MA"),
        json!("ma")
    );
    assert_eq!(
        serde_json::to_value(IndicatorKind::Macd).expect("serialize MACD"),
        json!("macd")
    );
    assert_eq!(
        serde_json::to_value(IndicatorKind::Boll).expect("serialize BOLL"),
        json!("boll")
    );
    assert_eq!(
        serde_json::to_value(IndicatorKind::Avp).expect("serialize AVP"),
        json!("avp")
    );

    let mut encoded = BTreeSet::new();
    for kind in IndicatorKind::ALL {
        let text = serde_json::to_string(&kind).expect("serialize kind");
        assert!(
            text.trim_start_matches('"')
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_lowercase()),
            "snake_case 首字母小写: {text}"
        );
        let decoded: IndicatorKind = serde_json::from_str(&text).expect("deserialize kind");
        assert_eq!(decoded, kind);
        assert!(encoded.insert(text), "各变体序列化名称不得重名");
    }
    assert_eq!(encoded.len(), 27);
}

#[test]
fn ids_axes_and_ranges_serde_roundtrip() {
    let def_id = IndicatorDefId::new("demo-1");
    assert_eq!(
        serde_json::to_value(&def_id).expect("serialize def id"),
        json!("demo-1")
    );
    let def_id_back: IndicatorDefId =
        serde_json::from_value(json!("demo-1")).expect("deserialize def id");
    assert_eq!(def_id_back, def_id);

    assert_eq!(
        serde_json::to_value(PaneId(3)).expect("serialize pane"),
        json!(3)
    );
    assert_eq!(
        serde_json::to_value(YAxisId(2)).expect("serialize yaxis"),
        json!(2)
    );
    assert_eq!(
        serde_json::from_value::<PaneId>(json!(3)).expect("deserialize pane"),
        PaneId(3)
    );
    assert_eq!(
        serde_json::from_value::<YAxisId>(json!(2)).expect("deserialize yaxis"),
        YAxisId(2)
    );

    for side in [YAxisSide::Left, YAxisSide::Right] {
        let text = serde_json::to_string(&side).expect("serialize side");
        let back: YAxisSide = serde_json::from_str(&text).expect("deserialize side");
        assert_eq!(back, side);
    }

    for range in [
        AxisRange::Auto,
        AxisRange::Fixed {
            min: 10.0,
            max: 250.5,
        },
    ] {
        let text = serde_json::to_string(&range).expect("serialize range");
        let back: AxisRange = serde_json::from_str(&text).expect("deserialize range");
        assert_eq!(back, range);
    }

    let axes = [
        YAxis::right_linear(),
        YAxis::new(YAxisId(2), YAxisSide::Left, PriceScaleMode::Log)
            .with_inside(true)
            .with_reverse(true)
            .with_range(10.0, 250.0),
    ];
    for axis in axes {
        let text = serde_json::to_string(&axis).expect("serialize axis");
        let back: YAxis = serde_json::from_str(&text).expect("deserialize axis");
        assert_eq!(back, axis);
        assert_eq!(back.id, axis.id);
        assert_eq!(back.side, axis.side);
        assert_eq!(back.mode, axis.mode);
        assert_eq!(back.range, axis.range);
    }
}

#[test]
fn catalog_is_send_sync_shared_across_threads_and_handles_outlive_drop() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<IndicatorCatalog>();
    assert_send_sync::<IndicatorCatalogBuilder>();
    assert_send_sync::<Arc<dyn IndicatorDefinition>>();

    let mut builder = IndicatorCatalog::builder();
    builder
        .register(Arc::new(LineDef::new(
            "demo.thread-line",
            "THREAD_LINE",
            3.0,
        )))
        .expect("thread-safe definition registers");
    let catalog = Arc::new(builder.build());

    let id = IndicatorDefId::from("demo.thread-line");
    let key = CustomIndicatorKey::new("demo.thread-line", [2.0]);
    let mut prebuilt_runtime = catalog
        .build(&key)
        .expect("prebuilt runtime before dropping catalog");
    let def_handle = catalog.get(&id).expect("definition handle before drop");

    // 4 个线程共享同一个 &Arc<IndicatorCatalog> 并发 get/build 独立 runtime，结果必须完全一致。
    std::thread::scope(|scope| {
        for thread_index in 0..4 {
            let catalog_ref = &catalog;
            let key_ref = &key;
            let id_ref = &id;
            scope.spawn(move || {
                for _ in 0..16 {
                    let def = catalog_ref.get(id_ref).expect("get from shared thread");
                    assert_eq!(def.name(), "THREAD_LINE");
                    let mut runtime = catalog_ref.build(key_ref).expect("build in thread");
                    let series = make_series(20 + thread_index);
                    runtime.sync(&series);
                    let expected: Vec<f64> = series
                        .closed()
                        .iter()
                        .map(|bar| bar.close * 2.0 + 3.0)
                        .collect();
                    assert_eq!(
                        runtime.values(0).expect("thread output 0"),
                        expected.as_slice(),
                        "并发构建的独立 runtime 计算结果一致"
                    );
                }
            });
        }
    });

    drop(catalog);

    // catalog 释放后，先前 `get` 出的定义 Arc 与已构建 runtime 仍独立持有数据并正常工作。
    let from_handle = def_handle
        .build(&IndicatorParams::new([1.5]))
        .expect("definition Arc still builds after catalog drop");
    assert_eq!(from_handle.outputs().len(), 1);
    let held_indicator = def_handle
        .build(&IndicatorParams::new([2.0]))
        .expect("definition Arc still produces usable indicator");
    let mut handle_runtime =
        IndicatorRuntime::new(IndicatorSpec::Custom(key.clone()), held_indicator, "HELD");

    let series = make_series(18);
    prebuilt_runtime.sync(&series);
    handle_runtime.sync(&series);
    let expected: Vec<f64> = series
        .closed()
        .iter()
        .map(|bar| bar.close * 2.0 + 3.0)
        .collect();
    assert_eq!(
        prebuilt_runtime
            .values(0)
            .expect("prebuilt values after drop"),
        expected.as_slice()
    );
    assert_eq!(
        handle_runtime
            .values(0)
            .expect("handle runtime values after drop"),
        expected.as_slice()
    );
}

#[test]
fn serde_exact_wire_shapes_for_kind_side_and_range() {
    const EXPECTED_SNAKE_CASE: [&str; 27] = [
        "ma", "ema", "vol", "macd", "boll", "kdj", "rsi", "sma", "bbi", "bias", "brar", "cci",
        "dmi", "cr", "psy", "dma", "trix", "obv", "vr", "wr", "mtm", "sar", "ao", "roc", "pvt",
        "emv", "avp",
    ];
    assert_eq!(IndicatorKind::ALL.len(), EXPECTED_SNAKE_CASE.len());
    for (kind, expected) in IndicatorKind::ALL.iter().zip(EXPECTED_SNAKE_CASE) {
        assert_eq!(
            serde_json::to_value(kind).expect("serialize kind"),
            json!(expected),
            "IndicatorKind::{kind:?} wire name"
        );
        assert_eq!(
            serde_json::from_value::<IndicatorKind>(json!(expected)).expect("deserialize kind"),
            *kind
        );
    }

    assert_eq!(
        serde_json::to_value(YAxisSide::Left).expect("serialize Left"),
        json!("Left")
    );
    assert_eq!(
        serde_json::to_value(YAxisSide::Right).expect("serialize Right"),
        json!("Right")
    );
    assert_eq!(
        serde_json::to_value(AxisRange::Auto).expect("serialize Auto"),
        json!("Auto")
    );
    assert_eq!(
        serde_json::to_value(AxisRange::Fixed {
            min: 10.0,
            max: 250.5,
        })
        .expect("serialize Fixed"),
        json!({"Fixed": {"min": 10.0, "max": 250.5}})
    );
}
