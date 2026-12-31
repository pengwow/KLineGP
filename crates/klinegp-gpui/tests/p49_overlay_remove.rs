#![cfg(feature = "gpui-test-support")]
//! P49 按 id 删除 Overlay：选中/未选中删除与事件顺序、未知/锁定拒绝、
//! 活动绘制草稿清理、强制清空区别与剩余对象 JSON 往返不变形。

use std::sync::{Arc, Mutex};

use gpui::{
    Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point, px,
};
use klinegp_core::{
    Bar, DataPoint, Interaction, Overlay, OverlayId, OverlayKind, Period, Series, SymbolId, Theme,
};
use klinegp_gpui::{ChartConfig, ChartEvent, ChartEventListener, KLineChartView};

const SYMBOL: &str = "P49-OVERLAY-REMOVE";
const BASE_TS: i64 = 1_704_067_200_000;
const STEP: i64 = 60_000;

fn make_series(count: usize) -> Series {
    let bars: Vec<Bar> = (0..count)
        .map(|i| {
            let base = 100.0 + (i % 17) as f64 * 0.25;
            let open = base;
            let close = base + if i.is_multiple_of(2) { 0.35 } else { -0.15 };
            Bar {
                ts: BASE_TS + i as i64 * STEP,
                open,
                high: open.max(close) + 0.2,
                low: open.min(close) - 0.2,
                close,
                volume: 1_000.0 + i as f64,
            }
        })
        .collect();
    Series::from_closed(SymbolId(SYMBOL.to_owned()), Period::Min1, bars)
        .expect("valid deterministic test series")
}

fn open_view(cx: &mut TestAppContext) -> (Entity<KLineChartView>, &mut VisualTestContext) {
    cx.add_window_view(|_window, cx| {
        let config = ChartConfig {
            overlay_toolbar: true,
            ..ChartConfig::single_pane()
        };
        KLineChartView::new(make_series(120), config, Theme::dark(), cx)
    })
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
}

fn screen_point(x: f64, y: f64) -> Point<Pixels> {
    point(px(x as f32), px(y as f32))
}

fn click_point(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, None, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    draw(cx);
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    draw(cx);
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

fn solved(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> klinegp_core::SolvedLayout {
    cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.solved_layout()
                .expect("a draw must have cached a solved layout")
        })
    })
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

fn interaction(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Interaction {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.interaction()))
}

fn state_revision(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> u64 {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.state().revision()))
}

