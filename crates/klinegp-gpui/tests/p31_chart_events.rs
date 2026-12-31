#![cfg(feature = "gpui-test-support")]
//! P31 图表事件订阅：监听器身份、程序化/输入视口与十字光标、数据刷新、Overlay 全流程与无操作静默。

use std::sync::{Arc, Mutex};

use gpui::{Entity, TestAppContext, VisualTestContext, px, size};
use klinegp_core::{
    Bar, DataPoint, InputEvent, Overlay, OverlayColor, OverlayId, OverlayKind, OverlayStyle,
    PaneId, Period, Point as CorePoint, Series, Tick, TickOutcome,
};
use klinegp_gpui::{
    ChartConfig, ChartEvent, ChartEventListener, KLineChartView, ViewportActionKind,
};

const SYMBOL: &str = "P31-EVENTS";
const BASE_TS: i64 = 1_704_067_200_000;
const STEP_MS: i64 = 60_000;

fn make_series(count: usize) -> Series {
    let bars: Vec<Bar> = (0..count)
        .map(|index| {
            let open = 100.0 + index as f64 * 0.35 + (index % 5) as f64 * 0.2;
            let close = open + if index.is_multiple_of(2) { 0.4 } else { -0.25 };
            Bar {
                ts: BASE_TS + index as i64 * STEP_MS,
                open,
                high: open.max(close) + 0.5,
                low: open.min(close) - 0.5,
                close,
                volume: 1000.0 + index as f64 * 15.0,
            }
        })
        .collect();
    Series::from_closed(SYMBOL, Period::Min1, bars).expect("valid deterministic series")
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
}

fn snapshot<T>(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    f: impl FnOnce(&KLineChartView) -> T,
) -> T {
    cx.update(|_, cx| view.read_with(cx, |view, _| f(view)))
}

fn take_events(events: &Arc<Mutex<Vec<ChartEvent>>>) -> Vec<ChartEvent> {
    std::mem::take(&mut *events.lock().expect("event capture lock"))
}

fn install_listener(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
) -> (ChartEventListener, Arc<Mutex<Vec<ChartEvent>>>) {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    let listener = ChartEventListener::new().with_handler(move |event| {
        sink.lock().expect("event capture lock").push(event.clone());
    });
    assert!(
        cx.update(|_, cx| { view.update(cx, |view, _| view.set_event_listener(listener.clone())) })
    );
    (listener, events)
}

#[test]
fn listener_wrapper_uses_arc_identity_debug_and_ignores_empty_dispatch() {
    let empty = ChartEventListener::new();
    assert_eq!(empty, ChartEventListener::default());
    assert!(!empty.has_handler());
    assert!(format!("{empty:?}").contains("handler: false"));
    empty.dispatch(&ChartEvent::CrosshairChanged { crosshair: None });

    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&seen);
    let listener = ChartEventListener::new().with_handler(move |event| {
        sink.lock().expect("event capture lock").push(event.clone());
    });
    assert!(listener.has_handler());
    assert!(format!("{listener:?}").contains("handler: true"));
    assert_eq!(listener, listener.clone(), "clones share the same Arc");
    let same_behavior = {
        let seen = Arc::clone(&seen);
        ChartEventListener::new().with_handler(move |event| {
            seen.lock().expect("event capture lock").push(event.clone());
        })
    };
    assert_ne!(
        listener, same_behavior,
        "separate closures are distinct listeners"
    );
    assert_ne!(listener, empty);

    let event = ChartEvent::CrosshairChanged { crosshair: None };
    listener.dispatch(&event);
    listener.dispatch(&event);
    assert_eq!(take_events(&seen), vec![event.clone(), event]);
}

