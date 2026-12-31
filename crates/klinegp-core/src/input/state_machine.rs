//! P3 交互状态机：把指针/滚轮/键盘事件翻译为 `Action`，由 `ChartState::apply` 落状态。
//!
//! 所有坐标为 scene-local 逻辑 px；bar 下标是连续 f64 索引，吸附时取整并夹到
//! `[0, series_len - 1]`。P3 不进入 ScalingX/ScalingY/Overlay 分支。

use crate::geometry::{Point, Rect};
use crate::scale::{
    MAX_LEFT_BLANK_RATIO, Viewport, auto_follow_right, clamp_viewport, is_auto_follow, x_to_index,
    zoom_at,
};

use super::state::{Action, ChartState, CrosshairState};

/// P4 Pane 标识（定义在 `crate::layout`，此处 re-export 以保持 `input::PaneId` 路径）。
pub use crate::layout::PaneId;
/// P6 overlay id（定义在 `crate::overlay`，此处 re-export 以保持 `input::OverlayId` 路径）。
pub use crate::overlay::OverlayId;

/// 左键拖动进入 Panning 前的欧氏位移阈值，逻辑 px。
pub const DRAG_START_THRESHOLD_PX: f64 = 3.0;
/// 滚轮缩放灵敏度：每逻辑 px 的指数系数，`factor = exp(-delta_y * sensitivity)`。
pub const WHEEL_ZOOM_SENSITIVITY: f64 = 0.002;
/// 键盘平移步长占绘图区宽度的比例（1/10 屏）。
pub const KEYBOARD_PAN_FRACTION: f64 = 0.1;
/// 键盘缩放的单步倍率：Plus 乘该值，Minus 除以该值。
pub const KEYBOARD_ZOOM_FACTOR: f64 = 1.2;

/// 指针按钮名（core 自有枚举，不依赖窗口库）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MouseButton {
    /// 左键。
    Left,
    /// 右键。
    Right,
    /// 中键。
    Middle,
    /// 其它按钮。
    Other,
}

/// 键盘修饰键状态；P3 不据此改变快捷键行为，仅保留。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Modifiers {
    /// Control 键是否按下。
    pub control: bool,
    /// Alt 键是否按下。
    pub alt: bool,
    /// Shift 键是否按下。
    pub shift: bool,
    /// 平台主修饰键（macOS Command / Windows Ctrl 等）是否按下。
    pub platform: bool,
    /// Function 键是否按下。
    pub function: bool,
}

/// core 自有按键枚举；未知键归入 `Other`。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    /// 左方向键（向左平移，显示更早数据）。
    ArrowLeft,
    /// 右方向键（向右平移，显示更新数据）。
    ArrowRight,
    /// Home：跳到最左允许位置。
    Home,
    /// End：跳到最右自动跟随位置。
    End,
    /// PageUp：向左一屏。
    PageUp,
    /// PageDown：向右一屏。
    PageDown,
    /// 放大键（`+`/`=`）。
    Plus,
    /// 缩小键（`-`/`_`）。
    Minus,
    /// Escape：退出当前模式并清十字光标。
    Escape,
    /// Enter：P3 不消费；供 P4 参数弹窗提交使用。
    Enter,
    /// Backspace：P3 不消费；供 P4 参数弹窗编辑输入框使用。
    Backspace,
    /// Tab：P3 不消费；供 P4 参数弹窗切换输入框使用。
    Tab,
    /// Delete：P3 不消费（无 overlay）。
    Delete,
    /// 其它未知键。
    Other,
}

