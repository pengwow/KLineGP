# Tick Aggregation

`klinegp-agg` is an optional, independent crate that turns individual `TradeTick` trades into OHLCV `Bar` values for one or more configured `Period`s. It is separate from the chart crates: it renders nothing, opens no network connection and writes nothing to `Series`; the host decides how to use its output.

## Overview

`TickAggregator` applies each valid tick atomically to every configured period and returns an `AggregationBatch` with one `PeriodUpdate` per period, in configured order. Each update carries the new forming bar, its accumulated turnover, and the previous bar closed by a rollover (`closed`). An ignored tick reports a `TickIssue` and changes no state.

- Deterministic: the same ticks, configuration and time zone always produce the same bars and issues.
- Multi-period: one tick can update or roll several periods at once.
- Fixed and calendar buckets: fixed nominal durations align to the UTC epoch; weeks, months and years follow local calendar boundaries in a `ChartTimeZone`.
- Explicit issues: invalid, non-trading, duplicate and out-of-order ticks have zero side effects.
- Seed and snapshot: load closed history with `seed` before the first `push`, and read the forming or latest closed bar with `snapshot`.
- Turnover is tracked separately from `Bar`; no fields are added to `Bar`.

## Install

```toml
[dependencies]
klinegp-agg = "0.10.0"
```

The crate's direct dependencies are `klinegp-core` and `thiserror`. The default build pulls no GPUI, TUI, `jiff` or other time-zone dependency; `klinegp-core`'s own transitive dependencies (such as `serde`) still apply.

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

`AggregationConfig::new(periods)` defaults to `ChartTimeZone::fixed(TimeZoneOffset::UTC)` and no session; use `with_timezone` to change calendar buckets and `with_session` to filter tick timestamps. The repository example covers multi-period rollover, seeded history, a rejected non-trading tick and the IANA DST week:

```sh
cargo run -p klinegp-agg --example synthetic_ticks
cargo run -p klinegp-agg --features iana-timezone --example synthetic_ticks
```

## API

All public items are exported from the crate root (`klinegp_agg`).

| Item | Kind | Purpose |
| --- | --- | --- |
| `TradeTick { ts_ms, price, volume, turnover }` | struct | One trade. `ts_ms` is UTC milliseconds; `price` and `volume` must be finite and non-negative; `turnover: Some(_)` must be finite and non-negative, and `None` falls back to `price * volume`. |
| `TradingSession` | trait | `is_open(&self, utc_ms: i64) -> bool` filters tick timestamps; `None` means always open. It does not change bucket boundaries. |
| `AggregationConfig` | struct | Public fields `periods`, `timezone` and `session`; `new(periods)` defaults to UTC with no session, with `with_timezone` and `with_session` builders. |
| `TickAggregator` | struct | `new(config)` validates the periods; `config()`, `seed(period, bars)`, `push(tick)` and `snapshot(period)`. |
| `AggregationBatch` | struct | `updates: Vec<PeriodUpdate>` in configured order (empty when ignored) and `issued: TickDisposition`. |
| `PeriodUpdate` | struct | `period`, the current forming `bar`, its `turnover`, and `closed: Option<ClosedBar>`. |
| `ClosedBar` | struct | The final `bar` and `turnover` of a bar closed by a rollover. |
| `TickDisposition` | enum | `Applied` or `Ignored(TickIssue)`. |
| `TickIssue` | enum | `OutOfOrder`, `Duplicate`, `NotTradingTime` or `InvalidTick(TickField)`. |
| `TickField` | enum | `Price`, `Volume` or `Turnover`. |
| `AggregationConfigError` | enum | `EmptyPeriods`, `DuplicatePeriod(period)` or `InvalidPeriod(period)` from `TickAggregator::new`. |
| `SeedError` | enum | `UnknownPeriod`, `AlreadyStarted`, `AlreadySeeded`, `InvalidBar`, `NotAligned` or `NotIncreasing`. |

