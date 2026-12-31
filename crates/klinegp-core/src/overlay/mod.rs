//! P6 Overlay 持久数据模型：时间（UTC 毫秒）+ 价格（原始单位）锚点、样式、校验与公共类型。
//!
//! 所有几何坐标为 scene-local 逻辑 px；索引只是由 `Series` 时间映射派生的投影值，
//! 不保存在 `Overlay` 中。

pub mod clipboard;
pub(crate) mod geometry;
mod hit;
pub(crate) mod selection;
pub mod snap;
pub(crate) mod text;

use serde::{Deserialize, Serialize};
use smallvec::SmallVec;
use thiserror::Error;

use crate::data::Series;
use crate::geometry::{Point, Rect};
use crate::scale::{PriceScale, Viewport};
use crate::theme::{Color, Theme};

pub use clipboard::{
    OVERLAY_CLIPBOARD_FORMAT_VERSION, OverlayClipboard, OverlayClipboardError, allocate_overlay_ids,
};
pub use hit::{OverlayHit, OverlayPart, hit_test_overlay};
pub use selection::select_overlays_in_rect;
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
/// 自由画笔允许的最大锚点数；超过时 `Overlay::validate` 拒绝，避免无限增长。
pub const OVERLAY_BRUSH_MAX_ANCHORS: usize = 1024;
/// 文本标注/标签的字号，逻辑 px。
pub const OVERLAY_TEXT_FONT_SIZE: f64 = 12.0;
/// 文本标注/标签允许的最大字符数（Unicode 标量计数，不含首尾空白裁剪）。
pub const OVERLAY_TEXT_MAX_CHARS: usize = 160;

/// Fibonacci 扩展位（anchor0 价格对应 0，anchor1 对应 1）。
pub const FIBONACCI_EXTENSION_LEVELS: [f64; 6] = [0.0, 0.618, 1.0, 1.272, 1.618, 2.618];
/// 经典斐波那契回撤位（anchor0 价格对应 0，anchor1 对应 1）。
pub const FIB_RETRACEMENT_LEVELS: [f64; 7] = [0.0, 0.236, 0.382, 0.5, 0.618, 0.786, 1.0];

/// 画线锚点的持久坐标：连续时间（UTC 毫秒）与原始价格单位。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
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

/// 内置 Overlay 工具：旧七种 + 首批固定锚点图形（水平/垂直射线与线段、直线、价格线）
/// + 第二批三锚点平行族（平行通道、平行直线）+ 可变锚点的自由画笔
/// + 单锚点文本类（文本标注、标签）。
///
/// 水平/垂直族的方向与锚点语义（与通用画线工具惯例一致）：
/// - `HorizontalRay` / `VerticalRay`：两锚点；首锚点为起点，第二锚点只决定方向
///   （水平射线：第二锚点在右或与首锚点重合则向右，否则向左；垂直射线：第二锚点
///   在下或与首锚点重合则向下，否则向上）。
/// - `HorizontalSegment` / `VerticalSegment`：两锚点；水平线段沿用首锚点价格、
///   两端时间为两锚点时间，垂直线段沿用首锚点时间、两端价格为两锚点价格。
/// - `StraightLine`：两锚点确定的直线双向无限延伸并裁剪到主图 plot。
/// - `PriceLine`：单锚点水平线横跨主图，并在右侧价格轴显示格式化价格标签。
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
    /// 两锚点水平射线：首锚点起，第二锚点决定向左/右方向。
    HorizontalRay,
    /// 两锚点水平线段：价格取首锚点，横向跨两锚点时间。
    HorizontalSegment,
    /// 两锚点垂直射线：首锚点起，第二锚点决定向上/下方向。
    VerticalRay,
    /// 两锚点垂直线段：时间取首锚点，纵向跨两锚点价格。
    VerticalSegment,
    /// 两锚点直线：双向无限延伸并裁剪到主图。
    StraightLine,
    /// 单锚点价格线：横跨主图并在价格轴显示数值标签。
    PriceLine,
    /// 三锚点平行通道：前两锚点确定基线，第三锚点确定同方向的平行线；
    /// 两线之间的带状区域可在 `fill = true` 时填充。
    ParallelChannel,
    /// 三锚点平行直线：前两锚点确定第一条无限直线，第三锚点确定同方向的第二条无限直线。
    ParallelStraightLine,
    /// 自由画笔：按顺序连接的可变锚点折线（至少 1 个、最多 `OVERLAY_BRUSH_MAX_ANCHORS` 个），
    /// 通常由按住拖动采样生成；整条笔画可整体平移，但不提供逐点手柄。
    Brush,
    /// 单锚点文本标注：在锚点画小圆点、引线与无背景文本，文本由 `Overlay::text` 保存。
    SimpleAnnotation,
    /// 单锚点标签：在锚点画小圆点、引线与主题底色/调色板填充的圆角标签，文本由 `Overlay::text` 保存。
    SimpleTag,
}

