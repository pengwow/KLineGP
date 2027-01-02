use klinegp_agg::{
    AggregationConfig, SeedError, TickAggregator, TickDisposition, TickIssue, TradeTick,
};
use klinegp_core::{Bar, BarError, Period};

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

#[test]
fn seed_history_then_push_new_bucket() {
    let mut agg = aggregator(&[Period::Min1]);
    let bars = [
        bar(60_000, 10.0, 12.0, 9.0, 11.0, 5.0),
        bar(120_000, 11.0, 13.0, 10.0, 12.0, 7.0),
    ];
    agg.seed(Period::Min1, &bars).unwrap();
    assert_eq!(agg.snapshot(Period::Min1), Some(bars[1]));

    let batch = agg.push(tick(180_000, 14.0, 2.0));
    assert_eq!(batch.issued, TickDisposition::Applied);
    assert_eq!(batch.updates.len(), 1);
    let update = &batch.updates[0];
    assert_eq!(update.period, Period::Min1);
    assert_eq!(update.closed, None);
    assert_eq!(update.bar, bar(180_000, 14.0, 14.0, 14.0, 14.0, 2.0));
    assert_eq!(update.turnover, 28.0);
    assert_eq!(agg.snapshot(Period::Min1), Some(update.bar));
}

#[test]
fn tick_inside_seeded_closed_bucket_is_out_of_order() {
    let mut agg = aggregator(&[Period::Min1]);
    let seeded = bar(60_000, 10.0, 12.0, 9.0, 11.0, 5.0);
    agg.seed(Period::Min1, &[seeded]).unwrap();

    let rejected = agg.push(tick(60_500, 20.0, 1.0));
    assert_eq!(
        rejected.issued,
        TickDisposition::Ignored(TickIssue::OutOfOrder)
    );
    assert!(rejected.updates.is_empty());
    assert_eq!(agg.snapshot(Period::Min1), Some(seeded));

    let batch = agg.push(tick(120_000, 14.0, 2.0));
    assert_eq!(batch.issued, TickDisposition::Applied);
    assert_eq!(batch.updates.len(), 1);
    assert_eq!(batch.updates[0].closed, None);
    assert_eq!(
        batch.updates[0].bar,
        bar(120_000, 14.0, 14.0, 14.0, 14.0, 2.0)
    );
    assert_eq!(batch.updates[0].turnover, 28.0);
    assert_eq!(agg.snapshot(Period::Min1), Some(batch.updates[0].bar));
}

#[test]
fn multi_period_tick_atomic_when_one_period_closed() {
    let mut agg = aggregator(&[Period::Min1, Period::Min5]);
    let min1_seed = bar(60_000, 10.0, 12.0, 9.0, 11.0, 5.0);
    let min5_seed = bar(0, 7.0, 8.0, 6.0, 7.5, 3.0);
    agg.seed(Period::Min1, &[min1_seed]).unwrap();
    agg.seed(Period::Min5, &[min5_seed]).unwrap();

    // 120_000 is a newer Min1 bucket but still lands in Min5's seeded, closed
    // bucket 0, so the whole tick is ignored.
    let rejected = agg.push(tick(120_000, 14.0, 2.0));
    assert_eq!(
        rejected.issued,
        TickDisposition::Ignored(TickIssue::OutOfOrder)
    );
    assert!(rejected.updates.is_empty());
    assert_eq!(agg.snapshot(Period::Min1), Some(min1_seed));
    assert_eq!(agg.snapshot(Period::Min5), Some(min5_seed));

    // 300_000 is newer than both seeded buckets, so both periods open a forming bar.
    let batch = agg.push(tick(300_000, 14.0, 2.0));
    assert_eq!(batch.issued, TickDisposition::Applied);
    assert_eq!(batch.updates.len(), 2);
    let expected = bar(300_000, 14.0, 14.0, 14.0, 14.0, 2.0);
    assert_eq!(batch.updates[0].period, Period::Min1);
    assert_eq!(batch.updates[0].closed, None);
    assert_eq!(batch.updates[0].bar, expected);
    assert_eq!(batch.updates[0].turnover, 28.0);
    assert_eq!(batch.updates[1].period, Period::Min5);
    assert_eq!(batch.updates[1].closed, None);
    assert_eq!(batch.updates[1].bar, expected);
    assert_eq!(batch.updates[1].turnover, 28.0);
    assert_eq!(agg.snapshot(Period::Min1), Some(expected));
    assert_eq!(agg.snapshot(Period::Min5), Some(expected));
}