/// 输入事件；`pos` 为 scene-local 逻辑 px。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InputEvent {
    /// 指针按下。
    MouseDown {
        /// 指针位置，scene-local 逻辑 px。
        pos: Point,
        /// 按下的按钮。
        button: MouseButton,
        /// 修饰键快照；`platform` 为平台主修饰键（macOS Command / 其他平台 Ctrl）。
        modifiers: Modifiers,
    },
    /// 指针移动。
    MouseMove {
        /// 指针位置，scene-local 逻辑 px。
        pos: Point,
        /// 当前按住的按钮；悬停时为 `None`。
        pressed: Option<MouseButton>,
    },
    /// 指针松开。
    MouseUp {
        /// 指针位置，scene-local 逻辑 px。
        pos: Point,
        /// 松开的按钮。
        button: MouseButton,
    },
    /// 滚轮；`delta_y` 向上为负、向下为正（dy_spec），`delta_x` 仅保留。
    Wheel {
        /// 指针位置，scene-local 逻辑 px。
        pos: Point,
        /// 水平滚动量（P3 不消费）。
        delta_x: f64,
        /// 垂直滚动量（向上负、向下正）。
        delta_y: f64,
    },
    /// 键盘按键。
    Key {
        /// core 按键。
        key: Key,
        /// 修饰键快照。
        modifiers: Modifiers,
    },
    /// 指针离开图表区域。
    Leave,
    /// 窗口/图表失去焦点。
    FocusLost,
}

/// 交互状态；P3 只会进入 `Idle` / `Panning` / `Crosshair` 及其暂态。
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Interaction {
    /// 无交互（可能仍有 pending pan，见 `InteractionMachine::has_pending_pan`）。
    #[default]
    Idle,
    /// 左键拖动平移中；`start_pointer_x` / `start_right` 为按下时起点（逻辑 px / bar 索引）。
    Panning {
        /// 按下时的指针 x，scene-local 逻辑 px。
        start_pointer_x: f64,
        /// 按下时的视口 right（bar 索引）。
        start_right: f64,
    },
    /// P4 前向兼容的横向缩放（P3 不进入）。
    ScalingX {
        /// 锚点 x，scene-local 逻辑 px。
        anchor_x: f64,
    },
    /// P4 向前兼容的纵向缩放（P3 不进入）。
    ScalingY {
        /// pane id。
        pane: PaneId,
        /// 锚点 y，scene-local 逻辑 px。
        anchor_y: f64,
    },
    /// 十字光标悬停；`snapped_index` 为吸附后的 bar 下标（0 基）。
    Crosshair {
        /// 吸附后的 bar 下标（usize as i64，数据长度在现实范围可表示）。
        snapped_index: i64,
    },
    /// P6 overlay 多段式绘制中；`step` 为已放置的锚点数（1..anchor_count）。
    DrawingOverlay {
        /// overlay id。
        id: OverlayId,
        /// 已放置的锚点数。
        step: u8,
    },
    /// P6 overlay 拖动中；`anchor` 为 `Some(index)` 表示拖手柄，`None` 表示整体拖动。
    DraggingOverlay {
        /// overlay id。
        id: OverlayId,
        /// 手柄锚点下标；整体拖动为 `None`。
        anchor: Option<usize>,
    },
    /// Shift + 空白处拖动框选中；`start` 为按下时的指针位置。
    Marquee {
        /// 框选起点（scene-local 逻辑 px）。
        start: Point,
    },
}

/// 一次状态机调用的几何上下文。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InteractionContext {
    /// 绘图区矩形（scene-local 逻辑 px）；无效时事件不处理（data_changed 仍安全归一）。
    pub plot: Rect,
    /// 含 forming 的 bar 总数。
    pub series_len: usize,
}

/// 状态机输出：要交给 `ChartState::apply` 的动作列表与是否消费该事件。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InputOutcome {
    /// 按顺序应用的状态动作（已去重，不含无效/相同状态）。
    pub actions: Vec<Action>,
    /// 事件是否被状态机消费。
    pub consumed: bool,
}

/// 左键按下后尚未超过阈值的 pending pan。
#[derive(Clone, Copy, Debug)]
struct PendingPan {
    down: Point,
    start_right: f64,
    bar_width: f64,
}

/// 平移计算的起点参数：按下指针 x、按下时 right 与当时的 bar_width。
#[derive(Clone, Copy, Debug)]
struct PanAnchor {
    pointer_x: f64,
    start_right: f64,
    bar_width: f64,
}

