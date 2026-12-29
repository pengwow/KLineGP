//! `OutputDraw::Step` 与 `OutputDraw::Band` 的输出校验、场景几何、LOD 摘要一致性与 SVG 导出测试。

use std::sync::Arc;

use klinegp_core::indicator::{
    Indicator, IndicatorBuildError, IndicatorCatalog, IndicatorCatalogBuilder, IndicatorDefId,
    IndicatorDefinition, IndicatorDefinitionError, IndicatorOutputStyle, IndicatorParamSpec,
    IndicatorParams, IndicatorRegistry, IndicatorRuntime, IndicatorSpec, IndicatorState,
    OutputBlocks, OutputColor, OutputDraw, OutputId, OutputSpec,
};
use klinegp_core::{
    Bar, Color, CustomIndicatorKey, INDICATOR_BAND_DENSE_BAR_WIDTH, INDICATOR_BAND_FILL_ALPHA,
    INDICATOR_LINE_WIDTH, Period, Point, PriceScale, PriceScaleMode, Prim, Rect, Scene,
    SceneBuilder, Series, SvgExportOptions, Theme, Viewport, build_indicator_band,
    build_indicator_band_with_blocks, build_indicator_lines, build_indicator_step,
    build_indicator_step_with_blocks, export_scene_svg, index_to_x, price_to_y,
};

const BASE_TS: i64 = 1_704_067_200_000;
const STEP_MS: i64 = 60_000;

fn output_spec(index: usize, draw: OutputDraw) -> OutputSpec {
    OutputSpec {
        id: OutputId(index),
        name: format!("OUT{index}").into(),
        draw,
        color: OutputColor::Palette(index as u8),
    }
}

struct StaticIndicator {
    outputs: Vec<OutputSpec>,
}

impl Indicator for StaticIndicator {
    fn outputs(&self) -> &[OutputSpec] {
        &self.outputs
    }

    fn warmup(&self) -> usize {
        0
    }

    fn create_state(&self) -> Box<dyn IndicatorState> {
        Box::new(StaticState {
            len: self.outputs.len(),
        })
    }
}

struct StaticState {
    len: usize,
}

impl IndicatorState for StaticState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        for slot in out.iter_mut().take(self.len) {
            *slot = bar.close;
        }
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(Self { len: self.len })
    }
}

struct StaticOutputsDef {
    id: &'static str,
    outputs: Vec<OutputSpec>,
}

impl IndicatorDefinition for StaticOutputsDef {
    fn id(&self) -> &str {
        self.id
    }

    fn name(&self) -> &str {
        "STATIC"
    }

    fn build(&self, _params: &IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError> {
        Ok(Box::new(StaticIndicator {
            outputs: self.outputs.clone(),
        }))
    }
}

/// 参数为 0 时输出合法（默认参数注册通过），为 1/2 时分别构造自引用/越界 Band，
/// 用来验证运行时 `build` 路径同样执行输出校验而非只在校验注册期生效。
struct ParamBandDef;

const PARAM_BAND_SPECS: [IndicatorParamSpec; 1] =
    [IndicatorParamSpec::integer("模式", 0.0, 0.0, 2.0)];

impl IndicatorDefinition for ParamBandDef {
    fn id(&self) -> &str {
        "demo.param-band"
    }

    fn name(&self) -> &str {
        "PARAM_BAND"
    }

    fn parameters(&self) -> &'static [IndicatorParamSpec] {
        &PARAM_BAND_SPECS
    }