impl OverlayKind {
    /// 全部工具：旧七种在前（顺序与 P6 一致），随后是首批固定锚点六种、第二批平行族两种、
    /// 画笔与两种文本类。
    pub const ALL: [Self; 18] = [
        Self::TrendLine,
        Self::Ray,
        Self::HorizontalLine,
        Self::VerticalLine,
        Self::Rect,
        Self::Fibonacci,
        Self::FibRetracement,
        Self::HorizontalRay,
        Self::HorizontalSegment,
        Self::VerticalRay,
        Self::VerticalSegment,
        Self::StraightLine,
        Self::PriceLine,
        Self::ParallelChannel,
        Self::ParallelStraightLine,
        Self::Brush,
        Self::SimpleAnnotation,
        Self::SimpleTag,
    ];

    /// 固定工具所需的锚点数量；自由画笔返回最小锚点数 1，实际可持有更多锚点。
    /// 对画笔请结合 [`Self::is_freehand`] 与 `OVERLAY_BRUSH_MAX_ANCHORS` 解读。
    pub fn anchor_count(self) -> usize {
        match self {
            Self::HorizontalLine
            | Self::VerticalLine
            | Self::PriceLine
            | Self::Brush
            | Self::SimpleAnnotation
            | Self::SimpleTag => 1,
            Self::ParallelChannel | Self::ParallelStraightLine => 3,
            _ => 2,
        }
    }

    /// 是否为可变锚点数的自由画笔。
    pub const fn is_freehand(self) -> bool {
        matches!(self, Self::Brush)
    }

    /// 是否需要并显示 `Overlay::text`（文本标注与标签）。
    pub const fn is_textual(self) -> bool {
        matches!(self, Self::SimpleAnnotation | Self::SimpleTag)
    }

    /// 是否使用 `OverlayStyle::fill` 绘制内部填充。
    ///
    /// 仅矩形、两种 Fibonacci 与平行通道使用该字段；画笔、文本类及其他线工具忽略。
    pub const fn supports_fill(self) -> bool {
        matches!(
            self,
            Self::Rect | Self::Fibonacci | Self::FibRetracement | Self::ParallelChannel
        )
    }

    /// 是否使用 `OverlayStyle::show_labels` 绘制 Fibonacci 百分比标签。
    ///
    /// 仅两种 Fibonacci 使用该字段；其他工具忽略。
    pub const fn supports_percentage_labels(self) -> bool {
        matches!(self, Self::Fibonacci | Self::FibRetracement)
    }

    /// 时间是否为离散工具：所有水平/垂直对齐的固定工具（含价格线）为 true，
    /// 时间吸附最近 bar 中心；斜向的 `StraightLine` 等为 false（连续时间映射）。
    pub fn is_discrete_time(self) -> bool {
        matches!(
            self,
            Self::HorizontalLine
                | Self::VerticalLine
                | Self::HorizontalRay
                | Self::HorizontalSegment
                | Self::VerticalRay
                | Self::VerticalSegment
                | Self::PriceLine
        )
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

/// Overlay 线型，线宽与短划长度均使用逻辑 px。
///
/// 本枚举为 `#[non_exhaustive]`，后续版本可能增加新线型；crate 外部 `match` 时必须带 `_` 分支。
/// 序列化为 snake_case（`"solid"` / `"dashed"` / `"dotted"`）；反序列化额外兼容 PascalCase
/// 字符串 `"Solid"` / `"Dashed"` / `"Dotted"`（前两者来自 v1，后者保持别名对称）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum OverlayLineStyle {
    /// 实线。
    #[serde(alias = "Solid")]
    Solid,
    /// 虚线（6 on / 4 off）。
    #[serde(alias = "Dashed")]
    Dashed,
    /// 点线（1.5 on / 3 off）。
    #[serde(alias = "Dotted")]
    Dotted,
}

/// Overlay 颜色来源：主题调色板下标或自定义 RGBA。
///
/// 序列化形态为 `{"palette":3}` 或 `{"custom":{"r":..,"g":..,"b":..,"a":..}}`。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OverlayColor {
    /// 主题 `Theme::series_palette` 下标，合法范围为 `0..8`。
    Palette(u8),
    /// 自定义 sRGB 颜色（直通 alpha），渲染时原样使用、不随主题变化。
    Custom(Color),
}

