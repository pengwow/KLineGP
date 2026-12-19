//! P22 主图六种形态：默认兼容、空心/OHLC 几何、面积连续段与 LOD 回退。

use klinegp_core::{
    AREA_FILL_ALPHA, AREA_LINE_WIDTH, AREA_POINT_RADIUS, Bar, ChartStyle, ClipId, Color, Layer,
    LodLevel, Period, Point, PriceScale, PriceScaleMode, Prim, Scene, SceneBuilder, Series, Theme,
    Viewport, build_candles, build_candles_with_style, clamp_viewport, index_to_x, price_to_y,
};

const EPS: f64 = 1e-9;

fn plot() -> klinegp_core::Rect {
    klinegp_core::Rect::new(20.0, 10.0, 400.0, 300.0)
}

fn bars() -> Vec<Bar> {
    vec![
        Bar {
            ts: 1_000,
            open: 100.0,
            high: 110.0,
            low: 99.0,
            close: 105.0,
            volume: 10.0,
        },
        Bar {
            ts: 61_000,
            open: 105.0,
            high: 106.0,
            low: 90.0,
            close: 95.0,
            volume: 11.0,
        },
        Bar {
            ts: 121_000,
            open: 95.0,
            high: 96.0,
            low: 94.0,
            close: 95.0,
            volume: 12.0,
        },
        Bar {
            ts: 181_000,
            open: 95.0,
            high: 130.0,
            low: 80.0,
            close: 98.0,
            volume: 13.0,
        },
    ]
}

fn series() -> Series {
    Series::from_closed("P22-FIX", Period::Min1, bars()).expect("valid fixture")
}

fn linear_scale() -> PriceScale {
    PriceScale {
        reverse: false,
        mode: PriceScaleMode::Linear,
        min: 75.0,
        max: 135.0,
        top_pad_ratio: 0.08,
        bottom_pad_ratio: 0.08,
        reference_price: None,
    }
}

fn log_scale() -> PriceScale {
    PriceScale {
        reverse: false,
        mode: PriceScaleMode::Log,
        min: 50.0,
        max: 150.0,
        top_pad_ratio: 0.08,
        bottom_pad_ratio: 0.08,
        reference_price: None,
    }
}

fn bar_width_for(lod: LodLevel) -> f64 {
    match lod {
        LodLevel::Full => 10.0,
        LodLevel::Thin => 2.0,
        LodLevel::Line => 1.0,
        LodLevel::Column => 0.4,
    }
}

fn viewport(bw: f64, count: usize) -> Viewport {
    clamp_viewport(
        Viewport {
            right: f64::NAN,
            bar_width: bw,
            right_padding_ratio: 0.08,
        },
        count,
        plot().width,
    )
}

fn build_with(
    series: &Series,
    scale: &PriceScale,
    lod: LodLevel,
    style: ChartStyle,
) -> (Scene, klinegp_core::BuildStats, Viewport) {
    let vp = viewport(bar_width_for(lod), series.len());
    let mut builder = SceneBuilder::new();
    let stats = build_candles_with_style(
        &mut builder,
        series,
        &vp,
        scale,
        plot(),
        &Theme::dark(),
        style,
    );
    (builder.finish(), stats, vp)
}

fn build(style: ChartStyle, lod: LodLevel) -> (Scene, klinegp_core::BuildStats, Viewport) {
    build_with(&series(), &linear_scale(), lod, style)
}

fn point_close(a: Point, b: Point) -> bool {
    (a.x - b.x).abs() < EPS && (a.y - b.y).abs() < EPS
}

fn line_at(scene: &Scene, index: usize) -> (&Point, &Point, Color) {
    match &scene.prims[index].prim {
        Prim::Line {
            from, to, color, ..
        } => (from, to, *color),
        other => panic!("primitives[{index}] is not a Line: {other:?}"),
    }
}

fn series_colors(scene: &Scene) -> Vec<Color> {
    scene
        .prims
        .iter()
        .map(|sp| match sp.prim {
            Prim::Quad { color, .. } | Prim::Line { color, .. } => color,
            Prim::Polyline { color, .. } => color,
            Prim::Text { .. } => panic!("candle scene must not contain text"),
        })
        .collect()
}

