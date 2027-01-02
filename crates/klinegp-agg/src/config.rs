//! Aggregation configuration, trading-session filter, and period validation.

use std::sync::Arc;

use klinegp_core::{ChartTimeZone, Period, PeriodUnit, TimeZoneOffset};
use thiserror::Error;

/// Decides whether a UTC timestamp falls inside the trading session.
pub trait TradingSession: Send + Sync {
    /// Returns whether `utc_ms` is inside the trading session.
    fn is_open(&self, utc_ms: i64) -> bool;
}

/// Aggregation configuration.
#[derive(Clone)]
pub struct AggregationConfig {
    /// Configured periods; the order determines the `updates` order of each push.
    pub periods: Vec<Period>,
    /// Timezone for calendar periods; fixed nominal-duration periods ignore it.
    pub timezone: ChartTimeZone,
    /// Optional trading-session filter.
    pub session: Option<Arc<dyn TradingSession>>,
}

impl AggregationConfig {
    /// Creates a config with the given periods; defaults to UTC and no session.
    pub fn new(periods: impl IntoIterator<Item = Period>) -> Self {
        Self {
            periods: periods.into_iter().collect(),
            timezone: ChartTimeZone::fixed(TimeZoneOffset::UTC),
            session: None,
        }
    }

    /// Sets the timezone used by calendar periods.
    pub fn with_timezone(mut self, timezone: ChartTimeZone) -> Self {
        self.timezone = timezone;
        self
    }

    /// Sets the trading-session filter.
    pub fn with_session(mut self, session: Arc<dyn TradingSession>) -> Self {
        self.session = Some(session);
        self
    }
}

/// Configuration validation error.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum AggregationConfigError {
    /// No period was configured.
    #[error("aggregation config must contain at least one period")]
    EmptyPeriods,
    /// A period appears more than once in the list.
    #[error("duplicate aggregation period: {0:?}")]
    DuplicatePeriod(Period),
    /// A period has a zero span, an overflowing fixed duration, or no
    /// calendar semantics.
    #[error("invalid aggregation period: {0:?}")]
    InvalidPeriod(Period),
}

/// Validates a period list: empty first, then the first duplicate (the second
/// occurrence in input order), then the first invalid period.
pub(crate) fn validate_periods(periods: &[Period]) -> Result<(), AggregationConfigError> {
    if periods.is_empty() {
        return Err(AggregationConfigError::EmptyPeriods);
    }
    for (index, period) in periods.iter().enumerate() {
        if periods[..index].contains(period) {
            return Err(AggregationConfigError::DuplicatePeriod(*period));
        }
    }
    for period in periods {
        if !is_valid_period(*period) {
            return Err(AggregationConfigError::InvalidPeriod(*period));
        }
    }
    Ok(())
}

/// A period is valid when its nominal duration is positive, or when it has
/// calendar semantics (`Week1`/`Month1`/`Year1` or `Custom` with a
/// week/month/year unit and span >= 1).
fn is_valid_period(period: Period) -> bool {
    if period.nominal_ms().is_some_and(|ms| ms > 0) {
        return true;
    }
    match period {
        Period::Week1 | Period::Month1 | Period::Year1 => true,
        Period::Custom(spec) => {
            spec.span >= 1
                && matches!(
                    spec.unit,
                    PeriodUnit::Week | PeriodUnit::Month | PeriodUnit::Year
                )
        }
        _ => false,
    }
}
