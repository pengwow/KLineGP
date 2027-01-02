//! P4 多 pane chrome 与多 pane 十字光标场景验收测试（计划 §4.1、§8）。

use klinegp_core::ChartTimeZone;
use klinegp_core::DisplayOptions;
use klinegp_core::TooltipFormatter;
use klinegp_core::axis::{
    AXIS_LABEL_FONT_SIZE, PRICE_AXIS_LABEL_INSET, PriceTick, TimeTick, format_time_label,
    format_tooltip_time,
};
use klinegp_core::data::{Bar, Period, Series};
use klinegp_core::geometry::{Point, Rect};
use klinegp_core::input::CrosshairState;
use klinegp_core::layout::{
    COMPACT_PRICE_AXIS_WIDTH, ChartLayout, Pane, PaneId, PaneKind, SolvedLayout, YAxis, YAxisId,
    YAxisSide, solve_layout, solve_y_axes,
};
use klinegp_core::scale::{
    PriceScale, PriceScaleMode, Viewport, index_to_x, price_to_y, y_to_price,
};
use klinegp_core::scene::pane::{
    PriceAxisStyle, build_last_price_line, build_last_price_line_with_style, build_pane_axes,
    build_pane_axes_with_y_axis_ticks_with_style, build_pane_background, build_pane_crosshair,
    build_pane_crosshair_with_options_and_tooltip_formatter_and_style, build_pane_grid,
    last_price_tag_geometry, last_price_tag_geometry_with_style, price_tick_text_overlaps_bubble,
    price_tick_text_overlaps_bubble_with_font_size,
};
use klinegp_core::scene::{
    AXIS_BUBBLE_CORNER_RADIUS, AXIS_BUBBLE_HEIGHT, CROSSHAIR_TEXT_WIDTH_FACTOR, Dash, Layer, Prim,
    Scene, SceneBuilder, ScenePrim, TOOLTIP_CORNER_RADIUS, TOOLTIP_EDGE_MARGIN, TOOLTIP_FONT_SIZE,
    TOOLTIP_LINE_HEIGHT, TOOLTIP_PAD_X, TOOLTIP_PAD_Y, TextAlign, TextBaseline, build_background,
    build_crosshair, build_grid, build_price_axis, build_time_axis,
};
use klinegp_core::theme::{Color, Theme};

const EPS: f64 = 1e-9;
const AVAILABLE: Rect = Rect::new(0.0, 0.0, 1000.0, 700.0);
const BASE_TS: i64 = 1_700_000_000_000;
const AXIS_BUBBLE_PAD_X: f64 = 8.0;

fn default_solved() -> SolvedLayout {
    solve_layout(&ChartLayout::analysis_default(), AVAILABLE)
}

fn price_tick(y: f64, label: &str) -> PriceTick {
    PriceTick {
        value: 0.0,
        y,
        label: label.to_owned(),
    }
}

fn sample_price_ticks() -> Vec<Vec<PriceTick>> {
    vec![
        vec![price_tick(50.0, "150.00"), price_tick(100.0, "140.00")],
        vec![price_tick(380.0, "20.00")],
        vec![],
        vec![price_tick(600.0, "-5.00")],
    ]
}

fn sample_time_ticks() -> Vec<TimeTick> {
    vec![
        TimeTick {
            index: 0,
            x: 100.0,
            label: "09:30".to_owned(),
        },
        TimeTick {
            index: 30,
            x: 400.0,
            label: "10:15".to_owned(),
        },
    ]
}

fn series() -> Series {
    let bars: Vec<Bar> = (0..200)
        .map(|i| {
            let base = 100.0 + i as f64 * 0.5;
            Bar {
                ts: BASE_TS + i as i64 * 60_000,
                open: base,
                high: base + 2.0,
                low: base - 1.0,
                close: base + 0.25,
                volume: 1000.0 + i as f64 * 10.5,
            }
        })
        .collect();
    Series::from_closed("TEST", Period::Min1, bars).expect("valid fixture series")
}

fn viewport() -> Viewport {
    Viewport {
        right: 200.0,
        bar_width: 5.0,
        right_padding_ratio: 0.08,
    }
}

fn linear_scale(min: f64, max: f64) -> PriceScale {
    PriceScale {
        reverse: false,
        mode: PriceScaleMode::Linear,
        min,
        max,
        top_pad_ratio: 0.08,
        bottom_pad_ratio: 0.08,
        reference_price: None,
    }
}

fn scales() -> Vec<PriceScale> {
    vec![
        linear_scale(95.0, 210.0),
        linear_scale(100.0, 1100.0),
        linear_scale(100.0, 300.0),
        linear_scale(10.0, 20.0),
    ]
}

fn estimate_width(text: &str) -> f64 {
    text.chars().count() as f64 * TOOLTIP_FONT_SIZE * CROSSHAIR_TEXT_WIDTH_FACTOR
}

fn assert_close(actual: f64, expected: f64, tolerance: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{what}: actual {actual} != expected {expected} (tol {tolerance})"
    );
}

fn clip_rect_of(scene: &Scene, sp: &ScenePrim) -> Option<Rect> {
    sp.clip.and_then(|id| scene.clip_rect(id))
}

fn color_of(prim: &Prim) -> Color {
    match prim {
        Prim::Quad { color, .. }
        | Prim::Line { color, .. }
        | Prim::Polyline { color, .. }
        | Prim::Text { color, .. } => *color,
    }
}

fn crosshair_scene_for(
    solved: &SolvedLayout,
    price_scales: &[PriceScale],
    state: Option<CrosshairState>,
) -> (usize, Scene) {
    let s = series();
    let vp = viewport();
    let theme = Theme::dark();
    let mut builder = SceneBuilder::new();
    let count = build_pane_crosshair(&mut builder, &s, &vp, solved, price_scales, &theme, state);
    assert_eq!(count, builder.len(), "return value must equal push count");
    (count, builder.finish())
}

#[test]
fn pane_background_is_one_quad_over_available() {
    let solved = default_solved();
    let theme = Theme::dark();
    let mut builder = SceneBuilder::new();
    let count = build_pane_background(&mut builder, &solved, &theme);
    assert_eq!(count, 1);
    assert_eq!(builder.len(), 1);
    let scene = builder.finish();
    assert!(scene.clips.is_empty());
    assert_eq!(scene.prims.len(), 1);
    let sp = &scene.prims[0];
    assert_eq!(sp.layer, Layer::Background);
    assert_eq!(sp.clip, None);
    assert_eq!(
        sp.prim,
        Prim::Quad {
            rect: AVAILABLE,
            color: theme.bg,
            corner_radius: 0.0,
        }
    );

    // 没有 pane / available 无效时返回 0 且不登记任何东西。
    let empty = SolvedLayout {
        panes: vec![],
        x_axis: Rect::new(0.0, 0.0, 0.0, 0.0),
        available: AVAILABLE,
    };
    let mut builder = SceneBuilder::new();
    assert_eq!(build_pane_background(&mut builder, &empty, &theme), 0);
    assert!(builder.is_empty());
    let invalid = SolvedLayout {
        panes: solved.panes.clone(),
        x_axis: solved.x_axis,
        available: Rect::new(0.0, 0.0, 0.0, 100.0),
    };
    let mut builder = SceneBuilder::new();
    assert_eq!(build_pane_background(&mut builder, &invalid, &theme), 0);
    assert!(builder.is_empty());
}

#[test]
fn pane_grid_repeats_time_lines_per_pane_and_uses_each_pane_clip() {
    let solved = default_solved();
    let theme = Theme::dark();
    let price_ticks = sample_price_ticks();
    let time_ticks = sample_time_ticks();
    let mut builder = SceneBuilder::new();
    let count = build_pane_grid(&mut builder, &solved, &price_ticks, &time_ticks, &theme);
    assert_eq!(count, builder.len());
    let scene = builder.finish();

    let expected =
        price_ticks.iter().map(Vec::len).sum::<usize>() + time_ticks.len() * solved.panes.len();
    assert_eq!(count, 12);
    assert_eq!(count, expected);
    assert_eq!(scene.prims.len(), expected);
    assert_eq!(scene.clips.len(), 4);
    for (i, clip) in scene.clips.iter().enumerate() {
        assert_eq!(*clip, solved.panes[i].plot);
    }

    for (pane_index, pane) in solved.panes.iter().enumerate() {
        let plot = pane.plot;
        let pane_prims: Vec<&ScenePrim> = scene
            .prims
            .iter()
            .filter(|sp| clip_rect_of(&scene, sp) == Some(plot))
            .collect();
        let expected_pane_count = price_ticks[pane_index].len() + time_ticks.len();
        assert_eq!(
            pane_prims.len(),
            expected_pane_count,
            "pane {pane_index} grid prim count"
        );

        let mut horizontal = 0usize;
        let mut vertical = 0usize;
        for sp in &pane_prims {
            assert_eq!(sp.layer, Layer::Grid);
            let Prim::Line {
                from,
                to,
                width,
                color,
                dash,
            } = &sp.prim
            else {
                panic!("grid primitive must be a line");
            };
            assert_eq!(*width, 1.0);
            assert_eq!(*color, theme.grid);
            assert_eq!(*dash, None);
            if (from.y - to.y).abs() < EPS && from.x == plot.left() && to.x == plot.right() {
                horizontal += 1;
                let tick = price_ticks[pane_index]
                    .iter()
                    .find(|tick| (tick.y - from.y).abs() < EPS)
                    .unwrap_or_else(|| panic!("unexpected horizontal grid y {}", from.y));
                assert_close(tick.y, from.y, EPS, "price grid y");
            } else if (from.x - to.x).abs() < EPS && from.y == plot.top() && to.y == plot.bottom() {
                vertical += 1;
                assert!(
                    time_ticks.iter().any(|tick| (tick.x - from.x).abs() < EPS),
                    "unexpected vertical grid x {}",
                    from.x
                );
            } else {
                panic!("grid line does not match a pane plot: {from:?} -> {to:?}");
            }
        }
        assert_eq!(horizontal, price_ticks[pane_index].len());
        assert_eq!(vertical, time_ticks.len());
    }

    // 价格 tick 缺项按空处理；多余的 tick 列表被忽略。
    let short = vec![price_ticks[0].clone()];
    let mut builder = SceneBuilder::new();
    let short_count = build_pane_grid(&mut builder, &solved, &short, &time_ticks, &theme);
    assert_eq!(
        short_count,
        short[0].len() + time_ticks.len() * solved.panes.len()
    );
    let mut extra = price_ticks.clone();
    extra.push(vec![price_tick(1.0, "999.00")]);
    extra.push(vec![price_tick(2.0, "888.00")]);
    let mut builder = SceneBuilder::new();
    let extra_count = build_pane_grid(&mut builder, &solved, &extra, &time_ticks, &theme);
    assert_eq!(extra_count, count);

    // 空/无效布局返回 0 且不登记 clip。
    let empty = SolvedLayout {
        panes: vec![],
        x_axis: Rect::new(0.0, 0.0, 0.0, 0.0),
        available: AVAILABLE,
    };
    let mut builder = SceneBuilder::new();
    assert_eq!(
        build_pane_grid(&mut builder, &empty, &price_ticks, &time_ticks, &theme),
        0
    );
    assert!(builder.is_empty());
    let invalid = SolvedLayout {
        panes: solved.panes.clone(),
        x_axis: solved.x_axis,
        available: Rect::new(0.0, 0.0, 0.0, 100.0),
    };
    let mut builder = SceneBuilder::new();
    assert_eq!(
        build_pane_grid(&mut builder, &invalid, &price_ticks, &time_ticks, &theme),
        0
    );
    assert!(builder.is_empty());
}