#[test]
fn chart_style_names_serialization_and_legacy_default_are_stable() {
    assert_eq!(ChartStyle::default(), ChartStyle::CandleSolid);
    assert_eq!(
        ChartStyle::ALL.map(ChartStyle::as_str),
        [
            "candle_solid",
            "candle_stroke",
            "candle_up_stroke",
            "candle_down_stroke",
            "ohlc",
            "area",
        ]
    );
    for style in ChartStyle::ALL {
        let encoded = serde_json::to_string(&style).expect("style serializes");
        assert_eq!(encoded, format!("\"{}\"", style.as_str()));
        let decoded: ChartStyle = serde_json::from_str(&encoded).expect("style deserializes");
        assert_eq!(decoded, style);
    }

    let series = series();
    let scale = linear_scale();
    for lod in [
        LodLevel::Full,
        LodLevel::Thin,
        LodLevel::Line,
        LodLevel::Column,
    ] {
        let vp = viewport(bar_width_for(lod), series.len());
        let mut legacy = SceneBuilder::new();
        let legacy_stats = build_candles(&mut legacy, &series, &vp, &scale, plot(), &Theme::dark());
        let (styled, styled_stats, _) = build(ChartStyle::CandleSolid, lod);
        assert_eq!(styled_stats, legacy_stats, "{lod:?}: stats");
        assert_eq!(styled, legacy.finish(), "{lod:?}: primitives");
    }
}

#[test]
fn full_candle_stroke_draws_four_borders_and_split_wicks_without_fill() {
    let (scene, stats, vp) = build(ChartStyle::CandleStroke, LodLevel::Full);
    assert_eq!(stats.lod, LodLevel::Full);
    assert_eq!(stats.visible_bars, 4);
    assert_eq!(stats.skipped_non_finite, 0);
    assert_eq!(stats.emitted, 24);
    assert_eq!(scene.clips, vec![plot()]);
    assert_eq!(scene.prims.len(), 24);
    assert!(
        scene
            .prims
            .iter()
            .all(|sp| sp.layer == Layer::Series && sp.clip == Some(ClipId(0)))
    );
    assert!(
        scene
            .prims
            .iter()
            .all(|sp| matches!(sp.prim, Prim::Line { .. }))
    );
    assert!(scene.prims.iter().all(|sp| match sp.prim {
        Prim::Line { width, dash, .. } => width == 1.0 && dash.is_none(),
        _ => false,
    }));
    let theme = Theme::dark();
    let colors = series_colors(&scene);
    assert_eq!(colors.iter().filter(|c| **c == theme.up).count(), 18);
    assert_eq!(colors.iter().filter(|c| **c == theme.down).count(), 6);

    let scale = linear_scale();
    let p = plot();
    let bar = bars()[0];
    let x = index_to_x(&vp, 0.0, p);
    let y_high = price_to_y(&scale, bar.high, p);
    let y_low = price_to_y(&scale, bar.low, p);
    let y_open = price_to_y(&scale, bar.open, p);
    let y_close = price_to_y(&scale, bar.close, p);
    let top = y_open.min(y_close);
    let bottom = y_open.max(y_close);
    let half = (vp.bar_width * 0.7_f64).max(1.0) / 2.0;
    let left = x - half;
    let right = x + half;
    let expected = [
        (Point { x, y: y_high }, Point { x, y: top }),
        (Point { x, y: bottom }, Point { x, y: y_low }),
        (Point { x: left, y: top }, Point { x: right, y: top }),
        (
            Point { x: left, y: bottom },
            Point {
                x: right,
                y: bottom,
            },
        ),
        (Point { x: left, y: top }, Point { x: left, y: bottom }),
        (
            Point { x: right, y: top },
            Point {
                x: right,
                y: bottom,
            },
        ),
    ];
    for (index, (from, to)) in expected.into_iter().enumerate() {
        let (actual_from, actual_to, color) = line_at(&scene, index);
        assert!(point_close(*actual_from, from), "line {index} from");
        assert!(point_close(*actual_to, to), "line {index} to");
        assert_eq!(color, theme.up, "line {index} color");
    }
}

