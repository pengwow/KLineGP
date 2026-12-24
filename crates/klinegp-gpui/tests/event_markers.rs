#![cfg(feature = "gpui-test-support")]
//! 事件标记的 View 存储、公开 API、事务性替换与场景缓存接线。

use std::sync::{Arc, Mutex};

use gpui::{Entity, TestAppContext, VisualTestContext};
use klinegp_core::{
    Bar, ChartMarker, Layer, MarkerAnchor, MarkerDetail, MarkerError, MarkerId, MarkerSide,
    MarkerStyle, Period, Prim, Scene, Series, SymbolId, Theme,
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