fn crosshair_is_none(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> bool {
    cx.update(|_, cx| view.read_with(cx, |view, _| view.state().crosshair().is_none()))
}

fn install_listener(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
) -> Arc<Mutex<Vec<ChartEvent>>> {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    let listener = ChartEventListener::new().with_handler(move |event| {
        sink.lock().expect("event capture lock").push(event.clone());
    });
    assert!(
        cx.update(|_, cx| view.update(cx, |view, _| view.set_event_listener(listener))),
        "installing a handler listener must succeed"
    );
    events
}

fn take_events(events: &Arc<Mutex<Vec<ChartEvent>>>) -> Vec<ChartEvent> {
    std::mem::take(&mut *events.lock().expect("event capture lock"))
}

fn point_at(bar_index: f64, price: f64) -> DataPoint {
    DataPoint {
        time_ms: BASE_TS as f64 + bar_index * STEP as f64,
        price,
    }
}

fn create_trend(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> OverlayId {
    view.update(cx, |view, cx| {
        view.create_overlay(
            OverlayKind::TrendLine,
            [point_at(10.0, 100.5), point_at(30.0, 102.0)],
            cx,
        )
    })
    .expect("create trend line")
}

fn create_horizontal(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> OverlayId {
    view.update(cx, |view, cx| {
        view.create_overlay(OverlayKind::HorizontalLine, [point_at(20.0, 101.25)], cx)
    })
    .expect("create horizontal line")
}

#[gpui::test]
fn remove_overlay_by_id_deletes_selected_and_unselected_with_existing_event_order(
    cx: &mut TestAppContext,
) {
    let (view, cx) = open_view(cx);
    draw(cx);

    let events = install_listener(cx, &view);
    let a = view
        .update(cx, |view, cx| {
            view.create_overlay(
                OverlayKind::TrendLine,
                [point_at(10.0, 100.5), point_at(30.0, 102.0)],
                cx,
            )
        })
        .expect("create A");
    let b = create_horizontal(cx, &view);
    assert_ne!(a, b);

    assert!(view.update(cx, |view, cx| view.select_overlay(a, cx)));
    assert_eq!(selected(cx, &view), Some(a));
    let _ = take_events(&events);

    let revision_before = state_revision(cx, &view);
    assert!(view.update(cx, |view, cx| view.remove_overlay(a, cx)));
    let remaining = overlays(cx, &view);
    assert_eq!(remaining.len(), 1, "only B remains after removing A");
    assert_eq!(remaining[0].id, b);
    assert_eq!(
        selected(cx, &view),
        None,
        "removing the selection clears it"
    );
    assert_eq!(
        state_revision(cx, &view),
        revision_before + 1,
        "removing A advances the state revision by exactly one"
    );
    assert_eq!(
        take_events(&events),
        vec![
            ChartEvent::OverlaysChanged {
                overlays: remaining.clone(),
            },
            ChartEvent::SelectionChanged {
                selected_overlay: None,
                selected_overlays: Vec::new(),
            },
            ChartEvent::HistoryChanged {
                can_undo: true,
                can_redo: false,
                undo_depth: 3,
                redo_depth: 0,
            },
        ],
        "deleting the selected overlay emits OverlaysChanged, SelectionChanged then HistoryChanged"
    );

    let revision_before_b = state_revision(cx, &view);
    assert!(view.update(cx, |view, cx| view.remove_overlay(b, cx)));
    assert!(overlays(cx, &view).is_empty());
    assert_eq!(selected(cx, &view), None);
    assert_eq!(
        state_revision(cx, &view),
        revision_before_b + 1,
        "removing unselected B advances the state revision by exactly one"
    );
    assert_eq!(
        take_events(&events),
        vec![
            ChartEvent::OverlaysChanged {
                overlays: Vec::new(),
            },
            ChartEvent::HistoryChanged {
                can_undo: true,
                can_redo: false,
                undo_depth: 4,
                redo_depth: 0,
            },
        ],
        "deleting an unselected overlay emits OverlaysChanged then HistoryChanged"
    );
}

#[gpui::test]
fn remove_overlay_rejects_unknown_and_locked_without_side_effects_and_clear_still_forces(
    cx: &mut TestAppContext,
) {
    let (view, cx) = open_view(cx);
    draw(cx);

    let events = install_listener(cx, &view);
    let a = create_trend(cx, &view);
    let b = create_horizontal(cx, &view);
    assert!(view.update(cx, |view, cx| view.set_overlay_locked(b, true, cx)));
    assert!(view.update(cx, |view, cx| {
        view.set_overlay_tool(Some(OverlayKind::Rect), cx)
    }));
    assert!(view.update(cx, |view, cx| view.select_overlay(a, cx)));
    let _ = take_events(&events);

    let before_overlays = overlays(cx, &view);
    let before_selection = selected(cx, &view);
    let before_tool = active_tool(cx, &view);
    let before_revision = state_revision(cx, &view);
    assert_eq!(before_overlays.len(), 2);
    assert_eq!(before_selection, Some(a));
    assert_eq!(before_tool, Some(OverlayKind::Rect));

    assert!(!view.update(cx, |view, cx| view.remove_overlay(OverlayId(999), cx)));
    assert!(!view.update(cx, |view, cx| view.remove_overlay(b, cx)));
    assert_eq!(
        overlays(cx, &view),
        before_overlays,
        "rejected removals leave the overlay list untouched"
    );
    assert_eq!(selected(cx, &view), before_selection);
    assert_eq!(active_tool(cx, &view), before_tool);
    assert_eq!(
        state_revision(cx, &view),
        before_revision,
        "rejected removals do not advance the state revision"
    );
    assert!(
        take_events(&events).is_empty(),
        "rejected removals emit no chart events"
    );

    assert!(view.update(cx, |view, cx| view.clear_overlays(cx)));
    assert!(
        overlays(cx, &view).is_empty(),
        "clear_overlays forces removal of both A and locked B"
    );
    assert_eq!(selected(cx, &view), None, "clear clears selection");
    assert_eq!(active_tool(cx, &view), None, "clear clears the active tool");
}

#[gpui::test]
fn remove_overlay_cleans_active_drawing_draft_selection_and_interaction(cx: &mut TestAppContext) {
    let (view, cx) = open_view(cx);
    draw(cx);

    let keep = create_trend(cx, &view);
    let keep_before = overlays(cx, &view);
    assert_eq!(keep_before.len(), 1);
    assert_eq!(keep_before[0].id, keep);

    assert!(view.update(cx, |view, cx| {
        view.set_overlay_tool(Some(OverlayKind::Rect), cx)
    }));
    draw(cx);
    let plot = solved(cx, &view).panes[0].plot;
    click_chart_point(
        cx,
        &view,
        plot.left() + plot.width * 0.35,
        plot.top() + plot.height * 0.4,
    );

    let with_draft = overlays(cx, &view);
    assert_eq!(with_draft.len(), 2, "first anchor creates a draft overlay");
    let draft_id = match interaction(cx, &view) {
        Interaction::DrawingOverlay { id, step: 1 } => id,
        other => panic!("expected DrawingOverlay step 1, got {other:?}"),
    };
    assert_ne!(draft_id, keep);
    let draft = with_draft
        .iter()
        .find(|overlay| overlay.id == draft_id)
        .expect("draft overlay present in list");
    assert_eq!(draft.kind, OverlayKind::Rect);
    assert_eq!(selected(cx, &view), Some(draft_id));

    assert!(view.update(cx, |view, cx| view.remove_overlay(draft_id, cx)));
    let after = overlays(cx, &view);
    assert_eq!(after.len(), 1, "draft is removed from the overlay list");
    assert_eq!(after[0].id, keep);
    assert_eq!(selected(cx, &view), None, "draft selection is cleared");
    assert_eq!(
        interaction(cx, &view),
        Interaction::Idle,
        "drawing interaction is reset after removing the draft"
    );
    assert!(
        crosshair_is_none(cx, &view),
        "crosshair is cleared after removing the draft"
    );

    assert!(!view.update(cx, |view, cx| view.remove_overlay(OverlayId(999), cx)));
    assert_eq!(
        overlays(cx, &view),
        after,
        "unknown id after cleanup leaves the valid overlay untouched"
    );
    assert_eq!(selected(cx, &view), None);
    assert_eq!(interaction(cx, &view), Interaction::Idle);
}

#[gpui::test]
fn remove_overlay_keeps_remaining_overlays_serializable_without_shape_changes(
    cx: &mut TestAppContext,
) {
    let (view, cx) = open_view(cx);
    draw(cx);

    let trend = create_trend(cx, &view);
    let horizontal = create_horizontal(cx, &view);
    let annotation = view
        .update(cx, |view, cx| {
            view.create_overlay(OverlayKind::SimpleAnnotation, [point_at(40.0, 101.75)], cx)
        })
        .expect("create text annotation");
    assert!(view.update(cx, |view, cx| view.set_overlay_text(
        annotation,
        "事件标注",
        cx
    )));

    let before = overlays(cx, &view);
    assert_eq!(before.len(), 3);
    let before_json: Vec<(OverlayId, String)> = before
        .iter()
        .map(|overlay| {
            (
                overlay.id,
                serde_json::to_string(overlay).expect("serialize created overlay"),
            )
        })
        .collect();

    assert!(view.update(cx, |view, cx| view.remove_overlay(horizontal, cx)));
    let remaining = overlays(cx, &view);
    assert_eq!(remaining.len(), 2);
    assert_eq!(
        remaining
            .iter()
            .map(|overlay| overlay.id)
            .collect::<Vec<_>>(),
        vec![trend, annotation]
    );

    let json = serde_json::to_string(&remaining).expect("serialize remaining overlays");
    let restored: Vec<Overlay> =
        serde_json::from_str(&json).expect("deserialize remaining overlays");
    assert_eq!(
        restored, remaining,
        "remaining overlays round-trip unchanged"
    );

    let parsed: serde_json::Value = serde_json::from_str(&json).expect("valid overlay JSON");
    let ids: Vec<u64> = parsed
        .as_array()
        .expect("overlays serialize as an array")
        .iter()
        .map(|item| {
            item.get("id")
                .and_then(|id| id.as_u64())
                .expect("each overlay JSON has a numeric id")
        })
        .collect();
    assert_eq!(
        ids,
        remaining
            .iter()
            .map(|overlay| u64::from(overlay.id.0))
            .collect::<Vec<_>>()
    );
    assert!(
        !ids.contains(&u64::from(horizontal.0)),
        "deleted id must not appear in serialized JSON: {json}"
    );

    for overlay in &remaining {
        let (_, before) = before_json
            .iter()
            .find(|(id, _)| *id == overlay.id)
            .expect("remaining overlay existed before deletion");
        assert_eq!(
            &serde_json::to_string(overlay).expect("serialize remaining overlay"),
            before,
            "remaining overlay keeps field order/content and gains no wrapper fields"
        );
    }
}
