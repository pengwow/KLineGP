//! 事件标记场景构建：只消费已计算好的 MarkerFrameLayout 并转成图元，不再计算布局几何。

use std::collections::HashMap;

use super::builder::SceneBuilder;
use super::crosshair::{TOOLTIP_CORNER_RADIUS, TOOLTIP_LINE_HEIGHT, TOOLTIP_PAD_X, TOOLTIP_PAD_Y};
use super::dialog::push_border;
use super::layer::Layer;
use super::prim::{Prim, TextAlign, TextBaseline};
use crate::geometry::{Point, Rect};
use crate::marker::{
    ChartMarker, MARKER_BUBBLE_RADIUS, MARKER_CARD_ACCENT_WIDTH, MARKER_FONT_SIZE,
    MARKER_LEADER_WIDTH, MarkerCardKind, MarkerFrameLayout, MarkerId,
};
use crate::theme::Theme;

/// 强调条相对卡片边缘的内缩量，配合圆角避免盖住卡片圆角。
const MARKER_CARD_ACCENT_INSET: f64 = 1.0;

/// 把一帧标记布局转成场景图元并返回实际 push 的图元数。
///
/// 引线追加到 `Layer::Overlay`（裁剪到主图 plot），气泡与文字在 `Layer::Marker`
/// （同一裁剪），详情卡在 `Layer::Tooltip`（由布局保证在 plot 内，不额外裁剪）。
/// 空布局立即返回 0 且不新建 clip；未知标记或越界调色板下标的气泡/卡片跳过。
/// active 卡带 1px 标记色边框与 3px 左侧强调条，hover 卡只有强调条。
pub fn build_markers(
    builder: &mut SceneBuilder,
    layout: &MarkerFrameLayout,
    markers: &[ChartMarker],
    plot: Rect,
    theme: &Theme,
) -> usize {
    if layout.bubbles.is_empty() && layout.card.is_none() {
        return 0;
    }
    let start = builder.len();
    let markers_by_id: HashMap<MarkerId, &ChartMarker> =
        markers.iter().map(|marker| (marker.id, marker)).collect();

    let plot_valid =
        plot.width.is_finite() && plot.height.is_finite() && plot.width > 0.0 && plot.height > 0.0;
    let clip = if layout.bubbles.is_empty() || !plot_valid {
        None
    } else {
        Some(builder.clip(plot))
    };
    if let Some(clip) = clip {
        for bubble in &layout.bubbles {
            let Some(marker) = markers_by_id.get(&bubble.id).copied() else {
                continue;
            };
            let Some(color) = theme
                .series_palette
                .get(usize::from(bubble.color_index))
                .copied()
            else {
                continue;
            };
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
            builder.push(
                Layer::Marker,
                Some(clip),
                Prim::Quad {
                    rect: bubble.bubble_rect,
                    color,
                    corner_radius: MARKER_BUBBLE_RADIUS,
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

    if let Some(card) = layout.card.as_ref()
        && let Some(color) = theme
            .series_palette
            .get(usize::from(card.color_index))
            .copied()
    {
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
