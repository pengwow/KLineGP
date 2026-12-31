//! P6 overlay 交互：顺序放置锚点的多段式绘制、手柄/整体拖动、取消、删除与吸附。
//!
//! 只在主图 plot 内命中；`overlay_ctx = None` 时入口完全委托旧 `handle_layout`。

use crate::data::Series;
use crate::geometry::{Point, Rect};
use crate::overlay::{
    DataPoint, OVERLAY_BRUSH_MAX_ANCHORS, OverlayId, OverlayKind, OverlayPart, SnapOptions,
    hit_test_overlay, snap_point,
};
use crate::scale::{PriceScale, Viewport, x_to_index, y_to_price};

use super::pane::PaneInteractionContext;
use super::state::{Action, ChartState};
use super::state_machine::{
    DRAG_START_THRESHOLD_PX, InputEvent, InputOutcome, Interaction, InteractionMachine, Key,
    Modifiers, MouseButton, point_in_rect,
};

/// P6 overlay 交互所需的几何/数据上下文；两个引用都指向主图（`solved.panes.first()`）。
#[derive(Clone, Copy, Debug)]
pub struct OverlayInteractionContext<'a> {
    /// 含 forming 的完整序列（时间映射与锚点吸附的数据源）。
    pub series: &'a Series,
    /// 主图价格轴（与同一帧渲染/命中共用）。
    pub price_scale: &'a PriceScale,
}

/// 进行中的绘制会话：固定多段工具等待下一锚点，画笔则按拖动持续追加采样点。
#[derive(Clone, Copy, Debug)]
pub(super) struct OverlayDrawState {
    /// 草稿对象 id。
    pub(super) id: OverlayId,
    /// 工具类型（决定锚点数与离散时间吸附）。
    pub(super) kind: OverlayKind,
    /// 最近一次按下时的指针位置（scene-local 逻辑 px），用于区分点击与拖动。
    pub(super) press_origin: Point,
    /// 下一个要放置的锚点下标（首锚点由 `BeginOverlay` 写入后为 1）。
    pub(super) next_index: u8,
}

/// 进行中的 overlay 拖动会话。
#[derive(Clone, Debug)]
pub(super) struct OverlayDragState {
    /// 被拖动对象 id。
    pub(super) id: OverlayId,
    /// `Some(index)` 为手柄拖动；`None` 为整体拖动。
    pub(super) anchor: Option<usize>,
    /// 拖动起点（scene-local 逻辑 px）。
    pub(super) start: Point,
    /// 拖动开始前的全部锚点快照，用于 ESC/失焦时恢复原位。
    pub(super) originals: Vec<DataPoint>,
}

/// 按工具类型构造默认吸附选项（离散工具自动使用最近 bar 中心）。
fn snap_for_kind(
    octx: &OverlayInteractionContext<'_>,
    viewport: &Viewport,
    plot: Rect,
    pos: Point,
    kind: OverlayKind,
) -> Option<DataPoint> {
    let options = SnapOptions::for_kind(kind);
    snap_point(octx.series, viewport, plot, octx.price_scale, pos, &options)
}

/// 仅当目标锚点与当前值不同（且对象未锁定、锚点有限）时产出 `UpdateOverlayAnchor`。
fn push_anchor_update(
    state: &ChartState,
    out: &mut InputOutcome,
    id: OverlayId,
    index: usize,
    point: DataPoint,
) {
    let Some(overlay) = state.overlay(id) else {
        return;
    };
    if overlay.locked
        || index >= overlay.anchors.len()
        || overlay.anchors[index] == point
        || !point.time_ms.is_finite()
        || !point.price.is_finite()
    {
        return;
    }
    out.actions.push(Action::UpdateOverlayAnchor {
        id,
        index: index as u16,
        point,
    });
}