#[test]
fn pane_axes_draw_right_axes_dividers_and_one_shared_time_axis() {
    let solved = default_solved();
    let theme = Theme::dark();
    let price_ticks = sample_price_ticks();
    let time_ticks = sample_time_ticks();
    let mut builder = SceneBuilder::new();
    let count = build_pane_axes(&mut builder, &solved, &price_ticks, &time_ticks, &theme);
    assert_eq!(count, builder.len());
    let scene = builder.finish();
    assert_eq!(count, 14);
    assert_eq!(scene.prims.len(), 14);
    assert!(
        scene.clips.is_empty(),
        "axis primitives must not be clipped"
    );
    for sp in &scene.prims {
        assert_eq!(sp.layer, Layer::Axis);
        assert_eq!(sp.clip, None);
    }

    let expected_texts: usize = price_ticks.iter().map(Vec::len).sum();
    let mut center_texts = 0usize;
    let mut right_lines = 0usize;
    let mut horizontal_lines: Vec<(f64, f64, f64)> = Vec::new();
    for sp in &scene.prims {
        match &sp.prim {
            Prim::Text {
                pos,
                text,
                size,
                color,
                align,
                baseline,
            } => {
                assert_eq!(*size, 12.0);
                assert_eq!(*color, theme.axis_text);
                assert_eq!(*baseline, TextBaseline::Middle);
                match align {
                    TextAlign::Left => {
                        let pane = solved.panes.iter().enumerate().find(|(i, pane)| {
                            price_ticks[*i].iter().any(|tick| {
                                tick.label == text.as_str()
                                    && (tick.y - pos.y).abs() < EPS
                                    && (pos.x - (pane.plot.right() + 8.0)).abs() < EPS
                            })
                        });
                        assert!(pane.is_some(), "unmatched right axis text {text}");
                    }
                    TextAlign::Right => {
                        panic!("no left axis configured; got right-aligned text {text}");
                    }
                    TextAlign::Center => {
                        center_texts += 1;
                        let tick = time_ticks
                            .iter()
                            .find(|tick| tick.label == text.as_str())
                            .unwrap_or_else(|| panic!("unknown time label {text}"));
                        assert_close(pos.x, tick.x, EPS, "time text x");
                        assert_close(
                            pos.y,
                            solved.x_axis.top() + solved.x_axis.height / 2.0,
                            EPS,
                            "time text y",
                        );
                    }
                }
            }
            Prim::Line {
                from,
                to,
                width,
                color,
                dash,
            } => {
                assert_eq!(*width, 1.0);
                assert_eq!(*color, theme.axis_line);
                assert_eq!(*dash, None);
                if from.x == to.x {
                    let pane_found = solved.panes.iter().any(|pane| {
                        (from.x - pane.plot.right()).abs() < EPS
                            && (from.y - pane.plot.top()).abs() < EPS
                            && (to.y - pane.plot.bottom()).abs() < EPS
                    });
                    assert!(
                        pane_found,
                        "unexpected vertical axis line at {from:?} -> {to:?}"
                    );
                    right_lines += 1;
                } else {
                    assert_eq!(from.y, to.y);
                    horizontal_lines.push((from.x, to.x, from.y));
                }
            }
            other => panic!("unexpected axis prim {other:?}"),
        }
    }
    assert_eq!(right_lines, 4);
    assert_eq!(center_texts, time_ticks.len());
    let left_aligned = scene
        .prims
        .iter()
        .filter(|sp| {
            matches!(
                &sp.prim,
                Prim::Text {
                    align: TextAlign::Left,
                    ..
                }
            )
        })
        .count();
    assert_eq!(left_aligned, expected_texts);

    // divider lines: 3 (between 4 panes) at outer boundary midpoints, spanning available.
    for i in 0..3 {
        let boundary = (solved.panes[i].outer.bottom() + solved.panes[i + 1].outer.top()) / 2.0;
        assert!(
            horizontal_lines.iter().any(|(x0, x1, y)| {
                (*x0 - solved.available.left()).abs() < EPS
                    && (*x1 - solved.available.right()).abs() < EPS
                    && (*y - boundary).abs() < EPS
            }),
            "missing divider at {boundary}"
        );
    }
    let x_axis = solved.x_axis;
    assert!(
        horizontal_lines.iter().any(|(x0, x1, y)| {
            (*x0 - x_axis.left()).abs() < EPS
                && (*x1 - x_axis.right()).abs() < EPS
                && (*y - x_axis.top()).abs() < EPS
        }),
        "missing x axis line"
    );
    assert_eq!(horizontal_lines.len(), 3 + 1);

    // 时间标签每个只出现一次，且所有时间文本都位于 x_axis 垂直中心。
    for tick in &time_ticks {
        let occurrences = scene
            .prims
            .iter()
            .filter(|sp| matches!(&sp.prim, Prim::Text { text, .. } if text.as_str() == tick.label))
            .count();
        assert_eq!(
            occurrences, 1,
            "label {} must appear exactly once",
            tick.label
        );
    }
    let time_texts = scene
        .prims
        .iter()
        .filter(|sp| {
            matches!(
                &sp.prim,
                Prim::Text {
                    align: TextAlign::Center,
                    ..
                }
            )
        })
        .count();
    assert_eq!(time_texts, time_ticks.len());
}

#[test]
fn pane_axes_support_left_axis_right_aligned_text_and_gap_dividers() {
    let layout = ChartLayout {
        panes: vec![
            Pane {
                id: PaneId(0),
                kind: PaneKind::Main,
                height_ratio: 1.0,
                y_axes: vec![
                    YAxis {
                        reverse: false,
                        range: klinegp_core::AxisRange::Auto,
                        id: YAxisId::PRIMARY,
                        side: YAxisSide::Left,
                        inside: false,
                        mode: PriceScaleMode::Linear,
                    },
                    YAxis {
                        reverse: false,
                        range: klinegp_core::AxisRange::Auto,
                        id: YAxisId(1),
                        side: YAxisSide::Right,
                        inside: false,
                        mode: PriceScaleMode::Linear,
                    },
                ],
                indicators: vec![],
            },
            Pane {
                id: PaneId(1),
                kind: PaneKind::Volume,
                height_ratio: 1.0,
                y_axes: vec![YAxis {
                    reverse: false,
                    range: klinegp_core::AxisRange::Auto,
                    id: YAxisId::PRIMARY,
                    side: YAxisSide::Right,
                    inside: false,
                    mode: PriceScaleMode::Linear,
                }],
                indicators: vec![],
            },
        ],
        x_axis_height: 28.0,
        y_axis_width: 50.0,
        gap: 10.0,
    };
    let solved = solve_layout(&layout, Rect::new(0.0, 0.0, 500.0, 228.0));
    assert_eq!(solved.panes.len(), 2);
    assert_eq!(solved.panes[0].left_axis.width, 50.0);
    assert_eq!(solved.panes[0].plot, Rect::new(50.0, 0.0, 400.0, 95.0));
    assert_eq!(solved.panes[1].left_axis.width, 0.0);
    assert_eq!(solved.panes[1].plot, Rect::new(0.0, 105.0, 450.0, 95.0));
    assert_eq!(solved.x_axis, Rect::new(0.0, 200.0, 450.0, 28.0));

    let theme = Theme::dark();
    let price_ticks = vec![
        vec![price_tick(20.0, "120.00"), price_tick(60.0, "110.00")],
        vec![price_tick(150.0, "20.00")],
    ];
    let time_ticks = sample_time_ticks();
    let mut builder = SceneBuilder::new();
    let count = build_pane_axes(&mut builder, &solved, &price_ticks, &time_ticks, &theme);
    let scene = builder.finish();
    assert_eq!(count, 12);
    assert_eq!(count, scene.prims.len());

    let mut left_lines = 0usize;
    let mut right_lines_at_450 = 0usize;
    let mut right_texts = 0usize;
    let mut left_texts = 0usize;
    for sp in &scene.prims {
        match &sp.prim {
            Prim::Line { from, to, .. } => {
                if from.x == to.x && (from.x - 50.0).abs() < EPS {
                    left_lines += 1;
                    assert_eq!(from.y, solved.panes[0].plot.top());
                    assert_eq!(to.y, solved.panes[0].plot.bottom());
                } else if from.x == to.x && (from.x - 450.0).abs() < EPS {
                    right_lines_at_450 += 1;
                }
            }
            Prim::Text {
                pos,
                text,
                align,
                baseline,
                size,
                color,
            } => {
                assert_eq!(*size, 12.0);
                assert_eq!(*color, theme.axis_text);
                assert_eq!(*baseline, TextBaseline::Middle);
                match align {
                    TextAlign::Right => {
                        left_texts += 1;
                        assert_close(pos.x, 50.0 - 8.0, EPS, "left text x");
                        assert!(
                            price_ticks[0].iter().any(|tick| {
                                tick.label == text.as_str() && (tick.y - pos.y).abs() < EPS
                            }),
                            "unexpected left axis text {text}"
                        );
                    }
                    TextAlign::Left => {
                        right_texts += 1;
                        assert_close(pos.x, 450.0 + 8.0, EPS, "right text x");
                    }
                    TextAlign::Center => {}
                }
            }
            other => panic!("unexpected prim {other:?}"),
        }
    }
    assert_eq!(left_lines, 1, "only pane 0 has a left axis line");
    assert_eq!(right_lines_at_450, 2, "both panes have right axis lines");
    assert_eq!(left_texts, 2, "left axis ticks right-aligned");
    assert_eq!(right_texts, 3);

    // 分隔线在 gap 中线，跨 available 全宽。
    let boundary = (solved.panes[0].outer.bottom() + solved.panes[1].outer.top()) / 2.0;
    assert_eq!(boundary, 100.0);
    assert!(scene.prims.iter().any(|sp| matches!(
        &sp.prim,
        Prim::Line { from, to, .. }
            if (from.y - boundary).abs() < EPS
                && from.x == 0.0
                && to.x == 500.0
    )));
    // 时间轴用最底 pane plot 的左右边界（450 宽），只画一次。
    assert!(scene.prims.iter().any(|sp| matches!(
        &sp.prim,
        Prim::Line { from, to, .. }
            if (from.y - 200.0).abs() < EPS && from.x == 0.0 && to.x == 450.0
    )));
    let time_texts = scene
        .prims
        .iter()
        .filter(|sp| {
            matches!(
                &sp.prim,
                Prim::Text {
                    align: TextAlign::Center,
                    ..
                }
            )
        })
        .count();
    assert_eq!(time_texts, time_ticks.len());
}

