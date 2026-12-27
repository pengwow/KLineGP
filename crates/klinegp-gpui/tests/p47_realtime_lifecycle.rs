#![cfg(feature = "gpui-test-support")]
//! P47 自动订阅与加载生命周期：最新页成功自动订阅，切换/刷新/手动数据/更换 loader 先退订，
//! 向前翻页与 Older 重试不改订阅。

mod support;

use std::sync::{Arc, Mutex};

use gpui::{Entity, TestAppContext, VisualTestContext};
use klinegp_core::{
    Bar, LoadError, LoadResponse, LoadStatus, Period, Series, SubscribeRequest, SymbolId, Theme,
};
use klinegp_gpui::{ChartConfig, ChartEvent, ChartEventListener, KLineChartView, RealtimeStatus};
use support::realtime_loader::{FakeRealtimeLoader, LoadReply, SubscribeReply};

const SYMBOL: &str = "P47-RT";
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

fn series_with_closed(symbol: &str, period: Period, count: usize) -> Series {
    Series::from_closed(
        symbol,
        period,
        (0..count).map(|index| bar_at(BASE_TS + index as i64 * STEP, index)),
    )
    .expect("valid deterministic bar fixture")
}

fn initial_series() -> Series {
    series_with_closed(SYMBOL, Period::Min1, 4)
}

fn response(start_ts: i64, count: usize, has_more_older: bool) -> LoadResponse {
    LoadResponse::new(
        (0..count)
            .map(|index| bar_at(start_ts + index as i64 * STEP, index))
            .collect(),
        has_more_older,
    )
}

fn open_view(
    cx: &mut TestAppContext,
    series: Series,
) -> (Entity<KLineChartView>, &mut VisualTestContext) {
    cx.add_window_view(|_window, cx| {
        KLineChartView::new(series, ChartConfig::single_pane(), Theme::dark(), cx)
    })
}

fn read<T>(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    f: impl FnOnce(&KLineChartView) -> T,
) -> T {
    cx.update(|_, cx| view.read_with(cx, |view, _| f(view)))
}

fn status(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> RealtimeStatus {
    read(cx, view, |view| view.realtime_status().clone())
}

fn load_status(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> LoadStatus {
    read(cx, view, |view| view.load_status().clone())
}

fn set_loader(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    loader: &Arc<FakeRealtimeLoader>,
) {
    cx.update(|_, cx| {
        view.update(cx, |view, _| view.set_loader(loader.clone()));
    });
}

fn attach_loader(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    load_reply: LoadReply,
    subscribe_reply: SubscribeReply,
) -> Arc<FakeRealtimeLoader> {
    let loader = Arc::new(FakeRealtimeLoader::new());
    loader.set_load_reply(load_reply);
    loader.set_subscribe_reply(subscribe_reply);
    set_loader(cx, view, &loader);
    loader
}

fn load_latest(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> bool {
    cx.update(|_, cx| view.update(cx, |view, cx| view.load_latest(cx)))
}

fn retry_load(cx: &mut VisualTestContext, view: &Entity<KLineChartView>) -> bool {
    cx.update(|_, cx| view.update(cx, |view, cx| view.retry_load(cx)))
}

fn switch_symbol(cx: &mut VisualTestContext, view: &Entity<KLineChartView>, symbol: &str) -> bool {
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.switch_symbol(SymbolId(symbol.to_owned()), cx)
        })
    })
}

fn switch_period(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
    period: Period,
) -> bool {
    cx.update(|_, cx| view.update(cx, |view, cx| view.switch_period(period, cx)))
}

