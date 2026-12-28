#![cfg(feature = "gpui-test-support")]
//! P54 画笔输入：触摸拖动经 GPUI 手势认领后按鼠标路径绘制并提交；触摸轻点与鼠标单击
//! 都不消耗已激活的画笔工具；无 Overlay 交互时保持原有滚动路径；已有多锚点工具仍可用
//! 触摸拖拽加轻点完成；画笔按下建立草稿与绘制期间保持分组高亮并隐藏样式面板，
//! 避免单击时“颜色面板一闪而过”。

use gpui::{
    Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, TouchEvent, TouchId, TouchPhase,
    VisualTestContext, point, px,
};
use klinegp_core::input::Interaction;
use klinegp_core::{Bar, Overlay, OverlayKind, Period, Series, SymbolId, Theme};
use klinegp_gpui::{
    ChartConfig, KLineChartView, OverlayGroupedToolbarEntry, OverlayGroupedToolbarLayout,
    OverlayToolGroup, OverlayToolbarAction,
};

const SYMBOL: &str = "P54-TOUCH";
const BASE_TS: i64 = 1_704_067_200_000;
const STEP: i64 = 60_000;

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

fn window_point(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    x: f64,
    y: f64,
) -> Point<Pixels> {
    let origin_y = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.overlay_grouped_toolbar_layout()
                .map(|layout| layout.rect.bottom())
                .or_else(|| {
                    view.overlay_toolbar_layout()
                        .map(|layout| layout.rect.bottom())
                })
                .unwrap_or(0.0)
        })
    });
    point(px(x as f32), px((origin_y + y) as f32))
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

fn selected(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
) -> Option<klinegp_core::OverlayId> {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.selected_overlay()))
}

fn active_tool(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Option<OverlayKind> {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.active_overlay_tool()))
}

fn style_editor_visible(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> bool {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.overlay_style_editor_layout().is_some()))
}

fn grouped_layout(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
) -> OverlayGroupedToolbarLayout {
    cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.overlay_grouped_toolbar_layout()
                .expect("grouped toolbar layout after draw")
        })
    })
}

fn grouped_entry_active(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    entry: OverlayGroupedToolbarEntry,
) -> bool {
    grouped_layout(cx, view)
        .button(entry)
        .is_some_and(|button| button.active)
}

fn touch_event(cx: &mut VisualTestContext, phase: TouchPhase, at: Point<Pixels>) {
    cx.simulate_event(TouchEvent {
        id: TouchId(1),
        phase,
        position: at,
        predicted_position: None,
        force: None,
    });
    draw(cx);
}

fn touch_tap(cx: &mut VisualTestContext, at: Point<Pixels>) {
    touch_event(cx, TouchPhase::Started, at);
    touch_event(cx, TouchPhase::Ended, at);
}

fn touch_drag(cx: &mut VisualTestContext, points: &[Point<Pixels>]) {
    let (first, rest) = points.split_first().expect("drag needs at least one point");
    touch_event(cx, TouchPhase::Started, *first);
    for at in rest {
        touch_event(cx, TouchPhase::Moved, *at);
    }
    touch_event(
        cx,
        TouchPhase::Ended,
        *points.last().expect("drag end point"),
    );
}

fn plot_window_point(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    fx: f64,
    fy: f64,
) -> Point<Pixels> {
    let plot = solved(cx, view).panes[0].plot;
    window_point(
        cx,
        view,
        plot.left() + plot.width * fx,
        plot.top() + plot.height * fy,
    )
}

