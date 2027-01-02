use std::sync::Arc;

use klinegp_agg::{AggregationConfig, TickAggregator, TickDisposition, TradeTick};
use klinegp_core::{
    ChartTimeZone, Period, PeriodSpec, PeriodUnit, TimeZoneOffset, TimeZoneResolver,
};

/// A test time zone described by `(start_utc_ms, offset_minutes)` steps.
struct FakeZone {
    steps: Vec<(i64, i32)>,
}

impl TimeZoneResolver for FakeZone {
    fn offset_at(&self, utc_ms: i64) -> TimeZoneOffset {
        let minutes = self
            .steps
            .iter()
            .rev()
            .find(|(start, _)| *start <= utc_ms)
            .map(|(_, minutes)| *minutes)
            .unwrap_or(self.steps[0].1);
        TimeZoneOffset::new(minutes).expect("test offset stays within the supported range")
    }
}

fn fake_zone(steps: &[(i64, i32)]) -> ChartTimeZone {
    ChartTimeZone::resolver(Arc::new(FakeZone {
        steps: steps.to_vec(),
    }))
}

fn fixed_offset(minutes: i32) -> ChartTimeZone {
    ChartTimeZone::fixed(TimeZoneOffset::new(minutes).unwrap())
}

fn tick(ts_ms: i64, price: f64, volume: f64) -> TradeTick {
    TradeTick {
        ts_ms,
        price,
        volume,
        turnover: None,
    }
}

fn aggregator(period: Period, timezone: ChartTimeZone) -> TickAggregator {
    TickAggregator::new(AggregationConfig::new([period]).with_timezone(timezone))
        .expect("single period config is valid")
}

#[test]
fn fixed_offset_aligns_calendar_periods_locally() {
    let zone = fixed_offset(480);

    // 2024-03-31T16:30:00Z is 2024-04-01 00:30 at UTC+8: the April month bucket.
    let mut month = aggregator(Period::Month1, zone.clone());
    let batch = month.push(tick(1_711_902_600_000, 10.0, 1.0));
    assert_eq!(batch.issued, TickDisposition::Applied);
    assert_eq!(batch.updates.len(), 1);
    assert_eq!(batch.updates[0].bar.ts, 1_711_900_800_000);

    // 2024-03-10T12:00:00Z is Sunday 20:00 at UTC+8; the week starts Monday 2024-03-04 00:00 +8.
    let mut week = aggregator(Period::Week1, zone.clone());
    let batch = week.push(tick(1_710_072_000_000, 10.0, 1.0));
    assert_eq!(batch.issued, TickDisposition::Applied);
    assert_eq!(batch.updates[0].bar.ts, 1_709_481_600_000);

    // The same tick falls in the year bucket that starts 2024-01-01 00:00 +8.
    let mut year = aggregator(Period::Year1, zone);
    let batch = year.push(tick(1_710_072_000_000, 10.0, 1.0));
    assert_eq!(batch.issued, TickDisposition::Applied);
    assert_eq!(batch.updates[0].bar.ts, 1_704_038_400_000);
}

#[test]
fn fake_spring_forward_week_boundary() {
    let zone = fake_zone(&[(0, -300), (1_710_054_000_000, -240)]);
    let mut agg = aggregator(Period::Week1, zone);

    // 2024-03-10T07:00:00Z is 03:00 EDT on Sunday; the week starts Monday 00:00 EST.
    let first = agg.push(tick(1_710_054_000_000, 10.0, 1.0));
    assert_eq!(first.issued, TickDisposition::Applied);
    assert_eq!(first.updates[0].bar.ts, 1_709_528_400_000);
    assert_eq!(first.updates[0].closed, None);

    // 2024-03-11T03:59:59Z is Sunday 23:59:59 EDT, still inside the same local week.
    let second = agg.push(tick(1_710_129_599_000, 11.0, 2.0));
    assert_eq!(second.issued, TickDisposition::Applied);
    assert_eq!(second.updates[0].bar.ts, 1_709_528_400_000);
    assert_eq!(second.updates[0].closed, None);
    assert_eq!(second.updates[0].bar.volume, 3.0);

    // 2024-03-11T04:00:00Z is Monday 00:00 EDT: the next local week opens.
    let third = agg.push(tick(1_710_129_600_000, 12.0, 1.0));
    assert_eq!(third.issued, TickDisposition::Applied);
    assert_eq!(third.updates[0].bar.ts, 1_710_129_600_000);
    let closed = third.updates[0]
        .closed
        .as_ref()
        .expect("the previous week should close");
    assert_eq!(closed.bar.ts, 1_709_528_400_000);
}

