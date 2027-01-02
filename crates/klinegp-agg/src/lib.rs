//! Trade-tick to multi-period OHLCV bar aggregation.
//!
//! `TickAggregator` applies each valid [`TradeTick`] atomically to every
//! configured [`Period`](klinegp_core::Period). Fixed nominal-duration periods
//! align to the UTC epoch; calendar periods use local calendar boundaries.
//! Ignored ticks leave all state untouched. Call [`TickAggregator::seed`]
//! before the first push to load historical closed bars for a period: ticks
//! landing in the seeded bucket are `OutOfOrder`, while a newer bucket opens a
//! forming bar.

mod aggregator;
mod calendar;
mod config;
mod tick;

pub use aggregator::{SeedError, TickAggregator};
pub use config::{AggregationConfig, AggregationConfigError, TradingSession};
pub use tick::{
    AggregationBatch, ClosedBar, PeriodUpdate, TickDisposition, TickField, TickIssue, TradeTick,
};