#[gpui::test]
fn touch_drag_draws_and_commits_one_brush_overlay(cx: &mut TestAppContext) {
    let config = ChartConfig {
        overlay_toolbar: true,
        overlay_style_editor: true,
        ..ChartConfig::single_pane()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(160), config, Theme::dark(), cx)
    });
    draw(cx);
    assert!(view.update(cx, |view, cx| {
        view.set_overlay_tool(Some(OverlayKind::Brush), cx)
    }));
    draw(cx);
    let samples = [
        (0.14, 0.56),
        (0.22, 0.42),
        (0.30, 0.62),
        (0.38, 0.34),
        (0.46, 0.58),
        (0.54, 0.44),
    ];
    let points: Vec<Point<Pixels>> = samples
        .iter()
        .map(|(fx, fy)| plot_window_point(cx, &view, *fx, *fy))
        .collect();

    touch_event(cx, TouchPhase::Started, points[0]);
    assert!(
        overlays(cx, &view).is_empty(),
        "starting a touch does not create a draft before the drag threshold"
    );
    assert_eq!(active_tool(cx, &view), Some(OverlayKind::Brush));
    for at in &points[1..] {
        touch_event(cx, TouchPhase::Moved, *at);
    }
    let draft = overlays(cx, &view);
    assert_eq!(draft.len(), 1, "one finger drag creates one brush draft");
    let id = draft[0].id;
    assert_eq!(draft[0].kind, OverlayKind::Brush);
    assert!(draft[0].anchors.len() >= 2, "drag samples are appended");
    assert_eq!(
        active_tool(cx, &view),
        None,
        "brush is consumed only once drawing actually starts"
    );
    assert!(matches!(
        interaction(cx, &view),
        Interaction::DrawingOverlay { id: draft_id, .. } if draft_id == id
    ));
    assert!(
        !style_editor_visible(cx, &view),
        "brush draft must not flash the style editor before the stroke commits"
    );

    touch_event(cx, TouchPhase::Ended, *points.last().unwrap());
    let finished = overlays(cx, &view);
    assert_eq!(finished.len(), 1);
    assert_eq!(finished[0].id, id);
    assert_eq!(finished[0].kind, OverlayKind::Brush);
    assert!(
        finished[0].anchors.len() >= 4,
        "touch drag commits all samples into one stroke"
    );
    assert_eq!(selected(cx, &view), Some(id));
    assert_eq!(active_tool(cx, &view), None);
    assert_eq!(interaction(cx, &view), Interaction::Idle);
    assert!(
        style_editor_visible(cx, &view),
        "committed brush selection shows the style editor"
    );

    // 轻点已提交的画笔本体（无活动工具）仍可选中对象，不改动锚点。
    view.update(cx, |view, cx| view.replace_overlays(finished.clone(), cx))
        .expect("replace overlays");
    draw(cx);
    assert_eq!(selected(cx, &view), None);
    let body = plot_window_point(
        cx,
        &view,
        (samples[0].0 + samples[1].0) / 2.0,
        (samples[0].1 + samples[1].1) / 2.0,
    );
    touch_tap(cx, body);
    assert_eq!(
        selected(cx, &view),
        Some(id),
        "tap on an existing overlay keeps selection semantics"
    );
    assert_eq!(overlays(cx, &view), finished);
    assert_eq!(interaction(cx, &view), Interaction::Idle);

    // 无活动工具时的触摸拖动不绘制也不删除已有对象。
    let before = overlays(cx, &view);
    let drag = vec![
        plot_window_point(cx, &view, 0.70, 0.70),
        plot_window_point(cx, &view, 0.78, 0.55),
        plot_window_point(cx, &view, 0.84, 0.45),
    ];
    touch_drag(cx, &drag);
    assert_eq!(overlays(cx, &view), before);
    assert_eq!(active_tool(cx, &view), None);
}

