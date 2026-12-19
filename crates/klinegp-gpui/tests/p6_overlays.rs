#![cfg(feature = "gpui-test-support")]
//! P6 无头 GPUI 测试：Overlay 工具栏、两段式绘制、拖拽、取消、锁定、显隐、
//! 主题/缓存失效、缩放平移/分隔条调整/前插/切周期后的时间锚点投影，以及
//! 持久化 JSON 往返和 Overlay 高于图例/分隔条的宿主命中优先级。

use std::future::pending;
use std::sync::Arc;

use gpui::{
    Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point, px,
};
use klinegp_core::indicator::IndicatorId;
use klinegp_core::{
    Bar, BoxFuture, DataLoader, DataPoint, Interaction, LegendAction, LegendHit, LoadApply,
    LoadError, LoadKind, LoadRequest, LoadResponse, Overlay, OverlayError, OverlayId, OverlayKind,
    OverlayPart, Period, RequestTicket, SceneBuilder, Series, SymbolId, Theme, Viewport,
    build_legends, divider_at, index_to_x,
};
use klinegp_gpui::{
    ChartConfig, KLineChartView, OVERLAY_TOOLBAR_BUTTON_WIDTH, OVERLAY_TOOLBAR_HEIGHT,
    OverlayToolbarAction,
};

const SYMBOL: &str = "P6-OVERLAY";
const BASE_TS: i64 = 1_704_067_200_000;
const STEP: i64 = 60_000;

fn symbol() -> SymbolId {
    SymbolId(SYMBOL.to_owned())
}

fn bars_stepped(start_ts: i64, count: usize, step: i64) -> Vec<Bar> {
    (0..count)
        .map(|i| {
            let base = 100.0 + (i % 17) as f64 * 0.25;
            let open = base;
            let close = base + if i.is_multiple_of(2) { 0.35 } else { -0.15 };
            Bar {
                ts: start_ts + i as i64 * step,
                open,
                high: open.max(close) + 0.2,
                low: open.min(close) - 0.2,
                close,
                volume: 1_000.0 + i as f64,
            }
        })
        .collect()
}

fn make_series(count: usize) -> Series {
    Series::from_closed(symbol(), Period::Min1, bars_stepped(BASE_TS, count, STEP))
        .expect("valid deterministic test series")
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

fn handle_center(rect: klinegp_core::Rect) -> (f64, f64) {
    (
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

fn solved(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> klinegp_core::SolvedLayout {
    cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.solved_layout()
                .expect("a draw must have cached a solved layout")
        })
    })
}

fn viewport(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Viewport {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.viewport()))
}

fn interaction(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Interaction {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.interaction()))
}

fn state_revision(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> u64 {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.state().revision()))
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

fn handle_rects(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
) -> Vec<klinegp_gpui::OverlayHandleRect> {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.overlay_handle_rects()))
}

fn frame_stats(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
) -> klinegp_gpui::FrameStats {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.frame_stats()))
}

fn painted_total(stats: &klinegp_gpui::FrameStats) -> usize {
    stats.paint.quads + stats.paint.lines + stats.paint.polylines + stats.paint.texts
}

fn chart_origin(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> (f64, f64) {
    cx.update(|_, cx| {
        view.read_with(cx, |view, _| match view.overlay_toolbar_layout() {
            Some(layout) => (layout.rect.left(), layout.rect.bottom()),
            None => (0.0, 0.0),
        })
    })
}

fn window_point(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    x: f64,
    y: f64,
) -> Point<Pixels> {
    let (origin_x, origin_y) = chart_origin(cx, view);
    screen_point(x + origin_x, y + origin_y)
}

fn click_chart_point(cx: &mut VisualTestContext, view: &Entity<KLineChartView>, x: f64, y: f64) {
    let at = window_point(cx, view, x, y);
    click_point(cx, at);
}

/// 用公开 API 进入趋势线工具，并在主图 scene-local 坐标 click-click 创建一条趋势线。
fn create_trend_overlay(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    p1: (f64, f64),
    p2: (f64, f64),
) -> OverlayId {
    view.update(cx, |view, cx| {
        assert!(view.set_overlay_tool(Some(OverlayKind::TrendLine), cx));
    });
    draw(cx);
    click_chart_point(cx, view, p1.0, p1.1);
    click_chart_point(cx, view, p2.0, p2.1);
    draw(cx);
    selected(cx, view).expect("finished overlay is selected")
}

struct PendingLoader;

impl DataLoader for PendingLoader {
    fn load(&self, _req: LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>> {
        Box::pin(pending())
    }
}

fn legend_hits(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Vec<LegendHit> {
    cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            let solved = view
                .solved_layout()
                .expect("legend geometry needs a solved layout");
            let mut builder = SceneBuilder::new();
            build_legends(
                &mut builder,
                &solved,
                view.layout(),
                view.indicators(),
                view.theme(),
            )
        })
    })
}

fn toggle_hit(hits: &[LegendHit], id: IndicatorId, output: usize) -> klinegp_core::Rect {
    hits.iter()
        .find(|hit| {
            hit.action
                == LegendAction::ToggleOutput {
                    indicator: id,
                    output,
                }
        })
        .expect("toggle legend hit")
        .rect
}

fn latest_ticket(generation: u64, period: Period, limit: usize) -> RequestTicket {
    RequestTicket {
        generation,
        kind: LoadKind::Latest,
        request: LoadRequest {
            symbol: symbol(),
            period,
            before_ts: None,
            limit,
        },
    }
}

fn load_latest_with_pending(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    period: Period,
    page_size: usize,
    bars: Vec<Bar>,
    has_more_older: bool,
) {
    view.update(cx, |view, _| view.set_loader(Arc::new(PendingLoader)));
    assert!(view.update(cx, |view, cx| view.load_latest(cx)));
    let generation = cx.update(|_, cx| view.read_with(cx, |view, _| view.loader_generation()));
    let ticket = latest_ticket(generation, period, page_size);
    let applied = view.update(cx, |view, cx| {
        view.apply_load_result(
            &ticket,
            Ok(LoadResponse {
                bars,
                has_more_older,
                turnover: None,
            }),
            cx,
        )
    });
    assert!(matches!(applied, LoadApply::Replaced { .. }), "{applied:?}");
    draw(cx);
}