#[test]
fn fake_fall_back_week_and_month_boundaries() {
    let week_zone = fake_zone(&[(0, -240), (1_730_613_600_000, -300)]);
    let mut week = aggregator(Period::Week1, week_zone);

    // 2024-11-03T05:30:00Z is 01:30 EDT (the first local occurrence).
    let first = week.push(tick(1_730_611_800_000, 10.0, 1.0));
    assert_eq!(first.issued, TickDisposition::Applied);
    assert_eq!(first.updates[0].bar.ts, 1_730_088_000_000);
    assert_eq!(first.updates[0].closed, None);

    // 2024-11-03T06:30:00Z is 01:30 EST (the repeated local occurrence), same local week.
    let second = week.push(tick(1_730_615_400_000, 11.0, 2.0));
    assert_eq!(second.issued, TickDisposition::Applied);
    assert_eq!(second.updates[0].bar.ts, 1_730_088_000_000);
    assert_eq!(second.updates[0].closed, None);
    assert_eq!(second.updates[0].bar.volume, 3.0);
    assert_eq!(second.updates[0].bar.open, 10.0);
    assert_eq!(second.updates[0].bar.close, 11.0);

    // 2024-11-04T05:00:00Z is Monday 00:00 EST: the next local week opens.
    let third = week.push(tick(1_730_696_400_000, 12.0, 1.0));
    assert_eq!(third.issued, TickDisposition::Applied);
    assert_eq!(third.updates[0].bar.ts, 1_730_696_400_000);
    let closed = third.updates[0]
        .closed
        .as_ref()
        .expect("the previous week should close");
    assert_eq!(closed.bar.ts, 1_730_088_000_000);
    assert_eq!(closed.bar.volume, 3.0);

    // Month1 has its own aggregator so the two period timelines do not interleave.
    let month_zone = fake_zone(&[(0, -240), (1_730_613_600_000, -300)]);
    let mut month = aggregator(Period::Month1, month_zone);

    // 2024-11-01T04:00:00Z is 2024-11-01 00:00 EDT: the November bucket.
    let first = month.push(tick(1_730_433_600_000, 10.0, 1.0));
    assert_eq!(first.issued, TickDisposition::Applied);
    assert_eq!(first.updates[0].bar.ts, 1_730_433_600_000);
    assert_eq!(first.updates[0].closed, None);

    // 2024-11-30T04:59:59Z is 2024-11-30 23:59:59 EST, still November locally.
    let second = month.push(tick(1_733_029_199_000, 11.0, 2.0));
    assert_eq!(second.issued, TickDisposition::Applied);
    assert_eq!(second.updates[0].bar.ts, 1_730_433_600_000);
    assert_eq!(second.updates[0].closed, None);
    assert_eq!(second.updates[0].bar.volume, 3.0);

    // 2024-12-01T05:00:00Z is 2024-12-01 00:00 EST: the December bucket opens.
    let third = month.push(tick(1_733_029_200_000, 12.0, 1.0));
    assert_eq!(third.issued, TickDisposition::Applied);
    assert_eq!(third.updates[0].bar.ts, 1_733_029_200_000);
    let closed = third.updates[0]
        .closed
        .as_ref()
        .expect("the previous month should close");
    assert_eq!(closed.bar.ts, 1_730_433_600_000);
}

