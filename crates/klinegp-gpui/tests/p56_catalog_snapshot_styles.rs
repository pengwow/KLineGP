#![cfg(feature = "gpui-test-support")]
//! 0.4 M1：跨 View 共享只读指标目录的解析优先级、替换/清除语义与参数编辑测试；
//! 并覆盖目录指标 `Step` / `Band` 输出的场景分派、填充透明描边与输出可见性联动。

use std::sync::Arc;

use gpui::{AppContext, Context, Entity, TestAppContext, VisualTestContext};
use klinegp_core::indicator::{
    Indicator, IndicatorBuildError, IndicatorCatalog, IndicatorDefId, IndicatorDefinition,
    IndicatorKey, IndicatorKind, IndicatorOutputStyle, IndicatorParamSpec, IndicatorParams,
    IndicatorSnapshot, IndicatorSnapshotSpec, IndicatorSpec, IndicatorState, OutputColor,
    OutputDraw, OutputId, OutputSpec,
};
use klinegp_core::{
    Bar, CustomIndicatorKey, INDICATOR_BAND_FILL_ALPHA, INDICATOR_LINE_WIDTH, IndicatorId, Layer,
    PaneId, Period, Point, PriceScaleMode, Prim, Scene, Series, SvgExportError, SvgExportOptions,
    Theme, YAxis, YAxisId, YAxisSide,
};
use klinegp_gpui::{ChartConfig, KLineChartView, PaneInsert};

const PANE: PaneId = PaneId(0);
const SHARED_ID: &str = "acme.shared-line";
const A_ONLY_ID: &str = "acme.only-in-a";
const BASE_TS: i64 = 1_704_067_200_000;
const STEP_MS: i64 = 60_000;

const CATALOG_PARAMS: [IndicatorParamSpec; 1] =
    [IndicatorParamSpec::decimal("目录系数", 1.0, 0.5, 4.0)];
const LOCAL_PARAMS: [IndicatorParamSpec; 1] =
    [IndicatorParamSpec::decimal("本地系数", 1.5, 0.5, 4.0)];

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

/// `bias` 与 `param_label` 用于区分同名 id 来自目录 A、目录 B 还是 View 本地注册表。
struct LineDef {
    id: &'static str,
    name: &'static str,
    bias: f64,
    params: &'static [IndicatorParamSpec],
}

impl LineDef {
    fn catalog(id: &'static str, name: &'static str, bias: f64) -> Self {
        Self {
            id,
            name,
            bias,
            params: &CATALOG_PARAMS,
        }
    }