#[gpui::test]
fn overlay_toolbar_layout_matches_gpui_bounds_and_buttons_drive_tools_lock_delete(
    cx: &mut TestAppContext,
) {
    let config = ChartConfig {
        overlay_toolbar: true,
        ..ChartConfig::single_pane()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(120), config, Theme::dark(), cx)
    });
    draw(cx);

    let layout = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.overlay_toolbar_layout()
                .expect("overlay_toolbar=true must produce a layout after draw")
        })
    });
    let labels = [
        "选择",
        "趋势线",
        "射线",
        "水平线",
        "垂直线",
        "矩形",
        "斐波那契",
        "回撤",
        "水平射线",
        "水平线段",
        "垂直射线",
        "垂直线段",
        "直线",
        "价格线",
        "平行通道",
        "平行直线",
        "画笔",
        "标注",
        "标签",
        "删除",
        "锁定",
    ];
    assert_eq!(layout.buttons.len(), labels.len());
    assert!(layout.rect.width >= 600.0);
    let per_row = ((layout.rect.width / OVERLAY_TOOLBAR_BUTTON_WIDTH).floor() as usize).max(1);
    let expected_rows = layout.buttons.len().div_ceil(per_row);
    assert_eq!(layout.row_count(), expected_rows);
    assert_eq!(
        layout.rect.height,
        expected_rows as f64 * OVERLAY_TOOLBAR_HEIGHT,
        "wrapped toolbar height is rows * row height"
    );
    for (index, (button, label)) in layout.buttons.iter().zip(labels).enumerate() {
        assert_eq!(button.label, label);
        assert_eq!(button.rect.width, OVERLAY_TOOLBAR_BUTTON_WIDTH);
        assert_eq!(button.rect.height, OVERLAY_TOOLBAR_HEIGHT);
        let row = index / per_row;
        let column = index % per_row;
        assert!(
            (button.rect.left()
                - (layout.rect.left() + column as f64 * OVERLAY_TOOLBAR_BUTTON_WIDTH))
                .abs()
                < 1e-9,
            "button {label} column position"
        );
        assert!(
            (button.rect.top() - (layout.rect.top() + row as f64 * OVERLAY_TOOLBAR_HEIGHT)).abs()
                < 1e-9,
            "button {label} row position"
        );
        assert!(button.rect.left() >= layout.rect.left() - 1e-9);
        assert!(
            button.rect.right() <= layout.rect.right() + 1e-9,
            "button {label} must stay inside the toolbar width"
        );
        assert!(button.rect.top() >= layout.rect.top() - 1e-9);
        assert!(button.rect.bottom() <= layout.rect.bottom() + 1e-9);
    }
    let find = |action: OverlayToolbarAction, layout: &klinegp_gpui::OverlayToolbarLayout| {
        layout
            .buttons
            .iter()
            .find(|button| button.action == action)
            .unwrap_or_else(|| panic!("missing toolbar action {action:?}"))
            .clone()
    };
    assert!(find(OverlayToolbarAction::Select, &layout).active);
    let delete = find(OverlayToolbarAction::DeleteSelected, &layout);
    assert!(!delete.enabled);
    let lock = find(OverlayToolbarAction::ToggleSelectedLocked, &layout);
    assert!(!lock.enabled);

    for (index, selector) in [
        (0usize, "overlay-toolbar-0"),
        (5usize, "overlay-toolbar-5"),
        (9usize, "overlay-toolbar-9"),
        (15usize, "overlay-toolbar-15"),
    ] {
        let bounds = cx
            .debug_bounds(selector)
            .expect("debug bounds for toolbar button");
        assert!((bounds.origin.x.to_f64() - layout.buttons[index].rect.left()).abs() < 0.01);
        assert!((bounds.origin.y.to_f64() - layout.buttons[index].rect.top()).abs() < 0.01);
        assert!((bounds.size.width.to_f64() - 60.0).abs() < 0.01);
        assert!((bounds.size.height.to_f64() - 30.0).abs() < 0.01);
        assert_eq!(
            cx.update(|_, cx| {
                view.read_with(cx, |view, _| {
                    view.overlay_toolbar_button_rect(layout.buttons[index].action)
                })
            }),
            Some(layout.buttons[index].rect)
        );
    }

    click_point(
        cx,
        rect_center(find(OverlayToolbarAction::Tool(OverlayKind::TrendLine), &layout).rect),
    );
    draw(cx);
    assert_eq!(active_tool(cx, &view), Some(OverlayKind::TrendLine));
    let after_click = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.overlay_toolbar_layout().expect("toolbar layout")
        })
    });
    assert!(!find(OverlayToolbarAction::Select, &after_click).active);

    click_point(
        cx,
        rect_center(find(OverlayToolbarAction::Select, &after_click).rect),
    );
    draw(cx);
    assert_eq!(active_tool(cx, &view), None, "选择 button leaves tool mode");
    let selected_state = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.overlay_toolbar_layout().expect("toolbar layout")
        })
    });
    click_point(
        cx,
        rect_center(
            find(
                OverlayToolbarAction::Tool(OverlayKind::TrendLine),
                &selected_state,
            )
            .rect,
        ),
    );
    draw(cx);
    assert_eq!(active_tool(cx, &view), Some(OverlayKind::TrendLine));

    let plot = solved(cx, &view).panes[0].plot;
    let p1 = (
        plot.left() + plot.width * 0.25,
        plot.top() + plot.height * 0.3,
    );
    let p2 = (
        plot.left() + plot.width * 0.72,
        plot.top() + plot.height * 0.68,
    );
    click_chart_point(cx, &view, p1.0, p1.1);
    click_chart_point(cx, &view, p2.0, p2.1);
    draw(cx);
    let before = overlays(cx, &view);
    assert_eq!(before.len(), 1);
    assert_eq!(before[0].kind, OverlayKind::TrendLine);
    let id = before[0].id;
    assert_eq!(selected(cx, &view), Some(id));

    let layout = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.overlay_toolbar_layout().expect("toolbar layout")
        })
    });
    assert!(
        find(OverlayToolbarAction::DeleteSelected, &layout).enabled,
        "delete enabled for selection"
    );
    let lock = find(OverlayToolbarAction::ToggleSelectedLocked, &layout);
    assert!(lock.enabled, "lock enabled for selection");
    assert!(!lock.active);
    click_point(cx, rect_center(lock.rect));
    draw(cx);
    assert!(overlays(cx, &view)[0].locked, "lock button locks selected");
    let locked_layout = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.overlay_toolbar_layout().expect("toolbar layout")
        })
    });
    assert!(find(OverlayToolbarAction::ToggleSelectedLocked, &locked_layout).active);
    assert!(!find(OverlayToolbarAction::DeleteSelected, &locked_layout).enabled);

    click_point(
        cx,
        rect_center(find(OverlayToolbarAction::DeleteSelected, &locked_layout).rect),
    );
    draw(cx);
    assert_eq!(
        overlays(cx, &view).len(),
        1,
        "disabled delete leaves locked overlay"
    );

    click_point(
        cx,
        rect_center(find(OverlayToolbarAction::ToggleSelectedLocked, &locked_layout).rect),
    );
    draw(cx);
    assert!(!overlays(cx, &view)[0].locked);
    let unlocked_layout = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.overlay_toolbar_layout().expect("toolbar layout")
        })
    });
    assert!(find(OverlayToolbarAction::DeleteSelected, &unlocked_layout).enabled);
    assert!(!find(OverlayToolbarAction::ToggleSelectedLocked, &unlocked_layout).active);
    click_point(
        cx,
        rect_center(find(OverlayToolbarAction::DeleteSelected, &unlocked_layout).rect),
    );
    draw(cx);
    assert!(overlays(cx, &view).is_empty());
    assert_eq!(selected(cx, &view), None);
}