    fn build(&self, params: &IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError> {
        let mode = params.as_slice().first().copied().unwrap_or(0.0) as i32;
        let draws = match mode {
            0 => vec![OutputDraw::Band { other: OutputId(1) }, OutputDraw::Line],
            1 => vec![OutputDraw::Band { other: OutputId(0) }],
            _ => vec![OutputDraw::Band { other: OutputId(3) }, OutputDraw::Line],
        };
        let outputs = draws
            .into_iter()
            .enumerate()
            .map(|(index, draw)| output_spec(index, draw))
            .collect();
        Ok(Box::new(StaticIndicator { outputs }))
    }
}

fn assert_invalid_outputs_rejected(outputs: Vec<OutputSpec>) {
    let def_id = "demo.invalid-band";
    let def = Arc::new(StaticOutputsDef {
        id: def_id,
        outputs,
    });
    let baseline_id = "demo.baseline";

    let mut registry = IndicatorRegistry::new();
    registry
        .register(Arc::new(StaticOutputsDef {
            id: baseline_id,
            outputs: vec![output_spec(0, OutputDraw::Line)],
        }))
        .expect("baseline definition registers");
    let err = registry
        .register(def.clone())
        .expect_err("invalid Band outputs must be rejected by registry");
    assert!(
        matches!(err, IndicatorDefinitionError::Invalid(ref message) if message.contains("band")),
        "expected band Invalid error, got {err:?}"
    );
    assert_eq!(registry.len(), 1, "失败注册不写入也不覆盖已有定义");
    assert!(registry.definition(&IndicatorDefId::from(def_id)).is_none());

    let mut builder = IndicatorCatalog::builder();
    builder
        .register(Arc::new(StaticOutputsDef {
            id: baseline_id,
            outputs: vec![output_spec(0, OutputDraw::Line)],
        }))
        .expect("baseline definition registers in catalog builder");
    let err = builder
        .register(def)
        .expect_err("invalid Band outputs must be rejected by catalog builder");
    assert!(
        matches!(err, IndicatorDefinitionError::Invalid(ref message) if message.contains("band")),
        "expected band Invalid error from catalog builder, got {err:?}"
    );
    let catalog = builder.build();
    assert_eq!(catalog.len(), 1);
    assert!(catalog.get(&IndicatorDefId::from(def_id)).is_none());
}

#[test]
fn band_other_validation_rejects_self_out_of_range_and_non_line_step_targets() {
    let cases = [
        // 自引用
        vec![OutputDraw::Band { other: OutputId(0) }],
        // other 下标恰好等于输出长度
        vec![OutputDraw::Band { other: OutputId(1) }],
        // other 下标明显越界
        vec![OutputDraw::Band { other: OutputId(2) }, OutputDraw::Line],
        vec![
            OutputDraw::Band {
                other: OutputId(99),
            },
            OutputDraw::Line,
        ],
        // other 为 Histogram / Circle / Band（即便对方的 Band 自身引用合法 Line）
        vec![
            OutputDraw::Band { other: OutputId(1) },
            OutputDraw::Histogram,
        ],
        vec![OutputDraw::Band { other: OutputId(1) }, OutputDraw::Circle],
        vec![
            OutputDraw::Band { other: OutputId(1) },
            OutputDraw::Band { other: OutputId(2) },
            OutputDraw::Line,
        ],
    ];
    for draws in cases {
        let outputs = draws
            .into_iter()
            .enumerate()
            .map(|(index, draw)| output_spec(index, draw))
            .collect();
        assert_invalid_outputs_rejected(outputs);
    }
}

#[test]
fn band_other_accepts_line_and_step_in_registry_and_catalog() {
    for (suffix, other_draw) in [("line", OutputDraw::Line), ("step", OutputDraw::Step)] {
        let def_id: &'static str = match suffix {
            "line" => "demo.band-line",
            _ => "demo.band-step",
        };
        let def = Arc::new(StaticOutputsDef {
            id: def_id,
            outputs: vec![
                output_spec(0, OutputDraw::Band { other: OutputId(1) }),
                output_spec(1, other_draw),
            ],
        });

        let mut registry = IndicatorRegistry::new();
        registry
            .register(def.clone())
            .expect("Line/Step target registers in registry");
        let key = CustomIndicatorKey::new(def_id, []);
        assert!(registry.build(&key).is_ok());

        let mut builder = IndicatorCatalogBuilder::new();
        builder
            .register(def)
            .expect("Line/Step target registers in catalog builder");
        let catalog = builder.build();
        assert!(catalog.build(&key).is_ok());
    }
}

#[test]
fn runtime_build_also_rejects_invalid_band_outputs() {
    let mut registry = IndicatorRegistry::new();
    registry
        .register(Arc::new(ParamBandDef))
        .expect("default mode 0 is valid and registers");
    let mut builder = IndicatorCatalog::builder();
    builder
        .register(Arc::new(ParamBandDef))
        .expect("default mode 0 is valid in catalog");
    let catalog = builder.build();

    for mode in [1.0, 2.0] {
        let key = CustomIndicatorKey::new("demo.param-band", [mode]);
        assert!(
            matches!(
                registry.build(&key),
                Err(IndicatorBuildError::Invalid(ref message)) if message.contains("band")
            ),
            "registry.build must validate outputs for mode {mode}"
        );
        assert!(
            matches!(
                catalog.build(&key),
                Err(IndicatorBuildError::Invalid(ref message)) if message.contains("band")
            ),
            "catalog.build must validate outputs for mode {mode}"
        );
    }
}

fn linear_scale(min: f64, max: f64) -> PriceScale {
    PriceScale {
        reverse: false,
        mode: PriceScaleMode::Linear,
        min,
        max,
        top_pad_ratio: 0.0,
        bottom_pad_ratio: 0.0,
        reference_price: None,
    }
}