/// P3 交互状态机；唯一输出是 `Action`，不直接改 `ChartState`。
#[derive(Clone, Debug, Default)]
pub struct InteractionMachine {
    pub(super) interaction: Interaction,
    pending_pan: Option<PendingPan>,
    pan_bar_width: f64,
    /// 多 pane `handle_layout` 手势起点的 pane plot（P3 `handle` 不使用）。
    pub(super) layout_gesture_plot: Option<Rect>,
    /// P6 多段式绘制会话（已放置首锚点，顺序等待其余锚点）。
    pub(super) overlay_draw: Option<super::overlay::OverlayDrawState>,
    /// P6 overlay 拖动会话（手柄或整体）。
    pub(super) overlay_drag: Option<super::overlay::OverlayDragState>,
    /// 活动框选矩形（已裁剪到主图 plot）；未达到拖动阈值或未进入框选时为 None。
    pub(super) marquee_rect: Option<Rect>,
    /// 被 `reset()` 丢弃但尚未从 `ChartState` 删除的草稿 id，下一次 overlay 事件清理。
    pub(super) stale_draft: Option<OverlayId>,
}

/// 点坐标是否有限。
fn valid_point(pos: Point) -> bool {
    pos.x.is_finite() && pos.y.is_finite()
}

/// 点是否位于矩形内（含边界），并要求坐标有限。
pub(super) fn point_in_rect(rect: Rect, pos: Point) -> bool {
    valid_point(pos)
        && pos.x >= rect.left()
        && pos.x <= rect.right()
        && pos.y >= rect.top()
        && pos.y <= rect.bottom()
}

/// 在给定视口下把指针 x 吸附到最近 bar 并夹到合法下标；不合法/非有限返回 `None`。
fn snap_to_index(viewport: &Viewport, ctx: &InteractionContext, pos: Point) -> Option<usize> {
    if !ctx.plot.is_valid()
        || ctx.series_len == 0
        || !point_in_rect(ctx.plot, pos)
        || !viewport.bar_width.is_finite()
        || viewport.bar_width <= 0.0
    {
        return None;
    }
    let raw = x_to_index(viewport, pos.x, ctx.plot).round();
    if !raw.is_finite() {
        return None;
    }
    let last = (ctx.series_len - 1) as f64;
    Some(raw.clamp(0.0, last) as usize)
}

impl InteractionMachine {
    /// 创建 Idle 状态机（等价于 `Default::default()`）。
    pub fn new() -> Self {
        Self::default()
    }

    /// 当前交互状态（可能为 Idle 而仍有 pending pan）。
    pub fn interaction(&self) -> Interaction {
        self.interaction
    }

    /// 当前 `Interaction` 是否为 `Idle`（不包含 pending pan 判断）。
    pub fn is_idle(&self) -> bool {
        matches!(self.interaction, Interaction::Idle)
    }

    /// 是否处于 `Panning`。
    pub fn is_panning(&self) -> bool {
        matches!(self.interaction, Interaction::Panning { .. })
    }

    /// 是否存在尚未越过 3px 阈值的左键 pending pan。
    pub fn has_pending_pan(&self) -> bool {
        self.pending_pan.is_some()
    }

    /// 是否存在活动中的左键指针会话（`Panning`、pending pan 或 overlay 绘制/拖动）。
    pub fn has_active_pointer_session(&self) -> bool {
        self.is_panning()
            || self.pending_pan.is_some()
            || self.overlay_draw.is_some()
            || self.overlay_drag.is_some()
            || matches!(self.interaction, Interaction::Marquee { .. })
    }

    /// 当前框选矩形（scene-local 逻辑 px）；未在框选拖动中时为 None。
    pub fn marquee_rect(&self) -> Option<Rect> {
        self.marquee_rect
    }