#[gpui::test]
fn click_click_trend_line_snaps_both_anchors_and_pointer_session_ends(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(120),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let plot = solved(cx, &view).panes[0].plot;
    let p1 = (
        plot.left() + plot.width * 0.25,
        plot.top() + plot.height * 0.3,
    );
    let p2 = (
        plot.left() + plot.width * 0.7,
        plot.top() + plot.height * 0.65,
    );

    view.update(cx, |view, cx| {
        assert!(view.set_overlay_tool(Some(OverlayKind::TrendLine), cx));
    });
    draw(cx);
    let at1 = window_point(cx, &view, p1.0, p1.1);
    cx.simulate_mouse_move(at1, None, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_down(at1, MouseButton::Left, Modifiers::none());
    draw(cx);

    assert_eq!(overlays(cx, &view).len(), 1);
    let id = selected(cx, &view).expect("draft selected");
    let draft = overlays(cx, &view).remove(0);
    assert_eq!(draft.kind, OverlayKind::TrendLine);
    assert_eq!(draft.anchors.len(), 2);
    assert_eq!(draft.anchors[0], draft.anchors[1]);
    assert_eq!(
        active_tool(cx, &view),
        None,
        "BeginOverlay consumes one-shot tool"
    );
    assert!(matches!(
        interaction(cx, &view),
        Interaction::DrawingOverlay { id: draft_id, step: 1 } if draft_id == id
    ));
    assert!(
        cx.update(|window, _| window.captured_hitbox().is_some()),
        "first mouse down captures the pending draw session"
    );

    cx.simulate_mouse_up(at1, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert!(matches!(
        interaction(cx, &view),
        Interaction::DrawingOverlay { .. }
    ));
    let at2 = window_point(cx, &view, p2.0, p2.1);
    cx.simulate_mouse_move(at2, None, Modifiers::none());
    draw(cx);
    let hovered = overlays(cx, &view);
    assert_ne!(hovered[0].anchors[0], hovered[0].anchors[1]);
    assert!(matches!(
        interaction(cx, &view),
        Interaction::DrawingOverlay { .. }
    ));

    cx.simulate_mouse_down(at2, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(interaction(cx, &view), Interaction::Idle);
    assert!(!cx.update(|window, _| window.captured_hitbox().is_some()));
    let finished = overlays(cx, &view);
    assert_eq!(finished.len(), 1);
    assert_eq!(finished[0].id, id);
    assert_eq!(finished[0].kind, OverlayKind::TrendLine);
    assert_eq!(finished[0].anchors.len(), 2);
    assert_ne!(finished[0].anchors[0], finished[0].anchors[1]);
    assert!(
        finished[0]
            .anchors
            .iter()
            .all(|point| point.time_ms.is_finite() && point.price.is_finite())
    );
    assert_eq!(selected(cx, &view), Some(id));
    assert_eq!(active_tool(cx, &view), None);

    cx.simulate_mouse_up(at2, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(interaction(cx, &view), Interaction::Idle);
    assert!(!cx.update(|window, _| window.captured_hitbox().is_some()));

    let handles = handle_rects(cx, &view);
    assert_eq!(handles.len(), 2);
    assert_eq!(handles[0].overlay_id, id);
    let viewport = viewport(cx, &view);
    let plot_after = solved(cx, &view).panes[0].plot;
    let (series, anchors) = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            (view.series().clone(), view.overlays()[0].anchors.clone())
        })
    });
    for (handle, anchor) in handles.iter().zip(anchors.iter()) {
        let index = series
            .time_to_float_index(anchor.time_ms)
            .expect("anchor maps to series");
        let expected_x = index_to_x(&viewport, index, plot_after);
        let (center_x, _) = handle_center(handle.rect);
        assert!(
            (center_x - expected_x).abs() < 1e-6,
            "handle x follows time projection"
        );
    }
}

