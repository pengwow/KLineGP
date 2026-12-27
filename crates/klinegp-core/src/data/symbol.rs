//! 标的标识符与展示元数据。

use serde::{Deserialize, Serialize};
use smol_str::SmolStr;

/// 标的标识符（如 `BTCUSDT`），由上游数据适配器解释。
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SymbolId(pub String);

impl From<&str> for SymbolId {
    fn from(value: &str) -> Self {
        Self(value.to_owned())
    }
}

impl From<String> for SymbolId {
    fn from(value: String) -> Self {
        Self(value)
    }
}

/// 当前标的的展示元数据；不进入序列数据，也不参与数据加载。
///
/// 精度为 `None` 时由全局 [`crate::DisplayOptions`] 或既有自适应规则兜底。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SymbolMeta {
    /// 标的价格精度；`None` 时回退到全局价格精度。
    pub price_precision: Option<u8>,
    /// 标的成交量精度；`None` 时回退到全局成交量精度。
    pub volume_precision: Option<u8>,
    /// 无障碍摘要等展示辅助使用的显示名；`None` 时使用 `SymbolId`。
    pub display_name: Option<SmolStr>,
}
