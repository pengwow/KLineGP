# Data Integration

All market data is supplied by the host. KLineGP stores, validates, aggregates and renders bars and ticks, but ships no market-data feed, no network client, and no real-time subscription lifecycle. This page covers the data model (`Bar`, `Tick`, `Series`, `Period`), asynchronous historical loading through `DataLoader`, real-time `push_tick`, symbol and period switching, and the pitfalls that most often trip up host integrations. For mounting the view itself, start with [Embedding](https://pengwow.github.io/KLineGP/guide/embedding.html).

## Data model

### Bar

A `Bar` is one OHLCV candle in raw numeric units; its memory layout is fixed at 48 bytes.

| Field | Type | Unit and rule |
|---|---|---|
| `ts` | `i64` | Bar start time in UTC milliseconds. Strict increase is checked by `Series`, not by `Bar` alone. |
| `open` | `f64` | Opening price in raw price units. |
| `high` | `f64` | Highest price in raw price units. |
| `low` | `f64` | Lowest price in raw price units. |
| `close` | `f64` | Closing price in raw price units. |
| `volume` | `f64` | Volume in raw volume units; must be non-negative. |

`Bar::validate` (also run whenever a bar enters `Series`) enforces:

- every float field (`open`, `high`, `low`, `close`, `volume`) must be finite;
- `volume >= 0`;
- `high >= max(open, close)` and `low <= min(open, close)`.

Prices are not required to be positive. `ts` must be strictly increasing across a series; that rule belongs to `Series`, so a single bar can still be constructed before its neighbours are known.

### Tick

A `Tick` is a market increment that the upstream feed has already aligned to a bar bucket.

| Field | Type | Unit and rule |
|---|---|---|
| `ts` | `i64` | Bar-bucket start time in UTC milliseconds, aligned upstream. |
| `price` | `f64` | Trade price in raw price units; must be finite. |
| `volume_delta` | `f64` | Volume increment for this tick; must be finite and non-negative. |

`Tick::validate` rejects non-finite prices, non-finite volume deltas, and negative deltas. The library never rounds a tick timestamp to a period boundary; see the pitfalls at the end of this page.

### Series

`Series` is the container the view draws from: a strictly time-increasing array of closed bars plus at most one forming bar (the newest, still-open bar).

- Construction: `Series::new(symbol, period)` creates an empty series (`revision = 0`, `epoch = 0`); `Series::from_closed(symbol, period, bars)` builds from closed bars; `Series::from_closed_with_turnover(symbol, period, bars, turnover)` also attaches the aligned turnover column. Both constructors are atomic: any invalid bar or turnover value fails the whole call and no partial series is returned.
- Reading: `len()` counts closed plus forming bars, `len_closed()` counts closed bars only, `is_empty()` is true when neither exists, `get(index)` indexes closed bars first and then the forming bar, `last()` prefers the forming bar, `closed()` returns the closed slice, and `forming()` returns the optional forming bar.
- Turnover sidecar: an optional per-bar turnover column aligned with every bar (closed + forming). Unknown positions are stored as `NaN`; read known values with `turnover_at(index)`, which returns `None` for out-of-range indices, an absent column, or an unknown position. `set_turnover(Option<Vec<f64>>)` sets or clears the column; supplied values must be finite and non-negative and the length must match the bar count.
- Versioning: `revision()` increments on every effective mutation (append, tick update, prepend, turnover change). `epoch()` is the historical origin: it increments when older history is prepended or when the turnover column changes (including the first `append_closed_with_turnover` call that establishes the sidecar), which tells indicators to rebuild from scratch. Appending newer bars alone never changes `epoch()`, unless that append is the first `append_closed_with_turnover` call establishing the turnover sidecar.
- Period is metadata: `Series` stores the `Period` for display and request semantics only; it does not aggregate ticks into buckets.

## Periods

`Period` is a `#[non_exhaustive]` enum. Alongside the original `Min1`, `Min5`, `Min15`, `Min30`, `Hour1`, `Hour4`, `Day1`, `Week1` and `Month1`, it defines `Second1`, `Second5`, `Second15`, `Second30`, `Year1` and `Custom(PeriodSpec)`. All timestamps in the library are UTC milliseconds. `Period` is metadata for request and display semantics only: `Series` does not align ticks to period boundaries, and it does not aggregate ticks into bars; the host supplies bars already bucketed for the requested period.

`PeriodSpec { unit: PeriodUnit, span: u32 }` combines a span with `PeriodUnit::{Second, Minute, Hour, Day, Week, Month, Year}`. For example, `Period::Custom(PeriodSpec { unit: PeriodUnit::Minute, span: 2 }).label()` returns `2m`, while `Period::Custom(PeriodSpec { unit: PeriodUnit::Second, span: 5 })` formats UTC time labels as `HH:mm:ss`.

| Variants | `label()` examples | `nominal_ms()` |
|---|---|---|
| `Min1`..`Day1` | `1m`, `5m`, `15m`, `30m`, `1h`, `4h`, `1d` | `Some(...)` with fixed millisecond lengths |
| `Week1`, `Month1`, `Year1` | `1w`, `1M`, `1Y` | `None`; calendar-dependent |
| `Second1`, `Second5`, `Second15`, `Second30` | `1s`, `5s`, `15s`, `30s` | `Some(1000)`..`Some(30000)` |
| `Custom(PeriodSpec)` | `{span}` plus the unit suffix (`s`, `m`, `h`, `d`, `w`, `M`, `Y`) | `Some(...)` only for Second/Minute/Hour/Day with a non-zero span and no overflow; `None` for Week/Month/Year, a zero span or overflow |

`nominal_ms()` returns `None` for `Week1` / `Month1` / `Year1` and for custom `Week` / `Month` / `Year` units, zero spans and overflow. `is_intraday()` is true for all second, minute and hour variants and for custom spans whose unit is Second, Minute or Hour with `span >= 1`. `label()` returns the short label shown in the table, such as `15s`, `1Y` or `2m`. Custom periods serialize with the default externally tagged shape `{"Custom":{"unit":"Minute","span":2}}`; existing JSON values such as `"Min1"` remain readable.

## Historical loading

### The DataLoader trait

```rust
pub trait DataLoader: Send + Sync {
    fn load(&self, req: LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>>;
}
```

`BoxFuture<T>` is `Pin<Box<dyn Future<Output = T> + Send + 'static>>`. The library depends on no async runtime: the host may implement `load` with a thread pool, an executor timer, or a synchronous fake returning an already-ready future.

`LoadRequest` describes one page:

| Field | Type | Meaning |
|---|---|---|
| `symbol` | `SymbolId` | Symbol to load. |
| `period` | `Period` | Bar period to load. |
| `before_ts` | `Option<i64>` | Only request bars strictly before this UTC millisecond timestamp; `None` asks for the newest page. |
| `limit` | `usize` | Maximum number of bars in this page. |

`LoadResponse` carries the page back:

| Field | Type | Meaning |
|---|---|---|
| `bars` | `Vec<Bar>` | One page of closed bars, strictly increasing by time. |
| `turnover` | `Option<Vec<f64>>` | Optional turnover column, the same length as `bars`, every value finite and non-negative; `None` means this page carries no column. |
| `has_more_older` | `bool` | Whether older history exists for further paging. |

`LoadError { message, retryable }` distinguishes retryable transport failures from permanent ones (for example, an unknown symbol). `LoadResponse::new(bars, has_more_older)` is a shorthand for a response without turnover.

### Generation, tickets, status and apply results

- `LoadKind` is `Latest` (the newest page replaces the whole series) or `Older` (an older page is prepended to the series head).
- `RequestTicket { generation, kind, request }` is issued for every request. The response must be fed back with the same ticket.
- `LoadStatus` is `Idle` (no request has been made yet), `Loading`, `Loaded`, or `Error { message, retryable }`; `is_loading()` and `error()` are convenience accessors.
- `LoadApply` is the outcome of applying a response: `Stale` (generation mismatch: the whole response is discarded and nothing is changed), `Ignored` (matching generation but no matching in-flight request, for example a duplicate or forged response: no side effects), `Replaced { has_more_older }`, `Prepended { count, has_more_older }`, or `Failed { retryable }`.
- Generation semantics: `load_latest`, `switch_symbol`, `switch_period` and a Latest retry each advance the generation. An Older retry keeps the generation when it can retry the same older page. Any response whose ticket generation no longer matches is discarded as `Stale`, so a late page from a previous symbol or period can never flash back onto the chart. A response with a matching generation but no in-flight request is ignored without side effects.

Hosts should never call `DataLoader::load` themselves and push the bars into `Series`. Let the view drive the request and route the result back through `apply_load_result`, which is the single place that honours tickets and updates series, indicators, status and viewport together. On a Latest response, `Series` is rebuilt from the page (with `turnover` when supplied); invalid bars fail the load as a retryable `Error` and leave the existing series untouched. On an Older response, only bars strictly older than the current oldest bar are kept and prepended; prepending `count` bars shifts the viewport right by `count` so the visible content stays in place.

### Paging, retry and view methods

- `DEFAULT_LOAD_LIMIT = 500` bars per page. `ChartConfig::load_page_size` overrides it; `0` falls back to the default.
- `AUTO_LOAD_OLDER_EDGE_BARS = 1.0`: when the viewport's right edge comes within one bar of the leftmost legal scroll position, the view automatically requests one older page, provided the status is `Loaded`, `has_more_older` is true, no older request is in flight, and auto-follow is off. The automatic request is re-armed once the viewport leaves the left edge again.
- View methods: `set_loader(Arc<dyn DataLoader>)` installs the loader; `load_latest(cx)` requests the newest page; `load_older(cx)` requests one older page; `retry_load(cx)` retries the last retryable failure; `switch_symbol(symbol, cx)` and `switch_period(period, cx)` switch the session; `has_more_older()`, `load_status()`, `loader_generation()`, `is_loading_latest()` and `is_loading_older()` report the controller state.
- `load_latest` returns `false` when no loader is set. `load_older` returns `true` only when the status is `Loaded`, `has_more_older` is true, the series is non-empty and no older request is already in flight. `retry_load` returns `false` when no loader is set or the current error is not retryable.
- While a Latest request is in flight, the chart paints a loading banner. A retryable failure paints a retry banner; `load_retry_rect()` and `load_banner_layout()` expose its geometry (the retry hit area is non-`None`). Clicking the banner calls `retry_load`.

### Minimal loader example

```rust
use std::sync::Arc;
use klinegp_core::Bar;
use klinegp_core::loader::{BoxFuture, DataLoader, LoadError, LoadRequest, LoadResponse};

struct StaticLoader {
    bars: Vec<Bar>,
}

impl DataLoader for StaticLoader {
    fn load(&self, req: LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>> {
        // Move the request parameters and data into the `'static` future first;
        // a real implementation queries the feed by symbol/period/before_ts.
        let mut bars = self.bars.clone();
        let limit = req.limit;
        let has_more_older = req.before_ts.is_some();
        Box::pin(async move {
            bars.truncate(limit);
            Ok(LoadResponse::new(bars, has_more_older))
        })
    }
}