#[gpui::test]
fn listener_reports_viewport_crosshair_and_data_changes_without_historical_replay(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(300),
            ChartConfig::single_pane(),
            klinegp_core::Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let (listener, events) = install_listener(cx, &view);
    assert!(
        snapshot(cx, &view, |view| view.event_listener() == &listener),
        "installed listener is readable from the view"
    );
    assert!(
        take_events(&events).is_empty(),
        "installation never replays history"
    );
    let same =
        cx.update(|_, cx| view.update(cx, |view, _| view.set_event_listener(listener.clone())));
    assert!(!same, "setting the same Arc is a no-op");
    assert!(take_events(&events).is_empty());

    let before = snapshot(cx, &view, |view| view.viewport());
    let scrolled = cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.scroll_to_data_index(PaneId(0), 20.0, cx)
        })
    });
    assert!(
        scrolled,
        "scrolling to an earlier data index changes the viewport"
    );
    let changed = take_events(&events);
    assert_eq!(
        changed.len(),
        2,
        "scrolling emits VisibleRangeChanged then ViewportAction: {changed:?}"
    );
    match &changed[0] {
        ChartEvent::VisibleRangeChanged {
            viewport,
            auto_follow,
            range,
            bar_count,
        } => {
            assert_ne!(*viewport, before);
            assert_eq!(
                (*viewport, *auto_follow, range.clone(), *bar_count),
                snapshot(cx, &view, |view| (
                    view.viewport(),
                    view.state().auto_follow(),
                    view.visible_range(PaneId(0)),
                    view.series().len(),
                ))
            );
            assert_eq!(*bar_count, 300);
            assert!(range.is_some());
        }
        other => panic!("expected VisibleRangeChanged, got {other:?}"),
    }
    match &changed[1] {
        ChartEvent::ViewportAction {
            pane,
            kind,
            viewport,
        } => {
            assert_eq!(*pane, PaneId(0));
            assert_eq!(*kind, ViewportActionKind::Scroll);
            assert_eq!(
                *viewport,
                snapshot(cx, &view, |view| view.viewport()),
                "action viewport matches current state"
            );
        }
        other => panic!("expected ViewportAction after scroll, got {other:?}"),
    }

    let zoomed = cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.zoom_at_data_index(PaneId(0), 1.25, 20.0, cx)
        })
    });
    assert!(
        zoomed,
        "zooming around the centered index changes the viewport"
    );
    let changed = take_events(&events);
    assert_eq!(
        changed.len(),
        2,
        "zooming emits VisibleRangeChanged then ViewportAction: {changed:?}"
    );
    match &changed[0] {
        ChartEvent::VisibleRangeChanged {
            viewport,
            auto_follow,
            range,
            bar_count,
        } => {
            assert_eq!(
                (*viewport, *auto_follow, range.clone(), *bar_count),
                snapshot(cx, &view, |view| (
                    view.viewport(),
                    view.state().auto_follow(),
                    view.visible_range(PaneId(0)),
                    view.series().len(),
                ))
            );
        }
        other => panic!("expected VisibleRangeChanged from zoom, got {other:?}"),
    }
    match &changed[1] {
        ChartEvent::ViewportAction {
            pane,
            kind,
            viewport,
        } => {
            assert_eq!(*pane, PaneId(0));
            assert_eq!(*kind, ViewportActionKind::Zoom);
            assert_eq!(
                *viewport,
                snapshot(cx, &view, |view| view.viewport()),
                "action viewport matches current state"
            );
        }
        other => panic!("expected ViewportAction after zoom, got {other:?}"),
    }

    let plot = snapshot(cx, &view, |view| {
        view.solved_layout().expect("layout after draw").panes[0].plot
    });
    let pos = CorePoint {
        x: plot.left() + plot.width * 0.5,
        y: plot.top() + plot.height * 0.5,
    };
    let _ = cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.handle_input_event(InputEvent::MouseMove { pos, pressed: None }, cx)
        })
    });
    let crosshair = snapshot(cx, &view, |view| view.state().crosshair());
    assert!(crosshair.is_some(), "hovering sets a crosshair");
    let changed = take_events(&events);
    assert!(
        matches!(changed.as_slice(), [ChartEvent::CrosshairChanged { crosshair: Some(actual) }] if *actual == crosshair.unwrap()),
        "hover emits one matching crosshair event: {changed:?}"
    );

    let _ = cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.handle_input_event(InputEvent::Leave, cx)
        })
    });
    assert_eq!(
        take_events(&events),
        vec![ChartEvent::CrosshairChanged { crosshair: None }],
        "leaving emits the crosshair clear event"
    );

    cx.update(|_, cx| view.update(cx, |view, cx| view.set_data(make_series(320), cx)));
    let changed = take_events(&events);
    assert_eq!(
        changed.len(),
        1,
        "data replacement emits only its visible-range change: {changed:?}"
    );
    match &changed[0] {
        ChartEvent::VisibleRangeChanged {
            viewport,
            auto_follow,
            range,
            bar_count,
        } => {
            assert_eq!(*bar_count, 320);
            assert_eq!(
                (*viewport, *auto_follow, range.clone(), *bar_count),
                snapshot(cx, &view, |view| (
                    view.viewport(),
                    view.state().auto_follow(),
                    view.visible_range(PaneId(0)),
                    view.series().len(),
                ))
            );
        }
        other => panic!("expected VisibleRangeChanged after set_data, got {other:?}"),
    }

    let tick = Tick {
        ts: BASE_TS + 320 * STEP_MS,
        price: 160.0,
        volume_delta: 10.0,
    };
    let outcome = cx.update(|_, cx| view.update(cx, |view, _| view.push_tick(tick)));
    assert!(
        matches!(outcome, Ok(TickOutcome::StartedForming)),
        "a later tick starts a forming bar: {outcome:?}"
    );
    let changed = take_events(&events);
    assert_eq!(
        changed.len(),
        1,
        "tick pushes one visible-range event: {changed:?}"
    );
    match &changed[0] {
        ChartEvent::VisibleRangeChanged {
            viewport,
            auto_follow,
            range,
            bar_count,
        } => {
            assert_eq!(*bar_count, 321);
            assert_eq!(
                (*viewport, *auto_follow, range.clone(), *bar_count),
                snapshot(cx, &view, |view| (
                    view.viewport(),
                    view.state().auto_follow(),
                    view.visible_range(PaneId(0)),
                    view.series().len(),
                ))
            );
        }
        other => panic!("expected VisibleRangeChanged after tick, got {other:?}"),
    }

    let cleared = cx.update(|_, cx| {
        view.update(cx, |view, _| {
            view.set_event_listener(ChartEventListener::new())
        })
    });
    assert!(cleared, "clearing the listener reports a change");
    assert!(take_events(&events).is_empty());
    let _ =
        cx.update(|_, cx| view.update(cx, |view, cx| view.scroll_by_distance(PaneId(0), 40.0, cx)));
    assert!(
        take_events(&events).is_empty(),
        "cleared listener receives nothing"
    );
}

