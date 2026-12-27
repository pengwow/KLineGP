//! 场景层级与裁剪 id。

use serde::{Deserialize, Serialize};

/// 场景图层，声明顺序即 z 序（前者在下）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[non_exhaustive]
pub enum Layer {
    /// 背景。
    Background,
    /// 网格。
    Grid,
    /// 价格系列（蜡烛、指标线）。
    Series,
    /// 坐标轴。
    Axis,
    /// 画线 overlay。
    Overlay,
    /// 图表事件标记气泡（位于 Overlay 之上、十字光标之下）；引线在 `Overlay`，详情卡在 `Tooltip`。
    Marker,
    /// 十字光标。
    Crosshair,
    /// tooltip。
    Tooltip,
    /// 指标图例文本（位于最上层）。
    Legend,
    /// 加载状态提示（位于最上层）。
    Status,
}

/// 场景裁剪矩形 id，对应 `Scene::clips[id.0 as usize]`。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ClipId(pub u32);