impl OverlayColor {
    /// 校验调色板下标是否小于 8；`Custom` 的 RGBA 各通道为 `u8` 天然合法。
    pub fn validate(&self) -> Result<(), OverlayError> {
        match self {
            OverlayColor::Palette(index) if *index < 8 => Ok(()),
            OverlayColor::Palette(index) => Err(OverlayError::InvalidColorIndex {
                color_index: *index,
            }),
            OverlayColor::Custom(_) => Ok(()),
        }
    }

    /// 解析为实际绘制颜色：`Palette` 按 `index % 8` 取 `theme.series_palette`，
    /// 取模兜底确保未先调用 `validate` 的调用方也不会越界 panic；`Custom` 原样返回。
    pub fn resolve(self, theme: &Theme) -> Color {
        match self {
            OverlayColor::Palette(index) => theme.series_palette[usize::from(index) % 8],
            OverlayColor::Custom(color) => color,
        }
    }
}

/// Overlay 外观样式；颜色由 `color` 指定（调色板下标或自定义 RGBA）。
///
/// 序列化仅输出 v2 形态（含 `"color"`）；反序列化兼容 v1 的 `"color_index"` 字段。
/// 自定义 `Deserialize` 为兼容 v1 `color_index` 面向 JSON 等自描述键值格式设计；不支持
/// bincode/postcard 等按位置编码的非自描述格式（这些格式下 `Wire` 多出的可选字段与派生
/// `Serialize` 字段数不同）。
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct OverlayStyle {
    /// 颜色（主题调色板下标 `0..8` 或自定义 RGBA）。
    pub color: OverlayColor,
    /// 线宽，逻辑 px；必须有限且在 `[0.5, 8.0]` 内。
    pub line_width: f64,
    /// 线型（实线、虚线或点线）。
    pub line_style: OverlayLineStyle,
    /// 是否为 Rect/Fibonacci/ParallelChannel 填充内部区域；画笔、文本类与其他工具忽略此项。
    pub fill: bool,
    /// 是否显示 Fibonacci 百分比标签。
    pub show_labels: bool,
}

impl Default for OverlayStyle {
    fn default() -> Self {
        Self {
            color: OverlayColor::Palette(0),
            line_width: OVERLAY_DEFAULT_LINE_WIDTH,
            line_style: OverlayLineStyle::Solid,
            fill: true,
            show_labels: true,
        }
    }
}

impl OverlayStyle {
    /// 先校验颜色（调色板下标），再校验线宽；失败返回 `OverlayError` 且不修改样式。
    pub fn validate(&self) -> Result<(), OverlayError> {
        self.color.validate()?;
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

/// 多选样式应用的补丁：仅覆盖显式给出的字段，`None` 保持各对象原值。
#[derive(Clone, Debug, PartialEq)]
pub struct OverlayStylePatch {
    /// 新颜色；`None` 不修改。
    pub color: Option<OverlayColor>,
    /// 新线宽；`None` 不修改。
    pub line_width: Option<f64>,
    /// 新线型；`None` 不修改。
    pub line_style: Option<OverlayLineStyle>,
    /// 是否填充内部区域；`None` 不修改。
    pub fill: Option<bool>,
    /// 是否显示 Fibonacci 标签；`None` 不修改。
    pub show_labels: Option<bool>,
}

impl OverlayStylePatch {
    /// 将补丁应用到给定样式，返回新的完整样式；未指定的字段保持原值。
    pub fn apply_to(&self, style: &OverlayStyle) -> OverlayStyle {
        OverlayStyle {
            color: self.color.unwrap_or(style.color),
            line_width: self.line_width.unwrap_or(style.line_width),
            line_style: self.line_style.unwrap_or(style.line_style),
            fill: self.fill.unwrap_or(style.fill),
            show_labels: self.show_labels.unwrap_or(style.show_labels),
        }
    }
}

impl<'de> Deserialize<'de> for OverlayStyle {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        // 内部 wire 结构，color 与旧字段 color_index 二选一兼容；两者同时存在时以新字段 color 为准。
        // 其余字段不带 serde(default)，与 v1 派生 Deserialize 的必填规则一致。
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Wire {
            color: Option<OverlayColor>,
            color_index: Option<u8>,
            line_width: f64,
            line_style: OverlayLineStyle,
            fill: bool,
            show_labels: bool,
        }

        let wire = Wire::deserialize(deserializer)?;
        let color = match (wire.color, wire.color_index) {
            (Some(color), _) => color,
            (None, Some(index)) => OverlayColor::Palette(index),
            (None, None) => return Err(serde::de::Error::missing_field("color")),
        };
        // 与 v1 保持一致：反序列化只做结构与字段存在性解析，不调用 validate()。
        // 语义校验由 Overlay::validate / Store 层执行，非法样式在持久化读取时仍归入 InvalidOverlay。
        Ok(Self {
            color,
            line_width: wire.line_width,
            line_style: wire.line_style,
            fill: wire.fill,
            show_labels: wire.show_labels,
        })
    }
}

/// hex 颜色解析失败原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum HexColorError {
    /// 不是 `#` 加 6 或 8 位 ASCII 十六进制数字。
    #[error("hex color must start with '#' followed by 6 or 8 hex digits")]
    InvalidFormat,
}

