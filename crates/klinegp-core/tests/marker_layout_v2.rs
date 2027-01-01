//! 多 pane 标记布局 v2：pane 归属、三形状几何、避让、统计守恒、详情卡与兼容入口。

use klinegp_core::{
    AxisScale, Bar, ChartMarker, Color, MARKER_DOT_DIAMETER, MARKER_FLAG_HEIGHT, MARKER_FLAG_PAD_X,
    MARKER_FLAG_RADIUS, MARKER_STACK_GAP, MarkerAnchor, MarkerCardKind, MarkerDetail, MarkerId,
    MarkerLayoutStats, MarkerShape, MarkerSide, MarkerStyle, OverlayColor, PaneAxisScales, PaneId,
    PaneLayout, Period, PriceScale, PriceScaleMode, Rect, Series, SolvedLayout, SymbolId, Viewport,
    YAxisId, layout_marker_bubbles, layout_marker_frame, layout_marker_frame_panes,
};

const BASE_TS: i64 = 1_704_067_200_000;
const STEP_MS: i64 = 60_000;
const EPS: f64 = 1e-9;

fn series() -> Series {
    let bars: Vec<Bar> = (0..10)
        .map(|index| Bar {
            ts: BASE_TS + index * STEP_MS,
            open: 100.0 + index as f64,
            high: 110.0 + index as f64,
            low: 90.0 + index as f64,
            close: 100.0 + index as f64,
            volume: 1000.0,
        })
        .collect();
    Series::from_closed(SymbolId("MARKER-LAYOUT-V2".to_owned()), Period::Min1, bars)
        .expect("valid test series")
}

fn viewport() -> Viewport {
    Viewport {
        right: 9.0,
        bar_width: 30.0,
        right_padding_ratio: 0.08,
    }
}

fn scale(min: f64, max: f64) -> PriceScale {
    PriceScale {
        mode: PriceScaleMode::Linear,
        min,
        max,
        top_pad_ratio: 0.0,
        bottom_pad_ratio: 0.0,
        reference_price: None,
        reverse: false,
    }
}

fn bar_time(index: usize) -> f64 {
    (BASE_TS + index as i64 * STEP_MS) as f64
}

fn pane(pane_id: u32, plot: Rect) -> PaneLayout {
    PaneLayout {
        pane_id: PaneId(pane_id),
        outer: plot,
        plot,
        price_axis: Rect::new(plot.right(), plot.top(), 80.0, plot.height),
        left_axis: Rect::new(plot.left(), plot.top(), 0.0, plot.height),
    }
}

fn solved_layout(panes: Vec<PaneLayout>) -> SolvedLayout {
    SolvedLayout {
        panes,
        x_axis: Rect::new(0.0, 1000.0, 400.0, 20.0),
        available: Rect::new(0.0, 0.0, 600.0, 1020.0),
    }
}

fn axis_scales(entries: &[(u32, Option<PriceScale>)]) -> Vec<PaneAxisScales> {
    entries
        .iter()
        .map(|(pane_id, scale)| PaneAxisScales {
            pane_id: PaneId(*pane_id),
            axes: scale
                .map(|scale| {
                    vec![AxisScale {
                        pane_id: PaneId(*pane_id),
                        axis_id: YAxisId::PRIMARY,
                        is_primary: true,
                        scale,
                        warning: None,
                    }]
                })
                .unwrap_or_default(),
        })
        .collect()
}

fn style(mut marker: ChartMarker, shape: MarkerShape, color: OverlayColor) -> ChartMarker {
    marker.style = MarkerStyle { color, shape };
    marker
}

fn bar_marker(id: u64, pane: u32, index: usize, side: MarkerSide, label: &str) -> ChartMarker {
    ChartMarker::new(
        MarkerId(id),
        MarkerAnchor::Bar {
            time_ms: bar_time(index),
            side,
        },
        label,
    )
    .expect("valid marker")
    .with_pane(PaneId(pane))
}

fn point_marker(
    id: u64,
    pane: u32,
    time_ms: f64,
    price: f64,
    side: MarkerSide,
    label: &str,
) -> ChartMarker {
    ChartMarker::new(
        MarkerId(id),
        MarkerAnchor::Point {
            time_ms,
            price,
            side,
        },
        label,
    )
    .expect("valid marker")
    .with_pane(PaneId(pane))
}