#[test]
fn extreme_timestamps_do_not_panic_for_calendar_periods() {
    let zone = fixed_offset(480);
    for period in [Period::Week1, Period::Month1] {
        for ts_ms in [i64::MIN, i64::MAX] {
            let mut agg = aggregator(period, zone.clone());
            let batch = agg.push(tick(ts_ms, 10.0, 1.0));
            assert_eq!(
                batch.issued,
                TickDisposition::Applied,
                "period {period:?} at {ts_ms}"
            );
            assert_eq!(batch.updates.len(), 1);
            let bar_ts = batch.updates[0].bar.ts;
            assert!(
                bar_ts <= ts_ms,
                "bucket start {bar_ts} must not follow the tick {ts_ms} for {period:?}"
            );
            assert_eq!(agg.snapshot(period).map(|bar| bar.ts), Some(bar_ts));

            // A fresh aggregator yields the same bucket start for the same input.
            let mut again = aggregator(period, zone.clone());
            let repeat = again.push(tick(ts_ms, 10.0, 1.0));
            assert_eq!(repeat.updates[0].bar.ts, bar_ts);
        }
    }
}

#[test]
fn fake_midnight_spring_forward_gap_week_start() {
    // At 1_709_528_400_000 the local clock jumps from Monday 00:00 EST to 01:00 EDT,
    // so the local Monday 00:00 does not exist and the bucket starts right after the jump.
    let zone = fake_zone(&[(0, -300), (1_709_528_400_000, -240)]);
    let mut agg = aggregator(Period::Week1, zone);

    // 2024-03-04T05:30:00Z is 01:30 EDT on Monday.
    let batch = agg.push(tick(1_709_530_200_000, 10.0, 1.0));
    assert_eq!(batch.issued, TickDisposition::Applied);
    assert_eq!(batch.updates[0].bar.ts, 1_709_528_400_000);
    assert_eq!(batch.updates[0].closed, None);
}

#[test]
fn custom_calendar_spans_use_local_boundaries() {
    let zone = fixed_offset(480);

    // 2024-04-15T00:00:00Z is 2024-04-15 08:00 at UTC+8; the two-month span starts in March.
    let month2 = Period::Custom(PeriodSpec {
        unit: PeriodUnit::Month,
        span: 2,
    });
    let mut agg = aggregator(month2, zone.clone());
    let batch = agg.push(tick(1_713_139_200_000, 10.0, 1.0));
    assert_eq!(batch.issued, TickDisposition::Applied);
    assert_eq!(batch.updates[0].bar.ts, 1_709_222_400_000);

    // 2025-01-01T00:00:00Z is 2025-01-01 08:00 at UTC+8; the two-year span starts in 2024.
    let year2 = Period::Custom(PeriodSpec {
        unit: PeriodUnit::Year,
        span: 2,
    });
    let mut agg = aggregator(year2, zone);
    let batch = agg.push(tick(1_735_689_600_000, 10.0, 1.0));
    assert_eq!(batch.issued, TickDisposition::Applied);
    assert_eq!(batch.updates[0].bar.ts, 1_704_038_400_000);
}

#[test]
fn fixed_nominal_periods_ignore_timezone_and_dst() {
    // 2024-03-10T07:00:00Z plus a sub-day offset: a local-day boundary would
    // differ from the UTC epoch-aligned day, but Day1 is a fixed nominal period.
    let ts_ms: i64 = 1_710_054_000_000 + 123_456;
    let expected = ts_ms.div_euclid(86_400_000) * 86_400_000;
    let zones = [
        fixed_offset(480),
        fake_zone(&[(0, -300), (1_710_054_000_000, -240)]),
    ];
    for zone in zones {
        let mut agg = aggregator(Period::Day1, zone);
        let batch = agg.push(tick(ts_ms, 10.0, 1.0));
        assert_eq!(batch.issued, TickDisposition::Applied);
        assert_eq!(batch.updates.len(), 1);
        assert_eq!(batch.updates[0].bar.ts, expected);
    }
}