#[gpui::test]
fn press_drag_release_draws_overlay_and_releases_pointer(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(120),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let plot = solved(cx, &view).panes[0].plot;
    let p1 = (
        plot.left() + plot.width * 0.2,
        plot.top() + plot.height * 0.3,
    );
    let p2 = (
        plot.left() + plot.width * 0.65,
        plot.top() + plot.height * 0.7,
    );
    view.update(cx, |view, cx| {
        assert!(view.set_overlay_tool(Some(OverlayKind::Rect), cx));
    });
    draw(cx);

    let at1 = window_point(cx, &view, p1.0, p1.1);
    cx.simulate_mouse_move(at1, None, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_down(at1, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert!(matches!(
        interaction(cx, &view),
        Interaction::DrawingOverlay { .. }
    ));
    assert!(cx.update(|window, _| window.captured_hitbox().is_some()));

    let at2 = window_point(cx, &view, p2.0, p2.1);
    cx.simulate_mouse_move(at2, Some(MouseButton::Left), Modifiers::none());
    draw(cx);
    assert!(matches!(
        interaction(cx, &view),
        Interaction::DrawingOverlay { .. }
    ));
    let mid = overlays(cx, &view);
    assert_eq!(mid.len(), 1);
    assert_ne!(mid[0].anchors[0], mid[0].anchors[1]);
    assert!(cx.update(|window, _| window.captured_hitbox().is_some()));

    cx.simulate_mouse_up(at2, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(interaction(cx, &view), Interaction::Idle);
    assert!(!cx.update(|window, _| window.captured_hitbox().is_some()));
    let finished = overlays(cx, &view);
    assert_eq!(finished.len(), 1);
    assert_eq!(finished[0].kind, OverlayKind::Rect);
    assert_eq!(finished[0].anchors.len(), 2);
    assert_ne!(finished[0].anchors[0], finished[0].anchors[1]);
    assert_eq!(selected(cx, &view), Some(finished[0].id));
}

#[gpui::test]
fn handle_drag_moves_only_that_anchor_and_releases_capture(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(120),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let plot = solved(cx, &view).panes[0].plot;
    let id = create_trend_overlay(
        cx,
        &view,
        (
            plot.left() + plot.width * 0.22,
            plot.top() + plot.height * 0.28,
        ),
        (
            plot.left() + plot.width * 0.72,
            plot.top() + plot.height * 0.68,
        ),
    );
    let before = overlays(cx, &view);
    let before_anchors = before[0].anchors.clone();
    let handles = handle_rects(cx, &view);
    assert_eq!(handles.len(), 2);
    assert_eq!(handles[0].anchor, 0);
    let (cx0, cy0) = handle_center(handles[0].rect);
    let hit = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.overlay_hit_at(klinegp_core::Point { x: cx0, y: cy0 })
        })
    });
    assert_eq!(
        hit.expect("selected handle is hittable").part,
        OverlayPart::Handle(0)
    );

    let start = window_point(cx, &view, cx0, cy0);
    cx.simulate_mouse_move(start, None, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert!(matches!(
        interaction(cx, &view),
        Interaction::DraggingOverlay { id: hit_id, anchor: Some(0) } if hit_id == id
    ));
    assert!(cx.update(|window, _| window.captured_hitbox().is_some()));

    let target = window_point(cx, &view, cx0 + 60.0, cy0 + 45.0);
    cx.simulate_mouse_move(target, Some(MouseButton::Left), Modifiers::none());
    draw(cx);
    let after = overlays(cx, &view);
    assert_eq!(after.len(), 1);
    assert_eq!(after[0].id, id);
    assert_ne!(after[0].anchors[0], before_anchors[0]);
    assert_eq!(
        after[0].anchors[1], before_anchors[1],
        "other anchor is untouched"
    );
    assert_eq!(selected(cx, &view), Some(id));
    assert!(matches!(
        interaction(cx, &view),
        Interaction::DraggingOverlay { id: hit_id, anchor: Some(0) } if hit_id == id
    ));

    cx.simulate_mouse_up(target, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(interaction(cx, &view), Interaction::Idle);
    assert!(!cx.update(|window, _| window.captured_hitbox().is_some()));
    assert_eq!(overlays(cx, &view)[0].anchors[0], after[0].anchors[0]);
    let new_handles = handle_rects(cx, &view);
    assert_eq!(new_handles.len(), 2);
    let (new_x, new_y) = handle_center(new_handles[0].rect);
    assert_ne!((new_x, new_y), (cx0, cy0));
}

#[gpui::test]
fn body_drag_translates_all_anchors_by_the_same_index_and_price_delta(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(120),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let plot = solved(cx, &view).panes[0].plot;
    let id = create_trend_overlay(
        cx,
        &view,
        (
            plot.left() + plot.width * 0.22,
            plot.top() + plot.height * 0.28,
        ),
        (
            plot.left() + plot.width * 0.72,
            plot.top() + plot.height * 0.68,
        ),
    );
    let before = overlays(cx, &view);
    let before_anchors = before[0].anchors.clone();
    let handles = handle_rects(cx, &view);
    assert_eq!(handles.len(), 2);
    let (x0, y0) = handle_center(handles[0].rect);
    let (x1, y1) = handle_center(handles[1].rect);
    let mid = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let body_hit = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.overlay_hit_at(klinegp_core::Point { x: mid.0, y: mid.1 })
        })
    });
    let body_hit = body_hit.expect("midpoint of selected trend line is hittable");
    assert_eq!(body_hit.id, id);
    assert_eq!(body_hit.part, OverlayPart::Body);

    let start = window_point(cx, &view, mid.0, mid.1);
    cx.simulate_mouse_move(start, None, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert!(matches!(
        interaction(cx, &view),
        Interaction::DraggingOverlay { id: hit_id, anchor: None } if hit_id == id
    ));
    assert!(cx.update(|window, _| window.captured_hitbox().is_some()));

    let target = window_point(cx, &view, mid.0 + 50.0, mid.1 - 35.0);
    cx.simulate_mouse_move(target, Some(MouseButton::Left), Modifiers::none());
    draw(cx);
    let after = overlays(cx, &view);
    assert_eq!(after.len(), 1);
    let after_anchors = &after[0].anchors;
    for (old, new) in before_anchors.iter().zip(after_anchors.iter()) {
        assert_ne!(old, new, "whole drag moves every anchor");
    }
    let delta_time = after_anchors[0].time_ms - before_anchors[0].time_ms;
    let delta_time_1 = after_anchors[1].time_ms - before_anchors[1].time_ms;
    let delta_price = after_anchors[0].price - before_anchors[0].price;
    let delta_price_1 = after_anchors[1].price - before_anchors[1].price;
    assert!(delta_time > 0.0, "drag right moves time forward");
    assert!(delta_price > 0.0, "drag up raises price");
    assert!((delta_time - delta_time_1).abs() < 1e-6);
    assert!((delta_price - delta_price_1).abs() < 1e-9);
    assert_eq!(selected(cx, &view), Some(id));

    cx.simulate_mouse_up(target, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(interaction(cx, &view), Interaction::Idle);
    assert!(!cx.update(|window, _| window.captured_hitbox().is_some()));
    assert_eq!(overlays(cx, &view)[0].anchors, after[0].anchors);
}

#[gpui::test]
fn locked_overlay_selects_without_dragging_and_hidden_overlay_has_no_hits(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(120),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let plot = solved(cx, &view).panes[0].plot;
    let id = create_trend_overlay(
        cx,
        &view,
        (
            plot.left() + plot.width * 0.22,
            plot.top() + plot.height * 0.28,
        ),
        (
            plot.left() + plot.width * 0.72,
            plot.top() + plot.height * 0.68,
        ),
    );
    let before = overlays(cx, &view);
    let anchors_before = before[0].anchors.clone();
    let handles = handle_rects(cx, &view);
    let (handle_x, handle_y) = handle_center(handles[0].rect);
    let midpoint = {
        let (a, b) = (
            handle_center(handles[0].rect),
            handle_center(handles[1].rect),
        );
        ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0)
    };

    assert!(view.update(cx, |view, cx| view.set_overlay_locked(id, true, cx)));
    draw(cx);
    let locked_handles = handle_rects(cx, &view);
    assert_eq!(
        locked_handles.len(),
        2,
        "locked selected handles remain reported"
    );
    let hit = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.overlay_hit_at(klinegp_core::Point {
                x: handle_x,
                y: handle_y,
            })
        })
    });
    assert_eq!(
        hit.expect("locked overlay body can be hit").part,
        OverlayPart::Body
    );

    let start = window_point(cx, &view, handle_x, handle_y);
    cx.simulate_mouse_move(start, None, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert!(
        !matches!(
            interaction(cx, &view),
            Interaction::DraggingOverlay { .. } | Interaction::DrawingOverlay { .. }
        ),
        "locked overlay does not start a pointer session"
    );
    let target = window_point(cx, &view, handle_x + 55.0, handle_y + 35.0);
    cx.simulate_mouse_move(target, Some(MouseButton::Left), Modifiers::none());
    draw(cx);
    cx.simulate_mouse_up(target, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(
        overlays(cx, &view)[0].anchors,
        anchors_before,
        "locked drag leaves anchors intact"
    );
    assert_eq!(selected(cx, &view), Some(id));

    let revision = state_revision(cx, &view);
    assert!(!view.update(cx, |view, cx| view.delete_selected_overlay(cx)));
    assert_eq!(
        state_revision(cx, &view),
        revision,
        "failed locked delete does not bump revision"
    );
    cx.simulate_keystrokes("delete");
    draw(cx);
    assert_eq!(
        overlays(cx, &view).len(),
        1,
        "Delete key does not remove a locked overlay"
    );

    assert!(view.update(cx, |view, cx| view.set_overlay_visible(id, false, cx)));
    draw(cx);
    assert_eq!(
        selected(cx, &view),
        None,
        "hiding selected overlay clears selection"
    );
    assert!(handle_rects(cx, &view).is_empty());
    let hit_hidden = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.overlay_hit_at(klinegp_core::Point {
                x: handle_x,
                y: handle_y,
            })
        })
    });
    assert!(hit_hidden.is_none(), "hidden overlays do not hit");
    assert!(view.update(cx, |view, cx| view.set_overlay_visible(id, true, cx)));
    draw(cx);
    assert_eq!(
        selected(cx, &view),
        None,
        "re-showing does not silently select"
    );

    click_chart_point(cx, &view, midpoint.0, midpoint.1);
    draw(cx);
    assert_eq!(
        selected(cx, &view),
        Some(id),
        "body of a visible overlay is selectable"
    );
    assert!(view.update(cx, |view, cx| view.set_overlay_locked(id, false, cx)));
    cx.simulate_keystrokes("delete");
    draw(cx);
    assert!(
        overlays(cx, &view).is_empty(),
        "Delete removes unlocked selected overlay"
    );
    assert_eq!(selected(cx, &view), None);
}

