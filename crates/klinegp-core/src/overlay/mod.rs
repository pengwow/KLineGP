//! P6 Overlay 持久数据模型：时间（UTC 毫秒）+ 价格（原始单位）锚点、样式、校验与公共类型。
//!
//! 所有几何坐标为 scene-local 逻辑 px；索引只是由 `Series` 时间映射派生的投影值，
//! 不保存在 `Overlay` 中。

pub(crate) mod geometry;
mod hit;
pub mod snap;

use serde::{Deserialize, Serialize};
use smallvec::SmallVec;
use thiserror::Error;

pub use hit::{OverlayHit, OverlayPart, hit_test_overlay};
pub use snap::{SnapOptions, snap_point};

/// 选中手柄绘制半径，逻辑 px（手柄直径约 9px）。
pub const OVERLAY_HANDLE_RADIUS: f64 = 4.5;
/// 命中选中手柄的半径，逻辑 px。
pub const OVERLAY_HANDLE_HIT_RADIUS: f64 = 9.0;
/// 命中 Overlay 对象本体的容差，逻辑 px。
pub const OVERLAY_HIT_TOLERANCE: f64 = 6.0;
/// 吸附 OHLC / 价格步长 / 十字光标的默认屏幕距离容差，逻辑 px。
pub const OVERLAY_SNAP_TOLERANCE_PX: f64 = 8.0;
/// Fibonacci 百分比标签字号，逻辑 px。
pub const OVERLAY_LABEL_FONT_SIZE: f64 = 10.0;
/// 填充色 alpha（0..=255），与主题调色板 RGB 组合使用。
pub const OVERLAY_FILL_ALPHA: u8 = 0x33;
/// Overlay 线宽下限，逻辑 px。
pub const OVERLAY_MIN_LINE_WIDTH: f64 = 0.5;
/// Overlay 线宽上限，逻辑 px。
pub const OVERLAY_MAX_LINE_WIDTH: f64 = 8.0;
/// `OverlayStyle::default` 的线宽，逻辑 px。
pub const OVERLAY_DEFAULT_LINE_WIDTH: f64 = 1.5;

/// Fibonacci 扩展位（anchor0 价格对应 0，anchor1 对应 1）。
pub const FIBONACCI_EXTENSION_LEVELS: [f64; 6] = [0.0, 0.618, 1.0, 1.272, 1.618, 2.618];
/// 经典斐波那契回撤位（anchor0 价格对应 0，anchor1 对应 1）。
pub const FIB_RETRACEMENT_LEVELS: [f64; 7] = [0.0, 0.236, 0.382, 0.5, 0.618, 0.786, 1.0];

/// 画线锚点的持久坐标：连续时间（UTC 毫秒）与原始价格单位。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DataPoint {
    /// 连续时间，UTC 毫秒（允许小数，非有限值非法）。
    pub time_ms: f64,
    /// 原始价格单位的数值（非有限值非法）。
    pub price: f64,
}

impl DataPoint {
    /// 两个坐标是否均为有限值。
    pub fn is_finite(self) -> bool {
        self.time_ms.is_finite() && self.price.is_finite()
    }
}

/// Overlay 的稳定标识；允许任意 u32，新分配从 1 起。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct OverlayId(pub u32);

/// 七种内置 Overlay 工具。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum OverlayKind {
    /// 两锚点趋势线段。
    TrendLine,
    /// 从 anchor0 经 anchor1 延伸的射线。
    Ray,
    /// 以单锚点价格横跨主图的水平线。
    HorizontalLine,
    /// 以单锚点时间纵贯主图的垂直线。
    VerticalLine,
    /// 两锚点围成的轴对齐矩形。
    Rect,
    /// 斐波那契扩展位（0、0.618、1、1.272、1.618、2.618）。
    Fibonacci,
    /// 斐波那契经典回撤（0、0.236、0.382、0.5、0.618、0.786、1）。
    FibRetracement,
}

