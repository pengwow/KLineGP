#![cfg(feature = "gpui-test-support")]
//! P46 手动实时会话：通道、批量 drain、状态事件、失败与 Drop。

mod support;

use std::sync::{Arc, Mutex};

use gpui::{
    AppContext, Context, Entity, IntoElement, Render, TestAppContext, VisualTestContext, Window,
    px, size,
};
use klinegp_core::{
    Bar, LoadStatus, Period, RealtimeBar, RealtimeSinkClosed, RealtimeUpdate, Series,
    SubscribeRequest, SymbolId, Theme, Tick,
};
use klinegp_gpui::{ChartConfig, ChartEvent, ChartEventListener, KLineChartView, RealtimeStatus};
use support::NotifyCounter;
use support::realtime_loader::{FakeRealtimeLoader, SubscribeReply};

const SYMBOL: &str = "P46-RT";
const BASE_TS: i64 = 1_704_067_200_000;
const STEP: i64 = 60_000;

fn bar_at(ts: i64, seed: usize) -> Bar {
    let open = 100.0 + (seed % 23) as f64 * 0.5;
    let close = open + if seed.is_multiple_of(2) { 0.35 } else { -0.15 };
    Bar {
        ts,
        open,
        high: open.max(close) + 0.2,
        low: open.min(close) - 0.2,
        close,
        volume: 1_000.0 + seed as f64,
    }
}

fn series_with_closed(count: usize) -> Series {
    Series::from_closed(
        SYMBOL,
        Period::Min1,
        (0..count).map(|index| bar_at(BASE_TS + index as i64 * STEP, index)),
    )
    .expect("valid deterministic bar fixture")
}

fn tick(ts: i64, price: f64, volume_delta: f64) -> RealtimeUpdate {
    RealtimeUpdate::Tick(Tick {
        ts,
        price,
        volume_delta,
    })
}

fn read_app<T>(
    cx: &mut TestAppContext,
    view: &Entity<KLineChartView>,
    f: impl FnOnce(&KLineChartView) -> T,
) -> T {
    cx.update(|cx| view.read_with(cx, |view, _| f(view)))
}

fn snapshot<T>(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    f: impl FnOnce(&KLineChartView) -> T,
) -> T {
    cx.update(|_, cx| view.read_with(cx, |view, _| f(view)))
}

