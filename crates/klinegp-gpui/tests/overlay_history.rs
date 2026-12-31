#![cfg(feature = "gpui-test-support")]
//! Task 4：View Overlay 历史 API、HistoryChanged 事件与指针手势事务。

use std::sync::{Arc, Mutex};

use gpui::{Entity, TestAppContext, VisualTestContext};
use klinegp_core::{
    Bar, DataPoint, InputEvent, Interaction, Key, Modifiers as CoreModifiers,
    MouseButton as CoreMouseButton, Overlay, OverlayId, OverlayKind, OverlayStyle, PaneId, Period,
    Point as CorePoint, Series, SymbolId, Theme,
};
use klinegp_gpui::{ChartConfig, ChartEvent, KLineChartView};

const BASE_TS: i64 = 1_704_067_200_000;
const STEP: i64 = 60_000;
const PANE: PaneId = PaneId(0);

fn make_series(count: usize) -> Series {
    let bars: Vec<Bar> = (0..count)
        .map(|index| {
            let close = 100.0 + (index % 17) as f64 * 0.45;
            Bar {
                ts: BASE_TS + index as i64 * STEP,
                open: close - 0.2,
                high: close + 0.6,
                low: close - 0.6,
                close,
                volume: 900.0 + (index % 11) as f64 * 70.0,
            }
        })
        .collect();
    Series::from_closed(SymbolId("HISTORY-TEST".to_owned()), Period::Min1, bars)
        .expect("valid series")
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
}

fn read<T>(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    f: impl FnOnce(&KLineChartView) -> T,
) -> T {
    cx.update(|_, cx| view.read_with(cx, |view, _| f(view)))
}

