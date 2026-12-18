//! 按 bar 间距选择绘制降级等级（LOD）。

use serde::{Deserialize, Serialize};

/// 蜡烛绘制降级等级。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LodLevel {
    /// bar 间距 >= 3.0 逻辑 px：实体 Quad + 影线 Line。
    Full,
    /// bar 间距 in [1.5, 3.0)：1px 实体 Quad + 影线 Line。
    Thin,
    /// bar 间距 in [0.6, 1.5)：仅 high-low 竖线 Line。
    Line,
    /// bar 间距 < 0.6（含 NaN/负数/0）：按像素列聚合，每列一条竖线。
    Column,
}

/// 按 bar 间距（逻辑 px / bar）选择 LOD；NaN、负值、0 返回 `Column`。
pub fn decide_lod(bar_width: f64) -> LodLevel {
    if bar_width.is_nan() || bar_width < 0.6 {
        LodLevel::Column
    } else if bar_width < 1.5 {
        LodLevel::Line
    } else if bar_width < 3.0 {
        LodLevel::Thin
    } else {
        LodLevel::Full
    }
}
