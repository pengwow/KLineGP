//! 价格轴：线性 / 对数 / 百分比模式与价格-y 双向换算。

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::geometry::Rect;

/// 价格轴模式。Percent 的位置映射与 Linear 相同，`reference_price` 只用于标签/换算。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PriceScaleMode {
    /// 原始价格线性映射。
    Linear,
    /// 对价格取自然对数后线性映射。
    Log,
    /// 位置映射同线性；`reference_price` 为首可见收盘价，仅用于百分比标签。
    Percent,
}

/// 价格轴范围与 padding，价格单位为原始数值单位，padding 为 plot 高度占比。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PriceScale {
    /// 价格轴模式。
    pub mode: PriceScaleMode,
    /// 原始价格域下界（不含视觉 padding）。
    pub min: f64,
    /// 原始价格域上界（不含视觉 padding）。
    pub max: f64,
    /// 顶部 padding 占 plot 高度的比例。
    pub top_pad_ratio: f64,
    /// 底部 padding 占 plot 高度的比例。
    pub bottom_pad_ratio: f64,
    /// 仅 Percent 使用：基期价格（首可见 bar 的 close）；其它模式为 `None`。
    pub reference_price: Option<f64>,
    /// 是否反转价格方向（true 时高价在 plot 下方、低价在上方）；默认 false。
    #[serde(default)]
    pub reverse: bool,
}

/// `PriceScale::validate` 的失败原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum ScaleError {
    /// `min` / `max` / padding 中存在非有限值。
    #[error("price scale contains a non-finite value")]
    NonFinite,
    /// `min >= max`。
    #[error("price scale range requires min < max")]
    InvalidRange,
    /// padding 为负、非有限或 `top + bottom >= 1`。
    #[error("price scale padding must be finite, non-negative and sum below 1")]
    InvalidPadding,
    /// Log 模式下 `min <= 0`。
    #[error("log price scale requires min > 0")]
    NonPositiveLogRange,
    /// Percent 模式下 `reference_price` 缺失或不是有限正数。
    #[error("percent price scale requires a finite positive reference price")]
    InvalidPercentReference,
}

impl PriceScale {
    /// 校验价格轴不变量：`min/max` 有限且 `min < max`；pads 有限非负且 sum < 1；
    /// Log 要求 `min > 0`；Percent 要求 `reference_price` 为有限正数。
    pub fn validate(&self) -> Result<(), ScaleError> {
        if !self.min.is_finite()
            || !self.max.is_finite()
            || !self.top_pad_ratio.is_finite()
            || !self.bottom_pad_ratio.is_finite()
        {
            return Err(ScaleError::NonFinite);
        }
        if self.min >= self.max {
            return Err(ScaleError::InvalidRange);
        }
        if self.top_pad_ratio < 0.0
            || self.bottom_pad_ratio < 0.0
            || self.top_pad_ratio + self.bottom_pad_ratio >= 1.0
        {
            return Err(ScaleError::InvalidPadding);
        }
        if self.mode == PriceScaleMode::Log && self.min <= 0.0 {
            return Err(ScaleError::NonPositiveLogRange);
        }
        if self.mode == PriceScaleMode::Percent
            && !matches!(self.reference_price, Some(reference) if reference.is_finite() && reference > 0.0)
        {
            return Err(ScaleError::InvalidPercentReference);
        }
        Ok(())
    }
}

/// 计算 `inner_top`、`inner_bottom` 与内部高度 `H`（均为逻辑 px）。
fn inner_bounds(scale: &PriceScale, plot: Rect) -> Option<(f64, f64)> {
    let inner_top = plot.top() + scale.top_pad_ratio * plot.height;
    let inner_bottom = plot.bottom() - scale.bottom_pad_ratio * plot.height;
    let height = inner_bottom - inner_top;
    if inner_top.is_finite() && inner_bottom.is_finite() && height.is_finite() && height > 0.0 {
        Some((inner_top, height))
    } else {
        None
    }
}