#[gpui::test]
fn overlay_list_style_selection_tool_lifecycle_emits_in_fixed_order(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(120),
            ChartConfig::single_pane(),
            klinegp_core::Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let (_listener, events) = install_listener(cx, &view);
    assert!(take_events(&events).is_empty());
    let anchor = DataPoint {
        time_ms: (BASE_TS + 20 * STEP_MS) as f64,
        price: 106.0,
    };

    let id = cx
        .update(|_, cx| {
            view.update(cx, |view, cx| {
                view.create_overlay(OverlayKind::HorizontalLine, [anchor], cx)
            })
        })
        .expect("create valid overlay");
    let changed = take_events(&events);
    match changed.as_slice() {
        [
            ChartEvent::OverlaysChanged { overlays },
            ChartEvent::HistoryChanged {
                can_undo: true,
                can_redo: false,
                undo_depth: 1,
                redo_depth: 0,
            },
        ] => {
            assert_eq!(overlays.len(), 1);
            assert_eq!(overlays[0].id, id);
            assert_eq!(overlays[0].kind, OverlayKind::HorizontalLine);
            assert_eq!(overlays[0].anchors.as_slice(), &[anchor]);
        }
        other => panic!("create emits overlay list then first history entry, got {other:?}"),
    }

    let style = OverlayStyle {
        color: OverlayColor::Palette(5),
        line_width: 2.5,
        ..OverlayStyle::default()
    };
    assert!(
        cx.update(|_, cx| { view.update(cx, |view, cx| view.set_overlay_style(id, style, cx)) })
    );
    let changed = take_events(&events);
    assert!(
        matches!(changed.as_slice(), [ChartEvent::OverlaysChanged { overlays }, ChartEvent::HistoryChanged { can_undo: true, can_redo: false, undo_depth: 2, redo_depth: 0 }] if overlays.len() == 1 && overlays[0].style == style),
        "style update emits the changed overlay list then history: {changed:?}"
    );

    assert!(cx.update(|_, cx| { view.update(cx, |view, cx| view.select_overlay(id, cx)) }));
    assert_eq!(
        take_events(&events),
        vec![ChartEvent::SelectionChanged {
            selected_overlay: Some(id),
            selected_overlays: vec![id],
        }]
    );

    assert!(
        cx.update(|_, cx| { view.update(cx, |view, cx| view.set_overlay_locked(id, true, cx)) })
    );
    let changed = take_events(&events);
    assert!(
        matches!(changed.as_slice(), [ChartEvent::OverlaysChanged { overlays }, ChartEvent::HistoryChanged { can_undo: true, can_redo: false, undo_depth: 3, redo_depth: 0 }] if overlays.len() == 1 && overlays[0].locked),
        "locking emits the overlay list then history: {changed:?}"
    );
    assert!(
        cx.update(|_, cx| { view.update(cx, |view, cx| view.set_overlay_locked(id, false, cx)) })
    );
    let _ = take_events(&events);

    assert!(
        cx.update(|_, cx| { view.update(cx, |view, cx| view.set_overlay_visible(id, false, cx)) })
    );
    let changed = take_events(&events);
    assert_eq!(
        changed.len(),
        3,
        "hide emits list, selection then history: {changed:?}"
    );
    assert!(
        matches!(&changed[0], ChartEvent::OverlaysChanged { overlays } if overlays.len() == 1 && !overlays[0].visible),
        "first event is the hidden overlay list"
    );
    assert_eq!(
        changed[1],
        ChartEvent::SelectionChanged {
            selected_overlay: None,
            selected_overlays: Vec::new(),
        },
        "second event clears the hidden selection"
    );
    assert_eq!(
        changed[2],
        ChartEvent::HistoryChanged {
            can_undo: true,
            can_redo: false,
            undo_depth: 5,
            redo_depth: 0,
        },
        "third event reports the new history depth"
    );
    assert!(
        cx.update(|_, cx| { view.update(cx, |view, cx| view.set_overlay_visible(id, true, cx)) })
    );
    let changed = take_events(&events);
    assert!(
        matches!(changed.as_slice(), [ChartEvent::OverlaysChanged { overlays }, ChartEvent::HistoryChanged { can_undo: true, can_redo: false, undo_depth: 6, redo_depth: 0 }] if overlays.len() == 1 && overlays[0].visible),
        "showing again emits the overlay list then history"
    );
    assert!(cx.update(|_, cx| { view.update(cx, |view, cx| view.select_overlay(id, cx)) }));
    let _ = take_events(&events);

    assert!(cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.set_overlay_tool(Some(OverlayKind::TrendLine), cx)
        })
    }));
    let changed = take_events(&events);
    assert_eq!(
        changed.len(),
        2,
        "activating a tool clears selection then changes tool: {changed:?}"
    );
    assert_eq!(
        changed[0],
        ChartEvent::SelectionChanged {
            selected_overlay: None,
            selected_overlays: Vec::new(),
        }
    );
    assert_eq!(
        changed[1],
        ChartEvent::OverlayToolChanged {
            tool: Some(OverlayKind::TrendLine)
        }
    );
    assert!(!cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.set_overlay_tool(Some(OverlayKind::TrendLine), cx)
        })
    }));
    assert!(
        take_events(&events).is_empty(),
        "setting the same tool is silent"
    );
    assert!(cx.update(|_, cx| { view.update(cx, |view, cx| view.set_overlay_tool(None, cx)) }));
    assert_eq!(
        take_events(&events),
        vec![ChartEvent::OverlayToolChanged { tool: None }]
    );

    assert!(cx.update(|_, cx| { view.update(cx, |view, cx| view.select_overlay(id, cx)) }));
    let _ = take_events(&events);
    assert!(cx.update(|_, cx| { view.update(cx, |view, cx| view.delete_selected_overlay(cx)) }));
    let changed = take_events(&events);
    assert_eq!(
        changed.len(),
        3,
        "delete emits empty list, cleared selection then history: {changed:?}"
    );
    assert!(
        matches!(&changed[0], ChartEvent::OverlaysChanged { overlays } if overlays.is_empty()),
        "first event contains the empty overlay list"
    );
    assert_eq!(
        changed[1],
        ChartEvent::SelectionChanged {
            selected_overlay: None,
            selected_overlays: Vec::new(),
        }
    );
    assert_eq!(
        changed[2],
        ChartEvent::HistoryChanged {
            can_undo: true,
            can_redo: false,
            undo_depth: 7,
            redo_depth: 0,
        }
    );

    let replacement = Overlay::new(OverlayId(7), OverlayKind::HorizontalLine, [anchor])
        .expect("valid replacement overlay");
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.replace_overlays(vec![replacement.clone()], cx)
        })
    })
    .expect("replace overlays succeeds");
    let changed = take_events(&events);
    match changed.as_slice() {
        [
            ChartEvent::OverlaysChanged { overlays },
            ChartEvent::HistoryChanged {
                can_undo: false,
                can_redo: false,
                undo_depth: 0,
                redo_depth: 0,
            },
        ] => {
            assert_eq!(overlays.as_slice(), std::slice::from_ref(&replacement));
        }
        other => panic!("replace emits new overlay list then cleared history, got {other:?}"),
    }

    assert!(cx.update(|_, cx| { view.update(cx, |view, cx| view.clear_overlays(cx)) }));
    let changed = take_events(&events);
    assert!(
        matches!(changed.as_slice(), [ChartEvent::OverlaysChanged { overlays }] if overlays.is_empty()),
        "clear emits one empty overlay list: {changed:?}"
    );
    assert!(!cx.update(|_, cx| { view.update(cx, |view, cx| view.clear_overlays(cx)) }));
    assert!(take_events(&events).is_empty(), "repeated clear is silent");
    assert!(
        !cx.update(|_, cx| { view.update(cx, |view, cx| view.select_overlay(OverlayId(999), cx)) })
    );
    assert!(
        take_events(&events).is_empty(),
        "failed selection is silent"
    );
    assert!(!cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.set_overlay_style(OverlayId(999), style, cx)
        })
    }));
    assert!(
        take_events(&events).is_empty(),
        "failed style update is silent"
    );
}
#[gpui::test]
fn listener_reports_window_resize_and_axis_layout_changes_without_replay(cx: &mut TestAppContext) {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    let listener = ChartEventListener::new().with_handler(move |event| {
        sink.lock().expect("event capture lock").push(event.clone());
    });
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(300),
            ChartConfig::single_pane(),
            klinegp_core::Theme::dark(),
            cx,
        )
    });
    draw(cx);
    assert!(
        cx.update(|_, cx| { view.update(cx, |view, _| view.set_event_listener(listener)) }),
        "install after the initial layout"
    );
    assert!(
        take_events(&events).is_empty(),
        "installation never replays history"
    );
    let initial_range = snapshot(cx, &view, |view| {
        view.visible_range(PaneId(0))
            .expect("visible range before resize")
    });

    cx.simulate_resize(size(px(700.0), px(480.0)));
    draw(cx);
    let changed = take_events(&events);
    let resized_range = snapshot(cx, &view, |view| {
        view.visible_range(PaneId(0))
            .expect("visible range after resize")
    });
    assert_ne!(
        resized_range, initial_range,
        "resize changes the visible range"
    );
    assert_eq!(
        changed.len(),
        1,
        "prepaint resize emits one visible-range event: {changed:?}"
    );
    match &changed[0] {
        ChartEvent::VisibleRangeChanged {
            viewport,
            auto_follow,
            range: event_range,
            bar_count,
        } => {
            assert_eq!(*event_range, Some(resized_range.clone()));
            assert_eq!(
                (*viewport, *auto_follow, *bar_count),
                snapshot(cx, &view, |view| (
                    view.viewport(),
                    view.state().auto_follow(),
                    view.series().len(),
                ))
            );
        }
        other => panic!("expected VisibleRangeChanged after resize, got {other:?}"),
    }

    let current = snapshot(cx, &view, |view| view.axis_layout_options());
    let options = klinegp_core::AxisLayoutOptions {
        y_axis_width: current.y_axis_width + 40.0,
        ..current
    };
    assert!(
        cx.update(|_, cx| {
            view.update(cx, |view, cx| view.set_axis_layout_options(options, cx))
        })
    );
    let changed = take_events(&events);
    let after_range = snapshot(cx, &view, |view| {
        view.visible_range(PaneId(0))
            .expect("visible range after axis layout change")
    });
    assert!(
        !changed.is_empty(),
        "axis layout emits visible-range events"
    );
    assert!(
        changed
            .iter()
            .all(|event| matches!(event, ChartEvent::VisibleRangeChanged { .. })),
        "only visible-range events are emitted: {changed:?}"
    );
    match changed.last().expect("last visible-range event") {
        ChartEvent::VisibleRangeChanged {
            viewport,
            auto_follow,
            range: event_range,
            bar_count,
        } => {
            assert_ne!(
                after_range, resized_range,
                "narrower plot changes the visible data range"
            );
            assert_eq!(*event_range, Some(after_range));
            assert_eq!(
                (*viewport, *auto_follow, *bar_count),
                snapshot(cx, &view, |view| (
                    view.viewport(),
                    view.state().auto_follow(),
                    view.series().len(),
                ))
            );
        }
        other => panic!("expected VisibleRangeChanged after layout change, got {other:?}"),
    }
}