/// 追加画笔采样点；仅在 plot 内、笔未锁定/未达上限且吸附结果与末点不同时产出动作。
/// 返回是否实际追加了动作，供松手时判断笔画是否达到两个点。
fn push_brush_sample(
    state: &ChartState,
    octx: &OverlayInteractionContext<'_>,
    viewport: &Viewport,
    plot: Rect,
    pos: Point,
    out: &mut InputOutcome,
    id: OverlayId,
) -> bool {
    let Some(overlay) = state.overlay(id) else {
        return false;
    };
    if overlay.kind != OverlayKind::Brush
        || overlay.locked
        || overlay.anchors.len() >= OVERLAY_BRUSH_MAX_ANCHORS
        || !point_in_rect(plot, pos)
    {
        return false;
    }
    let Some(point) = snap_for_kind(octx, viewport, plot, pos, OverlayKind::Brush) else {
        return false;
    };
    if overlay.anchors.last() == Some(&point) {
        return false;
    }
    out.actions.push(Action::AppendOverlayAnchor { id, point });
    true
}

impl InteractionMachine {
    /// P6 多 pane + overlay 事件入口。
    ///
    /// `overlay_ctx = None` 时逐事件委托 [`Self::handle_layout`]，行为与 P3/P4 完全一致。
    /// `Some` 时只有主图（`solved.panes.first().plot`）命中或正处于 overlay 绘制/拖动
    /// 会话才由 overlay 优先处理；其余事件回落到 `handle_layout`。
    pub fn handle_layout_with_overlays(
        &mut self,
        state: &ChartState,
        ctx: &PaneInteractionContext<'_>,
        overlay_ctx: Option<&OverlayInteractionContext<'_>>,
        event: InputEvent,
    ) -> InputOutcome {
        let Some(overlay_ctx) = overlay_ctx else {
            return self.handle_layout(state, ctx, event);
        };
        let main_plot = ctx
            .solved
            .panes
            .first()
            .map(|pane| pane.plot)
            .unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0));

        // 被 reset() 丢弃的草稿（可能仍残留在 ChartState）在下一次 overlay 事件清理。
        let mut cleanup = Vec::new();
        if let Some(id) = self.stale_draft.take()
            && state.overlay(id).is_some()
        {
            cleanup.push(Action::DeleteOverlay(id));
        }

        if let Some(mut out) = self.handle_overlay_event(state, ctx, overlay_ctx, main_plot, event)
        {
            if !cleanup.is_empty() {
                cleanup.append(&mut out.actions);
                out.actions = cleanup;
            }
            return out;
        }
        let mut out = self.handle_layout(state, ctx, event);
        if !cleanup.is_empty() {
            cleanup.append(&mut out.actions);
            out.actions = cleanup;
        }
        out
    }

    /// overlay 事件分发；返回 `None` 表示本事件未被 overlay 消费，应回落到旧路径。
    fn handle_overlay_event(
        &mut self,
        state: &ChartState,
        ctx: &PaneInteractionContext<'_>,
        octx: &OverlayInteractionContext<'_>,
        main_plot: Rect,
        event: InputEvent,
    ) -> Option<InputOutcome> {
        match event {
            InputEvent::MouseDown {
                pos,
                button,
                modifiers,
            } => {
                if let Some(out) =
                    self.overlay_mouse_down(state, ctx, octx, main_plot, pos, button, modifiers)
                {
                    return Some(out);
                }
                // 空白处左键：保留原有平移/十字光标路径，同时在按下时清空选择。
                let clears_selection = button == MouseButton::Left
                    && self.overlay_drag.is_none()
                    && self.overlay_draw.is_none()
                    && state.active_overlay_tool().is_none()
                    && main_plot.is_valid()
                    && point_in_rect(main_plot, pos)
                    && !state.selected_overlays().is_empty();
                let mut out = self.handle_layout(state, ctx, event);
                if clears_selection {
                    out.actions.insert(0, Action::ClearOverlaySelection);
                }
                Some(out)
            }
            InputEvent::MouseMove { pos, pressed } => {
                self.overlay_mouse_move(state, octx, main_plot, pos, pressed)
            }
            InputEvent::MouseUp { pos, button } => {
                self.overlay_mouse_up(state, octx, main_plot, pos, button)
            }
            InputEvent::Wheel { .. } => None,
            InputEvent::Key { key, .. } => self.overlay_key(state, key),
            InputEvent::Leave | InputEvent::FocusLost => Some(self.overlay_leave(state)),
        }
    }

    /// overlay 鼠标按下：先活动会话，再活动工具绘制，最后命中选择/拖动。
    #[expect(clippy::too_many_arguments)]
    fn overlay_mouse_down(
        &mut self,
        state: &ChartState,
        ctx: &PaneInteractionContext<'_>,
        octx: &OverlayInteractionContext<'_>,
        main_plot: Rect,
        pos: Point,
        button: MouseButton,
        modifiers: Modifiers,
    ) -> Option<InputOutcome> {
        let mut out = InputOutcome::default();

        if self.overlay_drag.is_some() {
            // 已有拖动会话：右键取消并恢复原位；左键按下被吞掉，避免开始平移/新绘制。
            if button == MouseButton::Right {
                self.cancel_overlay_transient(state, &mut out);
                out.consumed = true;
                return Some(out);
            }
            if button == MouseButton::Left {
                out.consumed = true;
                return Some(out);
            }
            return None;
        }

        if let Some(draw) = self.overlay_draw {
            // 绘制会话的后续锚点：左键放置下一锚点，全部放完后结束；右键取消草稿。
            if button == MouseButton::Left {
                if draw.kind.is_freehand() {
                    out.consumed = true;
                    return Some(out);
                }
                let index = usize::from(draw.next_index);
                if let Some(point) =
                    snap_for_kind(octx, &state.viewport(), main_plot, pos, draw.kind)
                {
                    push_anchor_update(state, &mut out, draw.id, index, point);
                }
                if index + 1 >= draw.kind.anchor_count() {
                    self.finish_overlay_draw();
                } else {
                    let mut draw = draw;
                    draw.next_index = draw.next_index.saturating_add(1);
                    draw.press_origin = pos;
                    self.overlay_draw = Some(draw);
                    self.interaction = Interaction::DrawingOverlay {
                        id: draw.id,
                        step: draw.next_index,
                    };
                }
                out.consumed = true;
                return Some(out);
            }
            if button == MouseButton::Right {
                out.actions.push(Action::DeleteOverlay(draw.id));
                self.finish_overlay_draw();
                out.consumed = true;
                return Some(out);
            }
            return None;
        }

        if button != MouseButton::Left {
            return None;
        }
        if !main_plot.is_valid() || !point_in_rect(main_plot, pos) {
            return None;
        }
        let viewport = state.viewport();

        if let Some(kind) = state.active_overlay_tool() {
            out.consumed = true;
            if ctx.series_len == 0 || octx.series.is_empty() {
                return Some(out);
            }
            let Some(id) = state.next_overlay_id() else {
                return Some(out);
            };
            let Some(anchor) = snap_for_kind(octx, &viewport, main_plot, pos, kind) else {
                return Some(out);
            };
            if state.crosshair().is_some() {
                out.actions.push(Action::SetCrosshair(None));
            }
            out.actions.push(Action::BeginOverlay { id, kind, anchor });
            if kind.anchor_count() > 1 || kind.is_freehand() {
                self.overlay_draw = Some(OverlayDrawState {
                    id,
                    kind,
                    press_origin: pos,
                    next_index: 1,
                });
                self.interaction = Interaction::DrawingOverlay { id, step: 1 };
            }
            return Some(out);
        }

        if octx.series.is_empty() {
            return None;
        }
        let hit = hit_test_overlay(
            state.overlays(),
            (state.selected_overlays().len() == 1)
                .then(|| state.selected_overlay())
                .flatten(),
            octx.series,
            &viewport,
            main_plot,
            octx.price_scale,
            pos,
        )?;
        let overlay = state.overlay(hit.id)?;
        if modifiers.platform {
            // 平台主修饰键点击只切换选择，不进入拖动；Shift 不参与多选。
            out.actions.push(Action::ToggleOverlaySelection(hit.id));
            out.consumed = true;
            return Some(out);
        }
        if state.selected_overlays() != std::slice::from_ref(&hit.id)
            || state.selected_overlay() != Some(hit.id)
        {
            out.actions.push(Action::SelectOverlay(Some(hit.id)));
        }
        if !overlay.locked {
            let anchor = match hit.part {
                OverlayPart::Handle(index) if index < overlay.anchors.len() => Some(index),
                _ => None,
            };
            if state.crosshair().is_some() {
                out.actions.push(Action::SetCrosshair(None));
            }
            self.overlay_drag = Some(OverlayDragState {
                id: hit.id,
                anchor,
                start: pos,
                originals: overlay.anchors.to_vec(),
            });
            self.interaction = Interaction::DraggingOverlay { id: hit.id, anchor };
        }
        out.consumed = true;
        Some(out)
    }

    /// overlay 鼠标移动：拖动会话更新手柄/整体；绘制会话更新下一锚点（含 hover）。
    fn overlay_mouse_move(
        &mut self,
        state: &ChartState,
        octx: &OverlayInteractionContext<'_>,
        main_plot: Rect,
        pos: Point,
        pressed: Option<MouseButton>,
    ) -> Option<InputOutcome> {
        if self.overlay_drag.is_some() {
            let mut out = InputOutcome::default();
            self.apply_overlay_drag(state, octx, main_plot, pos, &mut out);
            if pressed != Some(MouseButton::Left) {
                // 丢失 MouseUp 时以当前位置收尾，不让拖动状态悬挂。
                self.finish_overlay_drag();
            }
            out.consumed = true;
            return Some(out);
        }
        if let Some(draw) = self.overlay_draw {
            let mut out = InputOutcome::default();
            if draw.kind.is_freehand() {
                if pressed == Some(MouseButton::Left) {
                    push_brush_sample(
                        state,
                        octx,
                        &state.viewport(),
                        main_plot,
                        pos,
                        &mut out,
                        draw.id,
                    );
                }
                out.consumed = true;
                return Some(out);
            }
            if pressed != Some(MouseButton::Right)
                && let Some(point) =
                    snap_for_kind(octx, &state.viewport(), main_plot, pos, draw.kind)
            {
                push_anchor_update(
                    state,
                    &mut out,
                    draw.id,
                    usize::from(draw.next_index),
                    point,
                );
            }
            out.consumed = true;
            return Some(out);
        }
        None
    }

    /// overlay 鼠标松开：结束拖动；绘制会话的拖动松手放置当前锚点。
    fn overlay_mouse_up(
        &mut self,
        state: &ChartState,
        octx: &OverlayInteractionContext<'_>,
        main_plot: Rect,
        pos: Point,
        button: MouseButton,
    ) -> Option<InputOutcome> {
        if button != MouseButton::Left {
            return None;
        }
        if self.overlay_drag.is_some() {
            let mut out = InputOutcome::default();
            self.apply_overlay_drag(state, octx, main_plot, pos, &mut out);
            self.finish_overlay_drag();
            out.consumed = true;
            return Some(out);
        }
        if let Some(draw) = self.overlay_draw {
            let mut out = InputOutcome::default();
            if draw.kind.is_freehand() {
                let appended = push_brush_sample(
                    state,
                    octx,
                    &state.viewport(),
                    main_plot,
                    pos,
                    &mut out,
                    draw.id,
                );
                let existing = state
                    .overlay(draw.id)
                    .map_or(0, |overlay| overlay.anchors.len());
                if existing + usize::from(appended) < 2 {
                    out.actions.push(Action::DeleteOverlay(draw.id));
                }
                self.finish_overlay_draw();
                out.consumed = true;
                return Some(out);
            }
            let dragged = pos.x.is_finite()
                && pos.y.is_finite()
                && (pos.x - draw.press_origin.x).hypot(pos.y - draw.press_origin.y)
                    > DRAG_START_THRESHOLD_PX;
            if dragged {
                let index = usize::from(draw.next_index);
                if let Some(point) =
                    snap_for_kind(octx, &state.viewport(), main_plot, pos, draw.kind)
                {
                    push_anchor_update(state, &mut out, draw.id, index, point);
                }
                if index + 1 >= draw.kind.anchor_count() {
                    self.finish_overlay_draw();
                } else {
                    let mut draw = draw;
                    draw.next_index = draw.next_index.saturating_add(1);
                    draw.press_origin = pos;
                    self.overlay_draw = Some(draw);
                    self.interaction = Interaction::DrawingOverlay {
                        id: draw.id,
                        step: draw.next_index,
                    };
                }
            }
            out.consumed = true;
            return Some(out);
        }
        None
    }

    /// 把当前拖动位置换算为 `UpdateOverlayAnchor` 动作（不直接改 state）。
    fn apply_overlay_drag(
        &self,
        state: &ChartState,
        octx: &OverlayInteractionContext<'_>,
        main_plot: Rect,
        pos: Point,
        out: &mut InputOutcome,
    ) {
        let Some(drag) = self.overlay_drag.as_ref() else {
            return;
        };
        let Some(overlay) = state.overlay(drag.id) else {
            return;
        };
        if overlay.locked || !main_plot.is_valid() || !pos.x.is_finite() || !pos.y.is_finite() {
            return;
        }
        let viewport = state.viewport();
        if !viewport.bar_width.is_finite() || viewport.bar_width <= 0.0 {
            return;
        }

        if let Some(index) = drag.anchor {
            if index >= overlay.anchors.len() {
                return;
            }
            if let Some(snapped) = snap_for_kind(octx, &viewport, main_plot, pos, overlay.kind) {
                // 水平/垂直线段与射线的第二锚点只驱动各自的自由维度：
                // 水平族第二锚点只改时间（方向/端点），垂直族第二锚点只改价格。
                let point = match overlay.kind {
                    OverlayKind::HorizontalRay | OverlayKind::HorizontalSegment if index == 1 => {
                        DataPoint {
                            time_ms: snapped.time_ms,
                            price: overlay.anchors[1].price,
                        }
                    }
                    OverlayKind::VerticalRay | OverlayKind::VerticalSegment if index == 1 => {
                        DataPoint {
                            time_ms: overlay.anchors[1].time_ms,
                            price: snapped.price,
                        }
                    }
                    _ => snapped,
                };
                push_anchor_update(state, out, drag.id, index, point);
            }
            return;
        }

        if octx.series.is_empty() {
            return;
        }
        let start_index = x_to_index(&viewport, drag.start.x, main_plot);
        let current_index = x_to_index(&viewport, pos.x, main_plot);
        let start_price = y_to_price(octx.price_scale, drag.start.y, main_plot);
        let current_price = y_to_price(octx.price_scale, pos.y, main_plot);
        if !start_index.is_finite()
            || !current_index.is_finite()
            || !start_price.is_finite()
            || !current_price.is_finite()
        {
            return;
        }
        let delta_index = current_index - start_index;
        let delta_price = current_price - start_price;
        let last_index = (octx.series.len() - 1) as f64;

        for (index, original) in drag.originals.iter().enumerate() {
            if index >= overlay.anchors.len() {
                break;
            }
            let point = match overlay.kind {
                // 水平族整体拖动只改价格（时间不变），包括价格线。
                OverlayKind::HorizontalLine
                | OverlayKind::PriceLine
                | OverlayKind::HorizontalRay
                | OverlayKind::HorizontalSegment => DataPoint {
                    time_ms: original.time_ms,
                    price: original.price + delta_price,
                },
                // 垂直族整体拖动只改时间，并吸附到最近 bar 中心（离散时间）。
                OverlayKind::VerticalLine
                | OverlayKind::VerticalRay
                | OverlayKind::VerticalSegment => {
                    let Some(original_index) = octx.series.time_to_float_index(original.time_ms)
                    else {
                        continue;
                    };
                    let raw = original_index + delta_index;
                    if !raw.is_finite() {
                        continue;
                    }
                    let snapped = raw.round().clamp(0.0, last_index);
                    let Some(time_ms) = octx.series.float_index_to_time(snapped) else {
                        continue;
                    };
                    DataPoint {
                        time_ms,
                        price: original.price,
                    }
                }
                // 其余工具按连续 index 位移整体平移（时间与价格都变）。
                _ => {
                    let Some(original_index) = octx.series.time_to_float_index(original.time_ms)
                    else {
                        continue;
                    };
                    let raw = original_index + delta_index;
                    if !raw.is_finite() {
                        continue;
                    }
                    let Some(time_ms) = octx.series.float_index_to_time(raw) else {
                        continue;
                    };
                    DataPoint {
                        time_ms,
                        price: original.price + delta_price,
                    }
                }
            };
            if point.time_ms.is_finite()
                && point.price.is_finite()
                && overlay.anchors[index] != point
            {
                out.actions.push(Action::UpdateOverlayAnchor {
                    id: drag.id,
                    index: index as u16,
                    point,
                });
            }
        }
    }

    /// 键盘：ESC 取消草稿/拖动/退出工具；Delete 删除选中未锁定对象。
    fn overlay_key(&mut self, state: &ChartState, key: Key) -> Option<InputOutcome> {
        match key {
            Key::Escape => {
                if self.overlay_draw.is_some() || self.overlay_drag.is_some() {
                    let mut out = InputOutcome::default();
                    self.cancel_overlay_transient(state, &mut out);
                    if state.crosshair().is_some() {
                        out.actions.push(Action::SetCrosshair(None));
                    }
                    out.consumed = true;
                    return Some(out);
                }
                if state.active_overlay_tool().is_some() {
                    let mut out = InputOutcome::default();
                    out.actions.push(Action::SetOverlayTool(None));
                    if state.crosshair().is_some() {
                        out.actions.push(Action::SetCrosshair(None));
                    }
                    self.reset();
                    out.consumed = true;
                    return Some(out);
                }
                None
            }
            Key::Delete => {
                if self.has_active_pointer_session() {
                    return None;
                }
                if state.selected_overlays().is_empty() {
                    return None;
                }
                let mut out = InputOutcome::default();
                if state
                    .selected_overlays()
                    .iter()
                    .any(|id| state.overlay(*id).is_some_and(|overlay| !overlay.locked))
                {
                    out.actions.push(Action::DeleteSelectedOverlays);
                }
                out.consumed = true;
                Some(out)
            }
            _ => None,
        }
    }

    /// Leave / FocusLost：取消草稿、恢复拖动原位，再走旧 on_leave 清理十字光标与暂态。
    fn overlay_leave(&mut self, state: &ChartState) -> InputOutcome {
        let mut out = InputOutcome::default();
        self.cancel_overlay_transient(state, &mut out);
        self.on_leave(state, &mut out);
        out
    }

    /// 取消 overlay 草图/拖动：草稿删除，拖动恢复原锚点，并清空内部 session。
    fn cancel_overlay_transient(&mut self, state: &ChartState, out: &mut InputOutcome) {
        if let Some(draw) = self.overlay_draw.take() {
            out.actions.push(Action::DeleteOverlay(draw.id));
        }
        if let Some(drag) = self.overlay_drag.take()
            && let Some(overlay) = state.overlay(drag.id)
        {
            for (index, original) in drag.originals.iter().enumerate() {
                if overlay
                    .anchors
                    .get(index)
                    .is_some_and(|current| current != original)
                {
                    out.actions.push(Action::UpdateOverlayAnchor {
                        id: drag.id,
                        index: index as u16,
                        point: *original,
                    });
                }
            }
        }
        if matches!(
            self.interaction,
            Interaction::DrawingOverlay { .. } | Interaction::DraggingOverlay { .. }
        ) {
            self.interaction = Interaction::Idle;
        }
    }

    /// 结束绘制会话（已放置最后一个锚点或已取消）。
    fn finish_overlay_draw(&mut self) {
        self.overlay_draw = None;
        if matches!(self.interaction, Interaction::DrawingOverlay { .. }) {
            self.interaction = Interaction::Idle;
        }
    }

    /// 结束 overlay 拖动会话（保留当前位置）。
    fn finish_overlay_drag(&mut self) {
        self.overlay_drag = None;
        if matches!(self.interaction, Interaction::DraggingOverlay { .. }) {
            self.interaction = Interaction::Idle;
        }
    }
}
