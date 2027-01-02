use std::sync::Arc;

use klinegp_agg::{
    AggregationConfig, TickAggregator, TickDisposition, TickField, TickIssue, TradeTick,
    TradingSession,
};
use klinegp_core::{Bar, Period};

fn bar(ts: i64, open: f64, high: f64, low: f64, close: f64, volume: f64) -> Bar {
    Bar {
        ts,
        open,
        high,
        low,
        close,
        volume,
    }
}

fn tick(ts_ms: i64, price: f64, volume: f64) -> TradeTick {
    TradeTick {
        ts_ms,
        price,
        volume,
        turnover: None,
    }
}

fn aggregator(periods: &[Period]) -> TickAggregator {
    TickAggregator::new(AggregationConfig::new(periods.iter().copied()))
        .expect("periods should form a valid config")
}

struct ClosedEarly;

impl TradingSession for ClosedEarly {
    fn is_open(&self, utc_ms: i64) -> bool {
        !(0..10_000).contains(&utc_ms)
    }
}

#[test]
fn invalid_ticks_are_ignored_without_state_change() {
    let mut agg = aggregator(&[Period::Min1]);
    let cases = [
        (
            TradeTick {
                ts_ms: 60_000,
                price: f64::NAN,
                volume: 1.0,
                turnover: None,
            },
            TickField::Price,
        ),
        (
            TradeTick {
                ts_ms: 60_000,
                price: f64::INFINITY,
                volume: 1.0,
                turnover: None,
            },
            TickField::Price,
        ),
        (
            TradeTick {
                ts_ms: 60_000,
                price: -1.0,
                volume: 1.0,
                turnover: None,
            },
            TickField::Price,
        ),
        (
            TradeTick {
                ts_ms: 60_000,
                price: 1.0,
                volume: f64::INFINITY,
                turnover: None,
            },
            TickField::Volume,
        ),
        (
            TradeTick {
                ts_ms: 60_000,
                price: 1.0,
                volume: -1.0,
                turnover: None,
            },
            TickField::Volume,
        ),
        (
            TradeTick {
                ts_ms: 60_000,
                price: 1.0,
                volume: 1.0,
                turnover: Some(-1.0),
            },
            TickField::Turnover,
        ),
        (
            TradeTick {
                ts_ms: 60_000,
                price: 1.0,
                volume: 1.0,
                turnover: Some(f64::NAN),
            },
            TickField::Turnover,
        ),
    ];
    for (bad, field) in cases {
        let batch = agg.push(bad);
        assert_eq!(
            batch.issued,
            TickDisposition::Ignored(TickIssue::InvalidTick(field))
        );
        assert!(batch.updates.is_empty());
        assert_eq!(agg.snapshot(Period::Min1), None);
    }

    let batch = agg.push(tick(60_000, 10.0, 2.0));
    assert_eq!(batch.issued, TickDisposition::Applied);
    assert_eq!(batch.updates.len(), 1);
    assert_eq!(batch.updates[0].turnover, 20.0);
    assert_eq!(
        agg.snapshot(Period::Min1),
        Some(bar(60_000, 10.0, 10.0, 10.0, 10.0, 2.0))
    );
}

#[test]
fn zero_price_is_accepted_with_zero_turnover() {
    let mut agg = aggregator(&[Period::Min1]);
    let batch = agg.push(tick(60_000, 0.0, 2.0));
    assert_eq!(batch.issued, TickDisposition::Applied);
    assert_eq!(batch.updates.len(), 1);
    assert_eq!(batch.updates[0].bar, bar(60_000, 0.0, 0.0, 0.0, 0.0, 2.0));
    assert_eq!(batch.updates[0].turnover, 0.0);
}

