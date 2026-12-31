//! 事件标记指针状态机的纯转换；不依赖 GPUI，也不重新计算布局或命中几何。
//!
//! View 在确认自身优先级/门禁后调用这些函数，再把结果写回自己的
//! `hovered_marker` / `active_marker` 状态。

use klinegp_core::geometry::Point;
use klinegp_core::marker::{
    ChartMarker, MarkerAnchor, MarkerFrameLayout, MarkerId, hit_marker_bubble, hit_marker_card,
};

/// `active` 存在时左键点击的解析结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MarkerClickOutcome {
    /// 无 active：命中可交互气泡，激活它并清 hovered。
    Activate(MarkerId),
    /// active：点击当前固定卡内部，消费但保持卡片。
    ConsumeCard,
    /// active：点击另一个可见且有 detail 的气泡，切换固定。
    Switch(MarkerId),
    /// active：点击当前 active 气泡，取消固定并回到悬停。
    UnpinToHover(MarkerId),
    /// active：点击其他任何位置，关闭固定并消费本次点击。
    Dismiss,
    /// 无 active 且没有命中可交互气泡：交回原有输入处理。
    PassThrough,
}

/// 计算移动后应设置的 hovered 目标。
///
/// active 存在或 gate 不成立时返回 None（清空悬停）；否则仅当顶层气泡的标记带
/// detail 时才返回其 id。命中矩形直接来自最终布局，不加容差。
pub(crate) fn resolve_hover(
    layout: &MarkerFrameLayout,
    point: Point,
    active: Option<MarkerId>,
    allowed: bool,
    has_detail: impl Fn(MarkerId) -> bool,
) -> Option<MarkerId> {
    if active.is_some() || !allowed {
        return None;
    }
    hit_marker_bubble(layout, point).filter(|id| has_detail(*id))
}

/// 解析一次左键按下；是否应走该函数由 View 的优先级门禁决定。
///
/// - 无 active：命中带 detail 的气泡 -> Activate；否则 PassThrough。
/// - 有 active：卡片内 -> ConsumeCard；当前气泡 -> UnpinToHover；另一个带
///   detail 的气泡 -> Switch；其余（包括无 detail 气泡与其他 Overlay/空白）->
///   Dismiss（由 View 吞掉本次点击）。
pub(crate) fn resolve_left_click(
    layout: &MarkerFrameLayout,
    point: Point,
    active: Option<MarkerId>,
    has_detail: impl Fn(MarkerId) -> bool,
) -> MarkerClickOutcome {
    if let Some(active) = active {
        if hit_marker_card(layout, point).is_some() {
            return MarkerClickOutcome::ConsumeCard;
        }
        return match hit_marker_bubble(layout, point) {
            Some(id) if id == active => MarkerClickOutcome::UnpinToHover(id),
            Some(id) if has_detail(id) => MarkerClickOutcome::Switch(id),
            _ => MarkerClickOutcome::Dismiss,
        };
    }
    hit_marker_bubble(layout, point)
        .filter(|id| has_detail(*id))
        .map(MarkerClickOutcome::Activate)
        .unwrap_or(MarkerClickOutcome::PassThrough)
}