/// 把价格映射到 y 坐标（scene-local 逻辑 px）；非法 scale/price/plot 返回 `f64::NAN`。
///
/// Linear/Percent 对原始价格线性映射，Log 对 `ln(price)` 线性映射；默认价格高对应 y 小，
/// `scale.reverse = true` 时翻转为价格高对应 y 大。
pub fn price_to_y(scale: &PriceScale, price: f64, plot: Rect) -> f64 {
    if scale.validate().is_err() || !plot.is_valid() || !price.is_finite() {
        return f64::NAN;
    }
    let Some((inner_top, height)) = inner_bounds(scale, plot) else {
        return f64::NAN;
    };
    let t = match scale.mode {
        PriceScaleMode::Linear | PriceScaleMode::Percent => {
            (scale.max - price) / (scale.max - scale.min)
        }
        PriceScaleMode::Log => {
            if price <= 0.0 {
                return f64::NAN;
            }
            (scale.max.ln() - price.ln()) / (scale.max.ln() - scale.min.ln())
        }
    };
    let t = if scale.reverse { 1.0 - t } else { t };
    let y = inner_top + t * height;
    if y.is_finite() { y } else { f64::NAN }
}

/// 预校验价格轴与绘图区后的价格→y 映射器。
///
/// 同一帧内大量价格换算共享不变量；与 [`price_to_y`] 使用完全相同的公式与运算顺序，
/// 仅在映射前一次性完成校验和 padding 边界计算，逐点仍保持非有限结果退化为 NaN。
pub(crate) struct PriceMapper {
    mode: PriceScaleMode,
    min: f64,
    max: f64,
    ln_min: f64,
    ln_max: f64,
    inner_top: f64,
    height: f64,
    reverse: bool,
}

impl PriceMapper {
    /// 构造映射器；非法 scale/plot 返回 `None`（等价于逐点映射得到 NaN）。
    pub(crate) fn new(scale: &PriceScale, plot: Rect) -> Option<Self> {
        if scale.validate().is_err() || !plot.is_valid() {
            return None;
        }
        let (inner_top, height) = inner_bounds(scale, plot)?;
        Some(Self {
            mode: scale.mode,
            min: scale.min,
            max: scale.max,
            ln_min: if scale.mode == PriceScaleMode::Log {
                scale.min.ln()
            } else {
                0.0
            },
            ln_max: if scale.mode == PriceScaleMode::Log {
                scale.max.ln()
            } else {
                0.0
            },
            inner_top,
            height,
            reverse: scale.reverse,
        })
    }

    /// 与 [`price_to_y`] 逐点等价的映射。
    pub(crate) fn y(&self, price: f64) -> f64 {
        if !price.is_finite() {
            return f64::NAN;
        }
        let t = match self.mode {
            PriceScaleMode::Linear | PriceScaleMode::Percent => {
                (self.max - price) / (self.max - self.min)
            }
            PriceScaleMode::Log => {
                if price <= 0.0 {
                    return f64::NAN;
                }
                (self.ln_max - price.ln()) / (self.ln_max - self.ln_min)
            }
        };
        let t = if self.reverse { 1.0 - t } else { t };
        let y = self.inner_top + t * self.height;
        if y.is_finite() { y } else { f64::NAN }
    }
}

