#![cfg(feature = "gpui-test-support")]
//! 事件标记的 View 存储、公开 API、事务性替换与场景缓存接线。

use std::sync::{Arc, Mutex};

use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px};
use klinegp_core::{
    Bar, ChartMarker, DataPoint, Layer, MarkerAnchor, MarkerDetail, MarkerError, MarkerId,
    MarkerSide, MarkerStyle, Overlay, OverlayId, OverlayKind, PaneId, Period, Prim, Scene, Series,
    SymbolId, TOOLTIP_CORNER_RADIUS, Theme, y_to_price,
};
use klinegp_gpui::{ChartConfig, ChartEvent, KLineChartView};

const BASE_TS: i64 = 1_704_067_200_000;
const STEP_MS: i64 = 60_000;

fn make_series(count: usize) -> Series {
    let bars: Vec<Bar> = (0..count)
        .map(|i| {
            let open = 1200.0 + (i % 17) as f64 * 0.4 + i as f64 * 0.02;
            let close = open + if i.is_multiple_of(2) { 0.35 } else { -0.15 };
            Bar {
                ts: BASE_TS + i as i64 * STEP_MS,
                open,
                high: open.max(close) + 0.2,
                low: open.min(close) - 0.2,
                close,
                volume: 1000.0 + i as f64,
            }
        })
        .collect();
    Series::from_closed(SymbolId("EVENT-MARKERS".to_owned()), Period::Min1, bars)
        .expect("valid deterministic series")
}

fn anchor(index: usize, side: MarkerSide) -> MarkerAnchor {
    MarkerAnchor::Bar {
        time_ms: (BASE_TS + index as i64 * STEP_MS) as f64,
        side,
    }
}

fn marker(id: u64, index: usize, side: MarkerSide, label: &str, with_detail: bool) -> ChartMarker {
    let marker = ChartMarker::new(MarkerId(id), anchor(index, side), label).expect("valid marker");
    if with_detail {
        marker.with_detail(MarkerDetail {
            title: Some(format!("{label} 标题")),
            summary: Some(format!("{label} 摘要")),
            lines: vec![format!("{label} 详情一"), format!("{label} 详情二")],
        })
    } else {
        marker
    }
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
}

fn scene(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> Arc<Scene> {
    cx.update(|_, cx| {
        view.read_with(cx, |view, _| {
            view.scene_for_tests().expect("scene cached after draw")
        })
    })
}

fn marker_texts(scene: &Scene) -> Vec<String> {
    scene
        .prims
        .iter()
        .filter(|item| item.layer == Layer::Marker)
        .filter_map(|item| match &item.prim {
            Prim::Text { text, .. } => Some(text.to_string()),
            _ => None,
        })
        .collect()
}

fn marker_prims(scene: &Scene) -> usize {
    scene
        .prims
        .iter()
        .filter(|item| item.layer == Layer::Marker)
        .count()
}

#[gpui::test]
fn markers_api_is_ordered_atomic_noop_and_clear_is_idempotent(cx: &mut TestAppContext) {
    let (view, mut cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(80),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(&mut cx);

    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            assert!(view.markers().is_empty());
            assert_eq!(view.hovered_marker(), None);
            assert_eq!(view.active_marker(), None);
            assert!(!view.clear_markers(cx), "already empty is a no-op");
            assert!(
                !view.dismiss_marker_detail(cx),
                "no active detail to dismiss"
            );
        });
    });

    let first = vec![
        marker(1, 65, MarkerSide::Above, "事件 A", true),
        marker(2, 72, MarkerSide::Below, "事件 B", false),
    ];
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            assert_eq!(view.replace_markers(first.clone(), cx), Ok(()));
            assert_eq!(view.markers(), first.as_slice(), "host order is kept");
            assert_eq!(view.hovered_marker(), None);
            assert_eq!(view.active_marker(), None);
            assert_eq!(
                view.replace_markers(first.clone(), cx),
                Ok(()),
                "same list is an accepted no-op"
            );
            assert_eq!(view.markers(), first.as_slice());
            // invalid label via raw struct -> whole replacement rejected
            let invalid = ChartMarker {
                id: MarkerId(9),
                anchor: anchor(60, MarkerSide::Above),
                label: "   ".to_owned(),
                style: MarkerStyle { color_index: 0 },
                detail: None,
            };
            let err = view.replace_markers(vec![invalid], cx).unwrap_err();
            assert_eq!(err, MarkerError::InvalidLabel);
            assert_eq!(view.markers(), first.as_slice(), "failed replace is atomic");
            assert_eq!(view.hovered_marker(), None);
            assert_eq!(view.active_marker(), None);

            let mut duplicate = first.clone();
            duplicate.push(marker(1, 60, MarkerSide::Above, "重复", false));
            let err = view.replace_markers(duplicate, cx).unwrap_err();
            assert_eq!(err, MarkerError::DuplicateId { id: MarkerId(1) });
            assert_eq!(view.markers(), first.as_slice());
        });
    });

    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            assert!(view.clear_markers(cx));
            assert!(view.markers().is_empty());
            assert_eq!(view.hovered_marker(), None);
            assert_eq!(view.active_marker(), None);
            assert!(!view.clear_markers(cx), "second clear is a no-op");
        });
    });
}