fn detail() -> MarkerDetail {
    MarkerDetail {
        title: Some("标题".to_owned()),
        summary: Some("摘要".to_owned()),
        lines: vec!["第一行".to_owned()],
    }
}

fn close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= EPS,
        "expected {expected}, got {actual}"
    );
}

fn assert_stats_invariants(stats: &MarkerLayoutStats) {
    assert_eq!(
        stats.total,
        stats.placed + stats.skipped,
        "total conservation"
    );
    assert_eq!(
        stats.skipped,
        stats.skipped_unknown_pane
            + stats.skipped_missing_bar
            + stats.skipped_non_finite_anchor
            + stats.skipped_outside_plot
            + stats.skipped_too_wide
            + stats.skipped_no_slot,
        "skip reason conservation"
    );
    assert_eq!(
        stats.placed,
        stats.bubbles + stats.dots + stats.flags,
        "shape conservation"
    );
}

fn single_plot() -> SolvedLayout {
    solved_layout(vec![pane(0, Rect::new(0.0, 0.0, 400.0, 300.0))])
}

fn single_scales() -> Vec<PaneAxisScales> {
    axis_scales(&[(0, Some(scale(0.0, 200.0)))])
}

#[test]
fn marker_layout_constants_match_design() {
    assert_eq!(MARKER_DOT_DIAMETER, 8.0);
    assert_eq!(MARKER_FLAG_HEIGHT, 18.0);
    assert_eq!(MARKER_FLAG_PAD_X, 6.0);
    assert_eq!(MARKER_FLAG_RADIUS, 2.0);
    assert_eq!(MARKER_STACK_GAP, 4.0);
}

