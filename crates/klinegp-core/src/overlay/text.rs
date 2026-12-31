//! 文本类 Overlay 的共享单行布局：场景绘制与命中测试使用同一矩形，避免两处几何漂移。

use super::geometry::point_in_rect;
use super::{OVERLAY_TEXT_FONT_SIZE, OVERLAY_TEXT_MAX_CHARS, Overlay, OverlayError, OverlayKind};
use crate::geometry::{Point, Rect};

/// 文本标签盒高度，逻辑 px。
pub(crate) const TEXT_BOX_HEIGHT: f64 = 20.0;
/// 估算字宽系数，与坐标轴/十字光标文本估算口径一致。
const TEXT_WIDTH_FACTOR: f64 = 0.62;
/// 文本盒距 plot 边缘的最小内缩，逻辑 px。
const TEXT_EDGE_MARGIN: f64 = 4.0;
/// 锚点到文本盒的间距（引线长度），逻辑 px。
const TEXT_GAP: f64 = 10.0;
/// 文本标注左侧圆点半径，逻辑 px。
pub(crate) const ANNOTATION_MARKER_RADIUS: f64 = 3.0;
/// 文本标注盒的水平内边距，逻辑 px。
pub(crate) const ANNOTATION_PAD_X: f64 = 4.0;
/// 标签盒的水平内边距，逻辑 px。
pub(crate) const TAG_PAD_X: f64 = 8.0;
/// 标签背景圆角半径，逻辑 px。
pub(crate) const TAG_CORNER_RADIUS: f64 = 4.0;

/// 单个文本类的锚点、文本盒与引线目标。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct OverlayTextLayout {
    /// 锚点投影（圆点中心）。
    pub anchor: Point,
    /// 包含内边距的完整可命中文本盒（已夹在 plot 内）。
    pub rect: Rect,
    /// 文本盒中心，即 `Prim::Text` 的定位点。
    pub text_center: Point,
    /// 引线接到文本盒左右边中心的点；锚点已在盒内时与锚点同 x。
    pub leader_end: Point,
}

/// 估算单行文本宽度（逻辑 px）；字体为 `OVERLAY_TEXT_FONT_SIZE`。
///
/// 半角/拉丁字符按统一 0.62 系数；CJK、全角、韩文与常见 emoji 区间按 1.0 字宽，
/// 避免中文标签背景与可命中盒被明显低估。不引入新依赖。
pub(crate) fn text_width(text: &str) -> f64 {
    let units: f64 = text
        .chars()
        .map(|ch| {
            if is_wide_char(ch) {
                1.0
            } else {
                TEXT_WIDTH_FACTOR
            }
        })
        .sum();
    units * OVERLAY_TEXT_FONT_SIZE
}

fn is_wide_char(ch: char) -> bool {
    matches!(
        ch as u32,
        0x1100..=0x115F
            | 0x2E80..=0xA4CF
            | 0xAC00..=0xD7A3
            | 0xF900..=0xFAFF
            | 0xFE30..=0xFE4F
            | 0xFF00..=0xFF60
            | 0xFFE0..=0xFFE6
            | 0x1F300..=0x1FAFF
            | 0x20000..=0x3FFFD
    )
}

/// 校验文本类 Overlay 的文本内容（非文本类返回 [`OverlayError::UnexpectedText`]）。
///
/// 规则与 [`Overlay::validate`] 完全一致：文本类必须非空、非纯空白、不含控制字符
/// （因此单行）、Unicode 标量数不超过 [`OVERLAY_TEXT_MAX_CHARS`]。不修改任何状态。
pub fn validate_overlay_text(kind: OverlayKind, text: &str) -> Result<(), OverlayError> {
    if !kind.is_textual() {
        return Err(OverlayError::UnexpectedText { kind });
    }
    if text.trim().is_empty() || text.chars().any(char::is_control) {
        return Err(OverlayError::InvalidText { kind });
    }
    let length = text.chars().count();
    if length > OVERLAY_TEXT_MAX_CHARS {
        return Err(OverlayError::TextTooLong {
            kind,
            maximum: OVERLAY_TEXT_MAX_CHARS,
            length,
        });
    }
    Ok(())
}

/// 为文本类 Overlay 计算单锚点文本盒与实际引线终点。
///
/// 锚点必须在 plot 内、文本存在且有限、plot 足以容纳完整盒；否则返回 None，
/// 文本 body 不绘制也不参与命中；已选对象的锚点手柄仍由通用手柄路径绘制/命中。
/// 优先放在锚点右侧；右侧放不下时尝试左侧，
/// 两侧都不足时夹在 plot 内。纵向居中于锚点并夹在 plot 内。
pub(crate) fn overlay_text_layout(
    overlay: &Overlay,
    points: &[Point],
    plot: Rect,
) -> Option<OverlayTextLayout> {
    let [anchor] = points else {
        return None;
    };
    if !overlay.kind.is_textual()
        || !plot.is_valid()
        || !anchor.x.is_finite()
        || !anchor.y.is_finite()
        || !point_in_rect(plot, *anchor)
    {
        return None;
    }
    let text = overlay.text.as_deref()?;
    let raw_width = text_width(text);
    if !raw_width.is_finite() {
        return None;
    }
    let pad = if overlay.kind == OverlayKind::SimpleAnnotation {
        ANNOTATION_PAD_X
    } else {
        TAG_PAD_X
    };
    let width = raw_width + 2.0 * pad;
    let height = TEXT_BOX_HEIGHT;
    let min_x = plot.left() + TEXT_EDGE_MARGIN;
    let max_x = plot.right() - TEXT_EDGE_MARGIN - width;
    let min_y = plot.top() + TEXT_EDGE_MARGIN;
    let max_y = plot.bottom() - TEXT_EDGE_MARGIN - height;
    if !width.is_finite() || min_x > max_x || min_y > max_y {
        return None;
    }
    let right = anchor.x + TEXT_GAP;
    let left = anchor.x - TEXT_GAP - width;
    let x = if right <= max_x {
        right.max(min_x)
    } else if left >= min_x {
        left.min(max_x)
    } else {
        right.clamp(min_x, max_x)
    };
    let y = (anchor.y - height / 2.0).clamp(min_y, max_y);
    let rect = Rect::new(x, y, width, height);
    let text_center = Point {
        x: rect.x + rect.width / 2.0,
        y: rect.y + rect.height / 2.0,
    };
    let leader_x = if anchor.x <= rect.left() {
        rect.left()
    } else if anchor.x >= rect.right() {
        rect.right()
    } else {
        anchor.x
    };
    let leader_end = Point {
        x: leader_x,
        y: text_center.y,
    };
    Some(OverlayTextLayout {
        anchor: *anchor,
        rect,
        text_center,
        leader_end,
    })
}