#[gpui::test]
fn escape_and_tool_switch_cancel_drafts_and_escape_restores_a_drag(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(120),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let plot = solved(cx, &view).panes[0].plot;
    let p1 = (
        plot.left() + plot.width * 0.25,
        plot.top() + plot.height * 0.3,
    );
    let p2 = (
        plot.left() + plot.width * 0.72,
        plot.top() + plot.height * 0.68,
    );

    view.update(cx, |view, cx| {
        assert!(view.set_overlay_tool(Some(OverlayKind::TrendLine), cx));
    });
    draw(cx);
    click_chart_point(cx, &view, p1.0, p1.1);
    assert_eq!(overlays(cx, &view).len(), 1);
    assert!(matches!(
        interaction(cx, &view),
        Interaction::DrawingOverlay { .. }
    ));
    cx.simulate_keystrokes("escape");
    draw(cx);
    assert!(overlays(cx, &view).is_empty(), "Escape removes the draft");
    assert_eq!(selected(cx, &view), None);
    assert_eq!(interaction(cx, &view), Interaction::Idle);

    view.update(cx, |view, cx| {
        assert!(view.set_overlay_tool(Some(OverlayKind::Rect), cx));
    });
    draw(cx);
    click_chart_point(cx, &view, p1.0, p1.1);
    assert_eq!(overlays(cx, &view).len(), 1);
    assert!(matches!(
        interaction(cx, &view),
        Interaction::DrawingOverlay { .. }
    ));
    assert!(view.update(cx, |view, cx| {
        view.set_overlay_tool(Some(OverlayKind::TrendLine), cx)
    }));
    draw(cx);
    assert!(
        overlays(cx, &view).is_empty(),
        "switching tool deletes the draft"
    );
    assert_eq!(active_tool(cx, &view), Some(OverlayKind::TrendLine));
    assert_eq!(selected(cx, &view), None);
    assert_eq!(interaction(cx, &view), Interaction::Idle);
    view.update(cx, |view, cx| {
        assert!(view.set_overlay_tool(None, cx));
    });

    let id = create_trend_overlay(cx, &view, p1, p2);
    let anchors_before = overlays(cx, &view)[0].anchors.clone();
    let handles = handle_rects(cx, &view);
    let (hx, hy) = handle_center(handles[0].rect);
    let start = window_point(cx, &view, hx, hy);
    cx.simulate_mouse_move(start, None, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert!(matches!(
        interaction(cx, &view),
        Interaction::DraggingOverlay { id: drag_id, anchor: Some(0) } if drag_id == id
    ));
    let target = window_point(cx, &view, hx + 60.0, hy + 40.0);
    cx.simulate_mouse_move(target, Some(MouseButton::Left), Modifiers::none());
    draw(cx);
    assert_ne!(overlays(cx, &view)[0].anchors[0], anchors_before[0]);
    cx.simulate_keystrokes("escape");
    draw(cx);
    assert_eq!(
        overlays(cx, &view)[0].anchors,
        anchors_before,
        "ESC restores dragged anchors"
    );
    assert_eq!(interaction(cx, &view), Interaction::Idle);
    assert!(!cx.update(|window, _| window.captured_hitbox().is_some()));
    cx.simulate_mouse_up(target, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(overlays(cx, &view)[0].anchors, anchors_before);

    // Right click also cancels an in-flight draft.
    view.update(cx, |view, cx| {
        assert!(view.set_overlay_tool(Some(OverlayKind::TrendLine), cx));
    });
    draw(cx);
    click_chart_point(cx, &view, p1.0, p1.1);
    assert!(matches!(
        interaction(cx, &view),
        Interaction::DrawingOverlay { .. }
    ));
    let at = window_point(cx, &view, p2.0, p2.1);
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
    draw(cx);
    assert_eq!(
        overlays(cx, &view).len(),
        1,
        "only the previously created overlay remains"
    );
    assert_eq!(interaction(cx, &view), Interaction::Idle);
}

#[gpui::test]
fn overlay_hit_has_priority_over_legend_toggle(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(300), ChartConfig::default(), Theme::dark(), cx)
    });
    draw(cx);
    let hits = legend_hits(cx, &view);
    let ma20 = IndicatorId(0);
    let hit = toggle_hit(&hits, ma20, 0);
    let legend_point = (hit.left() + hit.width / 2.0, hit.top() + hit.height / 2.0);
    let plot = solved(cx, &view).panes[0].plot;
    assert!(legend_point.0 >= plot.left() && legend_point.0 <= plot.right());
    assert!(legend_point.1 >= plot.top() && legend_point.1 <= plot.bottom());
    let visible_before =
        cx.update(|_, cx| view.read_with(cx, |view, _| view.indicators().is_visible(ma20, 0)));
    assert!(visible_before);

    view.update(cx, |view, cx| {
        assert!(view.set_overlay_tool(Some(OverlayKind::HorizontalLine), cx));
    });
    draw(cx);
    click_chart_point(cx, &view, legend_point.0, legend_point.1);
    draw(cx);
    assert_eq!(
        overlays(cx, &view).len(),
        1,
        "active tool creates over the legend"
    );
    let id = overlays(cx, &view)[0].id;
    assert_eq!(overlays(cx, &view)[0].kind, OverlayKind::HorizontalLine);
    assert!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.indicators().is_visible(ma20, 0))),
        "legend toggle must not fire when overlay wins"
    );

    let current = overlays(cx, &view);
    view.update(cx, |view, cx| view.replace_overlays(current, cx))
        .expect("valid replace");
    draw(cx);
    assert_eq!(
        selected(cx, &view),
        None,
        "replace clears selection so body hit is tested"
    );
    click_chart_point(cx, &view, legend_point.0, legend_point.1);
    draw(cx);
    assert_eq!(selected(cx, &view), Some(id), "clicking line selects it");
    assert!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.indicators().is_visible(ma20, 0))),
        "body hit still takes priority over legend"
    );
    assert!(cx.update(|_, cx| view.read_with(cx, |view, _| view.param_dialog().is_none())));

    assert!(view.update(cx, |view, cx| view.clear_overlays(cx)));
    draw(cx);
    click_chart_point(cx, &view, legend_point.0, legend_point.1);
    draw(cx);
    assert!(
        !cx.update(|_, cx| view.read_with(cx, |view, _| view.indicators().is_visible(ma20, 0))),
        "the same point still reaches the legend once no overlay is present"
    );
}

#[gpui::test]
fn overlay_hit_has_priority_over_divider_drag(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(300), ChartConfig::default(), Theme::dark(), cx)
    });
    draw(cx);
    let before = solved(cx, &view);
    let plot = before.panes[0].plot;
    let boundary = (before.panes[0].outer.bottom() + before.panes[1].outer.top()) / 2.0;
    let y = boundary - 2.0;
    let point = klinegp_core::Point {
        x: plot.left() + plot.width * 0.5,
        y,
    };
    assert!(y >= plot.top() && y <= plot.bottom());
    assert_eq!(
        divider_at(&before, point),
        Some(0),
        "point is also in divider band"
    );
    let ratios_before: Vec<f64> = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.layout()
                .panes
                .iter()
                .map(|pane| pane.height_ratio)
                .collect()
        })
    });

    view.update(cx, |view, cx| {
        assert!(view.set_overlay_tool(Some(OverlayKind::HorizontalLine), cx));
    });
    draw(cx);
    click_chart_point(cx, &view, point.x, point.y);
    draw(cx);
    assert_eq!(overlays(cx, &view).len(), 1);
    let id = overlays(cx, &view)[0].id;
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.resizing_divider())),
        None
    );
    let ratios_after_create = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.layout()
                .panes
                .iter()
                .map(|pane| pane.height_ratio)
                .collect::<Vec<_>>()
        })
    });
    assert_eq!(ratios_after_create, ratios_before);
    let current = overlays(cx, &view);
    view.update(cx, |view, cx| view.replace_overlays(current, cx))
        .expect("valid replace");
    draw(cx);
    assert_eq!(selected(cx, &view), None);

    let at = window_point(cx, &view, point.x, point.y);
    cx.simulate_mouse_move(at, None, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.resizing_divider())),
        None,
        "overlay body wins over divider band"
    );
    assert!(matches!(
        interaction(cx, &view),
        Interaction::DraggingOverlay { id: drag_id, anchor: None } if drag_id == id
    ));
    assert_eq!(selected(cx, &view), Some(id));
    assert!(cx.update(|window, _| window.captured_hitbox().is_some()));
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(interaction(cx, &view), Interaction::Idle);
    let ratios_after_hit = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.layout()
                .panes
                .iter()
                .map(|pane| pane.height_ratio)
                .collect::<Vec<_>>()
        })
    });
    assert_eq!(ratios_after_hit, ratios_before);

    assert!(view.update(cx, |view, cx| view.clear_overlays(cx)));
    draw(cx);
    cx.simulate_mouse_move(at, None, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.resizing_divider())),
        Some(0),
        "without an overlay the same point starts divider resizing"
    );
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    draw(cx);
}

