#![cfg(feature = "gpui-test-support")]
//! P45 手动整根 bar 推送：脏标记/计数消费、丢弃与非法输入无副作用、事件与不 notify。

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use gpui::{Entity, TestAppContext, VisualTestContext};
use klinegp_core::{Bar, BarDropReason, BarOutcome, Period, Series, SeriesError, Theme};
use klinegp_gpui::{ChartConfig, ChartEvent, ChartEventListener, KLineChartView};

const SYMBOL: &str = "P45-REALTIME-PUSH";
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

fn bar(index: usize) -> Bar {
    bar_at(BASE_TS + index as i64 * STEP, index)
}

fn series_with_closed(count: usize) -> Series {
    Series::from_closed(SYMBOL, Period::Min1, (0..count).map(bar))
        .expect("valid deterministic bar fixture")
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

fn indicator_values(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
) -> Vec<Vec<Vec<f64>>> {
    snapshot(cx, view, |view| {
        view.indicators()
            .entries()
            .iter()
            .map(|entry| {
                (0..entry.outputs().len())
                    .map(|output| entry.values(output).unwrap_or(&[]).to_vec())
                    .collect()
            })
            .collect()
    })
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

fn observe_notifications(
    cx: &mut VisualTestContext,
    view: &Entity<KLineChartView>,
) -> (Arc<AtomicUsize>, gpui::Subscription) {
    let count = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&count);
    let subscription = cx.update(|_, cx| {
        cx.observe(view, move |_, _| {
            sink.fetch_add(1, Ordering::SeqCst);
        })
    });
    (count, subscription)
}

#[gpui::test]
fn push_bar_marks_dirty_counts_once_and_never_notifies(cx: &mut TestAppContext) {
    let (view, mut cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            series_with_closed(4),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(&mut cx);
    let baseline = snapshot(&mut cx, &view, |view| view.frame_stats());
    assert_eq!(baseline.realtime_updates, 0);
    assert!(!baseline.dirty_consumed);
    let (notifications, _notification_subscription) = observe_notifications(&mut cx, &view);

    let forming = bar(4);
    let outcome = cx.update(|_, cx| view.update(cx, |view, _| view.push_bar(forming, Some(2.0))));
    assert_eq!(outcome, Ok(BarOutcome::StartedForming));
    assert!(snapshot(&mut cx, &view, |view| view.is_realtime_dirty()));
    assert!(snapshot(&mut cx, &view, |view| {
        view.series()
            .last()
            .is_some_and(|bar| bar.close == forming.close)
    }));
    assert_eq!(snapshot(&mut cx, &view, |view| view.series().len()), 5);
    assert_eq!(
        snapshot(&mut cx, &view, |view| view.series().turnover_at(4)),
        Some(2.0)
    );
    // 未 draw：上一帧统计尚未消费本次更新。
    let stats = snapshot(&mut cx, &view, |view| view.frame_stats());
    assert_eq!(stats.realtime_updates, 0);
    assert!(!stats.dirty_consumed);
    assert_eq!(notifications.load(Ordering::SeqCst), 0);

    draw(&mut cx);
    let stats = snapshot(&mut cx, &view, |view| view.frame_stats());
    assert_eq!(stats.realtime_updates, 1);
    assert!(stats.dirty_consumed);
    assert!(!snapshot(&mut cx, &view, |view| view.is_realtime_dirty()));
    assert_eq!(notifications.load(Ordering::SeqCst), 0);

    // 同 ts 更新 + 更晚 ts 滚动：两次有效更新由一次 draw 共同消费。
    let updated = bar_at(BASE_TS + 4 * STEP, 44);
    let outcome = cx.update(|_, cx| view.update(cx, |view, _| view.push_bar(updated, Some(2.5))));
    assert_eq!(outcome, Ok(BarOutcome::UpdatedForming));
    assert!(snapshot(&mut cx, &view, |view| view.is_realtime_dirty()));
    assert_eq!(
        snapshot(&mut cx, &view, |view| view.series().forming().copied()),
        Some(updated)
    );
    assert!(snapshot(&mut cx, &view, |view| {
        view.series()
            .last()
            .is_some_and(|bar| bar.close == updated.close)
    }));

    let rolled = bar(5);
    let outcome = cx.update(|_, cx| view.update(cx, |view, _| view.push_bar(rolled, Some(4.0))));
    assert_eq!(outcome, Ok(BarOutcome::RolledForming));
    assert_eq!(
        snapshot(&mut cx, &view, |view| view
            .series()
            .closed()
            .last()
            .copied()),
        Some(updated)
    );
    assert_eq!(
        snapshot(&mut cx, &view, |view| view.series().forming().copied()),
        Some(rolled)
    );
    assert_eq!(
        snapshot(&mut cx, &view, |view| view.series().turnover_at(4)),
        Some(2.5)
    );
    assert_eq!(
        snapshot(&mut cx, &view, |view| view.series().turnover_at(5)),
        Some(4.0)
    );
    let stats = snapshot(&mut cx, &view, |view| view.frame_stats());
    assert_eq!(stats.realtime_updates, 1, "draw has not happened yet");
    draw(&mut cx);
    let stats = snapshot(&mut cx, &view, |view| view.frame_stats());
    assert_eq!(stats.realtime_updates, 2);
    assert!(stats.dirty_consumed);
    assert!(!snapshot(&mut cx, &view, |view| view.is_realtime_dirty()));

    // 再次单推一次同 ts 更新：下一次 draw 只消费 1 次。
    let rolled_updated = bar_at(BASE_TS + 5 * STEP, 55);
    let outcome =
        cx.update(|_, cx| view.update(cx, |view, _| view.push_bar(rolled_updated, Some(5.0))));
    assert_eq!(outcome, Ok(BarOutcome::UpdatedForming));
    draw(&mut cx);
    let stats = snapshot(&mut cx, &view, |view| view.frame_stats());
    assert_eq!(stats.realtime_updates, 1);
    assert!(stats.dirty_consumed);
    assert!(!snapshot(&mut cx, &view, |view| view.is_realtime_dirty()));
    assert_eq!(snapshot(&mut cx, &view, |view| view.series().len()), 6);
    assert_eq!(
        snapshot(&mut cx, &view, |view| view.series().len_closed()),
        5
    );
    assert_eq!(
        notifications.load(Ordering::SeqCst),
        0,
        "push_bar never notifies"
    );
}

#[gpui::test]
fn push_bar_dropped_and_invalid_inputs_have_no_side_effects(cx: &mut TestAppContext) {
    let (view, mut cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            series_with_closed(4),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(&mut cx);

    let baseline = snapshot(&mut cx, &view, |view| {
        (view.series().clone(), view.series().revision())
    });
    let baseline_indicators = indicator_values(&mut cx, &view);
    let last_closed_ts = BASE_TS + 3 * STEP;

    // 无 forming：重复与更早 ts 均为 AlreadyClosed，不置脏、不改序列/指标。
    let duplicate = cx.update(|_, cx| view.update(cx, |view, _| view.push_bar(bar(3), None)));
    assert_eq!(
        duplicate,
        Ok(BarOutcome::Dropped(BarDropReason::AlreadyClosed {
            bar_ts: last_closed_ts,
            last_closed_ts,
        }))
    );
    assert!(!snapshot(&mut cx, &view, |view| view.is_realtime_dirty()));
    assert_eq!(
        snapshot(&mut cx, &view, |view| {
            (view.series().clone(), view.series().revision())
        }),
        baseline
    );
    assert_eq!(indicator_values(&mut cx, &view), baseline_indicators);

    let earlier = cx.update(|_, cx| view.update(cx, |view, _| view.push_bar(bar(1), Some(1.0))));
    assert_eq!(
        earlier,
        Ok(BarOutcome::Dropped(BarDropReason::AlreadyClosed {
            bar_ts: BASE_TS + STEP,
            last_closed_ts,
        }))
    );
    assert!(!snapshot(&mut cx, &view, |view| view.is_realtime_dirty()));
    assert_eq!(
        snapshot(&mut cx, &view, |view| {
            (view.series().clone(), view.series().revision())
        }),
        baseline
    );
    assert_eq!(indicator_values(&mut cx, &view), baseline_indicators);

    // 非法 bar / 非法 turnover：返回错误且 series、dirty、指标均不变。
    let mut invalid_bar = bar(4);
    invalid_bar.high = invalid_bar.close - 1.0;
    let outcome = cx.update(|_, cx| view.update(cx, |view, _| view.push_bar(invalid_bar, None)));
    assert!(matches!(outcome, Err(SeriesError::Bar(_))));
    assert!(!snapshot(&mut cx, &view, |view| view.is_realtime_dirty()));
    assert_eq!(
        snapshot(&mut cx, &view, |view| {
            (view.series().clone(), view.series().revision())
        }),
        baseline
    );
    assert_eq!(indicator_values(&mut cx, &view), baseline_indicators);

    for invalid_turnover in [f64::NAN, -1.0] {
        let outcome = cx.update(|_, cx| {
            view.update(cx, |view, _| view.push_bar(bar(4), Some(invalid_turnover)))
        });
        assert_eq!(outcome, Err(SeriesError::InvalidTurnover { index: 0 }));
        assert!(!snapshot(&mut cx, &view, |view| view.is_realtime_dirty()));
        assert_eq!(
            snapshot(&mut cx, &view, |view| {
                (view.series().clone(), view.series().revision())
            }),
            baseline
        );
        assert_eq!(indicator_values(&mut cx, &view), baseline_indicators);
    }

    // 建立 forming 并 draw 消费，指标与新基线对齐。
    let outcome = cx.update(|_, cx| view.update(cx, |view, _| view.push_bar(bar(4), None)));
    assert_eq!(outcome, Ok(BarOutcome::StartedForming));
    draw(&mut cx);
    let baseline = snapshot(&mut cx, &view, |view| {
        (view.series().clone(), view.series().revision())
    });
    let baseline_indicators = indicator_values(&mut cx, &view);
    assert!(!snapshot(&mut cx, &view, |view| view.is_realtime_dirty()));

    // forming 存在时，更早 ts（位于最后 closed 与 forming 之间）为 StaleLowerTs。
    let stale_ts = BASE_TS + 3 * STEP + STEP / 2;
    let outcome = cx
        .update(|_, cx| view.update(cx, |view, _| view.push_bar(bar_at(stale_ts, 90), Some(9.0))));
    assert_eq!(
        outcome,
        Ok(BarOutcome::Dropped(BarDropReason::StaleLowerTs {
            bar_ts: stale_ts,
            forming_ts: BASE_TS + 4 * STEP,
        }))
    );
    assert!(!snapshot(&mut cx, &view, |view| view.is_realtime_dirty()));
    assert_eq!(
        snapshot(&mut cx, &view, |view| {
            (view.series().clone(), view.series().revision())
        }),
        baseline
    );
    assert_eq!(indicator_values(&mut cx, &view), baseline_indicators);

    let mut future_invalid = bar(5);
    future_invalid.high = future_invalid.close - 1.0;
    let outcome =
        cx.update(|_, cx| view.update(cx, |view, _| view.push_bar(future_invalid, Some(2.0))));
    assert!(matches!(outcome, Err(SeriesError::Bar(_))));
    assert!(!snapshot(&mut cx, &view, |view| view.is_realtime_dirty()));
    assert_eq!(
        snapshot(&mut cx, &view, |view| {
            (view.series().clone(), view.series().revision())
        }),
        baseline
    );
    assert_eq!(indicator_values(&mut cx, &view), baseline_indicators);

    for invalid_turnover in [f64::NAN, -1.0] {
        let outcome = cx.update(|_, cx| {
            view.update(cx, |view, _| view.push_bar(bar(5), Some(invalid_turnover)))
        });
        assert_eq!(outcome, Err(SeriesError::InvalidTurnover { index: 0 }));
        assert!(!snapshot(&mut cx, &view, |view| view.is_realtime_dirty()));
        assert_eq!(
            snapshot(&mut cx, &view, |view| {
                (view.series().clone(), view.series().revision())
            }),
            baseline
        );
        assert_eq!(indicator_values(&mut cx, &view), baseline_indicators);
    }

    // 再画一帧：没有任何待消费更新/脏标记残留，指标保持不变。
    draw(&mut cx);
    let stats = snapshot(&mut cx, &view, |view| view.frame_stats());
    assert_eq!(stats.realtime_updates, 0);
    assert!(!stats.dirty_consumed);
    assert_eq!(indicator_values(&mut cx, &view), baseline_indicators);
}

#[gpui::test]
fn push_bar_emits_state_events_once_per_call(cx: &mut TestAppContext) {
    let (view, mut cx) = cx.add_window_view(|_window, cx| {
        KLineChartView::new(
            series_with_closed(4),
            ChartConfig::single_pane(),
            Theme::dark(),
            cx,
        )
    });
    draw(&mut cx);
    let (_listener, events) = install_listener(&mut cx, &view);
    let (notifications, _notification_subscription) = observe_notifications(&mut cx, &view);
    assert!(take_events(&events).is_empty());

    // 新 forming 使 bar_count 4 -> 5：恰好一条 VisibleRangeChanged。
    let outcome = cx.update(|_, cx| view.update(cx, |view, _| view.push_bar(bar(4), Some(2.0))));
    assert_eq!(outcome, Ok(BarOutcome::StartedForming));
    let emitted = take_events(&events);
    assert_eq!(
        emitted.len(),
        1,
        "one valid push emits exactly one event: {emitted:?}"
    );
    match &emitted[0] {
        ChartEvent::VisibleRangeChanged { bar_count, .. } => {
            assert_eq!(*bar_count, 5);
        }
        other => panic!("expected VisibleRangeChanged, got {other:?}"),
    }
    assert_eq!(notifications.load(Ordering::SeqCst), 0);

    // 丢弃路径不追加任何事件。
    let outcome = cx.update(|_, cx| view.update(cx, |view, _| view.push_bar(bar(3), None)));
    assert!(matches!(
        outcome,
        Ok(BarOutcome::Dropped(BarDropReason::StaleLowerTs { .. }))
    ));
    assert!(
        take_events(&events).is_empty(),
        "dropped input must not append events"
    );

    // 非法输入不追加任何事件。
    let mut invalid_bar = bar(5);
    invalid_bar.high = invalid_bar.close - 1.0;
    let outcome = cx.update(|_, cx| view.update(cx, |view, _| view.push_bar(invalid_bar, None)));
    assert!(matches!(outcome, Err(SeriesError::Bar(_))));
    let outcome = cx.update(|_, cx| view.update(cx, |view, _| view.push_bar(bar(5), Some(-1.0))));
    assert_eq!(outcome, Err(SeriesError::InvalidTurnover { index: 0 }));
    assert!(
        take_events(&events).is_empty(),
        "invalid input must not append events"
    );

    // 同 ts 有效更新不改变 bar_count/视口：不产生差异事件。
    let updated = bar_at(BASE_TS + 4 * STEP, 44);
    let outcome = cx.update(|_, cx| view.update(cx, |view, _| view.push_bar(updated, Some(2.5))));
    assert_eq!(outcome, Ok(BarOutcome::UpdatedForming));
    assert!(
        take_events(&events).is_empty(),
        "same-ts update has no public state delta"
    );

    // 更晚 ts 滚动 forming 使 bar_count 5 -> 6：恰好一条 VisibleRangeChanged。
    let outcome = cx.update(|_, cx| view.update(cx, |view, _| view.push_bar(bar(5), Some(4.0))));
    assert_eq!(outcome, Ok(BarOutcome::RolledForming));
    let emitted = take_events(&events);
    assert_eq!(
        emitted.len(),
        1,
        "roll emits exactly one event: {emitted:?}"
    );
    match &emitted[0] {
        ChartEvent::VisibleRangeChanged { bar_count, .. } => {
            assert_eq!(*bar_count, 6);
        }
        other => panic!("expected VisibleRangeChanged, got {other:?}"),
    }

    // 滚动后的丢弃/非法输入同样静默。
    let outcome = cx.update(|_, cx| view.update(cx, |view, _| view.push_bar(bar(4), Some(9.0))));
    assert!(matches!(
        outcome,
        Ok(BarOutcome::Dropped(BarDropReason::StaleLowerTs { .. }))
    ));
    let outcome =
        cx.update(|_, cx| view.update(cx, |view, _| view.push_bar(bar(5), Some(f64::NAN))));
    assert_eq!(outcome, Err(SeriesError::InvalidTurnover { index: 0 }));
    assert!(take_events(&events).is_empty());
    assert_eq!(
        notifications.load(Ordering::SeqCst),
        0,
        "push_bar never notifies"
    );
}