fn viewport(right: f64, bar_width: f64) -> Viewport {
    Viewport {
        right,
        bar_width,
        right_padding_ratio: 0.0,
    }
}

fn step_spec(color: u8) -> OutputSpec {
    OutputSpec {
        id: OutputId(0),
        name: "STEP".into(),
        draw: OutputDraw::Step,
        color: OutputColor::Palette(color),
    }
}

struct PolySnapshot {
    points: Vec<Point>,
    width: f64,
    color: Color,
    closed: bool,
    fill: Option<Color>,
}

fn collect_polylines(scene: &Scene) -> Vec<PolySnapshot> {
    scene
        .prims
        .iter()
        .filter_map(|scene_prim| match &scene_prim.prim {
            Prim::Polyline {
                points,
                width,
                color,
                closed,
                fill,
            } => Some(PolySnapshot {
                points: points.to_vec(),
                width: *width,
                color: *color,
                closed: *closed,
                fill: *fill,
            }),
            _ => None,
        })
        .collect()
}

fn assert_points_near(actual: &[Point], expected: &[(f64, f64)]) {
    assert_eq!(
        actual.len(),
        expected.len(),
        "point count mismatch: actual {actual:?}, expected {expected:?}"
    );
    for (index, (point, (x, y))) in actual.iter().zip(expected.iter()).enumerate() {
        assert!(
            (point.x - x).abs() < 1e-9 && (point.y - y).abs() < 1e-9,
            "point #{index} mismatch: actual {point:?}, expected ({x}, {y})"
        );
    }
}

#[test]
fn step_expands_horizontal_then_vertical_and_line_stays_unchanged() {
    let plot = Rect::new(0.0, 0.0, 400.0, 200.0);
    let scale = linear_scale(0.0, 100.0);
    let theme = Theme::dark();
    let vp = viewport(10.0, 10.0);
    let values = [10.0, 20.0, 20.0, 30.0];

    let mut step_builder = SceneBuilder::new();
    let step_count = build_indicator_step(
        &mut step_builder,
        &vp,
        plot,
        &scale,
        &values,
        &step_spec(1),
        IndicatorOutputStyle::default(),
        &theme,
    );
    let step_scene = step_builder.finish();
    assert_eq!(step_count, 1);
    assert_eq!(step_scene.prims.len(), 1);
    let polys = collect_polylines(&step_scene);
    assert_eq!(polys.len(), 1);
    let poly = &polys[0];
    assert!(!poly.closed);
    assert_eq!(poly.fill, None);
    assert!((poly.width - INDICATOR_LINE_WIDTH).abs() < 1e-12);

    let x = |index: usize| index_to_x(&vp, index as f64, plot);
    let y = |value: f64| price_to_y(&scale, value, plot);
    // 相邻点 (10->20) 展开为 (x1,y10)->(x1,y20)，y 相等处不插多余垂直点。
    assert_points_near(
        &poly.points,
        &[
            (x(0), y(10.0)),
            (x(1), y(10.0)),
            (x(1), y(20.0)),
            (x(2), y(20.0)),
            (x(3), y(20.0)),
            (x(3), y(30.0)),
        ],
    );
    for pair in poly.points.windows(2) {
        assert_ne!(pair[0], pair[1], "相邻顶点不得完全重合产生零长度段");
    }

    // Line 路径对照：相同输入仍是 4 个原始顶点，未因复用实现而改变。
    let line_spec = output_spec(0, OutputDraw::Line);
    let mut line_builder = SceneBuilder::new();
    let line_count = build_indicator_lines(
        &mut line_builder,
        &vp,
        plot,
        &scale,
        &values,
        &line_spec,
        &theme,
    );
    let line_scene = line_builder.finish();
    assert_eq!(line_count, 1);
    let line_polys = collect_polylines(&line_scene);
    assert_eq!(line_polys.len(), 1);
    assert_points_near(
        &line_polys[0].points,
        &[
            (x(0), y(10.0)),
            (x(1), y(20.0)),
            (x(2), y(20.0)),
            (x(3), y(30.0)),
        ],
    );
    assert_ne!(line_polys[0].points, poly.points);
}

