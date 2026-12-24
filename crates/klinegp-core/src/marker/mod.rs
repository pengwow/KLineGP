//! 图表事件标记的公共数据模型、校验与布局入口。
//!
//! 事件标记是宿主拥有的只读展示数据：不进入 Overlay 列表或 overlay_store，
//! 也不由 View 自动分配 id。布局/命中的内部结果由本模块的子模块提供。

use thiserror::Error;

pub mod hit;
pub mod layout;

pub use hit::{hit_marker_bubble, hit_marker_card};
pub use layout::{
    MARKER_CARD_ACCENT_WIDTH, MARKER_CARD_MAX_WIDTH, MarkerBubbleLayout, MarkerCardKind,
    MarkerCardLayout, MarkerFrameLayout, layout_marker_bubbles, layout_marker_card,
    layout_marker_frame,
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
/// 标记与主图 plot 边缘的最小内缩，逻辑 px。
pub const MARKER_EDGE_MARGIN: f64 = 4.0;
/// 标记引线宽度，逻辑 px。
pub const MARKER_LEADER_WIDTH: f64 = 1.0;

pub(crate) const MARKER_LABEL_MAX_CHARS: usize = 32;
const MARKER_TITLE_MAX_CHARS: usize = 64;
const MARKER_SUMMARY_MAX_CHARS: usize = 120;
const MARKER_DETAIL_LINE_MAX_CHARS: usize = 160;
const MARKER_DETAIL_MAX_LINES: usize = 8;
const MARKER_PALETTE_LEN: u8 = 8;

/// 宿主指定的标记稳定标识；只要求同一列表中唯一，库不自动分配。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MarkerId(pub u64);

/// 气泡相对锚点的方向。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkerSide {
    /// 位于锚点上方（Bar 锚点使用 high）。
    Above,
    /// 位于锚点下方（Bar 锚点使用 low）。
    Below,
}

/// 标记锚点：精确 bar 高/低点，或精确时间 + 价格点。
#[derive(Clone, Copy, Debug, PartialEq)]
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

/// 标记样式；第一版只支持主题 8 色 series_palette 的下标。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarkerStyle {
    /// 主题 `series_palette` 的下标，必须在 0..8。
    pub color_index: u8,
}

impl Default for MarkerStyle {
    fn default() -> Self {
        Self { color_index: 0 }
    }
}

/// 悬停摘要与点击固定后展开的结构化纯文本。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarkerDetail {
    /// 卡片标题；缺省时使用标记 label。
    pub title: Option<String>,
    /// 悬停浓缩摘要；缺省时悬停取 lines 第一条。
    pub summary: Option<String>,
    /// 点击固定后逐条显示的全部详情文本。
    pub lines: Vec<String>,
}

/// 宿主拥有的只读图表事件标记。
#[derive(Clone, Debug, PartialEq)]
pub struct ChartMarker {
    /// 宿主指定的唯一 id。
    pub id: MarkerId,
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
    /// 构造并立即校验一个标记；默认样式为调色板下标 0、无详情。
    pub fn new(
        id: MarkerId,
        anchor: MarkerAnchor,
        label: impl Into<String>,
    ) -> Result<Self, MarkerError> {
        let marker = Self {
            id,
            anchor,
            label: label.into(),
            style: MarkerStyle::default(),
            detail: None,
        };
        marker.validate()?;
        Ok(marker)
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

        if self.style.color_index >= MARKER_PALETTE_LEN {
            return Err(MarkerError::InvalidColorIndex {
                color_index: self.style.color_index,
            });
        }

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
    for (index, marker) in markers.iter().enumerate() {
        marker.validate()?;
        if markers[..index]
            .iter()
            .any(|earlier| earlier.id == marker.id)
        {
            return Err(MarkerError::DuplicateId { id: marker.id });
        }
    }
    Ok(())
}
