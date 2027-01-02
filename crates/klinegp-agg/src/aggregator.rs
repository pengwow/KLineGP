//! Tick aggregation state machine.

use klinegp_core::{Bar, BarError, Period};
use thiserror::Error;

use crate::calendar::bucket_start;
use crate::config::{AggregationConfig, AggregationConfigError, validate_periods};
use crate::tick::{
    AggregationBatch, ClosedBar, PeriodUpdate, TickDisposition, TickIssue, TradeTick,
};

/// The open bar and accumulated turnover of one period.
#[derive(Clone, Debug)]
struct Forming {
    bar: Bar,
    turnover: f64,
}

/// Rolling state of one configured period.
struct PeriodState {
    period: Period,
    last_bucket_start: Option<i64>,
    forming: Option<Forming>,
    last_closed: Option<Bar>,
    seeded: bool,
}

/// Error returned by [`TickAggregator::seed`].
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Error)]
pub enum SeedError {
    /// The period is not part of this aggregator's configuration.
    #[error("period is not configured: {0:?}")]
    UnknownPeriod(Period),
    /// `seed` was called after the first `push`, including an ignored tick.
    #[error("cannot seed after the first push")]
    AlreadyStarted,
    /// The period was already seeded.
    #[error("period was already seeded: {0:?}")]
    AlreadySeeded(Period),
    /// A seed bar failed validation.
    #[error("seed bar at index {index} is invalid: {source}")]
    InvalidBar {
        /// Index of the invalid bar in the input slice.
        index: usize,
        /// Validation error of that bar.
        source: BarError,
    },
    /// A seed bar's timestamp is not the start of its bucket.
    #[error("seed bar at index {index} (ts {ts}) is not aligned to bucket start {bucket_start}")]
    NotAligned {
        /// Index of the misaligned bar in the input slice.
        index: usize,
        /// Timestamp of that bar.
        ts: i64,
        /// Bucket start the timestamp should equal.
        bucket_start: i64,
    },
    /// A seed bar's timestamp is not strictly greater than the previous one.
    #[error("seed bar timestamps must be strictly increasing; index {index} is not")]
    NotIncreasing {
        /// Index of the bar whose timestamp did not increase.
        index: usize,
    },
}

/// Aggregates trade ticks into OHLCV bars for each configured period.
pub struct TickAggregator {
    config: AggregationConfig,
    periods: Vec<PeriodState>,
    last_applied_ts: Option<i64>,
    last_applied_tick: Option<TradeTick>,
    started: bool,
}

impl TickAggregator {
    /// Creates an aggregator after validating `config.periods`.
    pub fn new(config: AggregationConfig) -> Result<Self, AggregationConfigError> {
        validate_periods(&config.periods)?;
        let periods = config
            .periods
            .iter()
            .map(|&period| PeriodState {
                period,
                last_bucket_start: None,
                forming: None,
                last_closed: None,
                seeded: false,
            })
            .collect();
        Ok(Self {
            config,
            periods,
            last_applied_ts: None,
            last_applied_tick: None,
            started: false,
        })
    }

    /// Returns the configuration this aggregator was built with.
    pub fn config(&self) -> &AggregationConfig {
        &self.config
    }