#[test]
fn step_breaks_on_nan_and_skips_single_point_segments() {
    let plot = Rect::new(0.0, 0.0, 400.0, 200.0);
    let scale = linear_scale(0.0, 100.0);
    let theme = Theme::dark();
    let vp = viewport(10.0, 10.0);
    let values = [10.0, 20.0, f64::NAN, 50.0, f64::NAN, 30.0, 40.0];

    let mut builder = SceneBuilder::new();
    let count = build_indicator_step(
        &mut builder,
        &vp,
        plot,
        &scale,
        &values,
        &step_spec(2),
        IndicatorOutputStyle::default(),
        &theme,
    );
    let scene = builder.finish();
    assert_eq!(count, 2, "单点段不绘制，两个有效双点段各生成一条 Polyline");
    let polys = collect_polylines(&scene);
    assert_eq!(polys.len(), 2);

    let x = |index: usize| index_to_x(&vp, index as f64, plot);
    let y = |value: f64| price_to_y(&scale, value, plot);
    assert_points_near(
        &polys[0].points,
        &[(x(0), y(10.0)), (x(1), y(10.0)), (x(1), y(20.0))],
    );
    assert_points_near(
        &polys[1].points,
        &[(x(5), y(30.0)), (x(6), y(30.0)), (x(6), y(40.0))],
    );

    let all_nan = [f64::NAN; 4];
    let mut nan_builder = SceneBuilder::new();
    assert_eq!(
        build_indicator_step(
            &mut nan_builder,
            &vp,
            plot,
            &scale,
            &all_nan,
            &step_spec(0),
            IndicatorOutputStyle::default(),
            &theme,
        ),
        0
    );
}

fn pseudo_random_step_values(len: usize) -> Vec<f64> {
    let mut state = 0x1234_5678_9ABC_DEF0u64;
    let mut values: Vec<f64> = (0..len)
        .map(|_| {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((state >> 33) % 100_000) as f64 / 100.0 - 50.0
        })
        .collect();
    for (index, value) in values.iter_mut().enumerate() {
        if index % 53 == 0 {
            *value = f64::NAN;
        } else if index % 211 == 7 {
            *value = f64::INFINITY;
        }
    }
    values
}

struct SliceIndicator {
    data: Arc<Vec<f64>>,
    spec: OutputSpec,
}

impl Indicator for SliceIndicator {
    fn outputs(&self) -> &[OutputSpec] {
        std::slice::from_ref(&self.spec)
    }

    fn warmup(&self) -> usize {
        0
    }

    fn create_state(&self) -> Box<dyn IndicatorState> {
        Box::new(SliceState {
            index: 0,
            data: Arc::clone(&self.data),
        })
    }
}

struct SliceState {
    index: usize,
    data: Arc<Vec<f64>>,
}

impl IndicatorState for SliceState {
    fn step(&mut self, _bar: &Bar, out: &mut [f64]) {
        out[0] = self.data.get(self.index).copied().unwrap_or(f64::NAN);
        self.index += 1;
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(Self {
            index: self.index,
            data: Arc::clone(&self.data),
        })
    }
}

/// 外部集成测试不能调用 `pub(crate) OutputBlocks::refresh`，
/// 通过 `IndicatorRuntime` 真实同步构造带完整块摘要、且尾部未覆盖的摘要索引。
fn blocks_from_runtime(values: &[f64]) -> OutputBlocks {
    let indicator = SliceIndicator {
        data: Arc::new(values.to_vec()),
        spec: output_spec(0, OutputDraw::Line),
    };
    let mut runtime = IndicatorRuntime::new(
        IndicatorSpec::Custom(CustomIndicatorKey::new("test.slice-blocks", [])),
        Box::new(indicator),
        "SLICE",
    );
    runtime.sync(&make_series(values.len()));
    let blocks = runtime.output_blocks(0).expect("output 0 has blocks");
    assert!(blocks.covered_len() > 0, "至少覆盖一个完整块");
    assert!(blocks.covered_len() < values.len(), "末尾留有未摘要尾部");
    blocks.clone()
}

#[test]
fn step_block_lod_matches_scalar_exact_across_densities() {
    let plot = Rect::new(0.0, 0.0, 200.0, 120.0);
    let scale = linear_scale(-100.0, 1200.0);
    let theme = Theme::dark();
    let spec = step_spec(3);
    let len = 8_192 + 23;
    let values = pseudo_random_step_values(len);
    let blocks = blocks_from_runtime(&values);

    for &(right, bar_width) in &[
        (len as f64, 0.003),
        (len as f64 - 137.0, 0.05),
        (len as f64, 0.25),
        (len as f64, 0.999),
        (len as f64, 1.0),
        (len as f64, 3.7),
    ] {
        let vp = viewport(right, bar_width);
        let mut exact_builder = SceneBuilder::new();
        let exact_count = build_indicator_step(
            &mut exact_builder,
            &vp,
            plot,
            &scale,
            &values,
            &spec,
            IndicatorOutputStyle::default(),
            &theme,
        );
        let exact_scene = exact_builder.finish();

        let mut block_builder = SceneBuilder::new();
        let block_count = build_indicator_step_with_blocks(
            &mut block_builder,
            &vp,
            plot,
            &scale,
            &values,
            &blocks,
            &spec,
            IndicatorOutputStyle::default(),
            &theme,
        );
        let block_scene = block_builder.finish();

        assert_eq!(exact_count, block_count, "bw={bar_width} count");
        assert_eq!(exact_scene, block_scene, "bw={bar_width} scene");
    }
}