fn status(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> RealtimeStatus {
    snapshot(cx, view, |view| view.realtime_status().clone())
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

fn take_events(events: &Arc<Mutex<Vec<ChartEvent>>>) -> Vec<ChartEvent> {
    std::mem::take(&mut *events.lock().expect("event capture lock"))
}

fn status_events(events: &[ChartEvent]) -> Vec<RealtimeStatus> {
    events
        .iter()
        .filter_map(|event| match event {
            ChartEvent::RealtimeStatusChanged { status } => Some(status.clone()),
            _ => None,
        })
        .collect()
}

fn attach_ready_loader(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
) -> Arc<FakeRealtimeLoader> {
    let loader = Arc::new(FakeRealtimeLoader::new());
    loader.set_subscribe_reply(SubscribeReply::Ready);
    cx.update(|_, cx| {
        view.update(cx, |view, _| view.set_loader(loader.clone()));
    });
    loader
}

#[gpui::test]
fn restart_batches_ticks_and_bars_once_and_stops(cx: &mut TestAppContext) {
    // 先建未挂载视图：批次后的脏标记与事件日志可在任何自动绘制前精确观察。
    let view = cx.update(|cx| {
        cx.new(|cx| {
            KLineChartView::new(
                series_with_closed(4),
                ChartConfig::single_pane(),
                Theme::dark(),
                cx,
            )
        })
    });
    let loader = Arc::new(FakeRealtimeLoader::new());
    loader.set_subscribe_reply(SubscribeReply::Ready);
    cx.update(|cx| view.update(cx, |view, _| view.set_loader(loader.clone())));
    assert_eq!(
        read_app(cx, &view, |view| view.realtime_status().clone()),
        RealtimeStatus::Idle
    );

    let events = Arc::new(Mutex::new(Vec::new()));
    let event_sink = Arc::clone(&events);
    let listener = ChartEventListener::new().with_handler(move |event| {
        event_sink
            .lock()
            .expect("event capture lock")
            .push(event.clone());
    });
    assert!(cx.update(|cx| view.update(cx, |view, _| view.set_event_listener(listener.clone()))));
    let notifications = cx.update(|cx| {
        cx.new(|_| NotifyCounter {
            count: 0,
            _sub: None,
        })
    });
    cx.update(|cx| {
        notifications.update(cx, |counter, cx| {
            counter._sub = Some(cx.observe(&view, |counter, _, _| counter.count += 1));
        });
    });

    let started = cx.update(|cx| view.update(cx, |view, cx| view.restart_realtime(cx)));
    assert!(started);
    assert_eq!(
        read_app(cx, &view, |view| view.realtime_status().clone()),
        RealtimeStatus::Subscribing
    );
    cx.run_until_parked();
    assert_eq!(
        read_app(cx, &view, |view| view.realtime_status().clone()),
        RealtimeStatus::Subscribed
    );
    assert_eq!(
        loader.subscribe_requests(),
        vec![SubscribeRequest {
            symbol: SymbolId(SYMBOL.to_string()),
            period: Period::Min1,
        }]
    );

    let baseline = cx.update(|cx| notifications.read_with(cx, |counter, _| counter.count()));
    let _ = take_events(&events);

    // 真实后台线程会在发送时从测试线程之外唤醒前台 drain 任务；GPUI 测试调度器把
    // 跨线程调度视为非确定性，除非显式允许（线程已 join，随后才 run_until_parked）。
    cx.executor().allow_parking();
    let sink = loader.sink(0);
    let updates = vec![
        tick(BASE_TS + 4 * STEP, 100.0, 1.0),
        RealtimeUpdate::Bar(RealtimeBar {
            bar: Bar {
                ts: BASE_TS + 4 * STEP,
                open: 100.0,
                high: 103.0,
                low: 99.0,
                close: 102.0,
                volume: 5.0,
            },
            turnover: Some(7.5),
        }),
        tick(BASE_TS + 4 * STEP, 104.0, 2.0),
        RealtimeUpdate::Bar(RealtimeBar {
            bar: Bar {
                ts: BASE_TS + 5 * STEP,
                open: 104.0,
                high: 105.0,
                low: 103.0,
                close: 104.5,
                volume: 3.0,
            },
            turnover: None,
        }),
    ];
    std::thread::spawn(move || {
        for update in updates {
            sink.send(update).expect("drain receiver open during batch");
        }
    })
    .join()
    .expect("sender thread");
    cx.run_until_parked();

    assert_eq!(read_app(cx, &view, |view| view.series().len()), 6);
    assert_eq!(
        read_app(cx, &view, |view| {
            view.series().forming().map(|bar| bar.ts)
        }),
        Some(BASE_TS + 5 * STEP)
    );
    let last_closed = read_app(cx, &view, |view| view.series().closed().last().copied());
    let last_closed = last_closed.expect("rolled forming is closed");
    assert_eq!(last_closed.ts, BASE_TS + 4 * STEP);
    assert_eq!(last_closed.close, 104.0);
    assert_eq!(last_closed.high, 104.0);
    assert_eq!(last_closed.volume, 7.0);
    assert_eq!(
        read_app(cx, &view, |view| view.series().turnover_at(4)),
        Some(7.5)
    );
    let turnover = read_app(cx, &view, |view| {
        view.series().turnover().map(|column| column.to_vec())
    });
    let turnover = turnover.expect("turnover sidecar exists");
    assert!(
        turnover[5].is_nan(),
        "new forming turnover slot stays unknown"
    );
    assert!(read_app(cx, &view, |view| view.is_realtime_dirty()));
    assert_eq!(
        cx.update(|cx| notifications.read_with(cx, |counter, _| counter.count())) - baseline,
        1
    );
    let batch_events = take_events(&events);
    assert_eq!(
        batch_events.len(),
        1,
        "one event for the whole batch: {batch_events:?}"
    );
    assert!(matches!(
        &batch_events[0],
        ChartEvent::VisibleRangeChanged { bar_count: 6, .. }
    ));
    assert!(status_events(&batch_events).is_empty());

    // 打开宿主窗口会触发一次真实绘制并消费批次脏标记。
    struct ChartHost(Entity<KLineChartView>);
    impl Render for ChartHost {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            self.0.clone()
        }
    }
    let _window = cx.open_window(size(px(1280.0), px(720.0)), |_window, _cx| {
        ChartHost(view.clone())
    });
    let stats = read_app(cx, &view, |view| view.frame_stats());
    assert_eq!(stats.realtime_updates, 4);
    assert!(stats.dirty_consumed);
    assert!(!read_app(cx, &view, |view| view.is_realtime_dirty()));

    let stopped = cx.update(|cx| view.update(cx, |view, cx| view.stop_realtime(cx)));
    assert!(stopped);
    assert_eq!(
        read_app(cx, &view, |view| view.realtime_status().clone()),
        RealtimeStatus::Idle
    );
    assert_eq!(loader.unsubscribe_count(), 1);
    assert_eq!(
        loader.sink(0).send(tick(BASE_TS + 4 * STEP, 100.0, 1.0)),
        Err(RealtimeSinkClosed)
    );
    let stopped_again = cx.update(|cx| view.update(cx, |view, cx| view.stop_realtime(cx)));
    assert!(!stopped_again);
}

#[gpui::test]
fn unsupported_and_subscribe_failure_keep_data_and_recover(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            Series::new(SYMBOL, Period::Min1),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    let data = series_with_closed(4);
    cx.update(|_, cx| view.update(cx, |view, cx| view.set_data(data.clone(), cx)));
    assert_eq!(
        snapshot(cx, &view, |view| view.load_status().clone()),
        LoadStatus::Idle
    );
    let loader = Arc::new(FakeRealtimeLoader::new());
    cx.update(|_, cx| {
        view.update(cx, |view, _| view.set_loader(loader.clone()));
    });
    let baseline = snapshot(cx, &view, |view| {
        (view.series().clone(), view.load_status().clone())
    });

    loader.set_subscribe_reply(SubscribeReply::Unsupported);
    let started = cx.update(|_, cx| view.update(cx, |view, cx| view.restart_realtime(cx)));
    assert!(!started);
    assert_eq!(status(cx, &view), RealtimeStatus::Unsupported);
    assert_eq!(
        snapshot(cx, &view, |view| {
            (view.series().clone(), view.load_status().clone())
        }),
        baseline
    );
    let stopped = cx.update(|_, cx| view.update(cx, |view, cx| view.stop_realtime(cx)));
    assert!(stopped);
    assert_eq!(status(cx, &view), RealtimeStatus::Idle);

    loader.set_subscribe_reply(SubscribeReply::Error);
    let started = cx.update(|_, cx| view.update(cx, |view, cx| view.restart_realtime(cx)));
    assert!(started);
    assert_eq!(status(cx, &view), RealtimeStatus::Subscribing);
    cx.run_until_parked();
    assert_eq!(
        status(cx, &view),
        RealtimeStatus::Error {
            message: "subscribe failed".to_string(),
            retryable: true,
        }
    );
    assert_eq!(
        snapshot(cx, &view, |view| {
            (view.series().clone(), view.load_status().clone())
        }),
        baseline
    );

    loader.set_subscribe_reply(SubscribeReply::Ready);
    let started = cx.update(|_, cx| view.update(cx, |view, cx| view.restart_realtime(cx)));
    assert!(started);
    cx.run_until_parked();
    assert_eq!(status(cx, &view), RealtimeStatus::Subscribed);
    assert_eq!(
        snapshot(cx, &view, |view| {
            (view.series().clone(), view.load_status().clone())
        }),
        baseline
    );
}

#[gpui::test]
fn pending_future_resolving_after_stop_is_unsubscribed_without_overwriting_status(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            series_with_closed(4),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    let loader = Arc::new(FakeRealtimeLoader::new());
    loader.set_subscribe_reply(SubscribeReply::Pending);
    cx.update(|_, cx| {
        view.update(cx, |view, _| view.set_loader(loader.clone()));
    });

    let started = cx.update(|_, cx| view.update(cx, |view, cx| view.restart_realtime(cx)));
    assert!(started);
    assert_eq!(status(cx, &view), RealtimeStatus::Subscribing);
    let stopped = cx.update(|_, cx| view.update(cx, |view, cx| view.stop_realtime(cx)));
    assert!(stopped);
    assert_eq!(status(cx, &view), RealtimeStatus::Idle);

    loader.complete_subscribe_ok();
    cx.run_until_parked();
    assert_eq!(status(cx, &view), RealtimeStatus::Idle);
    assert_eq!(loader.unsubscribe_count(), 1);
    assert_eq!(
        loader.sink(0).send(tick(BASE_TS + 4 * STEP, 100.0, 1.0)),
        Err(RealtimeSinkClosed)
    );

    let started = cx.update(|_, cx| view.update(cx, |view, cx| view.restart_realtime(cx)));
    assert!(started);
    assert_eq!(status(cx, &view), RealtimeStatus::Subscribing);
    loader.complete_subscribe_ok();
    cx.run_until_parked();
    assert_eq!(status(cx, &view), RealtimeStatus::Subscribed);
}

#[gpui::test]
fn restart_while_pending_detaches_old_subscribe_and_explicitly_unsubscribes_late_handle(
    cx: &mut TestAppContext,
) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            series_with_closed(4),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    let loader = Arc::new(FakeRealtimeLoader::new());
    loader.set_subscribe_reply(SubscribeReply::Pending);
    cx.update(|_, cx| {
        view.update(cx, |view, _| view.set_loader(loader.clone()));
    });

    let started = cx.update(|_, cx| view.update(cx, |view, cx| view.restart_realtime(cx)));
    assert!(started);
    assert_eq!(status(cx, &view), RealtimeStatus::Subscribing);
    assert_eq!(loader.subscribe_requests().len(), 1);

    // 旧 subscribe future 仍挂起时再次重启：新 epoch 受理，旧任务不得被取消。
    let started = cx.update(|_, cx| view.update(cx, |view, cx| view.restart_realtime(cx)));
    assert!(started);
    assert_eq!(status(cx, &view), RealtimeStatus::Subscribing);
    assert_eq!(loader.subscribe_requests().len(), 2);
    assert_eq!(loader.explicit_unsubscribe_count(), 0);

    // 旧 future 迟到完成：必须显式 unsubscribe，且不改变新 epoch 的状态。
    loader.complete_subscribe_ok();
    cx.run_until_parked();
    assert_eq!(
        loader.explicit_unsubscribe_count(),
        1,
        "stale subscribe handle must be explicitly unsubscribed"
    );
    assert_eq!(status(cx, &view), RealtimeStatus::Subscribing);
    assert_eq!(loader.subscribe_requests().len(), 2);
    assert_eq!(
        loader.sink(0).send(tick(BASE_TS + 4 * STEP, 100.0, 1.0)),
        Err(RealtimeSinkClosed)
    );

    // 新 future 仍在等待；完成后接管订阅。
    loader.complete_subscribe_ok();
    cx.run_until_parked();
    assert_eq!(status(cx, &view), RealtimeStatus::Subscribed);
    assert_eq!(loader.subscribe_requests().len(), 2);
    assert_eq!(loader.explicit_unsubscribe_count(), 1);
    assert_eq!(loader.unsubscribe_count(), 1);
}