#[test]
fn multi_pane_markers_use_their_pane_plot_and_primary_scale() {
    let plot0 = Rect::new(0.0, 0.0, 400.0, 300.0);
    let plot1 = Rect::new(0.0, 300.0, 400.0, 200.0);
    let solved = solved_layout(vec![pane(1, plot1), pane(0, plot0)]);
    let scales = axis_scales(&[(0, Some(scale(0.0, 200.0))), (1, Some(scale(0.0, 100.0)))]);
    let custom = Color {
        r: 0x11,
        g: 0x22,
        b: 0x33,
        a: 0x44,
    };
    let markers = vec![
        style(
            bar_marker(1, 0, 2, MarkerSide::Above, "A"),
            MarkerShape::Bubble,
            OverlayColor::Palette(2),
        ),
        style(
            point_marker(
                2,
                1,
                bar_time(1) + STEP_MS as f64 * 0.5,
                50.0,
                MarkerSide::Below,
                "B",
            ),
            MarkerShape::Flag,
            OverlayColor::Custom(custom),
        ),
        style(
            bar_marker(3, 0, 4, MarkerSide::Below, "C"),
            MarkerShape::Dot,
            OverlayColor::Palette(5),
        ),
    ];
    let frame = layout_marker_frame_panes(
        &series(),
        &viewport(),
        &solved,
        &scales,
        &markers,
        None,
        None,
    );
    assert_eq!(
        frame.bubbles.iter().map(|b| b.id).collect::<Vec<_>>(),
        vec![MarkerId(2), MarkerId(1), MarkerId(3)],
        "effective pane order first, then host order within each pane"
    );
    let by_id = |id: u64| {
        frame
            .bubbles
            .iter()
            .find(|bubble| bubble.id == MarkerId(id))
            .expect("marker present")
    };

    let pane0_bubble = by_id(1);
    assert_eq!(pane0_bubble.pane, PaneId(0));
    assert_eq!(pane0_bubble.shape, MarkerShape::Bubble);
    assert_eq!(pane0_bubble.color, OverlayColor::Palette(2));
    close(pane0_bubble.anchor.x, 190.0);
    close(pane0_bubble.anchor.y, 132.0);
    close(pane0_bubble.bubble_rect.y, 102.0);
    close(pane0_bubble.bubble_rect.height, 22.0);
    close(
        pane0_bubble.bubble_rect.x,
        pane0_bubble.anchor.x - pane0_bubble.bubble_rect.width / 2.0,
    );

    let pane1_flag = by_id(2);
    assert_eq!(pane1_flag.pane, PaneId(1));
    assert_eq!(pane1_flag.shape, MarkerShape::Flag);
    assert_eq!(pane1_flag.color, OverlayColor::Custom(custom));
    close(pane1_flag.anchor.x, 400.0 - (9.0 - 1.5) * 30.0);
    close(pane1_flag.anchor.y, 300.0 + (100.0 - 50.0) / 100.0 * 200.0);
    close(pane1_flag.bubble_rect.y, pane1_flag.anchor.y + 8.0);
    close(pane1_flag.bubble_rect.height, MARKER_FLAG_HEIGHT);
    assert!(pane1_flag.bubble_rect.top() >= plot1.top());
    assert!(pane1_flag.bubble_rect.bottom() <= plot1.bottom());

    let pane0_dot = by_id(3);
    assert_eq!(pane0_dot.pane, PaneId(0));
    assert_eq!(pane0_dot.shape, MarkerShape::Dot);
    assert_eq!(pane0_dot.color, OverlayColor::Palette(5));
    close(pane0_dot.anchor.x, 400.0 - (9.0 - 4.0) * 30.0);
    close(pane0_dot.anchor.y, 300.0 * (200.0 - 94.0) / 200.0);
    close(
        pane0_dot.bubble_rect.x,
        pane0_dot.anchor.x - MARKER_DOT_DIAMETER / 2.0,
    );
    close(
        pane0_dot.bubble_rect.y,
        pane0_dot.anchor.y - MARKER_DOT_DIAMETER / 2.0,
    );
    close(pane0_dot.bubble_rect.width, MARKER_DOT_DIAMETER);
    close(pane0_dot.bubble_rect.height, MARKER_DOT_DIAMETER);

    assert_eq!(frame.stats.total, 3);
    assert_eq!(frame.stats.placed, 3);
    assert_eq!(frame.stats.bubbles, 1);
    assert_eq!(frame.stats.dots, 1);
    assert_eq!(frame.stats.flags, 1);
    assert_eq!(frame.stats.skipped, 0);
    assert_eq!(frame.stats.max_stack_depth, 1);
    assert_stats_invariants(&frame.stats);
}

#[test]
fn unknown_pane_or_missing_primary_scale_skips_and_counts() {
    let plot0 = Rect::new(0.0, 0.0, 400.0, 300.0);
    let plot1 = Rect::new(0.0, 300.0, 400.0, 200.0);
    let solved = solved_layout(vec![pane(0, plot0), pane(1, plot1)]);
    // pane 1 is in the effective layout but has no primary axis scale.
    let scales = axis_scales(&[(0, Some(scale(0.0, 200.0))), (1, None)]);
    let markers = vec![
        bar_marker(1, 0, 2, MarkerSide::Above, "A"),
        bar_marker(2, 1, 2, MarkerSide::Above, "B"),
        bar_marker(3, 9, 2, MarkerSide::Above, "C"),
    ];
    let frame = layout_marker_frame_panes(
        &series(),
        &viewport(),
        &solved,
        &scales,
        &markers,
        None,
        None,
    );
    assert_eq!(frame.bubbles.len(), 1);
    assert_eq!(frame.bubbles[0].id, MarkerId(1));
    assert_eq!(frame.bubbles[0].pane, PaneId(0));
    assert_eq!(frame.stats.total, 3);
    assert_eq!(frame.stats.placed, 1);
    assert_eq!(frame.stats.skipped, 2);
    assert_eq!(frame.stats.skipped_unknown_pane, 2);
    assert_eq!(frame.stats.skipped_missing_bar, 0);
    assert_eq!(frame.stats.skipped_non_finite_anchor, 0);
    assert_eq!(frame.stats.skipped_outside_plot, 0);
    assert_eq!(frame.stats.skipped_too_wide, 0);
    assert_eq!(frame.stats.skipped_no_slot, 0);
    assert_stats_invariants(&frame.stats);
}