#[test]
fn pane_axes_skip_time_axis_when_x_axis_has_zero_height_or_layout_is_empty() {
    let theme = Theme::dark();
    let layout = ChartLayout {
        x_axis_height: 0.0,
        ..ChartLayout::single_main()
    };
    let solved = solve_layout(&layout, Rect::new(0.0, 0.0, 500.0, 300.0));
    assert_eq!(solved.x_axis.height, 0.0);
    let price_ticks = vec![vec![price_tick(100.0, "150.00")]];
    let time_ticks = sample_time_ticks();
    let mut builder = SceneBuilder::new();
    let count = build_pane_axes(&mut builder, &solved, &price_ticks, &time_ticks, &theme);
    assert_eq!(count, 2, "right axis line + one tick text; no time axis");
    let scene = builder.finish();
    assert!(
        !scene.prims.iter().any(|sp| matches!(
            &sp.prim,
            Prim::Text {
                align: TextAlign::Center,
                ..
            }
        )),
        "time axis text must be omitted when x_axis height is 0"
    );

    let empty = SolvedLayout {
        panes: vec![],
        x_axis: Rect::new(0.0, 0.0, 0.0, 0.0),
        available: AVAILABLE,
    };
    let mut builder = SceneBuilder::new();
    assert_eq!(
        build_pane_axes(&mut builder, &empty, &price_ticks, &time_ticks, &theme),
        0
    );
    assert!(builder.is_empty());
    let invalid = SolvedLayout {
        panes: solved.panes.clone(),
        x_axis: solved.x_axis,
        available: Rect::new(0.0, 0.0, 0.0, 100.0),
    };
    let mut builder = SceneBuilder::new();
    assert_eq!(
        build_pane_axes(&mut builder, &invalid, &price_ticks, &time_ticks, &theme),
        0
    );
    assert!(builder.is_empty());
}

#[test]
fn single_pane_scene_matches_p3_builders_visually() {
    let available = Rect::new(0.0, 0.0, 1000.0, 700.0);
    let solved = solve_layout(&ChartLayout::single_main(), available);
    let legacy = klinegp_core::layout::MainChartLayout::from_available(available);
    let theme = Theme::dark();
    let price_ticks = vec![price_tick(50.0, "150.00"), price_tick(120.0, "140.00")];
    let time_ticks = sample_time_ticks();

    // background
    let mut a = SceneBuilder::new();
    let ca = build_background(&mut a, &legacy, &theme);
    let mut b = SceneBuilder::new();
    let cb = build_pane_background(&mut b, &solved, &theme);
    assert_eq!(ca, cb);
    assert_eq!(a.finish(), b.finish());

    // grid
    let mut a = SceneBuilder::new();
    let ca = build_grid(&mut a, &legacy, &price_ticks, &time_ticks, &theme);
    let mut b = SceneBuilder::new();
    let cb = build_pane_grid(
        &mut b,
        &solved,
        std::slice::from_ref(&price_ticks),
        &time_ticks,
        &theme,
    );
    assert_eq!(ca, cb);
    assert_eq!(a.finish(), b.finish());

    // price axis + time axis vs pane axes
    let mut a = SceneBuilder::new();
    let ca = build_price_axis(&mut a, &legacy, &price_ticks, &theme)
        + build_time_axis(&mut a, &legacy, &time_ticks, &theme);
    let mut b = SceneBuilder::new();
    let cb = build_pane_axes(
        &mut b,
        &solved,
        std::slice::from_ref(&price_ticks),
        &time_ticks,
        &theme,
    );
    assert_eq!(ca, cb);
    assert_eq!(a.finish(), b.finish());

    // crosshair
    let s = series();
    let vp = viewport();
    let scale = linear_scale(95.0, 210.0);
    for state in [
        Some(CrosshairState {
            index: 100,
            y: 300.0,
        }),
        Some(CrosshairState { index: 16, y: 4.0 }),
        None,
    ] {
        let mut a = SceneBuilder::new();
        let ca = build_crosshair(&mut a, &s, &vp, &scale, &legacy, &theme, state);
        let mut b = SceneBuilder::new();
        let cb = build_pane_crosshair(&mut b, &s, &vp, &solved, &[scale], &theme, state);
        assert_eq!(ca, cb, "crosshair count for {state:?}");
        assert_eq!(a.finish(), b.finish(), "crosshair scene for {state:?}");
    }
}

/// 检查一个多 pane 十字光标场景的所有包围都落在允许区域（不溢出轴 / plot）。
fn assert_crosshair_bounds(scene: &Scene, solved: &SolvedLayout, hit: usize) {
    let theme = Theme::dark();
    let hit_pane = solved.panes[hit];
    let hit_plot = hit_pane.plot;
    let first_plot = solved.panes[0].plot;
    let x_axis = solved.x_axis;
    let inner = Rect::new(
        hit_plot.left() + TOOLTIP_EDGE_MARGIN,
        hit_plot.top() + TOOLTIP_EDGE_MARGIN,
        hit_plot.width - 2.0 * TOOLTIP_EDGE_MARGIN,
        hit_plot.height - 2.0 * TOOLTIP_EDGE_MARGIN,
    );
    for sp in &scene.prims {
        match sp.layer {
            Layer::Crosshair => match &sp.prim {
                Prim::Line {
                    width, color, dash, ..
                } => {
                    assert_eq!(*width, 1.0);
                    assert_eq!(*color, theme.crosshair);
                    assert_eq!(*dash, Some(Dash { on: 4.0, off: 4.0 }));
                    let clip = clip_rect_of(scene, sp).expect("crosshair line must be clipped");
                    assert!(
                        solved.panes.iter().any(|pane| pane.plot == clip),
                        "crosshair line clipped to a non-pane rect {clip:?}"
                    );
                }
                Prim::Quad {
                    rect,
                    color,
                    corner_radius,
                } => {
                    assert_eq!(*color, theme.tooltip_bg);
                    assert_eq!(*corner_radius, AXIS_BUBBLE_CORNER_RADIUS);
                    assert_eq!(rect.height, AXIS_BUBBLE_HEIGHT);
                    assert_eq!(sp.clip, None);
                    let axis = hit_pane.price_axis;
                    let is_price_axis = axis.width > 0.0
                        && (rect.width - axis.width).abs() < EPS
                        && (rect.x - axis.x).abs() < EPS;
                    if is_price_axis {
                        assert!(rect.y >= axis.top() - EPS);
                        assert!(rect.bottom() <= axis.bottom() + EPS);
                    } else {
                        assert!(rect.y >= x_axis.top() - EPS);
                        assert!(rect.bottom() <= x_axis.bottom() + EPS);
                        assert!(rect.x >= first_plot.left() - EPS);
                        assert!(rect.right() <= first_plot.right() + EPS);
                    }
                }
                Prim::Text {
                    pos,
                    text,
                    size,
                    color,
                    align,
                    baseline,
                } => {
                    assert_eq!(*size, TOOLTIP_FONT_SIZE);
                    assert_eq!(*color, theme.tooltip_text);
                    assert_eq!(*align, TextAlign::Center);
                    assert_eq!(*baseline, TextBaseline::Middle);
                    assert_eq!(sp.clip, None);
                    let width = estimate_width(text);
                    let axis = hit_pane.price_axis;
                    let in_axis_band = pos.y >= axis.top() - EPS && pos.y <= axis.bottom() + EPS;
                    if in_axis_band && pos.x >= axis.left() - EPS && pos.x <= axis.right() + EPS {
                        assert!(pos.x - width / 2.0 >= axis.left() - EPS);
                        assert!(pos.x + width / 2.0 <= axis.right() + EPS);
                        assert!(pos.y - 6.0 >= axis.top() - EPS);
                        assert!(pos.y + 6.0 <= axis.bottom() + EPS);
                    } else {
                        assert!(pos.x - width / 2.0 >= first_plot.left() - EPS);
                        assert!(pos.x + width / 2.0 <= first_plot.right() + EPS);
                        assert!(pos.y - 6.0 >= x_axis.top() - EPS);
                        assert!(pos.y + 6.0 <= x_axis.bottom() + EPS);
                    }
                }
                other => panic!("unexpected Crosshair prim {other:?}"),
            },
            Layer::Tooltip => match &sp.prim {
                Prim::Quad {
                    rect,
                    color,
                    corner_radius,
                } => {
                    assert_eq!(*color, theme.tooltip_bg);
                    assert_eq!(*corner_radius, TOOLTIP_CORNER_RADIUS);
                    assert_eq!(sp.clip, None);
                    assert!(rect.x >= inner.left() - EPS);
                    assert!(rect.y >= inner.top() - EPS);
                    assert!(rect.right() <= inner.right() + EPS);
                    assert!(rect.bottom() <= inner.bottom() + EPS);
                }
                Prim::Text {
                    pos,
                    text,
                    size,
                    color,
                    align,
                    baseline,
                } => {
                    assert_eq!(*size, TOOLTIP_FONT_SIZE);
                    assert_eq!(*color, theme.tooltip_text);
                    assert_eq!(*align, TextAlign::Left);
                    assert_eq!(*baseline, TextBaseline::Top);
                    assert_eq!(sp.clip, None);
                    let width = estimate_width(text);
                    let height = *size * (TOOLTIP_LINE_HEIGHT / TOOLTIP_FONT_SIZE);
                    assert!(pos.x >= inner.left() - EPS);
                    assert!(pos.x + width <= inner.right() + EPS);
                    assert!(pos.y >= inner.top() - EPS);
                    assert!(pos.y + height <= inner.bottom() + EPS);
                }
                other => panic!("unexpected Tooltip prim {other:?}"),
            },
            other => panic!("unexpected layer {other:?} in crosshair scene"),
        }
    }
}

