#![cfg(feature = "gpui-test-support")]
//! P52 ViewportAction：程序化/手势视口动作的 pane、kind、顺序与静默路径。

use std::sync::{Arc, Mutex};

use gpui::{Entity, TestAppContext, VisualTestContext};
use klinegp_core::{
    Bar, InputEvent, Key, Modifiers, MouseButton, PaneId, Period, Point as CorePoint, Rect, Series,
    Theme, Viewport,
};
use klinegp_gpui::{
    ChartConfig, ChartEvent, ChartEventListener, KLineChartView, ViewportActionKind,
};

const SYMBOL: &str = "P52-VIEWPORT-ACTIONS";
const BASE_TS: i64 = 1_704_067_200_000;
const STEP_MS: i64 = 60_000;
/// 合法范围中段的安全右边界：四 pane 布局下位于 clamp 内，且与各动作目标不同。
const MIDDLE_RIGHT: f64 = 200.0;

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

fn open_view(cx: &mut TestAppContext) -> (Entity<KLineChartView>, &mut VisualTestContext) {
    cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(300),
            ChartConfig {
                bar_width: 8.0,
                ..ChartConfig::default()
            },
            Theme::dark(),
            cx,
        )
    })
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

fn plot_center(plot: Rect) -> CorePoint {
    CorePoint {
        x: plot.left() + plot.width * 0.5,
        y: plot.top() + plot.height * 0.5,
    }
}