#[gpui::test]
fn replacing_markers_updates_scene_cache_bubbles_and_clear_removes_them(cx: &mut TestAppContext) {
    let (view, mut cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(80),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(&mut cx);
    let base = scene(&mut cx, &view);
    assert_eq!(
        marker_prims(&base),
        0,
        "no marker host => no marker scene prims"
    );

    let first = vec![
        marker(1, 65, MarkerSide::Above, "事件 A", true),
        marker(2, 72, MarkerSide::Below, "事件 B", false),
    ];
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.replace_markers(first, cx).expect("valid markers");
        });
    });
    draw(&mut cx);
    let scene_a = scene(&mut cx, &view);
    let texts_a = marker_texts(&scene_a);
    assert!(texts_a.iter().any(|text| text == "事件 A"), "{texts_a:?}");
    assert!(texts_a.iter().any(|text| text == "事件 B"), "{texts_a:?}");
    assert_eq!(
        marker_prims(&scene_a),
        texts_a.len() * 2,
        "one quad and one text per bubble"
    );
    assert!(
        scene_a
            .prims
            .iter()
            .filter(|item| item.layer == Layer::Marker)
            .all(|item| item.clip.is_some()),
        "marker prims are clipped to the main plot"
    );

    // Same list is a no-op: cache keeps the very same Arc after the next draw.
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.replace_markers(view.markers().to_vec(), cx)
                .expect("same list is valid");
        });
    });
    draw(&mut cx);
    let scene_same = scene(&mut cx, &view);
    assert!(
        Arc::ptr_eq(&scene_a, &scene_same),
        "same markers must not rebuild the scene"
    );

    // Invalid replacement is atomic and does not invalidate the cache either.
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            let invalid = ChartMarker {
                id: MarkerId(7),
                anchor: anchor(65, MarkerSide::Above),
                label: "bad\ntext".to_owned(),
                style: MarkerStyle { color_index: 0 },
                detail: None,
            };
            assert!(view.replace_markers(vec![invalid], cx).is_err());
        });
    });
    draw(&mut cx);
    let scene_unchanged = scene(&mut cx, &view);
    assert!(Arc::ptr_eq(&scene_a, &scene_unchanged));

    // Replacing content changes the drawn labels and rebuilds the scene.
    let second = vec![marker(3, 68, MarkerSide::Above, "事件 C", true)];
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.replace_markers(second, cx).expect("valid markers");
        });
    });
    draw(&mut cx);
    let scene_b = scene(&mut cx, &view);
    assert!(!Arc::ptr_eq(&scene_a, &scene_b));
    let texts_b = marker_texts(&scene_b);
    assert!(texts_b.iter().any(|text| text == "事件 C"), "{texts_b:?}");
    assert!(!texts_b.iter().any(|text| text == "事件 A"), "{texts_b:?}");

    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            assert!(view.clear_markers(cx));
        });
    });
    draw(&mut cx);
    let scene_cleared = scene(&mut cx, &view);
    assert_eq!(marker_prims(&scene_cleared), 0);
    assert_eq!(view_scene_texts(&scene_cleared), 0);
}

type EventLog = Arc<Mutex<Vec<ChartEvent>>>;

fn subscribe(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> EventLog {
    let log: EventLog = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&log);
    cx.update(|_, cx| {
        view.update(cx, |view, _| {
            let _ = view.subscribe_chart_events(move |event| {
                sink.lock().expect("event log").push(event.clone());
            });
        });
    });
    log
}

fn take_events(log: &EventLog) -> Vec<ChartEvent> {
    std::mem::take(&mut *log.lock().expect("event log"))
}

#[gpui::test]
fn marker_list_events_are_emitted_only_on_actual_replacement(cx: &mut TestAppContext) {
    let (view, mut cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(80),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    let log = subscribe(&mut cx, &view);
    assert!(
        take_events(&log).is_empty(),
        "installing a listener is not an event"
    );

    let first = vec![
        marker(1, 65, MarkerSide::Above, "事件 A", true),
        marker(2, 72, MarkerSide::Below, "事件 B", false),
    ];
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.replace_markers(first.clone(), cx)
                .expect("valid markers");
        });
    });
    assert_eq!(
        take_events(&log),
        vec![ChartEvent::MarkersChanged {
            markers: first.clone()
        }]
    );

    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.replace_markers(first.clone(), cx).expect("no-op");
            assert_eq!(view.replace_markers(first.clone(), cx), Ok(()));
        });
    });
    assert!(take_events(&log).is_empty(), "same list is not an event");

    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            assert!(view.clear_markers(cx));
        });
    });
    assert_eq!(
        take_events(&log),
        vec![ChartEvent::MarkersChanged {
            markers: Vec::new()
        }]
    );

    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            assert!(!view.clear_markers(cx));
            let invalid = ChartMarker {
                id: MarkerId(9),
                anchor: anchor(60, MarkerSide::Above),
                label: String::new(),
                style: MarkerStyle { color_index: 0 },
                detail: None,
            };
            assert!(view.replace_markers(vec![invalid], cx).is_err());
        });
    });
    assert!(take_events(&log).is_empty(), "failed replace emits nothing");
}