    fn local(id: &'static str, name: &'static str, bias: f64) -> Self {
        Self {
            id,
            name,
            bias,
            params: &LOCAL_PARAMS,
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
        self.params
    }

    fn build(&self, params: &IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError> {
        let scale = params
            .as_slice()
            .first()
            .copied()
            .ok_or_else(|| IndicatorBuildError::invalid("missing scale"))?;
        Ok(Box::new(LineIndicator {
            scale,
            bias: self.bias,
            outputs: vec![OutputSpec {
                id: OutputId(0),
                name: "LINE".into(),
                draw: OutputDraw::Line,
                color: OutputColor::Palette(0),
            }],
        }))
    }
}

fn make_series(count: usize) -> Series {
    let bars: Vec<Bar> = (0..count)
        .map(|index| {
            let close = 100.0 + (index % 11) as f64 * 0.6;
            Bar {
                ts: BASE_TS + index as i64 * STEP_MS,
                open: close - 0.2,
                high: close + 0.4,
                low: close - 0.4,
                close,
                volume: 1_000.0 + index as f64 * 10.0,
            }
        })
        .collect();
    Series::from_closed("P56-CATALOG", Period::Min1, bars).expect("valid deterministic series")
}

fn new_view(cx: &mut TestAppContext, series: &Series) -> Entity<KLineChartView> {
    let series = series.clone();
    cx.update(|cx| {
        cx.new(|cx| KLineChartView::new(series, ChartConfig::single_pane(), Theme::dark(), cx))
    })
}

fn update_view<T>(
    cx: &mut TestAppContext,
    view: &Entity<KLineChartView>,
    f: impl FnOnce(&mut KLineChartView, &mut Context<KLineChartView>) -> T,
) -> T {
    cx.update(|cx| view.update(cx, f))
}

fn read_view<T>(
    cx: &mut TestAppContext,
    view: &Entity<KLineChartView>,
    f: impl FnOnce(&KLineChartView) -> T,
) -> T {
    cx.update(|cx| view.read_with(cx, |view, _| f(view)))
}

fn entry_values(
    cx: &mut TestAppContext,
    view: &Entity<KLineChartView>,
    id: IndicatorId,
) -> Vec<f64> {
    read_view(cx, view, |view| {
        view.indicators()
            .entry(id)
            .expect("indicator entry exists")
            .values(0)
            .expect("output 0 exists")
            .to_vec()
    })
}

fn entry_spec(
    cx: &mut TestAppContext,
    view: &Entity<KLineChartView>,
    id: IndicatorId,
) -> IndicatorSpec {
    read_view(cx, view, |view| {
        view.indicators()
            .entry(id)
            .expect("indicator entry exists")
            .spec()
            .clone()
    })
}

fn entry_display_name(
    cx: &mut TestAppContext,
    view: &Entity<KLineChartView>,
    id: IndicatorId,
) -> String {
    read_view(cx, view, |view| {
        view.indicators()
            .entry(id)
            .expect("indicator entry exists")
            .display_name()
            .to_owned()
    })
}

fn expected_values(series: &Series, scale: f64, bias: f64) -> Vec<f64> {
    series
        .closed()
        .iter()
        .map(|bar| bar.close * scale + bias)
        .collect()
}

fn catalog_of(defs: Vec<Arc<dyn IndicatorDefinition>>) -> Arc<IndicatorCatalog> {
    let mut builder = IndicatorCatalog::builder();
    for def in defs {
        builder
            .register(def)
            .expect("test catalog definition valid");
    }
    Arc::new(builder.build())
}

#[gpui::test]
fn shared_catalog_serves_multiple_views_and_pane_creation(cx: &mut TestAppContext) {
    let series = make_series(40);
    let catalog = catalog_of(vec![Arc::new(LineDef::catalog(SHARED_ID, "SHARED", 0.0))]);
    let view_a = new_view(cx, &series);
    let view_b = new_view(cx, &series);

    assert!(read_view(cx, &view_a, |view| view
        .indicator_catalog()
        .is_none()));
    assert!(update_view(cx, &view_a, |view, _| {
        view.set_indicator_catalog(Some(catalog.clone()))
    }));
    assert!(update_view(cx, &view_b, |view, _| {
        view.set_indicator_catalog(Some(catalog.clone()))
    }));
    assert!(read_view(cx, &view_a, |view| {
        view.indicator_catalog()
            .is_some_and(|current| Arc::ptr_eq(current, &catalog))
    }));

    let key = CustomIndicatorKey::new(SHARED_ID, [2.0]);
    let id_a = update_view(cx, &view_a, |view, cx| {
        view.create_registered_indicator(PANE, key.clone(), cx)
    })
    .expect("view A creates from shared catalog");
    let id_b = update_view(cx, &view_b, |view, cx| {
        view.create_registered_indicator(PANE, key.clone(), cx)
    })
    .expect("view B creates from shared catalog");

    let expected = expected_values(&series, 2.0, 0.0);
    assert_eq!(entry_values(cx, &view_a, id_a), expected);
    assert_eq!(entry_values(cx, &view_b, id_b), expected);
    assert_eq!(
        entry_spec(cx, &view_a, id_a),
        IndicatorSpec::Custom(key.clone())
    );
    assert_eq!(
        entry_spec(cx, &view_b, id_b),
        IndicatorSpec::Custom(key.clone())
    );
    assert!(
        read_view(cx, &view_a, |view| view.indicator_registry().is_empty()),
        "目录解析不写入 View 本地注册表"
    );

    // `create_registered_indicator_pane` 也必须走同一目录解析。
    let (_, pane_indicator) = update_view(cx, &view_b, |view, cx| {
        view.create_registered_indicator_pane(key, PaneInsert::End, cx)
    })
    .expect("pane creation also resolves catalog");
    assert_eq!(entry_values(cx, &view_b, pane_indicator), expected);
}

#[gpui::test]
fn local_registry_takes_precedence_over_catalog(cx: &mut TestAppContext) {
    let series = make_series(32);
    let catalog = catalog_of(vec![Arc::new(LineDef::catalog(
        SHARED_ID,
        "CATALOG_LINE",
        0.0,
    ))]);
    let view = new_view(cx, &series);
    update_view(cx, &view, |view, _| {
        view.set_indicator_catalog(Some(catalog));
        view.register_indicator(Arc::new(LineDef::local(SHARED_ID, "LOCAL_LINE", 20_000.0)))
            .expect("local definition registers");
    });

    let key = CustomIndicatorKey::new(SHARED_ID, [1.5]);
    let id = update_view(cx, &view, |view, cx| {
        view.create_registered_indicator(PANE, key.clone(), cx)
    })
    .expect("create resolves local definition");

    assert_eq!(
        entry_values(cx, &view, id),
        expected_values(&series, 1.5, 20_000.0),
        "同名定义优先使用 View 本地实现"
    );
    assert_ne!(
        entry_values(cx, &view, id),
        expected_values(&series, 1.5, 0.0),
        "结果必须与目录实现不同"
    );
    assert_eq!(entry_display_name(cx, &view, id), "LOCAL_LINE(1.5)");

    assert!(update_view(cx, &view, |view, cx| view.open_param_dialog(id, cx)));
    assert!(
        read_view(cx, &view, |view| {
            let dialog = view.param_dialog().expect("param dialog open");
            dialog.labels() == ["本地系数"]
        }),
        "参数弹窗元数据同样优先取本地定义"
    );
}

#[gpui::test]
fn replacing_or_clearing_catalog_only_affects_new_instances(cx: &mut TestAppContext) {
    let series = make_series(36);
    let catalog_a = catalog_of(vec![
        Arc::new(LineDef::catalog(SHARED_ID, "LINE_A", 0.0)),
        Arc::new(LineDef::catalog(A_ONLY_ID, "ONLY_A", 500.0)),
    ]);
    let catalog_b = catalog_of(vec![Arc::new(LineDef::catalog(
        SHARED_ID, "LINE_B", 50_000.0,
    ))]);
    let view = new_view(cx, &series);

    assert!(update_view(cx, &view, |view, _| {
        view.set_indicator_catalog(Some(catalog_a))
    }));
    let key_a = CustomIndicatorKey::new(SHARED_ID, [1.0]);
    let first = update_view(cx, &view, |view, cx| {
        view.create_registered_indicator(PANE, key_a.clone(), cx)
    })
    .expect("instance 1 builds from catalog A");
    let a_only_key = CustomIndicatorKey::new(A_ONLY_ID, [1.0]);
    let a_only = update_view(cx, &view, |view, cx| {
        view.create_registered_indicator(PANE, a_only_key.clone(), cx)
    })
    .expect("A-only instance builds");
    let a_only_values = entry_values(cx, &view, a_only);

    assert!(update_view(cx, &view, |view, _| {
        view.set_indicator_catalog(Some(catalog_b))
    }));
    let first_values_before = entry_values(cx, &view, first);
    assert_eq!(
        first_values_before,
        expected_values(&series, 1.0, 0.0),
        "替换目录本身不重算已有实例"
    );

    let second = update_view(cx, &view, |view, cx| {
        view.create_registered_indicator(PANE, key_a.clone(), cx)
    })
    .expect("instance 2 builds from catalog B");
    assert_eq!(
        entry_values(cx, &view, second),
        expected_values(&series, 1.0, 50_000.0)
    );
    assert_eq!(entry_display_name(cx, &view, second), "LINE_B(1)");

    assert_eq!(entry_values(cx, &view, first), first_values_before);
    assert_eq!(entry_display_name(cx, &view, first), "LINE_A(1)");
    assert_eq!(
        entry_spec(cx, &view, first),
        IndicatorSpec::Custom(key_a.clone())
    );
    assert_eq!(entry_values(cx, &view, a_only), a_only_values);

    assert!(update_view(cx, &view, |view, _| view.set_indicator_catalog(None)));
    assert!(read_view(cx, &view, |view| view
        .indicator_catalog()
        .is_none()));
    assert!(matches!(
        update_view(cx, &view, |view, cx| {
            view.create_registered_indicator(PANE, key_a.clone(), cx)
        }),
        Err(IndicatorBuildError::UnknownDefinition(id)) if id.as_str() == SHARED_ID
    ));

    // 已有实例不受清除目录影响。
    assert_eq!(entry_values(cx, &view, first), first_values_before);
    assert_eq!(
        entry_values(cx, &view, second),
        expected_values(&series, 1.0, 50_000.0)
    );
    assert_eq!(
        entry_values(cx, &view, a_only),
        a_only_values,
        "A 独有实例在清除目录后仍保留原输出"
    );
}

#[gpui::test]
fn set_indicator_catalog_reports_actual_changes_only(cx: &mut TestAppContext) {
    let view = new_view(cx, &make_series(16));
    let catalog_a = catalog_of(vec![Arc::new(LineDef::catalog(SHARED_ID, "A", 0.0))]);
    let catalog_b = catalog_of(vec![Arc::new(LineDef::catalog(SHARED_ID, "B", 1.0))]);

    let layout_before = read_view(cx, &view, |view| view.layout().clone());
    let revision_before = read_view(cx, &view, |view| view.indicators().revision());

    assert!(!update_view(cx, &view, |view, _| view.set_indicator_catalog(None)));
    assert!(update_view(cx, &view, |view, _| {
        view.set_indicator_catalog(Some(catalog_a.clone()))
    }));
    assert!(!update_view(cx, &view, |view, _| {
        view.set_indicator_catalog(Some(catalog_a.clone()))
    }));
    assert!(update_view(cx, &view, |view, _| {
        view.set_indicator_catalog(Some(catalog_b.clone()))
    }));
    assert!(update_view(cx, &view, |view, _| view.set_indicator_catalog(None)));
    assert!(!update_view(cx, &view, |view, _| view.set_indicator_catalog(None)));

    assert_eq!(
        read_view(cx, &view, |view| view.layout().clone()),
        layout_before,
        "设置目录不改布局"
    );
    assert_eq!(
        read_view(cx, &view, |view| view.indicators().revision()),
        revision_before,
        "设置目录不失效指标集合"
    );
}

#[gpui::test]
fn catalog_instances_open_param_dialog_and_update_params(cx: &mut TestAppContext) {
    let series = make_series(30);
    let catalog = catalog_of(vec![Arc::new(LineDef::catalog(SHARED_ID, "SHARED", 0.0))]);
    let view = new_view(cx, &series);
    update_view(cx, &view, |view, _| {
        view.set_indicator_catalog(Some(catalog));
    });

    let key = CustomIndicatorKey::new(SHARED_ID, [2.0]);
    let id = update_view(cx, &view, |view, cx| {
        view.create_registered_indicator(PANE, key.clone(), cx)
    })
    .expect("create from catalog");
    assert_eq!(
        entry_values(cx, &view, id),
        expected_values(&series, 2.0, 0.0)
    );

    assert!(update_view(cx, &view, |view, cx| view.open_param_dialog(id, cx)));
    assert!(read_view(cx, &view, |view| {
        let dialog = view
            .param_dialog()
            .expect("dialog opens from catalog definition");
        dialog.title().contains("SHARED")
            && dialog.labels() == ["目录系数"]
            && dialog.fields() == ["2".to_owned()]
    }));

    let updated_key = CustomIndicatorKey::new(SHARED_ID, [3.0]);
    let changed = update_view(cx, &view, |view, cx| {
        view.set_registered_indicator_params(id, updated_key.clone(), cx)
    })
    .expect("update params resolves catalog definition");
    assert!(changed);
    assert_eq!(
        entry_values(cx, &view, id),
        expected_values(&series, 3.0, 0.0)
    );
    assert_eq!(
        entry_spec(cx, &view, id),
        IndicatorSpec::Custom(updated_key)
    );
    assert!(read_view(cx, &view, |view| view.param_dialog().is_none()));

    // 目录缺失 id 的错误类型保持 UnknownDefinition，且本地注册表 ID 查询接口语义不变。
    let missing = CustomIndicatorKey::new("acme.not-there", [1.0]);
    assert!(matches!(
        update_view(cx, &view, |view, cx| {
            view.create_registered_indicator(PANE, missing, cx)
        }),
        Err(IndicatorBuildError::UnknownDefinition(ref id)) if id == &IndicatorDefId::from("acme.not-there")
    ));
}

const WIDE_CATALOG_PARAMS: [IndicatorParamSpec; 1] =
    [IndicatorParamSpec::decimal("目录宽系数", 2.0, 1.0, 20.0)];
const NARROW_LOCAL_PARAMS: [IndicatorParamSpec; 1] =
    [IndicatorParamSpec::decimal("本地窄系数", 10.0, 10.0, 10.0)];

#[gpui::test]
fn local_narrow_param_bounds_reject_catalog_valid_param_without_fallback(cx: &mut TestAppContext) {
    let series = make_series(24);
    let catalog = catalog_of(vec![Arc::new(LineDef {
        id: SHARED_ID,
        name: "CATALOG_WIDE",
        bias: 0.0,
        params: &WIDE_CATALOG_PARAMS,
    })]);
    let view = new_view(cx, &series);

    // 阳性对照：仅挂目录时参数 2.0 合法且能成功创建。
    update_view(cx, &view, |view, _| {
        view.set_indicator_catalog(Some(catalog));
    });
    let catalog_only = update_view(cx, &view, |view, cx| {
        view.create_registered_indicator(PANE, CustomIndicatorKey::new(SHARED_ID, [2.0]), cx)
    })
    .expect("2.0 is valid in catalog-only view");
    assert_eq!(
        entry_display_name(cx, &view, catalog_only),
        "CATALOG_WIDE(2)"
    );

    // 再注册同名但参数范围更窄的本地定义（仅允许 10.0）。
    update_view(cx, &view, |view, _| {
        view.register_indicator(Arc::new(LineDef {
            id: SHARED_ID,
            name: "LOCAL_NARROW",
            bias: 0.0,
            params: &NARROW_LOCAL_PARAMS,
        }))
        .expect("narrow local definition registers");
    });
    let count_before = read_view(cx, &view, |view| view.indicators().len());
    let existing_before = entry_spec(cx, &view, catalog_only);

    let result = update_view(cx, &view, |view, cx| {
        view.create_registered_indicator(PANE, CustomIndicatorKey::new(SHARED_ID, [2.0]), cx)
    });
    assert!(
        matches!(result, Err(IndicatorBuildError::Invalid(_))),
        "本地参数越界必须返回本地 Invalid 错误，不得回退目录创建成功: {result:?}"
    );
    assert_eq!(
        read_view(cx, &view, |view| view.indicators().len()),
        count_before,
        "失败创建不增加指标实例数量"
    );
    assert_eq!(entry_spec(cx, &view, catalog_only), existing_before);

    // 本地定义本身可正常解析：传本地合法值 10.0 时走本地而非目录。
    let local_id = update_view(cx, &view, |view, cx| {
        view.create_registered_indicator(PANE, CustomIndicatorKey::new(SHARED_ID, [10.0]), cx)
    })
    .expect("local valid parameter 10.0 succeeds via local definition");
    assert_eq!(entry_display_name(cx, &view, local_id), "LOCAL_NARROW(10)");
}

fn entry_y_axis_id(
    cx: &mut TestAppContext,
    view: &Entity<KLineChartView>,
    id: IndicatorId,
) -> Option<YAxisId> {
    read_view(cx, view, |view| {
        view.indicators()
            .entry(id)
            .expect("entry exists")
            .y_axis_id()
    })
}

#[gpui::test]
fn replacing_or_clearing_catalog_preserves_non_primary_axis_binding(cx: &mut TestAppContext) {
    let series = make_series(24);
    let catalog_a = catalog_of(vec![Arc::new(LineDef::catalog(SHARED_ID, "AXIS_A", 0.0))]);
    let catalog_b = catalog_of(vec![Arc::new(LineDef::catalog(SHARED_ID, "AXIS_B", 500.0))]);
    let view = new_view(cx, &series);
    let secondary = YAxisId(2);
    assert!(update_view(cx, &view, |view, cx| {
        view.add_y_axis(
            PANE,
            YAxis::new(secondary, YAxisSide::Left, PriceScaleMode::Linear),
            cx,
        )
    }));
    update_view(cx, &view, |view, _| {
        view.set_indicator_catalog(Some(catalog_a));
    });

    let key = CustomIndicatorKey::new(SHARED_ID, [1.0]);
    let bound_id = update_view(cx, &view, |view, cx| {
        view.create_registered_indicator_on_axis(PANE, key.clone(), Some(secondary), cx)
    })
    .expect("binds to existing non-primary axis");
    assert_eq!(entry_y_axis_id(cx, &view, bound_id), Some(secondary));
    let values_before = entry_values(cx, &view, bound_id);

    // 替换目录：既有非主轴绑定与数值不变；替换后新建的非主轴实例也保留绑定。
    update_view(cx, &view, |view, _| {
        view.set_indicator_catalog(Some(catalog_b));
    });
    assert_eq!(entry_y_axis_id(cx, &view, bound_id), Some(secondary));
    assert_eq!(entry_values(cx, &view, bound_id), values_before);
    let second_bound = update_view(cx, &view, |view, cx| {
        view.create_registered_indicator_on_axis(PANE, key.clone(), Some(secondary), cx)
    })
    .expect("creates on non-primary axis from catalog B");
    assert_eq!(entry_y_axis_id(cx, &view, second_bound), Some(secondary));
    assert_eq!(
        entry_values(cx, &view, second_bound),
        expected_values(&series, 1.0, 500.0)
    );

    // 清除目录：非主轴绑定与已有实例数值仍保持不变。
    update_view(cx, &view, |view, _| {
        view.set_indicator_catalog(None);
    });
    assert_eq!(entry_y_axis_id(cx, &view, bound_id), Some(secondary));
    assert_eq!(entry_y_axis_id(cx, &view, second_bound), Some(secondary));
    assert_eq!(entry_values(cx, &view, bound_id), values_before);
}

const BAND_DEF_ID: &str = "acme.catalog-band-style";
const STEP_DEF_ID: &str = "acme.catalog-step-only";
const BAND_UPPER: f64 = 130.0;
const BAND_LOWER: f64 = 110.0;

struct FixedBandState;

impl IndicatorState for FixedBandState {
    fn step(&mut self, _bar: &Bar, out: &mut [f64]) {
        out[0] = BAND_UPPER;
        out[1] = BAND_LOWER;
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(Self)
    }
}

struct BandDefinition;

impl IndicatorDefinition for BandDefinition {
    fn id(&self) -> &str {
        BAND_DEF_ID
    }

    fn name(&self) -> &str {
        "CATALOG_BAND"
    }

    fn build(&self, _params: &IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError> {
        Ok(Box::new(BandIndicator {
            outputs: vec![
                OutputSpec {
                    id: OutputId(0),
                    name: "UP".into(),
                    draw: OutputDraw::Band { other: OutputId(1) },
                    color: OutputColor::Palette(0),
                },
                OutputSpec {
                    id: OutputId(1),
                    name: "DN".into(),
                    draw: OutputDraw::Line,
                    color: OutputColor::Palette(1),
                },
            ],
        }))
    }
}

struct BandIndicator {
    outputs: Vec<OutputSpec>,
}

impl Indicator for BandIndicator {
    fn outputs(&self) -> &[OutputSpec] {
        &self.outputs
    }

    fn warmup(&self) -> usize {
        0
    }

    fn create_state(&self) -> Box<dyn IndicatorState> {
        Box::new(FixedBandState)
    }
}

struct StaircaseIndicator {
    outputs: Vec<OutputSpec>,
}

impl Indicator for StaircaseIndicator {
    fn outputs(&self) -> &[OutputSpec] {
        &self.outputs
    }

    fn warmup(&self) -> usize {
        0
    }

    fn create_state(&self) -> Box<dyn IndicatorState> {
        Box::new(StaircaseState { bar_index: 0 })
    }
}

struct StaircaseState {
    bar_index: usize,
}

impl IndicatorState for StaircaseState {
    fn step(&mut self, _bar: &Bar, out: &mut [f64]) {
        // 每 4 根 bar 保持同一水平值再跳变，形成清晰的阶梯平台与垂直跃迁。
        let level = (self.bar_index / 4) as f64 % 7.0;
        out[0] = 100.0 + level * 4.0;
        self.bar_index += 1;
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(Self {
            bar_index: self.bar_index,
        })
    }
}

struct StepDefinition;

impl IndicatorDefinition for StepDefinition {
    fn id(&self) -> &str {
        STEP_DEF_ID
    }

    fn name(&self) -> &str {
        "CATALOG_STEP"
    }

    fn build(&self, _params: &IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError> {
        Ok(Box::new(StaircaseIndicator {
            outputs: vec![OutputSpec {
                id: OutputId(0),
                name: "STAIR".into(),
                draw: OutputDraw::Step,
                color: OutputColor::Palette(4),
            }],
        }))
    }
}

fn draw_window(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
}

struct PolyInfo {
    points: Vec<Point>,
    color: klinegp_core::Color,
    closed: bool,
    fill: Option<klinegp_core::Color>,
    width: f64,
}

fn matching_polylines(
    scene: &Scene,
    color: klinegp_core::Color,
    filled_only: bool,
) -> Vec<PolyInfo> {
    scene
        .prims
        .iter()
        .filter(|sp| sp.layer == Layer::Series)
        .filter_map(|sp| match &sp.prim {
            Prim::Polyline {
                points,
                width,
                color: prim_color,
                closed,
                fill,
            } => {
                // 填充多边形描边为透明（alpha=0），按 fill 色 RGB 归属边界；非填充线按不透明描边色匹配。
                let matched = if filled_only {
                    fill.is_some_and(|f| {
                        f.r == color.r
                            && f.g == color.g
                            && f.b == color.b
                            && f.a == INDICATOR_BAND_FILL_ALPHA
                    })
                } else {
                    fill.is_none() && !closed && *prim_color == color
                };
                if matched {
                    Some(PolyInfo {
                        points: points.to_vec(),
                        color: *prim_color,
                        closed: *closed,
                        fill: *fill,
                        width: *width,
                    })
                } else {
                    None
                }
            }
            _ => None,
        })
        .collect()
}

fn read_scene_polylines(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    color: klinegp_core::Color,
    filled_only: bool,
) -> Vec<PolyInfo> {
    cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            let scene = view
                .scene_for_tests()
                .expect("scene cache exists after window draw");
            matching_polylines(&scene, color, filled_only)
        })
    })
}