`TickIssue`, `TickField`, `TickDisposition`, `AggregationConfigError` and `SeedError` are `#[non_exhaustive]`, so external matches need a wildcard arm.

## Bucket semantics

### Fixed nominal durations

Periods with a positive nominal duration (`Second1`/`Second5`/`Second15`/`Second30`, `Min1`/`Min5`/`Min15`/`Min30`, `Hour1`/`Hour4`, `Day1` and `Custom` second/minute/hour/day spans) align to the UTC epoch: the bucket start is `ts_ms.div_euclid(nominal_ms) * nominal_ms`. The configured time zone never changes these buckets. `Day1` is a fixed 24-hour UTC bucket, not a local day or a trading day.

### Calendar periods

`Week1`, `Month1`, `Year1` and `Custom` week/month/year spans of at least one unit follow local calendar boundaries in the configured `ChartTimeZone` (default fixed UTC). Weeks start on Monday 00:00 local, months on day 1 at 00:00 local, and years on January 1 at 00:00 local.

### DST and earliest instant

A calendar bucket's `bar.ts` is the earliest UTC instant whose local wall-clock time falls in the bucket. When a bucket start does not exist locally because of a spring-forward gap, the bucket begins at the first instant after the jump; when a local time repeats during a fall-back, the earlier occurrence is used. A `Week1` bucket can therefore last 167 or 169 hours across a transition.

### Custom anchors

`Custom` calendar spans group consecutive units from fixed anchors: weeks count from 1969-12-29 (the Monday of the week containing 1970-01-01), months from 1970-01, and years from 1970. A span of `0`, a fixed span that overflows, or a period without fixed or calendar semantics is rejected with `AggregationConfigError::InvalidPeriod`.

Bucket arithmetic uses `i128` intermediates and clamps to the `i64` range, so arbitrary `i64` timestamps neither panic nor overflow. Empty buckets produce no bars: a bar is created only when a tick first lands in that bucket.

## Issues

`push` checks in a fixed order: field validation, session, duplicate, out-of-order or closed bucket, then application. Any failure returns `TickDisposition::Ignored(issue)` with empty `updates` and leaves every state component untouched, including the last applied timestamp and tick, forming bars and turnover. Later valid ticks keep working normally.

| Issue | When |
| --- | --- |
| `InvalidTick(TickField)` | A field is not finite or is negative. The first invalid field in `Price`, then `Volume`, then `Turnover` order is reported. |
| `NotTradingTime` | The configured `TradingSession::is_open` returned `false` for the tick timestamp. |
| `Duplicate` | The tick exactly repeats the previous applied tick in `ts_ms`, `price`, `volume` and `turnover`. Ticks in the same millisecond with different fields are distinct trades. |
| `OutOfOrder` | `ts_ms` is earlier than the last applied timestamp, or any configured period's bucket is earlier than that period's last bucket, or equals its closed or seeded bucket while no forming bar exists. |

Any `push`, even one that is ignored, starts the aggregator: a later `seed` returns `SeedError::AlreadyStarted`.

## Seed

`seed(period, bars)` loads closed historical bars before the first `push`, at most once per configured period. Each bar is validated in order: `Bar::validate`, then strictly increasing `ts`, then `ts == bucket_start` for the period and configured time zone. The first failure returns a `SeedError` and writes nothing.

```rust
use klinegp_agg::{AggregationConfig, TickAggregator};
use klinegp_core::{Bar, Period};

let mut agg = TickAggregator::new(AggregationConfig::new([Period::Min5]))
    .expect("valid aggregation config");
agg.seed(
    Period::Min5,
    &[Bar {
        ts: 1_704_188_100_000, // 2024-01-02T09:35:00Z, aligned to a 5-minute bucket
        open: 100.5,
        high: 102.0,
        low: 100.0,
        close: 101.5,
        volume: 120.0,
    }],
)
.expect("aligned seed bars");
```