#[gpui::test]
fn theme_switch_keeps_entity_anchors_and_updates_scene_cache_on_overlay_changes(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(120),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let baseline = frame_stats(cx, &view);
    let baseline_total = painted_total(&baseline);
    let baseline_revision = state_revision(cx, &view);
    let entity_id = view.entity_id();
    let weak = view.downgrade();
    let plot = solved(cx, &view).panes[0].plot;
    let id = create_trend_overlay(
        cx,
        &view,
        (
            plot.left() + plot.width * 0.25,
            plot.top() + plot.height * 0.3,
        ),
        (
            plot.left() + plot.width * 0.7,
            plot.top() + plot.height * 0.68,
        ),
    );
    draw(cx);
    let with_overlay = frame_stats(cx, &view);
    let with_overlay_total = painted_total(&with_overlay);
    assert!(
        with_overlay_total > baseline_total,
        "overlay primitives must enter the scene: {baseline_total} -> {with_overlay_total}"
    );
    assert!(state_revision(cx, &view) > baseline_revision);
    let overlays_before = overlays(cx, &view);
    let anchors_before = overlays_before[0].anchors.clone();
    let centers_before: Vec<(f64, f64)> = handle_rects(cx, &view)
        .iter()
        .map(|handle| handle_center(handle.rect))
        .collect();
    let frame_before_theme = with_overlay.frame_index;
    let revision_before_theme = state_revision(cx, &view);

    view.update(cx, |view, cx| view.set_theme(Theme::light(), cx));
    assert_eq!(
        view.entity_id(),
        entity_id,
        "set_theme must not rebuild the view entity"
    );
    assert!(weak.upgrade().is_some());
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.theme().clone())),
        Theme::light()
    );
    assert_eq!(overlays(cx, &view), overlays_before);
    assert_eq!(selected(cx, &view), Some(id));
    assert_eq!(state_revision(cx, &view), revision_before_theme);
    draw(cx);
    let after_theme = frame_stats(cx, &view);
    assert!(after_theme.frame_index > frame_before_theme);
    assert!(
        painted_total(&after_theme) > baseline_total,
        "overlay still renders after theme switch"
    );
    assert_eq!(overlays(cx, &view)[0].anchors, anchors_before);
    assert_eq!(selected(cx, &view), Some(id));
    let centers_after: Vec<(f64, f64)> = handle_rects(cx, &view)
        .iter()
        .map(|handle| handle_center(handle.rect))
        .collect();
    for (after, before) in centers_after.iter().zip(centers_before.iter()) {
        assert!((after.0 - before.0).abs() < 1e-6);
        assert!((after.1 - before.1).abs() < 1e-6);
    }

    assert!(view.update(cx, |view, cx| view.set_overlay_visible(id, false, cx)));
    draw(cx);
    let hidden = frame_stats(cx, &view);
    assert!(
        painted_total(&hidden) < with_overlay_total,
        "state revision must invalidate the cached overlay scene"
    );
    assert_eq!(selected(cx, &view), None);
    assert!(state_revision(cx, &view) > revision_before_theme);
}

#[gpui::test]
fn pan_and_zoom_keep_time_anchors_and_reproject_handles(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(300),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let plot = solved(cx, &view).panes[0].plot;
    let id = create_trend_overlay(
        cx,
        &view,
        (
            plot.left() + plot.width * 0.25,
            plot.top() + plot.height * 0.3,
        ),
        (
            plot.left() + plot.width * 0.7,
            plot.top() + plot.height * 0.65,
        ),
    );
    let anchors = overlays(cx, &view)[0].anchors.clone();
    let initial_vp = viewport(cx, &view);
    let initial_centers: Vec<(f64, f64)> = handle_rects(cx, &view)
        .iter()
        .map(|handle| handle_center(handle.rect))
        .collect();

    let panned = Viewport {
        right: initial_vp.right - 12.0,
        ..initial_vp
    };
    view.update(cx, |view, cx| view.set_viewport(panned, cx));
    draw(cx);
    let auto_after_pan =
        cx.update(|_, cx| view.read_with(cx, |view, _| view.state().auto_follow()));
    assert!(
        !auto_after_pan,
        "panned state must clear auto-follow; initial={initial_vp:?} after={:?}",
        viewport(cx, &view)
    );
    assert_eq!(overlays(cx, &view)[0].anchors, anchors);
    let after_pan_vp = viewport(cx, &view);
    let after_pan_plot = solved(cx, &view).panes[0].plot;
    let after_pan_centers: Vec<(f64, f64)> = handle_rects(cx, &view)
        .iter()
        .map(|handle| handle_center(handle.rect))
        .collect();
    let (series, _) =
        cx.update(|_, cx| view.read_with(cx, |view, _| (view.series().clone(), view.viewport())));
    for (i, anchor) in anchors.iter().enumerate() {
        let index = series
            .time_to_float_index(anchor.time_ms)
            .expect("anchor maps to time");
        let expected_x = index_to_x(&after_pan_vp, index, after_pan_plot);
        assert!((after_pan_centers[i].0 - expected_x).abs() < 1e-6);
        let hit = cx.update(|_, cx| {
            view.read_with(cx, |view, _| {
                view.overlay_hit_at(klinegp_core::Point {
                    x: after_pan_centers[i].0,
                    y: after_pan_centers[i].1,
                })
            })
        });
        assert_eq!(
            hit.expect("panned handle is hittable").part,
            OverlayPart::Handle(i)
        );
    }
    assert!(
        after_pan_centers
            .iter()
            .zip(initial_centers.iter())
            .any(|(after, before)| (after.0 - before.0).abs() > 1.0),
        "panning changes projected x"
    );

    let zoomed = Viewport {
        bar_width: after_pan_vp.bar_width * 1.4,
        ..after_pan_vp
    };
    view.update(cx, |view, cx| view.set_viewport(zoomed, cx));
    draw(cx);
    assert_eq!(overlays(cx, &view)[0].anchors, anchors);
    let after_zoom_vp = viewport(cx, &view);
    let after_zoom_plot = solved(cx, &view).panes[0].plot;
    let after_zoom_centers: Vec<(f64, f64)> = handle_rects(cx, &view)
        .iter()
        .map(|handle| handle_center(handle.rect))
        .collect();
    for (i, anchor) in anchors.iter().enumerate() {
        let index = series
            .time_to_float_index(anchor.time_ms)
            .expect("anchor maps to time");
        let expected_x = index_to_x(&after_zoom_vp, index, after_zoom_plot);
        assert!((after_zoom_centers[i].0 - expected_x).abs() < 1e-6);
        let hit = cx.update(|_, cx| {
            view.read_with(cx, |view, _| {
                view.overlay_hit_at(klinegp_core::Point {
                    x: after_zoom_centers[i].0,
                    y: after_zoom_centers[i].1,
                })
            })
        });
        assert_eq!(
            hit.expect("zoomed handle is hittable").part,
            OverlayPart::Handle(i)
        );
    }
    assert!(
        after_zoom_centers
            .iter()
            .zip(after_pan_centers.iter())
            .any(|(after, before)| (after.0 - before.0).abs() > 1.0),
        "zoom changes projected x"
    );
    assert_eq!(selected(cx, &view), Some(id));
}

