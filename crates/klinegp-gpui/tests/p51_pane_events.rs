#![cfg(feature = "gpui-test-support")]
//! P51 窗格事件：PanesChanged 的完整布局快照、分隔条拖动结束事件与开始/结束状态顺序。

use std::sync::{Arc, Mutex};

use gpui::{
    Entity, Modifiers, MouseButton, MouseExitEvent, Pixels, Point, TestAppContext,
    VisualTestContext, point, px,
};
use klinegp_core::{
    Bar, IndicatorKey, Pane, PaneId, Period, Point as CorePoint, PriceScaleMode, Series, Theme,
    YAxis, YAxisId, YAxisSide, divider_at,
};
use klinegp_gpui::{ChartConfig, ChartEvent, ChartEventListener, KLineChartView, PaneInsert};

const SYMBOL: &str = "P51-PANE-EVENTS";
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

fn screen_point(x: f64, y: f64) -> Point<Pixels> {
    point(px(x as f32), px(y as f32))
}

fn solved_layout(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
) -> klinegp_core::SolvedLayout {
    snapshot(cx, view, |view| {
        view.solved_layout()
            .expect("a draw must have cached a solved layout")
    })
}

fn hover_main_plot(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) {
    let solved = solved_layout(cx, view);
    let plot = solved.panes[0].plot;
    let at = screen_point(
        plot.left() + plot.width * 0.5,
        plot.top() + plot.height * 0.5,
    );
    cx.simulate_mouse_move(at, None, Modifiers::none());
    draw(cx);
    assert!(
        snapshot(cx, view, |view| view.state().crosshair().is_some()),
        "hovering the main plot must set a crosshair"
    );
}

fn divider_x(solved: &klinegp_core::SolvedLayout) -> f64 {
    solved.panes[0].plot.left() + solved.panes[0].plot.width * 0.5
}

fn divider_boundary(solved: &klinegp_core::SolvedLayout, index: usize) -> f64 {
    (solved.panes[index].outer.bottom() + solved.panes[index + 1].outer.top()) / 2.0
}

fn assert_single_panes_changed(
    events: &[ChartEvent],
    expected_panes: Vec<Pane>,
    expected_maximized: Option<PaneId>,
) {
    let changed: Vec<&ChartEvent> = events
        .iter()
        .filter(|event| matches!(event, ChartEvent::PanesChanged { .. }))
        .collect();
    assert_eq!(
        changed.len(),
        1,
        "expected exactly one PanesChanged, got {events:?}"
    );
    assert_eq!(
        changed[0],
        &ChartEvent::PanesChanged {
            panes: expected_panes,
            maximized: expected_maximized,
        }
    );
}

