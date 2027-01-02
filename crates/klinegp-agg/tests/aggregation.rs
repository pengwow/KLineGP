use klinegp_agg::{
    AggregationBatch, AggregationConfig, ClosedBar, TickAggregator, TickDisposition, TradeTick,
};
use klinegp_core::{Bar, Period, PeriodSpec, PeriodUnit};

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

fn bar_ts(batch: &AggregationBatch, period: Period) -> i64 {
    batch
        .updates
        .iter()
        .find(|update| update.period == period)
        .expect("period should be configured")
        .bar
        .ts
}

fn calendar_periods() -> [Period; 6] {
    [
        Period::Week1,
        Period::Month1,
        Period::Year1,
        Period::Custom(PeriodSpec {
            unit: PeriodUnit::Month,
            span: 2,
        }),
        Period::Custom(PeriodSpec {
            unit: PeriodUnit::Year,
            span: 2,
        }),
        Period::Custom(PeriodSpec {
            unit: PeriodUnit::Week,
            span: 2,
        }),
    ]
}

#[test]
fn fixed_period_buckets_align_to_utc_epoch() {
    // Corrected from the brief: Second1 ts=1_001 -> 1_000 (Second5 would give 0),
    // and Second5 ts=-1 -> -5_000.
    let cases = [
        (Period::Second1, 1_001_i64, 1_000_i64),
        (Period::Second5, -1, -5_000),
        (Period::Min1, 61_000, 60_000),
        (Period::Hour1, 3_600_001, 3_600_000),
        (Period::Day1, 86_400_001, 86_400_000),
        (
            Period::Custom(PeriodSpec {
                unit: PeriodUnit::Second,
                span: 2,
            }),
            2_001,
            2_000,
        ),
    ];
    for (period, ts_ms, expected_ts) in cases {
        let mut agg = aggregator(&[period]);
        let batch = agg.push(tick(ts_ms, 10.0, 1.0));
        assert_eq!(batch.issued, TickDisposition::Applied, "period {period:?}");
        assert_eq!(batch.updates.len(), 1, "period {period:?}");
        assert_eq!(batch.updates[0].period, period);
        assert_eq!(
            batch.updates[0].bar.ts, expected_ts,
            "unexpected bucket for {period:?} at ts {ts_ms}"
        );
    }
}

#[test]
fn tick_updates_forming_bar() {
    let mut agg = aggregator(&[Period::Min1]);
    let first = agg.push(tick(60_000, 10.0, 2.0));
    assert_eq!(first.issued, TickDisposition::Applied);
    assert_eq!(first.updates.len(), 1);
    assert_eq!(first.updates[0].closed, None);
    assert_eq!(
        first.updates[0].bar,
        bar(60_000, 10.0, 10.0, 10.0, 10.0, 2.0)
    );
    assert_eq!(first.updates[0].turnover, 20.0);

    let second = agg.push(tick(60_001, 12.0, 3.0));
    assert_eq!(second.issued, TickDisposition::Applied);
    let update = &second.updates[0];
    assert_eq!(update.bar, bar(60_000, 10.0, 12.0, 10.0, 12.0, 5.0));
    assert_eq!(update.turnover, 56.0);
    assert_eq!(update.closed, None);
    assert_eq!(agg.snapshot(Period::Min1), Some(update.bar));
}

#[test]
fn tick_rolls_over_and_emits_closed() {
    let mut agg = aggregator(&[Period::Min1]);
    agg.push(tick(60_000, 10.0, 2.0));
    agg.push(tick(60_001, 12.0, 3.0));

    let batch = agg.push(tick(120_000, 9.0, 1.0));
    assert_eq!(batch.issued, TickDisposition::Applied);
    let update = &batch.updates[0];
    let previous = bar(60_000, 10.0, 12.0, 10.0, 12.0, 5.0);
    assert_eq!(
        update.closed,
        Some(ClosedBar {
            bar: previous,
            turnover: 56.0,
        })
    );
    assert_eq!(update.bar, bar(120_000, 9.0, 9.0, 9.0, 9.0, 1.0));
    assert_eq!(update.turnover, 9.0);
    assert_eq!(agg.snapshot(Period::Min1), Some(update.bar));
}

