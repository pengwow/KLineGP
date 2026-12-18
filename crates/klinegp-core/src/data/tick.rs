//! 对齐后的行情增量 tick 及其结果枚举。

use thiserror::Error;

/// 已由 feed 适配器对齐到 bar 起始时间的行情增量。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tick {
    /// bar 桶起始时间，UTC 毫秒（由上游完成桶对齐）。
    pub ts: i64,
    /// 本次成交价（价格单位）。
    pub price: f64,
    /// 本 tick 的成交量增量，必须非负（成交量单位）。
    pub volume_delta: f64,
}

/// `Tick::validate` 与 `Series::apply_tick` 的失败原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum TickError {
    /// `price` 不是有限值。
    #[error("tick price is not finite")]
    NonFinitePrice,
    /// `volume_delta` 不是有限值。
    #[error("tick volume delta is not finite")]
    NonFiniteVolume,
    /// `volume_delta` 小于 0。
    #[error("tick volume delta is negative")]
    NegativeVolumeDelta,
}

impl Tick {
    /// 校验 tick：`price` 有限、`volume_delta` 有限且非负。
    pub fn validate(&self) -> Result<(), TickError> {
        if !self.price.is_finite() {
            return Err(TickError::NonFinitePrice);
        }
        if !self.volume_delta.is_finite() {
            return Err(TickError::NonFiniteVolume);
        }
        if self.volume_delta < 0.0 {
            return Err(TickError::NegativeVolumeDelta);
        }
        Ok(())
    }
}

/// `Series::apply_tick` 的成功结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TickOutcome {
    /// 同桶合并：high=max、low=min、close=price、volume += delta，open/ts 不变。
    UpdatedForming,
    /// 旧 forming 收盘进入 closed，并以本 tick 新建 forming。
    RolledForming,
    /// 原本没有 forming（且无 closed 或 tick 晚于最后 closed），以本 tick 建第一根 forming。
    StartedForming,
    /// tick 被丢弃，`Series` 状态不变。
    Dropped(DropReason),
}

/// tick 被丢弃的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropReason {
    /// tick 时间早于当前 forming 的桶起始时间（UTC 毫秒）。
    StaleLowerTs {
        /// 被丢弃 tick 的桶起始时间，UTC 毫秒。
        tick_ts: i64,
        /// 当前 forming 的桶起始时间，UTC 毫秒。
        forming_ts: i64,
    },
    /// 没有 forming，且 tick 时间不晚于最后一根 closed bar 的起始时间（UTC 毫秒）。
    AlreadyClosed {
        /// 被丢弃 tick 的桶起始时间，UTC 毫秒。
        tick_ts: i64,
        /// 最后一根 closed bar 的起始时间，UTC 毫秒。
        last_closed_ts: i64,
    },
}