#[test]
fn dot_is_centered_at_anchor_without_label_or_stacking() {
    let markers = vec![
        style(
            bar_marker(1, 0, 2, MarkerSide::Above, "DOT"),
            MarkerShape::Dot,
            OverlayColor::Palette(1),
        ),
        style(
            bar_marker(2, 0, 2, MarkerSide::Above, "A"),
            MarkerShape::Bubble,
            OverlayColor::Palette(2),
        ),
        style(
            bar_marker(3, 0, 2, MarkerSide::Above, "DOT2"),
            MarkerShape::Dot,
            OverlayColor::Palette(3),
        ),
    ];
    let frame = layout_marker_frame_panes(
        &series(),
        &viewport(),
        &single_plot(),
        &single_scales(),
        &markers,
        None,
        None,
    );
    assert_eq!(
        frame.bubbles.iter().map(|b| b.id).collect::<Vec<_>>(),
        vec![MarkerId(1), MarkerId(2), MarkerId(3)]
    );
    let dot_a = &frame.bubbles[0];
    let bubble = &frame.bubbles[1];
    let dot_b = &frame.bubbles[2];
    for dot in [dot_a, dot_b] {
        assert_eq!(dot.shape, MarkerShape::Dot);
        close(dot.anchor.x, 190.0);
        close(dot.anchor.y, 132.0);
        close(dot.bubble_rect.x, 186.0);
        close(dot.bubble_rect.y, 128.0);
        close(dot.bubble_rect.width, 8.0);
        close(dot.bubble_rect.height, 8.0);
        assert_eq!(dot.leader_end, dot.anchor, "dot has no leader");
    }
    close(bubble.bubble_rect.y, 102.0);
    close(bubble.bubble_rect.height, 22.0);
    assert_eq!(frame.stats.total, 3);
    assert_eq!(frame.stats.placed, 3);
    assert_eq!(frame.stats.bubbles, 1);
    assert_eq!(frame.stats.dots, 2);
    assert_eq!(frame.stats.flags, 0);
    assert_eq!(frame.stats.max_stack_depth, 1);
    assert_stats_invariants(&frame.stats);
}