    /// 处理一个输入事件，返回要应用到 `ChartState` 的动作与 consumed 标志。
    ///
    /// 坐标为 scene-local 逻辑 px；非法/非有限坐标和无效 plot 不会 panic，也不会
    /// 产出非有限的 viewport 或 crosshair。
    pub fn handle(
        &mut self,
        state: &ChartState,
        ctx: &InteractionContext,
        event: InputEvent,
    ) -> InputOutcome {
        let mut out = InputOutcome::default();
        match event {
            InputEvent::MouseDown { pos, button, .. } => {
                self.on_mouse_down(state, ctx, pos, button, &mut out);
            }
            InputEvent::MouseMove { pos, pressed } => {
                self.on_mouse_move(state, ctx, pos, pressed, &mut out);
            }
            InputEvent::MouseUp { pos, button } => {
                self.on_mouse_up(state, ctx, pos, button, &mut out);
            }
            InputEvent::Wheel { pos, delta_y, .. } => {
                self.on_wheel(state, ctx, pos, delta_y, &mut out);
            }
            InputEvent::Key { key, .. } => {
                self.on_key(state, ctx, key, &mut out);
            }
            InputEvent::Leave | InputEvent::FocusLost => {
                self.on_leave(state, &mut out);
            }
        }
        out
    }

    /// 数据变更 / resize / 每次 prepaint 的 reconcile：auto_follow 时贴右，否则只 clamp。
    ///
    /// 不消费事件（`consumed = false`）。若 `ctx.series_len == 0` 或 plot 宽度非法，
    /// `clamp_viewport` 会把 right 归一为 0；调用方在没有有效 layout 时不应调用。
    /// `state.crosshair().index >= series_len` 时产出 `SetCrosshair(None)` 并把暂态
    /// reset 到 `Idle`。
    pub fn data_changed(&mut self, state: &ChartState, ctx: &InteractionContext) -> InputOutcome {
        let mut out = InputOutcome::default();
        let viewport = state.viewport();
        let len = ctx.series_len;
        let width = ctx.plot.width;
        let candidate = if state.auto_follow() {
            Viewport {
                right: auto_follow_right(
                    len,
                    viewport.bar_width,
                    width,
                    viewport.right_padding_ratio,
                ),
                ..viewport
            }
        } else {
            viewport
        };
        let next = clamp_viewport(candidate, len, width);
        out.actions.extend(Self::viewport_actions(state, next, ctx));

        if state
            .crosshair()
            .is_some_and(|crosshair| crosshair.index >= len)
        {
            out.actions.push(Action::SetCrosshair(None));
            self.reset();
            return out;
        }
        if matches!(
            self.interaction,
            Interaction::Crosshair { snapped_index }
                if snapped_index < 0 || snapped_index as usize >= len
        ) {
            self.reset();
        }
        out
    }

    /// 无几何上下文时清理暂态（pending pan / Interaction / 内部宽度），不触碰 `ChartState`。
    ///
    /// 需要同步清除 `ChartState` 的 crosshair 时，宿主应另产出 `SetCrosshair(None)`。
    pub fn reset(&mut self) {
        if let Some(draw) = self.overlay_draw.take() {
            // reset 没有 state 参数，不能产出 DeleteOverlay；记下 id，下一次 overlay
            // 上下文事件（或 ESC）时补发删除，避免草稿残留在 ChartState。
            if self.stale_draft.is_none() {
                self.stale_draft = Some(draw.id);
            }
        }
        self.overlay_drag = None;
        self.marquee_rect = None;
        self.interaction = Interaction::Idle;
        self.pending_pan = None;
        self.pan_bar_width = 0.0;
        self.layout_gesture_plot = None;
    }

    /// 清除 `reset()` 留下的待删除草稿标记。
    ///
    /// 调用方已自行恢复或删除草稿（例如取消 Overlay 编辑事务、工作区恢复替换全部对象）
    /// 时使用，避免后续 Overlay 事件误删同 id 的新对象。
    pub fn clear_stale_draft(&mut self) {
        self.stale_draft = None;
    }

    /// 比较 `next` 与当前状态，产出 `SetViewport` / `SetAutoFollow` 差异。
    ///
    /// `next` 先经 `clamp_viewport` 约束，保证不会发出非有限 viewport。
    fn viewport_actions(
        state: &ChartState,
        next: Viewport,
        ctx: &InteractionContext,
    ) -> Vec<Action> {
        let next = clamp_viewport(next, ctx.series_len, ctx.plot.width);
        let mut actions = Vec::new();
        if next != state.viewport() {
            actions.push(Action::SetViewport(next));
        }
        let auto = is_auto_follow(&next, ctx.series_len, ctx.plot.width);
        if auto != state.auto_follow() {
            actions.push(Action::SetAutoFollow(auto));
        }
        actions
    }