#[test]
fn multi_period_updates_and_independent_rollover() {
    let mut agg = aggregator(&[Period::Min1, Period::Min5]);
    let batches = [
        agg.push(tick(60_000, 10.0, 1.0)),
        agg.push(tick(120_000, 11.0, 1.0)),
        agg.push(tick(240_000, 12.0, 1.0)),
        agg.push(tick(300_000, 13.0, 1.0)),
    ];
    for batch in &batches {
        assert_eq!(batch.issued, TickDisposition::Applied);
        assert_eq!(batch.updates.len(), 2);
        assert_eq!(batch.updates[0].period, Period::Min1);
        assert_eq!(batch.updates[1].period, Period::Min5);
    }

    let first = &batches[0];
    assert_eq!(
        first.updates[0].bar,
        bar(60_000, 10.0, 10.0, 10.0, 10.0, 1.0)
    );
    assert_eq!(first.updates[0].turnover, 10.0);
    assert_eq!(first.updates[0].closed, None);
    assert_eq!(first.updates[1].bar, bar(0, 10.0, 10.0, 10.0, 10.0, 1.0));
    assert_eq!(first.updates[1].turnover, 10.0);
    assert_eq!(first.updates[1].closed, None);

    let second = &batches[1];
    let min1 = &second.updates[0];
    assert_eq!(
        min1.closed,
        Some(ClosedBar {
            bar: bar(60_000, 10.0, 10.0, 10.0, 10.0, 1.0),
            turnover: 10.0,
        })
    );
    assert_eq!(min1.bar, bar(120_000, 11.0, 11.0, 11.0, 11.0, 1.0));
    assert_eq!(min1.turnover, 11.0);
    let min5 = &second.updates[1];
    assert_eq!(min5.closed, None);
    assert_eq!(min5.bar, bar(0, 10.0, 11.0, 10.0, 11.0, 2.0));
    assert_eq!(min5.turnover, 21.0);

    let third = &batches[2];
    let min1 = &third.updates[0];
    assert_eq!(
        min1.closed,
        Some(ClosedBar {
            bar: bar(120_000, 11.0, 11.0, 11.0, 11.0, 1.0),
            turnover: 11.0,
        })
    );
    assert_eq!(min1.bar, bar(240_000, 12.0, 12.0, 12.0, 12.0, 1.0));
    assert_eq!(min1.turnover, 12.0);
    let min5 = &third.updates[1];
    assert_eq!(min5.closed, None);
    assert_eq!(min5.bar, bar(0, 10.0, 12.0, 10.0, 12.0, 3.0));
    assert_eq!(min5.turnover, 33.0);

    let fourth = &batches[3];
    let min1 = &fourth.updates[0];
    assert_eq!(
        min1.closed,
        Some(ClosedBar {
            bar: bar(240_000, 12.0, 12.0, 12.0, 12.0, 1.0),
            turnover: 12.0,
        })
    );
    assert_eq!(min1.bar, bar(300_000, 13.0, 13.0, 13.0, 13.0, 1.0));
    assert_eq!(min1.turnover, 13.0);
    let min5 = &fourth.updates[1];
    assert_eq!(
        min5.closed,
        Some(ClosedBar {
            bar: bar(0, 10.0, 12.0, 10.0, 12.0, 3.0),
            turnover: 33.0,
        })
    );
    assert_eq!(min5.bar, bar(300_000, 13.0, 13.0, 13.0, 13.0, 1.0));
    assert_eq!(min5.turnover, 13.0);
}

#[test]
fn empty_buckets_are_skipped() {
    let mut agg = aggregator(&[Period::Min1]);
    agg.push(tick(60_000, 10.0, 1.0));
    let batch = agg.push(tick(180_000, 11.0, 2.0));
    assert_eq!(batch.issued, TickDisposition::Applied);
    assert_eq!(batch.updates.len(), 1);
    let update = &batch.updates[0];
    let closed = update
        .closed
        .as_ref()
        .expect("previous bucket should close");
    assert_eq!(closed.bar.ts, 60_000);
    assert_eq!(closed.turnover, 10.0);
    assert_eq!(update.bar.ts, 180_000);
    assert_eq!(update.bar, bar(180_000, 11.0, 11.0, 11.0, 11.0, 2.0));
    assert_eq!(update.turnover, 22.0);
}

#[test]
fn extreme_timestamps_do_not_panic() {
    let mut agg = aggregator(&[Period::Min1]);
    let first = agg.push(tick(i64::MIN, 10.0, 1.0));
    assert_eq!(first.issued, TickDisposition::Applied);
    assert_eq!(first.updates.len(), 1);
    assert_eq!(first.updates[0].bar.ts, i64::MIN);
    assert_eq!(first.updates[0].closed, None);
    assert_eq!(first.updates[0].turnover, 10.0);
    assert_eq!(agg.snapshot(Period::Min1).map(|bar| bar.ts), Some(i64::MIN));

    let second = agg.push(tick(i64::MAX, 11.0, 2.0));
    assert_eq!(second.issued, TickDisposition::Applied);
    assert_eq!(second.updates.len(), 1);
    let update = &second.updates[0];
    let closed = update
        .closed
        .as_ref()
        .expect("the i64::MIN bucket should close");
    assert_eq!(closed.bar.ts, i64::MIN);
    assert_eq!(closed.bar, bar(i64::MIN, 10.0, 10.0, 10.0, 10.0, 1.0));
    assert_eq!(closed.turnover, 10.0);
    assert_eq!(update.bar.ts, 9_223_372_036_854_720_000);
    assert_eq!(
        update.bar,
        bar(9_223_372_036_854_720_000, 11.0, 11.0, 11.0, 11.0, 2.0)
    );
    assert_eq!(update.turnover, 22.0);
}

