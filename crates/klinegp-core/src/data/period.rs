//! K 线周期枚举。

use serde::{Deserialize, Serialize};

/// K 线周期。`Series` 只存它用于展示与请求语义，不做 tick 到 bar 的桶对齐。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Period {
    /// 1 分钟。
    Min1,
    /// 5 分钟。
    Min5,
    /// 15 分钟。
    Min15,
    /// 30 分钟。
    Min30,
    /// 1 小时。
    Hour1,
    /// 4 小时。
    Hour4,
    /// 1 日。
    Day1,
    /// 1 周。
    Week1,
    /// 1 月。
    Month1,
}

impl Period {
    /// 固定长度周期的名义毫秒数；`Week1` / `Month1` 长度随时区/月份变化，返回 `None`。
    pub fn nominal_ms(self) -> Option<i64> {
        match self {
            Self::Min1 => Some(60_000),
            Self::Min5 => Some(300_000),
            Self::Min15 => Some(900_000),
            Self::Min30 => Some(1_800_000),
            Self::Hour1 => Some(3_600_000),
            Self::Hour4 => Some(14_400_000),
            Self::Day1 => Some(86_400_000),
            Self::Week1 | Self::Month1 => None,
        }
    }

    /// 是否为日内周期（`Min1`..`Hour4` 为真，`Day1` / `Week1` / `Month1` 为假）。
    pub fn is_intraday(self) -> bool {
        matches!(
            self,
            Self::Min1 | Self::Min5 | Self::Min15 | Self::Min30 | Self::Hour1 | Self::Hour4
        )
    }
}