#[test]
fn flag_and_bubble_stack_per_pane_and_side_in_host_order() {
    let plot0 = Rect::new(0.0, 0.0, 400.0, 300.0);
    let plot1 = Rect::new(0.0, 300.0, 400.0, 200.0);
    let solved = solved_layout(vec![pane(0, plot0), pane(1, plot1)]);
    let scales = axis_scales(&[(0, Some(scale(0.0, 200.0))), (1, Some(scale(0.0, 200.0)))]);
    let markers = vec![
        style(
            bar_marker(1, 0, 2, MarkerSide::Above, "A"),
            MarkerShape::Bubble,
            OverlayColor::Palette(0),
        ),
        style(
            bar_marker(2, 0, 2, MarkerSide::Above, "A"),
            MarkerShape::Flag,
            OverlayColor::Palette(1),
        ),
        style(
            bar_marker(3, 1, 2, MarkerSide::Above, "A"),
            MarkerShape::Flag,
            OverlayColor::Palette(2),
        ),
        style(
            bar_marker(4, 0, 2, MarkerSide::Below, "A"),
            MarkerShape::Bubble,
            OverlayColor::Palette(3),
        ),
    ];
    let frame = layout_marker_frame_panes(
        &series(),
        &viewport(),
        &solved,
        &scales,
        &markers,
        None,
        None,
    );
    assert_eq!(
        frame.bubbles.iter().map(|b| b.id).collect::<Vec<_>>(),
        vec![MarkerId(1), MarkerId(2), MarkerId(4), MarkerId(3)]
    );
    let by_id = |id: u64| {
        frame
            .bubbles
            .iter()
            .find(|bubble| bubble.id == MarkerId(id))
            .expect("marker present")
    };
    let bubble = by_id(1);
    let flag = by_id(2);
    let pane1_flag = by_id(3);
    let below_bubble = by_id(4);

    close(bubble.bubble_rect.y, 102.0);
    close(bubble.bubble_rect.height, 22.0);
    // Flag base top is anchor.y - 8 - 18 = 106; it intersects the already placed Bubble
    // (102..124) and sits one own height + gap above the blocker's top:
    // 102 - (18 + 4) = 80 (Flag step 22px).
    close(
        flag.bubble_rect.y,
        bubble.bubble_rect.top() - (MARKER_FLAG_HEIGHT + MARKER_STACK_GAP),
    );
    close(flag.bubble_rect.height, 18.0);
    close(bubble.bubble_rect.width - flag.bubble_rect.width, 4.0);
    close(
        bubble.bubble_rect.top() - flag.bubble_rect.bottom(),
        MARKER_STACK_GAP,
    );
    // Same anchor on a different pane and on the opposite side are independent.
    close(pane1_flag.bubble_rect.y, 388.0 - 8.0 - MARKER_FLAG_HEIGHT);
    close(below_bubble.bubble_rect.y, 162.0 + 8.0);
    close(below_bubble.bubble_rect.height, 22.0);
    assert_eq!(frame.stats.total, 4);
    assert_eq!(frame.stats.placed, 4);
    assert_eq!(frame.stats.bubbles, 2);
    assert_eq!(frame.stats.flags, 2);
    assert_eq!(frame.stats.dots, 0);
    assert_eq!(frame.stats.max_stack_depth, 2);
    assert_stats_invariants(&frame.stats);

    // Host order decides who keeps the base position: flag first, bubble sits one own
    // height + gap above the flag's top: 106 - (22 + 4) = 80 (Bubble step 26px).
    let reversed = vec![
        style(
            bar_marker(20, 0, 2, MarkerSide::Above, "A"),
            MarkerShape::Flag,
            OverlayColor::Palette(0),
        ),
        style(
            bar_marker(21, 0, 2, MarkerSide::Above, "A"),
            MarkerShape::Bubble,
            OverlayColor::Palette(1),
        ),
    ];
    let reversed_frame = layout_marker_frame_panes(
        &series(),
        &viewport(),
        &solved,
        &scales,
        &reversed,
        None,
        None,
    );
    assert_eq!(
        reversed_frame
            .bubbles
            .iter()
            .map(|b| b.id)
            .collect::<Vec<_>>(),
        vec![MarkerId(20), MarkerId(21)]
    );
    close(reversed_frame.bubbles[0].bubble_rect.y, 106.0);
    close(
        reversed_frame.bubbles[1].bubble_rect.y,
        reversed_frame.bubbles[0].bubble_rect.top() - (22.0 + MARKER_STACK_GAP),
    );
    assert_eq!(reversed_frame.stats.max_stack_depth, 2);
    assert_stats_invariants(&reversed_frame.stats);

    // Too wide skips with too_wide.
    let narrow = solved_layout(vec![pane(0, Rect::new(0.0, 0.0, 40.0, 300.0))]);
    let narrow_viewport = Viewport {
        right: 2.0,
        bar_width: 10.0,
        right_padding_ratio: 0.0,
    };
    let wide = vec![style(
        bar_marker(
            10,
            0,
            0,
            MarkerSide::Above,
            "ABCDEFGHIJKLMNOPQRSTUVWXYZABCDEF",
        ),
        MarkerShape::Flag,
        OverlayColor::Palette(0),
    )];
    let wide_frame = layout_marker_frame_panes(
        &series(),
        &narrow_viewport,
        &narrow,
        &single_scales(),
        &wide,
        None,
        None,
    );
    assert!(wide_frame.bubbles.is_empty());
    assert_eq!(wide_frame.stats.total, 1);
    assert_eq!(wide_frame.stats.skipped, 1);
    assert_eq!(wide_frame.stats.skipped_too_wide, 1);
    assert_stats_invariants(&wide_frame.stats);

    // No room above the anchor skips with no_slot without flipping side.
    let short = solved_layout(vec![pane(0, Rect::new(0.0, 0.0, 400.0, 40.0))]);
    let no_slot = vec![style(
        bar_marker(11, 0, 2, MarkerSide::Above, "A"),
        MarkerShape::Flag,
        OverlayColor::Palette(0),
    )];
    let short_frame = layout_marker_frame_panes(
        &series(),
        &viewport(),
        &short,
        &single_scales(),
        &no_slot,
        None,
        None,
    );
    assert!(short_frame.bubbles.is_empty());
    assert_eq!(short_frame.stats.total, 1);
    assert_eq!(short_frame.stats.skipped, 1);
    assert_eq!(short_frame.stats.skipped_no_slot, 1);
    assert_stats_invariants(&short_frame.stats);
}