#[gpui::test]
fn touch_tap_with_armed_brush_keeps_tool_and_creates_no_draft(cx: &mut TestAppContext) {
    let config = ChartConfig {
        overlay_toolbar: true,
        ..ChartConfig::single_pane()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(160), config, Theme::dark(), cx)
    });
    draw(cx);
    assert!(view.update(cx, |view, cx| {
        view.set_overlay_tool(Some(OverlayKind::Brush), cx)
    }));
    draw(cx);

    let at = plot_window_point(cx, &view, 0.50, 0.50);
    touch_tap(cx, at);
    assert!(
        overlays(cx, &view).is_empty(),
        "a tap must not leave a one-anchor brush draft"
    );
    assert_eq!(
        active_tool(cx, &view),
        Some(OverlayKind::Brush),
        "a tap must not consume the armed brush tool"
    );
    assert!(!matches!(
        interaction(cx, &view),
        Interaction::DrawingOverlay { .. } | Interaction::DraggingOverlay { .. }
    ));

    // 阈值内的抖动仍按轻点处理。
    let near = plot_window_point(cx, &view, 0.50, 0.50);
    let jitter = point(near.x + px(5.0), near.y + px(5.0));
    touch_event(cx, TouchPhase::Started, near);
    touch_event(cx, TouchPhase::Moved, jitter);
    touch_event(cx, TouchPhase::Ended, jitter);
    assert!(overlays(cx, &view).is_empty());
    assert_eq!(active_tool(cx, &view), Some(OverlayKind::Brush));

    // 轻点之后画笔仍可使用：一次触摸拖动画出并提交笔迹。
    let drag = vec![
        plot_window_point(cx, &view, 0.30, 0.58),
        plot_window_point(cx, &view, 0.40, 0.42),
        plot_window_point(cx, &view, 0.50, 0.60),
        plot_window_point(cx, &view, 0.60, 0.40),
    ];
    touch_drag(cx, &drag);
    let finished = overlays(cx, &view);
    assert_eq!(finished.len(), 1);
    assert_eq!(finished[0].kind, OverlayKind::Brush);
    assert!(finished[0].anchors.len() >= 3);
    assert_eq!(active_tool(cx, &view), None);
    assert_eq!(interaction(cx, &view), Interaction::Idle);
}

#[gpui::test]
fn touch_drag_without_overlay_interaction_leaves_overlays_empty(cx: &mut TestAppContext) {
    let config = ChartConfig {
        overlay_toolbar: true,
        ..ChartConfig::single_pane()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(160), config, Theme::dark(), cx)
    });
    draw(cx);
    assert_eq!(active_tool(cx, &view), None);
    let drag = vec![
        plot_window_point(cx, &view, 0.80, 0.70),
        plot_window_point(cx, &view, 0.70, 0.55),
        plot_window_point(cx, &view, 0.60, 0.45),
        plot_window_point(cx, &view, 0.30, 0.40),
    ];
    touch_drag(cx, &drag);
    assert!(
        overlays(cx, &view).is_empty(),
        "touch drag without a drawing tool or overlay hit stays on the scroll path"
    );
    assert_eq!(active_tool(cx, &view), None);
    assert!(!matches!(
        interaction(cx, &view),
        Interaction::DrawingOverlay { .. } | Interaction::DraggingOverlay { .. }
    ));
}

#[gpui::test]
fn touch_drag_draws_parallel_channel_and_tap_places_remaining_anchor(cx: &mut TestAppContext) {
    let config = ChartConfig {
        overlay_toolbar: true,
        ..ChartConfig::single_pane()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(160), config, Theme::dark(), cx)
    });
    draw(cx);
    assert!(view.update(cx, |view, cx| {
        view.set_overlay_tool(Some(OverlayKind::ParallelChannel), cx)
    }));
    draw(cx);
    let start = plot_window_point(cx, &view, 0.20, 0.40);
    let end = plot_window_point(cx, &view, 0.45, 0.60);
    touch_drag(cx, &[start, end]);
    let draft = overlays(cx, &view);
    assert_eq!(draft.len(), 1);
    let id = draft[0].id;
    assert_eq!(draft[0].kind, OverlayKind::ParallelChannel);
    assert_eq!(draft[0].anchors.len(), 3);
    assert_eq!(active_tool(cx, &view), None);
    assert!(matches!(
        interaction(cx, &view),
        Interaction::DrawingOverlay { id: draft_id, step: 2 } if draft_id == id
    ));

    let third = plot_window_point(cx, &view, 0.62, 0.32);
    touch_tap(cx, third);
    let finished = overlays(cx, &view);
    assert_eq!(finished.len(), 1);
    assert_eq!(finished[0].id, id);
    assert_eq!(finished[0].kind, OverlayKind::ParallelChannel);
    assert_ne!(
        finished[0].anchors[2], finished[0].anchors[0],
        "tap places the remaining anchor"
    );
    assert_eq!(interaction(cx, &view), Interaction::Idle);
    assert_eq!(selected(cx, &view), Some(id));
}