#[test]
fn crosshair_on_main_pane_draws_all_primitives_with_expected_clips() {
    let solved = default_solved();
    let scales = scales();
    let theme = Theme::dark();
    let vp = viewport();
    let s = series();
    let index = 100usize;
    let y = 100.0;
    let (count, scene) = crosshair_scene_for(&solved, &scales, Some(CrosshairState { index, y }));
    assert_eq!(count, 17);
    assert_eq!(count, scene.prims.len());
    let expected_clips: Vec<Rect> = solved.panes.iter().map(|pane| pane.plot).collect();
    assert_eq!(scene.clips, expected_clips);

    let main_plot = solved.panes[0].plot;
    let main_axis = solved.panes[0].price_axis;
    let x_axis = solved.x_axis;
    let x_expected =
        index_to_x(&vp, index as f64, main_plot).clamp(main_plot.left(), main_plot.right());
    assert_close(x_expected, 424.0, EPS, "expected crosshair x");

    let mut vertical = 0usize;
    let mut horizontal = 0usize;
    for sp in scene.prims.iter().filter(|sp| sp.layer == Layer::Crosshair) {
        if let Prim::Line {
            from,
            to,
            width,
            color,
            dash,
        } = &sp.prim
        {
            assert_eq!(*width, 1.0);
            assert_eq!(*color, theme.crosshair);
            assert_eq!(*dash, Some(Dash { on: 4.0, off: 4.0 }));
            let clip = clip_rect_of(&scene, sp).expect("crosshair line clip");
            if (from.x - to.x).abs() < EPS {
                vertical += 1;
                let pane_index = solved
                    .panes
                    .iter()
                    .position(|pane| pane.plot == clip)
                    .expect("vertical line clip must be a pane plot");
                let plot = solved.panes[pane_index].plot;
                assert_close(from.x, x_expected, EPS, "vertical x");
                assert_close(to.x, x_expected, EPS, "vertical x");
                assert_eq!(from.y, plot.top());
                assert_eq!(to.y, plot.bottom());
            } else {
                horizontal += 1;
                assert_eq!(clip, main_plot);
                assert_eq!(from.x, main_plot.left());
                assert_eq!(to.x, main_plot.right());
                assert_eq!(from.y, y);
                assert_eq!(to.y, y);
            }
        }
    }
    assert_eq!(vertical, 4, "one vertical line per pane");
    assert_eq!(horizontal, 1, "horizontal line only in hit pane");

    // quads: one price bubble in the hit pane's price axis + one time bubble in x_axis.
    let quads: Vec<(Rect, Color, f64, Option<klinegp_core::scene::ClipId>)> = scene
        .prims
        .iter()
        .filter_map(|sp| match &sp.prim {
            Prim::Quad {
                rect,
                color,
                corner_radius,
            } if sp.layer == Layer::Crosshair => Some((*rect, *color, *corner_radius, sp.clip)),
            _ => None,
        })
        .collect();
    assert_eq!(quads.len(), 2);
    let price_quad = quads
        .iter()
        .find(|(rect, ..)| {
            (rect.x - main_axis.x).abs() < EPS && (rect.width - main_axis.width).abs() < EPS
        })
        .expect("price bubble quad");
    assert_eq!(price_quad.0.height, AXIS_BUBBLE_HEIGHT);
    assert_eq!(price_quad.1, theme.tooltip_bg);
    assert_eq!(price_quad.2, AXIS_BUBBLE_CORNER_RADIUS);
    assert_eq!(price_quad.3, None);
    assert!(price_quad.0.y >= main_axis.top() - EPS);
    assert!(price_quad.0.bottom() <= main_axis.bottom() + EPS);
    let time_quad = quads
        .iter()
        .find(|(rect, ..)| *rect != price_quad.0)
        .expect("time bubble quad");
    assert_eq!(time_quad.0.height, AXIS_BUBBLE_HEIGHT);
    assert_eq!(time_quad.1, theme.tooltip_bg);
    assert_eq!(time_quad.2, AXIS_BUBBLE_CORNER_RADIUS);
    assert_eq!(time_quad.3, None);
    assert_close(
        time_quad.0.y,
        x_axis.top() + x_axis.height / 2.0 - AXIS_BUBBLE_HEIGHT / 2.0,
        EPS,
        "time bubble y centered in x_axis",
    );
    assert!(time_quad.0.x >= main_plot.left() - EPS);
    assert!(time_quad.0.right() <= main_plot.right() + EPS);
    assert!(time_quad.0.y >= x_axis.top() - EPS);
    assert!(time_quad.0.bottom() <= x_axis.bottom() + EPS);

    // crosshair texts: price bubble label + time label.
    let crosshair_texts: Vec<(Point, String, bool)> = scene
        .prims
        .iter()
        .filter_map(|sp| match &sp.prim {
            Prim::Text {
                pos,
                text,
                size,
                color,
                align,
                baseline,
            } if sp.layer == Layer::Crosshair => {
                assert_eq!(*size, TOOLTIP_FONT_SIZE);
                assert_eq!(*color, theme.tooltip_text);
                assert_eq!(*align, TextAlign::Center);
                assert_eq!(*baseline, TextBaseline::Middle);
                assert_eq!(sp.clip, None);
                Some((*pos, text.to_string(), *align == TextAlign::Center))
            }
            _ => None,
        })
        .collect();
    assert_eq!(crosshair_texts.len(), 2);
    let expected_price = y_to_price(&scales[0], y, main_plot);
    assert!(expected_price.is_finite());
    let price_text = crosshair_texts
        .iter()
        .find(|(pos, ..)| (pos.x - (main_axis.x + main_axis.width / 2.0)).abs() < EPS)
        .expect("price bubble text");
    assert_eq!(price_text.1, format!("{expected_price:.2}"));
    assert_close(
        price_text.0.y,
        price_quad.0.y + AXIS_BUBBLE_HEIGHT / 2.0,
        EPS,
        "price text y",
    );
    let bar = s.get(index).expect("bar exists");
    let time_label = format_time_label(bar.ts, s.period());
    let time_text = crosshair_texts
        .iter()
        .find(|(.., text, _)| text == &time_label)
        .expect("time bubble text");
    assert_close(
        time_quad.0.width,
        estimate_width(&time_label) + 2.0 * AXIS_BUBBLE_PAD_X,
        EPS,
        "time bubble width",
    );
    assert_close(
        time_text.0.x,
        time_quad.0.x + time_quad.0.width / 2.0,
        EPS,
        "time text x",
    );
    assert_close(
        time_text.0.y,
        x_axis.top() + x_axis.height / 2.0,
        EPS,
        "time text y",
    );

    // tooltip: 8 prims (quad + 7 lines) inside the main pane's inset rect, no clip.
    let tooltip: Vec<&ScenePrim> = scene
        .prims
        .iter()
        .filter(|sp| sp.layer == Layer::Tooltip)
        .collect();
    assert_eq!(tooltip.len(), 8);
    let tooltip_quad = tooltip
        .iter()
        .find_map(|sp| match &sp.prim {
            Prim::Quad {
                rect,
                color,
                corner_radius,
            } => Some((*rect, *color, *corner_radius)),
            _ => None,
        })
        .expect("tooltip quad");
    assert_eq!(tooltip_quad.1, theme.tooltip_bg);
    assert_eq!(tooltip_quad.2, TOOLTIP_CORNER_RADIUS);
    let inner = Rect::new(
        main_plot.left() + TOOLTIP_EDGE_MARGIN,
        main_plot.top() + TOOLTIP_EDGE_MARGIN,
        main_plot.width - 2.0 * TOOLTIP_EDGE_MARGIN,
        main_plot.height - 2.0 * TOOLTIP_EDGE_MARGIN,
    );
    assert!(tooltip_quad.0.x >= inner.left() - EPS);
    assert!(tooltip_quad.0.y >= inner.top() - EPS);
    assert!(tooltip_quad.0.right() <= inner.right() + EPS);
    assert!(tooltip_quad.0.bottom() <= inner.bottom() + EPS);
    let previous = s.get(index - 1).expect("previous bar").close;
    let change = (bar.close - previous) / previous * 100.0;
    let expected_lines = vec![
        format_tooltip_time(bar.ts),
        format!("O {:.2}", bar.open),
        format!("H {:.2}", bar.high),
        format!("L {:.2}", bar.low),
        format!("C {:.2}", bar.close),
        format!("Chg {change:+.2}%"),
        format!("Vol {:.2}", bar.volume),
    ];
    let mut shown_lines = Vec::new();
    for (line_index, sp) in tooltip.iter().enumerate() {
        assert_eq!(sp.clip, None);
        if let Prim::Text {
            pos,
            text,
            size,
            color,
            align,
            baseline,
        } = &sp.prim
        {
            assert_eq!(*size, TOOLTIP_FONT_SIZE);
            assert_eq!(*color, theme.tooltip_text);
            assert_eq!(*align, TextAlign::Left);
            assert_eq!(*baseline, TextBaseline::Top);
            assert_close(
                pos.x,
                tooltip_quad.0.x + TOOLTIP_PAD_X,
                EPS,
                "tooltip text x",
            );
            let expected_y =
                tooltip_quad.0.y + TOOLTIP_PAD_Y + shown_lines.len() as f64 * TOOLTIP_LINE_HEIGHT;
            assert_close(pos.y, expected_y, EPS, "tooltip text y");
            shown_lines.push(text.to_string());
            let _ = line_index;
        }
    }
    assert_eq!(shown_lines, expected_lines);

    assert_crosshair_bounds(&scene, &solved, 0);
}