After a successful seed, the last bar is treated as the most recent closed bar. `snapshot(period)` returns it until a new forming bar opens, and ticks in that seeded bucket are `OutOfOrder`; a tick in a newer bucket opens a forming bar with `closed = None`. An empty slice marks the period seeded without changing its state.

`snapshot(period)` returns the current forming bar, otherwise the most recent closed or seeded bar. An unknown or unseeded period returns `None`.

## Turnover & Series wiring

Each tick contributes `turnover = tick.turnover.unwrap_or(tick.price * tick.volume)` to every configured period's forming bar. `PeriodUpdate.turnover` is the current forming total and `ClosedBar.turnover` is the final total of the closed bar; a new forming bar restarts from the tick that opened it.

Turnover values are non-negative and never NaN. They are finite for normal magnitudes, but extreme finite inputs whose product or accumulated sum overflows `f64` yield `+infinity` without panicking; finiteness is not a hard guarantee.

`Bar` keeps its existing fields. The crate never calls GPUI, TUI or `Series` APIs: the host decides whether to write `PeriodUpdate.bar` into its `Series` and store `turnover` in the `Series` turnover sidecar (for example with `Series::set_turnover`). Bars and turnover are otherwise host-owned.

## `iana-timezone` feature

The `iana-timezone` feature is off by default and forwards `klinegp-core/iana-timezone`; the crate itself does not depend on `jiff`. Enable it when calendar buckets should follow IANA zones and DST rules:

```sh
cargo add klinegp-agg --features iana-timezone
```

```rust
use klinegp_agg::{AggregationConfig, TickAggregator, TradeTick};
use klinegp_core::{ChartTimeZone, Period};

let zone = ChartTimeZone::iana("America/New_York").expect("bundled IANA zone");
let mut agg = TickAggregator::new(
    AggregationConfig::new([Period::Week1]).with_timezone(zone),
)
.expect("valid aggregation config");
let batch = agg.push(TradeTick {
    ts_ms: 1_710_054_000_000, // 2024-03-10T07:00:00Z, Sunday 03:00 EDT
    price: 100.0,
    volume: 1.0,
    turnover: None,
});
assert_eq!(batch.updates[0].bar.ts, 1_709_528_400_000);
```

In the 2024-03-10 DST week, the first tick above lands in a `Week1` bucket that starts on local Monday 2024-03-04 00:00 EST, which is 2024-03-04T05:00:00Z (`1_709_528_400_000`). The following week starts on local Monday 2024-03-11 00:00 EDT, 2024-03-11T04:00:00Z (`1_710_129_600_000`), so the week is 167 hours long. Past/future transitions use the same earliest-instant rule.

Without the feature, fixed offsets and custom `TimeZoneResolver` implementations still drive calendar buckets, but `ChartTimeZone::iana` is unavailable and default builds add no `jiff` dependency.

## Limitations and non-goals

- No built-in trading calendar, holiday table, trading-day attribution or overnight-session bucketing. `TradingSession` only filters individual tick timestamps and never redefines bucket boundaries.
- No market-data feed, network client, exchange protocol or online time-zone database update.
- No persistence, serialization or checkpointing of aggregator state, and no multi-symbol or multi-feed routing.
- No GPUI/TUI integration, rendering or UI; the aggregator is headless.
- No `Series` writes: the host owns bar and turnover storage.
- No order matching, positions or risk controls.
- Empty buckets are not filled with synthetic bars, and each period exposes only one forming bar; `snapshot` returns a bar without turnover.

Related: [Capabilities](https://pengwow.github.io/KLineGP/guide/capabilities.html), [Getting Started](https://pengwow.github.io/KLineGP/guide/getting-started.html), [Data Integration](https://pengwow.github.io/KLineGP/guide/data-integration.html), [Axes & Formatting](https://pengwow.github.io/KLineGP/guide/axes-and-formatting.html), [Versions & Compatibility](https://pengwow.github.io/KLineGP/guide/migration.html).

---

Source: https://pengwow.github.io/KLineGP/guide/aggregation.html