#[gpui::test]
fn band_output_fill_tracks_other_and_self_visibility_from_catalog(cx: &mut TestAppContext) {
    let series = make_series(60);
    let catalog = catalog_of(vec![Arc::new(BandDefinition)]);
    let (view, cx) = cx.add_window_view(move |_window, cx| {
        let mut view = KLineChartView::new(series, ChartConfig::single_pane(), Theme::dark(), cx);
        view.set_indicator_catalog(Some(catalog));
        view
    });
    let id = view
        .update(cx, |view, cx| {
            view.create_registered_indicator(PANE, CustomIndicatorKey::new(BAND_DEF_ID, []), cx)
        })
        .expect("creates Band indicator from shared catalog");
    draw_window(cx);

    let theme = Theme::dark();
    let self_color = theme.series_palette[0];
    let other_color = theme.series_palette[1];

    // 默认两个输出均可见：1 个闭合填充多边形 + 自身线 + other 线。
    let fills = read_scene_polylines(cx, &view, self_color, true);
    assert_eq!(fills.len(), 1, "两个边界可见时恰有 1 个连续填充多边形");
    assert!(fills[0].closed);
    assert_eq!(fills[0].color.a, 0, "填充多边形描边透明（alpha=0）");
    assert_eq!(fills[0].fill.map(|c| c.a), Some(INDICATOR_BAND_FILL_ALPHA));
    assert_eq!(
        fills[0].fill.map(|c| (c.r, c.g, c.b)),
        Some((self_color.r, self_color.g, self_color.b)),
        "填充色取自自身边界色叠加 alpha"
    );
    assert!(fills[0].width.is_finite() && fills[0].width > 0.0);
    assert_eq!(
        fills[0].points.len() % 2,
        0,
        "填充多边形由正向+反向顶点对组成"
    );
    assert!(fills[0].points.len() >= 4);

    let self_lines = read_scene_polylines(cx, &view, self_color, false);
    let other_lines = read_scene_polylines(cx, &view, other_color, false);
    assert_eq!(self_lines.len(), 1);
    assert_eq!(other_lines.len(), 1);
    assert!(
        self_lines.iter().all(|p| p.fill.is_none() && !p.closed)
            && self_lines
                .iter()
                .all(|p| (p.width - INDICATOR_LINE_WIDTH).abs() < 1e-9)
    );
    assert_eq!(self_lines[0].color, self_color);
    assert_eq!(other_lines[0].color, other_color);

    // 边界线 y 坐标断言：self 画上轨常量 BAND_UPPER、other 画下轨常量 BAND_LOWER。
    // 默认非反转价格轴下 BAND_UPPER > BAND_LOWER，上轨在屏幕更上方（y 更小）且两线 y 不同。
    let self_y = self_lines[0].points[0].y;
    let other_y = other_lines[0].points[0].y;
    assert!(
        self_lines[0]
            .points
            .iter()
            .all(|p| (p.y - self_y).abs() < 1e-9),
        "self 边界线是恒定上轨 BAND_UPPER 的水平线"
    );
    assert!(
        other_lines[0]
            .points
            .iter()
            .all(|p| (p.y - other_y).abs() < 1e-9),
        "other 边界线是恒定下轨 BAND_LOWER 的水平线"
    );
    assert!(
        (self_y - other_y).abs() > 1e-6 && self_y < other_y,
        "上轨 BAND_UPPER({BAND_UPPER}) 对应屏幕 y({self_y}) 应小于下轨 BAND_LOWER({BAND_LOWER}) 对应 y({other_y})"
    );
    // 填充多边形正向顶点贴在 self 上轨 y，反向底边顶点贴在 other 下轨 y，确认上下轨未错位。
    assert!(fills[0].points.iter().any(|p| (p.y - self_y).abs() < 1e-9));
    assert!(fills[0].points.iter().any(|p| (p.y - other_y).abs() < 1e-9));

    // 导出 SVG 同步验证 <polygon>、fill-opacity 与透明描边 stroke-opacity="0"。
    let svg_before = cx
        .update(|_, cx| view.read_with(cx, |view, _| view.export_svg(&SvgExportOptions::default())))
        .expect("exports rendered band scene");
    assert!(svg_before.contains("<polygon"));
    assert!(svg_before.contains("fill-opacity"));
    assert!(svg_before.contains("stroke-opacity=\"0\""));

    // 隐藏 other（Output 1）：填充消失，自身边界线仍在，other 线消失。
    assert!(view.update(cx, |view, cx| view.toggle_indicator_output(id, 1, cx)));
    draw_window(cx);
    assert_eq!(read_scene_polylines(cx, &view, self_color, true).len(), 0);
    assert_eq!(read_scene_polylines(cx, &view, self_color, false).len(), 1);
    assert_eq!(read_scene_polylines(cx, &view, other_color, false).len(), 0);
    let svg_hidden_other = cx
        .update(|_, cx| view.read_with(cx, |view, _| view.export_svg(&SvgExportOptions::default())))
        .expect("exports scene with other hidden");
    assert_eq!(
        svg_before.matches("<polygon").count(),
        svg_hidden_other.matches("<polygon").count() + 1,
        "隐藏 other 后填充 <polygon> 减少 1 个"
    );

    // 恢复 other 可见：填充回来。
    assert!(view.update(cx, |view, cx| view.toggle_indicator_output(id, 1, cx)));
    draw_window(cx);
    assert_eq!(read_scene_polylines(cx, &view, self_color, true).len(), 1);
    assert_eq!(read_scene_polylines(cx, &view, other_color, false).len(), 1);

    // 隐藏 self（Output 0）：填充与自身边界线都不画，只剩 Output 1 的边界线。
    assert!(view.update(cx, |view, cx| view.toggle_indicator_output(id, 0, cx)));
    draw_window(cx);
    assert_eq!(read_scene_polylines(cx, &view, self_color, true).len(), 0);
    assert_eq!(read_scene_polylines(cx, &view, self_color, false).len(), 0);
    assert_eq!(read_scene_polylines(cx, &view, other_color, false).len(), 1);
}

