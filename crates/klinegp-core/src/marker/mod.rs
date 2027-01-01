//! 图表事件标记的公共数据模型、校验与布局入口。
//!
//! 事件标记是宿主拥有的只读展示数据：不进入 Overlay 列表或 overlay_store，
//! 也不由 View 自动分配 id。布局/命中的内部结果由本模块的子模块提供。

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::layout::PaneId;
use crate::overlay::{OverlayColor, OverlayError};

pub mod hit;
pub mod layout;

pub use hit::{hit_marker_bubble, hit_marker_card};
pub use layout::{
    MARKER_CARD_ACCENT_WIDTH, MARKER_CARD_MAX_WIDTH, MarkerBubbleLayout, MarkerCardKind,
    MarkerCardLayout, MarkerFrameLayout, MarkerLayoutStats, layout_marker_bubbles,
    layout_marker_card, layout_marker_frame, layout_marker_frame_panes,
};

/// 标记气泡字号，逻辑 px。
pub const MARKER_FONT_SIZE: f64 = 12.0;
/// 标记气泡高度，逻辑 px。
pub const MARKER_BUBBLE_HEIGHT: f64 = 22.0;
/// 标记气泡左右内边距，逻辑 px。
pub const MARKER_BUBBLE_PAD_X: f64 = 8.0;
/// 标记气泡圆角半径，逻辑 px。
pub const MARKER_BUBBLE_RADIUS: f64 = 11.0;
/// 气泡与锚点之间的垂直间距，逻辑 px。
pub const MARKER_ANCHOR_GAP: f64 = 8.0;
/// 同侧相邻气泡的最小间距，逻辑 px。
pub const MARKER_STACK_GAP: f64 = 4.0;
/// 标记与每个 pane 的 plot 边缘的最小内缩，逻辑 px。
pub const MARKER_EDGE_MARGIN: f64 = 4.0;
/// 标记引线宽度，逻辑 px。
pub const MARKER_LEADER_WIDTH: f64 = 1.0;
/// 圆点标记直径（Dot），逻辑 px。
pub const MARKER_DOT_DIAMETER: f64 = 8.0;
/// 紧凑标签标记高度（Flag），逻辑 px。
pub const MARKER_FLAG_HEIGHT: f64 = 18.0;
/// 紧凑标签标记左右内边距（Flag），逻辑 px。
pub const MARKER_FLAG_PAD_X: f64 = 6.0;
/// 紧凑标签标记圆角半径（Flag），逻辑 px。
pub const MARKER_FLAG_RADIUS: f64 = 2.0;

pub(crate) const MARKER_LABEL_MAX_CHARS: usize = 32;
const MARKER_TITLE_MAX_CHARS: usize = 64;
const MARKER_SUMMARY_MAX_CHARS: usize = 120;
const MARKER_DETAIL_LINE_MAX_CHARS: usize = 160;
const MARKER_DETAIL_MAX_LINES: usize = 8;

/// 宿主指定的标记稳定标识；只要求同一列表中唯一，库不自动分配。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MarkerId(pub u64);

/// 气泡相对锚点的方向。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkerSide {
    /// 位于锚点上方（Bar 锚点使用 high）。
    Above,
    /// 位于锚点下方（Bar 锚点使用 low）。
    Below,
}

/// 标记锚点：精确 bar 高/低点，或精确时间 + 价格点。
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum MarkerAnchor {
    /// 贴靠指定时间戳对应 bar 的 high/low；时间必须精确命中当前 Series 的一根 bar。
    Bar {
        /// 目标 bar 的 UTC 毫秒时间戳。
        time_ms: f64,
        /// 气泡方向。
        side: MarkerSide,
    },
    /// 连续时间映射与价格比例尺上的精确点。
    Point {
        /// 连续时间，UTC 毫秒。
        time_ms: f64,
        /// 原始价格单位的数值。
        price: f64,
        /// 气泡方向。
        side: MarkerSide,
    },
}

/// 标记形状；默认 Bubble 保持 0.7 的视觉与避让规则。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkerShape {
    /// 标签气泡（默认）。
    #[default]
    Bubble,
    /// 锚点圆点。
    Dot,
    /// 紧凑矩形标签。
    Flag,
}