#[gpui::test]
fn closing_sink_channel_reports_retryable_error_and_allows_restart(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            series_with_closed(4),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    let loader = attach_ready_loader(cx, &view);
    let started = cx.update(|_, cx| view.update(cx, |view, cx| view.restart_realtime(cx)));
    assert!(started);
    cx.run_until_parked();
    assert_eq!(status(cx, &view), RealtimeStatus::Subscribed);
    assert_eq!(loader.unsubscribe_count(), 0);

    loader.drop_sinks();
    cx.run_until_parked();
    assert_eq!(
        status(cx, &view),
        RealtimeStatus::Error {
            message: "realtime channel closed".to_string(),
            retryable: true,
        }
    );
    assert_eq!(loader.unsubscribe_count(), 1);

    loader.set_subscribe_reply(SubscribeReply::Ready);
    let started = cx.update(|_, cx| view.update(cx, |view, cx| view.restart_realtime(cx)));
    assert!(started);
    cx.run_until_parked();
    assert_eq!(status(cx, &view), RealtimeStatus::Subscribed);
}

#[gpui::test]
fn dropping_subscribed_view_unsubscribes_and_closes_channel(cx: &mut TestAppContext) {
    let loader = Arc::new(FakeRealtimeLoader::new());
    loader.set_subscribe_reply(SubscribeReply::Ready);
    let view = cx.update(|cx| {
        cx.new(|cx| {
            KLineChartView::new(
                series_with_closed(4),
                ChartConfig::single_pane(),
                Theme::dark(),
                cx,
            )
        })
    });
    cx.update(|cx| view.update(cx, |view, _| view.set_loader(loader.clone())));
    let started = cx.update(|cx| view.update(cx, |view, cx| view.restart_realtime(cx)));
    assert!(started);
    cx.run_until_parked();
    assert_eq!(
        cx.update(|cx| view.read_with(cx, |view, _| view.realtime_status().clone())),
        RealtimeStatus::Subscribed
    );
    let sink = loader.sink(0);
    assert_eq!(loader.unsubscribe_count(), 0);

    drop(view);
    // GPUI 在下一次 App 更新时释放引用计数归零的实体并运行其 Drop。
    cx.update(|_| {});
    assert_eq!(loader.unsubscribe_count(), 1);
    assert_eq!(
        sink.send(tick(BASE_TS + 4 * STEP, 100.0, 1.0)),
        Err(RealtimeSinkClosed)
    );
}