#[gpui::test]
fn step_output_renders_step_polyline_in_view_scene(cx: &mut TestAppContext) {
    let series = make_series(90);
    let catalog = catalog_of(vec![Arc::new(StepDefinition)]);
    let (view, cx) = cx.add_window_view(move |_window, cx| {
        let mut view = KLineChartView::new(series, ChartConfig::single_pane(), Theme::dark(), cx);
        view.set_indicator_catalog(Some(catalog));
        view
    });
    let id = view
        .update(cx, |view, cx| {
            view.create_registered_indicator(PANE, CustomIndicatorKey::new(STEP_DEF_ID, []), cx)
        })
        .expect("creates Step indicator from shared catalog");
    draw_window(cx);

    let step_color = Theme::dark().series_palette[4];
    let polys = read_scene_polylines(cx, &view, step_color, false);
    assert_eq!(polys.len(), 1, "连续阶梯段产出一条非闭合折线");
    assert!(!polys[0].closed && polys[0].fill.is_none());

    let mut has_vertical = false;
    let mut has_horizontal = false;
    for pair in polys[0].points.windows(2) {
        if pair[0].x == pair[1].x && (pair[0].y - pair[1].y).abs() > 1e-9 {
            has_vertical = true;
        }
        if pair[0].y == pair[1].y && (pair[0].x - pair[1].x).abs() > 1e-9 {
            has_horizontal = true;
        }
    }
    assert!(has_vertical, "阶梯折线包含垂直跃迁段（x 不变 y 变）");
    assert!(has_horizontal, "阶梯折线包含水平保持段（y 不变 x 变）");

    // 隐藏 Step 输出后对应折线消失。
    assert!(view.update(cx, |view, cx| view.toggle_indicator_output(id, 0, cx)));
    draw_window(cx);
    assert_eq!(read_scene_polylines(cx, &view, step_color, false).len(), 0);
}

