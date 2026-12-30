//! P4 多 pane 布局验收测试（计划 §2.1–§2.2、§8）。

use klinegp_core::geometry::{Point, Rect};
use klinegp_core::indicator::IndicatorId;
use klinegp_core::layout::{
    ChartLayout, DEFAULT_PANE_GAP, DEFAULT_PRICE_AXIS_WIDTH, DEFAULT_TIME_AXIS_HEIGHT,
    DIVIDER_HIT_TOLERANCE, DividerMachine, MIN_PANE_HEIGHT, MainChartLayout, Pane, PaneId,
    PaneKind, PaneLayout, SolvedLayout, YAxis, YAxisId, YAxisSide, divider_at, normalize_ratios,
    pane_heights, resize_divider, solve_layout,
};
use klinegp_core::scale::PriceScaleMode;

const AVAILABLE: Rect = Rect::new(0.0, 0.0, 1000.0, 600.0);

fn assert_close(actual: f64, expected: f64, tolerance: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{what}: actual {actual} != expected {expected} (tol {tolerance})"
    );
}

fn right_linear() -> YAxis {
    YAxis {
        reverse: false,
        range: klinegp_core::AxisRange::Auto,
        id: YAxisId::PRIMARY,
        side: YAxisSide::Right,
        inside: false,
        mode: PriceScaleMode::Linear,
    }
}

fn normalize_ratios_sum(ratios: &[f64]) -> f64 {
    ratios.iter().sum()
}

fn two_pane_layout(gap: f64) -> ChartLayout {
    ChartLayout {
        panes: vec![
            Pane {
                id: PaneId(0),
                kind: PaneKind::Main,
                height_ratio: 1.0,
                y_axes: vec![right_linear()],
                indicators: vec![],
            },
            Pane {
                id: PaneId(1),
                kind: PaneKind::Volume,
                height_ratio: 1.0,
                y_axes: vec![right_linear()],
                indicators: vec![IndicatorId(7)],
            },
        ],
        x_axis_height: DEFAULT_TIME_AXIS_HEIGHT,
        y_axis_width: DEFAULT_PRICE_AXIS_WIDTH,
        gap,
    }
}

#[test]
fn analysis_default_has_expected_configuration() {
    let layout = ChartLayout::analysis_default();
    assert_eq!(layout.panes.len(), 4);
    assert_eq!(layout.x_axis_height, DEFAULT_TIME_AXIS_HEIGHT);
    assert_eq!(layout.y_axis_width, DEFAULT_PRICE_AXIS_WIDTH);
    assert_eq!(layout.gap, DEFAULT_PANE_GAP);
    assert_eq!(layout.x_axis_height, 28.0);
    assert_eq!(layout.y_axis_width, 76.0);
    assert_eq!(layout.gap, 0.0);

    let expected_ratios = [0.52, 0.16, 0.16, 0.16];
    let expected_ids = [PaneId(0), PaneId(1), PaneId(2), PaneId(3)];
    for (i, pane) in layout.panes.iter().enumerate() {
        assert_eq!(pane.id, expected_ids[i]);
        assert_close(pane.height_ratio, expected_ratios[i], 1e-12, "height_ratio");
        assert_eq!(pane.y_axes, vec![right_linear()]);
    }
    assert_eq!(layout.panes[0].kind, PaneKind::Main);
    assert_eq!(layout.panes[1].kind, PaneKind::Volume);
    assert_eq!(layout.panes[2].kind, PaneKind::Indicator(IndicatorId(3)));
    assert_eq!(layout.panes[3].kind, PaneKind::Indicator(IndicatorId(4)));
    assert_eq!(
        layout.panes[0].indicators,
        vec![IndicatorId(0), IndicatorId(1)]
    );
    assert_eq!(layout.panes[1].indicators, vec![IndicatorId(2)]);
    assert_eq!(layout.panes[2].indicators, vec![IndicatorId(3)]);
    assert_eq!(layout.panes[3].indicators, vec![IndicatorId(4)]);
}

