//! 只读最终布局上的命中测试：调用方只提供 MarkerFrameLayout，不重新测量几何。

use crate::geometry::{Point, Rect};

use super::MarkerId;
use super::layout::MarkerFrameLayout;

fn point_in_rect(rect: Rect, point: Point) -> bool {
    point.x.is_finite()
        && point.y.is_finite()
        && point.x >= rect.left()
        && point.x <= rect.right()
        && point.y >= rect.top()
        && point.y <= rect.bottom()
}

/// 命中最终气泡矩形时返回 id。
///
/// 同一侧的气泡已由避让算法隔开；上下两侧独立布局可能跨侧重叠，此时返回
/// 最后绘制（bubbles 反向查找）的那个，与视觉层级一致。不加额外容差。
pub fn hit_marker_bubble(layout: &MarkerFrameLayout, point: Point) -> Option<MarkerId> {
    layout
        .bubbles
        .iter()
        .rev()
        .find(|bubble| point_in_rect(bubble.bubble_rect, point))
        .map(|bubble| bubble.id)
}

/// 当前帧可见的唯一详情卡被命中时返回其标记 id。
pub fn hit_marker_card(layout: &MarkerFrameLayout, point: Point) -> Option<MarkerId> {
    layout
        .card
        .as_ref()
        .filter(|card| point_in_rect(card.rect, point))
        .map(|card| card.marker_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Rect;
    use crate::layout::PaneId;
    use crate::marker::MarkerShape;
    use crate::marker::layout::{
        MarkerBubbleLayout, MarkerCardKind, MarkerCardLayout, MarkerFrameLayout, MarkerLayoutStats,
    };
    use crate::overlay::OverlayColor;

    fn bubble(id: u64, rect: Rect) -> MarkerBubbleLayout {
        MarkerBubbleLayout {
            id: MarkerId(id),
            pane: PaneId(0),
            shape: MarkerShape::Bubble,
            anchor: Point {
                x: rect.left() + rect.width / 2.0,
                y: rect.bottom(),
            },
            bubble_rect: rect,
            leader_end: Point {
                x: rect.left() + rect.width / 2.0,
                y: rect.top(),
            },
            color: OverlayColor::Palette(0),
        }
    }

    #[test]
    fn bubble_hit_uses_final_rect_and_topmost_draw_order() {
        let frame = MarkerFrameLayout {
            bubbles: vec![
                bubble(1, Rect::new(10.0, 10.0, 30.0, 22.0)),
                bubble(2, Rect::new(20.0, 12.0, 30.0, 22.0)),
            ],
            card: None,
            stats: MarkerLayoutStats::default(),
        };
        assert_eq!(
            hit_marker_bubble(&frame, Point { x: 15.0, y: 15.0 }),
            Some(MarkerId(1))
        );
        assert_eq!(
            hit_marker_bubble(&frame, Point { x: 25.0, y: 15.0 }),
            Some(MarkerId(2)),
            "later drawn overlapping bubble wins"
        );
        assert_eq!(hit_marker_bubble(&frame, Point { x: 60.0, y: 15.0 }), None);
        assert_eq!(
            hit_marker_bubble(&frame, Point { x: 10.0, y: 10.0 }),
            Some(MarkerId(1))
        );
    }

    #[test]
    fn card_hit_uses_final_card_rect_only() {
        let frame = MarkerFrameLayout {
            bubbles: vec![bubble(1, Rect::new(10.0, 10.0, 30.0, 22.0))],
            card: Some(MarkerCardLayout {
                marker_id: MarkerId(7),
                kind: MarkerCardKind::Active,
                rect: Rect::new(80.0, 40.0, 100.0, 50.0),
                lines: vec!["title".to_owned()],
                color: OverlayColor::Palette(0),
            }),
            stats: MarkerLayoutStats::default(),
        };
        assert_eq!(
            hit_marker_card(&frame, Point { x: 90.0, y: 50.0 }),
            Some(MarkerId(7))
        );
        assert_eq!(hit_marker_card(&frame, Point { x: 20.0, y: 20.0 }), None);
        assert_eq!(
            hit_marker_card(&frame, Point { x: 180.0, y: 90.0 }),
            Some(MarkerId(7))
        );
        assert_eq!(hit_marker_card(&frame, Point { x: 181.0, y: 90.0 }), None);
    }
}
