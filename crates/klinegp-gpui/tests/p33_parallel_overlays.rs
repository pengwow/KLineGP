#![cfg(feature = "gpui-test-support")]
//! P33 三锚点平行族 GPUI 集成：工具栏入口、三次点击绘制、通道填充、手柄数量与 JSON 往返。

use gpui::{
    Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point, px,
};
use klinegp_core::input::Interaction;
use klinegp_core::{
    Bar, DataPoint, Layer, OVERLAY_FILL_ALPHA, Overlay, OverlayId, OverlayKind, Period, Prim,
    Series, SymbolId, Theme,
};
use klinegp_gpui::{ChartConfig, KLineChartView, OverlayToolbarAction};

const SYMBOL: &str = "P33-PARALLEL";
const BASE_TS: i64 = 1_704_067_200_000;
const STEP: i64 = 60_000;
const PARALLEL_TOOLS: [OverlayKind; 2] = [
    OverlayKind::ParallelChannel,
    OverlayKind::ParallelStraightLine,
];

fn make_series(count: usize) -> Series {
    let bars: Vec<Bar> = (0..count)
        .map(|i| {
            let wave = (i % 17) as f64 * 0.75;
            let drift = i as f64 * 0.02;
            let open = 1200.0 + wave + drift;
            let close = open + if i.is_multiple_of(2) { 0.35 } else { -0.15 };
            Bar {
                ts: BASE_TS + i as i64 * STEP,
                open,
                high: open.max(close) + 0.2,
                low: open.min(close) - 0.2,
                close,
                volume: 1000.0 + i as f64,
            }
        })
        .collect();
    Series::from_closed(SymbolId(SYMBOL.to_owned()), Period::Min1, bars)
        .expect("valid deterministic series")
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
}

fn screen_point(x: f64, y: f64) -> Point<Pixels> {
    point(px(x as f32), px(y as f32))
}

fn rect_center(rect: klinegp_core::Rect) -> Point<Pixels> {
    screen_point(
        rect.left() + rect.width / 2.0,
        rect.top() + rect.height / 2.0,
    )
}

fn click_point(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, None, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    draw(cx);
}

fn window_point(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    x: f64,
    y: f64,
) -> Point<Pixels> {
    let origin_y = cx.update(|_, cx| {
        view.read_with(cx, |view, _| match view.overlay_toolbar_layout() {
            Some(layout) => layout.rect.bottom(),
            None => 0.0,
        })
    });
    screen_point(x, origin_y + y)
}

fn click_chart_point(cx: &mut VisualTestContext, view: &Entity<KLineChartView>, x: f64, y: f64) {
    let at = window_point(cx, view, x, y);
    click_point(cx, at);
}

fn solved(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> klinegp_core::SolvedLayout {
    cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.solved_layout()
                .expect("a draw must have cached a solved layout")
        })
    })
}

fn interaction(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Interaction {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.interaction()))
}

fn overlays(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Vec<Overlay> {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.overlays().to_vec()))
}

fn selected(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Option<OverlayId> {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.selected_overlay()))
}

fn active_tool(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Option<OverlayKind> {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.active_overlay_tool()))
}