#[gpui::test]
fn new_listener_baseline_is_current_state_and_does_not_replay_history(cx: &mut TestAppContext) {
    let (view, mut cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(80),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    let first = vec![marker(1, 65, MarkerSide::Above, "事件 A", true)];
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.replace_markers(first.clone(), cx)
                .expect("valid markers");
        });
    });
    let log = subscribe(&mut cx, &view);
    assert!(
        take_events(&log).is_empty(),
        "history before subscribe is not replayed"
    );

    let second = vec![
        marker(2, 68, MarkerSide::Above, "事件 C", true),
        marker(3, 71, MarkerSide::Below, "事件 D", false),
    ];
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.replace_markers(second.clone(), cx)
                .expect("valid markers");
        });
    });
    assert_eq!(
        take_events(&log),
        vec![ChartEvent::MarkersChanged {
            markers: second.clone()
        }]
    );
}

fn read<T>(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    f: impl FnOnce(&KLineChartView) -> T,
) -> T {
    cx.update(|_, cx| view.read_with(cx, |view, _| f(view)))
}

fn marker_center(scene: &Scene, label: &str) -> (f64, f64) {
    scene
        .prims
        .iter()
        .find_map(|item| match (&item.prim, item.layer) {
            (Prim::Text { text, pos, .. }, Layer::Marker) if text.as_str() == label => {
                Some((pos.x, pos.y))
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("no marker bubble with label {label:?}"))
}

fn tooltip_texts(scene: &Scene) -> Vec<String> {
    scene
        .prims
        .iter()
        .filter(|item| item.layer == Layer::Tooltip)
        .filter_map(|item| match &item.prim {
            Prim::Text { text, .. } => Some(text.to_string()),
            _ => None,
        })
        .collect()
}

fn ohlc_tooltip_visible(scene: &Scene) -> bool {
    tooltip_texts(scene)
        .iter()
        .any(|text| text.starts_with("O "))
}

fn marker_card_title_visible(scene: &Scene, title: &str) -> bool {
    tooltip_texts(scene).iter().any(|text| text == title)
}

fn marker_card_rect(scene: &Scene, title: &str) -> Option<klinegp_core::Rect> {
    let title_pos = scene
        .prims
        .iter()
        .find_map(|item| match (&item.prim, item.layer) {
            (Prim::Text { text, pos, .. }, Layer::Tooltip) if text.as_str() == title => Some(*pos),
            _ => None,
        })?;
    let contains = |rect: &klinegp_core::Rect, point: klinegp_core::Point| {
        point.x >= rect.left()
            && point.x <= rect.right()
            && point.y >= rect.top()
            && point.y <= rect.bottom()
    };
    scene
        .prims
        .iter()
        .find_map(|item| match (&item.prim, item.layer) {
            (
                Prim::Quad {
                    rect,
                    corner_radius,
                    ..
                },
                Layer::Tooltip,
            ) if (corner_radius - TOOLTIP_CORNER_RADIUS).abs() < 1e-9
                && contains(rect, title_pos) =>
            {
                Some(*rect)
            }
            _ => None,
        })
}

fn move_to(cx: &mut VisualTestContext, x: f64, y: f64) {
    cx.simulate_mouse_move(point(px(x as f32), px(y as f32)), None, Modifiers::none());
    draw(cx);
}

fn click_at(cx: &mut VisualTestContext, x: f64, y: f64) {
    move_to(cx, x, y);
    cx.simulate_mouse_down(
        point(px(x as f32), px(y as f32)),
        MouseButton::Left,
        Modifiers::none(),
    );
    draw(cx);
    cx.simulate_mouse_up(
        point(px(x as f32), px(y as f32)),
        MouseButton::Left,
        Modifiers::none(),
    );
    draw(cx);
}

fn plot_rect(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> klinegp_core::Rect {
    read(cx, view, |view| {
        view.solved_layout()
            .expect("solved layout after draw")
            .panes[0]
            .plot
    })
}

fn only_marker_events(events: Vec<ChartEvent>) -> Vec<ChartEvent> {
    events
        .into_iter()
        .filter(|event| {
            matches!(
                event,
                ChartEvent::MarkersChanged { .. } | ChartEvent::MarkerInteractionChanged { .. }
            )
        })
        .collect()
}

#[gpui::test]
fn hover_shows_summary_hides_ohlc_tooltip_and_leave_restores(cx: &mut TestAppContext) {
    let (view, mut cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(80),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(&mut cx);
    let markers = vec![
        marker(1, 65, MarkerSide::Above, "事件 A", true),
        marker(2, 72, MarkerSide::Below, "事件 B", false),
    ];
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.replace_markers(markers, cx).expect("valid markers");
        });
    });
    draw(&mut cx);
    let initial = scene(&mut cx, &view);
    let (ax, ay) = marker_center(&initial, "事件 A");
    let (bx, by) = marker_center(&initial, "事件 B");
    let plot = plot_rect(&mut cx, &view);

    // A marker without detail only draws a bubble and does not take hover/OHLC tooltip.
    move_to(&mut cx, bx, by);
    assert_eq!(read(&mut cx, &view, |view| view.hovered_marker()), None);
    let no_detail = scene(&mut cx, &view);
    assert!(
        ohlc_tooltip_visible(&no_detail),
        "non-interactive marker must not suppress the OHLC tooltip"
    );
    assert!(marker_card_title_visible(&no_detail, "事件 B 标题") == false);

    // Hovering a detail marker shows the summary card and suppresses only OHLC tooltip text.
    move_to(&mut cx, ax, ay);
    assert_eq!(
        read(&mut cx, &view, |view| view.hovered_marker()),
        Some(MarkerId(1))
    );
    assert_eq!(read(&mut cx, &view, |view| view.active_marker()), None);
    let hover_scene = scene(&mut cx, &view);
    let texts = tooltip_texts(&hover_scene);
    assert!(
        texts.iter().any(|text| text == "事件 A 标题"),
        "hover summary title: {texts:?}"
    );
    assert!(
        texts.iter().any(|text| text == "事件 A 摘要"),
        "hover summary text: {texts:?}"
    );
    assert!(
        !texts.iter().any(|text| text == "事件 A 详情一"),
        "hover card must not show full detail lines: {texts:?}"
    );
    assert!(!ohlc_tooltip_visible(&hover_scene));
    assert!(
        hover_scene
            .prims
            .iter()
            .any(|item| item.layer == Layer::Crosshair),
        "crosshair lines and axis bubbles stay drawn while card is visible"
    );

    // Leaving the bubble clears hover and restores the original OHLC tooltip.
    move_to(
        &mut cx,
        plot.left() + plot.width * 0.4,
        plot.top() + plot.height * 0.5,
    );
    assert_eq!(read(&mut cx, &view, |view| view.hovered_marker()), None);
    let restored = scene(&mut cx, &view);
    assert!(
        ohlc_tooltip_visible(&restored),
        "OHLC tooltip text restores after hover card closes"
    );
    assert!(!marker_card_title_visible(&restored, "事件 A 标题"));
}