/// 在最近一次已布局且带详情的事件标记之间按锚点时间前后导航。
///
/// 候选来自 `layout.bubbles`（Bubble/Flag/Dot 三种形状同等参与），只保留宿主
/// `markers` 中存在且 `detail.is_some()` 的标记；按锚点 `time_ms` 升序
/// （`total_cmp`）、同时间按宿主列表下标稳定排序，跨所有 pane 统一排序。
/// `active` 在候选中时取前/后一个并首尾循环；`active` 缺失、失效或不在候选中时
/// `forward` 取第一个、否则取最后一个；候选为空返回 `None`。
pub(crate) fn adjacent_marker(
    markers: &[ChartMarker],
    layout: &MarkerFrameLayout,
    active: Option<MarkerId>,
    forward: bool,
) -> Option<MarkerId> {
    let mut candidates: Vec<(f64, usize, MarkerId)> = layout
        .bubbles
        .iter()
        .filter_map(|bubble| {
            let (index, marker) = markers
                .iter()
                .enumerate()
                .find(|(_, marker)| marker.id == bubble.id)?;
            if marker.detail.is_none() {
                return None;
            }
            let time_ms = match marker.anchor {
                MarkerAnchor::Bar { time_ms, .. } | MarkerAnchor::Point { time_ms, .. } => time_ms,
            };
            Some((time_ms, index, marker.id))
        })
        .collect();
    if candidates.is_empty() {
        return None;
    }
    candidates.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let len = candidates.len();
    let current = active.and_then(|id| candidates.iter().position(|item| item.2 == id));
    let index = match (current, forward) {
        (Some(index), true) => (index + 1) % len,
        (Some(index), false) => (index + len - 1) % len,
        (None, true) => 0,
        (None, false) => len - 1,
    };
    Some(candidates[index].2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use klinegp_core::OverlayColor;
    use klinegp_core::PaneId;
    use klinegp_core::geometry::Rect;
    use klinegp_core::marker::{
        ChartMarker, MarkerAnchor, MarkerBubbleLayout, MarkerCardKind, MarkerCardLayout,
        MarkerDetail, MarkerLayoutStats, MarkerShape, MarkerSide,
    };

    fn bubble(id: u64, rect: Rect) -> MarkerBubbleLayout {
        MarkerBubbleLayout {
            id: MarkerId(id),
            pane: PaneId(0),
            shape: MarkerShape::Bubble,
            anchor: Point {
                x: rect.x + rect.width / 2.0,
                y: rect.bottom(),
            },
            bubble_rect: rect,
            leader_end: Point {
                x: rect.x + rect.width / 2.0,
                y: rect.top(),
            },
            color: OverlayColor::Palette(0),
        }
    }

    fn frame() -> MarkerFrameLayout {
        let first = Rect::new(10.0, 10.0, 40.0, 22.0);
        let second = Rect::new(100.0, 10.0, 40.0, 22.0);
        MarkerFrameLayout {
            bubbles: vec![bubble(1, first), bubble(2, second)],
            card: Some(MarkerCardLayout {
                marker_id: MarkerId(1),
                kind: MarkerCardKind::Active,
                rect: Rect::new(55.0, 10.0, 40.0, 50.0),
                lines: vec!["detail".to_owned()],
                color: OverlayColor::Palette(0),
            }),
            stats: MarkerLayoutStats::default(),
        }
    }

    fn point(x: f64, y: f64) -> Point {
        Point { x, y }
    }

    #[test]
    fn hover_requires_gate_no_active_and_detail() {
        let layout = frame();
        let detail = |id: MarkerId| id == MarkerId(1);
        assert_eq!(
            resolve_hover(&layout, point(20.0, 20.0), None, true, detail),
            Some(MarkerId(1))
        );
        assert_eq!(
            resolve_hover(&layout, point(20.0, 20.0), None, false, detail),
            None,
            "gate closed clears hover"
        );
        assert_eq!(
            resolve_hover(&layout, point(110.0, 20.0), None, true, detail),
            None,
            "marker without detail is not interactive"
        );
        assert_eq!(
            resolve_hover(&layout, point(20.0, 20.0), Some(MarkerId(1)), true, detail),
            None,
            "active suppresses hover"
        );
        assert_eq!(
            resolve_hover(&layout, point(300.0, 300.0), None, true, detail),
            None
        );
    }

    #[test]
    fn no_active_click_activates_only_interactive_bubble_or_passes_through() {
        let layout = frame();
        let detail = |id: MarkerId| id == MarkerId(1);
        assert_eq!(
            resolve_left_click(&layout, point(20.0, 20.0), None, detail),
            MarkerClickOutcome::Activate(MarkerId(1))
        );
        assert_eq!(
            resolve_left_click(&layout, point(110.0, 20.0), None, detail),
            MarkerClickOutcome::PassThrough
        );
        assert_eq!(
            resolve_left_click(&layout, point(300.0, 300.0), None, detail),
            MarkerClickOutcome::PassThrough
        );
    }

    #[test]
    fn active_click_resolves_card_switch_unpin_and_dismiss() {
        let layout = frame();
        let detail = |id: MarkerId| id == MarkerId(1);
        assert_eq!(
            resolve_left_click(&layout, point(60.0, 20.0), Some(MarkerId(1)), detail),
            MarkerClickOutcome::ConsumeCard
        );
        assert_eq!(
            resolve_left_click(&layout, point(20.0, 20.0), Some(MarkerId(1)), detail),
            MarkerClickOutcome::UnpinToHover(MarkerId(1))
        );
        assert_eq!(
            resolve_left_click(&layout, point(20.0, 20.0), Some(MarkerId(2)), detail),
            MarkerClickOutcome::Switch(MarkerId(1))
        );
        assert_eq!(
            resolve_left_click(&layout, point(110.0, 20.0), Some(MarkerId(1)), detail),
            MarkerClickOutcome::Dismiss,
            "another bubble without detail is still outside the interactive target"
        );
        assert_eq!(
            resolve_left_click(&layout, point(300.0, 300.0), Some(MarkerId(1)), detail),
            MarkerClickOutcome::Dismiss
        );
    }

    fn detailed_marker(id: u64, time_ms: f64, has_detail: bool, pane: PaneId) -> ChartMarker {
        let marker = ChartMarker::new(
            MarkerId(id),
            MarkerAnchor::Bar {
                time_ms,
                side: MarkerSide::Above,
            },
            format!("M{id}"),
        )
        .expect("valid marker")
        .with_pane(pane);
        if has_detail {
            marker.with_detail(MarkerDetail {
                title: None,
                summary: None,
                lines: vec![format!("detail {id}")],
            })
        } else {
            marker
        }
    }

    fn shaped_bubble(id: u64, shape: MarkerShape) -> MarkerBubbleLayout {
        let mut bubble = bubble(id, Rect::new(10.0, 10.0, 40.0, 22.0));
        bubble.shape = shape;
        bubble
    }

    fn layout_with_bubbles(ids: &[u64], shape: MarkerShape) -> MarkerFrameLayout {
        MarkerFrameLayout {
            bubbles: ids.iter().map(|&id| shaped_bubble(id, shape)).collect(),
            card: None,
            stats: MarkerLayoutStats::default(),
        }
    }

    #[test]
    fn adjacent_marker_orders_by_time_then_host_index_and_wraps() {
        let markers = vec![
            detailed_marker(3, 300.0, true, PaneId(0)),
            detailed_marker(5, 100.0, true, PaneId(0)),
            detailed_marker(1, 100.0, true, PaneId(0)),
            detailed_marker(2, 200.0, true, PaneId(0)),
            detailed_marker(4, 150.0, false, PaneId(0)),
        ];
        // 布局顺序（pane 顺序 / 形状）不决定导航顺序。
        let layout = MarkerFrameLayout {
            bubbles: vec![
                shaped_bubble(2, MarkerShape::Bubble),
                shaped_bubble(1, MarkerShape::Dot),
                shaped_bubble(4, MarkerShape::Flag),
                shaped_bubble(3, MarkerShape::Bubble),
                shaped_bubble(5, MarkerShape::Flag),
            ],
            card: None,
            stats: MarkerLayoutStats::default(),
        };
        // 排序：id5(100, 宿主下标 1)、id1(100, 宿主下标 2)、id2(200)、id3(300)。
        assert_eq!(
            adjacent_marker(&markers, &layout, None, true),
            Some(MarkerId(5))
        );
        assert_eq!(
            adjacent_marker(&markers, &layout, None, false),
            Some(MarkerId(3))
        );
        assert_eq!(
            adjacent_marker(&markers, &layout, Some(MarkerId(5)), true),
            Some(MarkerId(1)),
            "same-anchor-time tie follows host-list index"
        );
        assert_eq!(
            adjacent_marker(&markers, &layout, Some(MarkerId(1)), true),
            Some(MarkerId(2))
        );
        assert_eq!(
            adjacent_marker(&markers, &layout, Some(MarkerId(2)), true),
            Some(MarkerId(3))
        );
        assert_eq!(
            adjacent_marker(&markers, &layout, Some(MarkerId(3)), true),
            Some(MarkerId(5)),
            "forward wraps from last to first"
        );
        assert_eq!(
            adjacent_marker(&markers, &layout, Some(MarkerId(5)), false),
            Some(MarkerId(3)),
            "backward wraps from first to last"
        );
        assert_eq!(
            adjacent_marker(&markers, &layout, Some(MarkerId(1)), false),
            Some(MarkerId(5))
        );
        assert_eq!(
            adjacent_marker(&markers, &layout, Some(MarkerId(2)), false),
            Some(MarkerId(1))
        );
        // detail-less active 或陈旧 active 不在候选中 -> forward 第一个 / backward 最后一个。
        assert_eq!(
            adjacent_marker(&markers, &layout, Some(MarkerId(4)), true),
            Some(MarkerId(5))
        );
        assert_eq!(
            adjacent_marker(&markers, &layout, Some(MarkerId(4)), false),
            Some(MarkerId(3))
        );
        assert_eq!(
            adjacent_marker(&markers, &layout, Some(MarkerId(99)), true),
            Some(MarkerId(5))
        );
        assert_eq!(
            adjacent_marker(&markers, &layout, Some(MarkerId(99)), false),
            Some(MarkerId(3))
        );
    }

    #[test]
    fn adjacent_marker_excludes_unplaced_detail_less_and_hostless_bubbles() {
        let markers = vec![
            detailed_marker(1, 100.0, true, PaneId(0)),
            detailed_marker(2, 200.0, false, PaneId(0)),
            detailed_marker(3, 300.0, true, PaneId(0)),
            detailed_marker(4, 400.0, true, PaneId(1)),
        ];
        let layout = MarkerFrameLayout {
            bubbles: vec![
                shaped_bubble(4, MarkerShape::Dot),
                shaped_bubble(2, MarkerShape::Bubble),
                shaped_bubble(1, MarkerShape::Flag),
                shaped_bubble(99, MarkerShape::Bubble),
            ],
            card: None,
            stats: MarkerLayoutStats::default(),
        };
        // id3 未布局；id2 无 detail；id99 没有宿主标记；三种形状的已布局候选同等参与。
        assert_eq!(
            adjacent_marker(&markers, &layout, None, true),
            Some(MarkerId(1))
        );
        assert_eq!(
            adjacent_marker(&markers, &layout, Some(MarkerId(1)), true),
            Some(MarkerId(4))
        );
        assert_eq!(
            adjacent_marker(&markers, &layout, Some(MarkerId(4)), true),
            Some(MarkerId(1))
        );
        assert_eq!(
            adjacent_marker(&markers, &layout, Some(MarkerId(1)), false),
            Some(MarkerId(4))
        );
        assert_eq!(
            adjacent_marker(&markers, &layout, None, false),
            Some(MarkerId(4))
        );

        let empty = MarkerFrameLayout::default();
        assert_eq!(adjacent_marker(&markers, &empty, None, true), None);
        assert_eq!(
            adjacent_marker(&markers, &empty, Some(MarkerId(1)), false),
            None
        );

        let only_detail_less = layout_with_bubbles(&[2], MarkerShape::Bubble);
        assert_eq!(
            adjacent_marker(&markers, &only_detail_less, None, true),
            None
        );
        assert_eq!(
            adjacent_marker(&markers, &only_detail_less, Some(MarkerId(1)), false),
            None
        );

        // 仅一个候选时前后都返回它自身。
        let single = layout_with_bubbles(&[1], MarkerShape::Flag);
        assert_eq!(
            adjacent_marker(&markers, &single, Some(MarkerId(1)), true),
            Some(MarkerId(1))
        );
        assert_eq!(
            adjacent_marker(&markers, &single, Some(MarkerId(1)), false),
            Some(MarkerId(1))
        );
        assert_eq!(
            adjacent_marker(&markers, &single, None, true),
            Some(MarkerId(1))
        );
        assert_eq!(
            adjacent_marker(&markers, &single, None, false),
            Some(MarkerId(1))
        );
    }
}