fn band_specs() -> (OutputSpec, OutputSpec) {
    let self_spec = OutputSpec {
        id: OutputId(0),
        name: "UP".into(),
        draw: OutputDraw::Band { other: OutputId(1) },
        color: OutputColor::Palette(2),
    };
    let other_spec = OutputSpec {
        id: OutputId(1),
        name: "DN".into(),
        draw: OutputDraw::Line,
        color: OutputColor::Palette(3),
    };
    (self_spec, other_spec)
}

#[test]
fn band_builds_closed_polygon_with_alpha_and_self_boundary_line() {
    assert_eq!(INDICATOR_BAND_FILL_ALPHA, 0x33);
    assert_eq!(INDICATOR_BAND_DENSE_BAR_WIDTH, 1.0);

    let plot = Rect::new(10.0, 20.0, 400.0, 200.0);
    let scale = linear_scale(0.0, 100.0);
    let theme = Theme::dark();
    let vp = viewport(10.0, 10.0);
    let values = [60.0, 62.0, 64.0, 66.0, 68.0];
    let other_values = [40.0, 42.0, 44.0, 46.0, 48.0];
    let (self_spec, other_spec) = band_specs();

    let mut builder = SceneBuilder::new();
    let count = build_indicator_band(
        &mut builder,
        &vp,
        plot,
        &scale,
        &values,
        &other_values,
        &self_spec,
        &other_spec,
        IndicatorOutputStyle::default(),
        &theme,
    );
    let scene = builder.finish();
    assert_eq!(count, 2);
    let polys = collect_polylines(&scene);
    assert_eq!(polys.len(), 2);

    let base_color = theme.series_palette[2];
    let fills: Vec<&PolySnapshot> = polys.iter().filter(|p| p.fill.is_some()).collect();
    assert_eq!(fills.len(), 1);
    let fill_poly = fills[0];
    assert!(fill_poly.closed);
    assert_eq!(fill_poly.points.len(), 10);
    assert_eq!(
        fill_poly.color,
        Color { a: 0, ..base_color },
        "填充多边形描边必须透明，避免画出首尾封边与覆盖 other 边界线"
    );
    assert_eq!(
        fill_poly.fill,
        Some(Color {
            a: INDICATOR_BAND_FILL_ALPHA,
            ..base_color
        })
    );
    assert!(fill_poly.width.is_finite() && fill_poly.width > 0.0);

    // 填充顶点顺序：正向 (x, y1) 5 个点 + 反向 (x, y2) 5 个点，不重复首尾。
    let mut expected_fill = Vec::new();
    for (index, &value) in values.iter().enumerate() {
        expected_fill.push((
            index_to_x(&vp, index as f64, plot),
            price_to_y(&scale, value, plot),
        ));
    }
    for (index, &other_value) in other_values.iter().enumerate().rev() {
        expected_fill.push((
            index_to_x(&vp, index as f64, plot),
            price_to_y(&scale, other_value, plot),
        ));
    }
    assert_points_near(&fill_poly.points, &expected_fill);

    let lines: Vec<&PolySnapshot> = polys.iter().filter(|p| p.fill.is_none()).collect();
    assert_eq!(lines.len(), 1);
    assert!(!lines[0].closed);
    assert_eq!(lines[0].color, base_color, "自身边界线保持不透明原色");
    assert!(lines[0].color.a > 0);
    let expected_line: Vec<(f64, f64)> = values
        .iter()
        .enumerate()
        .map(|(index, &value)| {
            (
                index_to_x(&vp, index as f64, plot),
                price_to_y(&scale, value, plot),
            )
        })
        .collect();
    assert_points_near(&lines[0].points, &expected_line);

    for scene_prim in &scene.prims {
        assert!(scene_prim.clip.is_some(), "Band 图元必须带 plot clip");
        for poly in &polys {
            for point in &poly.points {
                assert!(point.x.is_finite() && point.y.is_finite());
                assert!(point.x >= plot.left() - 1e-9 && point.x <= plot.right() + 1e-9);
                assert!(point.y >= plot.top() - 1e-9 && point.y <= plot.bottom() + 1e-9);
            }
        }
    }
}

