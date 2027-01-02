#![cfg(feature = "iana-timezone")]

use klinegp_agg::{AggregationConfig, TickAggregator, TickDisposition, TradeTick};
use klinegp_core::{ChartTimeZone, Period};

fn tick(ts_ms: i64, price: f64, volume: f64) -> TradeTick {
    TradeTick {
        ts_ms,
        price,
        volume,
        turnover: None,
    }
}

fn aggregator(periods: &[Period], zone: ChartTimeZone) -> TickAggregator {
    TickAggregator::new(AggregationConfig::new(periods.iter().copied()).with_timezone(zone))
        .expect("periods should form a valid config")
}

#[test]
fn iana_week_and_month_around_dst() {
    let zone = ChartTimeZone::iana("America/New_York").expect("known IANA zone");
    let mut agg = aggregator(&[Period::Week1, Period::Month1], zone);

    // 2024-03-10T07:00:00Z is 03:00 EDT on Sunday; the week begins Monday 2024-03-04 00:00 EST.
    let first = agg.push(tick(1_710_054_000_000, 10.0, 1.0));
    assert_eq!(first.issued, TickDisposition::Applied);
    assert_eq!(first.updates.len(), 2);
    assert_eq!(first.updates[0].period, Period::Week1);
    assert_eq!(first.updates[0].bar.ts, 1_709_528_400_000);

    // 2024-03-31T16:30:00Z is 12:30 EDT on Sunday; the month still starts 2024-03-01 00:00 EST.
    let second = agg.push(tick(1_711_902_600_000, 11.0, 1.0));
    assert_eq!(second.issued, TickDisposition::Applied);
    let month = second
        .updates
        .iter()
        .find(|update| update.period == Period::Month1)
        .expect("Month1 is configured");
    assert_eq!(month.bar.ts, 1_709_269_200_000);
    assert_eq!(month.closed, None);

    // 2024-04-01T04:00:00Z is 2024-04-01 00:00 EDT: April opens and March closes.
    let third = agg.push(tick(1_711_944_000_000, 12.0, 1.0));
    assert_eq!(third.issued, TickDisposition::Applied);
    let month = third
        .updates
        .iter()
        .find(|update| update.period == Period::Month1)
        .expect("Month1 is configured");
    assert_eq!(month.bar.ts, 1_711_944_000_000);
    let closed = month
        .closed
        .as_ref()
        .expect("the previous month should close");
    assert_eq!(closed.bar.ts, 1_709_269_200_000);
}

#[test]
fn iana_lord_howe_half_hour_dst() {
    let zone = ChartTimeZone::iana("Australia/Lord_Howe").expect("known IANA zone");
    let mut agg = aggregator(&[Period::Month1], zone);

    // 2024-03-31T13:00:00Z is 2024-04-01 00:00 at UTC+11 (DST): the April bucket.
    let first = agg.push(tick(1_711_890_000_000, 10.0, 1.0));
    assert_eq!(first.issued, TickDisposition::Applied);
    assert_eq!(first.updates[0].bar.ts, 1_711_890_000_000);
    assert_eq!(first.updates[0].closed, None);

    // 2024-04-30T13:30:00Z is 2024-05-01 00:00 at UTC+10:30 (standard): May opens.
    let second = agg.push(tick(1_714_483_800_000, 11.0, 1.0));
    assert_eq!(second.issued, TickDisposition::Applied);
    assert_eq!(second.updates[0].bar.ts, 1_714_483_800_000);
    let closed = second.updates[0]
        .closed
        .as_ref()
        .expect("the previous month should close");
    assert_eq!(closed.bar.ts, 1_711_890_000_000);
}