fn middle_viewport(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Viewport {
    Viewport {
        right: MIDDLE_RIGHT,
        ..snapshot(cx, view, |view| view.viewport())
    }
}

/// 用 set_viewport 重置到中段并清空事件；重置本身绝不产生 ViewportAction。
fn reset_viewport(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    events: &Arc<Mutex<Vec<ChartEvent>>>,
) {
    let middle = middle_viewport(cx, view);
    cx.update(|_, cx| {
        view.update(cx, |view, cx| view.set_viewport(middle, cx));
    });
    let reset = take_events(events);
    assert!(
        reset
            .iter()
            .all(|event| !matches!(event, ChartEvent::ViewportAction { .. })),
        "set_viewport reset must not emit ViewportAction: {reset:?}"
    );
    assert_eq!(
        snapshot(cx, view, |view| view.viewport()),
        middle,
        "reset viewport must land on the middle segment"
    );
}

fn assert_no_viewport_action(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    events: &Arc<Mutex<Vec<ChartEvent>>>,
    label: &str,
    call: impl FnOnce(&mut VisualTestContext, &Entity<KLineChartView>) -> bool,
) {
    let before = snapshot(cx, view, |view| view.viewport());
    let returned = call(cx, view);
    assert!(!returned, "{label}: expected false");
    assert_eq!(
        snapshot(cx, view, |view| view.viewport()),
        before,
        "{label}: viewport must not change"
    );
    let emitted = take_events(events);
    assert!(
        emitted
            .iter()
            .all(|event| !matches!(event, ChartEvent::ViewportAction { .. })),
        "{label}: must not emit ViewportAction: {emitted:?}"
    );
    assert!(
        emitted.is_empty(),
        "{label}: expected no events: {emitted:?}"
    );
}

fn assert_viewport_action(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    events: &Arc<Mutex<Vec<ChartEvent>>>,
    pane: PaneId,
    kind: ViewportActionKind,
    call: impl FnOnce(&mut VisualTestContext, &Entity<KLineChartView>) -> bool,
) {
    reset_viewport(cx, view, events);
    let before = snapshot(cx, view, |view| view.viewport());
    let returned = call(cx, view);
    assert!(returned, "viewport API must report an actual change");
    let after = snapshot(cx, view, |view| view.viewport());
    assert_ne!(
        after, before,
        "viewport API must actually change the viewport"
    );
    let emitted = take_events(events);
    assert_eq!(
        emitted.len(),
        2,
        "expected exactly [VisibleRangeChanged, ViewportAction]: {emitted:?}"
    );
    assert!(
        matches!(emitted[0], ChartEvent::VisibleRangeChanged { .. }),
        "first event must be VisibleRangeChanged: {emitted:?}"
    );
    assert_eq!(
        emitted[1],
        ChartEvent::ViewportAction {
            pane,
            kind,
            viewport: after,
        },
        "second event must carry the exact pane, kind and current viewport"
    );
}

#[gpui::test]
fn programmatic_viewport_apis_emit_kind_and_explicit_pane(cx: &mut TestAppContext) {
    let (view, cx) = open_view(cx);
    draw(cx);
    assert_eq!(
        solved_layout(cx, &view).panes.len(),
        4,
        "default analysis layout has four panes"
    );
    let (_listener, events) = install_listener(cx, &view);

    assert_viewport_action(
        cx,
        &view,
        &events,
        PaneId(0),
        ViewportActionKind::Scroll,
        |cx, view| {
            cx.update(|_, cx| {
                view.update(cx, |view, cx| view.scroll_by_distance(PaneId(0), -30.0, cx))
            })
        },
    );
    assert_viewport_action(
        cx,
        &view,
        &events,
        PaneId(1),
        ViewportActionKind::Scroll,
        |cx, view| {
            cx.update(|_, cx| {
                view.update(cx, |view, cx| {
                    view.scroll_to_data_index(PaneId(1), 20.0, cx)
                })
            })
        },
    );
    assert_viewport_action(
        cx,
        &view,
        &events,
        PaneId(2),
        ViewportActionKind::Scroll,
        |cx, view| {
            cx.update(|_, cx| {
                view.update(cx, |view, cx| {
                    view.scroll_to_timestamp(PaneId(2), (BASE_TS + 40 * STEP_MS) as f64, cx)
                })
            })
        },
    );
    let pane3_center_x = snapshot(cx, &view, |view| {
        let plot = view.solved_layout().expect("layout after draw").panes[3].plot;
        plot.left() + plot.width * 0.5
    });
    assert_viewport_action(
        cx,
        &view,
        &events,
        PaneId(3),
        ViewportActionKind::Zoom,
        move |cx, view| {
            cx.update(|_, cx| {
                view.update(cx, |view, cx| {
                    view.zoom_at_coordinate(PaneId(3), 1.25, pane3_center_x, cx)
                })
            })
        },
    );
    assert_viewport_action(
        cx,
        &view,
        &events,
        PaneId(1),
        ViewportActionKind::Zoom,
        |cx, view| {
            cx.update(|_, cx| {
                view.update(cx, |view, cx| {
                    view.zoom_at_data_index(PaneId(1), 1.25, 20.0, cx)
                })
            })
        },
    );
    assert_viewport_action(
        cx,
        &view,
        &events,
        PaneId(2),
        ViewportActionKind::Zoom,
        |cx, view| {
            cx.update(|_, cx| {
                view.update(cx, |view, cx| {
                    view.zoom_at_timestamp(PaneId(2), 1.25, (BASE_TS + 40 * STEP_MS) as f64, cx)
                })
            })
        },
    );
    assert_viewport_action(
        cx,
        &view,
        &events,
        PaneId(0),
        ViewportActionKind::Scroll,
        |cx, view| cx.update(|_, cx| view.update(cx, |view, cx| view.scroll_to_real_time(cx))),
    );
}

#[gpui::test]
fn user_gestures_report_hit_down_and_first_visible_pane(cx: &mut TestAppContext) {
    let (view, cx) = open_view(cx);
    draw(cx);
    let (_listener, events) = install_listener(cx, &view);
    let solved = solved_layout(cx, &view);
    assert_eq!(
        solved.panes.len(),
        4,
        "default analysis layout has four panes"
    );
    let pane0_center = plot_center(solved.panes[0].plot);
    let pane1_center = plot_center(solved.panes[1].plot);

    // 滚轮：pane 取指针命中的 pane 1。
    reset_viewport(cx, &view, &events);
    let before = snapshot(cx, &view, |view| view.viewport());
    let consumed = cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.handle_input_event(
                InputEvent::Wheel {
                    pos: pane1_center,
                    delta_x: 0.0,
                    delta_y: -30.0,
                },
                cx,
            )
        })
    });
    assert!(consumed, "wheel over pane 1 plot is consumed");
    let after = snapshot(cx, &view, |view| view.viewport());
    assert_ne!(after, before, "wheel zoom changes the viewport");
    let emitted = take_events(&events);
    assert_eq!(
        emitted.len(),
        2,
        "wheel emits exactly [VisibleRangeChanged, ViewportAction]: {emitted:?}"
    );
    assert!(
        matches!(emitted[0], ChartEvent::VisibleRangeChanged { .. }),
        "first event must be VisibleRangeChanged: {emitted:?}"
    );
    assert_eq!(
        emitted[1],
        ChartEvent::ViewportAction {
            pane: PaneId(1),
            kind: ViewportActionKind::Zoom,
            viewport: after,
        },
        "wheel action belongs to the pane under the pointer"
    );

    // 键盘：pane 取生效布局第一个可见 pane（默认 PaneId(0)）。
    for (key, kind) in [
        (Key::Plus, ViewportActionKind::Zoom),
        (Key::ArrowLeft, ViewportActionKind::Scroll),
    ] {
        reset_viewport(cx, &view, &events);
        let before = snapshot(cx, &view, |view| view.viewport());
        let consumed = cx.update(|_, cx| {
            view.update(cx, |view, cx| {
                view.handle_input_event(
                    InputEvent::Key {
                        key,
                        modifiers: Modifiers::default(),
                    },
                    cx,
                )
            })
        });
        assert!(consumed, "{key:?} is consumed");
        let after = snapshot(cx, &view, |view| view.viewport());
        assert_ne!(after, before, "{key:?} changes the viewport");
        let emitted = take_events(&events);
        assert_eq!(
            emitted.len(),
            2,
            "{key:?} emits exactly [VisibleRangeChanged, ViewportAction]: {emitted:?}"
        );
        assert!(
            matches!(emitted[0], ChartEvent::VisibleRangeChanged { .. }),
            "{key:?}: first event must be VisibleRangeChanged: {emitted:?}"
        );
        assert_eq!(
            emitted[1],
            ChartEvent::ViewportAction {
                pane: PaneId(0),
                kind,
                viewport: after,
            },
            "{key:?}: action belongs to the first visible pane"
        );
    }

    // 最大化 PaneId(2) 后键盘动作归属 PaneId(2)，不是 PaneId(0)。
    assert!(cx.update(|_, cx| {
        view.update(cx, |view, cx| view.set_pane_maximized(Some(PaneId(2)), cx))
    }));
    draw(cx);
    reset_viewport(cx, &view, &events);
    let before = snapshot(cx, &view, |view| view.viewport());
    let consumed = cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.handle_input_event(
                InputEvent::Key {
                    key: Key::Plus,
                    modifiers: Modifiers::default(),
                },
                cx,
            )
        })
    });
    assert!(consumed, "plus key is consumed after maximize");
    let after = snapshot(cx, &view, |view| view.viewport());
    assert_ne!(
        after, before,
        "plus key changes the viewport after maximize"
    );
    let emitted = take_events(&events);
    assert_eq!(
        emitted.len(),
        2,
        "maximized plus emits exactly two events: {emitted:?}"
    );
    assert!(
        matches!(emitted[0], ChartEvent::VisibleRangeChanged { .. }),
        "first event must be VisibleRangeChanged: {emitted:?}"
    );
    assert_eq!(
        emitted[1],
        ChartEvent::ViewportAction {
            pane: PaneId(2),
            kind: ViewportActionKind::Zoom,
            viewport: after,
        },
        "maximized keyboard action belongs to the maximized pane"
    );

    // 恢复四 pane 布局后验证 pan 归属按下 pane 且顺序固定。
    assert!(cx.update(|_, cx| { view.update(cx, |view, cx| view.set_pane_maximized(None, cx)) }));
    draw(cx);
    reset_viewport(cx, &view, &events);
    let solved = solved_layout(cx, &view);
    let pane1_plot = solved.panes[1].plot;
    let down = plot_center(pane1_plot);
    let drag_pos = CorePoint {
        x: down.x - 20.0,
        y: pane0_center.y,
    };

    let hovered = cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.handle_input_event(
                InputEvent::MouseMove {
                    pos: down,
                    pressed: None,
                },
                cx,
            )
        })
    });
    assert!(hovered, "hover inside pane 1 plot is consumed");
    assert!(
        snapshot(cx, &view, |view| view.state().crosshair().is_some()),
        "hover sets a crosshair"
    );
    let hover_events = take_events(&events);
    assert!(
        hover_events
            .iter()
            .all(|event| matches!(event, ChartEvent::CrosshairChanged { .. })),
        "hover only reports crosshair state: {hover_events:?}"
    );

    let pressed = cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.handle_input_event(
                InputEvent::MouseDown {
                    pos: down,
                    button: MouseButton::Left,
                    modifiers: Default::default(),
                },
                cx,
            )
        })
    });
    assert!(pressed, "left press in pane 1 starts a pending pan");
    take_events(&events);

    let before = snapshot(cx, &view, |view| view.viewport());
    let dragged = cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.handle_input_event(
                InputEvent::MouseMove {
                    pos: drag_pos,
                    pressed: Some(MouseButton::Left),
                },
                cx,
            )
        })
    });
    assert!(dragged, "left drag past the threshold is consumed");
    let after = snapshot(cx, &view, |view| view.viewport());
    assert_ne!(after, before, "drag changes the viewport");
    let emitted = take_events(&events);
    assert_eq!(
        emitted.len(),
        3,
        "pan emits exactly three events: {emitted:?}"
    );
    assert!(
        matches!(emitted[0], ChartEvent::VisibleRangeChanged { .. }),
        "first event must be VisibleRangeChanged: {emitted:?}"
    );
    assert_eq!(
        emitted[1],
        ChartEvent::CrosshairChanged { crosshair: None },
        "second event clears the crosshair: {emitted:?}"
    );
    assert_eq!(
        emitted[2],
        ChartEvent::ViewportAction {
            pane: PaneId(1),
            kind: ViewportActionKind::Scroll,
            viewport: after,
        },
        "pan action belongs to the pane hit at mouse down"
    );
}