#[gpui::test]
fn click_pins_switches_click_card_unpins_and_outside_consumes(cx: &mut TestAppContext) {
    let (view, mut cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(80),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(&mut cx);
    let markers = vec![
        marker(1, 60, MarkerSide::Above, "事件 A", true),
        marker(2, 68, MarkerSide::Below, "事件 B", true),
        marker(3, 74, MarkerSide::Above, "无详情", false),
    ];
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.replace_markers(markers, cx).expect("valid markers");
        });
    });
    draw(&mut cx);
    let initial = scene(&mut cx, &view);
    let (ax, ay) = marker_center(&initial, "事件 A");
    let (bx, by) = marker_center(&initial, "事件 B");
    let (nx, ny) = marker_center(&initial, "无详情");
    let plot = plot_rect(&mut cx, &view);
    let empty = (
        plot.left() + plot.width * 0.4,
        plot.top() + plot.height * 0.5,
    );

    // Left-click a detail bubble: pin full card, clear hover.
    click_at(&mut cx, ax, ay);
    assert_eq!(
        read(&mut cx, &view, |view| view.active_marker()),
        Some(MarkerId(1))
    );
    assert_eq!(read(&mut cx, &view, |view| view.hovered_marker()), None);
    let active_scene = scene(&mut cx, &view);
    for expected in [
        "事件 A 标题",
        "事件 A 摘要",
        "事件 A 详情一",
        "事件 A 详情二",
    ] {
        assert!(
            tooltip_texts(&active_scene)
                .iter()
                .any(|text| text == expected),
            "active card must contain {expected:?}: {:?}",
            tooltip_texts(&active_scene)
        );
    }
    assert_eq!(
        active_scene
            .prims
            .iter()
            .filter(|item| item.layer == Layer::Tooltip && matches!(item.prim, Prim::Line { .. }))
            .count(),
        4,
        "active card draws four 1px border edges"
    );
    assert!(!ohlc_tooltip_visible(&active_scene));

    // Click another detail bubble: switch active directly, hover stays None.
    click_at(&mut cx, bx, by);
    assert_eq!(
        read(&mut cx, &view, |view| view.active_marker()),
        Some(MarkerId(2))
    );
    assert_eq!(read(&mut cx, &view, |view| view.hovered_marker()), None);
    let switched = scene(&mut cx, &view);
    assert!(marker_card_title_visible(&switched, "事件 B 标题"));
    assert!(!marker_card_title_visible(&switched, "事件 A 标题"));

    // Click inside the active card: consumed, active stays.
    let card_rect = marker_card_rect(&switched, "事件 B 标题").expect("active card rect");
    click_at(
        &mut cx,
        card_rect.left() + card_rect.width / 2.0,
        card_rect.top() + card_rect.height / 2.0,
    );
    assert_eq!(
        read(&mut cx, &view, |view| view.active_marker()),
        Some(MarkerId(2))
    );
    assert_eq!(read(&mut cx, &view, |view| view.hovered_marker()), None);

    // Click the active bubble again: unpin and fall back to hover summary on that bubble.
    click_at(&mut cx, bx, by);
    assert_eq!(read(&mut cx, &view, |view| view.active_marker()), None);
    assert_eq!(
        read(&mut cx, &view, |view| view.hovered_marker()),
        Some(MarkerId(2))
    );
    let hover_scene = scene(&mut cx, &view);
    assert!(marker_card_title_visible(&hover_scene, "事件 B 标题"));
    assert!(
        tooltip_texts(&hover_scene)
            .iter()
            .any(|text| text == "事件 B 摘要")
    );
    assert!(
        !tooltip_texts(&hover_scene)
            .iter()
            .any(|text| text == "事件 B 详情一"),
        "unpinned bubble returns to the hover summary card"
    );

    // Click empty chart area: clears hover (and any active) through normal path.
    click_at(&mut cx, empty.0, empty.1);
    assert_eq!(read(&mut cx, &view, |view| view.hovered_marker()), None);
    assert_eq!(read(&mut cx, &view, |view| view.active_marker()), None);

    // Pin then click a non-detail bubble: active is dismissed and consumed.
    click_at(&mut cx, ax, ay);
    assert_eq!(
        read(&mut cx, &view, |view| view.active_marker()),
        Some(MarkerId(1))
    );
    click_at(&mut cx, nx, ny);
    assert_eq!(read(&mut cx, &view, |view| view.active_marker()), None);
    assert_eq!(read(&mut cx, &view, |view| view.hovered_marker()), None);
    let after_no_detail = scene(&mut cx, &view);
    assert!(!marker_card_title_visible(&after_no_detail, "事件 A 标题"));

    // Pin then click outside the card/bubbles: dismiss, consumed, no hover.
    click_at(&mut cx, ax, ay);
    assert_eq!(
        read(&mut cx, &view, |view| view.active_marker()),
        Some(MarkerId(1))
    );
    click_at(&mut cx, empty.0, empty.1);
    assert_eq!(read(&mut cx, &view, |view| view.active_marker()), None);
    assert_eq!(read(&mut cx, &view, |view| view.hovered_marker()), None);
}