#[test]
fn session_rejects_tick() {
    let config = AggregationConfig::new([Period::Min1]).with_session(Arc::new(ClosedEarly));
    let mut agg = TickAggregator::new(config).expect("valid config");

    let rejected = agg.push(tick(5_000, 10.0, 1.0));
    assert_eq!(
        rejected.issued,
        TickDisposition::Ignored(TickIssue::NotTradingTime)
    );
    assert!(rejected.updates.is_empty());
    assert_eq!(agg.snapshot(Period::Min1), None);

    let applied = agg.push(tick(60_000, 10.0, 1.0));
    assert_eq!(applied.issued, TickDisposition::Applied);
    assert_eq!(
        agg.snapshot(Period::Min1),
        Some(bar(60_000, 10.0, 10.0, 10.0, 10.0, 1.0))
    );

    // The session check runs before the out-of-order check.
    let rejected = agg.push(tick(5_000, 11.0, 2.0));
    assert_eq!(
        rejected.issued,
        TickDisposition::Ignored(TickIssue::NotTradingTime)
    );
    assert!(rejected.updates.is_empty());
    assert_eq!(
        agg.snapshot(Period::Min1),
        Some(bar(60_000, 10.0, 10.0, 10.0, 10.0, 1.0))
    );

    // Without a session the same early tick is accepted.
    let mut open = aggregator(&[Period::Min1]);
    let batch = open.push(tick(5_000, 10.0, 1.0));
    assert_eq!(batch.issued, TickDisposition::Applied);
    assert_eq!(
        open.snapshot(Period::Min1),
        Some(bar(0, 10.0, 10.0, 10.0, 10.0, 1.0))
    );
}

#[test]
fn duplicate_tick_is_ignored() {
    let mut agg = aggregator(&[Period::Min1]);
    let original = tick(60_000, 10.0, 2.0);
    let first = agg.push(original);
    assert_eq!(first.issued, TickDisposition::Applied);
    let expected = bar(60_000, 10.0, 10.0, 10.0, 10.0, 2.0);
    assert_eq!(agg.snapshot(Period::Min1), Some(expected));
    assert_eq!(first.updates[0].turnover, 20.0);

    let duplicate = agg.push(original);
    assert_eq!(
        duplicate.issued,
        TickDisposition::Ignored(TickIssue::Duplicate)
    );
    assert!(duplicate.updates.is_empty());
    assert_eq!(agg.snapshot(Period::Min1), Some(expected));

    // Same timestamp with different fields is not a duplicate; it updates the forming bar.
    let batch = agg.push(tick(60_000, 12.0, 1.0));
    assert_eq!(batch.issued, TickDisposition::Applied);
    assert_eq!(batch.updates.len(), 1);
    assert_eq!(
        batch.updates[0].bar,
        bar(60_000, 10.0, 12.0, 10.0, 12.0, 3.0)
    );
    assert_eq!(batch.updates[0].turnover, 32.0);
    assert_eq!(agg.snapshot(Period::Min1), Some(batch.updates[0].bar));
}

#[test]
fn out_of_order_is_ignored_without_moving_watermark() {
    let mut agg = aggregator(&[Period::Min1]);
    let first = agg.push(tick(60_000, 10.0, 1.0));
    assert_eq!(first.issued, TickDisposition::Applied);
    let expected = bar(60_000, 10.0, 10.0, 10.0, 10.0, 1.0);
    assert_eq!(agg.snapshot(Period::Min1), Some(expected));

    let stale = agg.push(tick(59_999, 20.0, 1.0));
    assert_eq!(
        stale.issued,
        TickDisposition::Ignored(TickIssue::OutOfOrder)
    );
    assert!(stale.updates.is_empty());
    assert_eq!(agg.snapshot(Period::Min1), Some(expected));

    let next = agg.push(tick(60_001, 11.0, 2.0));
    assert_eq!(next.issued, TickDisposition::Applied);
    assert_eq!(next.updates.len(), 1);
    assert_eq!(
        next.updates[0].bar,
        bar(60_000, 10.0, 11.0, 10.0, 11.0, 3.0)
    );
    assert_eq!(next.updates[0].turnover, 32.0);
    assert_eq!(agg.snapshot(Period::Min1), Some(next.updates[0].bar));
}

#[test]
fn multi_invalid_tick_reports_first_field_in_price_volume_turnover_order() {
    let mut agg = aggregator(&[Period::Min1]);
    let cases = [
        (
            TradeTick {
                ts_ms: 60_000,
                price: -1.0,
                volume: -1.0,
                turnover: Some(-1.0),
            },
            TickField::Price,
        ),
        (
            TradeTick {
                ts_ms: 60_000,
                price: 10.0,
                volume: -1.0,
                turnover: Some(-1.0),
            },
            TickField::Volume,
        ),
    ];
    for (bad, field) in cases {
        let batch = agg.push(bad);
        assert_eq!(
            batch.issued,
            TickDisposition::Ignored(TickIssue::InvalidTick(field))
        );
        assert!(batch.updates.is_empty());
        assert_eq!(agg.snapshot(Period::Min1), None);
    }
}