#[test]
fn up_stroke_and_down_stroke_mix_hollow_and_solid_by_direction() {
    let theme = Theme::dark();
    let (up_scene, up_stats, _) = build(ChartStyle::CandleUpStroke, LodLevel::Full);
    assert_eq!(
        up_stats.emitted, 16,
        "one solid and three hollow? fixture has two rising, one falling, one doji"
    );
    let up_quads: Vec<Color> = up_scene
        .prims
        .iter()
        .filter_map(|sp| match sp.prim {
            Prim::Quad { color, .. } => Some(color),
            _ => None,
        })
        .collect();
    assert_eq!(
        up_quads,
        [theme.down, theme.up],
        "down candle plus doji stay solid"
    );
    let up_lines: Vec<Color> = up_scene
        .prims
        .iter()
        .filter_map(|sp| match sp.prim {
            Prim::Line { color, .. } => Some(color),
            _ => None,
        })
        .collect();
    assert_eq!(up_lines.len(), 14);
    assert_eq!(up_lines.iter().filter(|c| **c == theme.up).count(), 13);
    assert_eq!(up_lines.iter().filter(|c| **c == theme.down).count(), 1);

    let (down_scene, down_stats, _) = build(ChartStyle::CandleDownStroke, LodLevel::Full);
    assert_eq!(down_stats.emitted, 12);
    let quads: Vec<Color> = down_scene
        .prims
        .iter()
        .filter_map(|sp| match sp.prim {
            Prim::Quad { color, .. } => Some(color),
            _ => None,
        })
        .collect();
    let lines: Vec<Color> = down_scene
        .prims
        .iter()
        .filter_map(|sp| match sp.prim {
            Prim::Line { color, .. } => Some(color),
            _ => None,
        })
        .collect();
    assert_eq!(
        quads,
        [theme.up, theme.up, theme.up],
        "rising and doji stay solid"
    );
    assert_eq!(lines.len(), 9);
    assert_eq!(lines.iter().filter(|c| **c == theme.up).count(), 3);
    assert_eq!(lines.iter().filter(|c| **c == theme.down).count(), 6);
    assert_ne!(up_scene, down_scene);
}

#[test]
fn full_ohlc_draws_vertical_range_and_asymmetric_open_close_ticks() {
    let (scene, stats, vp) = build(ChartStyle::Ohlc, LodLevel::Full);
    assert_eq!(stats.emitted, 12);
    assert_eq!(scene.prims.len(), 12);
    assert!(scene.prims.iter().all(|sp| matches!(
        sp.prim,
        Prim::Line {
            width: 1.0,
            dash: None,
            ..
        }
    )));
    let theme = Theme::dark();
    let colors = series_colors(&scene);
    assert_eq!(colors.iter().filter(|c| **c == theme.up).count(), 9);
    assert_eq!(colors.iter().filter(|c| **c == theme.down).count(), 3);

    let scale = linear_scale();
    let p = plot();
    let bar = bars()[0];
    let x = index_to_x(&vp, 0.0, p);
    let y_high = price_to_y(&scale, bar.high, p);
    let y_low = price_to_y(&scale, bar.low, p);
    let y_open = price_to_y(&scale, bar.open, p);
    let y_close = price_to_y(&scale, bar.close, p);
    let tick = (vp.bar_width * 0.7_f64).max(1.0) / 2.0;
    let expected = [
        (Point { x, y: y_high }, Point { x, y: y_low }),
        (
            Point {
                x: x - tick,
                y: y_open,
            },
            Point { x, y: y_open },
        ),
        (
            Point { x, y: y_close },
            Point {
                x: x + tick,
                y: y_close,
            },
        ),
    ];
    for (index, (from, to)) in expected.into_iter().enumerate() {
        let (actual_from, actual_to, color) = line_at(&scene, index);
        assert!(point_close(*actual_from, from), "OHLC line {index} from");
        assert!(point_close(*actual_to, to), "OHLC line {index} to");
        assert_eq!(color, theme.up);
    }
    assert!(
        y_open != y_close,
        "fixture exercises separate open and close ticks"
    );
}