#[test]
fn seed_errors_are_atomic() {
    let valid = bar(60_000, 10.0, 12.0, 9.0, 11.0, 5.0);
    let later = bar(120_000, 11.0, 13.0, 10.0, 12.0, 7.0);

    // Unknown period.
    let mut agg = aggregator(&[Period::Min1]);
    assert_eq!(
        agg.seed(Period::Min5, &[bar(0, 10.0, 12.0, 9.0, 11.0, 5.0)]),
        Err(SeedError::UnknownPeriod(Period::Min5))
    );
    assert_eq!(agg.snapshot(Period::Min1), None);

    // Already started: any push sets started, even an ignored invalid tick.
    let mut agg = aggregator(&[Period::Min1]);
    let invalid = TradeTick {
        ts_ms: 60_000,
        price: -1.0,
        volume: 1.0,
        turnover: None,
    };
    assert!(matches!(
        agg.push(invalid).issued,
        TickDisposition::Ignored(TickIssue::InvalidTick(_))
    ));
    assert_eq!(
        agg.seed(Period::Min1, &[valid]),
        Err(SeedError::AlreadyStarted)
    );
    assert_eq!(agg.snapshot(Period::Min1), None);

    let mut agg = aggregator(&[Period::Min1]);
    assert_eq!(
        agg.push(tick(60_000, 10.0, 1.0)).issued,
        TickDisposition::Applied
    );
    let snapshot = agg.snapshot(Period::Min1);
    assert_eq!(
        agg.seed(Period::Min1, &[later]),
        Err(SeedError::AlreadyStarted)
    );
    assert_eq!(agg.snapshot(Period::Min1), snapshot);

    // Already seeded: a second seed fails and keeps the first seed's snapshot.
    let mut agg = aggregator(&[Period::Min1]);
    agg.seed(Period::Min1, &[valid]).unwrap();
    assert_eq!(
        agg.seed(Period::Min1, &[later]),
        Err(SeedError::AlreadySeeded(Period::Min1))
    );
    assert_eq!(agg.snapshot(Period::Min1), Some(valid));

    // Invalid bar at index 1 (high < close): nothing is written, and a later
    // valid seed of the same period still succeeds.
    let mut agg = aggregator(&[Period::Min1]);
    let bad = bar(120_000, 10.0, 8.0, 9.0, 12.0, 5.0);
    assert_eq!(
        agg.seed(Period::Min1, &[valid, bad]),
        Err(SeedError::InvalidBar {
            index: 1,
            source: BarError::InvalidOhlc {
                open: 10.0,
                high: 8.0,
                low: 9.0,
                close: 12.0,
            },
        })
    );
    assert_eq!(agg.snapshot(Period::Min1), None);
    agg.seed(Period::Min1, &[valid])
        .expect("a failed seed must not mark the period seeded");
    assert_eq!(agg.snapshot(Period::Min1), Some(valid));

    // Validation runs before alignment: an invalid, misaligned bar is InvalidBar.
    let mut agg = aggregator(&[Period::Min5]);
    assert!(matches!(
        agg.seed(Period::Min5, &[bad]),
        Err(SeedError::InvalidBar { index: 0, .. })
    ));
    assert_eq!(agg.snapshot(Period::Min5), None);

    // Not aligned: Min5 bars must start on multiples of 300_000.
    let mut agg = aggregator(&[Period::Min5]);
    assert_eq!(
        agg.seed(Period::Min5, &[valid]),
        Err(SeedError::NotAligned {
            index: 0,
            ts: 60_000,
            bucket_start: 0,
        })
    );
    assert_eq!(agg.snapshot(Period::Min5), None);

    // Not increasing: equal timestamps.
    let mut agg = aggregator(&[Period::Min1]);
    assert_eq!(
        agg.seed(Period::Min1, &[later, later]),
        Err(SeedError::NotIncreasing { index: 1 })
    );
    assert_eq!(agg.snapshot(Period::Min1), None);

    // Not increasing: decreasing timestamps.
    let mut agg = aggregator(&[Period::Min1]);
    assert_eq!(
        agg.seed(Period::Min1, &[later, valid]),
        Err(SeedError::NotIncreasing { index: 1 })
    );
    assert_eq!(agg.snapshot(Period::Min1), None);

    // NotIncreasing is checked before NotAligned: 60_000 after 300_000 is both
    // decreasing and misaligned for Min5.
    let mut agg = aggregator(&[Period::Min5]);
    let aligned = bar(300_000, 10.0, 12.0, 9.0, 11.0, 5.0);
    assert_eq!(
        agg.seed(Period::Min5, &[aligned, valid]),
        Err(SeedError::NotIncreasing { index: 1 })
    );
    assert_eq!(agg.snapshot(Period::Min5), None);
}

#[test]
fn empty_seed_marks_period_seeded_without_touching_state() {
    let mut agg = aggregator(&[Period::Min1]);
    agg.seed(Period::Min1, &[]).unwrap();
    assert_eq!(agg.snapshot(Period::Min1), None);
    assert_eq!(
        agg.seed(Period::Min1, &[]),
        Err(SeedError::AlreadySeeded(Period::Min1))
    );
    assert_eq!(agg.snapshot(Period::Min1), None);

    // The period is seeded but not started: the first tick still opens a forming bar.
    let batch = agg.push(tick(60_000, 10.0, 2.0));
    assert_eq!(batch.issued, TickDisposition::Applied);
    assert_eq!(batch.updates[0].closed, None);
    assert_eq!(
        batch.updates[0].bar,
        bar(60_000, 10.0, 10.0, 10.0, 10.0, 2.0)
    );
}