/// 解析 `#RRGGBB` 或 `#RRGGBBAA`（大小写均可，允许首尾空白）为 sRGB 颜色；6 位时 alpha 为 255。
pub fn parse_hex_color(input: &str) -> Result<Color, HexColorError> {
    let hex = input
        .trim()
        .strip_prefix('#')
        .ok_or(HexColorError::InvalidFormat)?;
    if (hex.len() != 6 && hex.len() != 8) || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(HexColorError::InvalidFormat);
    }
    // 已确认全部是 ASCII hex 字符，按字节下标切 2 字节切片不会跨 UTF-8 字符边界。
    let channel = |start: usize| {
        u8::from_str_radix(&hex[start..start + 2], 16).map_err(|_| HexColorError::InvalidFormat)
    };
    let r = channel(0)?;
    let g = channel(2)?;
    let b = channel(4)?;
    let a = if hex.len() == 8 { channel(6)? } else { 255 };
    Ok(Color { r, g, b, a })
}

/// 格式化为大写 `#RRGGBB`；忽略 alpha（用于颜色面板显示与输入框初始值），与 `parse_hex_color` 互逆到 alpha=255。
pub fn format_hex_color(color: Color) -> String {
    format!("#{:02X}{:02X}{:02X}", color.r, color.g, color.b)
}

/// 一条持久化 Overlay；只保存时间/价格锚点，不保存屏幕坐标或 bar index。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Overlay {
    /// 稳定标识。
    pub id: OverlayId,
    /// 工具种类（决定锚点数量与几何）。
    pub kind: OverlayKind,
    /// 数据坐标锚点；固定工具数量等于 `kind.anchor_count()`，画笔为 1..=1024 个可变点。
    pub anchors: SmallVec<[DataPoint; 2]>,
    /// 文本内容：`SimpleAnnotation`/`SimpleTag` 必须为非空单行且不超过
    /// `OVERLAY_TEXT_MAX_CHARS` 个字符的 Some；其他工具必须为 None。
    /// 缺省序列化省略 None，保持旧固定工具 JSON 不变。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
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
    /// 文本类使用占位文本 `"Text"`，可通过 [`Self::with_text`] 替换；其他工具 `text = None`。
    /// 校验锚点数量、每个锚点的 `time_ms`/`price` 有限性、文本规则以及样式；失败不产生对象。
    pub fn new(
        id: OverlayId,
        kind: OverlayKind,
        anchors: impl IntoIterator<Item = DataPoint>,
    ) -> Result<Self, OverlayError> {
        let overlay = Self {
            id,
            kind,
            anchors: anchors.into_iter().collect(),
            text: kind.is_textual().then(|| "Text".to_owned()),
            style: OverlayStyle::default(),
            locked: false,
            visible: true,
        };
        overlay.validate()?;
        Ok(overlay)
    }

    /// 设置文本内容并返回自身；合法性在 [`Self::validate`] 或存储时检查。
    /// 非文本类设置文本会被校验拒绝，文本类可用 `"Text"` 以外的宿主文案替换。
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// 返回把所有锚点按同一时间/价格位移平移后的副本；非有限位移、溢出或结果
    /// 校验失败返回 `None`，不修改自身。锁定/可见性由调用方决定（本方法不检查）。
    pub fn translate_anchors(&self, time_delta_ms: f64, price_delta: f64) -> Option<Self> {
        if !time_delta_ms.is_finite() || !price_delta.is_finite() {
            return None;
        }
        let mut next = self.clone();
        for anchor in &mut next.anchors {
            anchor.time_ms += time_delta_ms;
            anchor.price += price_delta;
            if !anchor.time_ms.is_finite() || !anchor.price.is_finite() {
                return None;
            }
        }
        next.validate().ok()?;
        Some(next)
    }

    /// 完整校验锚点数量、锚点有限性和样式；可重复调用且不修改状态。
    pub fn validate(&self) -> Result<(), OverlayError> {
        let expected = self.kind.anchor_count();
        let got = self.anchors.len();
        if self.kind.is_freehand() {
            if got < expected {
                return Err(OverlayError::WrongAnchorCount {
                    kind: self.kind,
                    expected,
                    got,
                });
            }
            if got > OVERLAY_BRUSH_MAX_ANCHORS {
                return Err(OverlayError::TooManyAnchors {
                    kind: self.kind,
                    maximum: OVERLAY_BRUSH_MAX_ANCHORS,
                    got,
                });
            }
        } else if got != expected {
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
        self.style.validate()?;
        if self.kind.is_textual() {
            let Some(text) = self.text.as_deref() else {
                return Err(OverlayError::InvalidText { kind: self.kind });
            };
            if text.trim().is_empty() || text.chars().any(char::is_control) {
                return Err(OverlayError::InvalidText { kind: self.kind });
            }
            let length = text.chars().count();
            if length > OVERLAY_TEXT_MAX_CHARS {
                return Err(OverlayError::TextTooLong {
                    kind: self.kind,
                    maximum: OVERLAY_TEXT_MAX_CHARS,
                    length,
                });
            }
        } else if self.text.is_some() {
            return Err(OverlayError::UnexpectedText { kind: self.kind });
        }
        Ok(())
    }
}

