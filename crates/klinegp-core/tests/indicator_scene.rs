//! P4 指标场景 B：折线/柱状图图元、NaN 断线、像素列 LOD 与颜色/基线。

use klinegp_core::data::{Bar, Period, Series};
use klinegp_core::geometry::{Point, Rect};
use klinegp_core::indicator::{OutputColor, OutputDraw, OutputId, OutputSpec};
use klinegp_core::scale::{
    PriceScale, PriceScaleMode, Viewport, index_to_x, price_to_y, visible_range,
};
use klinegp_core::scene::indicator::{
    INDICATOR_LINE_WIDTH, build_indicator_histogram, build_indicator_lines,
};
use klinegp_core::scene::{Layer, Prim, Scene, SceneBuilder};
use klinegp_core::theme::Theme;

fn linear(min: f64, max: f64) -> PriceScale {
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

fn log_scale(min: f64, max: f64) -> PriceScale {
    PriceScale {
        reverse: false,
        mode: PriceScaleMode::Log,
        min,
        max,
        top_pad_ratio: 0.0,
        bottom_pad_ratio: 0.0,
        reference_price: None,
    }
}

fn line_spec(color: OutputColor) -> OutputSpec {
    OutputSpec {
        id: OutputId(0),
        name: "T".into(),
        draw: OutputDraw::Line,
        color,
    }
}

fn hist_spec(color: OutputColor) -> OutputSpec {
    OutputSpec {
        id: OutputId(0),
        name: "H".into(),
        draw: OutputDraw::Histogram,
        color,
    }
}

fn bars(n: usize) -> Vec<Bar> {
    (0..n)
        .map(|i| {
            let open = 100.0 + i as f64;
            let close = if i % 2 == 0 { open + 1.0 } else { open - 1.0 };
            Bar {
                ts: 1_700_000_000_000 + i as i64 * 60_000,
                open,
                high: open.max(close) + 0.5,
                low: open.min(close) - 0.5,
                close,
                volume: 10.0 + i as f64,
            }
        })
        .collect()
}

fn series_of_len(n: usize) -> Series {
    Series::from_closed("TEST", Period::Min1, bars(n)).expect("valid fixture")
}

fn lines_scene(
    output: &[f64],
    viewport: &Viewport,
    plot: Rect,
    scale: &PriceScale,
    spec: &OutputSpec,
) -> (Scene, usize) {
    let theme = Theme::dark();
    let mut builder = SceneBuilder::new();
    let count = build_indicator_lines(&mut builder, viewport, plot, scale, output, spec, &theme);
    (builder.finish(), count)
}

fn histogram_scene(
    series: &Series,
    output: &[f64],
    viewport: &Viewport,
    plot: Rect,
    scale: &PriceScale,
    spec: &OutputSpec,
) -> (Scene, usize) {
    let theme = Theme::dark();
    let mut builder = SceneBuilder::new();
    let count = build_indicator_histogram(
        &mut builder,
        series,
        viewport,
        plot,
        scale,
        output,
        spec,
        &theme,
    );
    (builder.finish(), count)
}

fn assert_close(actual: f64, expected: f64, what: &str) {
    assert!(
        (actual - expected).abs() < 1e-9,
        "{what}: actual {actual} expected {expected}"
    );
}

fn polyline_points(scene: &Scene) -> Vec<Vec<Point>> {
    scene
        .prims
        .iter()
        .filter_map(|sp| match &sp.prim {
            Prim::Polyline { points, .. } => Some(points.iter().copied().collect()),
            _ => None,
        })
        .collect()
}

fn quad_rects(scene: &Scene) -> Vec<Rect> {
    scene
        .prims
        .iter()
        .filter_map(|sp| match &sp.prim {
            Prim::Quad { rect, .. } => Some(*rect),
            _ => None,
        })
        .collect()
}

#[test]
fn line_breaks_segments_on_nan_and_inf_and_skips_single_points() {
    assert_eq!(INDICATOR_LINE_WIDTH, 1.5);
    let plot = Rect::new(10.0, 20.0, 800.0, 300.0);
    let scale = linear(0.0, 100.0);
    let viewport = Viewport {
        right: 11.0,
        bar_width: 8.0,
        right_padding_ratio: 0.08,
    };
    let output = [
        10.0,
        20.0,
        f64::NAN,
        30.0,
        40.0,
        f64::INFINITY,
        50.0,
        60.0,
        70.0,
    ];
    let theme = Theme::dark();
    let (scene, count) = lines_scene(
        &output,
        &viewport,
        plot,
        &scale,
        &line_spec(OutputColor::Palette(0)),
    );
    assert_eq!(count, 3);
    assert_eq!(scene.prims.len(), 3);
    let polys = polyline_points(&scene);
    assert_eq!(polys.len(), 3);
    let expected_indices = [vec![0usize, 1], vec![3, 4], vec![6, 7, 8]];
    for (sp, indices) in scene.prims.iter().zip(expected_indices.iter()) {
        assert_eq!(sp.layer, Layer::Series);
        let clip = sp.clip.expect("series prim has clip");
        assert_eq!(scene.clips[clip.0 as usize], plot);
        match &sp.prim {
            Prim::Polyline {
                points,
                width,
                color,
                closed,
                fill,
            } => {
                assert_eq!(width, &INDICATOR_LINE_WIDTH);
                assert_eq!(color, &theme.series_palette[0]);
                assert!(!closed);
                assert!(fill.is_none());
                assert_eq!(points.len(), indices.len());
                for (point, index) in points.iter().zip(indices.iter()) {
                    let index_f = *index as f64;
                    assert_close(point.x, index_to_x(&viewport, index_f, plot), "x");
                    assert_close(point.y, price_to_y(&scale, output[*index], plot), "y");
                }
            }
            other => panic!("expected polyline, got {other:?}"),
        }
    }
    // 三个单点段全部被丢弃 → 0 个 Polyline。
    let sparse = [10.0, f64::NAN, 30.0, f64::NAN, 50.0];
    let (scene, count) = lines_scene(
        &sparse,
        &viewport,
        plot,
        &scale,
        &line_spec(OutputColor::Palette(0)),
    );
    assert_eq!(count, 0);
    assert!(scene.prims.is_empty());
}

#[test]
fn line_y_non_finite_breaks_and_uses_exactly_last_point_coordinates() {
    // Log 尺度上 0 无法映射 y（NaN）：在索引 2 处断段。
    let plot = Rect::new(0.0, 0.0, 600.0, 200.0);
    let scale = log_scale(1.0, 100.0);
    let viewport = Viewport {
        right: 6.0,
        bar_width: 8.0,
        right_padding_ratio: 0.08,
    };
    let output = [10.0, 20.0, 0.0, 30.0, 40.0, 50.0];
    let (scene, count) = lines_scene(
        &output,
        &viewport,
        plot,
        &scale,
        &line_spec(OutputColor::Palette(0)),
    );
    assert_eq!(count, 2);
    let polys = polyline_points(&scene);
    assert_eq!(polys.len(), 2);
    assert_eq!(polys[0].len(), 2);
    assert_eq!(polys[1].len(), 3);
    assert_close(polys[0][0].x, index_to_x(&viewport, 0.0, plot), "x0");
    assert_close(polys[0][1].x, index_to_x(&viewport, 1.0, plot), "x1");
    assert_close(polys[1][0].x, index_to_x(&viewport, 3.0, plot), "x3");
    assert!(polys.iter().flatten().all(|p| p.y.is_finite()));
}

#[test]
fn line_palette_wraps_modulo_eight() {
    let plot = Rect::new(0.0, 0.0, 200.0, 100.0);
    let scale = linear(0.0, 10.0);
    let viewport = Viewport {
        right: 2.0,
        bar_width: 8.0,
        right_padding_ratio: 0.08,
    };
    let theme = Theme::dark();
    let (scene, count) = lines_scene(
        &[2.0, 4.0, 6.0],
        &viewport,
        plot,
        &scale,
        &line_spec(OutputColor::Palette(9)),
    );
    assert_eq!(count, 1);
    match &scene.prims[0].prim {
        Prim::Polyline { color, .. } => assert_eq!(*color, theme.series_palette[1]),
        other => panic!("expected polyline, got {other:?}"),
    }
}

#[test]
fn line_lod_keeps_last_finite_per_column_and_resets_on_nan() {
    let plot = Rect::new(0.0, 0.0, 10.0, 100.0);
    let scale = linear(0.0, 20.0);
    let viewport = Viewport {
        right: 10.0,
        bar_width: 0.5,
        right_padding_ratio: 0.08,
    };
    let output = [1.0, 2.0, f64::NAN, 4.0, 5.0, 6.0, f64::NAN, 8.0, 9.0, 10.0];
    let (scene, count) = lines_scene(
        &output,
        &viewport,
        plot,
        &scale,
        &line_spec(OutputColor::Palette(0)),
    );
    assert_eq!(count, 2);
    let polys = polyline_points(&scene);
    assert_eq!(polys.len(), 2);
    // 段 1：列 6 的 last-finite 是索引 3(值4)，列7是索引5(值6)。
    assert_eq!(polys[0].len(), 2);
    assert_close(polys[0][0].x, index_to_x(&viewport, 3.0, plot), "seg1 x0");
    assert_close(polys[0][0].y, price_to_y(&scale, 4.0, plot), "seg1 y0");
    assert_close(polys[0][1].x, index_to_x(&viewport, 5.0, plot), "seg1 x1");
    assert_close(polys[0][1].y, price_to_y(&scale, 6.0, plot), "seg1 y1");
    // 段 2：列8的 last-finite 是索引7(值8)，列9是索引9(值10)。
    assert_eq!(polys[1].len(), 2);
    assert_close(polys[1][0].x, index_to_x(&viewport, 7.0, plot), "seg2 x0");
    assert_close(polys[1][0].y, price_to_y(&scale, 8.0, plot), "seg2 y0");
    assert_close(polys[1][1].x, index_to_x(&viewport, 9.0, plot), "seg2 x1");
    assert_close(polys[1][1].y, price_to_y(&scale, 10.0, plot), "seg2 y1");
}

#[test]
fn line_lod_on_100k_output_is_bounded_by_plot_columns_and_segments() {
    let output: Vec<f64> = (0..100_000)
        .map(|i| 50.0 + 45.0 * ((i as f64) * 0.013).sin())
        .collect();
    let plot = Rect::new(0.0, 0.0, 200.0, 100.0);
    let scale = linear(0.0, 100.0);
    let viewport = Viewport {
        right: 100_000.0,
        bar_width: 0.002,
        right_padding_ratio: 0.08,
    };
    let (scene, count) = lines_scene(
        &output,
        &viewport,
        plot,
        &scale,
        &line_spec(OutputColor::Palette(0)),
    );
    assert_eq!(count, 1);
    let polys = polyline_points(&scene);
    let vertices: usize = polys.iter().map(Vec::len).sum();
    let bound = plot.width.ceil().max(1.0) as usize + count;
    assert!(vertices <= bound, "vertices {vertices} > bound {bound}");
    assert!(vertices >= 2);
    assert_eq!(scene.prims.len(), 1);
    for point in &polys[0] {
        assert!(point.x >= plot.left() - 1e-9 && point.x <= plot.right() + 1e-9);
        assert!(point.y.is_finite());
    }

    // 柱状图 LOD 也受像素列数约束。
    let series = series_of_len(100_000);
    let theme = Theme::dark();
    let mut builder = SceneBuilder::new();
    let quads = build_indicator_histogram(
        &mut builder,
        &series,
        &viewport,
        plot,
        &scale,
        &output,
        &hist_spec(OutputColor::Palette(0)),
        &theme,
    );
    assert!(quads > 0);
    assert!(quads <= plot.width.ceil() as usize, "quads {quads}");
    let scene = builder.finish();
    assert_eq!(quad_rects(&scene).len(), quads);
    for rect in quad_rects(&scene) {
        assert!(rect.left() >= plot.left() - 1e-9);
        assert!(rect.right() <= plot.right() + 1e-9);
        assert_eq!(rect.width, 1.0);
        assert!(rect.height.is_finite() && rect.height >= 1.0);
    }
}

#[test]
fn histogram_sign_and_palette_colors_and_baseline_geometry() {
    let plot = Rect::new(0.0, 0.0, 200.0, 100.0);
    let scale = linear(-10.0, 10.0);
    let viewport = Viewport {
        right: 5.0,
        bar_width: 2.0,
        right_padding_ratio: 0.08,
    };
    let theme = Theme::dark();
    let series = series_of_len(5);
    let output = [-5.0, 0.0, 5.0, f64::NAN, f64::INFINITY];
    let (scene, count) = histogram_scene(
        &series,
        &output,
        &viewport,
        plot,
        &scale,
        &hist_spec(OutputColor::Sign),
    );
    assert_eq!(count, 3);
    assert_eq!(scene.prims.len(), 3);
    let base_y = price_to_y(&scale, 0.0, plot);
    let rects = quad_rects(&scene);
    assert_eq!(rects.len(), 3);
    let width = (viewport.bar_width * 0.7_f64).max(1.0);
    for (index, (rect, value)) in rects.iter().zip(output.iter()).enumerate() {
        let y = price_to_y(&scale, *value, plot);
        let expected_height = (y - base_y).abs().max(1.0);
        assert_close(rect.width, width, "hist width");
        assert_close(
            rect.left() + rect.width / 2.0,
            index_to_x(&viewport, index as f64, plot),
            "hist center x",
        );
        assert_close(rect.height, expected_height, "hist height");
        assert!(rect.top() <= base_y + 1e-9 && rect.bottom() >= base_y - 1e-9);
        if (y - base_y).abs() >= 1.0 {
            assert_close(rect.top(), y.min(base_y), "hist top");
        }
    }
    // Sign: 负值 down，0/正值 up。
    for (sp, expected_color) in scene.prims.iter().zip([theme.down, theme.up, theme.up]) {
        assert_eq!(sp.layer, Layer::Series);
        let clip = sp.clip.expect("series quad clip");
        assert_eq!(scene.clips[clip.0 as usize], plot);
        match &sp.prim {
            Prim::Quad {
                color,
                corner_radius,
                ..
            } => {
                assert_eq!(*color, expected_color);
                assert_eq!(*corner_radius, 0.0);
            }
            other => panic!("expected quad, got {other:?}"),
        }
    }
    // 零高度柱被 extend 到 1px 且围绕原区间中心（索引1：y == base_y）。
    assert_close(rects[1].height, 1.0, "flat histogram height");
    assert_close(rects[1].top(), base_y - 0.5, "flat histogram centered");
    assert_close(
        rects[1].bottom(),
        base_y + 0.5,
        "flat histogram centered bottom",
    );

    // Palette(i) → series_palette[i % 8]。
    let (scene, count) = histogram_scene(
        &series,
        &[1.0, 2.0],
        &viewport,
        plot,
        &scale,
        &hist_spec(OutputColor::Palette(9)),
    );
    assert_eq!(count, 2);
    for sp in &scene.prims {
        match &sp.prim {
            Prim::Quad { color, .. } => assert_eq!(*color, theme.series_palette[1]),
            other => panic!("expected quad, got {other:?}"),
        }
    }
}

#[test]
fn histogram_volume_color_uses_bar_direction_with_up_on_tie() {
    let theme = Theme::dark();
    let mut raw = bars(3);
    raw[2].close = raw[2].open; // 十字星：close == open 归 up/volume_up
    let series = Series::from_closed("TEST", Period::Min1, raw).expect("valid fixture");
    let plot = Rect::new(0.0, 0.0, 200.0, 100.0);
    let scale = linear(0.0, 100.0);
    let viewport = Viewport {
        right: 3.0,
        bar_width: 8.0,
        right_padding_ratio: 0.08,
    };
    let (scene, count) = histogram_scene(
        &series,
        &[10.0, 20.0, 30.0],
        &viewport,
        plot,
        &scale,
        &hist_spec(OutputColor::Volume),
    );
    assert_eq!(count, 3);
    let colors: Vec<_> = scene
        .prims
        .iter()
        .filter_map(|sp| match &sp.prim {
            Prim::Quad { color, .. } => Some(*color),
            _ => None,
        })
        .collect();
    assert_eq!(
        colors,
        vec![theme.volume_up, theme.volume_down, theme.volume_up]
    );
}

#[test]
fn histogram_lod_keeps_last_finite_per_column_and_uses_column_center() {
    let plot = Rect::new(0.0, 0.0, 10.0, 100.0);
    let scale = linear(0.0, 20.0);
    let viewport = Viewport {
        right: 10.0,
        bar_width: 0.5,
        right_padding_ratio: 0.08,
    };
    let series = series_of_len(10);
    let output = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0];
    let theme = Theme::dark();
    let mut builder = SceneBuilder::new();
    let count = build_indicator_histogram(
        &mut builder,
        &series,
        &viewport,
        plot,
        &scale,
        &output,
        &hist_spec(OutputColor::Palette(0)),
        &theme,
    );
    assert_eq!(count, 5);
    let scene = builder.finish();
    let rects = quad_rects(&scene);
    assert_eq!(rects.len(), 5);
    // 有效列 5..=9，每列最后一个索引为 1,3,5,7,9（值 2,4,6,8,10）。
    let base_y = price_to_y(&scale, 0.0, plot);
    for (offset, rect) in rects.iter().enumerate() {
        let column = 5 + offset;
        let last_index = 2 * column - 9;
        let value = output[last_index];
        assert_close(rect.width, 1.0, "lod hist width");
        assert_close(rect.left(), column as f64, "lod hist left");
        assert_close(rect.right(), column as f64 + 1.0, "lod hist right");
        let y = price_to_y(&scale, value, plot);
        assert_close(rect.top(), y.min(base_y), "lod hist top");
        assert_close(rect.height, (y - base_y).abs().max(1.0), "lod hist height");
        assert!(rect.top() <= base_y + 1e-9 && rect.bottom() >= base_y - 1e-9);
    }
}