    /// Applies one tick atomically to every configured period.
    ///
    /// Checks run in fixed order: field validation, session, duplicate,
    /// out-of-order/closed bucket, then application. An ignored tick returns
    /// empty `updates` and changes no state. Any push, including one that is
    /// ignored, marks the aggregator as started, so later [`seed`](Self::seed)
    /// calls fail with [`SeedError::AlreadyStarted`].
    pub fn push(&mut self, tick: TradeTick) -> AggregationBatch {
        self.started = true;
        if let Some(field) = tick.invalid_field() {
            return ignored(TickIssue::InvalidTick(field));
        }
        if self
            .config
            .session
            .as_ref()
            .is_some_and(|session| !session.is_open(tick.ts_ms))
        {
            return ignored(TickIssue::NotTradingTime);
        }
        if self.last_applied_tick == Some(tick) {
            return ignored(TickIssue::Duplicate);
        }

        let buckets: Vec<i64> = self
            .periods
            .iter()
            .map(|state| bucket_start(state.period, tick.ts_ms, &self.config.timezone))
            .collect();

        if self
            .last_applied_ts
            .is_some_and(|last_ts| tick.ts_ms < last_ts)
        {
            return ignored(TickIssue::OutOfOrder);
        }
        for (state, &bucket) in self.periods.iter().zip(&buckets) {
            let Some(last_bucket) = state.last_bucket_start else {
                continue;
            };
            if bucket < last_bucket || (bucket == last_bucket && state.forming.is_none()) {
                return ignored(TickIssue::OutOfOrder);
            }
        }

        let turnover_delta = tick.turnover.unwrap_or(tick.price * tick.volume);
        let mut updates = Vec::with_capacity(self.periods.len());
        for (state, &bucket) in self.periods.iter_mut().zip(&buckets) {
            let closed = if state.last_bucket_start == Some(bucket)
                && let Some(forming) = state.forming.as_mut()
            {
                forming.bar.high = forming.bar.high.max(tick.price);
                forming.bar.low = forming.bar.low.min(tick.price);
                forming.bar.close = tick.price;
                forming.bar.volume += tick.volume;
                forming.turnover += turnover_delta;
                None
            } else {
                let closed = state.forming.take().map(|forming| ClosedBar {
                    bar: forming.bar,
                    turnover: forming.turnover,
                });
                state.last_closed = closed.as_ref().map(|closed| closed.bar);
                state.last_bucket_start = Some(bucket);
                state.forming = Some(Forming {
                    bar: Bar {
                        ts: bucket,
                        open: tick.price,
                        high: tick.price,
                        low: tick.price,
                        close: tick.price,
                        volume: tick.volume,
                    },
                    turnover: turnover_delta,
                });
                closed
            };
            let forming = state.forming.as_ref().expect("forming is set");
            updates.push(PeriodUpdate {
                period: state.period,
                bar: forming.bar,
                turnover: forming.turnover,
                closed,
            });
        }

        self.last_applied_ts = Some(tick.ts_ms);
        self.last_applied_tick = Some(tick);
        AggregationBatch {
            updates,
            issued: TickDisposition::Applied,
        }
    }

    /// Seeds one period with already-closed historical bars.
    ///
    /// Seeding is allowed only before the first [`push`](Self::push) and at
    /// most once per period. Bars are validated in input order:
    /// [`Bar::validate`], then strict `ts` increase, then alignment to the
    /// period's bucket start for the configured timezone. The first failure
    /// returns the corresponding [`SeedError`] and leaves all state unchanged. On
    /// success the last bar is treated as the most recent closed bar —
    /// `snapshot` returns it until a new forming bar opens — and later ticks
    /// inside that bucket are `OutOfOrder` while newer buckets open a forming
    /// bar with `closed = None`. An empty slice marks the period seeded and
    /// keeps its current state.
    pub fn seed(&mut self, period: Period, bars: &[Bar]) -> Result<(), SeedError> {
        let Some(index) = self.periods.iter().position(|state| state.period == period) else {
            return Err(SeedError::UnknownPeriod(period));
        };
        if self.started {
            return Err(SeedError::AlreadyStarted);
        }
        if self.periods[index].seeded {
            return Err(SeedError::AlreadySeeded(period));
        }
        for (i, bar) in bars.iter().enumerate() {
            if let Err(source) = bar.validate() {
                return Err(SeedError::InvalidBar { index: i, source });
            }
            if i > 0 && bar.ts <= bars[i - 1].ts {
                return Err(SeedError::NotIncreasing { index: i });
            }
            let bucket = bucket_start(period, bar.ts, &self.config.timezone);
            if bar.ts != bucket {
                return Err(SeedError::NotAligned {
                    index: i,
                    ts: bar.ts,
                    bucket_start: bucket,
                });
            }
        }
        let state = &mut self.periods[index];
        state.last_bucket_start = bars.last().map(|bar| bar.ts);
        state.forming = None;
        state.last_closed = bars.last().copied();
        state.seeded = true;
        Ok(())
    }

    /// Returns the current forming bar, otherwise the most recent closed bar;
    /// unknown or unseeded periods return `None`.
    pub fn snapshot(&self, period: Period) -> Option<Bar> {
        let state = self.periods.iter().find(|state| state.period == period)?;
        state
            .forming
            .as_ref()
            .map(|forming| forming.bar)
            .or(state.last_closed)
    }
}

fn ignored(issue: TickIssue) -> AggregationBatch {
    AggregationBatch {
        updates: Vec::new(),
        issued: TickDisposition::Ignored(issue),
    }
}