#[test]
fn analysis_default_solves_four_panes_with_expected_geometry() {
    let solved = ChartLayout::analysis_default().solve(AVAILABLE);
    assert_eq!(
        solved,
        solve_layout(&ChartLayout::analysis_default(), AVAILABLE)
    );
    assert_eq!(solved.available, AVAILABLE);
    assert_eq!(solved.panes.len(), 4);

    let pane_space = AVAILABLE.height - 28.0;
    let heights: Vec<f64> = solved.panes.iter().map(|p| p.outer.height).collect();
    let sum: f64 = heights.iter().sum();
    assert_close(sum, pane_space, 1e-6, "sum of pane heights");
    let expected_heights = [
        pane_space * 0.52,
        pane_space * 0.16,
        pane_space * 0.16,
        pane_space * 0.16,
    ];
    for i in 0..4 {
        assert_close(heights[i], expected_heights[i], 1e-9, "default height");
        assert!(heights[i] >= MIN_PANE_HEIGHT);
    }

    let mut y = 0.0;
    for (i, pane) in solved.panes.iter().enumerate() {
        assert_eq!(pane.pane_id, PaneId(i as u32));
        assert_eq!(pane.outer, Rect::new(0.0, y, 1000.0, heights[i]));
        assert_eq!(pane.plot, Rect::new(0.0, y, 924.0, heights[i]));
        assert_eq!(pane.price_axis, Rect::new(924.0, y, 76.0, heights[i]));
        assert_eq!(pane.left_axis, Rect::new(0.0, y, 0.0, heights[i]));
        assert_eq!(pane.plot.left(), 0.0);
        assert_eq!(pane.plot.right(), 924.0);
        assert_close(pane.plot.width, 924.0, 1e-12, "plot width");
        y += heights[i];
    }
    let last = &solved.panes[3];
    assert_close(last.outer.bottom(), pane_space, 1e-9, "last bottom");
    assert_eq!(solved.x_axis, Rect::new(0.0, pane_space, 924.0, 28.0));
    assert_close(
        solved.x_axis.top(),
        last.outer.bottom(),
        1e-12,
        "x axis top",
    );
    assert_eq!(solved.x_axis.bottom(), AVAILABLE.bottom());

    // 所有 pane 的 plot 左右边界一致（时间刻度共用同一 x 轴）。
    for pane in &solved.panes {
        assert_eq!(pane.plot.left(), solved.panes[0].plot.left());
        assert_eq!(pane.plot.right(), solved.panes[0].plot.right());
    }
}

#[test]
fn water_filling_pins_small_panes_to_minimum_height() {
    // 272px 空间：0.52 权重应分到 92px，三个 0.16 被钉到 60px。
    let heights = pane_heights(&[0.52, 0.16, 0.16, 0.16], 272.0);
    assert_eq!(heights.len(), 4);
    assert_close(heights[0], 92.0, 1e-9, "first pane");
    for h in &heights[1..] {
        assert_close(*h, MIN_PANE_HEIGHT, 1e-9, "pinned pane");
    }
    assert_close(heights.iter().sum::<f64>(), 272.0, 1e-9, "total");

    // 恰好等于 n * 60：全部钉到 60。
    let heights = pane_heights(&[0.52, 0.16, 0.16, 0.16], 240.0);
    for h in &heights {
        assert_close(*h, 60.0, 1e-9, "exact minimum");
    }
    assert_close(heights.iter().sum::<f64>(), 240.0, 1e-9, "total");

    // 稍多于 n * 60：剩余 1px 给未钉 pane。
    let heights = pane_heights(&[0.52, 0.16, 0.16, 0.16], 241.0);
    assert_close(heights[0], 61.0, 1e-9, "slack to first");
    assert_close(heights.iter().sum::<f64>(), 241.0, 1e-9, "total");

    // 单个 pane 占满全部空间。
    assert_eq!(pane_heights(&[1.0], 100.0), vec![100.0]);

    // [0.9, 0.1] 200px：第二个被钉到 60，第一个得到 140。
    let heights = pane_heights(&[0.9, 0.1], 200.0);
    assert_close(heights[0], 140.0, 1e-9, "large pane");
    assert_close(heights[1], 60.0, 1e-9, "pinned pane");

    // 多次迭代：第一个也要被钉住的情况。
    let heights = pane_heights(&[0.34, 0.33, 0.33], 180.0);
    for h in &heights {
        assert_close(*h, 60.0, 1e-9, "all pinned");
    }
    assert_close(heights.iter().sum::<f64>(), 180.0, 1e-9, "total");

    // 全 0 / 非法权重等权。
    let heights = pane_heights(&[0.0, 0.0, 0.0], 300.0);
    for h in &heights {
        assert_close(*h, 100.0, 1e-9, "equal split");
    }
}

#[test]
fn pane_heights_degrades_to_equal_split_when_space_below_minimum() {
    let heights = pane_heights(&[0.9, 0.1], 100.0);
    assert_close(heights[0], 50.0, 1e-9, "degraded first");
    assert_close(heights[1], 50.0, 1e-9, "degraded second");
    for h in &heights {
        assert!(*h < MIN_PANE_HEIGHT);
    }
    assert_close(heights.iter().sum::<f64>(), 100.0, 1e-9, "total");

    let heights = pane_heights(&[0.52, 0.16, 0.16, 0.16], 239.0);
    for h in &heights {
        assert_close(*h, 239.0 / 4.0, 1e-9, "degraded equal");
    }

    // 0 / 负数 / 非有限空间都只返回 0，不 panic。
    for bad in [0.0, -10.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let heights = pane_heights(&[1.0, 2.0], bad);
        assert_eq!(heights, vec![0.0, 0.0], "bad pane_space {bad}");
    }
    assert!(pane_heights(&[], 100.0).is_empty());
}