#[test]
fn histogram_zero_baseline_is_clamped_and_log_zero_falls_to_bottom() {
    let plot = Rect::new(0.0, 0.0, 200.0, 100.0);
    let viewport = Viewport {
        right: 2.0,
        bar_width: 8.0,
        right_padding_ratio: 0.08,
    };
    let series = series_of_len(2);

    // 线性范围 10..20 不包含 0：price_to_y(0) 在 plot 下方，夹到底边。
    let above_zero = linear(10.0, 20.0);
    let (scene, count) = histogram_scene(
        &series,
        &[11.0, 15.0],
        &viewport,
        plot,
        &above_zero,
        &hist_spec(OutputColor::Palette(0)),
    );
    assert_eq!(count, 2);
    for rect in quad_rects(&scene) {
        assert_close(rect.bottom(), plot.bottom(), "clamped linear baseline");
        assert!(rect.top() <= plot.bottom() + 1e-9);
    }

    // Log 模式的零无法映射 → 基线落到底边，且正值柱仍绘制正常。
    let log = log_scale(1.0, 100.0);
    let (scene, count) = histogram_scene(
        &series,
        &[2.0, 10.0],
        &viewport,
        plot,
        &log,
        &hist_spec(OutputColor::Palette(0)),
    );
    assert_eq!(count, 2);
    for rect in quad_rects(&scene) {
        assert_close(rect.bottom(), plot.bottom(), "log baseline bottom");
        assert!(rect.height >= 1.0);
    }
}