fn read_scene_arc(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
) -> std::sync::Arc<Scene> {
    cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.scene_for_tests()
                .expect("scene cache exists after draw")
        })
    })
}

fn series_quad_colors(scene: &Scene) -> Vec<klinegp_core::Color> {
    scene
        .prims
        .iter()
        .filter(|sp| sp.layer == Layer::Series)
        .filter_map(|sp| match &sp.prim {
            Prim::Quad { color, .. } => Some(*color),
            _ => None,
        })
        .collect()
}

#[gpui::test]
fn view_indicator_output_style_api_and_scene_restoration(cx: &mut TestAppContext) {
    let series = make_series(120);
    let (view, cx) = cx.add_window_view(move |_window, cx| {
        KLineChartView::new(series, ChartConfig::single_pane(), Theme::dark(), cx)
    });
    let id = view
        .update(cx, |view, cx| {
            view.create_indicator(PANE, IndicatorKey::ma(5), cx)
        })
        .expect("creates builtin MA(5)");
    draw_window(cx);

    let theme = Theme::dark();
    let default_color = theme.series_palette[0];
    let baseline_polys = read_scene_polylines(cx, &view, default_color, false);
    assert!(!baseline_polys.is_empty());
    assert!(
        baseline_polys
            .iter()
            .all(|p| p.width == INDICATOR_LINE_WIDTH)
    );

    assert_eq!(
        read_output_style(cx, &view, id, 0),
        Some(IndicatorOutputStyle::default())
    );
    assert_eq!(read_output_style(cx, &view, IndicatorId(9999), 0), None);
    assert_eq!(read_output_style(cx, &view, id, 1), None);

    let override_color = klinegp_core::Color {
        r: 9,
        g: 230,
        b: 140,
        a: 255,
    };
    let style = IndicatorOutputStyle {
        color: Some(override_color),
        line_width: Some(3.5),
    };
    assert!(view.update(cx, |view, cx| {
        view.set_indicator_output_style(id, 0, style, cx)
    }));
    assert_eq!(read_output_style(cx, &view, id, 0), Some(style));
    draw_window(cx);
    draw_window(cx);
    let override_polys = read_scene_polylines(cx, &view, override_color, false);
    assert_eq!(override_polys.len(), baseline_polys.len());
    assert!(override_polys.iter().all(|p| p.width == 3.5));
    assert_eq!(
        read_scene_polylines(cx, &view, default_color, false).len(),
        0,
        "覆盖后原默认色折线不再出现"
    );
    let settled_scene = read_scene_arc(cx, &view);

    // 相同值、未知 id、非法线宽返回 false 且不 bump ui_revision / indicators.revision（缓存不重建）。
    let indicator_revision = read_indicator_revision(cx, &view);
    assert!(!view.update(cx, |view, cx| {
        view.set_indicator_output_style(id, 0, style, cx)
    }));
    assert!(!view.update(cx, |view, cx| {
        view.set_indicator_output_style(IndicatorId(9999), 0, style, cx)
    }));
    for bad_width in [0.4, 8.1, f64::NAN, f64::INFINITY] {
        let bad_style = IndicatorOutputStyle {
            color: Some(override_color),
            line_width: Some(bad_width),
        };
        assert!(!view.update(cx, |view, cx| {
            view.set_indicator_output_style(id, 0, bad_style, cx)
        }));
    }
    draw_window(cx);
    let after_noop_scene = read_scene_arc(cx, &view);
    assert!(
        std::sync::Arc::ptr_eq(&settled_scene, &after_noop_scene),
        "无效/无变化的样式设置不得触发场景重建（ui_revision 未 bump）"
    );
    assert_eq!(read_indicator_revision(cx, &view), indicator_revision);
    assert_eq!(read_output_style(cx, &view, id, 0), Some(style));

    // clear 恢复默认颜色与默认线宽。
    assert!(view.update(cx, |view, cx| view.clear_indicator_output_style(id, 0, cx)));
    assert_eq!(
        read_output_style(cx, &view, id, 0),
        Some(IndicatorOutputStyle::default())
    );
    assert!(!view.update(cx, |view, cx| view.clear_indicator_output_style(id, 0, cx)));
    draw_window(cx);
    let restored_polys = read_scene_polylines(cx, &view, default_color, false);
    assert_eq!(restored_polys.len(), baseline_polys.len());
    assert!(
        restored_polys
            .iter()
            .all(|p| p.width == INDICATOR_LINE_WIDTH)
    );
    assert_eq!(
        read_scene_polylines(cx, &view, override_color, false).len(),
        0
    );
}