#[gpui::test]
fn pane_lifecycle_emits_full_panes_changed_once_and_ignores_axis_or_indicator_only_changes(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(300),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(cx);
    let (_listener, events) = install_listener(cx, &view);
    assert!(
        take_events(&events).is_empty(),
        "installing a listener must not replay history"
    );

    let (pane_id, indicator_id) = cx
        .update(|_, cx| {
            view.update(cx, |view, cx| {
                view.create_indicator_pane(IndicatorKey::ma(5), PaneInsert::End, cx)
            })
        })
        .expect("indicator pane should be created");
    assert_eq!(pane_id, PaneId(1));
    let layout = snapshot(cx, &view, |view| view.layout().clone());
    assert_eq!(
        layout.panes.len(),
        2,
        "payload must contain the full layout (main + indicator pane)"
    );
    assert_eq!(
        take_events(&events),
        vec![ChartEvent::PanesChanged {
            panes: layout.panes.clone(),
            maximized: None,
        }],
        "creating an indicator pane emits exactly one PanesChanged with the full layout"
    );

    assert!(cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.set_pane_height_ratio(PaneId(1), 0.3, cx)
        })
    }));
    let layout = snapshot(cx, &view, |view| view.layout().clone());
    assert_eq!(layout.panes[1].height_ratio, 0.3);
    assert_single_panes_changed(&take_events(&events), layout.panes.clone(), None);

    for invalid in [0.3_f64, 0.0, f64::NAN] {
        assert!(
            !cx.update(|_, cx| {
                view.update(cx, |view, cx| {
                    view.set_pane_height_ratio(PaneId(1), invalid, cx)
                })
            }),
            "ratio {invalid} must be rejected or be a no-op"
        );
        assert!(
            take_events(&events).is_empty(),
            "rejected/unchanged ratio {invalid} must not emit events"
        );
    }

    assert!(cx.update(|_, cx| {
        view.update(cx, |view, cx| view.set_pane_maximized(Some(PaneId(1)), cx))
    }));
    let layout = snapshot(cx, &view, |view| view.layout().clone());
    assert_eq!(
        layout.panes.len(),
        2,
        "payload remains the full layout while maximized"
    );
    assert_single_panes_changed(&take_events(&events), layout.panes, Some(PaneId(1)));

    assert!(cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.add_y_axis(
                PaneId(1),
                YAxis::new(YAxisId(1), YAxisSide::Right, PriceScaleMode::Linear),
                cx,
            )
        })
    }));
    assert!(cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.create_indicator(PaneId(0), IndicatorKey::ma(10), cx)
                .is_some()
        })
    }));
    let ignored = take_events(&events);
    assert!(
        ignored
            .iter()
            .all(|event| !matches!(event, ChartEvent::PanesChanged { .. })),
        "axis/indicator-only changes must not emit PanesChanged: {ignored:?}"
    );

    assert!(cx.update(|_, cx| { view.update(cx, |view, cx| view.set_pane_maximized(None, cx)) }));
    let layout = snapshot(cx, &view, |view| view.layout().clone());
    assert_single_panes_changed(&take_events(&events), layout.panes, None);

    assert!(
        cx.update(|_, cx| { view.update(cx, |view, cx| view.remove_indicator(indicator_id, cx)) })
    );
    let layout = snapshot(cx, &view, |view| view.layout().clone());
    assert_eq!(
        layout.panes.len(),
        1,
        "removing the only indicator must auto-remove its pane"
    );
    assert_single_panes_changed(&take_events(&events), layout.panes, None);

    let (recreated_pane, _recreated_indicator) = cx
        .update(|_, cx| {
            view.update(cx, |view, cx| {
                view.create_indicator_pane(IndicatorKey::ma(20), PaneInsert::End, cx)
            })
        })
        .expect("indicator pane should be recreated");
    let _ = take_events(&events);
    assert!(
        cx.update(|_, cx| { view.update(cx, |view, cx| view.remove_pane(recreated_pane, cx)) })
    );
    let layout = snapshot(cx, &view, |view| view.layout().clone());
    assert_eq!(layout.panes.len(), 1);
    assert_single_panes_changed(&take_events(&events), layout.panes, None);
}

#[gpui::test]
fn divider_drag_emits_panes_changed_then_one_divider_event_only_after_release(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(300), ChartConfig::default(), Theme::dark(), cx)
    });
    draw(cx);
    let (_listener, events) = install_listener(cx, &view);
    let _ = take_events(&events);
    hover_main_plot(cx, &view);
    let hover_events = take_events(&events);
    assert!(
        hover_events
            .iter()
            .any(|event| matches!(event, ChartEvent::CrosshairChanged { crosshair: Some(_) })),
        "hovering must report the crosshair: {hover_events:?}"
    );

    let solved = solved_layout(cx, &view);
    let x = divider_x(&solved);
    let boundary_y = divider_boundary(&solved, 0);
    assert_eq!(divider_at(&solved, CorePoint { x, y: boundary_y }), Some(0));
    let start = screen_point(x, boundary_y);
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(snapshot(cx, &view, |view| view.resizing_divider()), Some(0));
    assert_eq!(
        take_events(&events),
        vec![ChartEvent::CrosshairChanged { crosshair: None }],
        "starting the drag publishes the cleared crosshair immediately"
    );

    let lower = screen_point(x, boundary_y + 36.0);
    cx.simulate_mouse_move(lower, Some(MouseButton::Left), Modifiers::none());
    draw(cx);
    assert!(
        take_events(&events).is_empty(),
        "dragging must not emit PanesChanged before release"
    );

    cx.simulate_mouse_up(lower, MouseButton::Left, Modifiers::none());
    draw(cx);
    let layout = snapshot(cx, &view, |view| view.layout().clone());
    assert_eq!(
        take_events(&events),
        vec![
            ChartEvent::PanesChanged {
                panes: layout.panes.clone(),
                maximized: None,
            },
            ChartEvent::PaneDividerDragged {
                divider_index: 0,
                left: PaneId(0),
                right: PaneId(1),
            },
        ],
        "release emits PanesChanged then one PaneDividerDragged"
    );
    assert_eq!(snapshot(cx, &view, |view| view.resizing_divider()), None);

    let solved = solved_layout(cx, &view);
    let x = divider_x(&solved);
    let boundary_y = divider_boundary(&solved, 1);
    assert_eq!(divider_at(&solved, CorePoint { x, y: boundary_y }), Some(1));
    assert!(
        snapshot(cx, &view, |view| view.state().crosshair().is_none()),
        "crosshair is already None before the second drag"
    );
    let start = screen_point(x, boundary_y);
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(snapshot(cx, &view, |view| view.resizing_divider()), Some(1));
    assert!(
        take_events(&events).is_empty(),
        "starting a drag without transient changes emits nothing"
    );
    cx.simulate_mouse_up(start, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(
        take_events(&events),
        vec![ChartEvent::PaneDividerDragged {
            divider_index: 1,
            left: PaneId(1),
            right: PaneId(2),
        }],
        "a no-movement drag emits only PaneDividerDragged, no PanesChanged"
    );
}

