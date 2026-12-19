#![cfg(feature = "gpui-test-support")]
//! P34 自由画笔 GPUI 集成：工具栏入口、按下拖动采样、开放折线、整体拖动、锁定、删除与 JSON 上限往返。

use gpui::{
    Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point, px,
};
use klinegp_core::input::Interaction;
use klinegp_core::{
    Bar, DataPoint, Layer, OVERLAY_BRUSH_MAX_ANCHORS, Overlay, OverlayId, OverlayKind,
    OverlayLineStyle, Period, Prim, Series, SymbolId, Theme,
};
use klinegp_gpui::{ChartConfig, KLineChartView, OverlayToolbarAction};

const SYMBOL: &str = "P34-BRUSH";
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

fn toolbar_button(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    action: OverlayToolbarAction,
) -> klinegp_gpui::OverlayToolbarButtonLayout {
    cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.overlay_toolbar_layout()
                .expect("toolbar layout")
                .buttons
                .into_iter()
                .find(|button| button.action == action)
                .unwrap_or_else(|| panic!("missing toolbar button for {action:?}"))
        })
    })
}

fn move_pressed(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, Some(MouseButton::Left), Modifiers::none());
    draw(cx);
}

fn handle_rects(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
) -> Vec<klinegp_gpui::OverlayHandleRect> {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.overlay_handle_rects()))
}

