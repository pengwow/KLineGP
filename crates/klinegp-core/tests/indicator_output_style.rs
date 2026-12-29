//! `IndicatorOutputStyle` 的校验、serde、IndicatorSet 存储与替换策略、场景绘制覆盖与图例颜色覆盖测试。

use std::sync::Arc;

use klinegp_core::indicator::{
    CustomIndicatorKey, Indicator, IndicatorId, IndicatorKey, IndicatorOutputStyle,
    IndicatorRuntime, IndicatorSet, IndicatorSpec, IndicatorState, MAX_INDICATOR_LINE_WIDTH,
    MIN_INDICATOR_LINE_WIDTH, OutputColor, OutputDraw, OutputId, OutputSpec,
};
use klinegp_core::{
    Bar, ChartLayout, Color, DisplayOptions, INDICATOR_BAND_FILL_ALPHA, INDICATOR_LINE_WIDTH,
    Locale, OutputBlocks, PaneId, Period, PriceScale, PriceScaleMode, Prim, Rect, Scene,
    SceneBuilder, Series, Theme, Viewport, build_indicator_band, build_indicator_band_with_blocks,
    build_indicator_circles, build_indicator_circles_with_blocks_and_style,
    build_indicator_circles_with_style, build_indicator_histogram,
    build_indicator_histogram_with_blocks_and_style, build_indicator_histogram_with_style,
    build_indicator_lines, build_indicator_lines_with_blocks,
    build_indicator_lines_with_blocks_and_style, build_indicator_lines_with_style,
    build_indicator_step, build_indicator_step_with_blocks,
    build_legends_with_locale_and_crosshair, resolved_indicator_color,
};

const BASE_TS: i64 = 1_704_067_200_000;
const STEP_MS: i64 = 60_000;

fn make_series(count: usize) -> Series {
    let bars: Vec<Bar> = (0..count)
        .map(|index| {
            let open = 100.0 + index as f64 * 0.3;
            let close = if index % 2 == 0 {
                open + 0.8
            } else {
                open - 0.6
            };
            Bar {
                ts: BASE_TS + index as i64 * STEP_MS,
                open,
                high: open.max(close) + 0.5,
                low: open.min(close) - 0.5,
                close,
                volume: 1_000.0 + index as f64 * 10.0,
            }
        })
        .collect();
    Series::from_closed("STYLE", Period::Min1, bars).expect("valid style test series")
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

fn output_spec(draw: OutputDraw, color: OutputColor) -> OutputSpec {
    OutputSpec {
        id: OutputId(0),
        name: "OUT".into(),
        draw,
        color,
    }
}

struct FixedVecIndicator {
    values: Arc<Vec<f64>>,
    spec: OutputSpec,
}

impl Indicator for FixedVecIndicator {
    fn outputs(&self) -> &[OutputSpec] {
        std::slice::from_ref(&self.spec)
    }

    fn warmup(&self) -> usize {
        0
    }

    fn create_state(&self) -> Box<dyn IndicatorState> {
        Box::new(FixedVecState {
            values: Arc::clone(&self.values),
            index: 0,
        })
    }
}

struct FixedVecState {
    values: Arc<Vec<f64>>,
    index: usize,
}

impl IndicatorState for FixedVecState {
    fn step(&mut self, _bar: &Bar, out: &mut [f64]) {
        out[0] = self.values.get(self.index).copied().unwrap_or(f64::NAN);
        self.index += 1;
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(Self {
            values: Arc::clone(&self.values),
            index: self.index,
        })
    }
}

/// 通过真实 `IndicatorRuntime::sync` 生成块摘要，外部测试无需触碰 `pub(crate)` 刷新接口。
fn blocks_for_values(values: &[f64], spec: OutputSpec) -> OutputBlocks {
    let mut runtime = IndicatorRuntime::new(
        IndicatorSpec::Custom(CustomIndicatorKey::new("test.style-blocks", [])),
        Box::new(FixedVecIndicator {
            values: Arc::new(values.to_vec()),
            spec,
        }),
        "STYLE_BLOCKS",
    );
    runtime.sync(&make_series(values.len()));
    runtime
        .output_blocks(0)
        .expect("output 0 has blocks")
        .clone()
}

struct PolySnapshot {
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
                width,
                color,
                closed,
                fill,
                ..
            } => Some(PolySnapshot {
                width: *width,
                color: *color,
                closed: *closed,
                fill: *fill,
            }),
            _ => None,
        })
        .collect()
}

fn quad_colors(scene: &Scene) -> Vec<Color> {
    scene
        .prims
        .iter()
        .filter_map(|scene_prim| match &scene_prim.prim {
            Prim::Quad { color, .. } => Some(*color),
            _ => None,
        })
        .collect()
}