#[gpui::test]
fn divider_drag_ended_by_exit_or_blur_emits_same_events_once(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(300), ChartConfig::default(), Theme::dark(), cx)
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    draw(cx);
    let (_listener, events) = install_listener(cx, &view);
    let _ = take_events(&events);
    hover_main_plot(cx, &view);
    let _ = take_events(&events);

    let solved = solved_layout(cx, &view);
    let x = divider_x(&solved);
    let boundary_y = divider_boundary(&solved, 0);
    assert_eq!(divider_at(&solved, CorePoint { x, y: boundary_y }), Some(0));
    let start = screen_point(x, boundary_y);
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(snapshot(cx, &view, |view| view.resizing_divider()), Some(0));
    let _ = take_events(&events);
    let moved = screen_point(x, boundary_y + 20.0);
    cx.simulate_mouse_move(moved, Some(MouseButton::Left), Modifiers::none());
    draw(cx);
    assert!(
        take_events(&events).is_empty(),
        "drag movement must not emit before the drag ends"
    );

    cx.simulate_event(MouseExitEvent {
        position: moved,
        pressed_button: Some(MouseButton::Left),
        modifiers: Modifiers::none(),
    });
    draw(cx);
    let layout = snapshot(cx, &view, |view| view.layout().clone());
    assert_eq!(
        take_events(&events),
        vec![
            ChartEvent::PanesChanged {
                panes: layout.panes,
                maximized: None,
            },
            ChartEvent::PaneDividerDragged {
                divider_index: 0,
                left: PaneId(0),
                right: PaneId(1),
            },
        ],
        "mouse exit ends the drag with one PanesChanged + one PaneDividerDragged batch"
    );
    assert!(
        !cx.update(|window, _| window.captured_hitbox().is_some()),
        "mouse exit must release pointer capture"
    );
    assert_eq!(snapshot(cx, &view, |view| view.resizing_divider()), None);

    let solved = solved_layout(cx, &view);
    let x = divider_x(&solved);
    let boundary_y = divider_boundary(&solved, 0);
    assert_eq!(divider_at(&solved, CorePoint { x, y: boundary_y }), Some(0));
    let start = screen_point(x, boundary_y);
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(snapshot(cx, &view, |view| view.resizing_divider()), Some(0));
    let _ = take_events(&events);
    let moved = screen_point(x, boundary_y + 20.0);
    cx.simulate_mouse_move(moved, Some(MouseButton::Left), Modifiers::none());
    draw(cx);
    assert!(
        take_events(&events).is_empty(),
        "drag movement must not emit before blur ends the drag"
    );

    cx.update(|window, cx| window.blur(cx));
    draw(cx);
    let layout = snapshot(cx, &view, |view| view.layout().clone());
    assert_eq!(
        take_events(&events),
        vec![
            ChartEvent::PanesChanged {
                panes: layout.panes,
                maximized: None,
            },
            ChartEvent::PaneDividerDragged {
                divider_index: 0,
                left: PaneId(0),
                right: PaneId(1),
            },
        ],
        "blur ends the drag with the same single batch of events"
    );
    assert_eq!(snapshot(cx, &view, |view| view.resizing_divider()), None);
    assert!(
        !cx.update(|window, _| window.captured_hitbox().is_some()),
        "blur must release pointer capture"
    );
}
