#![cfg(feature = "gpui-test-support")]
//! P41 多事件订阅：共享回调表、顺序广播、订阅 ID/移除/清空与 View 基线语义。

use std::sync::{Arc, Mutex};

use gpui::TestAppContext;
use klinegp_core::{Bar, OverlayKind, Period, Series, SymbolId, Theme};
use klinegp_gpui::{
    ChartConfig, ChartEvent, ChartEventListener, ChartEventSubscriptionId, KLineChartView,
};

fn make_series(count: usize) -> Series {
    let bars: Vec<Bar> = (0..count)
        .map(|i| {
            let open = 1200.0 + (i % 17) as f64 * 0.4 + i as f64 * 0.02;
            let close = open + if i.is_multiple_of(2) { 0.35 } else { -0.15 };
            Bar {
                ts: 1_704_067_200_000 + i as i64 * 60_000,
                open,
                high: open.max(close) + 0.2,
                low: open.min(close) - 0.2,
                close,
                volume: 1000.0 + i as f64,
            }
        })
        .collect();
    Series::from_closed(SymbolId("P41-SUBSCRIPTIONS".to_owned()), Period::Min1, bars)
        .expect("valid deterministic series")
}

type Log = Arc<Mutex<Vec<(u8, Option<OverlayKind>)>>>;

fn tool_log() -> Log {
    Arc::new(Mutex::new(Vec::new()))
}

fn take(log: &Log) -> Vec<(u8, Option<OverlayKind>)> {
    std::mem::take(&mut *log.lock().expect("log lock"))
}

fn recorder(log: &Log, tag: u8) -> impl Fn(&ChartEvent) + Send + Sync + 'static {
    let log = Arc::clone(log);
    move |event| match event {
        ChartEvent::OverlayToolChanged { tool } => {
            log.lock().expect("log lock").push((tag, *tool));
        }
        _ => log
            .lock()
            .expect("log lock")
            .push((tag, Some(OverlayKind::Rect))),
    }
}

#[test]
fn listener_registry_supports_shared_ordered_handlers_and_ids() {
    let log: Arc<Mutex<Vec<&str>>> = Arc::new(Mutex::new(Vec::new()));
    let listener = ChartEventListener::new();
    assert!(!listener.has_handler());
    assert_eq!(listener.handler_count(), 0);
    listener.dispatch(&ChartEvent::OverlayToolChanged { tool: None });
    assert!(log.lock().unwrap().is_empty());

    let first = {
        let log = Arc::clone(&log);
        listener.add_handler(move |_| log.lock().unwrap().push("first"))
    };
    let second = {
        let log = Arc::clone(&log);
        listener.add_handler(move |_| log.lock().unwrap().push("second"))
    };
    assert!(first != second);
    assert!(listener.has_handler());
    assert_eq!(listener.handler_count(), 2);
    let shared = listener.clone();
    assert_eq!(listener, shared);
    assert!(ChartEventListener::new() == ChartEventListener::new());
    assert!(format!("{listener:?}").contains("handler_count: 2"));
    shared.dispatch(&ChartEvent::OverlayToolChanged { tool: None });
    assert_eq!(*log.lock().unwrap(), vec!["first", "second"]);

    let third = {
        let log = Arc::clone(&log);
        shared.add_handler(move |_| log.lock().unwrap().push("third"))
    };
    assert!(third != first && third != second);
    assert_eq!(listener.handler_count(), 3);
    assert!(shared.remove_handler(first));
    assert!(!shared.remove_handler(first));
    assert_eq!(listener.handler_count(), 2);
    log.lock().unwrap().clear();
    listener.dispatch(&ChartEvent::OverlayToolChanged { tool: None });
    assert_eq!(*log.lock().unwrap(), vec!["second", "third"]);

    // with_handler 返回独立的新监听器：不影响原监听器或其共享克隆。
    let replaced = listener.clone().with_handler({
        let log = Arc::clone(&log);
        move |_| log.lock().unwrap().push("replacement")
    });
    assert_eq!(listener.handler_count(), 2);
    assert_eq!(shared.handler_count(), 2);
    assert_eq!(replaced.handler_count(), 1);
    assert!(listener != replaced);
    log.lock().unwrap().clear();
    replaced.dispatch(&ChartEvent::OverlayToolChanged { tool: None });
    assert_eq!(*log.lock().unwrap(), vec!["replacement"]);
    assert_eq!(listener.clear_handlers(), 2);
    assert!(!listener.has_handler());
    assert_eq!(shared.handler_count(), 0);
    assert!(!shared.remove_handler(second));
}

