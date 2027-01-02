//! Deterministic trade-tick aggregation demo for `klinegp-agg`.
//!
//! No network, clock or random input is used: every timestamp and value is a
//! fixed constant, so the printed summary is byte-for-byte reproducible.
//! Run it with `cargo run -p klinegp-agg --example synthetic_ticks`; add
//! `--features iana-timezone` to include the America/New_York DST week.

use std::sync::Arc;

use klinegp_agg::{
    AggregationBatch, AggregationConfig, ClosedBar, PeriodUpdate, TickAggregator, TickDisposition,
    TickIssue, TradeTick, TradingSession,
};
use klinegp_core::{Bar, Period};

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;
/// 2024-01-02T00:00:00Z in UTC milliseconds.
const DAY_START: i64 = 1_704_153_600_000;

/// A plain UTC regular session: [09:30, 16:00) on every UTC day.
struct RegularSession;

impl TradingSession for RegularSession {
    fn is_open(&self, utc_ms: i64) -> bool {
        const OPEN: i64 = 9 * HOUR + 30 * MINUTE;
        const CLOSE: i64 = 16 * HOUR;
        let time_of_day = utc_ms.rem_euclid(DAY);
        (OPEN..CLOSE).contains(&time_of_day)
    }
}

fn at(hour: i64, minute: i64) -> i64 {
    DAY_START + hour * HOUR + minute * MINUTE
}

fn tick(ts_ms: i64, price: f64, volume: f64, turnover: Option<f64>) -> TradeTick {
    TradeTick {
        ts_ms,
        price,
        volume,
        turnover,
    }
}

fn update(batch: &AggregationBatch, period: Period) -> &PeriodUpdate {
    batch
        .updates
        .iter()
        .find(|update| update.period == period)
        .expect("configured period has an update")
}

fn assert_applied(batch: &AggregationBatch, label: &str) {
    assert_eq!(batch.issued, TickDisposition::Applied, "{label}");
    assert_eq!(batch.updates.len(), 3, "{label}");
    assert_eq!(
        batch
            .updates
            .iter()
            .map(|update| update.period)
            .collect::<Vec<_>>(),
        vec![Period::Min1, Period::Min5, Period::Hour1],
        "{label}: updates keep configured order"
    );
}

fn print_closed(closed: &ClosedBar) -> String {
    format!(
        " closed(ts={} close={:.1} volume={:.1} turnover={:.1})",
        closed.bar.ts, closed.bar.close, closed.bar.volume, closed.turnover
    )
}

/// Counts the disposition of every push so the summary reports observed values.
#[derive(Default)]
struct Tally {
    applied: u32,
    ignored: u32,
}

impl Tally {
    fn record(&mut self, batch: &AggregationBatch) {
        match batch.issued {
            TickDisposition::Applied => self.applied += 1,
            TickDisposition::Ignored(TickIssue::NotTradingTime) => self.ignored += 1,
            other => panic!("unexpected tick disposition: {other:?}"),
        }
    }
}

fn print_update(update: &PeriodUpdate) {
    let closed = update
        .closed
        .as_ref()
        .map_or_else(|| " closed=none".to_owned(), print_closed);
    println!(
        "  {:?} ts={} o={:.1} h={:.1} l={:.1} c={:.1} v={:.1} turnover={:.1}{}",
        update.period,
        update.bar.ts,
        update.bar.open,
        update.bar.high,
        update.bar.low,
        update.bar.close,
        update.bar.volume,
        update.turnover,
        closed
    );
}

fn print_batch(label: &str, batch: &AggregationBatch) {
    println!(
        "{label}: {:?} updates={}",
        batch.issued,
        batch.updates.len()
    );
    for update in &batch.updates {
        print_update(update);
    }
}

