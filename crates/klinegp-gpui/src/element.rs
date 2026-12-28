//! `KLineChartElement`：实现 GPUI `Element` 的自定义图表元素。
//!
//! 它把窗口 bounds 转成 scene-local 逻辑坐标，在 prepaint 中重建/复用 Scene 与文本整形，
//! 在 paint 中调用 painter 并重新注册下一帧的鼠标、滚轮、退出与键盘事件。生产路径不使用
//! `canvas()`。

use std::sync::Arc;

use gpui::{
    App, Bounds, DispatchPhase, Element, ElementId, Entity, GlobalElementId, Hitbox, HitboxId,
    InspectorElementId, KeyDownEvent, LayoutId, MouseDownEvent, MouseExitEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, Refineable, ScrollEvent, Style, StyleRefinement, Styled,
    TouchDragEvent, Window,
};
use klinegp_core::{CrosshairState, Interaction, Scene, SolvedLayout};

use crate::painter::ShapedTextMap;
use crate::view::KLineChartView;

/// Element prepaint 的产物：窗口 bounds、scene-local 布局、共享 Scene、本帧已整形文本、
/// Hitbox 与交互快照。
pub struct KLineChartPrepaint {
    pub(crate) bounds: Bounds<Pixels>,
    pub(crate) solved_layout: SolvedLayout,
    pub(crate) scene: Arc<Scene>,
    pub(crate) shaped_texts: ShapedTextMap,
    pub(crate) hitbox: Hitbox,
    pub(crate) interaction: Interaction,
    pub(crate) crosshair: Option<CrosshairState>,
    pub(crate) captured_pointer: Option<HitboxId>,
}

/// 主图的自定义 GPUI Element；由 `KLineChartView::render` 返回，可带 `StyleRefinement`。
pub struct KLineChartElement {
    view: Entity<KLineChartView>,
    style: StyleRefinement,
}

impl KLineChartElement {
    /// 由 View 的 Entity 创建元素；通常由 `KLineChartView::render` 调用。
    pub fn new(view: Entity<KLineChartView>) -> Self {
        Self {
            view,
            style: StyleRefinement::default(),
        }
    }

    fn register_input_listeners(
        &self,
        window: &mut Window,
        hitbox_id: HitboxId,
        origin: Point<Pixels>,
    ) {
        let key_view = self.view.clone();
        window.on_key_event(move |event: &KeyDownEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble {
                return;
            }
            key_view.update(cx, |view, cx| {
                view.on_key_down(event, window, cx);
            });
        });

        let down_view = self.view.clone();
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble || !hitbox_id.is_hovered(window) {
                return;
            }
            down_view.update(cx, |view, cx| {
                view.on_mouse_down(event, origin, hitbox_id, window, cx);
            });
        });

        let move_view = self.view.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble {
                return;
            }
            let hovered = hitbox_id.is_hovered(window);
            let active = move_view.read_with(&*cx, |view, _| view.interaction_active());
            if !hovered && !active {
                return;
            }
            move_view.update(cx, |view, cx| {
                view.on_mouse_move(event, origin, hovered, window, cx);
            });
        });

        let up_view = self.view.clone();
        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble {
                return;
            }
            let hovered = hitbox_id.is_hovered(window);
            let dragging = up_view.read_with(&*cx, |view, _| view.is_dragging());
            if !hovered && !dragging {
                return;
            }
            up_view.update(cx, |view, cx| {
                view.on_mouse_up(event, origin, hovered, window, cx);
            });
        });

        let scroll_view = self.view.clone();
        window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble || !hitbox_id.should_handle_scroll(window) {
                return;
            }
            scroll_view.update(cx, |view, cx| {
                view.on_scroll(event, origin, window, cx);
            });
        });

        let exit_view = self.view.clone();
        window.on_mouse_event(move |event: &MouseExitEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble {
                return;
            }
            exit_view.update(cx, |view, cx| view.on_mouse_exit(event, window, cx));
        });

        // 触摸拖动：GPUI 默认把触摸识别成 Scroll/Tap；元素在 Started 阶段通过
        // `prevent_default()` 认领手势后，才会收到 Moved/Ended/Cancelled 的 TouchDragEvent。
        let touch_view = self.view.clone();
        window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
            if phase != DispatchPhase::Bubble {
                return;
            }
            touch_view.update(cx, |view, cx| view.on_touch_drag(event, origin, window, cx));
        });
    }
}

impl Styled for KLineChartElement {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl Element for KLineChartElement {
    type RequestLayoutState = ();
    type PrepaintState = KLineChartPrepaint;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.refine(&self.style);
        let layout_id = window.request_layout(style, [], cx);
        (layout_id, ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.view
            .clone()
            .update(cx, |view, cx| view.prepaint_frame(bounds, window, cx))
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let hitbox_id = prepaint.hitbox.id;
        let origin = prepaint.bounds.origin;
        // 这些快照属于 PrepaintState 的捕获态；读取它们可确认快照在同一帧内被消费。
        let _capture_snapshot = (
            &prepaint.solved_layout,
            prepaint.interaction,
            prepaint.crosshair,
            prepaint.captured_pointer,
        );
        let view = self.view.clone();
        view.update(cx, |view, cx| {
            view.paint_frame(prepaint, window, cx);
        });
        self.register_input_listeners(window, hitbox_id, origin);
    }
}