    /// 按当前状态下的指针位置更新 / 清除 crosshair，并同步 `Interaction`。
    fn update_crosshair(
        &mut self,
        state: &ChartState,
        ctx: &InteractionContext,
        pos: Point,
        out: &mut InputOutcome,
    ) {
        let viewport = state.viewport();
        if let Some(index) = snap_to_index(&viewport, ctx, pos) {
            let y = pos.y.clamp(ctx.plot.top(), ctx.plot.bottom());
            let target = CrosshairState { index, y };
            if state.crosshair() != Some(target) {
                out.actions.push(Action::SetCrosshair(Some(target)));
            }
            self.interaction = Interaction::Crosshair {
                snapped_index: index as i64,
            };
        } else {
            if state.crosshair().is_some() {
                out.actions.push(Action::SetCrosshair(None));
            }
            self.interaction = Interaction::Idle;
        }
    }

    /// 左键按下：在可用 plot 内且非空时记录 pending pan；Interaction 不变。
    pub(super) fn on_mouse_down(
        &mut self,
        state: &ChartState,
        ctx: &InteractionContext,
        pos: Point,
        button: MouseButton,
        out: &mut InputOutcome,
    ) {
        if button != MouseButton::Left
            || !ctx.plot.is_valid()
            || ctx.series_len == 0
            || !point_in_rect(ctx.plot, pos)
        {
            return;
        }
        if self.has_active_pointer_session() {
            out.consumed = true;
            return;
        }
        let viewport = state.viewport();
        self.pending_pan = Some(PendingPan {
            down: pos,
            start_right: viewport.right,
            bar_width: viewport.bar_width,
        });
        out.consumed = true;
    }

    /// 指针移动分发：按住左键进入拖动/阈值内吸附，松开按键时悬停。
    pub(super) fn on_mouse_move(
        &mut self,
        state: &ChartState,
        ctx: &InteractionContext,
        pos: Point,
        pressed: Option<MouseButton>,
        out: &mut InputOutcome,
    ) {
        match pressed {
            Some(MouseButton::Left) => self.on_left_drag(state, ctx, pos, out),
            None => self.on_hover(state, ctx, pos, out),
            Some(_) => {}
        }
    }

    /// 按住左键的移动：未到阈值只更新 crosshair；越阈进入 Panning。
    fn on_left_drag(
        &mut self,
        state: &ChartState,
        ctx: &InteractionContext,
        pos: Point,
        out: &mut InputOutcome,
    ) {
        if let Some(pending) = self.pending_pan {
            if !valid_point(pos) {
                out.consumed = true;
                return;
            }
            let distance = (pos.x - pending.down.x).hypot(pos.y - pending.down.y);
            if distance > DRAG_START_THRESHOLD_PX {
                self.pending_pan = None;
                self.pan_bar_width = pending.bar_width;
                self.interaction = Interaction::Panning {
                    start_pointer_x: pending.down.x,
                    start_right: pending.start_right,
                };
                self.emit_pan(
                    state,
                    ctx,
                    pos,
                    PanAnchor {
                        pointer_x: pending.down.x,
                        start_right: pending.start_right,
                        bar_width: pending.bar_width,
                    },
                    out,
                );
                if state.crosshair().is_some() {
                    out.actions.push(Action::SetCrosshair(None));
                }
                out.consumed = true;
            } else {
                self.update_crosshair(state, ctx, pos, out);
                out.consumed = true;
            }
            return;
        }

        if let Interaction::Panning {
            start_pointer_x,
            start_right,
        } = self.interaction
        {
            if !valid_point(pos) {
                out.consumed = true;
                return;
            }
            self.emit_pan(
                state,
                ctx,
                pos,
                PanAnchor {
                    pointer_x: start_pointer_x,
                    start_right,
                    bar_width: self.pan_bar_width,
                },
                out,
            );
            if state.crosshair().is_some() {
                out.actions.push(Action::SetCrosshair(None));
            }
            out.consumed = true;
        }
    }