#[gpui::test]
fn view_band_fallback_and_other_line_respect_output_style(cx: &mut TestAppContext) {
    let series = make_series(80);
    let catalog = catalog_of(vec![Arc::new(BandDefinition)]);
    let (view, cx) = cx.add_window_view(move |_window, cx| {
        let mut view = KLineChartView::new(series, ChartConfig::single_pane(), Theme::dark(), cx);
        view.set_indicator_catalog(Some(catalog));
        view
    });
    let id = view
        .update(cx, |view, cx| {
            view.create_registered_indicator(PANE, CustomIndicatorKey::new(BAND_DEF_ID, []), cx)
        })
        .expect("creates Band indicator from catalog");
    draw_window(cx);

    let theme = Theme::dark();
    let self_color = theme.series_palette[0];
    let other_color = theme.series_palette[1];
    assert_eq!(read_scene_polylines(cx, &view, self_color, true).len(), 1);
    assert_eq!(read_scene_polylines(cx, &view, self_color, false).len(), 1);
    assert_eq!(read_scene_polylines(cx, &view, other_color, false).len(), 1);

    let custom_self = klinegp_core::Color {
        r: 40,
        g: 210,
        b: 170,
        a: 255,
    };
    let self_style = IndicatorOutputStyle {
        color: Some(custom_self),
        line_width: Some(4.5),
    };
    assert!(view.update(cx, |view, cx| {
        view.set_indicator_output_style(id, 0, self_style, cx)
    }));
    draw_window(cx);

    // other 仍可见：填充与自身线都用 self 的覆盖色。
    assert_eq!(read_scene_polylines(cx, &view, custom_self, true).len(), 1);
    let self_lines = read_scene_polylines(cx, &view, custom_self, false);
    assert_eq!(self_lines.len(), 1);
    assert_eq!(self_lines[0].width, 4.5);

    // other 隐藏：降级只画自身线时仍必须保留 self 的覆盖色与覆盖线宽。
    assert!(view.update(cx, |view, cx| view.toggle_indicator_output(id, 1, cx)));
    draw_window(cx);
    assert_eq!(read_scene_polylines(cx, &view, custom_self, true).len(), 0);
    assert_eq!(read_scene_polylines(cx, &view, self_color, false).len(), 0);
    let fallback_lines = read_scene_polylines(cx, &view, custom_self, false);
    assert_eq!(fallback_lines.len(), 1, "降级路径自身线不能被覆盖色漏画");
    assert_eq!(fallback_lines[0].width, 4.5);

    // other 自身的 Line 样式覆盖在隐藏时不显示，恢复可见后生效。
    let custom_other = klinegp_core::Color {
        r: 230,
        g: 80,
        b: 190,
        a: 255,
    };
    let other_style = IndicatorOutputStyle {
        color: Some(custom_other),
        line_width: Some(2.5),
    };
    assert!(view.update(cx, |view, cx| view.set_indicator_output_style(
        id,
        1,
        other_style,
        cx
    )));
    draw_window(cx);
    assert_eq!(
        read_scene_polylines(cx, &view, custom_other, false).len(),
        0
    );

    assert!(view.update(cx, |view, cx| view.toggle_indicator_output(id, 1, cx)));
    draw_window(cx);
    let other_lines = read_scene_polylines(cx, &view, custom_other, false);
    assert_eq!(other_lines.len(), 1);
    assert_eq!(other_lines[0].width, 2.5);
    assert_eq!(read_scene_polylines(cx, &view, other_color, false).len(), 0);

    // 清除覆盖后两个边界恢复默认颜色与默认线宽。
    assert!(view.update(cx, |view, cx| view.clear_indicator_output_style(id, 0, cx)));
    assert!(view.update(cx, |view, cx| view.clear_indicator_output_style(id, 1, cx)));
    draw_window(cx);
    assert_eq!(read_scene_polylines(cx, &view, custom_self, true).len(), 0);
    assert_eq!(
        read_scene_polylines(cx, &view, custom_other, false).len(),
        0
    );
    let default_self_lines = read_scene_polylines(cx, &view, self_color, false);
    let default_other_lines = read_scene_polylines(cx, &view, other_color, false);
    assert_eq!(default_self_lines.len(), 1);
    assert_eq!(default_self_lines[0].width, INDICATOR_LINE_WIDTH);
    assert_eq!(default_other_lines.len(), 1);
    assert_eq!(default_other_lines[0].width, INDICATOR_LINE_WIDTH);
    assert_eq!(read_scene_polylines(cx, &view, self_color, true).len(), 1);
}

const CIRCLE_DEF_ID: &str = "acme.catalog-circle-style";

struct CircleIndicator {
    outputs: Vec<OutputSpec>,
}

struct CircleState;

impl IndicatorState for CircleState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        out[0] = bar.close;
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(Self)
    }
}

impl Indicator for CircleIndicator {
    fn outputs(&self) -> &[OutputSpec] {
        &self.outputs
    }

    fn warmup(&self) -> usize {
        0
    }

    fn create_state(&self) -> Box<dyn IndicatorState> {
        Box::new(CircleState)
    }
}

struct CircleDefinition;

impl IndicatorDefinition for CircleDefinition {
    fn id(&self) -> &str {
        CIRCLE_DEF_ID
    }

    fn name(&self) -> &str {
        "CATALOG_CIRCLE"
    }

    fn build(&self, _params: &IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError> {
        Ok(Box::new(CircleIndicator {
            outputs: vec![OutputSpec {
                id: OutputId(0),
                name: "DOT".into(),
                draw: OutputDraw::Circle,
                color: OutputColor::Rising,
            }],
        }))
    }
}

fn read_series_quad_colors(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
) -> Vec<klinegp_core::Color> {
    cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.scene_for_tests()
                .map(|scene| series_quad_colors(&scene))
                .unwrap_or_default()
        })
    })
}

fn read_output_style(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    id: IndicatorId,
    output: usize,
) -> Option<IndicatorOutputStyle> {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.indicator_output_style(id, output)))
}

fn read_indicator_revision(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> u64 {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.indicators().revision()))
}

#[gpui::test]
fn view_step_dispatch_uses_output_style(cx: &mut TestAppContext) {
    let custom_color = klinegp_core::Color {
        r: 190,
        g: 60,
        b: 240,
        a: 255,
    };
    let series = make_series(90);
    let step_catalog = catalog_of(vec![Arc::new(StepDefinition)]);
    let (view, cx) = cx.add_window_view(move |_window, cx| {
        let mut view = KLineChartView::new(series, ChartConfig::single_pane(), Theme::dark(), cx);
        view.set_indicator_catalog(Some(step_catalog));
        view
    });
    let id = view
        .update(cx, |view, cx| {
            view.create_registered_indicator(PANE, CustomIndicatorKey::new(STEP_DEF_ID, []), cx)
        })
        .expect("creates Step indicator");
    assert!(view.update(cx, |view, cx| {
        view.set_indicator_output_style(
            id,
            0,
            IndicatorOutputStyle {
                color: Some(custom_color),
                line_width: Some(2.75),
            },
            cx,
        )
    }));
    draw_window(cx);
    let step_lines = read_scene_polylines(cx, &view, custom_color, false);
    assert_eq!(step_lines.len(), 1);
    assert_eq!(step_lines[0].width, 2.75);
}

#[gpui::test]
fn view_histogram_dispatch_uses_output_style(cx: &mut TestAppContext) {
    let custom_color = klinegp_core::Color {
        r: 190,
        g: 60,
        b: 240,
        a: 255,
    };
    // OHLC 主图无实体 Quad，Layer::Series 的 Quad 全部来自 VOL 柱。
    let series = make_series(90);
    let (view, cx) = cx.add_window_view(move |_window, cx| {
        let mut config = ChartConfig::single_pane();
        config.chart_style = klinegp_core::ChartStyle::Ohlc;
        KLineChartView::new(series, config, Theme::dark(), cx)
    });
    let id = view
        .update(cx, |view, cx| {
            view.create_indicator(PANE, IndicatorKey::vol(), cx)
        })
        .expect("creates VOL indicator");
    draw_window(cx);
    let base_quads = read_series_quad_colors(cx, &view);
    assert!(!base_quads.is_empty());

    assert!(view.update(cx, |view, cx| {
        view.set_indicator_output_style(
            id,
            0,
            IndicatorOutputStyle {
                color: Some(custom_color),
                line_width: Some(6.0),
            },
            cx,
        )
    }));
    draw_window(cx);
    let styled_quads = read_series_quad_colors(cx, &view);
    assert_eq!(
        styled_quads.len(),
        base_quads.len(),
        "Histogram 不受 line_width 影响"
    );
    assert!(styled_quads.iter().all(|&c| c == custom_color));
}