fn main() {
    // Multi-period aggregation: Min1, Min5 and Hour1 share every tick, while
    // Min5 is pre-seeded with two closed bars.
    let mut agg = TickAggregator::new(
        AggregationConfig::new([Period::Min1, Period::Min5, Period::Hour1])
            .with_session(Arc::new(RegularSession)),
    )
    .expect("valid aggregation config");

    let mut tally = Tally::default();

    agg.seed(
        Period::Min5,
        &[
            Bar {
                ts: at(9, 30),
                open: 100.0,
                high: 101.0,
                low: 99.5,
                close: 100.5,
                volume: 100.0,
            },
            Bar {
                ts: at(9, 35),
                open: 100.5,
                high: 102.0,
                low: 100.0,
                close: 101.5,
                volume: 120.0,
            },
        ],
    )
    .expect("aligned seed bars");
    assert_eq!(
        agg.snapshot(Period::Min5).map(|bar| bar.ts),
        Some(at(9, 35))
    );
    assert_eq!(agg.snapshot(Period::Min1), None);
    assert_eq!(agg.snapshot(Period::Hour1), None);
    println!("seed Min5: last closed ts={}", at(9, 35));

    // 09:40 opens Min5's next bucket after the seed and starts Min1/Hour1.
    let t1 = agg.push(tick(at(9, 40), 102.0, 10.0, None));
    tally.record(&t1);
    assert_applied(&t1, "t1");
    assert_eq!(update(&t1, Period::Min1).bar.ts, at(9, 40));
    assert_eq!(update(&t1, Period::Min5).bar.ts, at(9, 40));
    assert_eq!(update(&t1, Period::Hour1).bar.ts, at(9, 0));
    assert_eq!(update(&t1, Period::Min5).closed, None);
    assert_eq!(update(&t1, Period::Min5).turnover, 1_020.0);
    print_batch("t1 09:40", &t1);

    // 09:41 rolls Min1 only; Min5 and Hour1 update their forming bars.
    let t2 = agg.push(tick(at(9, 41), 103.0, 5.0, Some(600.0)));
    tally.record(&t2);
    assert_applied(&t2, "t2");
    let min1 = update(&t2, Period::Min1);
    assert_eq!(
        min1.closed.as_ref().map(|closed| closed.bar.ts),
        Some(at(9, 40))
    );
    assert_eq!(
        min1.closed.as_ref().map(|closed| closed.turnover),
        Some(1_020.0)
    );
    let min5 = update(&t2, Period::Min5);
    assert_eq!(min5.closed, None);
    assert_eq!(min5.bar.high, 103.0);
    assert_eq!(min5.turnover, 1_620.0);
    assert_eq!(update(&t2, Period::Hour1).bar.volume, 15.0);
    print_batch("t2 09:41", &t2);

    // 09:42 rolls Min1 again; Min5's low is updated by the third trade.
    let t3 = agg.push(tick(at(9, 42), 101.0, 7.0, Some(700.0)));
    tally.record(&t3);
    assert_applied(&t3, "t3");
    assert_eq!(
        update(&t3, Period::Min1)
            .closed
            .as_ref()
            .map(|closed| closed.bar.ts),
        Some(at(9, 41))
    );
    let min5 = update(&t3, Period::Min5);
    assert_eq!(min5.bar.low, 101.0);
    assert_eq!(min5.bar.close, 101.0);
    assert_eq!(min5.bar.volume, 22.0);
    assert_eq!(min5.turnover, 2_320.0);
    print_batch("t3 09:42", &t3);

    // 09:45 closes Min5's seeded-next bucket (opened at 09:40) and Min1's 09:42 bar.
    let t4 = agg.push(tick(at(9, 45), 104.0, 3.0, None));
    tally.record(&t4);
    assert_applied(&t4, "t4");
    let min5 = update(&t4, Period::Min5);
    let closed = min5.closed.as_ref().expect("09:40 Min5 bar should close");
    assert_eq!(closed.bar.ts, at(9, 40));
    assert_eq!(closed.bar.close, 101.0);
    assert_eq!(closed.bar.volume, 22.0);
    assert_eq!(closed.turnover, 2_320.0);
    assert_eq!(min5.bar.ts, at(9, 45));
    assert_eq!(update(&t4, Period::Hour1).bar.volume, 25.0);
    assert_eq!(update(&t4, Period::Hour1).turnover, 2_632.0);
    print_batch("t4 09:45", &t4);

    // 08:00 is outside the trading session: the tick is ignored with no side effects.
    let ignored = agg.push(tick(at(8, 0), 105.0, 1.0, None));
    tally.record(&ignored);
    assert_eq!(
        ignored.issued,
        TickDisposition::Ignored(TickIssue::NotTradingTime)
    );
    assert!(ignored.updates.is_empty());
    assert_eq!(
        agg.snapshot(Period::Min1).map(|bar| bar.ts),
        Some(at(9, 45))
    );
    assert_eq!(
        agg.snapshot(Period::Min5).map(|bar| bar.ts),
        Some(at(9, 45))
    );
    assert_eq!(
        agg.snapshot(Period::Hour1).map(|bar| bar.close),
        Some(104.0)
    );
    println!(
        "t5 08:00: {:?} updates={}",
        ignored.issued,
        ignored.updates.len()
    );

    // 10:00 rolls all three periods at once; Hour1 closes with its full turnover.
    let t6 = agg.push(tick(at(10, 0), 105.0, 2.0, None));
    tally.record(&t6);
    assert_applied(&t6, "t6");
    assert_eq!(
        update(&t6, Period::Min1)
            .closed
            .as_ref()
            .map(|closed| closed.bar.ts),
        Some(at(9, 45))
    );
    assert_eq!(
        update(&t6, Period::Min5)
            .closed
            .as_ref()
            .map(|closed| closed.bar.ts),
        Some(at(9, 45))
    );
    let hour = update(&t6, Period::Hour1);
    let closed = hour.closed.as_ref().expect("09:00 Hour1 bar should close");
    assert_eq!(closed.bar.ts, at(9, 0));
    assert_eq!(closed.bar.close, 104.0);
    assert_eq!(closed.bar.volume, 25.0);
    assert_eq!(closed.turnover, 2_632.0);
    assert_eq!(hour.bar.ts, at(10, 0));
    assert_eq!(hour.turnover, 210.0);
    assert_eq!(
        agg.snapshot(Period::Min5).map(|bar| bar.ts),
        Some(at(10, 0))
    );
    print_batch("t6 10:00", &t6);

    let snapshot = agg
        .snapshot(Period::Min5)
        .expect("Min5 has a forming bar after t6");
    println!(
        "base summary: {} pushes applied, {} ignored (NotTradingTime); snapshot Min5 ts={}",
        tally.applied, tally.ignored, snapshot.ts
    );

    #[cfg(feature = "iana-timezone")]
    run_dst_scenario();
    #[cfg(not(feature = "iana-timezone"))]
    println!(
        "DST week demo skipped: enable the `iana-timezone` feature to resolve America/New_York"
    );
}