    /// 由按下起点而非累计 dx 计算平移后视口，产出 viewport / auto_follow 动作。
    ///
    /// 使用 pending 记录的 `bar_width`（非法时退回当前 state 的宽度）；`clamp_viewport`
    /// 保证结果有限。
    fn emit_pan(
        &mut self,
        state: &ChartState,
        ctx: &InteractionContext,
        pos: Point,
        anchor: PanAnchor,
        out: &mut InputOutcome,
    ) {
        let width = if anchor.bar_width.is_finite() && anchor.bar_width > 0.0 {
            anchor.bar_width
        } else {
            state.viewport().bar_width
        };
        let right = anchor.start_right - (pos.x - anchor.pointer_x) / width;
        let candidate = Viewport {
            right,
            ..state.viewport()
        };
        let next = clamp_viewport(candidate, ctx.series_len, ctx.plot.width);
        out.actions.extend(Self::viewport_actions(state, next, ctx));
    }

    /// 悬停（无按键移动）：清 pending；在 plot 内吸附 crosshair，否则隐藏并回 Idle。
    fn on_hover(
        &mut self,
        state: &ChartState,
        ctx: &InteractionContext,
        pos: Point,
        out: &mut InputOutcome,
    ) {
        let was_active = !matches!(self.interaction, Interaction::Idle) || self.has_pending_pan();
        let had_crosshair = state.crosshair().is_some();
        self.pending_pan = None;
        self.pan_bar_width = 0.0;
        self.layout_gesture_plot = None;
        self.update_crosshair(state, ctx, pos, out);
        out.consumed =
            was_active || had_crosshair || !matches!(self.interaction, Interaction::Idle);
    }

    /// 左键松开：结束 pending / Panning，不因松手改 viewport。
    pub(super) fn on_mouse_up(
        &mut self,
        state: &ChartState,
        ctx: &InteractionContext,
        pos: Point,
        button: MouseButton,
        out: &mut InputOutcome,
    ) {
        if button != MouseButton::Left {
            return;
        }
        let was_panning = self.is_panning();
        let was_pending = self.pending_pan.is_some();
        if !was_panning && !was_pending {
            return;
        }
        out.consumed = true;
        self.pending_pan = None;
        self.pan_bar_width = 0.0;
        self.layout_gesture_plot = None;
        if was_panning {
            self.interaction = Interaction::Idle;
            if state.crosshair().is_some() {
                out.actions.push(Action::SetCrosshair(None));
            }
            return;
        }
        // pending 点击（未超阈值）：仍在 plot 内则保留/更新 crosshair，否则清除并 Idle。
        if snap_to_index(&state.viewport(), ctx, pos).is_some() {
            self.update_crosshair(state, ctx, pos, out);
        } else {
            self.interaction = Interaction::Idle;
            if state.crosshair().is_some() {
                out.actions.push(Action::SetCrosshair(None));
            }
        }
    }

    /// 滚轮：锚点缩放并重算 crosshair；pending / Panning 时忽略。
    pub(super) fn on_wheel(
        &mut self,
        state: &ChartState,
        ctx: &InteractionContext,
        pos: Point,
        delta_y: f64,
        out: &mut InputOutcome,
    ) {
        if !ctx.plot.is_valid()
            || ctx.series_len == 0
            || !point_in_rect(ctx.plot, pos)
            || !delta_y.is_finite()
            || delta_y == 0.0
            || self.has_active_pointer_session()
        {
            return;
        }
        let plot = ctx.plot;
        let viewport = state.viewport();
        let factor = (-delta_y * WHEEL_ZOOM_SENSITIVITY).exp();
        let next = clamp_viewport(
            zoom_at(&viewport, pos.x, factor, plot),
            ctx.series_len,
            plot.width,
        );
        out.actions.extend(Self::viewport_actions(state, next, ctx));

        if matches!(self.interaction, Interaction::Crosshair { .. }) {
            if let Some(index) = snap_to_index(&next, ctx, pos) {
                let y = pos.y.clamp(plot.top(), plot.bottom());
                let target = CrosshairState { index, y };
                // 滚轮按规格始终产出按新 viewport 重算后的 SetCrosshair（可能值相同，
                // 由 ChartState::apply 的相等判断决定是否 bump revision）。
                out.actions.push(Action::SetCrosshair(Some(target)));
                self.interaction = Interaction::Crosshair {
                    snapped_index: index as i64,
                };
            } else {
                if state.crosshair().is_some() {
                    out.actions.push(Action::SetCrosshair(None));
                }
                self.interaction = Interaction::Idle;
            }
        }
        out.consumed = true;
    }

