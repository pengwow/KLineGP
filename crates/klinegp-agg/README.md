# klinegp-agg

Tick-to-OHLCV bar aggregation for KLineGP. `TickAggregator` applies each
individual `TradeTick` atomically to every configured `klinegp_core::Period`
and reports the forming bar, any bar closed by a rollover, and the accumulated
turnover. Ignored ticks are reported explicitly and leave all state untouched.

New in the KLineGP 0.10 series (see CHANGELOG). The crate's direct dependencies are `klinegp-core` and
`thiserror`; the default build pulls no GPUI, TUI, `jiff` or other time-zone
dependency (`klinegp-core`'s own transitive dependencies such as `serde` still
apply). Enable the opt-in `iana-timezone` feature to resolve IANA zones and DST
rules through `klinegp-core`.

## Install

```toml
[dependencies]
klinegp-agg = "0.10.0"
```

For calendar buckets that follow IANA zones and DST rules:

```toml
[dependencies]
klinegp-agg = { version = "0.10.0", features = ["iana-timezone"] }
```

## Quick start

```rust
use std::sync::Arc;

use klinegp_agg::{AggregationConfig, TickAggregator, TradeTick, TradingSession};
use klinegp_core::Period;

struct RegularSession;

impl TradingSession for RegularSession {
    fn is_open(&self, utc_ms: i64) -> bool {
        const OPEN: i64 = 9 * 3_600_000 + 30 * 60_000;
        const CLOSE: i64 = 16 * 3_600_000;
        let time_of_day = utc_ms.rem_euclid(24 * 3_600_000);
        (OPEN..CLOSE).contains(&time_of_day)
    }
}

fn main() {
    let config = AggregationConfig::new([Period::Min1, Period::Min5, Period::Hour1])
        .with_session(Arc::new(RegularSession));
    let mut agg = TickAggregator::new(config).expect("valid periods");

    let batch = agg.push(TradeTick {
        ts_ms: 1_704_188_400_000, // 2024-01-02T09:40:00Z
        price: 102.0,
        volume: 10.0,
        turnover: None, // falls back to price * volume
    });
    assert_eq!(batch.updates.len(), 3);
    let min5 = batch
        .updates
        .iter()
        .find(|update| update.period == Period::Min5)
        .expect("Min5 is configured");
    println!("Min5 ts={} close={} turnover={}", min5.bar.ts, min5.bar.close, min5.turnover);
}
```

Run the repository example for a fuller deterministic walkthrough
(multi-period rollover, seeded history, session rejection and, with the
feature, the 2024-03-10 New York DST week):

```sh
cargo run -p klinegp-agg --example synthetic_ticks
cargo run -p klinegp-agg --features iana-timezone --example synthetic_ticks
```

## API summary

| Item | Purpose |
| --- | --- |
| `TradeTick { ts_ms, price, volume, turnover }` | One trade. `ts_ms` is UTC milliseconds. `price` and `volume` must be finite and non-negative; `turnover`, when present, must be finite and non-negative. |
| `TradingSession` | `is_open(&self, utc_ms: i64) -> bool`; `None` means always open. |
| `AggregationConfig` | Public fields `periods`, `timezone`, `session`; `new(periods)` defaults to UTC with no session; `with_timezone` and `with_session` configure it. |
| `TickAggregator` | `new(config)` validates the period list; `config()`, `seed(period, bars)`, `push(tick)` and `snapshot(period)`. |
| `AggregationBatch` | `updates: Vec<PeriodUpdate>` (empty when ignored), `issued: TickDisposition`. |
| `PeriodUpdate` | `period`, `bar` (the current forming bar), `turnover`, and `closed: Option<ClosedBar>`. |
| `ClosedBar` | The final `bar` and `turnover` of a bar closed by a rollover. |
| `TickDisposition` | `Applied` or `Ignored(TickIssue)`. |
| `TickIssue` | `OutOfOrder`, `Duplicate`, `NotTradingTime` or `InvalidTick(TickField)`. |
| `TickField` | `Price`, `Volume` or `Turnover`. |
| `AggregationConfigError` | `EmptyPeriods`, `DuplicatePeriod(period)` or `InvalidPeriod(period)`. |
| `SeedError` | `UnknownPeriod`, `AlreadyStarted`, `AlreadySeeded`, `InvalidBar`, `NotAligned` or `NotIncreasing`. |

`TickIssue`, `TickField`, `TickDisposition`, `AggregationConfigError` and
`SeedError` are `#[non_exhaustive]`.

## Bucket semantics

- **Fixed nominal-duration periods** (seconds, minutes, hours, `Day1`, and
  `Custom` second/minute/hour/day spans): the bucket start is
  `ts_ms.div_euclid(nominal_ms) * nominal_ms`, aligned to the UTC epoch. The
  configured timezone never changes these buckets. `Day1` is a fixed 24-hour UTC
  bucket; it is not a local or trading-day bucket.