#[test]
fn empty_invalid_and_out_of_range_inputs_produce_no_primitives() {
    let plot = Rect::new(0.0, 0.0, 200.0, 100.0);
    let scale = linear(0.0, 100.0);
    let viewport = Viewport {
        right: 5.0,
        bar_width: 8.0,
        right_padding_ratio: 0.08,
    };
    let spec = hist_spec(OutputColor::Palette(0));
    let series = series_of_len(5);
    let theme = Theme::dark();

    let invalid_plot = Rect::new(0.0, 0.0, 0.0, 100.0);
    let invalid_scale = linear(10.0, 10.0);
    let invalid_viewport = Viewport {
        right: 5.0,
        bar_width: 0.0,
        right_padding_ratio: 0.08,
    };
    let nan_plot = Rect::new(0.0, 0.0, f64::NAN, 100.0);

    for (a_plot, a_scale, a_vp, output) in [
        (plot, scale, viewport, &[][..]),
        (invalid_plot, scale, viewport, &[1.0, 2.0][..]),
        (nan_plot, scale, viewport, &[1.0, 2.0][..]),
        (plot, invalid_scale, viewport, &[1.0, 2.0][..]),
        (plot, scale, invalid_viewport, &[1.0, 2.0][..]),
        (plot, scale, viewport, &[f64::NAN, f64::INFINITY][..]),
    ] {
        let mut builder = SceneBuilder::new();
        let count = build_indicator_lines(
            &mut builder,
            &a_vp,
            a_plot,
            &a_scale,
            output,
            &line_spec(OutputColor::Palette(0)),
            &theme,
        );
        assert_eq!(count, 0);
        assert!(builder.finish().prims.is_empty());

        let mut builder = SceneBuilder::new();
        let count = build_indicator_histogram(
            &mut builder,
            &series,
            &a_vp,
            a_plot,
            &a_scale,
            output,
            &spec,
            &theme,
        );
        assert_eq!(count, 0);
        assert!(builder.finish().prims.is_empty());
    }

    // Volume 颜色需要 series 中对应 bar；输出比 series 长时越界的 bar 跳过。
    let mut builder = SceneBuilder::new();
    let count = build_indicator_histogram(
        &mut builder,
        &series,
        &viewport,
        plot,
        &scale,
        &[1.0; 10],
        &hist_spec(OutputColor::Volume),
        &theme,
    );
    assert_eq!(
        count, 5,
        "only bars present in series contribute Volume quads"
    );
    assert_eq!(quad_rects(&builder.finish()).len(), 5);
}

