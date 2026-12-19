//! Overlay 吸附：十字光标 → OHLC → 价格步长 → 原始价格；时间按连续映射或最近 bar 中心。

use super::{DataPoint, OVERLAY_SNAP_TOLERANCE_PX, OverlayKind};
use crate::data::Series;
use crate::geometry::{Point, Rect};
use crate::scale::{PriceScale, Viewport, index_to_x, price_to_y, x_to_index, y_to_price};

/// Overlay 吸附选项；距离与容差单位为 scene-local 逻辑 px，`price_step` 为原始价格单位。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnapOptions {
    /// 是否启用 OHLC 吸附（对最近 bar 的 O/H/L/C 做纵向 8px 级容差吸附）。
    pub snap_ohlc: bool,
    /// 价格步长吸附：`Some(step)` 且 step 有限正数时价格取最接近的 step 倍数；
    /// `Some(1.0)` 即整数价格；`None` 关闭。
    pub price_step: Option<f64>,
    /// 时间是否吸附到最近 bar 中心（离散工具）；false 使用连续索引→时间映射。
    pub bar_center: bool,
    /// 可选的十字光标吸附目标；屏幕距离在容差内时优先级最高，并整体采用其时间与价格。
    pub crosshair: Option<DataPoint>,
    /// OHLC / 价格步长 / 十字光标共用的屏幕距离容差，逻辑 px；默认 8.0。
    pub tolerance_px: f64,
}

impl Default for SnapOptions {
    fn default() -> Self {
        Self {
            snap_ohlc: true,
            price_step: Some(1.0),
            bar_center: false,
            crosshair: None,
            tolerance_px: OVERLAY_SNAP_TOLERANCE_PX,
        }
    }
}

impl SnapOptions {
    /// 按工具种类构造默认吸附：固定锚点工具默认 OHLC + 整点价格；
    /// 水平/垂直线的 `bar_center = true`，其余工具为连续时间（false）。
    /// 自由画笔为连续时间与原始价格，关闭 OHLC 与步长吸附，保留拖动轨迹细节。
    pub fn for_kind(kind: OverlayKind) -> Self {
        if kind.is_freehand() {
            return Self {
                snap_ohlc: false,
                price_step: None,
                ..Self::default()
            };
        }
        Self {
            bar_center: kind.is_discrete_time(),
            ..Self::default()
        }
    }
}

fn effective_tolerance(options: &SnapOptions) -> f64 {
    if options.tolerance_px.is_finite() && options.tolerance_px >= 0.0 {
        options.tolerance_px
    } else {
        OVERLAY_SNAP_TOLERANCE_PX
    }
}

/// 把一个 scene-local 屏幕点吸附为持久时间+价格坐标（UTC 毫秒 / 原始价格单位）。
///
/// 优先级：容差内的十字光标（整点采用，不受其他吸附影响）→ 最近 bar 的 OHLC
/// 中纵向屏幕距离最近者（≤容差）→ 最接近的 `price_step` 倍数（屏幕距离 ≤容差）
/// → 原始 `y_to_price` 价格。时间：`bar_center` 时取最近 bar 的精确 `ts`；否则
/// 用 `x_to_index` + `Series::float_index_to_time` 连续映射（允许小数与区间外外推）。
///
/// 空序列、非法 plot / viewport / price scale、非有限 `pos` 或映射结果非有限时
/// 返回 `None`；`tolerance_px` 非有限或为负时回退到默认 8px。
pub fn snap_point(
    series: &Series,
    viewport: &Viewport,
    plot: Rect,
    price_scale: &PriceScale,
    pos: Point,
    options: &SnapOptions,
) -> Option<DataPoint> {
    if !plot.is_valid()
        || !pos.x.is_finite()
        || !pos.y.is_finite()
        || !viewport.bar_width.is_finite()
        || viewport.bar_width <= 0.0
        || !viewport.right.is_finite()
        || price_scale.validate().is_err()
    {
        return None;
    }
    let count = series.len();
    if count == 0 {
        return None;
    }
    let tolerance = effective_tolerance(options);

    if let Some(crosshair) = options.crosshair
        && crosshair.is_finite()
        && let Some(index) = series.time_to_float_index(crosshair.time_ms)
    {
        let x = index_to_x(viewport, index, plot);
        let y = price_to_y(price_scale, crosshair.price, plot);
        if x.is_finite() && y.is_finite() && (pos.x - x).hypot(pos.y - y) <= tolerance {
            return Some(crosshair);
        }
    }

    let raw_index = x_to_index(viewport, pos.x, plot);
    if !raw_index.is_finite() {
        return None;
    }
    let nearest_index = raw_index.round().clamp(0.0, (count - 1) as f64) as usize;
    let time_ms = if options.bar_center {
        series.get(nearest_index)?.ts as f64
    } else {
        series.float_index_to_time(raw_index)?
    };
    if !time_ms.is_finite() {
        return None;
    }

    let raw_price = y_to_price(price_scale, pos.y, plot);
    if !raw_price.is_finite() {
        return None;
    }

    if options.snap_ohlc
        && let Some(bar) = series.get(nearest_index)
    {
        let candidates = [bar.open, bar.high, bar.low, bar.close];
        let mut best: Option<(f64, f64)> = None;
        for candidate in candidates {
            if !candidate.is_finite() {
                continue;
            }
            let y = price_to_y(price_scale, candidate, plot);
            if !y.is_finite() {
                continue;
            }
            let distance = (pos.y - y).abs();
            if distance <= tolerance {
                match best {
                    Some((best_distance, _)) if distance >= best_distance => {}
                    _ => best = Some((distance, candidate)),
                }
            }
        }
        if let Some((_, price)) = best {
            return Some(DataPoint { time_ms, price });
        }
    }

    if let Some(step) = options.price_step
        && step.is_finite()
        && step > 0.0
    {
        let rounded = (raw_price / step).round() * step;
        if rounded.is_finite() {
            let rounded_y = price_to_y(price_scale, rounded, plot);
            if rounded_y.is_finite() && (pos.y - rounded_y).abs() <= tolerance {
                return Some(DataPoint {
                    time_ms,
                    price: rounded,
                });
            }
        }
    }

    Some(DataPoint {
        time_ms,
        price: raw_price,
    })
}