#[test]
fn crosshair_on_every_pane_uses_hit_pane_scale_axis_and_clip() {
    let solved = default_solved();
    let scales = scales();
    let vp = viewport();
    let index = 100usize;
    for hit in 0..solved.panes.len() {
        let pane = solved.panes[hit];
        let y = pane.plot.top() + pane.plot.height / 2.0;
        let (count, scene) =
            crosshair_scene_for(&solved, &scales, Some(CrosshairState { index, y }));
        let expected_tooltip = if hit == 0 { 8 } else { 0 };
        assert_eq!(count, 9 + expected_tooltip, "hit pane {hit} count");
        assert_eq!(
            scene
                .prims
                .iter()
                .filter(|sp| sp.layer == Layer::Tooltip)
                .count(),
            expected_tooltip,
            "hit pane {hit} tooltip count"
        );

        // 水平线在命中 pane，clip 为命中 pane.plot。
        let horizontal: Vec<(Point, Point, Rect)> = scene
            .prims
            .iter()
            .filter_map(|sp| match &sp.prim {
                Prim::Line { from, to, .. }
                    if sp.layer == Layer::Crosshair && (from.y - to.y).abs() < EPS =>
                {
                    Some((*from, *to, clip_rect_of(&scene, sp).expect("clip")))
                }
                _ => None,
            })
            .collect();
        assert_eq!(horizontal.len(), 1, "hit pane {hit} horizontal line");
        let (from, to, clip) = horizontal[0];
        assert_eq!(clip, pane.plot, "hit pane {hit} horizontal clip");
        assert_eq!(from.x, pane.plot.left());
        assert_eq!(to.x, pane.plot.right());
        assert_close(from.y, y, EPS, "hit pane horizontal y");
        assert_close(to.y, y, EPS, "hit pane horizontal y");

        // 竖线仍覆盖所有 pane，各用自己 plot 的 clip。
        let vertical: Vec<(Rect, f64)> = scene
            .prims
            .iter()
            .filter_map(|sp| match &sp.prim {
                Prim::Line { from, to, .. }
                    if sp.layer == Layer::Crosshair && (from.x - to.x).abs() < EPS =>
                {
                    Some((clip_rect_of(&scene, sp).expect("clip"), from.x))
                }
                _ => None,
            })
            .collect();
        assert_eq!(vertical.len(), solved.panes.len());
        for (i, (clip, x)) in vertical.iter().enumerate() {
            assert_eq!(*clip, solved.panes[i].plot);
            let expected_x =
                index_to_x(&vp, index as f64, pane.plot).clamp(pane.plot.left(), pane.plot.right());
            assert_close(*x, expected_x, EPS, "vertical x");
        }

        // 价格气泡使用命中 pane 的 price_scales[hit] 与 price_axis。
        let expected_price = y_to_price(&scales[hit], y, pane.plot);
        let expected_label = format!("{expected_price:.2}");
        let price_text = scene
            .prims
            .iter()
            .filter_map(|sp| match &sp.prim {
                Prim::Text { pos, text, .. }
                    if sp.layer == Layer::Crosshair
                        && (pos.x - (pane.price_axis.x + pane.price_axis.width / 2.0)).abs()
                            < EPS
                        && pos.y >= pane.plot.top()
                        && pos.y <= pane.plot.bottom() =>
                {
                    Some(text.to_string())
                }
                _ => None,
            })
            .find(|text| text.parse::<f64>().is_ok())
            .unwrap_or_else(|| panic!("hit pane {hit} missing numeric price bubble text"));
        assert_eq!(
            price_text, expected_label,
            "hit pane {hit} price bubble value"
        );
        assert_eq!(
            scene
                .prims
                .iter()
                .filter(|sp| matches!(
                    &sp.prim,
                    Prim::Quad { rect, .. }
                        if sp.layer == Layer::Crosshair
                            && (rect.x - pane.price_axis.x).abs() < EPS
                            && (rect.width - pane.price_axis.width).abs() < EPS
                ))
                .count(),
            1,
            "hit pane {hit} price bubble quad"
        );
        assert_crosshair_bounds(&scene, &solved, hit);
    }
}

#[test]
fn crosshair_misses_gap_axes_bad_index_and_invalid_inputs_return_zero() {
    let solved = default_solved();
    let scales = scales();
    let vp = viewport();
    let s = series();
    let theme = Theme::dark();
    let y_ok = 100.0;
    let index_ok = 100usize;
    let good_state = Some(CrosshairState {
        index: index_ok,
        y: y_ok,
    });

    let assert_zero = |builder: &mut SceneBuilder, count: usize, what: &str| {
        assert_eq!(count, 0, "{what}: count");
        assert!(builder.is_empty(), "{what}: builder must be empty");
        let scene = std::mem::take(builder).finish();
        assert!(scene.clips.is_empty(), "{what}: clips");
    };

    // None / 越界 index / y 在 x_axis / y 越界 / 非有限 y。
    let bad_states = [
        (None, "none"),
        (
            Some(CrosshairState {
                index: s.len(),
                y: y_ok,
            }),
            "index == len",
        ),
        (
            Some(CrosshairState {
                index: usize::MAX,
                y: y_ok,
            }),
            "index usize::MAX",
        ),
        (
            Some(CrosshairState {
                index: index_ok,
                y: solved.x_axis.top() + solved.x_axis.height / 2.0,
            }),
            "y in x_axis",
        ),
        (
            Some(CrosshairState {
                index: index_ok,
                y: -1.0,
            }),
            "y above plot",
        ),
        (
            Some(CrosshairState {
                index: index_ok,
                y: AVAILABLE.bottom() + 10.0,
            }),
            "y below available",
        ),
        (
            Some(CrosshairState {
                index: index_ok,
                y: f64::NAN,
            }),
            "y NaN",
        ),
        (
            Some(CrosshairState {
                index: index_ok,
                y: f64::INFINITY,
            }),
            "y inf",
        ),
    ];
    for (state, what) in bad_states {
        let mut builder = SceneBuilder::new();
        let count = build_pane_crosshair(&mut builder, &s, &vp, &solved, &scales, &theme, state);
        assert_zero(&mut builder, count, what);
    }

    // 价格 scales 长度不对齐。
    let mut builder = SceneBuilder::new();
    let count = build_pane_crosshair(
        &mut builder,
        &s,
        &vp,
        &solved,
        &scales[..3],
        &theme,
        good_state,
    );
    assert_zero(&mut builder, count, "price_scales length mismatch");

    // viewport 非法。
    let bad_vps = [
        Viewport {
            right: f64::NAN,
            ..vp
        },
        Viewport {
            bar_width: 0.0,
            ..vp
        },
        Viewport {
            right_padding_ratio: f64::NAN,
            ..vp
        },
    ];
    for bad_vp in bad_vps {
        let mut builder = SceneBuilder::new();
        let count = build_pane_crosshair(
            &mut builder,
            &s,
            &bad_vp,
            &solved,
            &scales,
            &theme,
            good_state,
        );
        assert_zero(&mut builder, count, "bad viewport");
    }

    // 空 series 与空 solved。
    let empty_series = Series::new("E", Period::Min1);
    let mut builder = SceneBuilder::new();
    let count = build_pane_crosshair(
        &mut builder,
        &empty_series,
        &vp,
        &solved,
        &scales,
        &theme,
        good_state,
    );
    assert_zero(&mut builder, count, "empty series");
    let empty_solved = SolvedLayout {
        panes: vec![],
        x_axis: Rect::new(0.0, 0.0, 0.0, 0.0),
        available: AVAILABLE,
    };
    let mut builder = SceneBuilder::new();
    let count = build_pane_crosshair(
        &mut builder,
        &s,
        &vp,
        &empty_solved,
        &[],
        &theme,
        good_state,
    );
    assert_zero(&mut builder, count, "empty solved");

    // gap 内与 gap 的边界不命中。
    let gap_layout = ChartLayout {
        gap: 10.0,
        ..ChartLayout::analysis_default()
    };
    let gap_solved = solve_layout(&gap_layout, AVAILABLE);
    let gap_y = (gap_solved.panes[0].outer.bottom() + gap_solved.panes[1].outer.top()) / 2.0;
    assert!(gap_y > gap_solved.panes[0].plot.bottom());
    assert!(gap_y < gap_solved.panes[1].plot.top());
    let mut builder = SceneBuilder::new();
    let count = build_pane_crosshair(
        &mut builder,
        &s,
        &vp,
        &gap_solved,
        &scales,
        &theme,
        Some(CrosshairState {
            index: index_ok,
            y: gap_y,
        }),
    );
    assert_zero(&mut builder, count, "gap");

    // y 恰在两 pane 边界上：多个命中取最靠上（pane 0）。
    let boundary_y = solved.panes[0].plot.bottom();
    let (count, scene) = crosshair_scene_for(
        &solved,
        &scales,
        Some(CrosshairState {
            index: index_ok,
            y: boundary_y,
        }),
    );
    assert_eq!(count, 17);
    let horizontal_clip = scene.prims.iter().find_map(|sp| match &sp.prim {
        Prim::Line { from, to, .. }
            if sp.layer == Layer::Crosshair && (from.y - to.y).abs() < EPS =>
        {
            clip_rect_of(&scene, sp)
        }
        _ => None,
    });
    assert_eq!(horizontal_clip, Some(solved.panes[0].plot));
}