#[test]
fn band_breaks_fill_on_other_nan_but_keeps_self_line_whole() {
    let plot = Rect::new(0.0, 0.0, 400.0, 200.0);
    let scale = linear_scale(0.0, 100.0);
    let theme = Theme::dark();
    let vp = viewport(10.0, 10.0);
    let values = [60.0, 62.0, 64.0, 66.0, 68.0];
    let other_values = [40.0, 42.0, f64::NAN, 46.0, 48.0];
    let (self_spec, other_spec) = band_specs();

    let mut builder = SceneBuilder::new();
    let count = build_indicator_band(
        &mut builder,
        &vp,
        plot,
        &scale,
        &values,
        &other_values,
        &self_spec,
        &other_spec,
        IndicatorOutputStyle::default(),
        &theme,
    );
    let scene = builder.finish();
    assert_eq!(count, 3, "2 个填充多边形 + 1 条自身边界折线");
    let polys = collect_polylines(&scene);
    assert_eq!(polys.len(), 3);
    let fills: Vec<&PolySnapshot> = polys.iter().filter(|p| p.fill.is_some()).collect();
    assert_eq!(fills.len(), 2);
    for fill in &fills {
        assert!(fill.closed);
        assert_eq!(fill.points.len(), 4, "每段 2 对点展开为 4 个顶点");
        assert_eq!(fill.fill.map(|c| c.a), Some(INDICATOR_BAND_FILL_ALPHA));
    }

    // 第一段多边形覆盖 index 0..=1，第二段覆盖 index 3..=4。
    let x = |i: usize| index_to_x(&vp, i as f64, plot);
    let y = |v: f64| price_to_y(&scale, v, plot);
    assert_points_near(
        &fills[0].points,
        &[
            (x(0), y(60.0)),
            (x(1), y(62.0)),
            (x(1), y(42.0)),
            (x(0), y(40.0)),
        ],
    );
    assert_points_near(
        &fills[1].points,
        &[
            (x(3), y(66.0)),
            (x(4), y(68.0)),
            (x(4), y(48.0)),
            (x(3), y(46.0)),
        ],
    );
    assert_eq!(polys.iter().filter(|p| p.fill.is_none()).count(), 1);
}

#[test]
fn band_skips_single_point_fill_segments_and_handles_length_mismatch() {
    let plot = Rect::new(0.0, 0.0, 400.0, 200.0);
    let scale = linear_scale(0.0, 100.0);
    let theme = Theme::dark();
    let vp = viewport(10.0, 10.0);
    let (self_spec, other_spec) = band_specs();
    let values = [60.0, 62.0, 64.0, 66.0, 68.0];

    // 两个孤立配对点各自成段（n=1 < 2），不画填充多边形，但仍画自身边界线。
    let isolated = [f64::NAN, 42.0, f64::NAN, 46.0, f64::NAN];
    let mut builder = SceneBuilder::new();
    let count = build_indicator_band(
        &mut builder,
        &vp,
        plot,
        &scale,
        &values,
        &isolated,
        &self_spec,
        &other_spec,
        IndicatorOutputStyle::default(),
        &theme,
    );
    let scene = builder.finish();
    assert_eq!(count, 1);
    let polys = collect_polylines(&scene);
    assert_eq!(polys.len(), 1);
    assert_eq!(polys[0].fill, None);
    assert!(!polys[0].closed);

    // other_values 更短：填充只覆盖 min 长度前缀，自身边界线仍按 values 全量绘制。
    let shorter = [40.0, 42.0, 44.0];
    let mut builder = SceneBuilder::new();
    let count = build_indicator_band(
        &mut builder,
        &vp,
        plot,
        &scale,
        &values,
        &shorter,
        &self_spec,
        &other_spec,
        IndicatorOutputStyle::default(),
        &theme,
    );
    let scene = builder.finish();
    assert_eq!(count, 2);
    let polys = collect_polylines(&scene);
    let fills: Vec<&PolySnapshot> = polys.iter().filter(|p| p.fill.is_some()).collect();
    assert_eq!(fills.len(), 1);
    assert_eq!(fills[0].points.len(), 6);
    let lines: Vec<&PolySnapshot> = polys.iter().filter(|p| p.fill.is_none()).collect();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].points.len(), 5);
}