#[gpui::test]
fn view_subscriptions_broadcast_in_order_remove_and_clear(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(40),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    let log = tool_log();
    let (first, _second) = cx.update(|_, cx| {
        view.update(cx, |view, _| {
            assert_eq!(view.chart_event_subscription_count(), 0);
            let first = view.subscribe_chart_events(recorder(&log, 1));
            let second = view.subscribe_chart_events(recorder(&log, 2));
            assert!(first != second);
            assert_eq!(view.chart_event_subscription_count(), 2);
            (first, second)
        })
    });
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.set_overlay_tool(Some(OverlayKind::TrendLine), cx)
        });
    });
    assert_eq!(
        take(&log),
        vec![
            (1, Some(OverlayKind::TrendLine)),
            (2, Some(OverlayKind::TrendLine))
        ],
        "both callbacks receive each event in registration order"
    );
    assert!(cx.update(|_, cx| view.update(cx, |view, _| view.unsubscribe_chart_events(first))));
    assert!(!cx.update(|_, cx| view.update(cx, |view, _| view.unsubscribe_chart_events(first))));
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.chart_event_subscription_count())),
        1
    );
    cx.update(|_, cx| {
        view.update(cx, |view, cx| view.set_overlay_tool(None, cx));
    });
    assert_eq!(
        take(&log),
        vec![(2, None)],
        "removed subscription receives nothing"
    );
    assert_eq!(
        cx.update(|_, cx| view.update(cx, |view, _| view.clear_chart_event_subscriptions())),
        1
    );
    assert_eq!(
        cx.update(|_, cx| view.update(cx, |view, _| view.clear_chart_event_subscriptions())),
        0
    );
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.chart_event_subscription_count())),
        0
    );
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.set_overlay_tool(Some(OverlayKind::Ray), cx)
        });
    });
    assert!(take(&log).is_empty(), "cleared callbacks receive nothing");
}

#[gpui::test]
fn last_unsubscribe_and_clear_reset_baseline_without_stale_events(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(40),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    let log = tool_log();
    let first = cx
        .update(|_, cx| view.update(cx, |view, _| view.subscribe_chart_events(recorder(&log, 1))));
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.set_overlay_tool(Some(OverlayKind::TrendLine), cx)
        });
    });
    assert_eq!(take(&log), vec![(1, Some(OverlayKind::TrendLine))]);
    assert!(cx.update(|_, cx| view.update(cx, |view, _| view.unsubscribe_chart_events(first))));
    // 无监听器期间变化不派发；重新订阅以当前状态为基线，不补发旧 None。
    cx.update(|_, cx| {
        view.update(cx, |view, cx| view.set_overlay_tool(None, cx));
    });
    assert!(take(&log).is_empty());
    let second = cx
        .update(|_, cx| view.update(cx, |view, _| view.subscribe_chart_events(recorder(&log, 2))));
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.set_overlay_tool(Some(OverlayKind::Rect), cx)
        });
    });
    assert_eq!(
        take(&log),
        vec![(2, Some(OverlayKind::Rect))],
        "no stale event after resubscribe"
    );
    assert_eq!(
        cx.update(|_, cx| view.update(cx, |view, _| view.clear_chart_event_subscriptions())),
        1
    );
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.set_overlay_tool(Some(OverlayKind::Brush), cx)
        });
    });
    assert!(take(&log).is_empty());
    let _third: ChartEventSubscriptionId = cx
        .update(|_, cx| view.update(cx, |view, _| view.subscribe_chart_events(recorder(&log, 3))));
    cx.update(|_, cx| {
        view.update(cx, |view, cx| view.set_overlay_tool(None, cx));
    });
    assert_eq!(
        take(&log),
        vec![(3, None)],
        "fresh baseline after clear, no stale Brush event"
    );
    assert!(
        !cx.update(|_, cx| view.update(cx, |view, _| view.unsubscribe_chart_events(second))),
        "clear already removed the old subscription ID"
    );
}

#[gpui::test]
fn set_event_listener_shares_registry_for_post_install_add_and_remove(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            make_series(40),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    let log = tool_log();
    let listener = ChartEventListener::new();
    let _first = listener.add_handler(recorder(&log, 1));
    let second = listener.add_handler(recorder(&log, 2));
    assert!(
        cx.update(|_, cx| view.update(cx, |view, _| view.set_event_listener(listener.clone())))
    );
    assert!(
        !cx.update(|_, cx| view.update(cx, |view, _| view.set_event_listener(listener.clone())))
    );
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.set_overlay_tool(Some(OverlayKind::TrendLine), cx)
        });
    });
    assert_eq!(
        take(&log),
        vec![
            (1, Some(OverlayKind::TrendLine)),
            (2, Some(OverlayKind::TrendLine))
        ]
    );
    // 在安装前拿到的克隆上追加第三回调：View 的监听器共享同一表。
    let third = listener.add_handler(recorder(&log, 3));
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.event_listener().handler_count())),
        3
    );
    cx.update(|_, cx| {
        view.update(cx, |view, cx| view.set_overlay_tool(None, cx));
    });
    assert_eq!(
        take(&log),
        vec![(1, None), (2, None), (3, None)],
        "post-install added handler sees next event without duplicate dispatch"
    );
    // 从安装前的克隆移除第二回调；View 后续只调用 first/third。
    assert!(listener.remove_handler(second));
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.set_overlay_tool(Some(OverlayKind::HorizontalLine), cx)
        });
    });
    assert_eq!(
        take(&log),
        vec![
            (1, Some(OverlayKind::HorizontalLine)),
            (3, Some(OverlayKind::HorizontalLine))
        ]
    );
    assert_eq!(listener.clear_handlers(), 2);
    assert_eq!(
        cx.update(|_, cx| view.read_with(cx, |view, _| view.event_listener().handler_count())),
        0
    );
    assert!(!listener.remove_handler(third));
    cx.update(|_, cx| {
        view.update(cx, |view, cx| view.set_overlay_tool(None, cx));
    });
    assert!(take(&log).is_empty());
}