#[gpui::test]
fn parallel_tools_create_with_three_clicks_and_paint_channel_vs_lines(cx: &mut TestAppContext) {
    let config = ChartConfig {
        overlay_toolbar: true,
        ..ChartConfig::single_pane()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(160), config, Theme::dark(), cx)
    });
    draw(cx);
    let plot = solved(cx, &view).panes[0].plot;
    let points = [
        (
            plot.left() + plot.width * 0.20,
            plot.top() + plot.height * 0.30,
        ),
        (
            plot.left() + plot.width * 0.66,
            plot.top() + plot.height * 0.68,
        ),
        (
            plot.left() + plot.width * 0.44,
            plot.top() + plot.height * 0.16,
        ),
    ];

    for kind in PARALLEL_TOOLS {
        let button = cx.update(|_, cx| {
            view.read_with(cx, |view, _| {
                view.overlay_toolbar_layout()
                    .expect("toolbar layout")
                    .buttons
                    .into_iter()
                    .find(|button| button.action == OverlayToolbarAction::Tool(kind))
                    .unwrap_or_else(|| panic!("missing toolbar button for {kind:?}"))
            })
        });
        let expected_label = if kind == OverlayKind::ParallelChannel {
            "平行通道"
        } else {
            "平行直线"
        };
        assert_eq!(button.label, expected_label);
        click_point(cx, rect_center(button.rect));
        draw(cx);
        assert_eq!(active_tool(cx, &view), Some(kind));

        let before = overlays(cx, &view).len();
        click_chart_point(cx, &view, points[0].0, points[0].1);
        let after_first = overlays(cx, &view);
        assert_eq!(after_first.len(), before + 1, "{kind:?} creates a draft");
        let id = after_first.last().expect("draft").id;
        assert_eq!(after_first.last().expect("draft").kind, kind);
        assert_eq!(after_first.last().expect("draft").anchors.len(), 3);
        assert_eq!(
            interaction(cx, &view),
            Interaction::DrawingOverlay { id, step: 1 },
            "{kind:?} waits for anchor 2"
        );

        click_chart_point(cx, &view, points[1].0, points[1].1);
        assert_eq!(
            interaction(cx, &view),
            Interaction::DrawingOverlay { id, step: 2 },
            "{kind:?} waits for the third anchor"
        );
        assert_eq!(
            overlays(cx, &view).len(),
            before + 1,
            "{kind:?} not finalized after two clicks"
        );

        click_chart_point(cx, &view, points[2].0, points[2].1);
        assert!(!matches!(
            interaction(cx, &view),
            Interaction::DrawingOverlay { .. } | Interaction::DraggingOverlay { .. }
        ));
        let after = overlays(cx, &view);
        assert_eq!(
            after.len(),
            before + 1,
            "{kind:?} third click completes once"
        );
        let done = after.last().expect("completed overlay");
        assert_eq!(done.id, id);
        assert_eq!(done.kind, kind);
        assert_eq!(done.anchors.len(), 3);
        assert_ne!(done.anchors[0], done.anchors[1]);
        assert_ne!(done.anchors[1], done.anchors[2]);
        assert_ne!(done.anchors[0], done.anchors[2]);
        assert_eq!(active_tool(cx, &view), None, "{kind:?} is one-shot");
        assert_eq!(selected(cx, &view), Some(id));
        let handles = cx.update(|_, cx| view.read_with(cx, |view, _| view.overlay_handle_rects()));
        assert_eq!(handles.len(), 3, "{kind:?} exposes three selected handles");

        let (line_count, filled_polygons, fill_alpha) = cx.update(|_, cx| {
            view.read_with(cx, |view, _| {
                let scene = view.scene_for_tests().expect("scene cached after draw");
                let mut lines = 0_usize;
                let mut polygons = 0_usize;
                let mut alpha = None;
                for prim in scene
                    .prims
                    .iter()
                    .filter(|prim| prim.layer == Layer::Overlay)
                {
                    match &prim.prim {
                        Prim::Line { .. } => lines += 1,
                        Prim::Polyline {
                            closed: true,
                            fill: Some(fill),
                            ..
                        } => {
                            polygons += 1;
                            alpha = Some(fill.a);
                        }
                        _ => {}
                    }
                }
                (lines, polygons, alpha)
            })
        });
        assert_eq!(line_count, 2, "{kind:?} paints exactly two border lines");
        if kind == OverlayKind::ParallelChannel {
            assert_eq!(filled_polygons, 1, "channel paints one filled band");
            assert_eq!(fill_alpha, Some(OVERLAY_FILL_ALPHA));
        } else {
            assert_eq!(
                filled_polygons, 0,
                "parallel straight lines never fill a band"
            );
        }

        assert!(view.update(cx, |view, cx| view.delete_selected_overlay(cx)));
        draw(cx);
        assert_eq!(overlays(cx, &view).len(), before, "{kind:?} cleanup");
    }
}

#[gpui::test]
fn parallel_tools_roundtrip_through_view_json_and_reject_truncated_anchors(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(160),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let mut source: Vec<Overlay> = Vec::new();
    for (index, kind) in PARALLEL_TOOLS.into_iter().enumerate() {
        let anchors: Vec<DataPoint> = (0..kind.anchor_count())
            .map(|anchor| DataPoint {
                time_ms: BASE_TS as f64
                    + (20.0 + index as f64 * 30.0 + anchor as f64 * 24.0) * STEP as f64,
                price: 1202.0 + index as f64 * 3.0 + anchor as f64 * 2.5,
            })
            .collect();
        let overlay =
            Overlay::new(OverlayId(index as u32 + 1), kind, anchors).expect("three valid anchors");
        source.push(overlay);
    }
    let json = serde_json::to_string(&source).expect("serialize parallel tools");
    assert!(json.contains("\"ParallelChannel\""));
    assert!(json.contains("\"ParallelStraightLine\""));
    assert!(json.contains("\"anchors\""));
    let decoded: Vec<Overlay> = serde_json::from_str(&json).expect("deserialize parallel tools");
    assert_eq!(decoded, source);
    view.update(cx, |view, cx| view.replace_overlays(decoded.clone(), cx))
        .expect("view accepts parallel tools");
    draw(cx);
    assert_eq!(overlays(cx, &view), decoded);
    assert_eq!(
        serde_json::to_string(&overlays(cx, &view)).expect("serialize view overlays"),
        json,
        "view getter preserves both new kinds and all three anchors"
    );

    let mut bad = source[0].clone();
    bad.anchors.truncate(2);
    let before = overlays(cx, &view);
    let error = view.update(cx, |view, cx| view.replace_overlays(vec![bad], cx));
    assert!(error.is_err(), "truncated parallel anchors are rejected");
    assert_eq!(overlays(cx, &view), before, "failed replace is atomic");
    assert!(cx.update(|_, cx| view.read_with(cx, |view, _| view.scene_for_tests().is_some())));
}