#[gpui::test]
fn escape_and_dismiss_emit_only_interaction_events(cx: &mut TestAppContext) {
    let (view, mut cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(80),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(&mut cx);
    let markers = vec![
        marker(1, 60, MarkerSide::Above, "事件 A", true),
        marker(2, 68, MarkerSide::Below, "事件 B", true),
    ];
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.replace_markers(markers, cx).expect("valid markers");
        });
    });
    draw(&mut cx);
    let initial = scene(&mut cx, &view);
    let (ax, ay) = marker_center(&initial, "事件 A");
    let log = subscribe(&mut cx, &view);
    assert!(take_events(&log).is_empty());

    move_to(&mut cx, ax, ay);
    assert_eq!(
        only_marker_events(take_events(&log)),
        vec![ChartEvent::MarkerInteractionChanged {
            hovered_marker: Some(MarkerId(1)),
            active_marker: None,
        }]
    );
    cx.simulate_mouse_down(
        point(px(ax as f32), px(ay as f32)),
        MouseButton::Left,
        Modifiers::none(),
    );
    draw(&mut cx);
    cx.simulate_mouse_up(
        point(px(ax as f32), px(ay as f32)),
        MouseButton::Left,
        Modifiers::none(),
    );
    draw(&mut cx);
    assert_eq!(
        only_marker_events(take_events(&log)),
        vec![ChartEvent::MarkerInteractionChanged {
            hovered_marker: None,
            active_marker: Some(MarkerId(1)),
        }]
    );

    // Escape with active: only closes active, emits one interaction event, swallows key.
    cx.simulate_keystrokes("escape");
    draw(&mut cx);
    assert_eq!(read(&mut cx, &view, |view| view.active_marker()), None);
    assert_eq!(read(&mut cx, &view, |view| view.hovered_marker()), None);
    assert_eq!(
        only_marker_events(take_events(&log)),
        vec![ChartEvent::MarkerInteractionChanged {
            hovered_marker: None,
            active_marker: None,
        }]
    );

    // Escape without active leaves the marker state alone and falls through to existing hotkeys.
    cx.simulate_keystrokes("escape");
    draw(&mut cx);
    assert!(only_marker_events(take_events(&log)).is_empty());

    // API dismiss sets only active -> None, never sets hovered.
    move_to(&mut cx, ax, ay);
    cx.simulate_mouse_down(
        point(px(ax as f32), px(ay as f32)),
        MouseButton::Left,
        Modifiers::none(),
    );
    draw(&mut cx);
    cx.simulate_mouse_up(
        point(px(ax as f32), px(ay as f32)),
        MouseButton::Left,
        Modifiers::none(),
    );
    draw(&mut cx);
    let _ = take_events(&log);
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            assert!(view.dismiss_marker_detail(cx));
            assert!(!view.dismiss_marker_detail(cx));
        });
    });
    assert_eq!(read(&mut cx, &view, |view| view.active_marker()), None);
    assert_eq!(read(&mut cx, &view, |view| view.hovered_marker()), None);
    assert_eq!(
        only_marker_events(take_events(&log)),
        vec![ChartEvent::MarkerInteractionChanged {
            hovered_marker: None,
            active_marker: None,
        }]
    );

    // Replacing markers while pinned produces MarkersChanged first, interaction event second.
    move_to(&mut cx, ax, ay);
    cx.simulate_mouse_down(
        point(px(ax as f32), px(ay as f32)),
        MouseButton::Left,
        Modifiers::none(),
    );
    draw(&mut cx);
    cx.simulate_mouse_up(
        point(px(ax as f32), px(ay as f32)),
        MouseButton::Left,
        Modifiers::none(),
    );
    draw(&mut cx);
    assert_eq!(
        read(&mut cx, &view, |view| view.active_marker()),
        Some(MarkerId(1))
    );
    let _ = take_events(&log);
    let replacement = vec![marker(2, 68, MarkerSide::Below, "事件 B", true)];
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.replace_markers(replacement.clone(), cx)
                .expect("valid markers");
        });
    });
    let events = only_marker_events(take_events(&log));
    assert_eq!(events.len(), 2, "{events:?}");
    assert_eq!(
        events[0],
        ChartEvent::MarkersChanged {
            markers: replacement
        }
    );
    assert_eq!(
        events[1],
        ChartEvent::MarkerInteractionChanged {
            hovered_marker: None,
            active_marker: None,
        }
    );
    assert_eq!(read(&mut cx, &view, |view| view.active_marker()), None);
}