// Inside a host update closure once the view exists:
view.set_loader(Arc::new(StaticLoader { bars }));
view.load_latest(cx);
```

The view spawns the request, keeps the ticket, and applies the response when the future resolves. If the host later switches symbol or period while this request is still in flight, the response arrives with a stale generation and is dropped as `Stale`.

## Real-time ticks

`push_tick(&mut self, tick: Tick) -> Result<TickOutcome, SeriesError>` forwards to `Series::apply_tick`:

| `TickOutcome` | Meaning |
|---|---|
| `UpdatedForming` | Same bucket as the current forming bar: `high = max`, `low = min`, `close = price`, `volume += volume_delta`; `open` and `ts` stay unchanged. |
| `RolledForming` | The tick is later than the current forming bar: the old forming bar closes and moves into the closed array, and the tick starts a new forming bar with `open = high = low = close = price`. |
| `StartedForming` | There was no forming bar and the tick is later than the last closed bar (or there are no closed bars): the tick creates the first forming bar. |
| `Dropped(DropReason)` | The tick is discarded and the series is unchanged. |

`DropReason` explains a drop:

- `StaleLowerTs { tick_ts, forming_ts }`: the tick timestamp is earlier than the current forming bucket's start time.
- `AlreadyClosed { tick_ts, last_closed_ts }`: there is no forming bar and the tick timestamp is not later than the last closed bar's start time.

Two rules matter for hosts:

1. **`push_tick` does not repaint.** A valid tick only marks the view dirty and increments the pending realtime update counter; it does not call `cx.notify()`. The host triggers the repaint itself, typically by calling `cx.notify()` on its own entity right after pushing ticks in the same update or timer callback. The next prepaint consumes the dirty flag, incrementally syncs indicators, and rebuilds the scene only when needed. `is_realtime_dirty()` exposes the flag.
2. **Dropped and invalid ticks change nothing.** A dropped tick leaves `revision` and all bar data untouched. A tick with a non-finite price, a non-finite or negative `volume_delta` returns `Err(SeriesError::InvalidTick)` and also leaves the series untouched.

```rust
use klinegp_core::{Tick, TickOutcome};