#[test]
fn normalize_ratios_handles_invalid_weights_and_zero_sums_to_one() {
    assert!(normalize_ratios(&[]).is_empty());
    assert_eq!(normalize_ratios(&[0.5, 0.5]), vec![0.5, 0.5]);
    let out = normalize_ratios(&[1.0, 3.0]);
    assert_close(out[0], 0.25, 1e-12, "ratio 0");
    assert_close(out[1], 0.75, 1e-12, "ratio 1");
    assert_eq!(normalize_ratios_sum(&out), 1.0);

    // 非有限/非正权重记为 0，但保留位置。
    let out = normalize_ratios(&[0.0, 2.0, f64::NAN, 4.0]);
    assert_close(out[0], 0.0, 1e-12, "zero weight");
    assert_close(out[1], 1.0 / 3.0, 1e-12, "positive weight");
    assert_close(out[2], 0.0, 1e-12, "nan weight");
    assert_close(out[3], 2.0 / 3.0, 1e-12, "large weight");
    assert_close(out.iter().sum::<f64>(), 1.0, 1e-12, "sum");

    // 全 0 / 负数 / 非有限 -> 等权。
    for bad in [
        vec![0.0, 0.0, 0.0],
        vec![-1.0, -2.0, 0.0],
        vec![f64::NAN, f64::INFINITY, f64::NEG_INFINITY],
    ] {
        let out = normalize_ratios(&bad);
        assert_eq!(out.len(), 3);
        for value in &out {
            assert_close(*value, 1.0 / 3.0, 1e-12, "equal weight");
        }
        assert_close(out.iter().sum::<f64>(), 1.0, 1e-12, "equal sum");
    }

    // 巨大有限值不溢出。
    let out = normalize_ratios(&[f64::MAX, f64::MAX]);
    assert_close(out[0], 0.5, 1e-12, "huge 0");
    assert_close(out[1], 0.5, 1e-12, "huge 1");
    assert_close(out.iter().sum::<f64>(), 1.0, 1e-12, "huge sum");

    // 任意混合输入：结果长度一致、有限、非负且总和为 1。
    for ratios in [
        vec![1.0, 1.0, 1.0],
        vec![0.1, 0.2, 0.3, 0.4],
        vec![5.0, 0.0, 5.0],
        vec![f64::MIN_POSITIVE, 1.0],
    ] {
        let out = normalize_ratios(&ratios);
        assert_eq!(out.len(), ratios.len());
        assert!(out.iter().all(|v| v.is_finite() && *v >= 0.0));
        assert_close(out.iter().sum::<f64>(), 1.0, 1e-12, "mixed sum");
    }
}

