//! 事件标记指针状态机的纯转换；不依赖 GPUI，也不重新计算布局或命中几何。
//!
//! View 在确认自身优先级/门禁后调用这些函数，再把结果写回自己的
//! `hovered_marker` / `active_marker` 状态。

use klinegp_core::geometry::Point;
use klinegp_core::marker::{MarkerFrameLayout, MarkerId, hit_marker_bubble, hit_marker_card};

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

#[cfg(test)]
mod tests {
    use super::*;
    use klinegp_core::OverlayColor;
    use klinegp_core::PaneId;
    use klinegp_core::geometry::Rect;
    use klinegp_core::marker::{
        MarkerBubbleLayout, MarkerCardKind, MarkerCardLayout, MarkerLayoutStats, MarkerShape,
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
}
