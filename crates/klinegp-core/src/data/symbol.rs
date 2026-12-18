//! 标的标识符。

use serde::{Deserialize, Serialize};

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