#[test]
fn full_and_thin_area_fill_under_close_line_with_gap_and_single_point_handling() {
    let theme = Theme::dark();
    let p = plot();
    let scale = linear_scale();
    for lod in [LodLevel::Full, LodLevel::Thin] {
        let (scene, stats, vp) = build(ChartStyle::Area, lod);
        assert_eq!(stats.lod, lod);
        assert_eq!(stats.emitted, 2);
        assert_eq!(stats.visible_bars, 4);
        assert_eq!(stats.skipped_non_finite, 0);
        assert_eq!(scene.prims.len(), 2);
        let (polygon, fill, first_width, first_color, (line, width, color)) =
            match (&scene.prims[0].prim, &scene.prims[1].prim) {
                (
                    Prim::Polyline {
                        points: polygon,
                        width: first_width,
                        color: first_color,
                        closed: true,
                        fill: Some(fill),
                    },
                    Prim::Polyline {
                        points: line,
                        width: second_width,
                        color: second_color,
                        closed: false,
                        fill: None,
                    },
                ) => (
                    polygon,
                    *fill,
                    *first_width,
                    *first_color,
                    (line, *second_width, *second_color),
                ),
                other => panic!("{lod:?}: unexpected area primitives {other:?}"),
            };
        assert_eq!(first_width, 1.0);
        assert_eq!(
            first_color,
            Color {
                a: 0,
                ..theme.series_palette[0]
            }
        );
        assert_eq!(
            fill,
            Color {
                a: AREA_FILL_ALPHA,
                ..theme.series_palette[0]
            }
        );
        assert_eq!(width, AREA_LINE_WIDTH);
        assert_eq!(color, theme.series_palette[0]);
        assert_eq!(polygon.len(), 6, "baseline + four closes + baseline");
        assert!(point_close(
            polygon[0],
            Point {
                x: index_to_x(&vp, 0.0, p),
                y: p.bottom()
            }
        ));
        assert!(point_close(
            polygon[5],
            Point {
                x: index_to_x(&vp, 3.0, p),
                y: p.bottom()
            }
        ));
        for index in 0..4 {
            let expected = Point {
                x: index_to_x(&vp, index as f64, p),
                y: price_to_y(&scale, bar_at(index).close, p),
            };
            assert!(
                point_close(line[index], expected),
                "{lod:?}: close point {index}"
            );
            assert!(
                point_close(polygon[index + 1], expected),
                "{lod:?}: polygon point {index}"
            );
        }
    }

    // 对数坐标下 close <= 0 无有限 y：前两点、后两点各自成段，中间 bar 跳过。
    let gap_series = Series::from_closed(
        "P22-GAP",
        Period::Min1,
        [
            bar_at_prices(1_000, 99.0, 101.0, 98.0, 100.0),
            bar_at_prices(61_000, 100.0, 102.0, 99.0, 101.0),
            bar_at_prices(121_000, 1.0, 1.5, -0.5, 0.0),
            bar_at_prices(181_000, 101.0, 103.0, 100.0, 102.0),
            bar_at_prices(241_000, 102.0, 104.0, 101.0, 103.0),
        ],
    )
    .expect("valid log fixture");
    let vp = viewport(10.0, gap_series.len());
    let mut builder = SceneBuilder::new();
    let stats = build_candles_with_style(
        &mut builder,
        &gap_series,
        &vp,
        &log_scale(),
        p,
        &theme,
        ChartStyle::Area,
    );
    assert_eq!(stats.emitted, 4);
    assert_eq!(stats.skipped_non_finite, 1);
    let scene = builder.finish();
    assert_eq!(scene.prims.len(), 4);
    assert!(
        scene
            .prims
            .iter()
            .all(|sp| matches!(sp.prim, Prim::Polyline { .. }))
    );
    assert!(
        matches!(&scene.prims[0].prim, Prim::Polyline { points, closed: true, fill: Some(_), .. } if points.len() == 4)
    );
    assert!(
        matches!(&scene.prims[1].prim, Prim::Polyline { points, closed: false, fill: None, .. } if points.len() == 2)
    );

    // 单点连续段：首 bar 独立成点，后段仍为填充+折线，总计 3 个图元。
    let single_series = Series::from_closed(
        "P22-SINGLE",
        Period::Min1,
        [
            bar_at_prices(1_000, 99.0, 101.0, 98.0, 100.0),
            bar_at_prices(61_000, 1.0, 1.5, -0.5, 0.0),
            bar_at_prices(121_000, 100.0, 103.0, 99.0, 102.0),
            bar_at_prices(181_000, 102.0, 104.0, 101.0, 103.0),
        ],
    )
    .expect("valid single-point fixture");
    let vp = viewport(10.0, single_series.len());
    let mut builder = SceneBuilder::new();
    let stats = build_candles_with_style(
        &mut builder,
        &single_series,
        &vp,
        &log_scale(),
        p,
        &theme,
        ChartStyle::Area,
    );
    assert_eq!(stats.emitted, 3);
    assert_eq!(stats.skipped_non_finite, 1);
    let scene = builder.finish();
    assert_eq!(scene.prims.len(), 3);
    match &scene.prims[0].prim {
        Prim::Quad {
            rect,
            color,
            corner_radius,
        } => {
            assert_eq!(*color, theme.series_palette[0]);
            assert_eq!(*corner_radius, AREA_POINT_RADIUS);
            assert_eq!(rect.width, AREA_POINT_RADIUS * 2.0);
            assert_eq!(rect.height, AREA_POINT_RADIUS * 2.0);
        }
        other => panic!("single area point should be a rounded Quad: {other:?}"),
    }
    assert!(matches!(
        &scene.prims[1].prim,
        Prim::Polyline { closed: true, .. }
    ));
    assert!(matches!(
        &scene.prims[2].prim,
        Prim::Polyline { closed: false, .. }
    ));
}

