//! P4 多 pane 交互入口：按指针命中的 pane plot 分派与 P3 相同的状态机逻辑。

use crate::geometry::{Point, Rect};
use crate::layout::SolvedLayout;

use super::state::ChartState;
use super::state_machine::{
    InputEvent, InputOutcome, InteractionContext, InteractionMachine, MouseButton, point_in_rect,
};

/// 没有任何 pane 命中时用于复用 P3“无效 plot”分支的零矩形。
const ZERO_RECT: Rect = Rect::new(0.0, 0.0, 0.0, 0.0);

/// P4 多 pane 交互的几何上下文。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaneInteractionContext<'a> {
    /// 已求解的多 pane 布局（scene-local 逻辑 px）。
    pub solved: &'a SolvedLayout,
    /// 含 forming 的 bar 总数。
    pub series_len: usize,
}

/// 返回命中 `pos` 的 pane plot（包含边界，多个命中取最靠上）；未命中返回 `None`。
fn hit_plot(solved: &SolvedLayout, pos: Point) -> Option<Rect> {
    if !pos.x.is_finite() || !pos.y.is_finite() {
        return None;
    }
    solved
        .panes
        .iter()
        .find(|pane| point_in_rect(pane.plot, pos))
        .map(|pane| pane.plot)
}

impl InteractionMachine {
    /// P4 多 pane 事件入口。
    ///
    /// 除“命中 pane 的 plot 由指针位置决定”外，语义与 [`InteractionMachine::handle`] 完全
    /// 一致：悬停/滚轮使用指针命中的 pane plot，多 pane 拖动平移使用按下时记录的 pane plot，
    /// 键盘导航与缩放锚点使用最上方主图（`solved.panes.first().plot`）的几何。未命中 pane
    /// 时悬停/滚轮不产出动作（并隐藏既有 crosshair），左键按下不消费。
    ///
    /// 不处理分隔条拖动、图例点击与参数弹窗（由调用方在此之前分派）。
    pub fn handle_layout(
        &mut self,
        state: &ChartState,
        ctx: &PaneInteractionContext<'_>,
        event: InputEvent,
    ) -> InputOutcome {
        let series_len = ctx.series_len;
        let solved = ctx.solved;
        let mut out = InputOutcome::default();
        match event {
            InputEvent::MouseDown { pos, button, .. } => {
                let hit = hit_plot(solved, pos);
                let plot = hit.unwrap_or(ZERO_RECT);
                let event_ctx = InteractionContext { plot, series_len };
                let had_session = self.has_active_pointer_session();
                self.on_mouse_down(state, &event_ctx, pos, button, &mut out);
                // 仅记录本次新建 pending pan 的 pane plot；已有手势不覆盖。
                if !had_session && self.has_pending_pan() && hit.is_some() {
                    self.layout_gesture_plot = Some(plot);
                }
            }
            InputEvent::MouseMove { pos, pressed } => {
                let dragging = pressed == Some(MouseButton::Left)
                    && (self.has_pending_pan() || self.is_panning());
                let plot = if dragging {
                    // 拖动/阈值内吸附固定使用按下时所在 pane 的 plot，指针移出该 pane 也不变。
                    self.layout_gesture_plot
                        .unwrap_or_else(|| hit_plot(solved, pos).unwrap_or(ZERO_RECT))
                } else {
                    hit_plot(solved, pos).unwrap_or(ZERO_RECT)
                };
                let event_ctx = InteractionContext { plot, series_len };
                self.on_mouse_move(state, &event_ctx, pos, pressed, &mut out);
            }
            InputEvent::MouseUp { pos, button } => {
                let plot = hit_plot(solved, pos).unwrap_or(ZERO_RECT);
                let event_ctx = InteractionContext { plot, series_len };
                self.on_mouse_up(state, &event_ctx, pos, button, &mut out);
            }
            InputEvent::Wheel { pos, delta_y, .. } => {
                let plot = hit_plot(solved, pos).unwrap_or(ZERO_RECT);
                let event_ctx = InteractionContext { plot, series_len };
                self.on_wheel(state, &event_ctx, pos, delta_y, &mut out);
            }
            InputEvent::Key { key, .. } => {
                let plot = solved
                    .panes
                    .first()
                    .map(|pane| pane.plot)
                    .unwrap_or(ZERO_RECT);
                let event_ctx = InteractionContext { plot, series_len };
                self.on_key(state, &event_ctx, key, &mut out);
            }
            InputEvent::Leave | InputEvent::FocusLost => {
                self.on_leave(state, &mut out);
            }
        }
        out
    }
}