#[test]
fn extreme_calendar_timestamps_do_not_panic() {
    let periods = [
        Period::Week1,
        Period::Month1,
        Period::Year1,
        Period::Custom(PeriodSpec {
            unit: PeriodUnit::Week,
            span: u32::MAX,
        }),
        Period::Custom(PeriodSpec {
            unit: PeriodUnit::Month,
            span: u32::MAX,
        }),
        Period::Custom(PeriodSpec {
            unit: PeriodUnit::Year,
            span: u32::MAX,
        }),
    ];
    for period in periods {
        let mut agg = aggregator(&[period]);
        let first = agg.push(tick(i64::MIN, 10.0, 1.0));
        assert_eq!(first.issued, TickDisposition::Applied, "period {period:?}");
        assert_eq!(first.updates.len(), 1);
        assert_eq!(first.updates[0].bar.ts, i64::MIN, "period {period:?}");
        assert_eq!(first.updates[0].closed, None);

        let second = agg.push(tick(i64::MAX, 11.0, 2.0));
        assert_eq!(second.issued, TickDisposition::Applied, "period {period:?}");
        let update = &second.updates[0];
        let closed = update
            .closed
            .as_ref()
            .unwrap_or_else(|| panic!("period {period:?} should close the closed bucket"));
        assert_eq!(closed.bar.ts, i64::MIN, "period {period:?}");
        assert!(update.bar.ts > i64::MIN, "period {period:?}");
    }
}

#[test]
fn snapshot_returns_forming_bar_and_unknown_period_none() {
    let mut agg = aggregator(&[Period::Min1]);
    assert_eq!(agg.snapshot(Period::Min1), None);
    assert_eq!(agg.snapshot(Period::Min5), None);

    agg.push(tick(60_000, 10.0, 1.0));
    let forming = bar(60_000, 10.0, 10.0, 10.0, 10.0, 1.0);
    assert_eq!(agg.snapshot(Period::Min1), Some(forming));
    assert_eq!(agg.snapshot(Period::Min5), None);
}

#[test]
fn utc_calendar_periods_align() {
    let periods = calendar_periods();

    // 2024-03-10 12:00 UTC.
    let mut agg = aggregator(&periods);
    let batch = agg.push(tick(1_710_072_000_000, 10.0, 1.0));
    assert_eq!(batch.issued, TickDisposition::Applied);
    assert_eq!(bar_ts(&batch, Period::Week1), 1_709_510_400_000);
    assert_eq!(bar_ts(&batch, Period::Month1), 1_709_251_200_000);
    assert_eq!(bar_ts(&batch, Period::Year1), 1_704_067_200_000);

    // 2024-04-15 00:00 UTC: a two-month span anchors on the even month index.
    let mut agg = aggregator(&periods);
    let batch = agg.push(tick(1_713_139_200_000, 10.0, 1.0));
    assert_eq!(batch.issued, TickDisposition::Applied);
    let month2 = Period::Custom(PeriodSpec {
        unit: PeriodUnit::Month,
        span: 2,
    });
    assert_eq!(bar_ts(&batch, month2), 1_709_251_200_000);

    // 2025-01-01 00:00 UTC: a two-year span anchors back to 2024.
    let mut agg = aggregator(&periods);
    let batch = agg.push(tick(1_735_689_600_000, 10.0, 1.0));
    assert_eq!(batch.issued, TickDisposition::Applied);
    let year2 = Period::Custom(PeriodSpec {
        unit: PeriodUnit::Year,
        span: 2,
    });
    assert_eq!(bar_ts(&batch, year2), 1_704_067_200_000);

    // 2024-03-08 00:00 UTC: a two-week span starts on 2024-02-26.
    let mut agg = aggregator(&periods);
    let batch = agg.push(tick(1_709_856_000_000, 10.0, 1.0));
    assert_eq!(batch.issued, TickDisposition::Applied);
    let week2 = Period::Custom(PeriodSpec {
        unit: PeriodUnit::Week,
        span: 2,
    });
    assert_eq!(bar_ts(&batch, week2), 1_708_905_600_000);
}