#[gpui::test]
fn mouse_click_with_armed_brush_keeps_tool_and_then_drag_draws(cx: &mut TestAppContext) {
    let config = ChartConfig {
        overlay_toolbar: true,
        overlay_toolbar_groups: true,
        overlay_style_editor: true,
        ..ChartConfig::single_pane()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(160), config, Theme::dark(), cx)
    });
    draw(cx);
    assert!(view.update(cx, |view, cx| {
        view.set_overlay_tool(Some(OverlayKind::Brush), cx)
    }));
    draw(cx);
    let shapes = OverlayGroupedToolbarEntry::Group(OverlayToolGroup::Shapes);
    let select = OverlayGroupedToolbarEntry::Action(OverlayToolbarAction::Select);
    assert!(grouped_entry_active(cx, &view, shapes));
    assert!(!grouped_entry_active(cx, &view, select));

    // 按下时仍按既有一次性语义建立草稿并消耗工具，松开时单点草稿被删除后恢复工具。
    let at = plot_window_point(cx, &view, 0.50, 0.50);
    cx.simulate_mouse_move(at, None, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(overlays(cx, &view).len(), 1);
    assert_eq!(active_tool(cx, &view), None);
    assert!(
        !style_editor_visible(cx, &view),
        "pressing with the armed brush must not flash the style editor"
    );
    assert!(
        grouped_entry_active(cx, &view, shapes),
        "Shapes stays highlighted while the brush press is pending"
    );
    assert!(!grouped_entry_active(cx, &view, select));
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert!(
        overlays(cx, &view).is_empty(),
        "mouse click discards the one-anchor draft"
    );
    assert_eq!(
        active_tool(cx, &view),
        Some(OverlayKind::Brush),
        "mouse click must not consume the armed brush tool"
    );
    assert!(!style_editor_visible(cx, &view));
    assert!(grouped_entry_active(cx, &view, shapes));
    assert!(!grouped_entry_active(cx, &view, select));
    assert_eq!(interaction(cx, &view), Interaction::Idle);

    // 恢复后的画笔仍可正常拖画并提交。
    let drag = [
        plot_window_point(cx, &view, 0.30, 0.58),
        plot_window_point(cx, &view, 0.40, 0.42),
        plot_window_point(cx, &view, 0.50, 0.60),
        plot_window_point(cx, &view, 0.60, 0.40),
    ];
    cx.simulate_mouse_move(drag[0], None, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_down(drag[0], MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(overlays(cx, &view).len(), 1);
    assert!(
        !style_editor_visible(cx, &view),
        "active brush drag hides the style editor until commit"
    );
    assert!(grouped_entry_active(cx, &view, shapes));
    for at in &drag[1..] {
        cx.simulate_mouse_move(*at, Some(MouseButton::Left), Modifiers::none());
        draw(cx);
    }
    cx.simulate_mouse_up(*drag.last().unwrap(), MouseButton::Left, Modifiers::none());
    draw(cx);
    let finished = overlays(cx, &view);
    assert_eq!(finished.len(), 1);
    assert_eq!(finished[0].kind, OverlayKind::Brush);
    assert!(finished[0].anchors.len() >= 3);
    assert_eq!(active_tool(cx, &view), None);
    assert_eq!(interaction(cx, &view), Interaction::Idle);
    assert_eq!(selected(cx, &view), Some(finished[0].id));
    assert!(
        style_editor_visible(cx, &view),
        "committed brush stroke shows the style editor"
    );
    assert!(!grouped_entry_active(cx, &view, shapes));
    assert!(grouped_entry_active(cx, &view, select));
}