#[gpui::test]
fn overlay_tool_and_overlay_hit_block_marker_input_and_preserve_ordering(cx: &mut TestAppContext) {
    let (view, mut cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(80),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(&mut cx);
    let markers = vec![
        marker(1, 60, MarkerSide::Above, "事件 A", true),
        marker(2, 68, MarkerSide::Below, "事件 B", true),
    ];
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.replace_markers(markers, cx).expect("valid markers");
        });
    });
    draw(&mut cx);
    let initial = scene(&mut cx, &view);
    let (ax, ay) = marker_center(&initial, "事件 A");
    let (bx, by) = marker_center(&initial, "事件 B");
    let plot = plot_rect(&mut cx, &view);

    // Pin marker 1, then enter a drawing tool: marker state clears, old event precedes new event.
    click_at(&mut cx, ax, ay);
    assert_eq!(
        read(&mut cx, &view, |view| view.active_marker()),
        Some(MarkerId(1))
    );
    let log = subscribe(&mut cx, &view);
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            assert!(view.set_overlay_tool(Some(OverlayKind::TrendLine), cx));
        });
    });
    assert_eq!(read(&mut cx, &view, |view| view.active_marker()), None);
    assert_eq!(read(&mut cx, &view, |view| view.hovered_marker()), None);
    let events = take_events(&log);
    let tool_index = events
        .iter()
        .position(|event| {
            matches!(
                event,
                ChartEvent::OverlayToolChanged {
                    tool: Some(OverlayKind::TrendLine)
                }
            )
        })
        .expect("OverlayToolChanged was emitted");
    let interaction_index = events
        .iter()
        .position(|event| {
            matches!(
                event,
                ChartEvent::MarkerInteractionChanged {
                    hovered_marker: None,
                    active_marker: None
                }
            )
        })
        .expect("MarkerInteractionChanged was emitted");
    assert!(
        tool_index < interaction_index,
        "existing event order preserved, marker event appended: {events:?}"
    );
    let _ = take_events(&log);

    // With the tool active, moving over a detail bubble does not hover or open.
    move_to(&mut cx, ax, ay);
    assert_eq!(read(&mut cx, &view, |view| view.hovered_marker()), None);
    let scene_with_tool = scene(&mut cx, &view);
    assert!(!marker_card_title_visible(&scene_with_tool, "事件 A 标题"));

    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            assert!(view.set_overlay_tool(None, cx));
        });
    });
    draw(&mut cx);

    // A pre-existing Overlay object under the pointer blocks marker hover/open.
    let scale = read(&mut cx, &view, |view| {
        view.price_scale(PaneId(0)).expect("primary scale")
    });
    let viewport = read(&mut cx, &view, |view| view.viewport());
    let overlay_price = y_to_price(&scale, ay, plot);
    let overlay = Overlay::new(
        OverlayId(1),
        OverlayKind::HorizontalLine,
        [DataPoint {
            time_ms: (BASE_TS + 60 * STEP_MS) as f64,
            price: overlay_price,
        }],
    )
    .expect("valid horizontal line");
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.replace_overlays(vec![overlay], cx)
                .expect("valid overlay list");
        });
    });
    draw(&mut cx);
    move_to(&mut cx, ax, ay);
    assert_eq!(read(&mut cx, &view, |view| view.hovered_marker()), None);
    assert_eq!(
        read(&mut cx, &view, |view| {
            view.overlay_hit_at(klinegp_core::Point { x: ax, y: ay })
                .is_some()
        }),
        true,
        "the overlay, not the marker, is the hit at this point"
    );
    let _ = viewport;

    // A second marker whose bubble is not on the overlay line can still be pinned.
    assert_eq!(
        read(&mut cx, &view, |view| {
            view.overlay_hit_at(klinegp_core::Point { x: bx, y: by })
                .is_none()
        }),
        true,
        "marker 2 is expected away from the horizontal overlay"
    );
    click_at(&mut cx, bx, by);
    assert_eq!(
        read(&mut cx, &view, |view| view.active_marker()),
        Some(MarkerId(2))
    );

    // Click empty chart on top of the overlay: active dismisses and the click is consumed
    // (the overlay is not selected). Repeating without active lets the overlay handle it.
    let overlay_click = (plot.left() + 30.0, ay);
    click_at(&mut cx, overlay_click.0, overlay_click.1);
    assert_eq!(read(&mut cx, &view, |view| view.active_marker()), None);
    assert_eq!(read(&mut cx, &view, |view| view.selected_overlay()), None);
    click_at(&mut cx, overlay_click.0, overlay_click.1);
    assert_eq!(
        read(&mut cx, &view, |view| view.selected_overlay()),
        Some(OverlayId(1)),
        "after active is dismissed the same click reaches the overlay"
    );
}

