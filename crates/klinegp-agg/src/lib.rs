//! Trade-tick to multi-period OHLCV bar aggregation.
//!
//! `TickAggregator` applies each valid [`TradeTick`] atomically to every
//! configured [`Period`](klinegp_core::Period). Fixed nominal-duration periods
//! align to the UTC epoch; calendar periods use local calendar boundaries.
//! Ignored ticks leave all state untouched.

mod aggregator;
mod calendar;
mod config;
mod tick;

pub use aggregator::TickAggregator;
pub use config::{AggregationConfig, AggregationConfigError, TradingSession};
pub use tick::{
    AggregationBatch, ClosedBar, PeriodUpdate, TickDisposition, TickField, TickIssue, TradeTick,
};