/// 标记样式：颜色（主题调色板下标或自定义 RGBA）与形状。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarkerStyle {
    /// 主题调色板下标或自定义 RGBA。
    pub color: OverlayColor,
    /// 标记形状。
    pub shape: MarkerShape,
}

impl Default for MarkerStyle {
    fn default() -> Self {
        Self {
            color: OverlayColor::Palette(0),
            shape: MarkerShape::Bubble,
        }
    }
}

impl MarkerStyle {
    /// 校验颜色：调色板下标必须小于 8；自定义 RGBA 的 u8 通道天然合法。
    pub fn validate(&self) -> Result<(), MarkerError> {
        self.color.validate().map_err(|error| match error {
            OverlayError::InvalidColorIndex { color_index } => {
                MarkerError::InvalidColorIndex { color_index }
            }
            // OverlayColor::validate 目前只返回 InvalidColorIndex；保留兜底避免误吞新错误。
            other => unreachable!("OverlayColor::validate returned unexpected error: {other:?}"),
        })
    }
}

/// 悬停摘要与点击固定后展开的结构化纯文本。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarkerDetail {
    /// 卡片标题；缺省时使用标记 label。
    pub title: Option<String>,
    /// 悬停浓缩摘要；缺省时悬停取 lines 第一条。
    pub summary: Option<String>,
    /// 点击固定后逐条显示的全部详情文本。
    pub lines: Vec<String>,
}

/// 宿主拥有的只读图表事件标记。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChartMarker {
    /// 宿主指定的唯一 id。
    pub id: MarkerId,
    /// 所属 pane；默认 `PaneId(0)`（主价格窗格）。
    pub pane: PaneId,
    /// 锚点。
    pub anchor: MarkerAnchor,
    /// 气泡内短文本。
    pub label: String,
    /// 颜色样式。
    pub style: MarkerStyle,
    /// 可选详情；没有详情的标记不可交互。
    pub detail: Option<MarkerDetail>,
}

/// 标记文本字段，用于错误定位。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkerTextField {
    /// 气泡标签。
    Label,
    /// 详情标题。
    Title,
    /// 详情摘要。
    Summary,
    /// 详情正文行。
    DetailLine,
}

/// 标记锚点数值字段，用于错误定位。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkerAnchorField {
    /// time_ms。
    TimeMs,
    /// price（仅 Point）。
    Price,
}

/// 标记创建、字段修改后校验或列表级校验的失败原因。
#[derive(Clone, Debug, PartialEq, Error)]
pub enum MarkerError {
    /// 列表中出现重复的 MarkerId。
    #[error("duplicate marker id {}", id.0)]
    DuplicateId {
        /// 重复的 id。
        id: MarkerId,
    },
    /// label 为空、仅空白或含控制字符。
    #[error("marker label must be non-empty single-line text without control characters")]
    InvalidLabel,
    /// detail 为空详情，或其任一文本含非法空行/控制字符/过多行。
    #[error(
        "marker detail must contain valid text lines (at most {MARKER_DETAIL_MAX_LINES} lines)"
    )]
    InvalidDetail,
    /// 文本字段超过字符上限。
    #[error("marker text field {field:?} exceeds {max_chars} characters")]
    TextTooLong {
        /// 超限的文本字段。
        field: MarkerTextField,
        /// 允许的 Unicode 标量字符数上限。
        max_chars: usize,
    },
    /// 调色板下标越界（必须小于 8）。
    #[error("marker color_index {color_index} must be less than 8")]
    InvalidColorIndex {
        /// 非法的调色板下标。
        color_index: u8,
    },
    /// 锚点数值不是有限值。
    #[error("marker anchor {field:?} must be finite")]
    NonFiniteAnchor {
        /// 非有限字段。
        field: MarkerAnchorField,
    },
}

fn count_chars(text: &str) -> usize {
    text.chars().count()
}

fn has_control(text: &str) -> bool {
    text.chars().any(char::is_control)
}

fn text_is_blank(text: &str) -> bool {
    text.trim().is_empty()
}

