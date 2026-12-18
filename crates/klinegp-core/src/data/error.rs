//! `Series` 操作错误。

use thiserror::Error;

use super::bar::BarError;
use super::tick::TickError;

/// `Series` 操作的失败原因。
#[derive(Clone, Debug, PartialEq, Error)]
pub enum SeriesError {
    /// 传入的 bar 未通过 `Bar::validate`。
    #[error(transparent)]
    Bar(#[from] BarError),
    /// 时间戳未严格递增（`previous` 与 `got` 均为 UTC 毫秒）。
    #[error("non-increasing timestamp: previous {previous}, got {got}")]
    NonIncreasingTimestamp {
        /// 当前序列中用于比较的时间戳（UTC 毫秒）。
        previous: i64,
        /// 新传入且未严格晚于 `previous` 的时间戳（UTC 毫秒）。
        got: i64,
    },
    /// tick 未通过 `Tick::validate`。
    #[error(transparent)]
    InvalidTick(#[from] TickError),
}