fn plot(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> klinegp_core::Rect {
    read(cx, view, |view| {
        view.solved_layout().expect("solved after draw").panes[0].plot
    })
}

fn anchor_at(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    x: f64,
    y: f64,
) -> DataPoint {
    read(cx, view, |view| {
        let coordinate = view
            .convert_from_pixel(PANE, CorePoint { x, y })
            .expect("point inside plot");
        let time_ms = view
            .series()
            .float_index_to_time(coordinate.index)
            .expect("time for index");
        DataPoint {
            time_ms,
            price: coordinate.price,
        }
    })
}

fn input(view: &Entity<KLineChartView>, cx: &mut VisualTestContext, event: InputEvent) -> bool {
    view.update(cx, |view, cx| view.handle_input_event(event, cx))
}

fn mouse_down(
    view: &Entity<KLineChartView>,
    cx: &mut VisualTestContext,
    x: f64,
    y: f64,
    button: CoreMouseButton,
) -> bool {
    let consumed = input(
        view,
        cx,
        InputEvent::MouseDown {
            pos: CorePoint { x, y },
            button,
            modifiers: Default::default(),
        },
    );
    draw(cx);
    consumed
}

fn mouse_up(
    view: &Entity<KLineChartView>,
    cx: &mut VisualTestContext,
    x: f64,
    y: f64,
    button: CoreMouseButton,
) -> bool {
    let consumed = input(
        view,
        cx,
        InputEvent::MouseUp {
            pos: CorePoint { x, y },
            button,
        },
    );
    draw(cx);
    consumed
}

fn mouse_move(
    view: &Entity<KLineChartView>,
    cx: &mut VisualTestContext,
    x: f64,
    y: f64,
    pressed: Option<CoreMouseButton>,
) -> bool {
    let consumed = input(
        view,
        cx,
        InputEvent::MouseMove {
            pos: CorePoint { x, y },
            pressed,
        },
    );
    draw(cx);
    consumed
}

fn click(view: &Entity<KLineChartView>, cx: &mut VisualTestContext, x: f64, y: f64) {
    let _ = mouse_down(view, cx, x, y, CoreMouseButton::Left);
    let _ = mouse_up(view, cx, x, y, CoreMouseButton::Left);
}

fn press_escape(view: &Entity<KLineChartView>, cx: &mut VisualTestContext) -> bool {
    let consumed = input(
        view,
        cx,
        InputEvent::Key {
            key: Key::Escape,
            modifiers: CoreModifiers::default(),
        },
    );
    draw(cx);
    consumed
}

fn depth(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> (usize, usize) {
    read(cx, view, |view| view.history_depth())
}

fn overlays(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Vec<Overlay> {
    read(cx, view, |view| view.overlays().to_vec())
}

fn interaction(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Interaction {
    read(cx, view, |view| view.interaction())
}

fn history_events(events: &[ChartEvent]) -> Vec<(bool, bool, usize, usize)> {
    events
        .iter()
        .filter_map(|event| match event {
            ChartEvent::HistoryChanged {
                can_undo,
                can_redo,
                undo_depth,
                redo_depth,
            } => Some((*can_undo, *can_redo, *undo_depth, *redo_depth)),
            _ => None,
        })
        .collect()
}

#[gpui::test]
fn chart_event_history_order_and_capability_bits(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(80),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let area = plot(cx, &view);
    let anchor = anchor_at(
        cx,
        &view,
        area.left() + area.width * 0.4,
        area.top() + area.height * 0.4,
    );
    view.update(cx, |view, cx| {
        view.create_overlay(OverlayKind::HorizontalLine, [anchor], cx)
            .expect("overlay creates");
    });
    assert_eq!(depth(cx, &view), (1, 0));
    let events = Arc::new(Mutex::new(Vec::<ChartEvent>::new()));
    let sink = Arc::clone(&events);
    view.update(cx, |view, _| {
        view.subscribe_chart_events(move |event| {
            sink.lock().expect("events lock").push(event.clone());
        });
    });
    // 首次快照不重放已有历史；仅选择变化也不发 HistoryChanged。
    view.update(cx, |view, cx| {
        assert!(view.select_overlay(OverlayId(1), cx));
    });
    assert!(
        history_events(&events.lock().expect("events").clone()).is_empty(),
        "subscription baseline must not replay history"
    );
    events.lock().expect("events").clear();
    view.update(cx, |view, cx| {
        assert!(view.set_overlay_locked(OverlayId(1), true, cx));
    });
    let recorded = events.lock().expect("events").clone();
    assert_eq!(history_events(&recorded), vec![(true, false, 2, 0)]);
    let overlays_position = recorded
        .iter()
        .position(|event| matches!(event, ChartEvent::OverlaysChanged { .. }))
        .expect("OverlaysChanged present");
    let history_position = recorded
        .iter()
        .position(|event| matches!(event, ChartEvent::HistoryChanged { .. }))
        .expect("HistoryChanged present");
    assert!(overlays_position < history_position);
    events.lock().expect("events").clear();
    assert!(view.update(cx, |view, cx| view.undo(cx)));
    let recorded = events.lock().expect("events").clone();
    assert_eq!(history_events(&recorded), vec![(true, true, 1, 1)]);
    assert!(matches!(
        recorded.last(),
        Some(ChartEvent::HistoryChanged { .. })
    ));
    assert!(read(cx, &view, |view| view.can_undo()));
    assert!(read(cx, &view, |view| view.can_redo()));
    events.lock().expect("events").clear();
    assert!(view.update(cx, |view, cx| view.redo(cx)));
    assert_eq!(
        history_events(&events.lock().expect("events").clone()),
        vec![(true, false, 2, 0)]
    );
    // 两次撤销到空，HistoryChanged 能力位归零；再撤销无事件。
    events.lock().expect("events").clear();
    assert!(view.update(cx, |view, cx| view.undo(cx)));
    assert!(view.update(cx, |view, cx| view.undo(cx)));
    assert_eq!(depth(cx, &view), (0, 2));
    let recorded = events.lock().expect("events").clone();
    assert_eq!(
        history_events(&recorded),
        vec![(true, true, 1, 1), (false, true, 0, 2)]
    );
    events.lock().expect("events").clear();
    assert!(!view.update(cx, |view, cx| view.undo(cx)));
    assert!(events.lock().expect("events").is_empty());
    assert!(!read(cx, &view, |view| view.can_undo()));
    assert!(view.update(cx, |view, cx| view.clear_edit_history(cx)));
    assert_eq!(depth(cx, &view), (0, 0));
    assert_eq!(
        history_events(&events.lock().expect("events").clone()),
        vec![(false, false, 0, 0)]
    );
}

#[gpui::test]
fn undo_redo_are_blocked_by_dialog_and_pointer_session(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(80), ChartConfig::default(), Theme::dark(), cx)
    });
    draw(cx);
    let area = plot(cx, &view);
    let anchor = anchor_at(
        cx,
        &view,
        area.left() + area.width * 0.4,
        area.top() + area.height * 0.5,
    );
    view.update(cx, |view, cx| {
        view.create_overlay(OverlayKind::HorizontalLine, [anchor], cx)
            .expect("overlay creates");
    });
    assert_eq!(depth(cx, &view), (1, 0));
    assert!(view.update(cx, |view, cx| {
        view.open_param_dialog(klinegp_core::IndicatorId(0), cx)
    }));
    let events = Arc::new(Mutex::new(Vec::<ChartEvent>::new()));
    let sink = Arc::clone(&events);
    view.update(cx, |view, _| {
        view.subscribe_chart_events(move |event| {
            sink.lock().expect("events lock").push(event.clone());
        });
    });
    let before = overlays(cx, &view);
    assert!(!view.update(cx, |view, cx| view.undo(cx)));
    assert!(!view.update(cx, |view, cx| view.redo(cx)));
    assert_eq!(overlays(cx, &view), before);
    assert_eq!(depth(cx, &view), (1, 0));
    assert!(events.lock().expect("events").is_empty());
    assert!(read(cx, &view, |view| view.can_undo()));
    view.update(cx, |view, cx| view.cancel_param_dialog(cx));
    assert!(view.update(cx, |view, cx| view.undo(cx)));
    assert!(view.update(cx, |view, cx| view.redo(cx)));
    assert_eq!(depth(cx, &view), (1, 0));
    // 多锚点绘制进行中：undo/redo 被阻塞且不产生事件。
    view.update(cx, |view, cx| {
        assert!(view.set_overlay_tool(Some(OverlayKind::Rect), cx));
    });
    draw(cx);
    events.lock().expect("events").clear();
    click(
        &view,
        cx,
        area.left() + area.width * 0.3,
        area.top() + area.height * 0.3,
    );
    assert!(matches!(
        interaction(cx, &view),
        Interaction::DrawingOverlay { .. }
    ));
    let draft = overlays(cx, &view);
    assert_eq!(draft.len(), 2);
    events.lock().expect("events").clear();
    assert!(!view.update(cx, |view, cx| view.undo(cx)));
    assert!(!view.update(cx, |view, cx| view.redo(cx)));
    assert_eq!(overlays(cx, &view), draft);
    assert_eq!(depth(cx, &view), (1, 0));
    assert!(events.lock().expect("events").is_empty());
    assert!(press_escape(&view, cx));
    assert_eq!(overlays(cx, &view).len(), 1);
    assert_eq!(depth(cx, &view), (1, 0));
    assert!(matches!(interaction(cx, &view), Interaction::Idle));
    assert!(view.update(cx, |view, cx| view.undo(cx)));
    assert!(view.update(cx, |view, cx| view.redo(cx)));
    // 拖动进行中：undo/redo 被阻塞；Esc 恢复原位且不压栈。
    view.update(cx, |view, cx| {
        let _ = view.set_overlay_tool(None, cx);
    });
    draw(cx);
    let overlay = overlays(cx, &view)[0].clone();
    let original_price = overlay.anchors[0].price;
    let point = read(cx, &view, |view| {
        view.convert_to_pixel(PANE, 70.0, original_price)
    })
    .expect("overlay pixel");
    assert!(mouse_down(
        &view,
        cx,
        point.x,
        point.y,
        CoreMouseButton::Left
    ));
    assert!(matches!(
        interaction(cx, &view),
        Interaction::DraggingOverlay { .. }
    ));
    assert!(mouse_move(
        &view,
        cx,
        point.x,
        point.y + 24.0,
        Some(CoreMouseButton::Left),
    ));
    let moved = overlays(cx, &view)[0].clone();
    assert_ne!(moved.anchors[0].price, original_price);
    assert_eq!(depth(cx, &view), (1, 0));
    events.lock().expect("events").clear();
    assert!(!view.update(cx, |view, cx| view.undo(cx)));
    assert!(!view.update(cx, |view, cx| view.redo(cx)));
    assert_eq!(
        overlays(cx, &view)[0].anchors[0].price,
        moved.anchors[0].price
    );
    assert_eq!(depth(cx, &view), (1, 0));
    assert!(events.lock().expect("events").is_empty());
    assert!(press_escape(&view, cx));
    assert_eq!(overlays(cx, &view)[0].anchors[0].price, original_price);
    assert_eq!(depth(cx, &view), (1, 0));
    assert!(matches!(interaction(cx, &view), Interaction::Idle));
}

#[gpui::test]
fn pointer_drag_and_multiclick_drawing_each_make_one_entry(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(100),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let area = plot(cx, &view);
    let anchor = anchor_at(
        cx,
        &view,
        area.left() + area.width * 0.4,
        area.top() + area.height * 0.5,
    );
    view.update(cx, |view, cx| {
        view.create_overlay(OverlayKind::HorizontalLine, [anchor], cx)
            .expect("overlay creates");
    });
    assert_eq!(depth(cx, &view), (1, 0));
    draw(cx);
    let original_price = overlays(cx, &view)[0].anchors[0].price;
    let point = read(cx, &view, |view| {
        view.convert_to_pixel(PANE, 70.0, original_price)
    })
    .expect("overlay pixel");
    assert!(mouse_down(
        &view,
        cx,
        point.x,
        point.y,
        CoreMouseButton::Left
    ));
    for offset in [6.0, 12.0, 18.0] {
        assert!(mouse_move(
            &view,
            cx,
            point.x,
            point.y + offset,
            Some(CoreMouseButton::Left),
        ));
    }
    assert!(mouse_up(
        &view,
        cx,
        point.x,
        point.y + 18.0,
        CoreMouseButton::Left,
    ));
    assert_eq!(depth(cx, &view), (2, 0));
    assert_ne!(overlays(cx, &view)[0].anchors[0].price, original_price);
    assert!(view.update(cx, |view, cx| view.undo(cx)));
    assert_eq!(overlays(cx, &view)[0].anchors[0].price, original_price);
    assert_eq!(depth(cx, &view), (1, 1));
    assert!(view.update(cx, |view, cx| view.redo(cx)));
    assert_eq!(depth(cx, &view), (2, 0));
    // 三锚点画线：多点点击合并为一条历史，undo 一次整体移除。
    view.update(cx, |view, cx| {
        assert!(view.set_overlay_tool(Some(OverlayKind::ParallelChannel), cx));
    });
    draw(cx);
    let points = [
        (
            area.left() + area.width * 0.20,
            area.top() + area.height * 0.30,
        ),
        (
            area.left() + area.width * 0.66,
            area.top() + area.height * 0.68,
        ),
        (
            area.left() + area.width * 0.44,
            area.top() + area.height * 0.16,
        ),
    ];
    click(&view, cx, points[0].0, points[1].1);
    assert_eq!(depth(cx, &view), (2, 0));
    assert!(matches!(
        interaction(cx, &view),
        Interaction::DrawingOverlay { step: 1, .. }
    ));
    click(&view, cx, points[1].0, points[1].1);
    assert_eq!(depth(cx, &view), (2, 0));
    assert!(matches!(
        interaction(cx, &view),
        Interaction::DrawingOverlay { step: 2, .. }
    ));
    click(&view, cx, points[2].0, points[2].1);
    assert_eq!(depth(cx, &view), (3, 0));
    assert_eq!(overlays(cx, &view).len(), 2);
    assert!(matches!(interaction(cx, &view), Interaction::Idle));
    assert!(view.update(cx, |view, cx| view.undo(cx)));
    assert_eq!(overlays(cx, &view).len(), 1);
    assert_eq!(depth(cx, &view), (2, 1));
    assert!(view.update(cx, |view, cx| view.redo(cx)));
    assert_eq!(overlays(cx, &view).len(), 2);
    assert_eq!(depth(cx, &view), (3, 0));
    // 取消手势不压栈且保留 redo 栈。
    assert!(view.update(cx, |view, cx| view.undo(cx)));
    assert_eq!(depth(cx, &view), (2, 1));
    view.update(cx, |view, cx| {
        assert!(view.set_overlay_tool(Some(OverlayKind::Rect), cx));
    });
    draw(cx);
    click(
        &view,
        cx,
        area.left() + area.width * 0.25,
        area.top() + area.height * 0.25,
    );
    assert_eq!(overlays(cx, &view).len(), 2);
    assert_eq!(depth(cx, &view), (2, 1));
    assert!(press_escape(&view, cx));
    assert_eq!(overlays(cx, &view).len(), 1);
    assert_eq!(depth(cx, &view), (2, 1));
    assert!(read(cx, &view, |view| view.can_redo()));
    assert!(view.update(cx, |view, cx| view.redo(cx)));
    assert_eq!(overlays(cx, &view).len(), 2);
    assert_eq!(depth(cx, &view), (3, 0));
}

#[gpui::test]
fn host_transaction_with_many_public_edits_is_one_history_entry(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(80),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let area = plot(cx, &view);
    let line_anchor = anchor_at(
        cx,
        &view,
        area.left() + area.width * 0.4,
        area.top() + area.height * 0.4,
    );
    let text_anchor = anchor_at(
        cx,
        &view,
        area.left() + area.width * 0.6,
        area.top() + area.height * 0.6,
    );
    assert!(view.update(cx, |view, _| view.begin_edit_transaction()));
    let (line_id, text_id) = view.update(cx, |view, cx| {
        let line = view
            .create_overlay(OverlayKind::HorizontalLine, [line_anchor], cx)
            .expect("line creates");
        let text = view
            .create_overlay(OverlayKind::SimpleAnnotation, [text_anchor], cx)
            .expect("text creates");
        (line, text)
    });
    view.update(cx, |view, cx| {
        assert!(view.set_overlay_style(
            line_id,
            OverlayStyle {
                line_width: 3.0,
                ..OverlayStyle::default()
            },
            cx,
        ));
        assert!(view.set_overlay_text(text_id, "事务文本", cx));
        assert!(view.set_overlay_locked(line_id, true, cx));
    });
    assert_eq!(depth(cx, &view), (0, 0));
    assert!(view.update(cx, |view, cx| view.commit_edit_transaction(cx)));
    assert_eq!(depth(cx, &view), (1, 0));
    assert_eq!(overlays(cx, &view).len(), 2);
    assert!(view.update(cx, |view, cx| view.undo(cx)));
    assert!(overlays(cx, &view).is_empty());
    assert_eq!(depth(cx, &view), (0, 1));
    assert!(view.update(cx, |view, cx| view.redo(cx)));
    let restored = overlays(cx, &view);
    assert_eq!(restored.len(), 2);
    assert_eq!(restored[0].style.line_width, 3.0);
    assert!(restored[0].locked);
    assert_eq!(restored[1].text.as_deref(), Some("事务文本"));
    assert_eq!(depth(cx, &view), (1, 0));
    // 取消事务恢复基线且不改变历史。
    assert!(view.update(cx, |view, _| view.begin_edit_transaction()));
    view.update(cx, |view, cx| {
        view.create_overlay(OverlayKind::VerticalLine, [text_anchor], cx)
            .expect("extra overlay creates");
        assert!(view.set_overlay_visible(text_id, false, cx));
    });
    assert_eq!(overlays(cx, &view).len(), 3);
    assert_eq!(depth(cx, &view), (1, 0));
    assert!(view.update(cx, |view, cx| view.cancel_edit_transaction(cx)));
    assert_eq!(overlays(cx, &view), restored);
    assert_eq!(depth(cx, &view), (1, 0));
}

#[gpui::test]
fn history_capacity_is_configurable_and_workspace_restore_clears_it(cx: &mut TestAppContext) {
    {
        let (view, cx) = cx.add_window_view(|_window, cx| {
            KLineChartView::new(
                make_series(80),
                ChartConfig {
                    history_capacity: 2,
                    ..ChartConfig::single_pane()
                },
                Theme::dark(),
                cx,
            )
        });
        draw(cx);
        let area = plot(cx, &view);
        let anchor = anchor_at(
            cx,
            &view,
            area.left() + area.width * 0.4,
            area.top() + area.height * 0.4,
        );
        for _ in 0..3 {
            view.update(cx, |view, cx| {
                view.create_overlay(OverlayKind::HorizontalLine, [anchor], cx)
                    .expect("overlay creates");
            });
        }
        assert_eq!(overlays(cx, &view).len(), 3);
        assert_eq!(depth(cx, &view), (2, 0));
        assert!(view.update(cx, |view, cx| view.undo(cx)));
        assert!(view.update(cx, |view, cx| view.undo(cx)));
        assert_eq!(overlays(cx, &view).len(), 1);
        assert!(!view.update(cx, |view, cx| view.undo(cx)));
        assert_eq!(depth(cx, &view), (0, 2));
        assert!(!read(cx, &view, |view| view.can_undo()));
        assert!(read(cx, &view, |view| view.can_redo()));
    }
    {
        let (view, cx) = cx.add_window_view(|_window, cx| {
            KLineChartView::new(
                make_series(80),
                ChartConfig {
                    history_capacity: 0,
                    ..ChartConfig::single_pane()
                },
                Theme::dark(),
                cx,
            )
        });
        draw(cx);
        let area = plot(cx, &view);
        let anchor = anchor_at(
            cx,
            &view,
            area.left() + area.width * 0.4,
            area.top() + area.height * 0.4,
        );
        view.update(cx, |view, cx| {
            view.create_overlay(OverlayKind::HorizontalLine, [anchor], cx)
                .expect("overlay creates");
        });
        assert_eq!(overlays(cx, &view).len(), 1);
        assert_eq!(depth(cx, &view), (0, 0));
        assert!(!view.update(cx, |view, cx| view.undo(cx)));
        assert!(!read(cx, &view, |view| view.can_undo()));
    }
}

#[gpui::test]
fn event_listener_batch_keeps_action_events(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(400),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let area = plot(cx, &view);
    let anchor = anchor_at(
        cx,
        &view,
        area.left() + area.width * 0.4,
        area.top() + area.height * 0.4,
    );
    view.update(cx, |view, cx| {
        view.create_overlay(OverlayKind::HorizontalLine, [anchor], cx)
            .expect("overlay creates");
    });
    draw(cx);
    let events = Arc::new(Mutex::new(Vec::<ChartEvent>::new()));
    let sink = Arc::clone(&events);
    view.update(cx, |view, _| {
        view.subscribe_chart_events(move |event| {
            sink.lock().expect("events lock").push(event.clone());
        });
    });
    // 视口动作批次：trailing 的 ViewportAction 仍在末尾，且不误发 HistoryChanged。
    assert!(view.update(cx, |view, cx| view.scroll_to_data_index(
        PaneId(0),
        20.0,
        cx
    )));
    let recorded = events.lock().expect("events lock").clone();
    assert!(matches!(
        recorded.last(),
        Some(ChartEvent::ViewportAction { .. })
    ));
    assert!(
        recorded
            .iter()
            .all(|event| !matches!(event, ChartEvent::HistoryChanged { .. })),
        "viewport action must not emit history events: {recorded:?}"
    );
    // 历史编辑批次：HistoryChanged 位于 OverlaysChanged 之后并保持末尾。
    events.lock().expect("events lock").clear();
    view.update(cx, |view, cx| {
        assert!(view.set_overlay_locked(OverlayId(1), true, cx));
    });
    let recorded = events.lock().expect("events lock").clone();
    let overlays_position = recorded
        .iter()
        .position(|event| matches!(event, ChartEvent::OverlaysChanged { .. }))
        .expect("OverlaysChanged present");
    let history_position = recorded
        .iter()
        .position(|event| matches!(event, ChartEvent::HistoryChanged { .. }))
        .expect("HistoryChanged present");
    assert!(overlays_position < history_position);
    assert!(matches!(
        recorded.last(),
        Some(ChartEvent::HistoryChanged { .. })
    ));
}