#[gpui::test]
fn set_viewport_and_noop_paths_emit_no_viewport_action(cx: &mut TestAppContext) {
    let (view, cx) = open_view(cx);
    draw(cx);
    let (_listener, events) = install_listener(cx, &view);

    // set_viewport 改变视口时只发 VisibleRangeChanged。
    let before = snapshot(cx, &view, |view| view.viewport());
    let middle = Viewport {
        right: MIDDLE_RIGHT,
        ..before
    };
    assert_ne!(middle, before, "middle differs from the initial right edge");
    cx.update(|_, cx| {
        view.update(cx, |view, cx| view.set_viewport(middle, cx));
    });
    let emitted = take_events(&events);
    assert_eq!(
        emitted.len(),
        1,
        "set_viewport emits only VisibleRangeChanged: {emitted:?}"
    );
    assert!(
        matches!(emitted[0], ChartEvent::VisibleRangeChanged { .. }),
        "set_viewport event must be VisibleRangeChanged: {emitted:?}"
    );
    assert_eq!(
        snapshot(cx, &view, |view| view.viewport()),
        middle,
        "set_viewport applies the middle viewport"
    );

    // 程序化 no-op：零位移、1.0 缩放、未知 pane、NaN 参数。
    assert_no_viewport_action(cx, &view, &events, "scroll_by_distance 0", |cx, view| {
        cx.update(|_, cx| view.update(cx, |view, cx| view.scroll_by_distance(PaneId(0), 0.0, cx)))
    });
    assert_no_viewport_action(
        cx,
        &view,
        &events,
        "zoom_at_data_index factor 1.0",
        |cx, view| {
            cx.update(|_, cx| {
                view.update(cx, |view, cx| {
                    view.zoom_at_data_index(PaneId(0), 1.0, 20.0, cx)
                })
            })
        },
    );
    assert_no_viewport_action(cx, &view, &events, "unknown pane scroll", |cx, view| {
        cx.update(|_, cx| {
            view.update(cx, |view, cx| {
                view.scroll_by_distance(PaneId(99), -30.0, cx)
            })
        })
    });
    assert_no_viewport_action(
        cx,
        &view,
        &events,
        "unknown pane zoom at coordinate",
        |cx, view| {
            cx.update(|_, cx| {
                view.update(cx, |view, cx| {
                    view.zoom_at_coordinate(PaneId(99), 1.25, 100.0, cx)
                })
            })
        },
    );
    assert_no_viewport_action(
        cx,
        &view,
        &events,
        "unknown pane zoom at data index",
        |cx, view| {
            cx.update(|_, cx| {
                view.update(cx, |view, cx| {
                    view.zoom_at_data_index(PaneId(99), 1.25, 20.0, cx)
                })
            })
        },
    );
    assert_no_viewport_action(cx, &view, &events, "NaN scroll distance", |cx, view| {
        cx.update(|_, cx| {
            view.update(cx, |view, cx| {
                view.scroll_by_distance(PaneId(0), f64::NAN, cx)
            })
        })
    });
    assert_no_viewport_action(cx, &view, &events, "NaN scroll data index", |cx, view| {
        cx.update(|_, cx| {
            view.update(cx, |view, cx| {
                view.scroll_to_data_index(PaneId(0), f64::NAN, cx)
            })
        })
    });
    assert_no_viewport_action(cx, &view, &events, "NaN zoom factor", |cx, view| {
        cx.update(|_, cx| {
            view.update(cx, |view, cx| {
                view.zoom_at_data_index(PaneId(0), f64::NAN, 20.0, cx)
            })
        })
    });
    assert_no_viewport_action(cx, &view, &events, "NaN zoom anchor", |cx, view| {
        cx.update(|_, cx| {
            view.update(cx, |view, cx| {
                view.zoom_at_coordinate(PaneId(0), 1.25, f64::NAN, cx)
            })
        })
    });

    let solved = solved_layout(cx, &view);
    let pane0_plot = solved.panes[0].plot;
    let pane1_center = plot_center(solved.panes[1].plot);
    let outside_plot = CorePoint {
        x: pane0_plot.right() + 10.0,
        y: pane0_plot.top() + pane0_plot.height * 0.5,
    };
    assert_no_viewport_action(
        cx,
        &view,
        &events,
        "wheel outside every pane plot",
        |cx, view| {
            cx.update(|_, cx| {
                view.update(cx, |view, cx| {
                    view.handle_input_event(
                        InputEvent::Wheel {
                            pos: outside_plot,
                            delta_x: 0.0,
                            delta_y: -30.0,
                        },
                        cx,
                    )
                })
            })
        },
    );
    assert_no_viewport_action(cx, &view, &events, "wheel with zero delta_y", |cx, view| {
        cx.update(|_, cx| {
            view.update(cx, |view, cx| {
                view.handle_input_event(
                    InputEvent::Wheel {
                        pos: pane1_center,
                        delta_x: 0.0,
                        delta_y: 0.0,
                    },
                    cx,
                )
            })
        })
    });
    assert_no_viewport_action(
        cx,
        &view,
        &events,
        "ordinary key with no action",
        |cx, view| {
            cx.update(|_, cx| {
                view.update(cx, |view, cx| {
                    view.handle_input_event(
                        InputEvent::Key {
                            key: Key::Enter,
                            modifiers: Modifiers::default(),
                        },
                        cx,
                    )
                })
            })
        },
    );

    // 关闭 zoom_enabled：滚轮与 Plus 返回 false 且无事件。
    assert!(cx.update(|_, cx| view.update(cx, |view, _| view.set_zoom_enabled(false))));
    for (label, event) in [
        (
            "wheel while zoom disabled",
            InputEvent::Wheel {
                pos: pane1_center,
                delta_x: 0.0,
                delta_y: -30.0,
            },
        ),
        (
            "plus while zoom disabled",
            InputEvent::Key {
                key: Key::Plus,
                modifiers: Modifiers::default(),
            },
        ),
    ] {
        assert_no_viewport_action(cx, &view, &events, label, |cx, view| {
            cx.update(|_, cx| view.update(cx, |view, cx| view.handle_input_event(event, cx)))
        });
    }
    assert!(cx.update(|_, cx| view.update(cx, |view, _| view.set_zoom_enabled(true))));

    // 关闭 scroll_enabled：ArrowLeft 与左键按下返回 false 且无事件。
    assert!(cx.update(|_, cx| view.update(cx, |view, _| view.set_scroll_enabled(false))));
    for (label, event) in [
        (
            "arrow while scroll disabled",
            InputEvent::Key {
                key: Key::ArrowLeft,
                modifiers: Modifiers::default(),
            },
        ),
        (
            "left press while scroll disabled",
            InputEvent::MouseDown {
                pos: pane1_center,
                button: MouseButton::Left,
                modifiers: Default::default(),
            },
        ),
    ] {
        assert_no_viewport_action(cx, &view, &events, label, |cx, view| {
            cx.update(|_, cx| view.update(cx, |view, cx| view.handle_input_event(event, cx)))
        });
    }
    assert!(cx.update(|_, cx| view.update(cx, |view, _| view.set_scroll_enabled(true))));

    // 已在右端时 scroll_to_real_time 不发事件。
    let moved = cx.update(|_, cx| view.update(cx, |view, cx| view.scroll_to_real_time(cx)));
    assert!(moved, "first scroll_to_real_time moves to the right end");
    take_events(&events);
    let before = snapshot(cx, &view, |view| view.viewport());
    let returned = cx.update(|_, cx| view.update(cx, |view, cx| view.scroll_to_real_time(cx)));
    assert!(!returned, "already at the right end reports no change");
    assert_eq!(
        snapshot(cx, &view, |view| view.viewport()),
        before,
        "right-end viewport unchanged"
    );
    let emitted = take_events(&events);
    assert!(
        emitted.is_empty(),
        "scroll_to_real_time at the right end emits nothing: {emitted:?}"
    );
}