#[gpui::test]
fn param_dialog_hides_marker_card_keeps_active_and_blocks_new_hover(cx: &mut TestAppContext) {
    let (view, mut cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(80), ChartConfig::default(), Theme::dark(), cx)
    });
    draw(&mut cx);
    let markers = vec![marker(1, 60, MarkerSide::Above, "事件 A", true)];
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.replace_markers(markers, cx).expect("valid markers");
        });
    });
    draw(&mut cx);
    let initial = scene(&mut cx, &view);
    let (ax, ay) = marker_center(&initial, "事件 A");
    let indicator = read(&mut cx, &view, |view| {
        view.indicators()
            .entries()
            .first()
            .expect("default config has indicators")
            .id()
    });

    // While the dialog is open, moving over a detail bubble does not set hover.
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            assert!(view.open_param_dialog(indicator, cx));
        });
    });
    draw(&mut cx);
    move_to(&mut cx, ax, ay);
    assert_eq!(read(&mut cx, &view, |view| view.hovered_marker()), None);
    cx.update(|_, cx| {
        view.update(cx, |view, cx| view.cancel_param_dialog(cx));
    });
    draw(&mut cx);

    // Pin, open dialog again: active stays but card is hidden; closing restores the card.
    click_at(&mut cx, ax, ay);
    assert_eq!(
        read(&mut cx, &view, |view| view.active_marker()),
        Some(MarkerId(1))
    );
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            assert!(view.open_param_dialog(indicator, cx));
        });
    });
    draw(&mut cx);
    assert_eq!(
        read(&mut cx, &view, |view| view.active_marker()),
        Some(MarkerId(1))
    );
    assert!(
        !marker_card_title_visible(&scene(&mut cx, &view), "事件 A 标题"),
        "marker card must be hidden while the parameter dialog is open"
    );
    cx.update(|_, cx| {
        view.update(cx, |view, cx| view.cancel_param_dialog(cx));
    });
    draw(&mut cx);
    assert_eq!(
        read(&mut cx, &view, |view| view.active_marker()),
        Some(MarkerId(1))
    );
    assert!(
        marker_card_title_visible(&scene(&mut cx, &view), "事件 A 标题"),
        "active marker card restores after the dialog closes"
    );
}

#[gpui::test]
fn marker_position_lost_after_viewport_change_is_pruned_and_emits_interaction_event(
    cx: &mut TestAppContext,
) {
    let (view, mut cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(80),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(&mut cx);
    let markers = vec![marker(1, 78, MarkerSide::Above, "事件 A", true)];
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.replace_markers(markers, cx).expect("valid markers");
        });
    });
    draw(&mut cx);
    let initial = scene(&mut cx, &view);
    let (ax, ay) = marker_center(&initial, "事件 A");
    click_at(&mut cx, ax, ay);
    assert_eq!(
        read(&mut cx, &view, |view| view.active_marker()),
        Some(MarkerId(1))
    );

    let log = subscribe(&mut cx, &view);
    assert!(take_events(&log).is_empty());
    // The GPUI test window is wide (plot width > 1800), so scrolling to the far left
    // still shows bar 78. Zoom in around bar 60 (factor 8 -> max bar width 64) to push
    // the marker anchor outside the plot without changing the host's marker list.
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            assert!(view.zoom_at_data_index(PaneId(0), 8.0, 60.0, cx));
        });
    });
    draw(&mut cx);
    assert_eq!(read(&mut cx, &view, |view| view.active_marker()), None);
    assert_eq!(read(&mut cx, &view, |view| view.hovered_marker()), None);
    assert_eq!(read(&mut cx, &view, |view| view.markers().len()), 1);
    let scene_after = scene(&mut cx, &view);
    assert_eq!(
        marker_texts(&scene_after).len(),
        0,
        "zoomed marker anchor is out of view"
    );
    let marker_events = only_marker_events(take_events(&log));
    assert!(
        marker_events.iter().any(|event| matches!(
            event,
            ChartEvent::MarkerInteractionChanged {
                hovered_marker: None,
                active_marker: None
            }
        )),
        "stale active must be cleared through the unified event path: {marker_events:?}"
    );
}

#[gpui::test]
fn removing_marker_or_detail_clears_pinned_state(cx: &mut TestAppContext) {
    let (view, mut cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(80),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(&mut cx);
    let markers = vec![
        marker(1, 60, MarkerSide::Above, "事件 A", true),
        marker(2, 68, MarkerSide::Below, "事件 B", true),
    ];
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.replace_markers(markers.clone(), cx)
                .expect("valid markers");
        });
    });
    draw(&mut cx);
    let initial = scene(&mut cx, &view);
    let (ax, ay) = marker_center(&initial, "事件 A");
    click_at(&mut cx, ax, ay);
    assert_eq!(
        read(&mut cx, &view, |view| view.active_marker()),
        Some(MarkerId(1))
    );

    // Replace marker 1 with the same id but no detail -> active is removed.
    let without_detail = vec![
        ChartMarker::new(MarkerId(1), anchor(60, MarkerSide::Above), "事件 A")
            .expect("valid marker without detail"),
        marker(2, 68, MarkerSide::Below, "事件 B", true),
    ];
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.replace_markers(without_detail, cx)
                .expect("valid markers");
        });
    });
    assert_eq!(read(&mut cx, &view, |view| view.active_marker()), None);
    draw(&mut cx);
    let after = scene(&mut cx, &view);
    assert!(!marker_card_title_visible(&after, "事件 A 标题"));
}

