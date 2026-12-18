//! 主图单 pane 布局：从可用矩形扣出右侧价格轴与底部时间轴（scene-local 逻辑 px）。

use crate::geometry::Rect;

/// 默认右侧价格轴宽度，逻辑 px。
pub const DEFAULT_PRICE_AXIS_WIDTH: f64 = 76.0;
/// 默认底部时间轴高度，逻辑 px。
pub const DEFAULT_TIME_AXIS_HEIGHT: f64 = 28.0;

/// P2 主图布局：外层可用矩形、绘图区、右侧价格轴与底部时间轴。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MainChartLayout {
    /// 可用矩形（也是背景填充区域），scene-local 逻辑 px。
    pub outer: Rect,
    /// 绘图区（蜡烛、网格、指标线所在），scene-local 逻辑 px。
    pub plot: Rect,
    /// 右侧价格轴区域，scene-local 逻辑 px。
    pub price_axis: Rect,
    /// 底部时间轴区域，scene-local 逻辑 px。
    pub time_axis: Rect,
}

impl MainChartLayout {
    /// 由可用矩形求解主图布局（scene-local 逻辑 px）。
    ///
    /// 常规尺寸下 `plot` 从 `available` 右侧扣除 76 逻辑 px、底部扣除 28 逻辑 px；
    /// `price_axis` 位于绘图区右侧（与绘图区等高），`time_axis` 位于绘图区下方
    /// （与绘图区等宽）。非法或极小矩形不会 panic：只把尺寸夹到非负，得到的布局由
    /// `is_usable` 返回 `false`。
    pub fn from_available(available: Rect) -> Self {
        let outer = available;
        let plot_width = (available.width - DEFAULT_PRICE_AXIS_WIDTH).max(0.0);
        let plot_height = (available.height - DEFAULT_TIME_AXIS_HEIGHT).max(0.0);
        let plot = Rect::new(available.x, available.y, plot_width, plot_height);
        let price_axis = Rect::new(
            plot.right(),
            available.y,
            (available.width - plot_width).max(0.0),
            plot_height,
        );
        let time_axis = Rect::new(
            available.x,
            plot.bottom(),
            plot_width,
            (available.height - plot_height).max(0.0),
        );
        Self {
            outer,
            plot,
            price_axis,
            time_axis,
        }
    }

    /// 布局是否可用：`outer` 与 `plot` 有效，且两个轴矩形四个分量有限、宽高非负。
    pub fn is_usable(&self) -> bool {
        fn non_negative_axis(rect: &Rect) -> bool {
            rect.x.is_finite()
                && rect.y.is_finite()
                && rect.width.is_finite()
                && rect.height.is_finite()
                && rect.width >= 0.0
                && rect.height >= 0.0
        }
        self.outer.is_valid()
            && self.plot.is_valid()
            && non_negative_axis(&self.price_axis)
            && non_negative_axis(&self.time_axis)
    }
}