#[test]
fn output_style_validation_is_default_and_serde() {
    assert_eq!(MIN_INDICATOR_LINE_WIDTH, 0.5);
    assert_eq!(MAX_INDICATOR_LINE_WIDTH, 8.0);
    assert_eq!(
        klinegp_core::MIN_INDICATOR_LINE_WIDTH,
        MIN_INDICATOR_LINE_WIDTH
    );
    assert_eq!(
        klinegp_core::MAX_INDICATOR_LINE_WIDTH,
        MAX_INDICATOR_LINE_WIDTH
    );
    let root_alias: klinegp_core::IndicatorOutputStyle = IndicatorOutputStyle::default();

    assert!(IndicatorOutputStyle::default().is_default());
    assert!(IndicatorOutputStyle::default().validate());
    assert!(root_alias.is_default());

    for invalid in [
        0.4,
        8.1,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        -1.0,
        0.0,
    ] {
        let style = IndicatorOutputStyle {
            color: None,
            line_width: Some(invalid),
        };
        assert!(!style.validate(), "line_width {invalid} 应被拒绝");
        assert!(!style.is_default());
    }

    for valid in [0.5, 8.0, 1.5, 3.25] {
        let style = IndicatorOutputStyle {
            color: Some(Color {
                r: 1,
                g: 2,
                b: 3,
                a: 255,
            }),
            line_width: Some(valid),
        };
        assert!(style.validate(), "line_width {valid} 应被接受");
        assert!(!style.is_default());
    }

    let color_only = IndicatorOutputStyle {
        color: Some(Color {
            r: 10,
            g: 20,
            b: 30,
            a: 255,
        }),
        line_width: None,
    };
    assert!(!color_only.is_default());
    assert!(color_only.validate());

    assert_eq!(
        serde_json::to_string(&IndicatorOutputStyle::default()).unwrap(),
        "{}",
        "全 None 字段应全部跳过序列化"
    );
    let default_json = serde_json::to_string(&IndicatorOutputStyle::default()).unwrap();
    let decoded: IndicatorOutputStyle = serde_json::from_str(&default_json).unwrap();
    assert_eq!(decoded, IndicatorOutputStyle::default());
    assert!(decoded.is_default());

    let partial: IndicatorOutputStyle =
        serde_json::from_str(r#"{"line_width":2.5}"#).expect("partial json deserializes");
    assert_eq!(partial.color, None);
    assert_eq!(partial.line_width, Some(2.5));
    assert!(!partial.is_default());

    let json = serde_json::to_string(&color_only).unwrap();
    assert!(!json.contains("line_width"));
    let roundtrip: IndicatorOutputStyle = serde_json::from_str(&json).unwrap();
    assert_eq!(roundtrip, color_only);
}

#[test]
fn indicator_set_output_style_api_and_revision() {
    let mut set = IndicatorSet::new();
    let id = IndicatorId(7);
    assert!(set.add(id, PaneId(0), IndicatorKey::boll(20, 2.0)));
    assert_eq!(set.entry(id).unwrap().outputs().len(), 3);
    assert!(set.entry(IndicatorId(999)).is_none());

    let default_style = IndicatorOutputStyle::default();
    assert_eq!(set.entry(id).unwrap().output_style(0), default_style);
    assert_eq!(set.entry(id).unwrap().output_style(99), default_style);

    let style = IndicatorOutputStyle {
        color: Some(Color {
            r: 11,
            g: 22,
            b: 33,
            a: 255,
        }),
        line_width: Some(2.5),
    };
    let rev0 = set.revision();
    assert!(set.set_output_style(id, 0, style));
    assert_eq!(set.revision(), rev0.wrapping_add(1));
    assert_eq!(set.entry(id).unwrap().output_style(0), style);
    assert_eq!(set.entry(id).unwrap().output_style(1), default_style);

    // 相同值重复设置不 bump revision。
    let rev1 = set.revision();
    assert!(!set.set_output_style(id, 0, style));
    assert_eq!(set.revision(), rev1);

    // 未知 id、输出越界、非法线宽均拒绝且不改 revision。
    for (target_id, output, candidate) in [
        (IndicatorId(999), 0, style),
        (id, 3, style),
        (id, usize::MAX, style),
        (
            id,
            1,
            IndicatorOutputStyle {
                color: Some(style.color.unwrap()),
                line_width: Some(0.4),
            },
        ),
        (
            id,
            1,
            IndicatorOutputStyle {
                color: None,
                line_width: Some(f64::NAN),
            },
        ),
        (
            id,
            1,
            IndicatorOutputStyle {
                color: None,
                line_width: Some(8.1),
            },
        ),
    ] {
        assert!(!set.set_output_style(target_id, output, candidate));
        assert_eq!(set.revision(), rev1, "失败写入不得 bump revision");
    }
    assert_eq!(set.entry(id).unwrap().output_style(1), default_style);

    // clear 恢复默认并 bump revision；已默认时再 clear 返回 false。
    assert!(set.clear_output_style(id, 0));
    assert_eq!(set.revision(), rev1.wrapping_add(1));
    assert_eq!(set.entry(id).unwrap().output_style(0), default_style);
    let rev2 = set.revision();
    assert!(!set.clear_output_style(id, 0));
    assert!(!set.clear_output_style(id, 99));
    assert!(!set.clear_output_style(IndicatorId(999), 0));
    assert_eq!(set.revision(), rev2);
}

#[test]
fn replace_runtime_preserves_styles_only_when_output_count_unchanged() {
    let mut set = IndicatorSet::new();
    let id = IndicatorId(3);
    assert!(set.add(id, PaneId(0), IndicatorKey::ma(5)));
    let style_a = IndicatorOutputStyle {
        color: Some(Color {
            r: 200,
            g: 100,
            b: 50,
            a: 255,
        }),
        line_width: Some(3.5),
    };
    assert!(set.set_output_style(id, 0, style_a));

    // 同指标改参数，输出数不变（1 -> 1）：保留样式。
    assert!(set.set_key(id, IndicatorKey::ma(10)));
    assert_eq!(set.entry(id).unwrap().output_style(0), style_a);

    // 直接 replace_runtime 且输出数不变（1 -> 1）：同样保留。
    let ma12 = IndicatorRuntime::from_key(&IndicatorKey::ma(12)).unwrap();
    assert!(set.replace_runtime(id, ma12));
    assert_eq!(set.entry(id).unwrap().output_style(0), style_a);

    // 换成输出数不同的指标（1 -> 3）：全部重置为默认。
    assert!(set.set_key(id, IndicatorKey::boll(20, 2.0)));
    for output in 0..3 {
        assert_eq!(
            set.entry(id).unwrap().output_style(output),
            IndicatorOutputStyle::default(),
            "输出数变化后 output {output} 样式必须重置"
        );
    }

    // 跨指标切换但输出数不变（BOLL 3 输出 -> KDJ 3 输出）：即使指标身份变化，仍按“只看输出数”规则保留样式。
    let style_b = IndicatorOutputStyle {
        color: Some(Color {
            r: 10,
            g: 220,
            b: 90,
            a: 255,
        }),
        line_width: Some(1.0),
    };
    assert!(set.set_output_style(id, 2, style_b));
    assert!(set.set_key(id, IndicatorKey::kdj(9, 3, 3)));
    assert_eq!(
        set.entry(id).unwrap().outputs().len(),
        3,
        "KDJ 应为 3 个输出"
    );
    assert_eq!(set.entry(id).unwrap().output_style(2), style_b);

    // 输出数减少（3 -> 1）时重置。
    assert!(set.set_key(id, IndicatorKey::ma(20)));
    assert_eq!(
        set.entry(id).unwrap().output_style(0),
        IndicatorOutputStyle::default()
    );

    // replace_runtime 输出数变多（1 -> 3）时也重置。
    assert!(set.set_output_style(id, 0, style_a));
    let macd = IndicatorRuntime::from_key(&IndicatorKey::macd(12, 26, 9)).unwrap();
    assert!(set.replace_runtime(id, macd));
    for output in 0..3 {
        assert_eq!(
            set.entry(id).unwrap().output_style(output),
            IndicatorOutputStyle::default()
        );
    }
}

#[test]
fn line_and_step_style_builders_override_color_and_width() {
    let plot = Rect::new(0.0, 0.0, 600.0, 200.0);
    let scale = linear_scale(0.0, 200.0);
    let theme = Theme::dark();
    let custom_color = Color {
        r: 12,
        g: 200,
        b: 180,
        a: 255,
    };
    let mut values: Vec<f64> = (0..140).map(|i| 50.0 + (i % 23) as f64).collect();
    // 两个 NaN 均落在非密集可见窗口（约 74..140）内，确保各密度下都产生多段折线。
    values[90] = f64::NAN;
    values[120] = f64::NAN;
    let spec = output_spec(OutputDraw::Line, OutputColor::Palette(2));
    let blocks = blocks_for_values(&values, spec.clone());

    assert_eq!(
        resolved_indicator_color(&spec, IndicatorOutputStyle::default(), &theme),
        theme.series_palette[2]
    );
    let style = IndicatorOutputStyle {
        color: Some(custom_color),
        line_width: Some(3.0),
    };
    assert_eq!(resolved_indicator_color(&spec, style, &theme), custom_color);

    for (right, bar_width) in [(140.0, 10.0), (140.0, 0.5)] {
        let vp = viewport(right, bar_width);

        let mut exact_builder = SceneBuilder::new();
        let exact_count = build_indicator_lines_with_style(
            &mut exact_builder,
            &vp,
            plot,
            &scale,
            &values,
            &spec,
            style,
            &theme,
        );
        let exact_scene = exact_builder.finish();
        assert!(exact_count >= 2, "NaN 断线应产生多段折线");
        for poly in collect_polylines(&exact_scene) {
            assert_eq!(poly.color, custom_color);
            assert_eq!(poly.width, 3.0);
            assert!(!poly.closed && poly.fill.is_none());
        }

        let mut blocks_builder = SceneBuilder::new();
        let block_count = build_indicator_lines_with_blocks_and_style(
            &mut blocks_builder,
            &vp,
            plot,
            &scale,
            &values,
            &blocks,
            &spec,
            style,
            &theme,
        );
        assert_eq!(exact_count, block_count);
        assert_eq!(exact_scene, blocks_builder.finish());
    }

    // line_width 为 None 时回退默认 1.5；color 为 None 时沿用调色板。
    let vp = viewport(140.0, 10.0);
    let mut color_only_builder = SceneBuilder::new();
    build_indicator_lines_with_style(
        &mut color_only_builder,
        &vp,
        plot,
        &scale,
        &values,
        &spec,
        IndicatorOutputStyle {
            color: Some(custom_color),
            line_width: None,
        },
        &theme,
    );
    for poly in collect_polylines(&color_only_builder.finish()) {
        assert_eq!(poly.color, custom_color);
        assert_eq!(poly.width, INDICATOR_LINE_WIDTH);
    }

    let mut width_only_builder = SceneBuilder::new();
    build_indicator_lines_with_style(
        &mut width_only_builder,
        &vp,
        plot,
        &scale,
        &values,
        &spec,
        IndicatorOutputStyle {
            color: None,
            line_width: Some(4.25),
        },
        &theme,
    );
    for poly in collect_polylines(&width_only_builder.finish()) {
        assert_eq!(poly.color, theme.series_palette[2]);
        assert_eq!(poly.width, 4.25);
    }

    // 旧公开接口签名与行为不变，且与 default style 逐位一致。
    let mut old_builder = SceneBuilder::new();
    build_indicator_lines(&mut old_builder, &vp, plot, &scale, &values, &spec, &theme);
    let mut default_style_builder = SceneBuilder::new();
    build_indicator_lines_with_style(
        &mut default_style_builder,
        &vp,
        plot,
        &scale,
        &values,
        &spec,
        IndicatorOutputStyle::default(),
        &theme,
    );
    assert_eq!(old_builder.finish(), default_style_builder.finish());

    // with_blocks 旧入口保持原签名与宽度。
    let mut old_blocks_builder = SceneBuilder::new();
    build_indicator_lines_with_blocks(
        &mut old_blocks_builder,
        &vp,
        plot,
        &scale,
        &values,
        &blocks,
        &spec,
        &theme,
    );
    assert!(
        collect_polylines(&old_blocks_builder.finish())
            .iter()
            .all(|p| (p.width - INDICATOR_LINE_WIDTH).abs() < 1e-12)
    );

    // Step 与 Line 共用样式覆盖规则。
    let step_spec = output_spec(OutputDraw::Step, OutputColor::Palette(4));
    let step_blocks = blocks_for_values(&values, step_spec.clone());
    let mut step_builder = SceneBuilder::new();
    let step_count = build_indicator_step(
        &mut step_builder,
        &vp,
        plot,
        &scale,
        &values,
        &step_spec,
        style,
        &theme,
    );
    let step_scene = step_builder.finish();
    assert!(step_count >= 2);
    for poly in collect_polylines(&step_scene) {
        assert_eq!(poly.color, custom_color);
        assert_eq!(poly.width, 3.0);
        assert!(!poly.closed && poly.fill.is_none());
    }

    let mut step_blocks_builder = SceneBuilder::new();
    build_indicator_step_with_blocks(
        &mut step_blocks_builder,
        &vp,
        plot,
        &scale,
        &values,
        &step_blocks,
        &step_spec,
        style,
        &theme,
    );
    assert_eq!(step_scene, step_blocks_builder.finish());

    let mut step_default_width_builder = SceneBuilder::new();
    build_indicator_step(
        &mut step_default_width_builder,
        &vp,
        plot,
        &scale,
        &values,
        &step_spec,
        IndicatorOutputStyle {
            color: Some(custom_color),
            line_width: None,
        },
        &theme,
    );
    assert!(
        collect_polylines(&step_default_width_builder.finish())
            .iter()
            .all(|p| p.width == INDICATOR_LINE_WIDTH && p.color == custom_color)
    );
}

#[test]
fn histogram_and_circle_style_override_color_preserving_out_of_range_skip() {
    let short_series = make_series(4);
    let full_series = make_series(160);
    let plot = Rect::new(0.0, 0.0, 200.0, 100.0);
    let scale = linear_scale(-50.0, 150.0);
    let theme = Theme::dark();
    let override_color = Color {
        r: 250,
        g: 120,
        b: 30,
        a: 255,
    };

    let values: Vec<f64> = (0..160)
        .map(|i| {
            if i % 2 == 0 {
                20.0 + (i % 7) as f64
            } else {
                -(10.0 + (i % 5) as f64)
            }
        })
        .collect();
    let hist_blocks = blocks_for_values(
        &values,
        output_spec(OutputDraw::Histogram, OutputColor::Volume),
    );
    let circle_blocks = blocks_for_values(
        &values,
        output_spec(OutputDraw::Circle, OutputColor::Midpoint),
    );

    // 非密集路径：Volume/Midpoint 在 index 超出 series 时仍跳过（不画成覆盖色），Sign 全画。
    let vp_non_dense = viewport(8.0, 10.0);
    for color_semantic in [
        OutputColor::Sign,
        OutputColor::Volume,
        OutputColor::Midpoint,
    ] {
        for draw in [OutputDraw::Histogram, OutputDraw::Circle] {
            let spec = output_spec(draw, color_semantic);
            let style = IndicatorOutputStyle {
                color: Some(override_color),
                line_width: Some(7.0),
            };
            let expected_count = (0..8)
                .filter(|&index| {
                    if matches!(color_semantic, OutputColor::Volume | OutputColor::Midpoint) {
                        short_series.get(index).is_some()
                    } else {
                        true
                    }
                })
                .count();

            let (count, scene) = match draw {
                OutputDraw::Histogram => {
                    let mut b = SceneBuilder::new();
                    let c = build_indicator_histogram_with_style(
                        &mut b,
                        &short_series,
                        &vp_non_dense,
                        plot,
                        &scale,
                        &values[..8],
                        &spec,
                        style,
                        &theme,
                    );
                    (c, b.finish())
                }
                _ => {
                    let mut b = SceneBuilder::new();
                    let c = build_indicator_circles_with_style(
                        &mut b,
                        &short_series,
                        &vp_non_dense,
                        plot,
                        &scale,
                        &values[..8],
                        &spec,
                        style,
                        &theme,
                    );
                    (c, b.finish())
                }
            };
            assert_eq!(count, expected_count, "{draw:?} {color_semantic:?} 数量");
            let colors = quad_colors(&scene);
            assert_eq!(colors.len(), expected_count);
            assert!(colors.iter().all(|&c| c == override_color));

            // blocks 变体在非密集下走相同逐值逻辑。
            let blocks = if matches!(draw, OutputDraw::Histogram) {
                &hist_blocks
            } else {
                &circle_blocks
            };
            let mut block_b = SceneBuilder::new();
            let block_count = match draw {
                OutputDraw::Histogram => build_indicator_histogram_with_blocks_and_style(
                    &mut block_b,
                    &short_series,
                    &vp_non_dense,
                    plot,
                    &scale,
                    &values[..8],
                    blocks,
                    &spec,
                    style,
                    &theme,
                ),
                _ => build_indicator_circles_with_blocks_and_style(
                    &mut block_b,
                    &short_series,
                    &vp_non_dense,
                    plot,
                    &scale,
                    &values[..8],
                    blocks,
                    &spec,
                    style,
                    &theme,
                ),
            };
            assert_eq!(block_count, count);
            assert_eq!(block_b.finish(), scene);
        }
    }

    // 无颜色覆盖时仍保留 value_color 动态语义（Sign 同时出现涨/跌色），线宽参数被忽略。
    let sign_spec = output_spec(OutputDraw::Histogram, OutputColor::Sign);
    let mut default_color_builder = SceneBuilder::new();
    build_indicator_histogram_with_style(
        &mut default_color_builder,
        &full_series,
        &vp_non_dense,
        plot,
        &scale,
        &values,
        &sign_spec,
        IndicatorOutputStyle {
            color: None,
            line_width: Some(6.0),
        },
        &theme,
    );
    let default_scene = default_color_builder.finish();
    let default_colors = quad_colors(&default_scene);
    assert!(default_colors.contains(&theme.up) && default_colors.contains(&theme.down));

    // 旧 Histogram/Circle 入口行为不变。
    let mut legacy_h = SceneBuilder::new();
    build_indicator_histogram(
        &mut legacy_h,
        &full_series,
        &vp_non_dense,
        plot,
        &scale,
        &values,
        &sign_spec,
        &theme,
    );
    assert_eq!(legacy_h.finish(), default_scene);
    let mut legacy_c = SceneBuilder::new();
    build_indicator_circles(
        &mut legacy_c,
        &full_series,
        &vp_non_dense,
        plot,
        &scale,
        &values,
        &output_spec(OutputDraw::Circle, OutputColor::Sign),
        &theme,
    );
    assert!(!quad_colors(&legacy_c.finish()).is_empty());

    // Circle 忽略线宽：line_width: Some(6.0) 与 default() 画出的场景完全一致。
    let circle_spec = output_spec(OutputDraw::Circle, OutputColor::Midpoint);
    let mut circle_width_builder = SceneBuilder::new();
    build_indicator_circles_with_style(
        &mut circle_width_builder,
        &full_series,
        &vp_non_dense,
        plot,
        &scale,
        &values,
        &circle_spec,
        IndicatorOutputStyle {
            color: None,
            line_width: Some(6.0),
        },
        &theme,
    );
    let mut circle_default_builder = SceneBuilder::new();
    build_indicator_circles_with_style(
        &mut circle_default_builder,
        &full_series,
        &vp_non_dense,
        plot,
        &scale,
        &values,
        &circle_spec,
        IndicatorOutputStyle::default(),
        &theme,
    );
    let circle_default_scene = circle_default_builder.finish();
    assert!(!quad_colors(&circle_default_scene).is_empty());
    assert_eq!(circle_width_builder.finish(), circle_default_scene);

    // 密集逐值路径与块摘要路径：覆盖色统一，且数量与无覆盖时完全一致（None 跳过未被破坏）。
    let vp_dense = viewport(160.0, 0.5);
    for color_semantic in [OutputColor::Volume, OutputColor::Midpoint] {
        // 故意让 series 短于 output（80 根 vs 160 个值），触发密集下越界跳过。
        let partial_series = make_series(80);
        for draw in [OutputDraw::Histogram, OutputDraw::Circle] {
            let spec = output_spec(draw, color_semantic);
            let override_style = IndicatorOutputStyle {
                color: Some(override_color),
                line_width: Some(4.0),
            };
            let base_style = IndicatorOutputStyle {
                color: None,
                line_width: Some(4.0),
            };

            let (base_scene, override_scene) = match draw {
                OutputDraw::Histogram => {
                    let mut b1 = SceneBuilder::new();
                    build_indicator_histogram_with_style(
                        &mut b1,
                        &partial_series,
                        &vp_dense,
                        plot,
                        &scale,
                        &values,
                        &spec,
                        base_style,
                        &theme,
                    );
                    let mut b2 = SceneBuilder::new();
                    build_indicator_histogram_with_style(
                        &mut b2,
                        &partial_series,
                        &vp_dense,
                        plot,
                        &scale,
                        &values,
                        &spec,
                        override_style,
                        &theme,
                    );
                    (b1.finish(), b2.finish())
                }
                _ => {
                    let mut b1 = SceneBuilder::new();
                    build_indicator_circles_with_style(
                        &mut b1,
                        &partial_series,
                        &vp_dense,
                        plot,
                        &scale,
                        &values,
                        &spec,
                        base_style,
                        &theme,
                    );
                    let mut b2 = SceneBuilder::new();
                    build_indicator_circles_with_style(
                        &mut b2,
                        &partial_series,
                        &vp_dense,
                        plot,
                        &scale,
                        &values,
                        &spec,
                        override_style,
                        &theme,
                    );
                    (b1.finish(), b2.finish())
                }
            };
            assert!(!quad_colors(&override_scene).is_empty());
            assert_eq!(
                quad_colors(&base_scene).len(),
                quad_colors(&override_scene).len(),
                "密集逐值路径不得因颜色覆盖而多画越界项"
            );
            assert!(
                quad_colors(&override_scene)
                    .iter()
                    .all(|&c| c == override_color)
            );

            let blocks = if matches!(draw, OutputDraw::Histogram) {
                &hist_blocks
            } else {
                &circle_blocks
            };
            let mut blocks_builder = SceneBuilder::new();
            let count = match draw {
                OutputDraw::Histogram => build_indicator_histogram_with_blocks_and_style(
                    &mut blocks_builder,
                    &full_series,
                    &vp_dense,
                    plot,
                    &scale,
                    &values,
                    blocks,
                    &spec,
                    override_style,
                    &theme,
                ),
                _ => build_indicator_circles_with_blocks_and_style(
                    &mut blocks_builder,
                    &full_series,
                    &vp_dense,
                    plot,
                    &scale,
                    &values,
                    blocks,
                    &spec,
                    override_style,
                    &theme,
                ),
            };
            assert!(count > 0);
            let block_colors = quad_colors(&blocks_builder.finish());
            assert_eq!(block_colors.len(), count);
            assert!(block_colors.iter().all(|&c| c == override_color));
        }
    }
}

#[test]
fn band_style_overrides_fill_and_self_boundary_line() {
    let plot = Rect::new(10.0, 20.0, 600.0, 200.0);
    let scale = linear_scale(0.0, 100.0);
    let theme = Theme::dark();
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
    let values: Vec<f64> = (0..140).map(|i| 60.0 + (i % 7) as f64).collect();
    let other_values: Vec<f64> = (0..140).map(|i| 40.0 + (i % 5) as f64).collect();
    let self_blocks = blocks_for_values(
        &values,
        output_spec(OutputDraw::Line, OutputColor::Palette(2)),
    );
    let override_color = Color {
        r: 30,
        g: 190,
        b: 240,
        a: 255,
    };
    let style = IndicatorOutputStyle {
        color: Some(override_color),
        line_width: Some(4.0),
    };

    let vp = viewport(140.0, 10.0);
    let mut exact_builder = SceneBuilder::new();
    let count = build_indicator_band(
        &mut exact_builder,
        &vp,
        plot,
        &scale,
        &values,
        &other_values,
        &self_spec,
        &other_spec,
        style,
        &theme,
    );
    let scene = exact_builder.finish();
    assert_eq!(count, 2);
    let polys = collect_polylines(&scene);
    let fills: Vec<&PolySnapshot> = polys.iter().filter(|p| p.fill.is_some()).collect();
    assert_eq!(fills.len(), 1);
    assert_eq!(
        fills[0].fill,
        Some(Color {
            a: INDICATOR_BAND_FILL_ALPHA,
            ..override_color
        })
    );
    assert_eq!(
        fills[0].color,
        Color {
            a: 0,
            ..override_color
        }
    );
    assert_eq!(fills[0].color.a, 0);
    assert_eq!(
        fills[0].width, INDICATOR_LINE_WIDTH,
        "透明填充多边形的 width 字段保持默认常量"
    );

    let lines: Vec<&PolySnapshot> = polys.iter().filter(|p| p.fill.is_none()).collect();
    assert_eq!(lines.len(), 1);
    assert!(!lines[0].closed);
    assert_eq!(lines[0].color, override_color);
    assert_eq!(lines[0].width, 4.0);

    // with_blocks 与精确路径在非密集下完全一致。
    let mut blocks_builder = SceneBuilder::new();
    let blocks_count = build_indicator_band_with_blocks(
        &mut blocks_builder,
        &vp,
        plot,
        &scale,
        &values,
        &other_values,
        &self_blocks,
        &self_spec,
        &other_spec,
        style,
        &theme,
    );
    assert_eq!(blocks_count, count);
    assert_eq!(blocks_builder.finish(), scene);

    // 密集 LOD 只画自身边界线，同样带覆盖色与覆盖线宽。
    let dense_vp = viewport(140.0, 0.5);
    let mut dense_builder = SceneBuilder::new();
    build_indicator_band(
        &mut dense_builder,
        &dense_vp,
        plot,
        &scale,
        &values,
        &other_values,
        &self_spec,
        &other_spec,
        style,
        &theme,
    );
    let dense_polys = collect_polylines(&dense_builder.finish());
    assert_eq!(dense_polys.len(), 1);
    assert_eq!(dense_polys[0].fill, None);
    assert_eq!(dense_polys[0].color, override_color);
    assert_eq!(dense_polys[0].width, 4.0);

    // line_width 为 None 时自身线回退默认宽度。
    let mut default_width_builder = SceneBuilder::new();
    build_indicator_band(
        &mut default_width_builder,
        &vp,
        plot,
        &scale,
        &values,
        &other_values,
        &self_spec,
        &other_spec,
        IndicatorOutputStyle {
            color: Some(override_color),
            line_width: None,
        },
        &theme,
    );
    let default_width_polys = collect_polylines(&default_width_builder.finish());
    assert!(
        default_width_polys
            .iter()
            .filter(|p| p.fill.is_none())
            .all(|p| p.width == INDICATOR_LINE_WIDTH)
    );

    // default style 保持原有填充色与线宽。
    let mut legacy_builder = SceneBuilder::new();
    build_indicator_band(
        &mut legacy_builder,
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
    let legacy_polys = collect_polylines(&legacy_builder.finish());
    assert!(legacy_polys.iter().any(|p| {
        p.fill
            == Some(Color {
                a: INDICATOR_BAND_FILL_ALPHA,
                ..theme.series_palette[2]
            })
    }));
    assert!(legacy_polys.iter().any(|p| {
        p.fill.is_none() && p.color == theme.series_palette[2] && p.width == INDICATOR_LINE_WIDTH
    }));
}

#[test]
fn legend_visible_outputs_use_style_color_override_and_hidden_keep_axis_text() {
    let ids = [IndicatorId(10), IndicatorId(11), IndicatorId(12)];
    let mut chart = ChartLayout::single_main();
    chart.panes[0].indicators = ids.to_vec();
    let solved = chart.solve(Rect::new(0.0, 0.0, 1200.0, 600.0));

    let mut set = IndicatorSet::new();
    // 单输出可见 + 覆盖色。
    assert!(set.add(ids[0], PaneId(0), IndicatorKey::ma(5)));
    let single_color = Color {
        r: 1,
        g: 201,
        b: 99,
        a: 255,
    };
    assert!(set.set_output_style(
        ids[0],
        0,
        IndicatorOutputStyle {
            color: Some(single_color),
            line_width: Some(4.0),
        },
    ));

    // 单输出隐藏 + 覆盖色：图例仍用 axis_text。
    assert!(set.add(ids[1], PaneId(0), IndicatorKey::ma(10)));
    assert!(set.set_visible(ids[1], 0, false));
    assert!(set.set_output_style(
        ids[1],
        0,
        IndicatorOutputStyle {
            color: Some(Color {
                r: 2,
                g: 2,
                b: 2,
                a: 255,
            }),
            line_width: None,
        },
    ));

    // 多输出（BOLL 3 个输出）：0 可见带覆盖色，1 隐藏带覆盖色，2 可见仅覆盖线宽（颜色不变）。
    assert!(set.add(ids[2], PaneId(0), IndicatorKey::boll(20, 2.0)));
    let multi_override = Color {
        r: 3,
        g: 150,
        b: 250,
        a: 255,
    };
    assert!(set.set_output_style(
        ids[2],
        0,
        IndicatorOutputStyle {
            color: Some(multi_override),
            line_width: None,
        },
    ));
    assert!(set.set_visible(ids[2], 1, false));
    assert!(set.set_output_style(
        ids[2],
        1,
        IndicatorOutputStyle {
            color: Some(Color {
                r: 4,
                g: 4,
                b: 4,
                a: 255,
            }),
            line_width: None,
        },
    ));
    assert!(set.set_output_style(
        ids[2],
        2,
        IndicatorOutputStyle {
            color: None,
            line_width: Some(3.0),
        },
    ));

    set.sync_all(&make_series(60));
    let theme = Theme::dark();
    let mut builder = SceneBuilder::new();
    build_legends_with_locale_and_crosshair(
        &mut builder,
        &solved,
        &chart,
        &set,
        &theme,
        Locale::ZhCn,
        Some(30),
        &DisplayOptions::default(),
    );
    let scene = builder.finish();
    let texts: Vec<(&str, Color)> = scene
        .prims
        .iter()
        .filter_map(|sp| match &sp.prim {
            Prim::Text { text, color, .. } => Some((text.as_str(), *color)),
            _ => None,
        })
        .collect();

    let color_of = |label: &str| -> Color {
        let matched: Vec<Color> = texts
            .iter()
            .filter(|(text, _)| *text == label)
            .map(|(_, color)| *color)
            .collect();
        assert_eq!(
            matched.len(),
            1,
            "图例文本 {label:?} 应恰好出现一次: {texts:?}"
        );
        matched[0]
    };

    // 单输出带十字光标数值后缀，按 action 命中区或直接匹配前缀定位。
    let single_entry = set.entry(ids[0]).unwrap();
    let single_prefix = format!("{}: ", single_entry.display_name());
    let single_matches: Vec<Color> = texts
        .iter()
        .filter(|(text, _)| text.starts_with(single_prefix.as_str()))
        .map(|(_, color)| *color)
        .collect();
    assert_eq!(single_matches, vec![single_color]);

    let hidden_single_entry = set.entry(ids[1]).unwrap();
    assert_eq!(
        color_of(hidden_single_entry.display_name()),
        theme.axis_text
    );

    let multi_entry = set.entry(ids[2]).unwrap();
    assert_eq!(color_of(multi_entry.display_name()), theme.axis_text);
    let outputs = multi_entry.outputs();
    // output 0 可见且值有限，带数值后缀；用前缀匹配。
    let out0_prefix = format!("{}: ", outputs[0].name);
    let out0_matches: Vec<Color> = texts
        .iter()
        .filter(|(text, _)| text.starts_with(out0_prefix.as_str()))
        .map(|(_, color)| *color)
        .collect();
    assert_eq!(out0_matches, vec![multi_override]);

    // output 1 隐藏：标签不带数值，纯 spec.name，颜色为 axis_text。
    assert_eq!(color_of(outputs[1].name.as_str()), theme.axis_text);

    // output 2 仅覆盖线宽不影响图例色：保持 Palette(2) 默认色。
    let out2_prefix = format!("{}: ", outputs[2].name);
    let out2_matches: Vec<Color> = texts
        .iter()
        .filter(|(text, _)| text.starts_with(out2_prefix.as_str()))
        .map(|(_, color)| *color)
        .collect();
    assert_eq!(out2_matches, vec![theme.series_palette[2]]);
}