#[gpui::test]
fn view_circle_dispatch_uses_output_style(cx: &mut TestAppContext) {
    let custom_color = klinegp_core::Color {
        r: 190,
        g: 60,
        b: 240,
        a: 255,
    };
    let series = make_series(90);
    let circle_catalog = catalog_of(vec![Arc::new(CircleDefinition)]);
    let (view, cx) = cx.add_window_view(move |_window, cx| {
        let mut config = ChartConfig::single_pane();
        config.chart_style = klinegp_core::ChartStyle::Ohlc;
        let mut view = KLineChartView::new(series, config, Theme::dark(), cx);
        view.set_indicator_catalog(Some(circle_catalog));
        view
    });
    let id = view
        .update(cx, |view, cx| {
            view.create_registered_indicator(PANE, CustomIndicatorKey::new(CIRCLE_DEF_ID, []), cx)
        })
        .expect("creates Circle indicator");
    draw_window(cx);
    let base_quads = read_series_quad_colors(cx, &view);
    assert!(!base_quads.is_empty());

    assert!(view.update(cx, |view, cx| {
        view.set_indicator_output_style(
            id,
            0,
            IndicatorOutputStyle {
                color: Some(custom_color),
                line_width: Some(6.0),
            },
            cx,
        )
    }));
    draw_window(cx);
    let styled_quads = read_series_quad_colors(cx, &view);
    assert_eq!(styled_quads.len(), base_quads.len());
    assert!(styled_quads.iter().all(|&c| c == custom_color));
}

#[gpui::test]
fn view_indicator_snapshots_reflect_live_state_without_side_effects(cx: &mut TestAppContext) {
    let series = make_series(80);
    let catalog = catalog_of(vec![Arc::new(LineDef::catalog(SHARED_ID, "SHARED", 0.0))]);
    let (view, cx) = cx.add_window_view(move |_window, cx| {
        let mut view = KLineChartView::new(series, ChartConfig::single_pane(), Theme::dark(), cx);
        view.set_indicator_catalog(Some(catalog));
        view
    });

    let secondary_axis = YAxisId(5);
    assert!(view.update(cx, |view, cx| {
        view.add_y_axis(
            PANE,
            YAxis::new(secondary_axis, YAxisSide::Left, PriceScaleMode::Linear),
            cx,
        )
    }));
    let ma_id = view
        .update(cx, |view, cx| {
            view.create_indicator_on_axis(PANE, IndicatorKey::ma(10), Some(secondary_axis), cx)
        })
        .expect("creates main pane MA on secondary axis");
    let (sub_pane, boll_id) = view
        .update(cx, |view, cx| {
            view.create_indicator_pane(IndicatorKey::boll(20, 2.0), PaneInsert::End, cx)
        })
        .expect("creates BOLL in a new indicator pane");
    let custom_id = view
        .update(cx, |view, cx| {
            view.create_registered_indicator(
                sub_pane,
                CustomIndicatorKey::new(SHARED_ID, [1.25]),
                cx,
            )
        })
        .expect("creates custom indicator from catalog in sub pane");

    // 本地注册表注册的自定义指标（独立 id，与目录自定义并存）。
    const LOCAL_ONLY_ID: &str = "acme.local-only-line";
    view.update(cx, |view, _| {
        view.register_indicator(Arc::new(LineDef::local(LOCAL_ONLY_ID, "LOCAL_ONLY", 0.0)))
            .expect("local definition registers");
    });
    let local_custom_id = view
        .update(cx, |view, cx| {
            view.create_registered_indicator(
                PANE,
                CustomIndicatorKey::new(LOCAL_ONLY_ID, [1.5]),
                cx,
            )
        })
        .expect("creates local registry custom indicator");

    // 改参：内置走 set_indicator_key，自定义走 set_registered_indicator_params。
    assert!(view.update(cx, |view, cx| {
        view.set_indicator_key(ma_id, IndicatorKey::ma(30), cx)
    }));
    let updated_custom_key = CustomIndicatorKey::new(SHARED_ID, [2.75]);
    assert_eq!(
        view.update(cx, |view, cx| {
            view.set_registered_indicator_params(custom_id, updated_custom_key.clone(), cx)
        }),
        Ok(true)
    );
    assert_eq!(
        view.update(cx, |view, cx| {
            view.set_registered_indicator_params(
                local_custom_id,
                CustomIndicatorKey::new(LOCAL_ONLY_ID, [2.0]),
                cx,
            )
        }),
        Ok(true)
    );

    // 部分可见性切换与部分样式覆盖。
    assert!(view.update(cx, |view, cx| view.toggle_indicator_output(boll_id, 1, cx)));
    let boll_style = IndicatorOutputStyle {
        color: Some(klinegp_core::Color {
            r: 11,
            g: 200,
            b: 120,
            a: 255,
        }),
        line_width: Some(2.5),
    };
    let ma_style = IndicatorOutputStyle {
        color: Some(klinegp_core::Color {
            r: 220,
            g: 90,
            b: 40,
            a: 255,
        }),
        line_width: None,
    };
    assert!(view.update(cx, |view, cx| {
        view.set_indicator_output_style(boll_id, 2, boll_style, cx)
    }));
    assert!(view.update(cx, |view, cx| {
        view.set_indicator_output_style(ma_id, 0, ma_style, cx)
    }));
    let local_style = IndicatorOutputStyle {
        color: Some(klinegp_core::Color {
            r: 50,
            g: 120,
            b: 230,
            a: 255,
        }),
        line_width: Some(1.75),
    };
    assert!(view.update(cx, |view, cx| {
        view.set_indicator_output_style(local_custom_id, 0, local_style, cx)
    }));

    draw_window(cx);
    let scene_before = read_scene_arc(cx, &view);
    let revision_before = read_indicator_revision(cx, &view);

    let snapshots = cx.update(|_, cx| view.read_with(cx, |view, _| view.indicator_snapshots()));
    assert_eq!(snapshots.len(), 4);

    assert_eq!(snapshots[0].pane, PANE);
    assert_eq!(snapshots[0].y_axis_id, Some(secondary_axis));
    assert_eq!(
        snapshots[0].spec,
        IndicatorSnapshotSpec::Builtin {
            kind: IndicatorKind::Ma,
            params: vec![30.0],
        }
    );

    assert_eq!(snapshots[1].pane, sub_pane);
    assert_eq!(
        snapshots[1].spec,
        IndicatorSnapshotSpec::Builtin {
            kind: IndicatorKind::Boll,
            params: vec![20.0, 2.0],
        }
    );
    assert_eq!(snapshots[1].outputs_len(), 3);
    assert!(snapshots[1].is_visible(0));
    assert!(!snapshots[1].is_visible(1));
    assert!(snapshots[1].is_visible(2));
    assert_eq!(snapshots[1].output_style(2), boll_style);
    assert_eq!(
        snapshots[1].output_style(0),
        IndicatorOutputStyle::default()
    );
    assert_eq!(
        snapshots[1].output_style(99),
        IndicatorOutputStyle::default()
    );
    assert!(!snapshots[1].is_visible(99));

    assert_eq!(snapshots[2].pane, sub_pane);
    assert_eq!(
        snapshots[2].spec,
        IndicatorSnapshotSpec::Custom {
            definition: IndicatorDefId::from(SHARED_ID),
            params: vec![2.75],
        }
    );
    assert_eq!(snapshots[2].spec.builtin_key(), None);

    assert_eq!(snapshots[3].pane, PANE);
    assert_eq!(snapshots[3].y_axis_id, None);
    assert_eq!(
        snapshots[3].spec,
        IndicatorSnapshotSpec::Custom {
            definition: IndicatorDefId::from(LOCAL_ONLY_ID),
            params: vec![2.0],
        }
    );
    assert_eq!(snapshots[3].spec.builtin_key(), None);
    assert_eq!(snapshots[3].outputs_len(), 1);
    assert!(snapshots[3].is_visible(0));
    assert_eq!(snapshots[3].output_style(0), local_style);

    // 每个实例与每个输出的 visible / style 均与 View 当前状态一致（顺序与 entries 插入顺序一致）。
    cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            assert_eq!(snapshots.len(), view.indicators().entries().len());
            for (snapshot, entry) in snapshots.iter().zip(view.indicators().entries()) {
                assert_eq!(snapshot.pane, entry.pane());
                assert_eq!(snapshot.y_axis_id, entry.y_axis_id());
                assert_eq!(snapshot.spec.to_indicator_spec(), *entry.spec());
                assert_eq!(snapshot.outputs_len(), entry.outputs().len());
                for index in 0..entry.outputs().len() {
                    assert_eq!(snapshot.is_visible(index), entry.is_visible(index));
                    assert_eq!(
                        snapshot.is_visible(index),
                        view.indicators().is_visible(entry.id(), index)
                    );
                    assert_eq!(
                        Some(snapshot.output_style(index)),
                        view.indicator_output_style(entry.id(), index)
                    );
                }
            }
        })
    });
    assert_eq!(snapshots[0].output_style(0), ma_style);

    // 只读无副作用：不 bump revision、不失效已缓存的 Scene。
    let scene_after = cx
        .update(|_, cx| {
            view.read_with(cx, |view, _| {
                let second = view.indicator_snapshots();
                assert_eq!(second, snapshots);
                view.scene_for_tests()
            })
        })
        .expect("read-only snapshot keeps scene cache");
    assert!(Arc::ptr_eq(&scene_before, &scene_after));
    assert_eq!(read_indicator_revision(cx, &view), revision_before);
}

