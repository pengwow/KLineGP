//! 视口、连续索引与像素坐标的双向换算（scene-local 逻辑 px）。

use serde::{Deserialize, Serialize};

use crate::geometry::Rect;

/// 默认每根 bar 的水平间距，逻辑 px / bar。
pub const DEFAULT_BAR_WIDTH: f64 = 8.0;
/// 允许的最小 bar 间距，逻辑 px / bar。
pub const MIN_BAR_WIDTH: f64 = 0.001;
/// 允许的最大 bar 间距，逻辑 px / bar。
pub const MAX_BAR_WIDTH: f64 = 64.0;
/// 默认右侧留白占绘图区宽度的比例。
pub const DEFAULT_RIGHT_PADDING_RATIO: f64 = 0.08;
/// 允许的最大左侧留白占绘图区宽度的比例。
pub const MAX_LEFT_BLANK_RATIO: f64 = 0.30;
/// `visible_range` 在相交范围每侧额外扩展的 bar 数。
pub const VISIBLE_OVERSCAN_BARS: usize = 1;

/// 横轴视口：右边界连续索引、bar 间距与右侧留白比例。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Viewport {
    /// 绘图区右边界处的连续索引（可为负或超过数据末尾）。
    pub right: f64,
    /// 每根 bar 的间距，单位为逻辑 px / bar。
    pub bar_width: f64,
    /// 右侧留白占绘图区宽度的比例，默认 0.08。
    pub right_padding_ratio: f64,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            right: 0.0,
            bar_width: DEFAULT_BAR_WIDTH,
            right_padding_ratio: DEFAULT_RIGHT_PADDING_RATIO,
        }
    }
}

/// 返回 bar 中心 x 坐标（scene-local 逻辑 px）。不做 clamp/取整。
pub fn index_to_x(vp: &Viewport, index: f64, plot: Rect) -> f64 {
    plot.right() - (vp.right - index) * vp.bar_width
}

/// 返回 plot 内横坐标 `x`（scene-local 逻辑 px）处的连续索引。不做舍入。
pub fn x_to_index(vp: &Viewport, x: f64, plot: Rect) -> f64 {
    vp.right - (plot.right() - x) / vp.bar_width
}

/// 返回与 plot 相交的 bar 下标半开区间，并在每侧向外扩展 `VISIBLE_OVERSCAN_BARS` 根。
///
/// 空数据、非法 plot 或非法 viewport 返回空区间；结果总在 `[0, total_bars]` 内。
pub fn visible_range(vp: &Viewport, plot: Rect, total_bars: usize) -> std::ops::Range<usize> {
    if !plot.is_valid() || !vp.bar_width.is_finite() || vp.bar_width <= 0.0 || !vp.right.is_finite()
    {
        return 0..0;
    }
    let n_vis = plot.width / vp.bar_width;
    let left = vp.right - n_vis;
    let start = ((left.floor() - VISIBLE_OVERSCAN_BARS as f64).max(0.0) as usize).min(total_bars);
    let end = ((vp.right.ceil() + VISIBLE_OVERSCAN_BARS as f64).max(0.0) as usize).min(total_bars);
    if start >= end {
        start..start
    } else {
        start..end
    }
}

/// 以 `anchor_x`（scene-local 逻辑 px）为锚缩放视口。
///
/// `factor > 1` 放大（bar_width 增大），`0 < factor < 1` 缩小；只改 bar_width 与 right，
/// 不 clamp（调用方随后 `clamp_viewport`）。非法 factor 或原 bar_width 时原样返回。
pub fn zoom_at(vp: &Viewport, anchor_x: f64, factor: f64, plot: Rect) -> Viewport {
    if !factor.is_finite() || factor <= 0.0 || !vp.bar_width.is_finite() || vp.bar_width <= 0.0 {
        return *vp;
    }
    let anchor_index = x_to_index(vp, anchor_x, plot);
    let bar_width = (vp.bar_width * factor).clamp(MIN_BAR_WIDTH, MAX_BAR_WIDTH);
    let right = anchor_index + (plot.right() - anchor_x) / bar_width;
    Viewport {
        right,
        bar_width,
        ..*vp
    }
}

/// 把 `right`、`bar_width` 与 `right_padding_ratio` 约束到合法范围。
///
/// `plot_width` 为绘图区逻辑 px 宽度，`series_len` 为 bar 总数（含 forming）。
/// 空序列或非法 plot_width 时 `right = 0`；NaN/无穷值按规格归一化且不 panic。
pub fn clamp_viewport(mut vp: Viewport, series_len: usize, plot_width: f64) -> Viewport {
    vp.bar_width = if vp.bar_width.is_finite() {
        vp.bar_width.clamp(MIN_BAR_WIDTH, MAX_BAR_WIDTH)
    } else {
        DEFAULT_BAR_WIDTH
    };
    vp.right_padding_ratio = if vp.right_padding_ratio.is_finite() {
        vp.right_padding_ratio.clamp(0.0, 1.0)
    } else {
        DEFAULT_RIGHT_PADDING_RATIO
    };
    if series_len == 0 || !plot_width.is_finite() || plot_width <= 0.0 {
        vp.right = 0.0;
        return vp;
    }
    let n_vis = plot_width / vp.bar_width;
    let max_right = (series_len - 1) as f64 + vp.right_padding_ratio * n_vis;
    let min_right = ((1.0 - MAX_LEFT_BLANK_RATIO) * n_vis).min(max_right);
    vp.right = if vp.right.is_finite() {
        vp.right.clamp(min_right, max_right)
    } else {
        max_right
    };
    vp
}

/// 自动跟随（`auto_follow = true`）时的右边界；空数据返回 0。
///
/// `bar_width` / `right_padding_ratio` 按 `clamp_viewport` 的规则归一化，
/// 结果恒等于同一输入下 `clamp_viewport` 的 `max_right`。
pub fn auto_follow_right(
    series_len: usize,
    bar_width: f64,
    plot_width: f64,
    right_padding_ratio: f64,
) -> f64 {
    clamp_viewport(
        Viewport {
            right: f64::NAN,
            bar_width,
            right_padding_ratio,
        },
        series_len,
        plot_width,
    )
    .right
}

/// 判断 `viewport` 是否位于自动跟随目标（最右端 padding 位置）。
///
/// `series_len` 为含 forming 的 bar 总数，`plot_width` 为绘图区逻辑 px 宽度。
/// 容差为 `1e-6.max(target.abs() * 1e-9)`，其中 `target` 是同一输入下
/// `auto_follow_right` 的结果。视口或绘图区宽度非法返回 `false`。
pub fn is_auto_follow(viewport: &Viewport, series_len: usize, plot_width: f64) -> bool {
    if !viewport.right.is_finite()
        || !viewport.bar_width.is_finite()
        || viewport.bar_width <= 0.0
        || !viewport.right_padding_ratio.is_finite()
        || !(0.0..=1.0).contains(&viewport.right_padding_ratio)
        || !plot_width.is_finite()
        || plot_width <= 0.0
    {
        return false;
    }
    let target = auto_follow_right(
        series_len,
        viewport.bar_width,
        plot_width,
        viewport.right_padding_ratio,
    );
    (viewport.right - target).abs() <= 1e-6_f64.max(target.abs() * 1e-9)
}