    /// 键盘：Escape 清理；导航/缩放仅在可用非空 plot 且无指针会话时处理。
    pub(super) fn on_key(
        &mut self,
        state: &ChartState,
        ctx: &InteractionContext,
        key: Key,
        out: &mut InputOutcome,
    ) {
        if key == Key::Escape {
            self.reset();
            if state.crosshair().is_some() {
                out.actions.push(Action::SetCrosshair(None));
            }
            out.consumed = true;
            return;
        }
        if matches!(
            key,
            Key::Delete | Key::Other | Key::Enter | Key::Backspace | Key::Tab
        ) {
            return;
        }
        if !ctx.plot.is_valid() || ctx.series_len == 0 || self.has_active_pointer_session() {
            return;
        }

        let plot = ctx.plot;
        let viewport = state.viewport();
        let candidate = match key {
            Key::ArrowLeft => Viewport {
                right: viewport.right - KEYBOARD_PAN_FRACTION * plot.width / viewport.bar_width,
                ..viewport
            },
            Key::ArrowRight => Viewport {
                right: viewport.right + KEYBOARD_PAN_FRACTION * plot.width / viewport.bar_width,
                ..viewport
            },
            Key::PageUp => Viewport {
                right: viewport.right - plot.width / viewport.bar_width,
                ..viewport
            },
            Key::PageDown => Viewport {
                right: viewport.right + plot.width / viewport.bar_width,
                ..viewport
            },
            Key::Home => {
                let normalized = clamp_viewport(viewport, ctx.series_len, plot.width);
                let n_vis = plot.width / normalized.bar_width;
                let max_right =
                    (ctx.series_len - 1) as f64 + normalized.right_padding_ratio * n_vis;
                let min_right = ((1.0 - MAX_LEFT_BLANK_RATIO) * n_vis).min(max_right);
                Viewport {
                    right: min_right,
                    ..normalized
                }
            }
            Key::End => Viewport {
                right: auto_follow_right(
                    ctx.series_len,
                    viewport.bar_width,
                    plot.width,
                    viewport.right_padding_ratio,
                ),
                ..viewport
            },
            Key::Plus | Key::Minus => {
                let factor = if key == Key::Plus {
                    KEYBOARD_ZOOM_FACTOR
                } else {
                    1.0 / KEYBOARD_ZOOM_FACTOR
                };
                let anchor = plot.left() + plot.width / 2.0;
                zoom_at(&viewport, anchor, factor, plot)
            }
            Key::Escape | Key::Delete | Key::Other | Key::Enter | Key::Backspace | Key::Tab => {
                return;
            }
        };

        let next = clamp_viewport(candidate, ctx.series_len, plot.width);
        out.actions.extend(Self::viewport_actions(state, next, ctx));
        if state.crosshair().is_some() {
            out.actions.push(Action::SetCrosshair(None));
        }
        self.reset();
        out.consumed = true;
    }

    /// Leave / FocusLost：清暂态、crosshair 与 Interaction，consumed 恒为 true。
    pub(super) fn on_leave(&mut self, state: &ChartState, out: &mut InputOutcome) {
        self.reset();
        if state.crosshair().is_some() {
            out.actions.push(Action::SetCrosshair(None));
        }
        out.consumed = true;
    }
}