fn invalid_single_line_text(text: &str) -> bool {
    text_is_blank(text) || has_control(text)
}

fn validate_text_field(
    text: &str,
    field: MarkerTextField,
    max_chars: usize,
) -> Result<(), MarkerError> {
    if invalid_single_line_text(text) {
        return Err(if field == MarkerTextField::Label {
            MarkerError::InvalidLabel
        } else {
            MarkerError::InvalidDetail
        });
    }
    if count_chars(text) > max_chars {
        return Err(MarkerError::TextTooLong { field, max_chars });
    }
    Ok(())
}

impl ChartMarker {
    /// 构造并立即校验一个标记；默认 pane 为 `PaneId(0)`、样式为调色板 0 + Bubble、无详情。
    pub fn new(
        id: MarkerId,
        anchor: MarkerAnchor,
        label: impl Into<String>,
    ) -> Result<Self, MarkerError> {
        let marker = Self {
            id,
            pane: PaneId(0),
            anchor,
            label: label.into(),
            style: MarkerStyle::default(),
            detail: None,
        };
        marker.validate()?;
        Ok(marker)
    }

    /// 设置所属 pane（不校验 pane 是否存在；布局按生效布局跳过不可用 pane）。
    pub fn with_pane(mut self, pane: PaneId) -> Self {
        self.pane = pane;
        self
    }

    /// 设置样式（不在 builder 中吞错；最终由 validate 返回）。
    pub fn with_style(mut self, style: MarkerStyle) -> Self {
        self.style = style;
        self
    }

    /// 设置详情（不在 builder 中吞错；最终由 validate 返回）。
    pub fn with_detail(mut self, detail: MarkerDetail) -> Self {
        self.detail = Some(detail);
        self
    }

    /// 校验单个标记的字段；所有文本都不做 trim，只以 trim 是否为空判空。
    pub fn validate(&self) -> Result<(), MarkerError> {
        match self.anchor {
            MarkerAnchor::Bar { time_ms, .. } => {
                if !time_ms.is_finite() {
                    return Err(MarkerError::NonFiniteAnchor {
                        field: MarkerAnchorField::TimeMs,
                    });
                }
            }
            MarkerAnchor::Point { time_ms, price, .. } => {
                if !time_ms.is_finite() {
                    return Err(MarkerError::NonFiniteAnchor {
                        field: MarkerAnchorField::TimeMs,
                    });
                }
                if !price.is_finite() {
                    return Err(MarkerError::NonFiniteAnchor {
                        field: MarkerAnchorField::Price,
                    });
                }
            }
        }

        self.style.validate()?;

        validate_text_field(&self.label, MarkerTextField::Label, MARKER_LABEL_MAX_CHARS)?;

        if let Some(detail) = &self.detail {
            let mut has_text = false;
            if let Some(title) = &detail.title {
                validate_text_field(title, MarkerTextField::Title, MARKER_TITLE_MAX_CHARS)?;
                has_text = true;
            }
            if let Some(summary) = &detail.summary {
                validate_text_field(summary, MarkerTextField::Summary, MARKER_SUMMARY_MAX_CHARS)?;
                has_text = true;
            }
            if detail.lines.len() > MARKER_DETAIL_MAX_LINES {
                return Err(MarkerError::InvalidDetail);
            }
            for line in &detail.lines {
                validate_text_field(
                    line,
                    MarkerTextField::DetailLine,
                    MARKER_DETAIL_LINE_MAX_CHARS,
                )?;
                has_text = true;
            }
            if !has_text {
                return Err(MarkerError::InvalidDetail);
            }
        }

        Ok(())
    }
}

/// 校验一批标记：逐个 validate，并要求 MarkerId 唯一；遇到第一个错误返回。
pub fn validate_markers(markers: &[ChartMarker]) -> Result<(), MarkerError> {
    let mut seen_ids = std::collections::HashSet::with_capacity(markers.len());
    for marker in markers {
        marker.validate()?;
        if !seen_ids.insert(marker.id) {
            return Err(MarkerError::DuplicateId { id: marker.id });
        }
    }
    Ok(())
}