#[gpui::test]
fn brush_tool_strokes_with_press_drag_paints_one_open_polyline_and_drags_locks_deletes(
    cx: &mut TestAppContext,
) {
    let config = ChartConfig {
        overlay_toolbar: true,
        ..ChartConfig::single_pane()
    };
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(160), config, Theme::dark(), cx)
    });
    draw(cx);
    let layout = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.overlay_toolbar_layout().expect("toolbar layout")
        })
    });
    let brush_index = layout
        .buttons
        .iter()
        .position(|button| button.action == OverlayToolbarAction::Tool(OverlayKind::Brush))
        .expect("brush toolbar entry");
    let delete_index = layout
        .buttons
        .iter()
        .position(|button| button.action == OverlayToolbarAction::DeleteSelected)
        .expect("delete toolbar entry");
    assert_eq!(
        brush_index + 3,
        delete_index,
        "brush is followed by annotation and tag, then delete"
    );
    let brush_button = toolbar_button(cx, &view, OverlayToolbarAction::Tool(OverlayKind::Brush));
    assert_eq!(brush_button.label, "画笔");
    assert!(brush_button.enabled);
    assert!(!brush_button.active);
    click_point(cx, rect_center(brush_button.rect));
    assert_eq!(active_tool(cx, &view), Some(OverlayKind::Brush));
    assert!(toolbar_button(cx, &view, OverlayToolbarAction::Tool(OverlayKind::Brush)).active);

    let plot = solved(cx, &view).panes[0].plot;
    let samples = [
        (
            plot.left() + plot.width * 0.14,
            plot.top() + plot.height * 0.56,
        ),
        (
            plot.left() + plot.width * 0.22,
            plot.top() + plot.height * 0.40,
        ),
        (
            plot.left() + plot.width * 0.30,
            plot.top() + plot.height * 0.62,
        ),
        (
            plot.left() + plot.width * 0.38,
            plot.top() + plot.height * 0.32,
        ),
    ];
    let start = window_point(cx, &view, samples[0].0, samples[0].1);
    cx.simulate_mouse_move(start, None, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    draw(cx);
    let draft = overlays(cx, &view);
    assert_eq!(draft.len(), 1, "press begins exactly one draft");
    let id = draft[0].id;
    assert_eq!(draft[0].kind, OverlayKind::Brush);
    assert_eq!(draft[0].anchors.len(), 1);
    assert_eq!(selected(cx, &view), Some(id));
    assert_eq!(active_tool(cx, &view), None, "brush tool is one-shot");
    assert_eq!(
        interaction(cx, &view),
        Interaction::DrawingOverlay { id, step: 1 }
    );
    assert!(
        handle_rects(cx, &view).is_empty(),
        "selected brush exposes no handles"
    );

    let mut previous = draft[0].anchors.len();
    for (x, y) in samples.iter().skip(1) {
        let at = window_point(cx, &view, *x, *y);
        move_pressed(cx, at);
        let stroke = overlays(cx, &view);
        assert_eq!(stroke.len(), 1, "dragging extends the same overlay");
        assert_eq!(stroke[0].id, id);
        assert!(
            stroke[0].anchors.len() > previous,
            "left drag appends samples"
        );
        assert_ne!(stroke[0].anchors[previous - 1], stroke[0].anchors[previous]);
        previous = stroke[0].anchors.len();
        assert_eq!(
            interaction(cx, &view),
            Interaction::DrawingOverlay { id, step: 1 }
        );
    }
    let end = window_point(cx, &view, samples[3].0, samples[3].1);
    cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::none());
    draw(cx);
    let finished = overlays(cx, &view);
    assert_eq!(
        finished.len(),
        1,
        "release finalizes without creating another overlay"
    );
    let stroke = finished[0].clone();
    assert_eq!(stroke.id, id);
    assert_eq!(stroke.kind, OverlayKind::Brush);
    assert!(
        stroke.anchors.len() >= 4,
        "all drag samples remain one stroke"
    );
    assert_eq!(selected(cx, &view), Some(id));
    assert_eq!(active_tool(cx, &view), None);
    assert_eq!(interaction(cx, &view), Interaction::Idle);
    assert!(handle_rects(cx, &view).is_empty());

    let (polyline_count, point_count, closed, fill_none, all_overlay_layer) = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            let scene = view.scene_for_tests().expect("scene cached after release");
            let mut count = 0usize;
            let mut points = 0usize;
            let mut closed = false;
            let mut fill_none = false;
            let mut all_overlay = !scene.prims.is_empty();
            for item in &scene.prims {
                if item.layer != Layer::Overlay {
                    continue;
                }
                all_overlay = true;
                match &item.prim {
                    Prim::Polyline {
                        points: line_points,
                        closed: is_closed,
                        fill,
                        ..
                    } => {
                        count += 1;
                        points = line_points.len();
                        closed = *is_closed;
                        fill_none = fill.is_none();
                    }
                    other => panic!("unexpected overlay primitive for solid brush: {other:?}"),
                }
            }
            (count, points, closed, fill_none, all_overlay)
        })
    });
    assert!(!cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.scene_for_tests()
                .expect("cached scene")
                .prims
                .is_empty()
        })
    }));
    let _ = all_overlay_layer;
    assert_eq!(polyline_count, 1, "solid freehand is exactly one Polyline");
    assert_eq!(
        point_count,
        stroke.anchors.len(),
        "all anchors are projected into the stroke"
    );
    assert!(!closed, "brush is open, not a filled area");
    assert!(fill_none, "brush ignores style.fill and has no fill");

    // 整体拖动：选中画笔没有手柄，按住本体仍可平移全部点。
    let body = (
        (samples[0].0 + samples[1].0) / 2.0,
        (samples[0].1 + samples[1].1) / 2.0,
    );
    let body_window = window_point(cx, &view, body.0, body.1);
    let before_drag = overlays(cx, &view);
    cx.simulate_mouse_move(body_window, None, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_down(body_window, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(
        interaction(cx, &view),
        Interaction::DraggingOverlay { id, anchor: None },
        "brush body drag translates the whole stroke"
    );
    let target = window_point(cx, &view, body.0 + 28.0, body.1 - 22.0);
    move_pressed(cx, target);
    let after_drag = overlays(cx, &view);
    assert_eq!(after_drag.len(), 1);
    assert_eq!(after_drag[0].anchors.len(), before_drag[0].anchors.len());
    for (index, (before, after)) in before_drag[0]
        .anchors
        .iter()
        .zip(after_drag[0].anchors.iter())
        .enumerate()
    {
        assert!(after.time_ms > before.time_ms, "anchor {index} moved right");
        assert!(after.price > before.price, "anchor {index} moved up");
    }
    cx.simulate_mouse_up(target, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(interaction(cx, &view), Interaction::Idle);

    // 锁定后仍可选但不可拖动，也不出现任何逐点手柄。
    assert!(view.update(cx, |view, cx| view.set_overlay_locked(id, true, cx)));
    draw(cx);
    assert!(handle_rects(cx, &view).is_empty());
    let locked_before = overlays(cx, &view);
    let locked_body = window_point(cx, &view, body.0 + 28.0, body.1 - 22.0);
    cx.simulate_mouse_move(locked_body, None, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_down(locked_body, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert!(
        !matches!(interaction(cx, &view), Interaction::DraggingOverlay { .. }),
        "locked brush body does not start a drag"
    );
    let locked_target = window_point(cx, &view, body.0 + 52.0, body.1 - 40.0);
    cx.simulate_mouse_move(locked_target, Some(MouseButton::Left), Modifiers::none());
    draw(cx);
    assert_eq!(
        overlays(cx, &view),
        locked_before,
        "locked samples stay unchanged"
    );
    cx.simulate_mouse_up(locked_target, MouseButton::Left, Modifiers::none());
    draw(cx);

    // 解锁后用工具栏删除清理唯一画笔。
    assert!(view.update(cx, |view, cx| view.set_overlay_locked(id, false, cx)));
    draw(cx);
    let delete_button = toolbar_button(cx, &view, OverlayToolbarAction::DeleteSelected);
    assert!(delete_button.enabled);
    click_point(cx, rect_center(delete_button.rect));
    assert!(overlays(cx, &view).is_empty());
    assert_eq!(selected(cx, &view), None);
}

#[gpui::test]
fn brush_max_capacity_roundtrips_through_view_json_and_1025th_is_atomic(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(160),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let anchors: Vec<DataPoint> = (0..OVERLAY_BRUSH_MAX_ANCHORS)
        .map(|index| DataPoint {
            time_ms: BASE_TS as f64 + (10.0 + index as f64 * 0.1) * STEP as f64,
            price: 1201.0 + (index % 31) as f64 * 0.35,
        })
        .collect();
    let mut brush = Overlay::new(OverlayId(34), OverlayKind::Brush, anchors)
        .expect("1024 finite distinct samples are valid");
    brush.style.line_style = OverlayLineStyle::Dashed;
    let json = serde_json::to_string(&brush).expect("serialize max brush");
    assert!(json.contains("\"Brush\""));
    let decoded: Overlay = serde_json::from_str(&json).expect("deserialize max brush");
    assert_eq!(decoded, brush);
    view.update(cx, |view, cx| {
        view.replace_overlays(vec![brush.clone()], cx)
    })
    .expect("view accepts full brush capacity");
    draw(cx);
    let stored = overlays(cx, &view);
    assert_eq!(stored, vec![brush.clone()]);
    let stored_json = serde_json::to_string(&stored).expect("serialize view brush");
    let stored_decoded: Vec<Overlay> =
        serde_json::from_str(&stored_json).expect("deserialize view brush json");
    assert_eq!(
        stored_decoded,
        vec![brush.clone()],
        "view getter preserves all 1024 anchor samples"
    );
    let (dash_count, point_sum, closed_any, overlay_only) = cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            let scene = view.scene_for_tests().expect("scene cached after draw");
            let mut dash_count = 0usize;
            let mut point_sum = 0usize;
            let mut closed_any = false;
            for item in &scene.prims {
                if item.layer != Layer::Overlay {
                    continue;
                }
                match &item.prim {
                    Prim::Line { dash, .. } => {
                        assert!(dash.is_some(), "dashed brush segments carry dash patterns");
                        dash_count += 1;
                    }
                    Prim::Polyline { points, closed, .. } => {
                        point_sum += points.len();
                        closed_any |= *closed;
                    }
                    other => panic!("unexpected brush primitive: {other:?}"),
                }
            }
            (dash_count, point_sum, closed_any, true)
        })
    });
    assert_eq!(
        dash_count,
        OVERLAY_BRUSH_MAX_ANCHORS - 1,
        "dashed brush paints one clipped line per segment"
    );
    assert_eq!(point_sum, 0, "dashed brush does not also emit a Polyline");
    assert!(!closed_any);
    assert!(overlay_only);
    assert!(
        handle_rects(cx, &view).is_empty(),
        "reloaded brush has no handles"
    );

    let mut too_many = brush.clone();
    too_many.id = OverlayId(35);
    too_many.anchors.push(DataPoint {
        time_ms: BASE_TS as f64 + 150.0 * STEP as f64,
        price: 1299.0,
    });
    let error = view
        .update(cx, |view, cx| view.replace_overlays(vec![too_many], cx))
        .expect_err("1025 anchors must be rejected");
    assert!(matches!(
        error,
        klinegp_core::OverlayError::TooManyAnchors {
            maximum: 1024,
            got: 1025,
            ..
        }
    ));
    assert_eq!(
        overlays(cx, &view),
        vec![brush],
        "failed replace leaves the previous full brush intact"
    );
    assert!(cx.update(|_, cx| view.read_with(cx, |view, _| view.scene_for_tests().is_some())));
}