/// 把 y 坐标（scene-local 逻辑 px）反解为价格；非法 scale/y/plot 返回 `f64::NAN`。
///
/// 与 `price_to_y` 互逆；padding 区（y 位于 inner 之外、仍在 plot 内）线性外推。
pub fn y_to_price(scale: &PriceScale, y: f64, plot: Rect) -> f64 {
    if scale.validate().is_err() || !plot.is_valid() || !y.is_finite() {
        return f64::NAN;
    }
    let Some((inner_top, height)) = inner_bounds(scale, plot) else {
        return f64::NAN;
    };
    let t = (y - inner_top) / height;
    if !t.is_finite() {
        return f64::NAN;
    }
    let t = if scale.reverse { 1.0 - t } else { t };
    let price = match scale.mode {
        PriceScaleMode::Linear | PriceScaleMode::Percent => scale.max - t * (scale.max - scale.min),
        PriceScaleMode::Log => {
            let ln_max = scale.max.ln();
            let ln_min = scale.min.ln();
            (ln_max - t * (ln_max - ln_min)).exp()
        }
    };
    if price.is_finite() { price } else { f64::NAN }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scale(mode: PriceScaleMode, min: f64, max: f64) -> PriceScale {
        PriceScale {
            reverse: false,
            mode,
            min,
            max,
            top_pad_ratio: 0.08,
            bottom_pad_ratio: 0.12,
            reference_price: Some(100.0),
        }
    }

    fn reversed(scale: PriceScale) -> PriceScale {
        PriceScale {
            reverse: !scale.reverse,
            ..scale
        }
    }

    #[test]
    fn price_mapper_matches_price_to_y_bit_for_bit() {
        let plots = [
            Rect::new(0.0, 0.0, 640.0, 360.0),
            Rect::new(1.25, 2.5, 638.75, 355.25),
            Rect::new(-10.0, 5.0, 400.0, 100.0),
        ];
        let scales = [
            scale(PriceScaleMode::Linear, 10.0, 20.0),
            scale(PriceScaleMode::Linear, -1e308, 1e308),
            scale(PriceScaleMode::Percent, 80.0, 140.0),
            scale(PriceScaleMode::Log, 0.5, 200.0),
            scale(PriceScaleMode::Log, 5e-324, 1.0),
            reversed(scale(PriceScaleMode::Linear, 10.0, 20.0)),
            reversed(scale(PriceScaleMode::Linear, -1e308, 1e308)),
            reversed(scale(PriceScaleMode::Percent, 80.0, 140.0)),
            reversed(scale(PriceScaleMode::Log, 0.5, 200.0)),
            reversed(scale(PriceScaleMode::Log, 5e-324, 1.0)),
        ];
        let prices = [
            f64::NEG_INFINITY,
            -1e308,
            -1.0,
            0.0,
            5e-324,
            0.5,
            10.0,
            15.0,
            20.0,
            100.0,
            1e308,
            f64::INFINITY,
            f64::NAN,
        ];
        for plot in plots {
            for scale in scales {
                let mapper = PriceMapper::new(&scale, plot).expect("valid scale and plot");
                for price in prices {
                    let expected = price_to_y(&scale, price, plot);
                    let actual = mapper.y(price);
                    assert_eq!(
                        actual.to_bits(),
                        expected.to_bits(),
                        "scale={scale:?} plot={plot:?} price={price}"
                    );
                }
            }
        }
    }

    #[test]
    fn price_mapper_rejects_invalid_scale_or_plot() {
        let plot = Rect::new(0.0, 0.0, 640.0, 360.0);
        let valid = scale(PriceScaleMode::Linear, 0.0, 10.0);
        let invalid_scales = [
            PriceScale {
                min: f64::NAN,
                ..valid
            },
            PriceScale {
                min: 10.0,
                max: 10.0,
                ..valid
            },
            PriceScale {
                top_pad_ratio: -0.1,
                ..valid
            },
            PriceScale {
                top_pad_ratio: 0.6,
                bottom_pad_ratio: 0.4,
                ..valid
            },
            PriceScale {
                mode: PriceScaleMode::Log,
                min: 0.0,
                ..valid
            },
            PriceScale {
                mode: PriceScaleMode::Percent,
                reference_price: Some(0.0),
                ..valid
            },
            PriceScale {
                mode: PriceScaleMode::Percent,
                reference_price: None,
                ..valid
            },
        ];
        for scale in invalid_scales {
            assert!(PriceMapper::new(&scale, plot).is_none());
            assert!(price_to_y(&scale, 5.0, plot).is_nan());
        }
        let invalid_plots = [
            Rect::new(0.0, 0.0, 0.0, 360.0),
            Rect::new(0.0, 0.0, 640.0, -1.0),
            Rect::new(0.0, 0.0, f64::NAN, 360.0),
            Rect::new(0.0, 0.0, f64::INFINITY, 360.0),
        ];
        for plot in invalid_plots {
            assert!(PriceMapper::new(&valid, plot).is_none());
            assert!(price_to_y(&valid, 5.0, plot).is_nan());
        }
    }
}
