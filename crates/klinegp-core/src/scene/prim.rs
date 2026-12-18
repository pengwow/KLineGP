//! 场景图元与场景容器类型（坐标均为 scene-local 逻辑 px）。

use serde::{Deserialize, Serialize};
use smallvec::SmallVec;
use smol_str::SmolStr;

use super::layer::{ClipId, Layer};
use crate::geometry::{Point, Rect};
use crate::theme::Color;

/// 虚线样式，`on` / `off` 单位为逻辑 px。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dash {
    /// 实线段长度，逻辑 px。
    pub on: f64,
    /// 空白段长度，逻辑 px。
    pub off: f64,
}

/// 文本水平对齐方式。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextAlign {
    /// 左对齐。
    Left,
    /// 居中。
    Center,
    /// 右对齐。
    Right,
}

/// 文本垂直基线位置。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextBaseline {
    /// 顶部对齐。
    Top,
    /// 中线对齐。
    Middle,
    /// 底部对齐。
    Bottom,
}

/// 一个绘制图元；几何量使用 scene-local 逻辑 px，颜色为 sRGB 直通 alpha。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Prim {
    /// 轴对齐矩形（可带圆角）。
    Quad {
        /// 矩形位置与尺寸，逻辑 px。
        rect: Rect,
        /// 填充颜色。
        color: Color,
        /// 圆角半径，逻辑 px。
        corner_radius: f64,
    },
    /// 线段。
    Line {
        /// 起点（scene-local 逻辑 px）。
        from: Point,
        /// 终点（scene-local 逻辑 px）。
        to: Point,
        /// 线宽，逻辑 px。
        width: f64,
        /// 线颜色。
        color: Color,
        /// 可选虚线样式（`on` / `off` 逻辑 px）。
        dash: Option<Dash>,
    },
    /// 折线（可闭合、可填充）。
    Polyline {
        /// 顶点序列（scene-local 逻辑 px）。
        points: SmallVec<[Point; 8]>,
        /// 线宽，逻辑 px。
        width: f64,
        /// 线颜色。
        color: Color,
        /// 是否闭合首尾。
        closed: bool,
        /// 可选填充颜色。
        fill: Option<Color>,
    },
    /// 单行文本。
    Text {
        /// 文本锚点位置（scene-local 逻辑 px）。
        pos: Point,
        /// 文本内容（不得含换行）。
        text: SmolStr,
        /// 字号，逻辑 px。
        size: f64,
        /// 文本颜色。
        color: Color,
        /// 水平对齐方式。
        align: TextAlign,
        /// 垂直基线位置。
        baseline: TextBaseline,
    },
}

impl Prim {
    /// 同一层内的类型排序权重：Quad=0, Line=1, Polyline=2, Text=3。
    pub(crate) fn kind_rank(&self) -> u8 {
        match self {
            Self::Quad { .. } => 0,
            Self::Line { .. } => 1,
            Self::Polyline { .. } => 2,
            Self::Text { .. } => 3,
        }
    }
}

/// 带图层与可选裁剪引用的场景图元。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScenePrim {
    /// 所在图层（决定跨层 z 序）。
    pub layer: Layer,
    /// 可选裁剪矩形引用。
    pub clip: Option<ClipId>,
    /// 实际绘制图元。
    pub prim: Prim,
}

/// 稳定排序后的场景：裁剪矩形表 + 图元列表。
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    /// 场景使用的裁剪矩形（scene-local 逻辑 px）；`ClipId(0)` 对应 `clips[0]`。
    pub clips: Vec<Rect>,
    /// 已按 `(layer, kind_rank)` 稳定排序的图元。
    pub prims: Vec<ScenePrim>,
}

impl Scene {
    /// 按 `ClipId` 取裁剪矩形（scene-local 逻辑 px）；越界返回 `None`。
    pub fn clip_rect(&self, id: ClipId) -> Option<Rect> {
        self.clips.get(id.0 as usize).copied()
    }
}