#[gpui::test]
fn resizing_pane_keeps_time_anchor_and_reprojects_handles(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(300), ChartConfig::default(), Theme::dark(), cx)
    });
    draw(cx);
    let before = solved(cx, &view);
    let plot = before.panes[0].plot;
    let id = create_trend_overlay(
        cx,
        &view,
        (
            plot.left() + plot.width * 0.25,
            plot.top() + plot.height * 0.35,
        ),
        (
            plot.left() + plot.width * 0.7,
            plot.top() + plot.height * 0.68,
        ),
    );
    let anchors = overlays(cx, &view)[0].anchors.clone();
    let old_centers: Vec<(f64, f64)> = handle_rects(cx, &view)
        .iter()
        .map(|handle| handle_center(handle.rect))
        .collect();
    let before_solved = solved(cx, &view);
    let plot_before = before_solved.panes[0].plot;
    let vp_before = viewport(cx, &view);
    let boundary =
        (before_solved.panes[0].outer.bottom() + before_solved.panes[1].outer.top()) / 2.0;
    let x = plot_before.left() + plot_before.width * 0.5;

    let start = screen_point(x, boundary);
    cx.simulate_mouse_move(start, None, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.resizing_divider())),
        Some(0)
    );
    let lower = screen_point(x, boundary + 30.0);
    cx.simulate_mouse_move(lower, Some(MouseButton::Left), Modifiers::none());
    draw(cx);
    cx.simulate_mouse_up(lower, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.resizing_divider())),
        None
    );

    let after_solved = solved(cx, &view);
    let plot_after = after_solved.panes[0].plot;
    assert!(
        (plot_after.height - plot_before.height).abs() > 10.0,
        "pane actually resized"
    );
    assert_eq!(
        overlays(cx, &view)[0].anchors,
        anchors,
        "pane resize must not modify overlay data"
    );
    assert_eq!(selected(cx, &view), Some(id));
    let after_centers: Vec<(f64, f64)> = handle_rects(cx, &view)
        .iter()
        .map(|handle| handle_center(handle.rect))
        .collect();
    assert_eq!(after_centers.len(), anchors.len());
    let (series, _) =
        cx.update(|_, cx| view.read_with(cx, |view, _| (view.series().clone(), view.viewport())));
    assert_eq!(viewport(cx, &view), vp_before);
    for (i, anchor) in anchors.iter().enumerate() {
        let index = series
            .time_to_float_index(anchor.time_ms)
            .expect("anchor maps to time");
        let expected_x = index_to_x(&vp_before, index, plot_after);
        assert!((after_centers[i].0 - expected_x).abs() < 1e-6);
        assert!(
            (after_centers[i].0 - old_centers[i].0).abs() < 1e-6,
            "x is height independent"
        );
        let hit = cx.update(|_, cx| {
            view.read_with(cx, |view, _| {
                view.overlay_hit_at(klinegp_core::Point {
                    x: after_centers[i].0,
                    y: after_centers[i].1,
                })
            })
        });
        assert_eq!(
            hit.expect("handle works with the resized price scale").part,
            OverlayPart::Handle(i)
        );
    }
    assert!(
        after_centers
            .iter()
            .zip(old_centers.iter())
            .any(|(after, before)| (after.1 - before.1).abs() > 0.5),
        "resize remaps price anchors to new plot height"
    );
}

#[gpui::test]
fn older_page_prepend_keeps_overlay_time_anchors_and_screen_x(cx: &mut TestAppContext) {
    let page_size = 100;
    let mut config = ChartConfig::single_pane();
    config.load_page_size = page_size;
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            Series::new(symbol(), Period::Min1),
            config,
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    load_latest_with_pending(
        cx,
        &view,
        Period::Min1,
        page_size,
        bars_stepped(BASE_TS, 100, STEP),
        true,
    );
    let plot = solved(cx, &view).panes[0].plot;
    let id = create_trend_overlay(
        cx,
        &view,
        (
            plot.left() + plot.width * 0.24,
            plot.top() + plot.height * 0.3,
        ),
        (
            plot.left() + plot.width * 0.68,
            plot.top() + plot.height * 0.64,
        ),
    );
    let before_anchors = overlays(cx, &view)[0].anchors.clone();
    let before_vp = viewport(cx, &view);
    let before_centers: Vec<(f64, f64)> = handle_rects(cx, &view)
        .iter()
        .map(|handle| handle_center(handle.rect))
        .collect();
    let epoch_before = cx.update(|_, cx| view.read_with(cx, |view, _| view.series().epoch()));
    let oldest = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.series().get(0).expect("loaded first bar").ts
        })
    });
    assert!(view.update(cx, |view, cx| view.load_older(cx)));
    let generation = cx.update(|_, cx| view.read_with(cx, |view, _| view.loader_generation()));
    let ticket = RequestTicket {
        generation,
        kind: LoadKind::Older,
        request: LoadRequest {
            symbol: symbol(),
            period: Period::Min1,
            before_ts: Some(oldest),
            limit: page_size,
        },
    };
    let applied = view.update(cx, |view, cx| {
        view.apply_load_result(
            &ticket,
            Ok(LoadResponse {
                turnover: None,
                bars: bars_stepped(BASE_TS - 25 * STEP, 30, STEP),
                has_more_older: true,
            }),
            cx,
        )
    });
    assert_eq!(
        applied,
        LoadApply::Prepended {
            count: 25,
            has_more_older: true
        }
    );
    let vp_after = viewport(cx, &view);
    assert!(
        (vp_after.right - (before_vp.right + 25.0)).abs() < 1e-9,
        "prepend shifts right index"
    );
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.series().epoch())),
        epoch_before + 1
    );
    draw(cx);
    assert_eq!(overlays(cx, &view)[0].id, id);
    assert_eq!(
        overlays(cx, &view)[0].anchors,
        before_anchors,
        "stored time/price anchors do not change"
    );
    assert_eq!(selected(cx, &view), Some(id));
    let after_centers: Vec<(f64, f64)> = handle_rects(cx, &view)
        .iter()
        .map(|handle| handle_center(handle.rect))
        .collect();
    assert_eq!(after_centers.len(), 2);
    let after_plot = solved(cx, &view).panes[0].plot;
    let series = cx.update(|_, cx| view.read_with(cx, |view, _| view.series().clone()));
    for (i, anchor) in before_anchors.iter().enumerate() {
        let index = series
            .time_to_float_index(anchor.time_ms)
            .expect("anchor maps on prepended series");
        let expected_x = index_to_x(&vp_after, index, after_plot);
        assert!((after_centers[i].0 - expected_x).abs() < 1e-6);
        assert!(
            (after_centers[i].0 - before_centers[i].0).abs() < 1e-6,
            "same timestamp keeps the same screen x after prepend"
        );
    }
}

