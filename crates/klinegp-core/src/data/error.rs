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
    /// 前插批次的最后一根 bar 未严格早于当前最早 bar。
    #[error("prepend timestamp is not older than existing: existing {existing_ts}, got {got_ts}")]
    PrependNotOlder {
        /// 当前序列最早 bar 的时间戳（有 closed 时取第一根，否则取 forming；UTC 毫秒）。
        existing_ts: i64,
        /// 待前插批次最后一根 bar 的时间戳（UTC 毫秒）。
        got_ts: i64,
    },
    /// tick 未通过 `Tick::validate`。
    #[error(transparent)]
    InvalidTick(#[from] TickError),
    /// 成交额 sidecar 长度必须等于当前全部 bar（含 forming）的数量。
    #[error("turnover length mismatch: expected {expected}, got {got}")]
    TurnoverLength {
        /// 期望的成交额项数。
        expected: usize,
        /// 实际提供的成交额项数。
        got: usize,
    },
    /// 成交额必须有限且非负。
    #[error("invalid turnover at index {index}: must be finite and non-negative")]
    InvalidTurnover {
        /// 非法值的 0 基下标。
        index: usize,
    },
}