#[gpui::test]
fn grouped_toolbar_menu_hides_card_keeps_active_and_restores_after_close(cx: &mut TestAppContext) {
    let config = ChartConfig {
        overlay_toolbar: true,
        overlay_toolbar_groups: true,
        ..ChartConfig::single_pane()
    };
    let (view, mut cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(80), config, Theme::dark(), cx)
    });
    draw(&mut cx);
    let markers = vec![marker(1, 60, MarkerSide::Above, "事件 A", true)];
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.replace_markers(markers, cx).expect("valid markers");
        });
    });
    draw(&mut cx);
    let layout = read(&mut cx, &view, |view| {
        view.overlay_grouped_toolbar_layout()
            .expect("grouped toolbar layout after draw")
    });
    let offset = layout.rect.bottom();
    let initial = scene(&mut cx, &view);
    let (ax, ay) = marker_center(&initial, "事件 A");
    click_at(&mut cx, ax, ay + offset);
    assert_eq!(
        read(&mut cx, &view, |view| view.active_marker()),
        Some(MarkerId(1))
    );
    assert!(marker_card_title_visible(
        &scene(&mut cx, &view),
        "事件 A 标题"
    ));

    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            assert!(view.toggle_overlay_tool_group(klinegp_gpui::OverlayToolGroup::Lines, cx));
        });
    });
    draw(&mut cx);
    assert_eq!(
        read(&mut cx, &view, |view| view.active_marker()),
        Some(MarkerId(1)),
        "opening the grouped menu keeps active"
    );
    assert!(
        !marker_card_title_visible(&scene(&mut cx, &view), "事件 A 标题"),
        "marker card is hidden while the grouped toolbar menu is open"
    );

    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            assert!(view.close_overlay_tool_group(cx));
        });
    });
    draw(&mut cx);
    assert_eq!(
        read(&mut cx, &view, |view| view.active_marker()),
        Some(MarkerId(1))
    );
    assert!(
        marker_card_title_visible(&scene(&mut cx, &view), "事件 A 标题"),
        "closing the grouped menu restores the retained active card"
    );
}

#[gpui::test]
fn overlay_style_editor_hides_card_keeps_active_and_restores_after_overlay_removal(
    cx: &mut TestAppContext,
) {
    let config = ChartConfig {
        overlay_style_editor: true,
        ..ChartConfig::single_pane()
    };
    let (view, mut cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(make_series(80), config, Theme::dark(), cx)
    });
    draw(&mut cx);
    let markers = vec![marker(1, 60, MarkerSide::Above, "事件 A", true)];
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.replace_markers(markers, cx).expect("valid markers");
        });
    });
    draw(&mut cx);
    let initial = scene(&mut cx, &view);
    let (ax, ay) = marker_center(&initial, "事件 A");
    click_at(&mut cx, ax, ay);
    assert_eq!(
        read(&mut cx, &view, |view| view.active_marker()),
        Some(MarkerId(1))
    );

    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            let id = view
                .create_overlay(
                    OverlayKind::HorizontalLine,
                    [DataPoint {
                        time_ms: (BASE_TS + 60 * STEP_MS) as f64,
                        price: 1220.0,
                    }],
                    cx,
                )
                .expect("valid overlay");
            assert!(view.select_overlay(id, cx));
        });
    });
    draw(&mut cx);
    assert!(
        read(&mut cx, &view, |view| view
            .overlay_style_editor_layout()
            .is_some()),
        "style editor panel must be visible for this gate test"
    );
    assert_eq!(
        read(&mut cx, &view, |view| view.active_marker()),
        Some(MarkerId(1)),
        "opening the overlay style editor keeps active"
    );
    assert!(
        !marker_card_title_visible(&scene(&mut cx, &view), "事件 A 标题"),
        "marker card is hidden while the overlay style editor is open"
    );

    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            assert!(view.clear_overlays(cx));
        });
    });
    draw(&mut cx);
    assert!(read(&mut cx, &view, |view| view
        .overlay_style_editor_layout()
        .is_none()));
    assert_eq!(
        read(&mut cx, &view, |view| view.active_marker()),
        Some(MarkerId(1))
    );
    assert!(
        marker_card_title_visible(&scene(&mut cx, &view), "事件 A 标题"),
        "clearing the selected overlay closes the style panel and restores the card"
    );
}

fn view_scene_texts(scene: &Scene) -> usize {
    scene
        .prims
        .iter()
        .filter(|item| item.layer == Layer::Marker)
        .filter_map(|item| match &item.prim {
            Prim::Text { .. } => Some(()),
            _ => None,
        })
        .count()
}