#[test]
fn band_dense_lod_draws_only_boundary_line_and_with_blocks_matches_scalar() {
    let plot = Rect::new(0.0, 0.0, 200.0, 120.0);
    let scale = linear_scale(0.0, 100.0);
    let theme = Theme::dark();
    let (self_spec, other_spec) = band_specs();
    let len = 1_000 + 13;
    let values: Vec<f64> = (0..len).map(|i| 60.0 + (i % 17) as f64).collect();
    let mut other_values: Vec<f64> = (0..len).map(|i| 30.0 + (i % 11) as f64).collect();
    other_values[10] = f64::NAN;
    other_values[300] = f64::NAN;

    let values_blocks = blocks_from_runtime(&values);

    for bar_width in [0.5, 0.99, 1.0, 2.5] {
        let vp = viewport(len as f64, bar_width);
        let mut exact_builder = SceneBuilder::new();
        let exact_count = build_indicator_band(
            &mut exact_builder,
            &vp,
            plot,
            &scale,
            &values,
            &other_values,
            &self_spec,
            &other_spec,
            IndicatorOutputStyle::default(),
            &theme,
        );
        let exact_scene = exact_builder.finish();

        let mut block_builder = SceneBuilder::new();
        let block_count = build_indicator_band_with_blocks(
            &mut block_builder,
            &vp,
            plot,
            &scale,
            &values,
            &other_values,
            &values_blocks,
            &self_spec,
            &other_spec,
            IndicatorOutputStyle::default(),
            &theme,
        );
        let block_scene = block_builder.finish();

        assert_eq!(exact_count, block_count, "band bw={bar_width} count");
        assert_eq!(exact_scene, block_scene, "band bw={bar_width} scene");

        let polys = collect_polylines(&exact_scene);
        let fill_count = polys.iter().filter(|p| p.fill.is_some()).count();
        if bar_width < INDICATOR_BAND_DENSE_BAR_WIDTH {
            assert_eq!(fill_count, 0, "密集 LOD 不画填充");
            assert_eq!(exact_count, polys.len(), "只画边界线");
            assert!(polys.iter().all(|p| !p.closed && p.fill.is_none()));
        } else {
            assert!(fill_count > 0, "非密集 LOD 画填充");
        }
    }

    // 非法输入不 panic 且不产生图元。
    let invalid_plot = Rect::new(0.0, 0.0, 0.0, 100.0);
    let mut builder = SceneBuilder::new();
    assert_eq!(
        build_indicator_band(
            &mut builder,
            &viewport(10.0, 5.0),
            invalid_plot,
            &scale,
            &values,
            &other_values,
            &self_spec,
            &other_spec,
            IndicatorOutputStyle::default(),
            &theme,
        ),
        0
    );
    let invalid_scale = linear_scale(10.0, 10.0);
    assert_eq!(
        build_indicator_band(
            &mut builder,
            &viewport(10.0, 5.0),
            plot,
            &invalid_scale,
            &values,
            &other_values,
            &self_spec,
            &other_spec,
            IndicatorOutputStyle::default(),
            &theme,
        ),
        0
    );
}

#[test]
fn band_fill_reverse_edge_tracks_other_step_corners_and_platforms() {
    let plot = Rect::new(0.0, 0.0, 400.0, 200.0);
    let scale = linear_scale(0.0, 100.0);
    let theme = Theme::dark();
    let vp = viewport(12.0, 10.0);
    let values = [60.0, 62.0, 64.0, 66.0, 68.0, 70.0];
    let other_values = [40.0, 40.0, 50.0, f64::NAN, 45.0, 35.0];
    let (self_spec, mut other_spec) = band_specs();
    other_spec.draw = OutputDraw::Step;

    let mut builder = SceneBuilder::new();
    let count = build_indicator_band(
        &mut builder,
        &vp,
        plot,
        &scale,
        &values,
        &other_values,
        &self_spec,
        &other_spec,
        IndicatorOutputStyle::default(),
        &theme,
    );
    let scene = builder.finish();
    assert_eq!(count, 3, "2 个阶梯边界填充多边形 + 1 条自身边界折线");

    let polys = collect_polylines(&scene);
    let fills: Vec<&PolySnapshot> = polys.iter().filter(|p| p.fill.is_some()).collect();
    assert_eq!(fills.len(), 2);
    for fill in &fills {
        assert!(fill.closed);
        assert_eq!(fill.color.a, 0, "填充多边形描边透明");
        assert_eq!(fill.fill.map(|c| c.a), Some(INDICATOR_BAND_FILL_ALPHA));
        assert!(
            fill.points
                .iter()
                .all(|p| p.x.is_finite() && p.y.is_finite())
        );
    }

    let x = |i: usize| index_to_x(&vp, i as f64, plot);
    let y = |v: f64| price_to_y(&scale, v, plot);

    // 段 A（index 0..=2）：正向 (x0,y60)->(x1,y62)->(x2,y64)，反向沿 other Step 逆序：
    // (x2,y50)->(x2,y40)[拐角]->(x1,y40)->(x0,y40)（40->40 平台无拐角，无 (x2,y50)->(x1,y40) 对角线）。
    assert_points_near(
        &fills[0].points,
        &[
            (x(0), y(60.0)),
            (x(1), y(62.0)),
            (x(2), y(64.0)),
            (x(2), y(50.0)),
            (x(2), y(40.0)),
            (x(1), y(40.0)),
            (x(0), y(40.0)),
        ],
    );

    // 段 B（index 4..=5）：反向从 (x5,y35) 竖直回拐角 (x5,y45) 再水平回 (x4,y45)。
    assert_points_near(
        &fills[1].points,
        &[
            (x(4), y(68.0)),
            (x(5), y(70.0)),
            (x(5), y(35.0)),
            (x(5), y(45.0)),
            (x(4), y(45.0)),
        ],
    );

    // 反向半边每一小段非水平即垂直（与正向阶梯折线逐段逆序重合），不出现斜向直连。
    let forward_a = 3;
    for pair in fills[0].points[forward_a..].windows(2) {
        assert!(
            pair[0].x == pair[1].x || pair[0].y == pair[1].y,
            "反向阶梯边只允许水平或垂直段，不允许斜向直连: {pair:?}"
        );
    }
    let forward_b = 2;
    for pair in fills[1].points[forward_b..].windows(2) {
        assert!(
            pair[0].x == pair[1].x || pair[0].y == pair[1].y,
            "反向阶梯边只允许水平或垂直段，不允许斜向直连: {pair:?}"
        );
    }

    let self_lines: Vec<&PolySnapshot> = polys.iter().filter(|p| p.fill.is_none()).collect();
    assert_eq!(self_lines.len(), 1);
    assert_eq!(self_lines[0].color, theme.series_palette[2]);
    assert!(self_lines[0].color.a > 0 && !self_lines[0].closed);
}

