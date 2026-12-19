//! 主图序列的六种显示形态。

use serde::{Deserialize, Serialize};

/// 主图序列（`Series`）的显示形态；不影响指标输出、坐标轴或成交量 pane。
///
/// 颜色规则：沿用 `Theme::up` / `Theme::down`，`close >= open` 归上涨色（含平盘），
/// 否则下跌色；面积形态使用 `Theme::series_palette[0]`。当前没有独立的边框色、
/// 影线色、平盘色或渐变配置。
///
/// LOD 回退：`Full` 按对应形态绘制；除面积外的形态在 `Thin` 回退为细实体，
/// 所有形态在 `Line`/`Column` 回退为现有的高低价竖线/像素列聚合，避免高密度下
/// 为轮廓或填充付出逐 bar 多图元成本。面积在 `Full`/`Thin` 绘制收盘折线与填充，
/// 在 `Line`/`Column` 使用相同的密集回退。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChartStyle {
    /// 实心蜡烛与贯穿全高的影线（与原默认完全一致）。
    #[default]
    CandleSolid,
    /// 全部蜡烛为空心轮廓，影线在实体上下分开绘制。
    CandleStroke,
    /// 上涨蜡烛（`close > open`）为空心，其余为实心。
    CandleUpStroke,
    /// 下跌蜡烛（`close < open`）为空心，其余为实心。
    CandleDownStroke,
    /// 竖线表示最高最低价，左短横表示开盘价，右短横表示收盘价，无实体填充。
    Ohlc,
    /// 收盘价折线加至绘图区底边的半透明填充；孤立单点绘制小圆点。
    Area,
}

impl ChartStyle {
    /// 全部六种形态，固定顺序为实体、全空心、涨空心、跌空心、OHLC、面积。
    pub const ALL: [Self; 6] = [
        Self::CandleSolid,
        Self::CandleStroke,
        Self::CandleUpStroke,
        Self::CandleDownStroke,
        Self::Ohlc,
        Self::Area,
    ];

    /// 稳定的 snake_case 名称（与序列化字符串一致），供宿主显示或持久化选择。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CandleSolid => "candle_solid",
            Self::CandleStroke => "candle_stroke",
            Self::CandleUpStroke => "candle_up_stroke",
            Self::CandleDownStroke => "candle_down_stroke",
            Self::Ohlc => "ohlc",
            Self::Area => "area",
        }
    }
}