/// Shows how a calendar week bucket starts in the 2024-03-10 DST week.
#[cfg(feature = "iana-timezone")]
fn run_dst_scenario() {
    use klinegp_core::ChartTimeZone;

    let zone = ChartTimeZone::iana("America/New_York").expect("bundled IANA zone");
    let mut agg = TickAggregator::new(AggregationConfig::new([Period::Week1]).with_timezone(zone))
        .expect("valid aggregation config");

    // 2024-03-10T07:00:00Z is 03:00 EDT on Sunday in the DST week;
    // the week starts on local Monday 2024-03-04 00:00 EST = 05:00Z.
    let first = agg.push(tick(1_710_054_000_000, 100.0, 1.0, None));
    assert_eq!(first.issued, TickDisposition::Applied);
    assert_eq!(first.updates[0].bar.ts, 1_709_528_400_000);
    println!(
        "DST week America/New_York: first tick 2024-03-10T07:00Z -> Week1 bucket start 2024-03-04T05:00:00Z (ts={})",
        first.updates[0].bar.ts
    );

    // 2024-03-11T13:00:00Z is Monday 09:00 EDT; the next week starts on
    // local Monday 2024-03-11 00:00 EDT = 04:00Z (a 167-hour week).
    let second = agg.push(tick(1_710_162_000_000, 101.0, 2.0, None));
    assert_eq!(second.issued, TickDisposition::Applied);
    assert_eq!(second.updates[0].bar.ts, 1_710_129_600_000);
    let closed = second.updates[0]
        .closed
        .as_ref()
        .expect("previous DST week should close");
    assert_eq!(closed.bar.ts, 1_709_528_400_000);
    assert_eq!(
        second.updates[0].bar.ts - closed.bar.ts,
        167 * HOUR,
        "the DST week is 167 hours long"
    );
    println!(
        "DST week rollover: next Week1 bucket start 2024-03-11T04:00:00Z (ts={}), closed ts={}, week length={}h",
        second.updates[0].bar.ts,
        closed.bar.ts,
        (second.updates[0].bar.ts - closed.bar.ts) / HOUR
    );
}