#[gpui::test]
fn status_change_events_are_emitted_in_order_and_once(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            series_with_closed(4),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    let loader = attach_ready_loader(cx, &view);
    let (_listener, events) = install_listener(cx, &view);

    let started = cx.update(|_, cx| view.update(cx, |view, cx| view.restart_realtime(cx)));
    assert!(started);
    cx.run_until_parked();
    assert_eq!(
        status_events(&take_events(&events)),
        vec![RealtimeStatus::Subscribing, RealtimeStatus::Subscribed]
    );

    let stopped = cx.update(|_, cx| view.update(cx, |view, cx| view.stop_realtime(cx)));
    assert!(stopped);
    assert_eq!(
        status_events(&take_events(&events)),
        vec![RealtimeStatus::Idle]
    );

    // 重新订阅后在 Subscribed 时安装新监听器：以当前状态为基线，不补发历史。
    let started = cx.update(|_, cx| view.update(cx, |view, cx| view.restart_realtime(cx)));
    assert!(started);
    cx.run_until_parked();
    assert_eq!(
        status_events(&take_events(&events)),
        vec![RealtimeStatus::Subscribing, RealtimeStatus::Subscribed]
    );
    assert_eq!(status(cx, &view), RealtimeStatus::Subscribed);
    let (_listener_b, events_b) = install_listener(cx, &view);
    assert!(take_events(&events_b).is_empty());
    let stopped = cx.update(|_, cx| view.update(cx, |view, cx| view.stop_realtime(cx)));
    assert!(stopped);
    assert_eq!(
        status_events(&take_events(&events_b)),
        vec![RealtimeStatus::Idle]
    );
    assert!(
        take_events(&events).is_empty(),
        "replaced listener receives nothing"
    );
    assert_eq!(loader.unsubscribe_count(), 2);
}
