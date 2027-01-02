//! Trade tick input and aggregation output types.

use klinegp_core::{Bar, Period};

/// A single trade tick.
///
/// `ts_ms` is the UTC millisecond timestamp of the trade; the aggregator maps
/// it into the bucket of each configured period.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TradeTick {
    /// Trade time, UTC milliseconds.
    pub ts_ms: i64,
    /// Trade price; must be finite and non-negative.
    pub price: f64,
    /// Trade volume; must be finite and non-negative.
    pub volume: f64,
    /// Trade turnover; `None` falls back to `price * volume`.
    pub turnover: Option<f64>,
}

/// The field that made a tick invalid.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TickField {
    /// Price is not finite or is negative.
    Price,
    /// Volume is not finite or is negative.
    Volume,
    /// Turnover is present but not finite or is negative.
    Turnover,
}

/// Why a tick was ignored.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TickIssue {
    /// The timestamp predates the last applied tick, or falls into a closed or
    /// seeded bucket.
    OutOfOrder,
    /// The tick exactly repeats the last applied tick.
    Duplicate,
    /// The configured trading session is closed at this timestamp.
    NotTradingTime,
    /// A field is invalid; carries the first invalid field.
    InvalidTick(TickField),
}

/// Outcome of a tick push.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TickDisposition {
    /// The tick was applied to every configured period.
    Applied,
    /// The tick was ignored, with the reason.
    Ignored(TickIssue),
}

/// A bar closed by a bucket rollover, with its accumulated turnover.
#[derive(Clone, Debug, PartialEq)]
pub struct ClosedBar {
    /// Final OHLCV of the previous forming bar.
    pub bar: Bar,
    /// Accumulated turnover of that bar.
    pub turnover: f64,
}

/// One period's update produced by a tick.
#[derive(Clone, Debug, PartialEq)]
pub struct PeriodUpdate {
    /// The period this update belongs to.
    pub period: Period,
    /// The current forming bar (either the new bucket's first bar or the
    /// updated bar of the same bucket).
    pub bar: Bar,
    /// Accumulated turnover of the current forming bar.
    pub turnover: f64,
    /// Set when this tick closed the previous forming bar.
    pub closed: Option<ClosedBar>,
}

/// Complete result of one `push`.
#[derive(Clone, Debug, PartialEq)]
pub struct AggregationBatch {
    /// Per-period updates in configured `periods` order; empty when ignored.
    pub updates: Vec<PeriodUpdate>,
    /// Outcome of this push.
    pub issued: TickDisposition,
}

impl TradeTick {
    /// Returns the first invalid field in Price -> Volume -> Turnover order.
    pub(crate) fn invalid_field(&self) -> Option<TickField> {
        if !self.price.is_finite() || self.price < 0.0 {
            return Some(TickField::Price);
        }
        if !self.volume.is_finite() || self.volume < 0.0 {
            return Some(TickField::Volume);
        }
        if let Some(turnover) = self.turnover
            && (!turnover.is_finite() || turnover < 0.0)
        {
            return Some(TickField::Turnover);
        }
        None
    }
}