#[test]
fn thin_and_dense_lods_fall_back_to_existing_solid_or_column_paths() {
    let theme = Theme::dark();
    let scale = linear_scale();
    let series = series();
    let default_full = build(ChartStyle::CandleSolid, LodLevel::Full).0;
    for style in ChartStyle::ALL {
        let (full_scene, _, _) = build(style, LodLevel::Full);
        if style == ChartStyle::CandleSolid {
            assert_eq!(full_scene, default_full);
        } else {
            assert_ne!(full_scene, default_full, "{style:?} must differ at Full");
        }
    }
    for lod in [LodLevel::Thin, LodLevel::Line, LodLevel::Column] {
        let vp = viewport(bar_width_for(lod), series.len());
        let mut legacy = SceneBuilder::new();
        let legacy_stats = build_candles(&mut legacy, &series, &vp, &scale, plot(), &theme);
        let legacy_scene = legacy.finish();
        for style in ChartStyle::ALL {
            let (scene, stats, _) = build(style, lod);
            if lod == LodLevel::Thin && style == ChartStyle::Area {
                assert_ne!(scene, legacy_scene, "area stays an area at Thin");
                assert_eq!(stats.emitted, 2);
            } else {
                assert_eq!(stats, legacy_stats, "{style:?}/{lod:?}: stats");
                assert_eq!(scene, legacy_scene, "{style:?}/{lod:?}: scene");
            }
        }
    }
}

#[test]
fn invalid_plot_or_empty_series_emits_nothing_for_every_style() {
    let scale = linear_scale();
    let series = series();
    let vp = viewport(10.0, series.len());
    let invalid = klinegp_core::Rect::new(0.0, 0.0, 0.0, 100.0);
    for style in ChartStyle::ALL {
        let mut builder = SceneBuilder::new();
        let stats = build_candles_with_style(
            &mut builder,
            &series,
            &vp,
            &scale,
            invalid,
            &Theme::dark(),
            style,
        );
        assert_eq!(stats.emitted, 0);
        assert_eq!(stats.visible_bars, 0);
        assert!(builder.is_empty());
    }
    let empty = Series::new("P22-EMPTY", Period::Min1);
    let vp = viewport(10.0, 0);
    for style in ChartStyle::ALL {
        let mut builder = SceneBuilder::new();
        let stats = build_candles_with_style(
            &mut builder,
            &empty,
            &vp,
            &scale,
            plot(),
            &Theme::dark(),
            style,
        );
        assert_eq!(stats.emitted, 0);
        assert_eq!(stats.visible_bars, 0);
        assert_eq!(stats.skipped_non_finite, 0);
        assert!(builder.is_empty());
    }
}

fn bar_at(index: usize) -> Bar {
    bars()[index]
}

fn bar_at_prices(ts: i64, open: f64, high: f64, low: f64, close: f64) -> Bar {
    Bar {
        ts,
        open,
        high,
        low,
        close,
        volume: 1.0,
    }
}