#[test]
fn card_uses_active_markers_pane_plot_and_color() {
    let plot0 = Rect::new(0.0, 0.0, 400.0, 300.0);
    let plot1 = Rect::new(0.0, 300.0, 400.0, 200.0);
    let solved = solved_layout(vec![pane(0, plot0), pane(1, plot1)]);
    let scales = axis_scales(&[(0, Some(scale(0.0, 200.0))), (1, Some(scale(0.0, 200.0)))]);
    let custom = Color {
        r: 0xaa,
        g: 0xbb,
        b: 0xcc,
        a: 0xdd,
    };
    let markers = vec![
        style(
            bar_marker(1, 0, 2, MarkerSide::Above, "P0"),
            MarkerShape::Bubble,
            OverlayColor::Palette(3),
        )
        .with_detail(detail()),
        style(
            bar_marker(2, 1, 2, MarkerSide::Above, "P1"),
            MarkerShape::Flag,
            OverlayColor::Custom(custom),
        )
        .with_detail(detail()),
    ];
    let frame = layout_marker_frame_panes(
        &series(),
        &viewport(),
        &solved,
        &scales,
        &markers,
        Some(MarkerId(1)),
        Some(MarkerId(2)),
    );
    let card = frame.card.clone().expect("active card on pane 1");
    assert_eq!(card.marker_id, MarkerId(2));
    assert_eq!(card.kind, MarkerCardKind::Active);
    assert_eq!(card.color, OverlayColor::Custom(custom));
    assert!(card.rect.left() >= plot1.left() + 6.0 - EPS);
    assert!(card.rect.right() <= plot1.right() - 6.0 + EPS);
    assert!(card.rect.top() >= plot1.top() + 6.0 - EPS);
    assert!(card.rect.bottom() <= plot1.bottom() - 6.0 + EPS);

    // Hovering a pane 0 marker places the hover card inside pane 0's plot.
    let hover_frame = layout_marker_frame_panes(
        &series(),
        &viewport(),
        &solved,
        &scales,
        &markers,
        Some(MarkerId(1)),
        None,
    );
    let hover_card = hover_frame.card.clone().expect("hover card on pane 0");
    assert_eq!(hover_card.marker_id, MarkerId(1));
    assert_eq!(hover_card.kind, MarkerCardKind::Hover);
    assert_eq!(hover_card.color, OverlayColor::Palette(3));
    assert!(hover_card.rect.left() >= plot0.left() + 6.0 - EPS);
    assert!(hover_card.rect.right() <= plot0.right() - 6.0 + EPS);
    assert!(hover_card.rect.top() >= plot0.top() + 6.0 - EPS);
    assert!(hover_card.rect.bottom() <= plot0.bottom() - 6.0 + EPS);

    // Active on pane 0 wins over hovered on pane 1.
    let active_frame = layout_marker_frame_panes(
        &series(),
        &viewport(),
        &solved,
        &scales,
        &markers,
        Some(MarkerId(2)),
        Some(MarkerId(1)),
    );
    let active_card = active_frame.card.clone().expect("active card on pane 0");
    assert_eq!(active_card.marker_id, MarkerId(1));
    assert_eq!(active_card.kind, MarkerCardKind::Active);
    assert!(active_card.rect.left() >= plot0.left() + 6.0 - EPS);
    assert!(active_card.rect.right() <= plot0.right() - 6.0 + EPS);
    assert!(active_card.rect.top() >= plot0.top() + 6.0 - EPS);
    assert!(active_card.rect.bottom() <= plot0.bottom() - 6.0 + EPS);
    assert_stats_invariants(&frame.stats);
    assert_stats_invariants(&hover_frame.stats);
    assert_stats_invariants(&active_frame.stats);

    // Active without detail does not fall back to hovered.
    let mut no_detail_markers = markers.clone();
    no_detail_markers[0].detail = None;
    let no_card_frame = layout_marker_frame_panes(
        &series(),
        &viewport(),
        &solved,
        &scales,
        &no_detail_markers,
        Some(MarkerId(2)),
        Some(MarkerId(1)),
    );
    assert!(no_card_frame.card.is_none());
}