#[test]
fn solve_layout_respects_gap_and_both_axis_sides() {
    let layout = ChartLayout {
        panes: vec![
            Pane {
                id: PaneId(10),
                kind: PaneKind::Main,
                height_ratio: 1.0,
                y_axes: vec![
                    YAxis {
                        reverse: false,
                        range: klinegp_core::AxisRange::Auto,
                        id: YAxisId::PRIMARY,
                        side: YAxisSide::Left,
                        inside: false,
                        mode: PriceScaleMode::Log,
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
                id: PaneId(11),
                kind: PaneKind::Indicator(IndicatorId(2)),
                height_ratio: 1.0,
                y_axes: vec![],
                indicators: vec![IndicatorId(2)],
            },
        ],
        x_axis_height: 20.0,
        y_axis_width: 50.0,
        gap: 10.0,
    };
    let available = Rect::new(5.0, 7.0, 1000.0, 600.0);
    let solved = solve_layout(&layout, available);
    assert_eq!(solved.panes.len(), 2);
    // pane_space = 600 - 20 - 10 = 570 -> 285 each。
    assert_close(solved.panes[0].outer.height, 285.0, 1e-9, "pane 0 height");
    assert_close(solved.panes[1].outer.height, 285.0, 1e-9, "pane 1 height");
    assert_eq!(solved.panes[0].outer, Rect::new(5.0, 7.0, 1000.0, 285.0));
    assert_eq!(solved.panes[1].outer, Rect::new(5.0, 302.0, 1000.0, 285.0));
    // pane 0 左右双轴：left 50，right 50，plot 900 宽。
    assert_eq!(solved.panes[0].left_axis, Rect::new(5.0, 7.0, 50.0, 285.0));
    assert_eq!(solved.panes[0].plot, Rect::new(55.0, 7.0, 900.0, 285.0));
    assert_eq!(
        solved.panes[0].price_axis,
        Rect::new(955.0, 7.0, 50.0, 285.0)
    );
    // pane 1 无轴：plot 占满整宽，轴宽 0。
    assert_eq!(solved.panes[1].plot, Rect::new(5.0, 302.0, 1000.0, 285.0));
    assert_eq!(solved.panes[1].left_axis, Rect::new(5.0, 302.0, 0.0, 285.0));
    assert_eq!(
        solved.panes[1].price_axis,
        Rect::new(1005.0, 302.0, 0.0, 285.0)
    );
    assert_eq!(solved.panes[0].pane_id, PaneId(10));
    assert_eq!(solved.panes[1].pane_id, PaneId(11));
    // 时间轴在最底 pane 下方，使用最底 pane 的 plot 左右边界。
    assert_eq!(solved.x_axis, Rect::new(5.0, 587.0, 1000.0, 20.0));
    assert_close(solved.panes[1].outer.bottom(), 587.0, 1e-9, "last bottom");
    assert_eq!(solved.x_axis.bottom(), available.bottom());

    // gap 0 的相邻 pane：边界是各自 outer 的底/顶。
    let solved = solve_layout(&two_pane_layout(0.0), Rect::new(0.0, 0.0, 500.0, 228.0));
    assert_eq!(solved.panes[0].outer, Rect::new(0.0, 0.0, 500.0, 100.0));
    assert_eq!(solved.panes[1].outer, Rect::new(0.0, 100.0, 500.0, 100.0));
    assert_eq!(solved.x_axis, Rect::new(0.0, 200.0, 424.0, 28.0));

    // gap > 0 的相邻 pane：布局之间空出 gap。
    let solved = solve_layout(&two_pane_layout(10.0), Rect::new(0.0, 0.0, 500.0, 238.0));
    assert_eq!(solved.panes[0].outer, Rect::new(0.0, 0.0, 500.0, 100.0));
    assert_eq!(solved.panes[1].outer, Rect::new(0.0, 110.0, 500.0, 100.0));
    assert_eq!(solved.x_axis, Rect::new(0.0, 210.0, 424.0, 28.0));
}

#[test]
fn solve_layout_normalizes_invalid_spec_values_without_panicking() {
    let base = ChartLayout {
        panes: vec![Pane {
            id: PaneId(0),
            kind: PaneKind::Main,
            height_ratio: 1.0,
            y_axes: vec![right_linear()],
            indicators: vec![],
        }],
        x_axis_height: 28.0,
        y_axis_width: 76.0,
        gap: 0.0,
    };
    let solved_base = solve_layout(&base, AVAILABLE);
    let expected = solved_base.panes[0];
    for (x_axis_height, y_axis_width, gap) in [
        (f64::NAN, f64::NAN, f64::NAN),
        (f64::INFINITY, f64::INFINITY, f64::INFINITY),
        (-5.0, -5.0, -5.0),
        (f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY),
    ] {
        let layout = ChartLayout {
            x_axis_height,
            y_axis_width,
            gap,
            ..base.clone()
        };
        let solved = solve_layout(&layout, AVAILABLE);
        assert_eq!(solved.panes[0], expected, "layout {layout:?}");
        assert_eq!(solved.x_axis, solved_base.x_axis);
    }

    // x_axis_height 最多占满 available.height，余量不足时 pane_space 为 0。
    let tiny_height = Rect::new(0.0, 0.0, 500.0, 100.0);
    let layout = ChartLayout {
        x_axis_height: 500.0,
        ..base.clone()
    };
    let solved = solve_layout(&layout, tiny_height);
    assert_eq!(solved.panes.len(), 1);
    assert_eq!(solved.panes[0].outer.height, 0.0);
    assert_eq!(solved.panes[0].plot.height, 0.0);
    assert_eq!(solved.x_axis.height, 100.0);
    assert!(solved.panes[0].outer.height >= 0.0);

    // gap 很大：pane 高度为 0，时间轴高度被夹到 0，不产生负尺寸。
    let layout = ChartLayout {
        gap: 10_000.0,
        panes: vec![
            base.panes[0].clone(),
            Pane {
                id: PaneId(1),
                kind: PaneKind::Volume,
                height_ratio: 1.0,
                y_axes: vec![],
                indicators: vec![],
            },
        ],
        ..base.clone()
    };
    let solved = solve_layout(&layout, AVAILABLE);
    for pane in &solved.panes {
        assert!(pane.outer.height >= 0.0 && pane.plot.height >= 0.0);
        assert!(pane.outer.width >= 0.0 && pane.plot.width >= 0.0);
    }
    assert!(solved.x_axis.height >= 0.0);
    assert!(solved.x_axis.width >= 0.0);
}

#[test]
fn solve_layout_invalid_available_or_empty_panes_returns_empty_result() {
    let layout = ChartLayout::single_main();
    let bad_rects = [
        Rect::new(0.0, 0.0, 0.0, 100.0),
        Rect::new(0.0, 0.0, 100.0, 0.0),
        Rect::new(0.0, 0.0, -10.0, 100.0),
        Rect::new(0.0, 0.0, 100.0, -10.0),
        Rect::new(f64::NAN, 0.0, 800.0, 600.0),
        Rect::new(0.0, 0.0, f64::NAN, 600.0),
        Rect::new(0.0, 0.0, 800.0, f64::INFINITY),
        Rect::new(0.0, 0.0, f64::INFINITY, 600.0),
        Rect::new(0.0, f64::NAN, 800.0, 600.0),
    ];
    for available in bad_rects {
        let solved = solve_layout(&layout, available);
        assert!(solved.panes.is_empty(), "available {available:?}");
        assert_eq!(solved.x_axis, Rect::new(0.0, 0.0, 0.0, 0.0));
        assert_eq!(solved.available.x.to_bits(), available.x.to_bits());
        assert_eq!(solved.available.y.to_bits(), available.y.to_bits());
        assert_eq!(solved.available.width.to_bits(), available.width.to_bits());
        assert_eq!(
            solved.available.height.to_bits(),
            available.height.to_bits()
        );
    }

    let empty = ChartLayout {
        panes: vec![],
        ..ChartLayout::single_main()
    };
    let solved = solve_layout(&empty, AVAILABLE);
    assert!(solved.panes.is_empty());
    assert_eq!(solved.x_axis, Rect::new(0.0, 0.0, 0.0, 0.0));
    assert_eq!(solved.available, AVAILABLE);
}

#[test]
fn single_main_matches_main_chart_layout_compatibility() {
    let layout = ChartLayout::single_main();
    assert_eq!(layout.panes.len(), 1);
    let pane = &layout.panes[0];
    assert_eq!(pane.id, PaneId(0));
    assert_eq!(pane.kind, PaneKind::Main);
    assert_eq!(pane.height_ratio, 1.0);
    assert_eq!(pane.y_axes, vec![right_linear()]);
    assert!(pane.indicators.is_empty());
    assert_eq!(layout.x_axis_height, 28.0);
    assert_eq!(layout.y_axis_width, 76.0);
    assert_eq!(layout.gap, 0.0);

    let available_rects = [
        Rect::new(0.0, 0.0, 800.0, 600.0),
        Rect::new(10.5, 20.25, 1000.0, 700.0),
        Rect::new(
            0.0,
            0.0,
            DEFAULT_PRICE_AXIS_WIDTH + 0.01,
            DEFAULT_TIME_AXIS_HEIGHT + 0.01,
        ),
        Rect::new(3.0, 4.0, 1400.7, 900.3),
    ];
    for available in available_rects {
        let solved = solve_layout(&layout, available);
        let legacy = MainChartLayout::from_available(available);
        assert_eq!(solved.available, legacy.outer, "available vs legacy outer");
        assert_eq!(solved.panes.len(), 1);
        let pane = &solved.panes[0];
        assert_eq!(pane.plot, legacy.plot, "plot");
        assert_eq!(pane.price_axis, legacy.price_axis, "price axis");
        assert_eq!(solved.x_axis, legacy.time_axis, "time axis");
        assert_eq!(pane.left_axis.width, 0.0);
        // PaneLayout::outer 不含时间轴：与 legacy.outer 的 chart 区（plot 高）一致。
        assert_eq!(
            pane.outer,
            Rect::new(
                available.x,
                available.y,
                available.width,
                legacy.plot.height
            ),
            "pane outer"
        );
        assert_eq!(pane.outer.width, legacy.outer.width);
        assert_eq!(pane.outer.bottom(), legacy.time_axis.top());
        assert_eq!(pane.price_axis.top(), pane.outer.top());
        assert_eq!(pane.price_axis.height, pane.outer.height);
        assert_eq!(pane.plot.bottom(), pane.outer.bottom());
    }
}

#[test]
fn divider_at_matches_boundary_tolerance_and_horizontal_extent() {
    let solved = solve_layout(&two_pane_layout(10.0), Rect::new(0.0, 0.0, 500.0, 238.0));
    // pane 0 outer [0,100]，pane 1 outer [110,210]，分界线 y = 105。
    assert_eq!(divider_at(&solved, Point { x: 200.0, y: 105.0 }), Some(0));
    assert_eq!(
        divider_at(
            &solved,
            Point {
                x: 200.0,
                y: 105.0 - DIVIDER_HIT_TOLERANCE
            }
        ),
        Some(0)
    );
    assert_eq!(
        divider_at(
            &solved,
            Point {
                x: 200.0,
                y: 105.0 + DIVIDER_HIT_TOLERANCE
            }
        ),
        Some(0)
    );
    assert_eq!(
        divider_at(
            &solved,
            Point {
                x: 200.0,
                y: 105.0 - DIVIDER_HIT_TOLERANCE - 0.01
            }
        ),
        None
    );
    assert_eq!(
        divider_at(
            &solved,
            Point {
                x: 200.0,
                y: 105.0 + DIVIDER_HIT_TOLERANCE + 0.01
            }
        ),
        None
    );
    // x 必须在 available 的左右边界内（含边界）；价格轴区域也算命中。
    for x in [0.0, 1.0, 424.0, 499.0, 500.0] {
        assert_eq!(divider_at(&solved, Point { x, y: 105.0 }), Some(0), "x={x}");
    }
    for x in [-0.01, 500.01, f64::NAN, f64::INFINITY] {
        assert_eq!(divider_at(&solved, Point { x, y: 105.0 }), None, "x={x}");
    }
    assert_eq!(
        divider_at(
            &solved,
            Point {
                x: 100.0,
                y: f64::NAN
            }
        ),
        None
    );
    assert_eq!(
        divider_at(
            &solved,
            Point {
                x: 100.0,
                y: f64::INFINITY
            }
        ),
        None
    );

    // 没有相邻 pane / 无 pane -> None。
    let single = solve_layout(&ChartLayout::single_main(), AVAILABLE);
    assert_eq!(divider_at(&single, Point { x: 100.0, y: 10.0 }), None);
    let empty = SolvedLayout {
        panes: vec![],
        x_axis: Rect::new(0.0, 0.0, 0.0, 0.0),
        available: Rect::new(0.0, 0.0, 500.0, 600.0),
    };
    assert_eq!(divider_at(&empty, Point { x: 100.0, y: 10.0 }), None);

    // 多命中（三个 pane 紧邻且分界相距 <= 容差）取最靠上的索引。
    let a = PaneLayout {
        pane_id: PaneId(0),
        outer: Rect::new(0.0, 0.0, 500.0, 50.0),
        plot: Rect::new(0.0, 0.0, 424.0, 50.0),
        price_axis: Rect::new(424.0, 0.0, 76.0, 50.0),
        left_axis: Rect::new(0.0, 0.0, 0.0, 50.0),
    };
    let b = PaneLayout {
        pane_id: PaneId(1),
        outer: Rect::new(0.0, 50.0, 500.0, 4.0),
        plot: Rect::new(0.0, 50.0, 424.0, 4.0),
        price_axis: Rect::new(424.0, 50.0, 76.0, 4.0),
        left_axis: Rect::new(0.0, 50.0, 0.0, 4.0),
    };
    let c = PaneLayout {
        pane_id: PaneId(2),
        outer: Rect::new(0.0, 54.0, 500.0, 50.0),
        plot: Rect::new(0.0, 54.0, 424.0, 50.0),
        price_axis: Rect::new(424.0, 54.0, 76.0, 50.0),
        left_axis: Rect::new(0.0, 54.0, 0.0, 50.0),
    };
    let tight = SolvedLayout {
        panes: vec![a, b, c],
        x_axis: Rect::new(0.0, 104.0, 424.0, 28.0),
        available: Rect::new(0.0, 0.0, 500.0, 132.0),
    };
    // 分界线 0 在 50，分界线 1 在 54；y=52 同时命中两个 -> 取索引 0。
    assert_eq!(divider_at(&tight, Point { x: 100.0, y: 52.0 }), Some(0));
    assert_eq!(divider_at(&tight, Point { x: 100.0, y: 57.0 }), Some(1));
}

#[test]
fn resize_divider_clamps_to_minimum_and_sums_to_one() {
    let ratios = [0.52, 0.16, 0.16, 0.16];
    let pane_space = 572.0;
    let baseline = pane_heights(&ratios, pane_space);
    assert_close(baseline[0], 297.44, 1e-9, "baseline 0");

    // dy = 0 -> 无变化。
    assert_eq!(resize_divider(&ratios, 0, 0.0, pane_space), None);

    // 大幅下拖：pane 1 被固定在 60，pane 0 得到 remainder。
    let next = resize_divider(&ratios, 0, 1000.0, pane_space).expect("drag must change");
    assert_eq!(next.len(), 4);
    assert_close(next.iter().sum::<f64>(), 1.0, 1e-12, "sum after drag");
    let heights = pane_heights(&next, pane_space);
    let expected = [328.96, 60.0, 91.52, 91.52];
    for i in 0..4 {
        assert_close(heights[i], expected[i], 1e-9, "dragged heights");
        assert!(heights[i] >= MIN_PANE_HEIGHT - 1e-9);
    }
    assert_close(heights.iter().sum::<f64>(), pane_space, 1e-9, "total");

    // 已到边界：再次拖动无变化。
    assert_eq!(resize_divider(&next, 0, 100.0, pane_space), None);

    // 大幅上拖：pane 0 固定在 60。
    let next = resize_divider(&ratios, 0, -1000.0, pane_space).expect("drag up must change");
    let heights = pane_heights(&next, pane_space);
    assert_close(heights[0], 60.0, 1e-9, "clamped upper pane");
    assert_close(heights[1], 328.96, 1e-9, "lower pane gets remainder");
    assert_close(heights[2], 91.52, 1e-9, "other panes unchanged");
    assert_close(heights[3], 91.52, 1e-9, "other panes unchanged");
    assert_close(next.iter().sum::<f64>(), 1.0, 1e-12, "sum");

    // 中间分隔条（pane 1 / pane 2）：pair 共 183.04，拖到底后 pane 2 = 60。
    let next = resize_divider(&ratios, 1, 1000.0, pane_space).expect("middle divider");
    let heights = pane_heights(&next, pane_space);
    assert_close(heights[0], 297.44, 1e-9, "untouched pane 0");
    assert_close(heights[1], 123.04, 1e-9, "dragged upper");
    assert_close(heights[2], 60.0, 1e-9, "pinned lower");
    assert_close(heights[3], 91.52, 1e-9, "untouched pane 3");
    assert_close(next.iter().sum::<f64>(), 1.0, 1e-12, "sum");

    // 所有 divider 与不同方向的拖动：结果总和 1 且每 pane >= 60（空间允许时）。
    for divider in 0..3 {
        for dy in [-1000.0, -50.0, -1.0, 1.0, 50.0, 1000.0] {
            let next = resize_divider(&ratios, divider, dy, pane_space)
                .unwrap_or_else(|| panic!("divider {divider} dy {dy} should change"));
            assert_close(next.iter().sum::<f64>(), 1.0, 1e-12, "sum");
            let heights = pane_heights(&next, pane_space);
            assert_close(heights.iter().sum::<f64>(), pane_space, 1e-9, "total");
            for height in heights {
                assert!(height >= MIN_PANE_HEIGHT - 1e-9, "height {height}");
            }
        }
    }

    // 非法索引 / 非有限输入 / 无空间 -> None。
    assert_eq!(resize_divider(&ratios, 3, 10.0, pane_space), None);
    assert_eq!(resize_divider(&ratios, 4, 10.0, pane_space), None);
    assert_eq!(resize_divider(&ratios, 0, f64::NAN, pane_space), None);
    assert_eq!(resize_divider(&ratios, 0, f64::INFINITY, pane_space), None);
    assert_eq!(resize_divider(&ratios, 0, 10.0, 0.0), None);
    assert_eq!(resize_divider(&ratios, 0, 10.0, f64::NAN), None);
    assert_eq!(resize_divider(&ratios, 0, 10.0, -1.0), None);
    assert_eq!(resize_divider(&[1.0], 0, 10.0, 100.0), None);
    assert_eq!(resize_divider(&[], 0, 10.0, 100.0), None);
    // pair 总高 < 2 * min：等分 pair，与原高度相同 -> 无变化。
    assert_eq!(resize_divider(&[0.5, 0.5], 0, 10.0, 100.0), None);
    // 空间不足时的比例也不 panic。
    let _ = resize_divider(&[0.9, 0.1], 0, 10.0, 20.0);
}

#[test]
fn divider_machine_uses_begin_snapshot_and_start_relative_delta() {
    let solved = solve_layout(&ChartLayout::analysis_default(), AVAILABLE);
    let baseline: Vec<f64> = solved.panes.iter().map(|p| p.outer.height).collect();
    let pane_space = baseline.iter().sum::<f64>();
    let mut machine = DividerMachine::new();
    assert!(!machine.is_dragging());
    assert_eq!(machine.divider(), None);
    assert_eq!(machine.update(10.0), None);
    assert!(!machine.end());
    assert!(!machine.cancel());

    // begin 以分隔线附近的 y 开始；记录当前像素高度快照。
    assert!(machine.begin(0, 290.0, &solved));
    assert!(machine.is_dragging());
    assert_eq!(machine.divider(), Some(0));
    assert_eq!(machine.update(290.0), None, "dy = 0 -> no change");

    // 第一次 update：dy = 10。
    let first = machine.update(300.0).expect("dy 10 must change");
    assert_close(first.iter().sum::<f64>(), 1.0, 1e-12, "first sum");
    let h1 = pane_heights(&first, pane_space);
    assert_close(h1[0], baseline[0] + 10.0, 1e-9, "pane 0 + 10");
    assert_close(h1[1], baseline[1] - 10.0, 1e-9, "pane 1 - 10");
    assert_close(h1[2], baseline[2], 1e-9, "pane 2 untouched");
    assert_close(h1[3], baseline[3], 1e-9, "pane 3 untouched");

    // 第二次 update：仍由 begin 快照 + (y - start_y) 计算，不逐帧累加。
    let second = machine.update(310.0).expect("dy 20 must change");
    let h2 = pane_heights(&second, pane_space);
    assert_close(h2[0], baseline[0] + 20.0, 1e-9, "pane 0 + 20 from start");
    assert_close(h2[1], baseline[1] - 20.0, 1e-9, "pane 1 - 20 from start");
    assert_close(h2[2], baseline[2], 1e-9, "pane 2 untouched");
    assert_close(second.iter().sum::<f64>(), 1.0, 1e-12, "second sum");

    // 相同 y 再次 update -> 无变化。
    assert_eq!(machine.update(310.0), None);
    // 非有限 y -> None，仍在拖动。
    assert_eq!(machine.update(f64::NAN), None);
    assert_eq!(machine.update(f64::INFINITY), None);
    assert!(machine.is_dragging());

    // 拖到下限：pane 1 固定到 60，再继续拖 -> None（不再变化）。
    let clamped = machine.update(10_000.0).expect("clamp should change");
    let hc = pane_heights(&clamped, pane_space);
    assert_close(hc[1], 60.0, 1e-9, "pane 1 min");
    assert_close(
        hc[0],
        baseline[0] + baseline[1] - 60.0,
        1e-9,
        "pane 0 gets rest",
    );
    assert_close(clamped.iter().sum::<f64>(), 1.0, 1e-12, "clamped sum");
    assert_eq!(machine.update(20_000.0), None);

    // 回拖：从边界返回起点方向也允许。
    let back = machine.update(295.0).expect("dragging back must change");
    let hb = pane_heights(&back, pane_space);
    assert_close(hb[0], baseline[0] + 5.0, 1e-9, "pane 0 back to start + 5");

    assert!(machine.end());
    assert!(!machine.is_dragging());
    assert_eq!(machine.divider(), None);
    assert_eq!(machine.update(300.0), None);
    assert!(!machine.end());

    // cancel 清除拖动状态且在拖动外返回 false。
    assert!(machine.begin(1, 380.0, &solved));
    assert!(machine.update(390.0).is_some());
    assert!(machine.cancel());
    assert!(!machine.is_dragging());
    assert_eq!(machine.divider(), None);
    assert_eq!(machine.update(390.0), None);
    assert!(!machine.cancel());

    // 拖动中再次 begin 被拒绝且不破坏当前拖动。
    assert!(machine.begin(2, 450.0, &solved));
    assert!(!machine.begin(0, 100.0, &solved));
    assert_eq!(machine.divider(), Some(2));
    assert!(machine.end());
}

#[test]
fn divider_machine_begin_rejects_invalid_inputs() {
    let solved = solve_layout(&ChartLayout::analysis_default(), AVAILABLE);
    let mut machine = DividerMachine::new();
    assert!(!machine.begin(0, 100.0, &solved_without_second_pane()));
    assert!(!machine.begin(3, 100.0, &solved));
    assert!(!machine.begin(4, 100.0, &solved));
    assert!(!machine.begin(0, f64::NAN, &solved));
    assert!(!machine.begin(0, f64::INFINITY, &solved));
    assert!(!machine.is_dragging());
    assert_eq!(machine.divider(), None);

    // 高度为 0（无有效空间）的 solved 不可开始拖动。
    let zero = solve_layout(
        &ChartLayout::single_main(),
        Rect::new(0.0, 0.0, 500.0, 28.0),
    );
    assert_eq!(zero.panes[0].outer.height, 0.0);
    assert!(!machine.begin(0, 1.0, &zero));
    let zero_two = solve_layout(&two_pane_layout(0.0), Rect::new(0.0, 0.0, 500.0, 20.0));
    assert_eq!(zero_two.panes[0].outer.height, 0.0);
    assert!(!machine.begin(0, 1.0, &zero_two));

    // 无 pane 的 SolvedLayout 不可开始拖动。
    let empty = SolvedLayout {
        panes: vec![],
        x_axis: Rect::new(0.0, 0.0, 0.0, 0.0),
        available: AVAILABLE,
    };
    assert!(!machine.begin(0, 1.0, &empty));
    assert!(!machine.is_dragging());
}

fn solved_without_second_pane() -> SolvedLayout {
    solve_layout(&ChartLayout::single_main(), AVAILABLE)
}

#[test]
#[expect(clippy::type_complexity)]
fn public_layout_api_signatures_are_stable() {
    let _: fn(&ChartLayout, Rect) -> SolvedLayout = solve_layout;
    let _: fn(&[f64]) -> Vec<f64> = normalize_ratios;
    let _: fn(&[f64], f64) -> Vec<f64> = pane_heights;
    let _: fn(&SolvedLayout, Point) -> Option<usize> = divider_at;
    let _: fn(&[f64], usize, f64, f64) -> Option<Vec<f64>> = resize_divider;
    let _: fn() -> ChartLayout = ChartLayout::single_main;
    let _: fn() -> ChartLayout = ChartLayout::analysis_default;
    let _: fn() -> DividerMachine = DividerMachine::new;
    assert_eq!(MIN_PANE_HEIGHT, 60.0);
    assert_eq!(DEFAULT_PANE_GAP, 0.0);
    assert_eq!(DIVIDER_HIT_TOLERANCE, 4.0);
}