/// 极端密度（可见 bar 数 > 像素列数 * 16）下，折线与柱状图仍按像素列精确聚合：
/// 每列取该列最后一个有限值；中间列最右可见 bar 为 NaN 时应回退到该列更早的
/// 有限值（P12 已移除 P9“只采样最右可见 bar”的近似）。
#[test]
fn dense_lod_keeps_last_finite_per_column_above_threshold() {
    let plot = Rect::new(0.0, 0.0, 10.0, 100.0);
    let scale = linear(0.0, 1000.0);
    let viewport = Viewport {
        right: 1000.0,
        bar_width: 0.04,
        right_padding_ratio: 0.08,
    };
    let range = visible_range(&viewport, plot, 1000);
    assert!(
        range.len() > 10 * 16,
        "range {} must exceed dense threshold",
        range.len()
    );

    // 独立计算每列最右可见 bar（index -> x 映射）。
    let mut expected_by_column: Vec<Option<usize>> = vec![None; 10];
    for index in range.clone() {
        let x = index_to_x(&viewport, index as f64, plot);
        if x < plot.left() || x >= plot.right() {
            continue;
        }
        let column = ((x - plot.left()).floor() as usize).min(9);
        expected_by_column[column] = Some(index);
    }
    let expected: Vec<usize> = expected_by_column.iter().flatten().copied().collect();
    assert!(
        expected.len() >= 8,
        "expected per-column samples: {expected:?}"
    );

    let output: Vec<f64> = (0..1000).map(|index| index as f64).collect();
    let (scene, count) = lines_scene(
        &output,
        &viewport,
        plot,
        &scale,
        &line_spec(OutputColor::Palette(0)),
    );
    assert_eq!(count, 1);
    let polys = polyline_points(&scene);
    assert_eq!(polys.len(), 1);
    assert_eq!(polys[0].len(), expected.len());
    for (point, &index) in polys[0].iter().zip(&expected) {
        assert_close(
            point.x,
            index_to_x(&viewport, index as f64, plot),
            "dense x",
        );
        assert_close(point.y, price_to_y(&scale, index as f64, plot), "dense y");
        let column = ((point.x - plot.left()).floor() as usize).min(9);
        assert_eq!(expected_by_column[column], Some(index));
    }

    let series = series_of_len(1000);
    let (scene, quads) = histogram_scene(
        &series,
        &output,
        &viewport,
        plot,
        &scale,
        &hist_spec(OutputColor::Palette(0)),
    );
    assert_eq!(quads, expected.len());
    let rects = quad_rects(&scene);
    assert_eq!(rects.len(), expected.len());
    let mut columns: Vec<usize> = rects
        .iter()
        .map(|rect| ((rect.left() + rect.width / 2.0) - plot.left()).floor() as usize)
        .collect();
    columns.sort_unstable();
    let mut expected_columns: Vec<usize> = expected_by_column
        .iter()
        .enumerate()
        .filter_map(|(column, sample)| sample.map(|_| column))
        .collect();
    expected_columns.sort_unstable();
    assert_eq!(columns, expected_columns);

    // 把中间列最右可见 bar 改为 NaN：折线在该列尾部断线且不再有该列顶点；
    // 柱状图则忽略 NaN 并回退到该列更早的有限值（P9 近似会漏掉该柱）。
    let mut output_with_nan = output.clone();
    let middle_position = expected.len() / 2;
    let middle_sample = expected[middle_position];
    let middle_column = (index_to_x(&viewport, middle_sample as f64, plot) - plot.left()).floor();
    let fallback_index = (range.start..middle_sample)
        .rev()
        .find(|&index| {
            let x = index_to_x(&viewport, index as f64, plot);
            x >= plot.left() && x < plot.right() && (x - plot.left()).floor() == middle_column
        })
        .expect("middle column has an earlier finite bar");
    output_with_nan[middle_sample] = f64::NAN;
    let mut expected_with_nan = expected.clone();
    expected_with_nan[middle_position] = fallback_index;
    let (scene, count) = lines_scene(
        &output_with_nan,
        &viewport,
        plot,
        &scale,
        &line_spec(OutputColor::Palette(0)),
    );
    assert_eq!(count, 2, "trailing NaN splits the dense line");
    let points: Vec<Point> = polyline_points(&scene).into_iter().flatten().collect();
    assert_eq!(points.len(), expected_with_nan.len());
    for (point, &index) in points.iter().zip(&expected_with_nan) {
        assert_close(
            point.x,
            index_to_x(&viewport, index as f64, plot),
            "nan fallback x",
        );
        assert_close(
            point.y,
            price_to_y(&scale, index as f64, plot),
            "nan fallback y",
        );
    }
    let (scene, quads) = histogram_scene(
        &series,
        &output_with_nan,
        &viewport,
        plot,
        &scale,
        &hist_spec(OutputColor::Palette(0)),
    );
    assert_eq!(quads, expected_with_nan.len());
    let rects = quad_rects(&scene);
    assert_eq!(rects.len(), expected_with_nan.len());
    let middle_rect = rects
        .iter()
        .find(|rect| ((rect.left() + rect.width / 2.0) - plot.left()).floor() == middle_column)
        .expect("middle column quad");
    let expected_y = price_to_y(&scale, fallback_index as f64, plot);
    let base_y = price_to_y(&scale, 0.0, plot);
    assert_close(
        middle_rect.top(),
        expected_y.min(base_y),
        "fallback histogram top",
    );

    // 列内非末尾 bar 为 NaN 而最右可见 bar 仍有限：精确折线必须在 NaN 处断线，
    // 之后从该列最后有限值重新起段；P9 近似只读最右 bar，会漏掉这次断线。
    let inner_nan_index = (range.start..fallback_index)
        .rev()
        .find(|&index| {
            let x = index_to_x(&viewport, index as f64, plot);
            x >= plot.left() && x < plot.right() && (x - plot.left()).floor() == middle_column
        })
        .expect("middle column has another earlier bar");
    let before_nan_index = (range.start..inner_nan_index)
        .rev()
        .find(|&index| {
            let x = index_to_x(&viewport, index as f64, plot);
            x >= plot.left() && x < plot.right() && (x - plot.left()).floor() == middle_column
        })
        .expect("middle column has a finite bar before the inner NaN");
    let mut output_with_inner_nan = output.clone();
    output_with_inner_nan[inner_nan_index] = f64::NAN;
    let (scene, count) = lines_scene(
        &output_with_inner_nan,
        &viewport,
        plot,
        &scale,
        &line_spec(OutputColor::Palette(0)),
    );
    assert_eq!(count, 2, "inner NaN must split the exact dense line");
    let points: Vec<Point> = polyline_points(&scene).into_iter().flatten().collect();
    let mut expected_with_inner_nan = expected.clone();
    expected_with_inner_nan.insert(middle_position, before_nan_index);
    assert_eq!(points.len(), expected_with_inner_nan.len());
    for (point, &index) in points.iter().zip(&expected_with_inner_nan) {
        assert_close(
            point.x,
            index_to_x(&viewport, index as f64, plot),
            "inner nan x",
        );
        assert_close(
            point.y,
            price_to_y(&scale, index as f64, plot),
            "inner nan y",
        );
    }
}