#[test]
fn crosshair_tooltip_flips_at_pane_edges_and_stays_inside_inset_rect() {
    let solved = default_solved();
    let scales = scales();
    let vp = viewport();
    let plot = solved.panes[0].plot;
    let inner = Rect::new(
        plot.left() + TOOLTIP_EDGE_MARGIN,
        plot.top() + TOOLTIP_EDGE_MARGIN,
        plot.width - 2.0 * TOOLTIP_EDGE_MARGIN,
        plot.height - 2.0 * TOOLTIP_EDGE_MARGIN,
    );
    // (index, y, flip_left?, flip_up?)
    let corners = [
        (16usize, 4.0_f64, false, false),
        (197usize, 4.0, true, false),
        (16usize, plot.bottom() - 4.0, false, true),
        (197usize, plot.bottom() - 4.0, true, true),
    ];
    for (index, y, flip_left, flip_up) in corners {
        let (count, scene) =
            crosshair_scene_for(&solved, &scales, Some(CrosshairState { index, y }));
        assert_eq!(count, 17, "corner {index}/{y} should draw all primitives");
        let quad = scene
            .prims
            .iter()
            .find_map(|sp| match &sp.prim {
                Prim::Quad { rect, .. } if sp.layer == Layer::Tooltip => Some(*rect),
                _ => None,
            })
            .expect("tooltip quad");
        assert!(quad.x >= inner.left() - EPS);
        assert!(quad.y >= inner.top() - EPS);
        assert!(quad.right() <= inner.right() + EPS);
        assert!(quad.bottom() <= inner.bottom() + EPS);
        let x = index_to_x(&vp, index as f64, plot).clamp(plot.left(), plot.right());
        if flip_left {
            assert!(
                quad.right() <= x + EPS,
                "tooltip must flip left at {index}/{y}"
            );
        } else {
            assert!(quad.x >= x - EPS, "tooltip must sit right at {index}/{y}");
        }
        if flip_up {
            assert!(
                quad.bottom() <= y + EPS,
                "tooltip must flip up at {index}/{y}"
            );
        } else {
            assert!(quad.y >= y - EPS, "tooltip must sit below at {index}/{y}");
        }
        let labels: Vec<&str> = scene
            .prims
            .iter()
            .filter(|sp| sp.layer == Layer::Tooltip)
            .filter_map(|sp| match &sp.prim {
                Prim::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(labels.len(), 7);
        for sp in scene.prims.iter().filter(|sp| sp.layer == Layer::Tooltip) {
            if let Prim::Text { pos, text, .. } = &sp.prim {
                let width = estimate_width(text);
                assert!(pos.x >= quad.left() - EPS && pos.x + width <= quad.right() + EPS);
                assert!(
                    pos.y >= quad.top() - EPS && pos.y + TOOLTIP_LINE_HEIGHT <= quad.bottom() + EPS
                );
            }
        }
        assert_crosshair_bounds(&scene, &solved, 0);
    }
}

#[test]
fn crosshair_tooltip_is_skipped_when_hit_pane_is_too_short() {
    let solved = default_solved();
    let scales = scales();
    // 副图高度 107.52 -> 内缩后 95.52 < tooltip 高度 128。
    let hit = 1usize;
    let pane = solved.panes[hit];
    assert!(pane.plot.height - 2.0 * TOOLTIP_EDGE_MARGIN < 128.0);
    let y = pane.plot.top() + 20.0;
    let (count, scene) =
        crosshair_scene_for(&solved, &scales, Some(CrosshairState { index: 100, y }));
    assert_eq!(count, 9);
    assert!(!scene.prims.iter().any(|sp| sp.layer == Layer::Tooltip));
    assert_eq!(
        scene
            .prims
            .iter()
            .filter(|sp| sp.layer == Layer::Crosshair && matches!(sp.prim, Prim::Line { .. }))
            .count(),
        solved.panes.len() + 1,
    );
    assert_crosshair_bounds(&scene, &solved, hit);

    // 即便主图很矮（单 pane 时）也按同样规则跳过 tooltip，但十字线仍画。
    let small = solve_layout(
        &ChartLayout::single_main(),
        Rect::new(0.0, 0.0, 400.0, 140.0),
    );
    let small_plot = small.panes[0].plot;
    assert!(small_plot.height - 2.0 * TOOLTIP_EDGE_MARGIN < 128.0);
    let (count, scene) = crosshair_scene_for(
        &small,
        &[scales[0]],
        Some(CrosshairState {
            index: 100,
            y: small_plot.top() + 10.0,
        }),
    );
    assert!(!scene.prims.iter().any(|sp| sp.layer == Layer::Tooltip));
    assert_eq!(
        scene
            .prims
            .iter()
            .filter(|sp| sp.layer == Layer::Crosshair && matches!(sp.prim, Prim::Line { .. }))
            .count(),
        2,
    );
    assert!(count >= 2);
}

#[test]
fn crosshair_price_bubble_is_skipped_when_hit_pane_axis_is_too_narrow() {
    // 通过 y_axis_width 缩小价格轴到 10px：气泡放不下，但虚线仍画。
    let layout = ChartLayout {
        y_axis_width: 10.0,
        ..ChartLayout::single_main()
    };
    let solved = solve_layout(&layout, Rect::new(0.0, 0.0, 1000.0, 700.0));
    let scale = linear_scale(95.0, 210.0);
    assert_eq!(solved.panes[0].price_axis.width, 10.0);
    let (count, scene) = crosshair_scene_for(
        &solved,
        &[scale],
        Some(CrosshairState {
            index: 100,
            y: 300.0,
        }),
    );
    // vertical 1 + horizontal 1 + time bubble 2 + tooltip 8 = 12（无价格气泡）。
    assert_eq!(count, 12);
    assert_eq!(
        scene
            .prims
            .iter()
            .filter(|sp| { sp.layer == Layer::Crosshair && matches!(sp.prim, Prim::Quad { .. }) })
            .count(),
        1,
        "only the time bubble quad remains"
    );
    assert_eq!(
        scene
            .prims
            .iter()
            .filter(|sp| { sp.layer == Layer::Crosshair && matches!(sp.prim, Prim::Line { .. }) })
            .count(),
        2,
    );
}

#[test]
fn pane_scene_colors_come_only_from_theme_tokens() {
    let solved = default_solved();
    let scales = scales();
    let price_ticks = sample_price_ticks();
    let time_ticks = sample_time_ticks();
    for theme in [Theme::dark(), Theme::light()] {
        let mut builder = SceneBuilder::new();
        build_pane_background(&mut builder, &solved, &theme);
        build_pane_grid(&mut builder, &solved, &price_ticks, &time_ticks, &theme);
        build_pane_axes(&mut builder, &solved, &price_ticks, &time_ticks, &theme);
        let chrome = builder.finish();
        for sp in &chrome.prims {
            let color = color_of(&sp.prim);
            let allowed = match sp.layer {
                Layer::Background => vec![theme.bg],
                Layer::Grid => vec![theme.grid],
                Layer::Axis => vec![theme.axis_line, theme.axis_text],
                other => panic!("unexpected chrome layer {other:?}"),
            };
            assert!(
                allowed.contains(&color),
                "chrome color {color:?} is not a theme token for layer {:?}",
                sp.layer
            );
        }
        let (_, scene) = {
            let s = series();
            let vp = viewport();
            let mut builder = SceneBuilder::new();
            let count = build_pane_crosshair(
                &mut builder,
                &s,
                &vp,
                &solved,
                &scales,
                &theme,
                Some(CrosshairState {
                    index: 100,
                    y: 100.0,
                }),
            );
            assert!(count > 0);
            (count, builder.finish())
        };
        for sp in &scene.prims {
            let color = color_of(&sp.prim);
            let allowed = match sp.layer {
                Layer::Crosshair => vec![theme.crosshair, theme.tooltip_bg, theme.tooltip_text],
                Layer::Tooltip => vec![theme.tooltip_bg, theme.tooltip_text],
                other => panic!("unexpected crosshair layer {other:?}"),
            };
            assert!(
                allowed.contains(&color),
                "crosshair color {color:?} is not a theme token for layer {:?}",
                sp.layer
            );
        }
    }
}

#[test]
fn last_price_line_draws_dashed_plot_line_and_axis_label() {
    let plot = Rect::new(20.0, 10.0, 400.0, 200.0);
    let axis = Rect::new(420.0, 10.0, 80.0, 200.0);
    let scale = linear_scale(100.0, 200.0);
    let display = DisplayOptions {
        price_precision: Some(2),
        trim_trailing_zeros: false,
        ..DisplayOptions::default()
    };
    let price = 150.0;
    let expected_y = price_to_y(&scale, price, plot);
    let label = display.format_price(price);
    assert_eq!(label, "150.00");

    for theme in [Theme::dark(), Theme::light()] {
        let mut builder = SceneBuilder::new();
        let count =
            build_last_price_line(&mut builder, plot, axis, price, &scale, &theme, &display);
        assert_eq!(count, 3);
        assert_eq!(builder.len(), 3);
        let scene = builder.finish();
        assert_eq!(scene.clips, vec![plot]);
        assert_eq!(scene.prims.len(), 3);

        let line = scene
            .prims
            .iter()
            .find(|sp| matches!(sp.prim, Prim::Line { .. }))
            .expect("last price dashed line");
        assert_eq!(line.layer, Layer::Overlay);
        assert_eq!(clip_rect_of(&scene, line), Some(plot));
        match &line.prim {
            Prim::Line {
                from,
                to,
                width,
                color,
                dash,
            } => {
                assert_close(from.x, plot.left(), EPS, "line left");
                assert_close(to.x, plot.right(), EPS, "line right");
                assert_close(from.y, expected_y, EPS, "line y start");
                assert_close(to.y, expected_y, EPS, "line y end");
                assert_eq!(*width, 1.0);
                assert_eq!(*color, theme.series_palette[0]);
                assert_eq!(*dash, Some(Dash { on: 6.0, off: 4.0 }));
            }
            other => panic!("expected last price line, got {other:?}"),
        }

        let bubble = scene
            .prims
            .iter()
            .find(|sp| matches!(sp.prim, Prim::Quad { .. }))
            .expect("last price label bubble");
        assert_eq!(bubble.layer, Layer::Overlay);
        assert_eq!(bubble.clip, None);
        match &bubble.prim {
            Prim::Quad {
                rect,
                color,
                corner_radius,
            } => {
                assert_close(rect.x, axis.x, EPS, "label x");
                assert_close(rect.width, axis.width, EPS, "label width");
                assert_eq!(rect.height, AXIS_BUBBLE_HEIGHT);
                assert_close(rect.y + rect.height / 2.0, expected_y, EPS, "label center");
                assert_eq!(*color, theme.series_palette[0]);
                assert_eq!(*corner_radius, AXIS_BUBBLE_CORNER_RADIUS);
            }
            other => panic!("expected last price label bubble, got {other:?}"),
        }

        let text = scene
            .prims
            .iter()
            .find(|sp| matches!(sp.prim, Prim::Text { .. }))
            .expect("last price label text");
        assert_eq!(text.layer, Layer::Overlay);
        assert_eq!(text.clip, None);
        match &text.prim {
            Prim::Text {
                pos,
                text,
                size,
                color,
                align,
                baseline,
            } => {
                assert_close(pos.x, axis.x + axis.width / 2.0, EPS, "label center x");
                assert_close(pos.y, expected_y, EPS, "label center y");
                assert_eq!(text.as_str(), label);
                assert_eq!(*size, TOOLTIP_FONT_SIZE);
                assert_eq!(*color, theme.bg);
                assert_eq!(*align, TextAlign::Center);
                assert_eq!(*baseline, TextBaseline::Middle);
            }
            other => panic!("expected last price label text, got {other:?}"),
        }
    }
}

#[test]
fn last_price_line_skips_hidden_prices_and_keeps_line_when_axis_unusable() {
    let plot = Rect::new(20.0, 10.0, 400.0, 200.0);
    let axis = Rect::new(420.0, 10.0, 80.0, 200.0);
    let scale = linear_scale(100.0, 200.0);
    let theme = Theme::dark();
    let display = DisplayOptions::default();

    for price in [f64::NAN, f64::INFINITY, 50.0, 250.0] {
        let mut builder = SceneBuilder::new();
        let count =
            build_last_price_line(&mut builder, plot, axis, price, &scale, &theme, &display);
        assert_eq!(count, 0, "price {price} must not draw");
        let scene = builder.finish();
        assert!(scene.prims.is_empty());
        assert!(scene.clips.is_empty());
    }

    // 零宽 / 过矮的价格轴仍只画虚线，不产生无法定位的标签。
    for unusable in [
        Rect::new(420.0, 10.0, 0.0, 200.0),
        Rect::new(420.0, 10.0, 80.0, 10.0),
    ] {
        let mut builder = SceneBuilder::new();
        let count = build_last_price_line(
            &mut builder,
            plot,
            unusable,
            150.0,
            &scale,
            &theme,
            &display,
        );
        assert_eq!(count, 1, "line only for unusable axis {unusable:?}");
        let scene = builder.finish();
        assert_eq!(scene.clips, vec![plot]);
        assert_eq!(scene.prims.len(), 1);
        assert!(matches!(scene.prims[0].prim, Prim::Line { .. }));
    }

    // 轴很窄但可用：标签不再被丢弃，气泡右缘贴轴右缘、向左伸入 plot。
    let narrow_axis = Rect::new(420.0, 10.0, 10.0, 200.0);
    let mut builder = SceneBuilder::new();
    let count = build_last_price_line(
        &mut builder,
        plot,
        narrow_axis,
        150.0,
        &scale,
        &theme,
        &display,
    );
    assert_eq!(count, 3, "line + bubble quad + label text");
    let scene = builder.finish();
    assert_eq!(scene.clips, vec![plot]);
    assert_eq!(scene.prims.len(), 3);
    let bubble = scene
        .prims
        .iter()
        .find_map(|sp| match &sp.prim {
            Prim::Quad { rect, .. } => Some(*rect),
            _ => None,
        })
        .expect("label bubble quad");
    // 默认 DisplayOptions（trim=true）：显示 "150"，但按未折叠的 "150.00" 预留
    // 6 字符宽度 6×7.44+16=60.64；宽度取 max(10, 60.64)。
    assert_close(bubble.width, 60.64, EPS, "narrow-axis bubble width");
    assert_close(
        bubble.right(),
        narrow_axis.right(),
        EPS,
        "bubble right edge",
    );
    assert_close(
        bubble.left(),
        narrow_axis.right() - 60.64,
        EPS,
        "bubble extends left",
    );
    assert_eq!(bubble.height, AXIS_BUBBLE_HEIGHT);
    let texts = scene
        .prims
        .iter()
        .filter_map(|sp| match &sp.prim {
            Prim::Text {
                pos,
                text,
                size,
                align,
                baseline,
                ..
            } => Some((
                text.to_string(),
                *pos,
                *align,
                *baseline,
                *size,
                sp.layer,
                clip_rect_of(&scene, sp),
            )),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(texts.len(), 1);
    let (text, pos, align, baseline, size, layer, clip) = &texts[0];
    assert_eq!(text, "150");
    assert_eq!(*size, TOOLTIP_FONT_SIZE);
    assert_eq!(*layer, Layer::Overlay);
    assert_eq!(*clip, None);
    assert_eq!(*align, TextAlign::Center);
    assert_eq!(*baseline, TextBaseline::Middle);
    assert_close(pos.x, bubble.x + bubble.width / 2.0, EPS, "label center x");
    assert_close(pos.y, bubble.y + bubble.height / 2.0, EPS, "label center y");
}

#[test]
fn last_price_tag_stays_visible_and_stable_on_narrow_axis_across_trimmed_prices() {
    // 矩阵轻量档的真实轴宽：46 px，仅比 4 字符标签的 45.76 多一点点；
    // 5~6 字符（"14.25" / "120.47"）在旧实现里会被整块跳过。
    let plot = Rect::new(20.0, 10.0, 400.0, 200.0);
    let axis = Rect::new(400.0, 10.0, 46.0, 200.0);
    let display = DisplayOptions::default();
    let theme = Theme::dark();
    assert!(display.trim_trailing_zeros);

    let cases = [
        // (scale, price, 显示文本, 预留文本字符数)
        (&linear_scale(10.0, 20.0), 14.25, "14.25", 5usize),
        (&linear_scale(10.0, 20.0), 14.2, "14.2", 5),
        (&linear_scale(10.0, 20.0), 14.26, "14.26", 5),
        (&linear_scale(100.0, 200.0), 120.47, "120.47", 6),
        (&linear_scale(100.0, 200.0), 120.4, "120.4", 6),
        (&linear_scale(100.0, 200.0), 120.0, "120", 6),
    ];
    let mut rects = Vec::new();
    let mut labels = Vec::new();
    for (scale, price, expected_label, reserve_chars) in cases {
        let (rect, label) = last_price_tag_geometry(plot, axis, price, scale, &display)
            .unwrap_or_else(|| panic!("tag geometry expected for {price}"));
        assert_eq!(label, expected_label);
        let expected_width =
            (reserve_chars as f64 * TOOLTIP_FONT_SIZE * CROSSHAIR_TEXT_WIDTH_FACTOR
                + 2.0 * AXIS_BUBBLE_PAD_X)
                .max(axis.width);
        assert!(
            expected_width > axis.width,
            "case {price} must exercise the left-overflow path"
        );
        assert_close(rect.width, expected_width, EPS, "reserved bubble width");
        assert_close(rect.right(), axis.right(), EPS, "right edge pinned to axis");
        assert_close(
            rect.left(),
            axis.right() - expected_width,
            EPS,
            "bubble extends into plot",
        );
        assert!(
            rect.left() >= plot.left(),
            "bubble stays inside plot for {price}"
        );
        assert_eq!(rect.height, AXIS_BUBBLE_HEIGHT);
        let y = price_to_y(scale, price, plot).clamp(axis.top() + 10.0, axis.bottom() - 10.0);
        assert_close(rect.y + 10.0, y, EPS, "bubble follows price y");
        rects.push(rect);
        labels.push(label);

        // 场景里的气泡 Quad 与标签 Text 和 helper 几何一致，层级在 Axis 之上、不裁剪。
        let mut builder = SceneBuilder::new();
        let count = build_last_price_line(&mut builder, plot, axis, price, scale, &theme, &display);
        assert_eq!(count, 3, "line + bubble + text for {price}");
        let scene = builder.finish();
        let quad = scene
            .prims
            .iter()
            .find_map(|sp| match (&sp.prim, sp.layer, sp.clip) {
                (
                    Prim::Quad {
                        rect,
                        color,
                        corner_radius,
                    },
                    Layer::Overlay,
                    None,
                ) => Some((*rect, *color, *corner_radius)),
                _ => None,
            })
            .unwrap_or_else(|| panic!("bubble quad missing for {price}"));
        assert_eq!(quad.0, rect);
        assert_eq!(quad.1, theme.series_palette[0]);
        assert_eq!(quad.2, AXIS_BUBBLE_CORNER_RADIUS);
        let text = scene
            .prims
            .iter()
            .find_map(|sp| match (&sp.prim, sp.layer, sp.clip) {
                (
                    Prim::Text {
                        text,
                        pos,
                        color,
                        align,
                        baseline,
                        size,
                    },
                    Layer::Overlay,
                    None,
                ) => Some((text.to_string(), *pos, *color, *align, *baseline, *size)),
                _ => None,
            })
            .unwrap_or_else(|| panic!("bubble text missing for {price}"));
        assert_eq!(text.0, expected_label);
        assert_eq!(text.2, theme.bg);
        assert_eq!(text.3, TextAlign::Center);
        assert_eq!(text.4, TextBaseline::Middle);
        assert_eq!(text.5, TOOLTIP_FONT_SIZE);
        assert_close(text.1.x, rect.x + rect.width / 2.0, EPS, "text center x");
        assert_close(text.1.y, rect.y + rect.height / 2.0, EPS, "text center y");
    }

    // 同一数值区间内，折叠尾零使显示文本 4↔5 字符变化时，气泡的水平几何（x / 宽度 /
    // 高度）不变（不闪、不抖），只有跟随价格的 y 不同；6 字符区间同理
    // （"120.4" ↔ "120.47" ↔ "120"）。气泡高度恒定 20。
    let band = |rect: Rect| (rect.x, rect.width, rect.height);
    assert_eq!(labels[0], "14.25");
    assert_eq!(labels[1], "14.2");
    assert_eq!(labels[5], "120");
    assert_eq!(band(rects[0]), band(rects[1]));
    assert_eq!(band(rects[0]), band(rects[2]));
    assert_eq!(band(rects[3]), band(rects[4]));
    assert_eq!(band(rects[3]), band(rects[5]));
    assert_ne!(rects[0].y, rects[1].y, "bubble still follows the price y");
    assert!(
        rects[3].width > rects[0].width,
        "more reserved digits give a wider bubble"
    );
}

#[test]
fn price_tick_text_overlaps_bubble_only_inside_bubble_band() {
    let bubble = Rect::new(392.8, 90.0, 53.2, AXIS_BUBBLE_HEIGHT); // top 90, bottom 110
    // 刻度文本半高 = 0.75 × 12 = 9：仅当 tick_y ∈ (81, 119) 时与气泡相交。
    for tick_y in [100.0, 90.0, 110.0, 81.5, 118.5] {
        assert!(
            price_tick_text_overlaps_bubble(tick_y, bubble),
            "tick {tick_y} should be suppressed"
        );
    }
    for tick_y in [80.0, 81.0, 119.0, 120.0, -5.0, 500.0] {
        assert!(
            !price_tick_text_overlaps_bubble(tick_y, bubble),
            "tick {tick_y} should stay visible"
        );
    }
    assert!(!price_tick_text_overlaps_bubble(f64::NAN, bubble));
    assert!(!price_tick_text_overlaps_bubble(
        100.0,
        Rect::new(0.0, 0.0, 0.0, 0.0)
    ));
}

#[test]
fn compact_price_axis_style_shrinks_metrics_and_fits_six_char_last_price_label() {
    let standard = PriceAxisStyle::standard();
    assert_eq!(standard.label_font_size, AXIS_LABEL_FONT_SIZE);
    assert_eq!(standard.label_inset, PRICE_AXIS_LABEL_INSET);
    assert_eq!(standard.bubble_font_size, TOOLTIP_FONT_SIZE);
    assert_eq!(standard.bubble_pad_x, AXIS_BUBBLE_PAD_X);
    assert_eq!(standard.bubble_height, AXIS_BUBBLE_HEIGHT);

    let compact = PriceAxisStyle::compact();
    assert_eq!(compact.label_font_size, 11.0);
    assert_eq!(compact.label_inset, 6.0);
    assert_eq!(compact.bubble_font_size, 11.0);
    assert_eq!(compact.bubble_pad_x, 4.0);
    assert_eq!(compact.bubble_height, 18.0);
    assert_eq!(COMPACT_PRICE_AXIS_WIDTH, 56.0);

    let layout = ChartLayout {
        y_axis_width: COMPACT_PRICE_AXIS_WIDTH,
        ..ChartLayout::single_main()
    };
    let solved = solve_layout(&layout, AVAILABLE);
    let plot = solved.panes[0].plot;
    let axis = solved.panes[0].price_axis;
    assert_eq!(axis.width, 56.0);
    let scale = linear_scale(100.0, 200.0);
    let display = DisplayOptions::default();

    // 默认显示 150（折叠尾零），预留文本 150.00（6 字符）。
    // 紧凑样式：needed = 6 * 11 * 0.62 + 2 * 4 = 48.92 <= 56，气泡严格占满 56px 轴；
    // 标准样式在同一 56px 轴上 needed = 6 * 12 * 0.62 + 2 * 8 = 60.64，会向左伸入 plot。
    let (bubble, label) =
        last_price_tag_geometry_with_style(plot, axis, 150.0, &scale, &display, &compact)
            .expect("compact bubble geometry");
    assert_eq!(label, "150");
    assert_eq!(bubble.width, 56.0);
    assert_eq!(bubble.height, 18.0);
    assert_close(
        bubble.right(),
        axis.right(),
        EPS,
        "compact bubble right edge",
    );
    assert_close(
        bubble.x,
        axis.x,
        EPS,
        "compact bubble fills the compact axis",
    );

    let (standard_bubble, standard_label) =
        last_price_tag_geometry(plot, axis, 150.0, &scale, &display).expect("standard geometry");
    assert_eq!(standard_label, "150");
    assert_close(standard_bubble.width, 60.64, 1e-6, "standard needed width");
    assert_eq!(standard_bubble.height, AXIS_BUBBLE_HEIGHT);
    assert!(
        standard_bubble.x < bubble.x,
        "standard bubble extends further left when axis is only 56px"
    );
    assert_close(
        standard_bubble.right(),
        axis.right(),
        EPS,
        "standard right edge",
    );
}

#[test]
fn styled_last_price_line_uses_compact_bubble_and_font_while_default_stays_standard() {
    let layout = ChartLayout {
        y_axis_width: COMPACT_PRICE_AXIS_WIDTH,
        ..ChartLayout::single_main()
    };
    let solved = solve_layout(&layout, AVAILABLE);
    let plot = solved.panes[0].plot;
    let axis = solved.panes[0].price_axis;
    let scale = linear_scale(100.0, 200.0);
    let theme = Theme::dark();
    let display = DisplayOptions::default();

    let mut compact_builder = SceneBuilder::new();
    let count = build_last_price_line_with_style(
        &mut compact_builder,
        plot,
        axis,
        150.0,
        &scale,
        &theme,
        &display,
        &PriceAxisStyle::compact(),
    );
    assert_eq!(count, 3);
    let compact_scene = compact_builder.finish();
    let compact_quad = compact_scene
        .prims
        .iter()
        .find_map(|sp| match &sp.prim {
            Prim::Quad { rect, .. } => Some(*rect),
            _ => None,
        })
        .expect("compact bubble quad");
    assert_eq!(compact_quad.width, 56.0);
    assert_eq!(compact_quad.height, 18.0);
    let compact_text = compact_scene
        .prims
        .iter()
        .find_map(|sp| match &sp.prim {
            Prim::Text {
                size, pos, text, ..
            } => Some((*size, *pos, text.clone())),
            _ => None,
        })
        .expect("compact bubble text");
    assert_eq!(compact_text.0, 11.0);
    assert_eq!(compact_text.2.as_str(), "150");
    assert_close(
        compact_text.1.x,
        compact_quad.x + compact_quad.width / 2.0,
        EPS,
        "compact text centered",
    );

    // 旧签名继续使用标准样式：12px 文本、20px 高、60.64px 宽（在 56px 轴上左伸）。
    let mut standard_builder = SceneBuilder::new();
    let count = build_last_price_line(
        &mut standard_builder,
        plot,
        axis,
        150.0,
        &scale,
        &theme,
        &display,
    );
    assert_eq!(count, 3);
    let standard_scene = standard_builder.finish();
    let standard_quad = standard_scene
        .prims
        .iter()
        .find_map(|sp| match &sp.prim {
            Prim::Quad { rect, .. } => Some(*rect),
            _ => None,
        })
        .expect("standard bubble quad");
    assert_close(standard_quad.width, 60.64, 1e-6, "standard width");
    assert_eq!(standard_quad.height, AXIS_BUBBLE_HEIGHT);
    let standard_size = standard_scene
        .prims
        .iter()
        .find_map(|sp| match &sp.prim {
            Prim::Text { size, .. } => Some(*size),
            _ => None,
        })
        .expect("standard bubble text");
    assert_eq!(standard_size, TOOLTIP_FONT_SIZE);
}

#[test]
fn styled_price_axis_ticks_use_compact_font_and_inset() {
    let layout = ChartLayout {
        y_axis_width: COMPACT_PRICE_AXIS_WIDTH,
        ..ChartLayout::single_main()
    };
    let solved = solve_layout(&layout, AVAILABLE);
    let axis = solved.panes[0].price_axis;
    let pane_axes = solve_y_axes(&layout, &solved);
    let ticks = vec![vec![vec![price_tick(100.0, "150.00")]]];
    let time_ticks = sample_time_ticks();
    let theme = Theme::dark();

    let label_geometry = |style: &PriceAxisStyle, legacy: bool| -> (f64, f64, TextAlign) {
        let mut builder = SceneBuilder::new();
        if legacy {
            let _ = klinegp_core::scene::pane::build_pane_axes_with_y_axis_ticks(
                &mut builder,
                &solved,
                &pane_axes,
                &ticks,
                &time_ticks,
                &theme,
            );
        } else {
            let _ = build_pane_axes_with_y_axis_ticks_with_style(
                &mut builder,
                &solved,
                &pane_axes,
                &ticks,
                &time_ticks,
                &theme,
                style,
            );
        }
        let scene = builder.finish();
        scene
            .prims
            .iter()
            .find_map(|sp| match &sp.prim {
                Prim::Text {
                    text,
                    size,
                    pos,
                    align,
                    ..
                } if text.as_str() == "150.00" => Some((*size, pos.x, *align)),
                _ => None,
            })
            .expect("150.00 axis tick label")
    };

    let (size, x, align) = label_geometry(&PriceAxisStyle::compact(), false);
    assert_eq!(size, 11.0);
    assert_close(x, axis.x + 6.0, EPS, "compact tick x");
    assert_eq!(align, TextAlign::Left);

    let (legacy_size, legacy_x, legacy_align) = label_geometry(&PriceAxisStyle::standard(), true);
    assert_eq!(legacy_size, AXIS_LABEL_FONT_SIZE);
    assert_close(
        legacy_x,
        axis.x + PRICE_AXIS_LABEL_INSET,
        EPS,
        "legacy tick x",
    );
    assert_eq!(legacy_align, TextAlign::Left);
}

#[test]
fn styled_crosshair_price_bubble_uses_compact_style_and_survives_56px_axis() {
    let layout = ChartLayout {
        y_axis_width: COMPACT_PRICE_AXIS_WIDTH,
        ..ChartLayout::single_main()
    };
    let solved = solve_layout(&layout, AVAILABLE);
    let scale = linear_scale(95.0, 210.0);
    let options = DisplayOptions {
        price_precision: Some(2),
        trim_trailing_zeros: false,
        ..DisplayOptions::default()
    };
    let s = series();
    let vp = viewport();
    let theme = Theme::dark();
    let state = Some(CrosshairState {
        index: 100,
        y: 300.0,
    });
    let tooltip = TooltipFormatter::default();

    let mut standard_builder = SceneBuilder::new();
    let standard_count = build_pane_crosshair_with_options_and_tooltip_formatter_and_style(
        &mut standard_builder,
        &s,
        &vp,
        &solved,
        std::slice::from_ref(&scale),
        &theme,
        state,
        &options,
        &ChartTimeZone::fixed(options.timezone),
        &tooltip,
        &PriceAxisStyle::standard(),
    );
    let standard_scene = standard_builder.finish();

    let mut compact_builder = SceneBuilder::new();
    let compact_count = build_pane_crosshair_with_options_and_tooltip_formatter_and_style(
        &mut compact_builder,
        &s,
        &vp,
        &solved,
        std::slice::from_ref(&scale),
        &theme,
        state,
        &options,
        &ChartTimeZone::fixed(options.timezone),
        &tooltip,
        &PriceAxisStyle::compact(),
    );
    let compact_scene = compact_builder.finish();

    // 6 字符标签（例如 "158.66"）在标准样式需要 60.64px > 56px，会被跳过；
    // 紧凑样式需要 48.92px <= 56px，因此比标准样式多出 Quad + Text 两个图元，
    // 且十字光标层内比标准多一个 11px 文本（价格气泡）。
    assert_eq!(
        compact_count,
        standard_count + 2,
        "compact style should draw the price bubble on the 56px axis"
    );
    let compact_crosshair_texts = compact_scene
        .prims
        .iter()
        .filter(|sp| sp.layer == Layer::Crosshair && matches!(sp.prim, Prim::Text { .. }))
        .count();
    let standard_crosshair_texts = standard_scene
        .prims
        .iter()
        .filter(|sp| sp.layer == Layer::Crosshair && matches!(sp.prim, Prim::Text { .. }))
        .count();
    assert_eq!(compact_crosshair_texts, standard_crosshair_texts + 1);

    let axis = solved.panes[0].price_axis;
    let bubble = compact_scene
        .prims
        .iter()
        .find_map(|sp| match &sp.prim {
            Prim::Quad { rect, .. }
                if sp.layer == Layer::Crosshair
                    && (rect.x - axis.x).abs() < EPS
                    && (rect.width - 56.0).abs() < EPS =>
            {
                Some(*rect)
            }
            _ => None,
        })
        .expect("compact crosshair price bubble quad");
    assert_eq!(bubble.height, 18.0);
    let bubble_text = compact_scene
        .prims
        .iter()
        .find_map(|sp| match &sp.prim {
            Prim::Text {
                size,
                pos,
                text,
                align,
                ..
            } if sp.layer == Layer::Crosshair
                && *size == 11.0
                && *align == TextAlign::Center
                && (pos.x - (axis.x + axis.width / 2.0)).abs() < EPS =>
            {
                Some(text.clone())
            }
            _ => None,
        })
        .expect("compact crosshair price bubble text");
    assert_eq!(bubble_text.chars().count(), 6);
}

#[test]
fn price_tick_overlap_uses_compact_label_font_height() {
    let bubble = Rect::new(352.8, 90.0, 56.0, 18.0); // top 90, bottom 108
    // 刻度中心位于气泡上沿上方 8.5px：12px 字号半高 9 → 相交；11px 字号半高 8.25 → 不相交。
    let tick_y = bubble.top() - 8.5;
    assert!(price_tick_text_overlaps_bubble_with_font_size(
        tick_y, bubble, 12.0
    ));
    assert!(!price_tick_text_overlaps_bubble_with_font_size(
        tick_y, bubble, 11.0
    ));
    assert!(price_tick_text_overlaps_bubble(tick_y, bubble));
    // 气泡内部刻度仍会被紧凑字号剔除。
    assert!(price_tick_text_overlaps_bubble_with_font_size(
        100.0, bubble, 11.0
    ));
}
