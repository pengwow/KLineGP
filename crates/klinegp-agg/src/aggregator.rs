//! Tick aggregation state machine.

use klinegp_core::{Bar, Period};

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
}

/// Aggregates trade ticks into OHLCV bars for each configured period.
pub struct TickAggregator {
    config: AggregationConfig,
    periods: Vec<PeriodState>,
    last_applied_ts: Option<i64>,
    last_applied_tick: Option<TradeTick>,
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
            })
            .collect();
        Ok(Self {
            config,
            periods,
            last_applied_ts: None,
            last_applied_tick: None,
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
    /// empty `updates` and changes no state.
    pub fn push(&mut self, tick: TradeTick) -> AggregationBatch {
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