#[test]
fn band_scene_exports_svg_polygon_with_opacity_and_line_stays_polyline() {
    let plot = Rect::new(0.0, 0.0, 400.0, 200.0);
    let scale = linear_scale(0.0, 100.0);
    let theme = Theme::dark();
    let vp = viewport(10.0, 10.0);
    let values = [60.0, 62.0, 64.0, 66.0, 68.0];
    let other_values = [40.0, 42.0, 44.0, 46.0, 48.0];
    let (self_spec, other_spec) = band_specs();

    let mut builder = SceneBuilder::new();
    build_indicator_band(
        &mut builder,
        &vp,
        plot,
        &scale,
        &values,
        &other_values,
        &self_spec,
        &other_spec,
        IndicatorOutputStyle::default(),
        &theme,
    );
    let scene = builder.finish();
    let svg = export_scene_svg(&scene, 400.0, 200.0, &SvgExportOptions::default())
        .expect("valid band scene exports to svg");
    assert!(svg.contains("<polygon"), "闭合填充多边形应导出为 <polygon>");
    assert!(svg.contains("fill-opacity"), "半透明填充应带 fill-opacity");
    assert!(
        svg.contains("stroke-opacity=\"0\""),
        "透明描边应导出 stroke-opacity=\"0\"，不描多边形周边: {svg}"
    );
    assert!(
        svg.contains("<polyline"),
        "未闭合无填充边界线仍是 <polyline>"
    );
    assert!(svg.contains("fill=\"none\""));
}

fn make_series(count: usize) -> Series {
    let bars: Vec<Bar> = (0..count)
        .map(|index| {
            let close = 100.0 + index as f64 * 0.5;
            Bar {
                ts: BASE_TS + index as i64 * STEP_MS,
                open: close - 0.2,
                high: close + 0.5,
                low: close - 0.5,
                close,
                volume: 500.0,
            }
        })
        .collect();
    Series::from_closed("BAND-STEP", Period::Min1, bars).expect("valid test series")
}

#[test]
fn custom_band_and_step_definitions_compute_expected_values_via_catalog() {
    // 顺带确认含 Step/Band 输出的定义在运行时计算管线中正常工作（Task 1 协议兼容）。
    let outputs = vec![
        output_spec(0, OutputDraw::Band { other: OutputId(1) }),
        output_spec(1, OutputDraw::Step),
        output_spec(2, OutputDraw::Line),
    ];
    let mut builder = IndicatorCatalog::builder();
    builder
        .register(Arc::new(StaticOutputsDef {
            id: "demo.band-step-calc",
            outputs,
        }))
        .expect("band + step definition registers");
    let catalog = builder.build();
    let mut runtime = catalog
        .build(&CustomIndicatorKey::new("demo.band-step-calc", []))
        .expect("runtime builds");
    let series = make_series(12);
    runtime.sync(&series);
    for slot in 0..3 {
        assert_eq!(
            runtime.values(slot).expect("output exists"),
            series
                .closed()
                .iter()
                .map(|b| b.close)
                .collect::<Vec<_>>()
                .as_slice()
        );
    }
}
