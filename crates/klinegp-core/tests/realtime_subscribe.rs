//! Task 1: realtime subscription contract in klinegp-core.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use klinegp_core::loader::{
    BoxFuture, DataLoader, LoadError, LoadRequest, LoadResponse, RealtimeBar, RealtimeSink,
    RealtimeSinkClosed, RealtimeSubscription, RealtimeUpdate, SubscribeRequest,
};
use klinegp_core::{Bar, Period, SymbolId, Tick};

fn sample_tick() -> Tick {
    Tick {
        ts: 60_000,
        price: 11.5,
        volume_delta: 2.0,
    }
}

fn sample_realtime_bar() -> RealtimeBar {
    RealtimeBar {
        bar: Bar {
            ts: 60_000,
            open: 10.0,
            high: 12.0,
            low: 9.0,
            close: 11.0,
            volume: 5.0,
        },
        turnover: Some(3.5),
    }
}

#[test]
fn sink_forwards_updates_and_reports_closed() {
    let received: Arc<Mutex<Vec<RealtimeUpdate>>> = Arc::new(Mutex::new(Vec::new()));
    let closed = Arc::new(AtomicBool::new(false));
    let received_for_sink = Arc::clone(&received);
    let closed_for_sink = Arc::clone(&closed);
    let sink = RealtimeSink::new(move |update| {
        if closed_for_sink.load(Ordering::SeqCst) {
            return Err(RealtimeSinkClosed);
        }
        received_for_sink.lock().expect("lock").push(update);
        Ok(())
    });

    let tick = RealtimeUpdate::Tick(sample_tick());
    let bar = RealtimeUpdate::Bar(sample_realtime_bar());
    sink.send(tick.clone()).expect("tick send");
    sink.send(bar.clone()).expect("bar send");

    let got = received.lock().expect("lock").clone();
    assert_eq!(got, vec![tick, bar]);

    let cloned = sink.clone();
    closed.store(true, Ordering::SeqCst);
    assert_eq!(
        cloned.send(RealtimeUpdate::Tick(sample_tick())),
        Err(RealtimeSinkClosed)
    );
    assert_eq!(RealtimeSinkClosed.to_string(), "realtime sink is closed");
}

struct LoadOnly;

impl DataLoader for LoadOnly {
    fn load(&self, _req: LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>> {
        Box::pin(async { Ok(LoadResponse::new(Vec::new(), false)) })
    }
}

struct CountingSubscription {
    count: Arc<AtomicUsize>,
}

impl RealtimeSubscription for CountingSubscription {
    fn unsubscribe(&self) {
        self.count.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn default_subscribe_returns_none_and_loader_stays_object_safe() {
    let loader: Arc<dyn DataLoader> = Arc::new(LoadOnly);
    let sink = RealtimeSink::new(|_| Ok(()));
    let request = SubscribeRequest {
        symbol: SymbolId("P-T1".into()),
        period: Period::Min1,
    };
    assert!(loader.subscribe(request, sink).is_none());

    let count = Arc::new(AtomicUsize::new(0));
    let handle: Box<dyn RealtimeSubscription> = Box::new(CountingSubscription {
        count: Arc::clone(&count),
    });
    handle.unsubscribe();
    assert_eq!(count.load(Ordering::SeqCst), 1);
}

#[test]
fn subscribe_types_preserve_equality_and_clone() {
    let request = SubscribeRequest {
        symbol: SymbolId("P-T1".into()),
        period: Period::Min1,
    };
    assert_eq!(request.clone(), request);
    let update = RealtimeUpdate::Bar(sample_realtime_bar());
    assert_eq!(update.clone(), update);

    let received: Arc<Mutex<Vec<RealtimeUpdate>>> = Arc::new(Mutex::new(Vec::new()));
    let received_for_sink = Arc::clone(&received);
    let sink = RealtimeSink::new(move |update| {
        received_for_sink.lock().expect("lock").push(update);
        Ok(())
    });
    let cloned = sink.clone();
    let tick = RealtimeUpdate::Tick(sample_tick());
    cloned.send(tick.clone()).expect("send via clone");
    sink.send(update.clone()).expect("send via original");
    assert_eq!(
        *received.lock().expect("lock"),
        vec![tick, RealtimeUpdate::Bar(sample_realtime_bar())]
    );
}