#[gpui::test]
fn indicator_snapshots_json_roundtrip_builtin_and_custom(cx: &mut TestAppContext) {
    let series = make_series(48);
    let catalog = catalog_of(vec![Arc::new(LineDef::catalog(SHARED_ID, "SHARED", 0.0))]);
    let view = new_view(cx, &series);

    assert!(update_view(cx, &view, |view, _| {
        view.set_indicator_catalog(Some(catalog))
    }));
    let boll_id = update_view(cx, &view, |view, cx| {
        view.create_indicator(PANE, IndicatorKey::boll(20, 2.0), cx)
    })
    .expect("creates builtin BOLL");
    let custom_id = update_view(cx, &view, |view, cx| {
        view.create_registered_indicator(PANE, CustomIndicatorKey::new(SHARED_ID, [1.75]), cx)
    })
    .expect("creates catalog custom indicator");

    update_view(cx, &view, |view, cx| {
        assert!(view.toggle_indicator_output(boll_id, 0, cx));
        view.set_indicator_output_style(
            boll_id,
            1,
            IndicatorOutputStyle {
                color: None,
                line_width: Some(3.25),
            },
            cx,
        );
        view.set_indicator_output_style(
            custom_id,
            0,
            IndicatorOutputStyle {
                color: Some(klinegp_core::Color {
                    r: 77,
                    g: 88,
                    b: 99,
                    a: 255,
                }),
                line_width: None,
            },
            cx,
        );
    });

    // 从未绘制过的 View（scene_cache 为 None）调用快照同样无副作用。
    assert!(read_view(cx, &view, |view| view
        .scene_for_tests()
        .is_none()));
    let snapshots = read_view(cx, &view, |view| view.indicator_snapshots());
    assert!(read_view(cx, &view, |view| view
        .scene_for_tests()
        .is_none()));
    assert_eq!(snapshots.len(), 2);
    let json = serde_json::to_string(&snapshots).unwrap();
    assert!(json.contains("\"type\":\"builtin\""), "JSON: {json}");
    assert!(json.contains("\"type\":\"custom\""), "JSON: {json}");
    assert!(json.contains("\"definition\""), "JSON: {json}");

    let decoded: Vec<IndicatorSnapshot> = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, snapshots);

    read_view(cx, &view, |view| {
        for snapshot in &decoded {
            let matching_entry = view
                .indicators()
                .entries()
                .iter()
                .find(|entry| {
                    entry.pane() == snapshot.pane
                        && *entry.spec() == snapshot.spec.to_indicator_spec()
                })
                .expect("restored spec matches an existing entry");
            assert_eq!(snapshot.spec.to_indicator_spec(), *matching_entry.spec());
        }
    });
}

#[gpui::test]
fn output_style_change_invalidates_svg_export_until_redrawn(cx: &mut TestAppContext) {
    let series = make_series(100);
    let (view, cx) = cx.add_window_view(move |_window, cx| {
        KLineChartView::new(series, ChartConfig::single_pane(), Theme::dark(), cx)
    });
    let id = view
        .update(cx, |view, cx| {
            view.create_indicator(PANE, IndicatorKey::ma(5), cx)
        })
        .expect("creates MA(5)");
    draw_window(cx);

    let export = |view: &KLineChartView| view.export_svg(&SvgExportOptions::default());
    let initial_svg = cx
        .update(|_, cx| view.read_with(cx, |view, _| export(view)))
        .expect("initial draw allows svg export");

    let override_color = klinegp_core::Color {
        r: 9,
        g: 230,
        b: 140,
        a: 255,
    };
    let style = IndicatorOutputStyle {
        color: Some(override_color),
        line_width: Some(2.5),
    };

    // 在 update_entity 闭包内同步读取（GPUI 测试宿主尚未重绘窗口）：缓存已清空，export_svg 返回 NotRendered。
    let (cache_cleared, immediate_export) = view.update(cx, |view, cx| {
        assert!(view.set_indicator_output_style(id, 0, style, cx));
        (view.scene_for_tests().is_none(), export(view))
    });
    assert!(cache_cleared, "成功设置样式后 scene_cache 应立即清空");
    assert_eq!(immediate_export, Err(SvgExportError::NotRendered));

    // 若测试宿主在闭包返回后触发了即时重绘，导出的也必须是新颜色而非旧样式 SVG。
    if let Ok(immediate_svg) = cx.update(|_, cx| view.read_with(cx, |view, _| export(view))) {
        assert!(immediate_svg.contains("stroke=\"#09e68c\""));
    }

    draw_window(cx);
    let svg = cx
        .update(|_, cx| view.read_with(cx, |view, _| export(view)))
        .expect("exports svg after redraw");
    assert!(
        svg.contains("stroke=\"#09e68c\""),
        "重绘后的 SVG 应包含覆盖颜色 #09e68c"
    );
    assert_ne!(svg, initial_svg);
    let settled_scene = read_scene_arc(cx, &view);

    // 与当前样式相同返回 false：缓存不被清掉，未 draw 也仍能导出同一帧 SVG。
    let noop_svg = view.update(cx, |view, cx| {
        assert!(!view.set_indicator_output_style(id, 0, style, cx));
        export(view)
    });
    assert_eq!(noop_svg.as_ref().ok(), Some(&svg));
    let svg_unchanged = cx
        .update(|_, cx| view.read_with(cx, |view, _| export(view)))
        .expect("no-op style set keeps existing svg cache");
    assert_eq!(svg_unchanged, svg);
    let cached_after_noop = cx
        .update(|_, cx| view.read_with(cx, |view, _| view.scene_for_tests()))
        .expect("no-op style set keeps scene cache");
    assert!(Arc::ptr_eq(&settled_scene, &cached_after_noop));
}