#[gpui::test]
fn switch_period_projects_anchors_by_time_not_stored_index(cx: &mut TestAppContext) {
    let page_size = 100;
    let mut config = ChartConfig::single_pane();
    config.load_page_size = page_size;
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            Series::new(symbol(), Period::Min1),
            config,
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    load_latest_with_pending(
        cx,
        &view,
        Period::Min1,
        page_size,
        bars_stepped(BASE_TS, 100, STEP),
        false,
    );
    let plot = solved(cx, &view).panes[0].plot;
    let id = create_trend_overlay(
        cx,
        &view,
        (
            plot.left() + plot.width * 0.24,
            plot.top() + plot.height * 0.3,
        ),
        (
            plot.left() + plot.width * 0.68,
            plot.top() + plot.height * 0.64,
        ),
    );
    let before_anchors = overlays(cx, &view)[0].anchors.clone();
    let old_series = cx.update(|_, cx| view.read_with(cx, |view, _| view.series().clone()));
    let old_index = old_series
        .time_to_float_index(before_anchors[0].time_ms)
        .expect("anchor maps on Min1 series");
    let old_x = handle_rects(cx, &view)[0].rect.left() + 9.0;

    assert!(view.update(cx, |view, cx| view.switch_period(Period::Min5, cx)));
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.series().period())),
        Period::Min5
    );
    assert!(cx.update(|_, cx| view.read_with(cx, |view, _| view.series().is_empty())));
    assert_eq!(overlays(cx, &view)[0].anchors, before_anchors);
    assert_eq!(
        selected(cx, &view),
        Some(id),
        "switch period keeps selection"
    );
    let generation = cx.update(|_, cx| view.read_with(cx, |view, _| view.loader_generation()));
    let ticket = latest_ticket(generation, Period::Min5, page_size);
    let applied = view.update(cx, |view, cx| {
        view.apply_load_result(
            &ticket,
            Ok(LoadResponse {
                turnover: None,
                bars: bars_stepped(BASE_TS, 80, 5 * STEP),
                has_more_older: false,
            }),
            cx,
        )
    });
    assert!(matches!(applied, LoadApply::Replaced { .. }), "{applied:?}");
    draw(cx);
    assert_eq!(
        overlays(cx, &view)[0].anchors,
        before_anchors,
        "period switch keeps raw time anchors"
    );
    assert_eq!(selected(cx, &view), Some(id));
    let new_series = cx.update(|_, cx| view.read_with(cx, |view, _| view.series().clone()));
    assert_eq!(new_series.period(), Period::Min5);
    let new_index = new_series
        .time_to_float_index(before_anchors[0].time_ms)
        .expect("anchor maps on Min5 series");
    assert!(
        (old_index - new_index).abs() > 1.0,
        "same timestamp maps onto a different bar index"
    );
    let after_vp = viewport(cx, &view);
    let after_plot = solved(cx, &view).panes[0].plot;
    let after_centers: Vec<(f64, f64)> = handle_rects(cx, &view)
        .iter()
        .map(|handle| handle_center(handle.rect))
        .collect();
    assert_eq!(after_centers.len(), 2);
    for (i, anchor) in before_anchors.iter().enumerate() {
        let index = new_series
            .time_to_float_index(anchor.time_ms)
            .expect("time maps after switch");
        let expected_x = index_to_x(&after_vp, index, after_plot);
        assert!((after_centers[i].0 - expected_x).abs() < 1e-6);
        if i == 0 {
            assert!(
                (after_centers[i].0 - old_x).abs() > 0.5,
                "new time axis moves the projection"
            );
        }
    }
}

#[gpui::test]
fn replace_overlays_roundtrips_json_and_rejects_invalid_lists_atomically(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(120),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let first = Overlay::new(
        OverlayId(7),
        OverlayKind::TrendLine,
        [
            DataPoint {
                time_ms: BASE_TS as f64 + 20.0 * STEP as f64,
                price: 101.0,
            },
            DataPoint {
                time_ms: BASE_TS as f64 + 70.0 * STEP as f64,
                price: 103.0,
            },
        ],
    )
    .expect("valid trend");
    let second = Overlay::new(
        OverlayId(9),
        OverlayKind::HorizontalLine,
        [DataPoint {
            time_ms: BASE_TS as f64 + 40.0 * STEP as f64,
            price: 102.0,
        }],
    )
    .expect("valid horizontal line");
    let source = vec![first.clone(), second.clone()];
    let json = serde_json::to_string(&source).expect("serialize overlays");
    let roundtrip: Vec<Overlay> = serde_json::from_str(&json).expect("deserialize overlays");
    assert_eq!(roundtrip, source);

    view.update(cx, |view, cx| view.replace_overlays(roundtrip.clone(), cx))
        .expect("valid replace");
    assert_eq!(overlays(cx, &view), roundtrip);
    assert_eq!(selected(cx, &view), None, "replace clears selection");
    assert_eq!(active_tool(cx, &view), None, "replace clears active tool");
    assert_eq!(
        serde_json::to_string(&overlays(cx, &view)).expect("serialize view overlays"),
        json,
        "view getter serializes to the same JSON"
    );

    assert!(view.update(cx, |view, cx| {
        view.set_overlay_tool(Some(OverlayKind::Rect), cx)
    }));
    assert!(view.update(cx, |view, cx| view.select_overlay(OverlayId(7), cx)));
    let before_error = overlays(cx, &view);
    let revision_before = state_revision(cx, &view);
    let mut duplicate = roundtrip.clone();
    duplicate.push(first.clone());
    let error = view.update(cx, |view, cx| view.replace_overlays(duplicate, cx));
    assert!(error.is_err(), "duplicate ids rejected");
    assert_eq!(
        overlays(cx, &view),
        before_error,
        "failed duplicate replace keeps state"
    );
    assert_eq!(state_revision(cx, &view), revision_before);

    let mut invalid = first.clone();
    invalid.anchors.clear();
    let error: Result<(), OverlayError> = view.update(cx, |view, cx| {
        view.replace_overlays(vec![second.clone(), invalid], cx)
    });
    assert!(error.is_err(), "wrong anchor count rejected");
    assert_eq!(
        overlays(cx, &view),
        before_error,
        "failed validation keeps state"
    );
    assert_eq!(state_revision(cx, &view), revision_before);
    assert_eq!(
        selected(cx, &view),
        Some(OverlayId(7)),
        "failed replace keeps selection"
    );
    assert_eq!(
        active_tool(cx, &view),
        Some(OverlayKind::Rect),
        "failed replace keeps tool"
    );

    view.update(cx, |view, cx| {
        view.replace_overlays(vec![second.clone()], cx)
    })
    .expect("valid smaller replace");
    assert_eq!(overlays(cx, &view), vec![second]);
    assert_eq!(selected(cx, &view), None);
    assert_eq!(active_tool(cx, &view), None);
}