impl OverlayKind {
    /// 全部七种工具，顺序与计划一致。
    pub const ALL: [Self; 7] = [
        Self::TrendLine,
        Self::Ray,
        Self::HorizontalLine,
        Self::VerticalLine,
        Self::Rect,
        Self::Fibonacci,
        Self::FibRetracement,
    ];

    /// 该工具所需的锚点数量：水平/垂直线为 1，其余为 2。
    pub fn anchor_count(self) -> usize {
        match self {
            Self::HorizontalLine | Self::VerticalLine => 1,
            _ => 2,
        }
    }

    /// 时间是否为离散工具：水平/垂直线为 true（时间吸附最近 bar 中心）。
    pub fn is_discrete_time(self) -> bool {
        matches!(self, Self::HorizontalLine | Self::VerticalLine)
    }
}

/// 返回该 Fibonacci 类工具的固定水平位；非 Fibonacci 工具返回空切片。
pub fn fib_levels(kind: OverlayKind) -> &'static [f64] {
    match kind {
        OverlayKind::Fibonacci => &FIBONACCI_EXTENSION_LEVELS,
        OverlayKind::FibRetracement => &FIB_RETRACEMENT_LEVELS,
        _ => &[],
    }
}

/// Overlay 线型，线宽与虚线长度均使用逻辑 px。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum OverlayLineStyle {
    /// 实线。
    Solid,
    /// 虚线。
    Dashed,
}

/// Overlay 外观样式；颜色由 `color_index` 索引主题的 8 色 `series_palette`。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct OverlayStyle {
    /// 主题 `Theme::series_palette` 下标，必须小于 8。
    pub color_index: u8,
    /// 线宽，逻辑 px；必须有限且在 `[0.5, 8.0]` 内。
    pub line_width: f64,
    /// 实线或虚线。
    pub line_style: OverlayLineStyle,
    /// 是否为 Rect/Fibonacci 填充内部区域。
    pub fill: bool,
    /// 是否显示 Fibonacci 百分比标签。
    pub show_labels: bool,
}

impl Default for OverlayStyle {
    fn default() -> Self {
        Self {
            color_index: 0,
            line_width: OVERLAY_DEFAULT_LINE_WIDTH,
            line_style: OverlayLineStyle::Solid,
            fill: true,
            show_labels: true,
        }
    }
}

impl OverlayStyle {
    /// 校验颜色下标与线宽；失败返回 `OverlayError` 且不修改样式。
    pub fn validate(&self) -> Result<(), OverlayError> {
        if self.color_index >= 8 {
            return Err(OverlayError::InvalidColorIndex {
                color_index: self.color_index,
            });
        }
        if !self.line_width.is_finite()
            || !(OVERLAY_MIN_LINE_WIDTH..=OVERLAY_MAX_LINE_WIDTH).contains(&self.line_width)
        {
            return Err(OverlayError::InvalidLineWidth {
                line_width: self.line_width,
            });
        }
        Ok(())
    }
}

/// 一条持久化 Overlay；只保存时间/价格锚点，不保存屏幕坐标或 bar index。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Overlay {
    /// 稳定标识。
    pub id: OverlayId,
    /// 工具种类（决定锚点数量与几何）。
    pub kind: OverlayKind,
    /// 数据坐标锚点；数量必须等于 `kind.anchor_count()`。
    pub anchors: SmallVec<[DataPoint; 2]>,
    /// 外观样式。
    pub style: OverlayStyle,
    /// 锁定后不可拖拽/修改/删除，但仍可选择以及命中本体。
    pub locked: bool,
    /// 是否绘制；不可见对象不绘制也不参与命中。
    pub visible: bool,
}

impl Overlay {
    /// 用标识、种类和锚点创建 Overlay（默认样式、未锁定、可见）。
    ///
    /// 校验锚点数量、每个锚点的 `time_ms`/`price` 有限性以及样式；失败不产生对象。
    pub fn new(
        id: OverlayId,
        kind: OverlayKind,
        anchors: impl IntoIterator<Item = DataPoint>,
    ) -> Result<Self, OverlayError> {
        let overlay = Self {
            id,
            kind,
            anchors: anchors.into_iter().collect(),
            style: OverlayStyle::default(),
            locked: false,
            visible: true,
        };
        overlay.validate()?;
        Ok(overlay)
    }

