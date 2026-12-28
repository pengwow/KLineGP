//! 数据层：`Bar` / `Tick` / `Period` / `SymbolId` / `Series` 与校验。

mod bar;
mod bar_update;
mod blocks;
mod error;
mod period;
mod series;
mod symbol;
mod tick;

pub use bar::{Bar, BarError};
pub use bar_update::{BarDropReason, BarOutcome};
pub(crate) use blocks::{BAR_BLOCK_SIZE, BarBlock};
pub use error::SeriesError;
pub use period::{Period, PeriodSpec, PeriodUnit};
pub use series::Series;
pub use symbol::{SymbolId, SymbolMeta};
pub use tick::{DropReason, Tick, TickError, TickOutcome};
