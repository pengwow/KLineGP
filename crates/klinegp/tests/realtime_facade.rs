//! 门面 crate 重导出检查：实时订阅契约类型与视图实时状态均可从 `klinegp` 直接导入。

use klinegp::{
    Bar, BarDropReason, BarOutcome, Period, RealtimeBar, RealtimeSink, RealtimeSinkClosed,
    RealtimeStatus, RealtimeSubscribeFuture, RealtimeSubscription, RealtimeUpdate,
    SubscribeRequest, SymbolId, Tick,
};

struct NoopSubscription;

impl RealtimeSubscription for NoopSubscription {
    fn unsubscribe(&self) {}
}

#[test]
fn realtime_types_are_re_exported_from_facade() {
    let request = SubscribeRequest {
        symbol: SymbolId("FACADE-RT".to_string()),
        period: Period::Min1,
    };
    assert_eq!(request.symbol.0, "FACADE-RT");
    assert_eq!(request.period, Period::Min1);

    let bar = Bar {
        ts: 1_704_067_200_000,
        open: 100.0,
        high: 101.0,
        low: 99.0,
        close: 100.5,
        volume: 1.0,
    };
    let realtime_bar = RealtimeBar {
        bar,
        turnover: Some(2.5),
    };
    assert_eq!(realtime_bar.turnover, Some(2.5));
    assert_eq!(realtime_bar.bar.ts, 1_704_067_200_000);

    let tick = Tick {
        ts: bar.ts,
        price: 100.5,
        volume_delta: 1.0,
    };
    let update = RealtimeUpdate::Tick(tick);
    assert!(matches!(update, RealtimeUpdate::Tick(_)));
    assert!(matches!(
        RealtimeUpdate::Bar(realtime_bar),
        RealtimeUpdate::Bar(_)
    ));

    let status = RealtimeStatus::Idle;
    assert_eq!(status, RealtimeStatus::Idle);

    let outcomes = [
        BarOutcome::UpdatedForming,
        BarOutcome::RolledForming,
        BarOutcome::StartedForming,
        BarOutcome::Dropped(BarDropReason::AlreadyClosed {
            bar_ts: bar.ts,
            last_closed_ts: bar.ts,
        }),
    ];
    assert_eq!(outcomes.len(), 4);

    let subscription: Box<dyn RealtimeSubscription> = Box::new(NoopSubscription);
    subscription.unsubscribe();
    let future: RealtimeSubscribeFuture = Box::pin(async move { Ok(subscription) });
    drop(future);

    // `RealtimeSink::send` 的返回类型必须是 `Result<(), RealtimeSinkClosed>`。
    let send: fn(&RealtimeSink, RealtimeUpdate) -> Result<(), RealtimeSinkClosed> =
        RealtimeSink::send;
    let sink = RealtimeSink::new(|_| Ok(()));
    assert_eq!(send(&sink, update), Ok(()));
}