#[test]
fn stats_invariants_and_max_stack_depth() {
    // Empty input => all zeroes.
    let empty = layout_marker_frame_panes(
        &series(),
        &viewport(),
        &single_plot(),
        &single_scales(),
        &[],
        None,
        None,
    );
    assert_eq!(empty.stats, MarkerLayoutStats::default());
    assert_stats_invariants(&empty.stats);

    // Two panes with three stacked labels each on one side plus a dot.
    let plot0 = Rect::new(0.0, 0.0, 400.0, 300.0);
    let plot1 = Rect::new(0.0, 300.0, 400.0, 200.0);
    let solved = solved_layout(vec![pane(0, plot0), pane(1, plot1)]);
    let scales = axis_scales(&[(0, Some(scale(0.0, 200.0))), (1, Some(scale(0.0, 200.0)))]);
    let markers = vec![
        bar_marker(1, 0, 2, MarkerSide::Above, "A"),
        bar_marker(2, 0, 2, MarkerSide::Above, "A"),
        bar_marker(3, 0, 2, MarkerSide::Above, "A"),
        bar_marker(4, 0, 2, MarkerSide::Below, "A"),
        style(
            bar_marker(5, 0, 4, MarkerSide::Above, "D"),
            MarkerShape::Dot,
            OverlayColor::Palette(0),
        ),
        style(
            bar_marker(6, 1, 2, MarkerSide::Above, "F"),
            MarkerShape::Flag,
            OverlayColor::Palette(0),
        ),
        style(
            bar_marker(7, 1, 2, MarkerSide::Above, "F"),
            MarkerShape::Flag,
            OverlayColor::Palette(0),
        ),
        style(
            bar_marker(8, 1, 2, MarkerSide::Above, "F"),
            MarkerShape::Flag,
            OverlayColor::Palette(0),
        ),
    ];
    let frame = layout_marker_frame_panes(
        &series(),
        &viewport(),
        &solved,
        &scales,
        &markers,
        None,
        None,
    );
    assert_eq!(frame.stats.total, 8);
    assert_eq!(frame.stats.placed, 8);
    assert_eq!(frame.stats.skipped, 0);
    assert_eq!(frame.stats.bubbles, 4);
    assert_eq!(frame.stats.flags, 3);
    assert_eq!(frame.stats.dots, 1);
    assert_eq!(frame.stats.max_stack_depth, 3);
    assert_stats_invariants(&frame.stats);
    // Cross-check max_stack_depth against the placed label entries per (pane, side).
    let mut label_counts = std::collections::HashMap::new();
    for bubble in &frame.bubbles {
        if bubble.shape == MarkerShape::Dot {
            continue;
        }
        let marker = markers
            .iter()
            .find(|marker| marker.id == bubble.id)
            .expect("marker present");
        let side = match marker.anchor {
            MarkerAnchor::Bar { side, .. } | MarkerAnchor::Point { side, .. } => {
                if side == MarkerSide::Above { 0u8 } else { 1u8 }
            }
        };
        *label_counts.entry((bubble.pane.0, side)).or_insert(0usize) += 1;
    }
    assert_eq!(
        frame.stats.max_stack_depth,
        label_counts.values().copied().max().unwrap_or(0)
    );

    // Mixed skip reasons on one pane: each marker counted exactly once, in priority order.
    let mut non_finite_point = point_marker(13, 0, bar_time(2), 100.0, MarkerSide::Above, "N");
    non_finite_point.anchor = MarkerAnchor::Point {
        time_ms: f64::NAN,
        price: 100.0,
        side: MarkerSide::Above,
    };
    let mut non_finite_bar = bar_marker(14, 0, 2, MarkerSide::Above, "N");
    non_finite_bar.anchor = MarkerAnchor::Bar {
        time_ms: f64::NAN,
        side: MarkerSide::Above,
    };
    let mixed = vec![
        bar_marker(10, 0, 2, MarkerSide::Above, "A"),
        ChartMarker::new(
            MarkerId(11),
            MarkerAnchor::Bar {
                time_ms: bar_time(2) + 1.0,
                side: MarkerSide::Above,
            },
            "M",
        )
        .expect("valid marker"),
        point_marker(12, 0, bar_time(2), 400.0, MarkerSide::Above, "O"),
        non_finite_point,
        non_finite_bar,
        ChartMarker::new(
            MarkerId(15),
            MarkerAnchor::Bar {
                time_ms: bar_time(1000),
                side: MarkerSide::Above,
            },
            "F",
        )
        .expect("valid marker"),
        bar_marker(16, 9, 2, MarkerSide::Above, "U"),
    ];
    let mixed_frame = layout_marker_frame_panes(
        &series(),
        &viewport(),
        &single_plot(),
        &single_scales(),
        &mixed,
        None,
        None,
    );
    assert_eq!(mixed_frame.bubbles.len(), 1);
    assert_eq!(mixed_frame.stats.total, 7);
    assert_eq!(mixed_frame.stats.placed, 1);
    assert_eq!(mixed_frame.stats.skipped, 6);
    assert_eq!(mixed_frame.stats.skipped_unknown_pane, 1, "pane 9");
    assert_eq!(
        mixed_frame.stats.skipped_missing_bar, 3,
        "non-exact ts, NaN bar ts, far bar ts"
    );
    assert_eq!(mixed_frame.stats.skipped_non_finite_anchor, 1);
    assert_eq!(mixed_frame.stats.skipped_outside_plot, 1);
    assert_eq!(mixed_frame.stats.skipped_too_wide, 0);
    assert_eq!(mixed_frame.stats.skipped_no_slot, 0);
    assert_eq!(mixed_frame.stats.max_stack_depth, 1);
    assert_stats_invariants(&mixed_frame.stats);

    // Dots only: max_stack_depth stays 0.
    let dots = vec![
        style(
            bar_marker(30, 0, 2, MarkerSide::Above, "D"),
            MarkerShape::Dot,
            OverlayColor::Palette(0),
        ),
        style(
            bar_marker(31, 0, 2, MarkerSide::Above, "D"),
            MarkerShape::Dot,
            OverlayColor::Palette(0),
        ),
    ];
    let dots_frame = layout_marker_frame_panes(
        &series(),
        &viewport(),
        &single_plot(),
        &single_scales(),
        &dots,
        None,
        None,
    );
    assert_eq!(dots_frame.stats.placed, 2);
    assert_eq!(dots_frame.stats.dots, 2);
    assert_eq!(dots_frame.stats.max_stack_depth, 0);
    assert_stats_invariants(&dots_frame.stats);
}