fn request(symbol: &str, period: Period) -> SubscribeRequest {
    SubscribeRequest {
        symbol: SymbolId(symbol.to_owned()),
        period,
    }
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

#[gpui::test]
fn latest_success_auto_subscribes_and_refresh_stops_old_first(cx: &mut TestAppContext) {
    let (view, cx) = open_view(cx, initial_series());
    let loader = attach_loader(
        cx,
        &view,
        LoadReply::Ready(Ok(response(BASE_TS, 4, false))),
        SubscribeReply::Ready,
    );
    assert!(load_latest(cx, &view));
    cx.run_until_parked();
    assert_eq!(load_status(cx, &view), LoadStatus::Loaded);
    assert_eq!(status(cx, &view), RealtimeStatus::Subscribed);
    assert_eq!(
        loader.subscribe_requests(),
        vec![request(SYMBOL, Period::Min1)]
    );
    assert_eq!(loader.unsubscribe_count(), 0);

    loader.set_load_reply(LoadReply::Pending);
    assert!(load_latest(cx, &view));
    assert_eq!(status(cx, &view), RealtimeStatus::Idle);
    assert_eq!(loader.unsubscribe_count(), 1);
    assert_eq!(load_status(cx, &view), LoadStatus::Loading);
    assert_eq!(loader.subscribe_requests().len(), 1);
    cx.run_until_parked();
    loader.complete_load(Ok(response(BASE_TS, 4, false)));
    cx.run_until_parked();
    assert_eq!(status(cx, &view), RealtimeStatus::Subscribed);
    assert_eq!(loader.subscribe_requests().len(), 2);
    assert_eq!(load_status(cx, &view), LoadStatus::Loaded);
}

#[gpui::test]
fn switch_symbol_and_period_resubscribe_only_after_latest_success(cx: &mut TestAppContext) {
    let (view, cx) = open_view(cx, initial_series());
    let loader = attach_loader(
        cx,
        &view,
        LoadReply::Ready(Ok(response(BASE_TS, 4, false))),
        SubscribeReply::Ready,
    );
    assert!(load_latest(cx, &view));
    cx.run_until_parked();
    assert_eq!(status(cx, &view), RealtimeStatus::Subscribed);
    assert_eq!(loader.subscribe_requests().len(), 1);

    loader.set_load_reply(LoadReply::Pending);
    assert!(switch_symbol(cx, &view, "P47-NEXT"));
    assert_eq!(status(cx, &view), RealtimeStatus::Idle);
    assert_eq!(loader.unsubscribe_count(), 1);
    assert!(read(cx, &view, |view| view.series().is_empty()));
    assert_eq!(loader.subscribe_requests().len(), 1);
    cx.run_until_parked();
    loader.complete_load(Ok(response(BASE_TS, 4, false)));
    cx.run_until_parked();
    assert_eq!(status(cx, &view), RealtimeStatus::Subscribed);
    assert_eq!(
        loader.subscribe_requests(),
        vec![
            request(SYMBOL, Period::Min1),
            request("P47-NEXT", Period::Min1),
        ]
    );

    loader.set_load_reply(LoadReply::Pending);
    assert!(switch_period(cx, &view, Period::Min5));
    assert_eq!(status(cx, &view), RealtimeStatus::Idle);
    assert_eq!(loader.unsubscribe_count(), 2);
    assert!(read(cx, &view, |view| view.series().is_empty()));
    assert_eq!(loader.subscribe_requests().len(), 2);
    cx.run_until_parked();
    loader.complete_load(Ok(response(BASE_TS, 4, false)));
    cx.run_until_parked();
    assert_eq!(status(cx, &view), RealtimeStatus::Subscribed);
    assert_eq!(
        loader.subscribe_requests(),
        vec![
            request(SYMBOL, Period::Min1),
            request("P47-NEXT", Period::Min1),
            request("P47-NEXT", Period::Min5),
        ]
    );
}

#[gpui::test]
fn set_data_and_set_loader_stop_without_auto_resubscribe_and_manual_restart_works(
    cx: &mut TestAppContext,
) {
    let (view, cx) = open_view(cx, initial_series());
    let loader = attach_loader(
        cx,
        &view,
        LoadReply::Ready(Ok(response(BASE_TS, 4, false))),
        SubscribeReply::Ready,
    );
    assert!(load_latest(cx, &view));
    cx.run_until_parked();
    assert_eq!(status(cx, &view), RealtimeStatus::Subscribed);
    assert_eq!(loader.subscribe_requests().len(), 1);

    let new_series = series_with_closed("P47-DATA", Period::Min5, 6);
    cx.update(|_, cx| {
        view.update(cx, |view, cx| view.set_data(new_series, cx));
    });
    assert_eq!(status(cx, &view), RealtimeStatus::Idle);
    assert_eq!(loader.unsubscribe_count(), 1);
    assert_eq!(loader.subscribe_requests().len(), 1);

    let restarted = cx.update(|_, cx| view.update(cx, |view, cx| view.restart_realtime(cx)));
    assert!(restarted);
    cx.run_until_parked();
    assert_eq!(status(cx, &view), RealtimeStatus::Subscribed);
    assert_eq!(
        loader.subscribe_requests(),
        vec![
            request(SYMBOL, Period::Min1),
            request("P47-DATA", Period::Min5),
        ]
    );

    let second = attach_loader(
        cx,
        &view,
        LoadReply::Ready(Ok(response(BASE_TS, 4, false))),
        SubscribeReply::Ready,
    );
    assert_eq!(status(cx, &view), RealtimeStatus::Idle);
    assert_eq!(loader.unsubscribe_count(), 2);
    assert!(second.subscribe_requests().is_empty());
    assert!(second.load_requests().is_empty());

    assert!(load_latest(cx, &view));
    cx.run_until_parked();
    assert_eq!(load_status(cx, &view), LoadStatus::Loaded);
    assert_eq!(status(cx, &view), RealtimeStatus::Subscribed);
    assert_eq!(
        second.subscribe_requests(),
        vec![request("P47-DATA", Period::Min5)]
    );
}

#[gpui::test]
fn older_load_and_older_retry_leave_subscription_unchanged(cx: &mut TestAppContext) {
    let (view, cx) = open_view(cx, initial_series());
    let loader = attach_loader(
        cx,
        &view,
        LoadReply::Ready(Ok(response(BASE_TS, 4, true))),
        SubscribeReply::Ready,
    );
    assert!(load_latest(cx, &view));
    cx.run_until_parked();
    assert_eq!(status(cx, &view), RealtimeStatus::Subscribed);
    assert_eq!(loader.subscribe_requests().len(), 1);
    assert_eq!(loader.unsubscribe_count(), 0);

    loader.set_load_reply(LoadReply::Pending);
    assert!(cx.update(|_, cx| view.update(cx, |view, cx| view.load_older(cx))));
    cx.run_until_parked();
    loader.complete_load(Err(LoadError::new("older timeout", true)));
    cx.run_until_parked();
    assert_eq!(
        load_status(cx, &view),
        LoadStatus::Error {
            message: "older timeout".to_owned(),
            retryable: true,
        }
    );
    assert_eq!(status(cx, &view), RealtimeStatus::Subscribed);
    assert_eq!(loader.unsubscribe_count(), 0);
    assert_eq!(loader.subscribe_requests().len(), 1);

    let older_page = response(BASE_TS - 4 * STEP, 4, false);
    loader.set_load_reply(LoadReply::Ready(Ok(older_page)));
    assert!(retry_load(cx, &view));
    assert_eq!(status(cx, &view), RealtimeStatus::Subscribed);
    assert_eq!(loader.unsubscribe_count(), 0);
    assert_eq!(loader.subscribe_requests().len(), 1);
    cx.run_until_parked();
    assert_eq!(load_status(cx, &view), LoadStatus::Loaded);
    assert_eq!(status(cx, &view), RealtimeStatus::Subscribed);
    assert_eq!(loader.unsubscribe_count(), 0);
    assert_eq!(loader.subscribe_requests().len(), 1);
    assert_eq!(read(cx, &view, |view| view.series().len()), 8);
}

#[gpui::test]
fn latest_retry_success_resubscribes(cx: &mut TestAppContext) {
    let (view, cx) = open_view(cx, initial_series());
    let loader = attach_loader(
        cx,
        &view,
        LoadReply::Ready(Ok(response(BASE_TS, 4, false))),
        SubscribeReply::Ready,
    );
    assert!(load_latest(cx, &view));
    cx.run_until_parked();
    assert_eq!(status(cx, &view), RealtimeStatus::Subscribed);
    let old_series = read(cx, &view, |view| view.series().clone());

    loader.set_load_reply(LoadReply::Pending);
    assert!(load_latest(cx, &view));
    assert_eq!(status(cx, &view), RealtimeStatus::Idle);
    cx.run_until_parked();
    loader.complete_load(Err(LoadError::new("latest timeout", true)));
    cx.run_until_parked();
    assert_eq!(
        load_status(cx, &view),
        LoadStatus::Error {
            message: "latest timeout".to_owned(),
            retryable: true,
        }
    );
    assert_eq!(status(cx, &view), RealtimeStatus::Idle);
    assert_eq!(read(cx, &view, |view| view.series().clone()), old_series);
    assert_eq!(loader.subscribe_requests().len(), 1);
    assert_eq!(loader.unsubscribe_count(), 1);

    loader.set_load_reply(LoadReply::Ready(Ok(response(BASE_TS, 4, false))));
    assert!(retry_load(cx, &view));
    cx.run_until_parked();
    assert_eq!(load_status(cx, &view), LoadStatus::Loaded);
    assert_eq!(status(cx, &view), RealtimeStatus::Subscribed);
    assert_eq!(loader.subscribe_requests().len(), 2);
    assert_eq!(loader.unsubscribe_count(), 1);
}

#[gpui::test]
fn set_data_event_order_is_visible_range_then_realtime_status(cx: &mut TestAppContext) {
    let (view, cx) = open_view(cx, initial_series());
    let loader = attach_loader(
        cx,
        &view,
        LoadReply::Ready(Ok(response(BASE_TS, 4, false))),
        SubscribeReply::Ready,
    );
    assert!(load_latest(cx, &view));
    cx.run_until_parked();
    assert_eq!(status(cx, &view), RealtimeStatus::Subscribed);
    let (_listener, events) = install_listener(cx, &view);
    assert!(take_events(&events).is_empty());

    let new_series = series_with_closed(SYMBOL, Period::Min1, 6);
    cx.update(|_, cx| {
        view.update(cx, |view, cx| view.set_data(new_series, cx));
    });
    let events = take_events(&events);
    assert_eq!(status_events(&events), vec![RealtimeStatus::Idle]);
    assert!(
        events.len() >= 2,
        "expected visible range then status: {events:?}"
    );
    assert!(matches!(
        events[events.len() - 2],
        ChartEvent::VisibleRangeChanged { .. }
    ));
    assert!(matches!(
        &events[events.len() - 1],
        ChartEvent::RealtimeStatusChanged {
            status: RealtimeStatus::Idle
        }
    ));
    assert_eq!(loader.unsubscribe_count(), 1);
}

#[gpui::test]
fn unsupported_loader_still_loads_data_without_retry_loop(cx: &mut TestAppContext) {
    let (view, cx) = open_view(cx, initial_series());
    let loader = attach_loader(
        cx,
        &view,
        LoadReply::Ready(Ok(response(BASE_TS, 4, false))),
        SubscribeReply::Unsupported,
    );
    assert!(load_latest(cx, &view));
    cx.run_until_parked();
    assert_eq!(load_status(cx, &view), LoadStatus::Loaded);
    assert_eq!(status(cx, &view), RealtimeStatus::Unsupported);
    assert_eq!(loader.subscribe_requests().len(), 1);
    assert_eq!(loader.unsubscribe_count(), 0);
    assert_eq!(read(cx, &view, |view| view.series().len()), 4);
    cx.run_until_parked();
    assert_eq!(loader.subscribe_requests().len(), 1);
}