/// Overlay 条件过滤：字段为 `None` 表示该维度不限制。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OverlayFilter {
    /// 按工具种类过滤。
    pub kind: Option<OverlayKind>,
    /// 按锁定状态过滤。
    pub locked: Option<bool>,
    /// 按可见状态过滤。
    pub visible: Option<bool>,
}

impl OverlayFilter {
    /// 判断给定 Overlay 是否同时满足所有非 `None` 维度的条件。
    pub fn matches(&self, overlay: &Overlay) -> bool {
        self.kind.is_none_or(|kind| overlay.kind == kind)
            && self.locked.is_none_or(|locked| overlay.locked == locked)
            && self
                .visible
                .is_none_or(|visible| overlay.visible == visible)
    }
}

/// `remove_overlays` 批量删除结果报告：各列表内 id 均按输入首次出现顺序且不重复。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OverlayRemoval {
    /// 实际成功删除的 id。
    pub removed: Vec<OverlayId>,
    /// 因对象已锁定而跳过的 id。
    pub skipped_locked: Vec<OverlayId>,
    /// 因对象不存在而跳过的 id。
    pub skipped_unknown: Vec<OverlayId>,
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
    /// 可变锚点工具提供的锚点数超过上限。
    #[error("overlay {kind:?} accepts at most {maximum} anchor(s), got {got}")]
    TooManyAnchors {
        /// 工具种类。
        kind: OverlayKind,
        /// 允许的最大锚点数。
        maximum: usize,
        /// 实际提供的锚点数。
        got: usize,
    },
    /// 文本类缺少文本，或文本为空白/含控制字符（包括换行）。
    #[error("overlay {kind:?} requires non-empty single-line text without control characters")]
    InvalidText {
        /// 工具种类。
        kind: OverlayKind,
    },
    /// 文本长度超过字符上限。
    #[error("overlay {kind:?} text exceeds {maximum} characters, got {length}")]
    TextTooLong {
        /// 工具种类。
        kind: OverlayKind,
        /// 允许的最大字符数。
        maximum: usize,
        /// 实际字符数。
        length: usize,
    },
    /// 非文本类携带了文本内容。
    #[error("overlay {kind:?} does not accept text")]
    UnexpectedText {
        /// 工具种类。
        kind: OverlayKind,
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

/// 投影 Overlay 的全部有效屏幕锚点（scene-local 逻辑 px），用于手柄绘制、命中与宿主布局。
///
/// 返回位置与命中测试使用的手柄位置一致：`HorizontalSegment`/`VerticalSegment` 的第二
/// 锚点分别沿用首锚点价格/时间，射线在投影后也把第二锚点对齐到首锚点的轴向坐标。
/// 锚点数量不符、任一锚点无法有限投影或 viewport/plot/价格轴不可用时返回 `None`。
pub fn overlay_screen_points(
    series: &Series,
    viewport: &Viewport,
    plot: Rect,
    price_scale: &PriceScale,
    overlay: &Overlay,
) -> Option<Vec<Point>> {
    geometry::project_anchors(series, viewport, plot, price_scale, overlay)
        .map(|points| points.into_iter().collect())
}
