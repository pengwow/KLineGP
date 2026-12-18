//! K 线 bar 与其校验。

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// 一根 OHLCV K 线。内存布局固定为 48 字节，价格与成交量单位为原始数值单位。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[repr(C)]
pub struct Bar {
    /// bar 起始时间，UTC 毫秒。
    pub ts: i64,
    /// 起始价（价格单位）。
    pub open: f64,
    /// 最高价（价格单位）。
    pub high: f64,
    /// 最低价（价格单位）。
    pub low: f64,
    /// 收盘价（价格单位）。
    pub close: f64,
    /// 成交量，必须非负（成交量单位）。
    pub volume: f64,
}

// 编译期锁定 48 字节，保证百万级连续存储预算。
const _: () = assert!(std::mem::size_of::<Bar>() == 48);

/// `Bar::validate` 的失败原因。
#[derive(Clone, Debug, PartialEq, Error)]
pub enum BarError {
    /// 某个浮点字段不是有限值；`field` 为字段名。
    #[error("bar field `{field}` is not finite")]
    NonFinite {
        /// 非有限字段的名字（`open` / `high` / `low` / `close` / `volume`）。
        field: &'static str,
    },
    /// OHLC 关系不成立：必须满足 `high >= max(open, close)` 且 `low <= min(open, close)`。
    #[error("invalid OHLC: open={open}, high={high}, low={low}, close={close}")]
    InvalidOhlc {
        /// 起始价。
        open: f64,
        /// 最高价。
        high: f64,
        /// 最低价。
        low: f64,
        /// 收盘价。
        close: f64,
    },
    /// 成交量为负。
    #[error("negative volume: {volume}")]
    NegativeVolume {
        /// 非法的成交量值。
        volume: f64,
    },
}

impl Bar {
    /// 校验本 bar：所有浮点字段有限、`volume >= 0`、`high >= max(open, close)`、
    /// `low <= min(open, close)`。价格不要求为正，`ts` 只要求严格递增由 `Series` 负责。
    pub fn validate(&self) -> Result<(), BarError> {
        for (field, value) in [
            ("open", self.open),
            ("high", self.high),
            ("low", self.low),
            ("close", self.close),
            ("volume", self.volume),
        ] {
            if !value.is_finite() {
                return Err(BarError::NonFinite { field });
            }
        }
        if self.volume < 0.0 {
            return Err(BarError::NegativeVolume {
                volume: self.volume,
            });
        }
        if self.high < self.open.max(self.close) || self.low > self.open.min(self.close) {
            return Err(BarError::InvalidOhlc {
                open: self.open,
                high: self.high,
                low: self.low,
                close: self.close,
            });
        }
        Ok(())
    }
}