// `ts` must already be aligned to the start of the bar bucket by the feed adapter.
let tick = Tick {
    ts: 1_704_067_260_000,
    price: 101.25,
    volume_delta: 12.0,
};
match view.push_tick(tick) {
    Ok(TickOutcome::UpdatedForming) => { /* same bucket: forming bar merged */ }
    Ok(TickOutcome::RolledForming) => { /* previous forming bar closed, new one started */ }
    Ok(TickOutcome::StartedForming) => { /* first forming bar created */ }
    Ok(TickOutcome::Dropped(reason)) => { /* stale or already-closed tick; state unchanged */ }
    Err(error) => { /* invalid tick; series unchanged */ }
}

// push_tick never notifies the view. The host schedules the repaint itself:
cx.notify();
```

## Switching symbol and period

`switch_symbol(symbol, cx)` and `switch_period(period, cx)` require a loader installed with `set_loader`; without one they return `false` and leave the view unchanged. When they succeed, the view:

- advances the generation so any in-flight response is discarded (no flash-back of old data);
- replaces the series with an empty `Series::new(symbol, period)` immediately — the old bars are gone, there is no "keep stale data until the new page arrives" mode;
- rebuilds all indicators against the empty series;
- resets the viewport to auto-follow at the right edge, clears the crosshair and interaction transient state, and closes any open parameter dialog;
- starts the Latest request for the new symbol or period.

No extra API is exposed for rich symbol pickers; the host decides where symbols and periods come from and calls these two methods.

## Limits and common pitfalls

- **Ticks are not bucket-aligned.** `Series` never rounds a tick timestamp to a period boundary. Align `ts` to the bucket start upstream, otherwise a tick a few seconds into a one-minute bar will open a second bucket.
- **Stale or out-of-order responses.** Respect `generation` and `RequestTicket`; do not bypass `apply_load_result`, and do not write results straight into `Series`. Late responses after a switch are `Stale` by design. Duplicate or forged responses with no in-flight request are `Ignored` without side effects.
- **Starting from an empty series.** Use `Series::new` plus `set_data(series, cx)`, or start empty and call `load_latest`. `set_data` resets the load controller to `Idle` while keeping the generation monotonic, so an old in-flight response can never be applied to the new data.
- **Non-finite numbers and negative volume are rejected.** NaN or infinite OHLCV, negative volume, negative tick deltas and non-increasing timestamps are refused rather than repaired. Validate host data before handing it to the library; invalid Latest pages surface as a retryable `Error`.
- **Time zone.** Only fixed UTC offsets are supported for display (`DisplayOptions`); there are no IANA zones and no daylight-saving transitions.
- **Older pages are filtered by time.** An Older response only contributes bars strictly older than the current oldest bar. If nothing older is returned, `has_more_older` becomes false and no bars are prepended.
- **No feed, no subscription lifecycle, no timers.** The library never opens sockets, polls or resubscribes. The host owns connectivity, transport-level retries (expose them as `LoadError { retryable: true }` so the built-in banner retry can be used), and tick fan-out.

## Related

- [Embedding](https://pengwow.github.io/KLineGP/guide/embedding.html) — mounting the view and the host update lifecycle.
- [Indicators](https://pengwow.github.io/KLineGP/guide/indicators.html) — how indicator instances rebuild when series data changes.
- [View API Reference](https://pengwow.github.io/KLineGP/guide/api-view.html) — grouped signatures for the data and loading methods.

---

Source: https://pengwow.github.io/KLineGP/guide/data-integration.html