    /// 完整校验锚点数量、锚点有限性和样式；可重复调用且不修改状态。
    pub fn validate(&self) -> Result<(), OverlayError> {
        let expected = self.kind.anchor_count();
        let got = self.anchors.len();
        if got != expected {
            return Err(OverlayError::WrongAnchorCount {
                kind: self.kind,
                expected,
                got,
            });
        }
        for (index, anchor) in self.anchors.iter().enumerate() {
            if !anchor.time_ms.is_finite() {
                return Err(OverlayError::NonFiniteAnchor {
                    index,
                    field: "time_ms",
                });
            }
            if !anchor.price.is_finite() {
                return Err(OverlayError::NonFiniteAnchor {
                    index,
                    field: "price",
                });
            }
        }
        self.style.validate()
    }
}

/// Overlay 创建与校验失败原因。
#[derive(Clone, Debug, PartialEq, Error)]
pub enum OverlayError {
    /// 锚点数量与工具要求不符。
    #[error("overlay {kind:?} requires {expected} anchor(s), got {got}")]
    WrongAnchorCount {
        /// 工具种类。
        kind: OverlayKind,
        /// 该工具需要的锚点数量。
        expected: usize,
        /// 实际提供的锚点数量。
        got: usize,
    },
    /// 指定下标的锚点坐标不是有限值。
    #[error("overlay anchor at index {index} has non-finite {field}")]
    NonFiniteAnchor {
        /// 锚点的 0 基下标。
        index: usize,
        /// 非有限字段名：`time_ms` 或 `price`。
        field: &'static str,
    },
    /// 调色板颜色下标越界（必须小于 8）。
    #[error("overlay color_index {color_index} must be less than 8")]
    InvalidColorIndex {
        /// 非法的调色板下标。
        color_index: u8,
    },
    /// 线宽不是 `[0.5, 8.0]` 内的有限值。
    #[error("overlay line width {line_width} must be finite and within [0.5, 8.0]")]
    InvalidLineWidth {
        /// 被拒绝的线宽（逻辑 px）。
        line_width: f64,
    },
    /// `overlays` 中重复出现同一 `OverlayId`。
    #[error("duplicate overlay id {} at index {index}", id.0)]
    DuplicateId {
        /// 重复出现时在数组中的 0 基下标。
        index: usize,
        /// 重复的标识。
        id: OverlayId,
    },
    /// 可用 `OverlayId` 已耗尽（当前最大 id 为 `u32::MAX`）。
    #[error("overlay id space is exhausted")]
    IdExhausted,
}

/// 校验一批 Overlay：逐个 `validate`，并要求 `OverlayId` 唯一。
///
/// 遇到第一个错误返回；失败不修改任何输入。重复 ID 在较后出现的下标处报告。
pub fn validate_overlays(overlays: &[Overlay]) -> Result<(), OverlayError> {
    for (index, overlay) in overlays.iter().enumerate() {
        overlay.validate()?;
        if overlays[..index]
            .iter()
            .any(|earlier| earlier.id == overlay.id)
        {
            return Err(OverlayError::DuplicateId {
                index,
                id: overlay.id,
            });
        }
    }
    Ok(())
}

/// 按当前最大 ID 计算下一个 ID：空列表从 1 起，最大值为 `u32::MAX` 时返回 `None`。
pub fn next_overlay_id(overlays: &[Overlay]) -> Option<OverlayId> {
    let mut maximum: Option<u32> = None;
    for overlay in overlays {
        maximum = Some(match maximum {
            Some(current) => current.max(overlay.id.0),
            None => overlay.id.0,
        });
    }
    match maximum {
        None => Some(OverlayId(1)),
        Some(u32::MAX) => None,
        Some(maximum) => Some(OverlayId(maximum + 1)),
    }
}
