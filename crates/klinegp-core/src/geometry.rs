//! 基础几何类型：scene-local 逻辑像素（px），原点在左上角、y 轴向下。

use serde::{Deserialize, Serialize};

/// 二维平面上的一个点，坐标单位为 scene-local 逻辑 px。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Point {
    /// 横坐标，逻辑 px（向右为正）。
    pub x: f64,
    /// 纵坐标，逻辑 px（向下为正）。
    pub y: f64,
}

/// 轴对齐矩形，坐标与尺寸单位均为 scene-local 逻辑 px。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    /// 左上角横坐标，逻辑 px。
    pub x: f64,
    /// 左上角纵坐标，逻辑 px。
    pub y: f64,
    /// 宽度，逻辑 px。
    pub width: f64,
    /// 高度，逻辑 px。
    pub height: f64,
}

impl Rect {
    /// 由左上角与尺寸构造矩形（逻辑 px），不做合法性检查。
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// 左边界横坐标（等于 `x`），逻辑 px。
    pub fn left(&self) -> f64 {
        self.x
    }

    /// 右边界横坐标（等于 `x + width`），逻辑 px。
    pub fn right(&self) -> f64 {
        self.x + self.width
    }

    /// 上边界纵坐标（等于 `y`），逻辑 px。
    pub fn top(&self) -> f64 {
        self.y
    }

    /// 下边界纵坐标（等于 `y + height`），逻辑 px。
    pub fn bottom(&self) -> f64 {
        self.y + self.height
    }

    /// `x/y/width/height` 全部有限且 `width > 0`、`height > 0` 时为真。
    pub fn is_valid(&self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.width.is_finite()
            && self.height.is_finite()
            && self.width > 0.0
            && self.height > 0.0
    }
}
