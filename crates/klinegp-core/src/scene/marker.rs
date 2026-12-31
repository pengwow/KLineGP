//! 事件标记场景构建：只消费已计算好的 MarkerFrameLayout 并转成图元，不再计算布局几何。

use std::collections::HashMap;

use super::builder::SceneBuilder;
use super::crosshair::{TOOLTIP_CORNER_RADIUS, TOOLTIP_LINE_HEIGHT, TOOLTIP_PAD_X, TOOLTIP_PAD_Y};
use super::dialog::push_border;
use super::layer::{ClipId, Layer};
use super::prim::{Prim, TextAlign, TextBaseline};
use crate::geometry::{Point, Rect};
use crate::layout::{PaneId, SolvedLayout};
use crate::marker::{
    ChartMarker, MARKER_BUBBLE_RADIUS, MARKER_CARD_ACCENT_WIDTH, MARKER_DOT_DIAMETER,
    MARKER_FLAG_RADIUS, MARKER_FONT_SIZE, MARKER_LEADER_WIDTH, MarkerCardKind, MarkerFrameLayout,
    MarkerId, MarkerShape,
};
use crate::theme::Theme;

/// 强调条相对卡片边缘的内缩量，配合圆角避免盖住卡片圆角。
const MARKER_CARD_ACCENT_INSET: f64 = 1.0;

/// 把一帧标记布局转成场景图元并返回实际 push 的图元数。
///
/// 引线/短杆追加到 `Layer::Overlay`，形状与文字在 `Layer::Marker`，均按标记所属
/// pane 在 `solved` 中查找 plot 并各自裁剪（每 pane 独立 clip）；详情卡在
/// `Layer::Tooltip`（由布局保证在 plot 内，不额外裁剪）。空布局立即返回 0 且不新建
/// clip；未知标记的条目跳过，颜色按 `OverlayColor::resolve(theme)` 取色。
/// Bubble/Flag 绘制文字与引线/短杆，Dot 只画 8px 圆点 Quad；active 卡带 1px 标记色
/// 边框与 3px 左侧强调条，hover 卡只有强调条。
pub fn build_markers(
    builder: &mut SceneBuilder,
    layout: &MarkerFrameLayout,
    markers: &[ChartMarker],
    solved: &SolvedLayout,
    theme: &Theme,
) -> usize {
    if layout.bubbles.is_empty() && layout.card.is_none() {
        return 0;
    }
    let start = builder.len();
    let markers_by_id: HashMap<MarkerId, &ChartMarker> =
        markers.iter().map(|marker| (marker.id, marker)).collect();
    let mut pane_clips: HashMap<PaneId, ClipId> = HashMap::new();

    for bubble in &layout.bubbles {
        let Some(plot) = solved
            .panes
            .iter()
            .find(|pane| pane.pane_id == bubble.pane)
            .map(|pane| pane.plot)
        else {
            continue;
        };
        let plot_valid = plot.width.is_finite()
            && plot.height.is_finite()
            && plot.width > 0.0
            && plot.height > 0.0;
        if !plot_valid {
            continue;
        }
        let clip = match pane_clips.get(&bubble.pane) {
            Some(clip) => *clip,
            None => {
                let clip = builder.clip(plot);
                pane_clips.insert(bubble.pane, clip);
                clip
            }
        };
        let Some(marker) = markers_by_id.get(&bubble.id).copied() else {
            continue;
        };
        let color = bubble.color.resolve(theme);
        match bubble.shape {
            MarkerShape::Dot => {
                builder.push(
                    Layer::Marker,
                    Some(clip),
                    Prim::Quad {
                        rect: bubble.bubble_rect,
                        color,
                        corner_radius: MARKER_DOT_DIAMETER / 2.0,
                    },
                );
            }
            MarkerShape::Bubble | MarkerShape::Flag => {
                builder.push(
                    Layer::Overlay,
                    Some(clip),
                    Prim::Line {
                        from: bubble.anchor,
                        to: bubble.leader_end,
                        width: MARKER_LEADER_WIDTH,
                        color,
                        dash: None,
                    },
                );
                let corner_radius = match bubble.shape {
                    MarkerShape::Bubble => MARKER_BUBBLE_RADIUS,
                    MarkerShape::Flag => MARKER_FLAG_RADIUS,
                    MarkerShape::Dot => MARKER_DOT_DIAMETER / 2.0,
                };
                builder.push(
                    Layer::Marker,
                    Some(clip),
                    Prim::Quad {
                        rect: bubble.bubble_rect,
                        color,
                        corner_radius,
                    },
                );
                builder.push(
                    Layer::Marker,
                    Some(clip),
                    Prim::Text {
                        pos: Point {
                            x: bubble.bubble_rect.x + bubble.bubble_rect.width / 2.0,
                            y: bubble.bubble_rect.y + bubble.bubble_rect.height / 2.0,
                        },
                        text: marker.label.clone().into(),
                        size: MARKER_FONT_SIZE,
                        color: theme.bg,
                        align: TextAlign::Center,
                        baseline: TextBaseline::Middle,
                    },
                );
            }
        }
    }

    if let Some(card) = layout.card.as_ref() {
        let color = card.color.resolve(theme);
        builder.push(
            Layer::Tooltip,
            None,
            Prim::Quad {
                rect: card.rect,
                color: theme.tooltip_bg,
                corner_radius: TOOLTIP_CORNER_RADIUS,
            },
        );
        // 3px 强调条以 1px 内缩 + 圆角绘制，避免方块盖住卡片左侧圆角。
        builder.push(
            Layer::Tooltip,
            None,
            Prim::Quad {
                rect: Rect::new(
                    card.rect.left() + MARKER_CARD_ACCENT_INSET,
                    card.rect.top() + MARKER_CARD_ACCENT_INSET,
                    MARKER_CARD_ACCENT_WIDTH,
                    card.rect.height - 2.0 * MARKER_CARD_ACCENT_INSET,
                ),
                color,
                corner_radius: 1.5,
            },
        );
        if card.kind == MarkerCardKind::Active {
            push_border(builder, card.rect, color);
        }
        let text_x = card.rect.left() + MARKER_CARD_ACCENT_WIDTH + TOOLTIP_PAD_X;
        for (line_index, line) in card.lines.iter().enumerate() {
            builder.push(
                Layer::Tooltip,
                None,
                Prim::Text {
                    pos: Point {
                        x: text_x,
                        y: card.rect.top()
                            + TOOLTIP_PAD_Y
                            + line_index as f64 * TOOLTIP_LINE_HEIGHT,
                    },
                    text: line.clone().into(),
                    size: MARKER_FONT_SIZE,
                    color: theme.tooltip_text,
                    align: TextAlign::Left,
                    baseline: TextBaseline::Top,
                },
            );
        }
    }

    builder.len() - start
}