#[test]
fn legacy_single_pane_entry_ignores_non_main_pane_markers() {
    let markers = vec![
        style(
            bar_marker(1, 0, 2, MarkerSide::Above, "A"),
            MarkerShape::Bubble,
            OverlayColor::Palette(0),
        ),
        style(
            bar_marker(2, 1, 2, MarkerSide::Above, "B"),
            MarkerShape::Flag,
            OverlayColor::Palette(1),
        ),
    ];
    let plot = Rect::new(0.0, 0.0, 400.0, 300.0);
    let laid = layout_marker_bubbles(&series(), &viewport(), plot, &scale(0.0, 200.0), &markers);
    assert_eq!(laid.len(), 1);
    assert_eq!(laid[0].id, MarkerId(1));
    assert_eq!(laid[0].pane, PaneId(0));
    assert_eq!(laid[0].shape, MarkerShape::Bubble);

    let frame = layout_marker_frame(
        &series(),
        &viewport(),
        plot,
        &scale(0.0, 200.0),
        &markers,
        None,
        None,
    );
    assert_eq!(frame.bubbles.len(), 1);
    assert_eq!(frame.stats.total, 2);
    assert_eq!(frame.stats.placed, 1);
    assert_eq!(frame.stats.skipped, 1);
    assert_eq!(frame.stats.skipped_unknown_pane, 1);
    assert_stats_invariants(&frame.stats);
}