- **Calendar periods** (`Week1`, `Month1`, `Year1`, and `Custom` week/month/year
  spans of at least one unit): buckets follow local calendar boundaries in the
  configured `ChartTimeZone` (default `ChartTimeZone::fixed(TimeZoneOffset::UTC)`).
  Weeks start on Monday 00:00 local; months on day 1 at 00:00 local; years on
  January 1 at 00:00 local. `Custom` spans group consecutive units from the
  anchors 1969-12-29 (the Monday of the 1970-01-01 week), 1970-01 and 1970.
- **DST**: a calendar bucket's `bar.ts` is the earliest UTC instant whose local
  wall-clock time falls in the bucket. A nonexistent local start (spring
  forward) resolves to the first instant after the jump, and a repeated local
  start (fall back) resolves to its first occurrence. `Week1` can therefore be
  167 or 169 hours long across a transition.
- Arbitrary `i64` timestamps do not panic or overflow; bucket arithmetic uses
  `i128` intermediates and clamps to the `i64` range.
- Empty buckets produce no bars: a bar is created only when a tick first lands
  in that bucket.

## Issues and check order

`push` checks in a fixed order: field validation, session, duplicate,
out-of-order/closed bucket, then application. Every ignored tick returns
`updates = []` and changes no state (watermark, last applied tick, forming bars
and turnover are untouched).

| Issue | Meaning |
| --- | --- |
| `InvalidTick(TickField)` | A field is not finite or is negative; the first invalid field in `Price` -> `Volume` -> `Turnover` order is reported. |
| `NotTradingTime` | The configured session's `is_open` returned `false`. |
| `Duplicate` | The tick is exactly equal to the previous applied tick in `ts_ms`, `price`, `volume` and `turnover`. Ticks in the same millisecond with different fields are distinct trades. |
| `OutOfOrder` | `ts_ms` is earlier than the last applied timestamp, or any configured period's bucket is earlier than that period's last bucket, or equals its closed/seeded bucket while no forming bar exists. |

Any `push`, including an ignored one, marks the aggregator as started.

## Seed and snapshot

- `seed(period, bars)` is allowed only before the first `push` and at most once
  per period. Every bar is checked with `Bar::validate`, then strict increasing
  `ts`, then alignment to that period's bucket start in the configured timezone.
  The first failure returns a `SeedError` and writes nothing.
- On success the last seeded bar is treated as the most recent closed bar:
  `snapshot(period)` returns it until a new forming bar opens, and ticks landing
  in that seeded bucket are `OutOfOrder`. A newer bucket opens a forming bar
  with `closed = None`.
- An empty slice marks the period seeded without changing its state.
- `snapshot(period)` returns the current forming bar, otherwise the most recent
  closed or seeded bar; an unknown or unseeded period returns `None`.

## Turnover and `Series` wiring

`turnover` for each tick is `tick.turnover.unwrap_or(tick.price * tick.volume)`
and is accumulated independently in every configured period's forming bar.
`PeriodUpdate.turnover` is the current forming total; `ClosedBar.turnover` is
the final total of the closed bar. A new forming bar restarts from the tick
that opened it.

Turnover values are non-negative and never NaN. They are finite for normal
magnitudes, but extreme finite inputs whose product or accumulated sum
overflows `f64` yield `+infinity` without panicking; finiteness is not a hard
guarantee.

`Bar` gains no fields. `klinegp-agg` never calls GPUI, TUI or `Series` APIs:
the host decides whether to write `PeriodUpdate.bar` into its `Series` and
store `turnover` in the `Series` turnover sidecar (for example through
`Series::set_turnover`).

## `iana-timezone` feature

`iana-timezone` is off by default and only forwards
`klinegp-core/iana-timezone`; the crate itself does not depend on `jiff`. With
the feature, `ChartTimeZone::iana("America/New_York")` works for calendar
buckets. Default builds keep the same dependency tree without `jiff`.

## Limitations and non-goals

- No built-in trading calendar, holiday table, trading-day attribution or
  overnight-session bucketing. `TradingSession` only filters individual tick
  timestamps; it does not change any bucket boundary.
- No market-data feed, network client, exchange protocol or time-zone database
  download/update.
- No persistence or serialization of aggregator state, no replay store, and no
  multiple symbols or feeds.
- No UI, GPUI/TUI adapter, rendering, or `Series` writes.
- No order matching, positions or risk controls.
- Only one forming bar per configured period; empty buckets are not filled.

Full guide: <https://pengwow.github.io/KLineGP/guide/aggregation.html>
API docs: <https://docs.rs/klinegp-agg>
