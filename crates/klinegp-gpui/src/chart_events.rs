//! 图表状态事件与宿主监听器封装。
//!
//! 事件在 View 的统一状态/数据变更之后同步派发；未注册监听器时不做快照或比较。
//! 回调应快速返回，不应在回调内同步修改当前 View 或触发同 Entity 的重入更新。
//! P41：一个监听器可持有多个共享回调，按注册顺序同步广播；动态增删优先使用 View 的订阅 API。

use std::{
    fmt,
    ops::Range,
    sync::{Arc, Mutex, MutexGuard},
};

use klinegp_core::{
    Bar, ChartMarker, CrosshairState, MarkerId, Overlay, OverlayId, OverlayKind, Pane, PaneId,
    Viewport,
};
use smol_str::SmolStr;

use crate::realtime::RealtimeStatus;

/// 一次视口动作的类型；用于 [`ChartEvent::ViewportAction`]。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewportActionKind {
    /// 缩放动作。
    Zoom,
    /// 平移动作。
    Scroll,
}

/// 图表公开状态变化事件；只携带变化后的值，不携带 Entity 或可变引用。
///
/// 单次状态操作可能同时产生多个事件（例如新增 Overlay 同时改变对象列表与选择）；
/// View 按 `VisibleRangeChanged`、`CrosshairChanged`、`OverlaysChanged`、
/// `SelectionChanged`、`OverlayToolChanged`、`MarkersChanged`、
/// `MarkerInteractionChanged`、`RealtimeStatusChanged`、`PanesChanged`、
/// `HistoryChanged`、`ViewportAction`、`CandleBarClicked`、`PaneDividerDragged`
/// 的固定顺序派发状态批次。
/// `CustomHotkey`（枚举顺序位于 `PaneDividerDragged` 之后）在自定义热键命中时单独派发，
/// 不参与状态快照批次。
/// `OverlayTextEditRequested` 与 `OverlayTextEditClosed` 同样作为动作事件派发：
/// 请求只带当前文本，不修改图表状态；关闭事件排在本次提交产生的状态事件之后。
/// 同一次状态操作同时产生状态事件与动作事件时，状态事件在前、动作事件在后。
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum ChartEvent {
    /// 视口、自动跟随、主图可见数据范围或序列长度发生变化。
    ///
    /// `range` 使用 `PaneId(0)` 的可见范围（含现有 overscan）；尚无布局时为 `None`。
    /// `bar_count` 为当前 Series 的 bar 总数（含 forming）。
    VisibleRangeChanged {
        /// 当前横向视口。
        viewport: Viewport,
        /// 当前是否处于自动跟随右端状态。
        auto_follow: bool,
        /// 主图当前可见数据范围；尚未布局时为 None。
        range: Option<Range<usize>>,
        /// 当前 Series 的 bar 总数（含 forming）。
        bar_count: usize,
    },
    /// 十字光标吸附状态变化（含清除）。
    CrosshairChanged {
        /// 变化后的十字光标；`None` 表示已清除。
        crosshair: Option<CrosshairState>,
    },
    /// Overlay 列表、锚点、样式、锁定或显隐发生变化。
    ///
    /// 事件携带变化后的全部 Overlay 副本（含隐藏/锁定对象，保持原顺序）；
    /// 仅选择或活动工具变化不触发此事件。
    OverlaysChanged {
        /// 变化后的全部 Overlay。
        overlays: Vec<Overlay>,
    },
    /// 当前选中的 Overlay 变化（含取消选择）。
    SelectionChanged {
        /// 变化后的 primary 选中 id；`None` 表示无选择。
        selected_overlay: Option<OverlayId>,
        /// 变化后的全部选中 id（按 Overlay 绘制顺序）；空表示无选择。
        selected_overlays: Vec<OverlayId>,
    },
    /// 当前活动画线工具变化（含切回选择模式）。
    OverlayToolChanged {
        /// 变化后的活动工具；`None` 表示选择模式。
        tool: Option<OverlayKind>,
    },
    /// 事件标记列表实际变化（replace_markers / clear_markers）。
    MarkersChanged {
        /// 变化后的全部标记副本（宿主传入顺序）。
        markers: Vec<ChartMarker>,
    },
    /// 标记悬停预览或点击固定状态变化（含清理）。
    MarkerInteractionChanged {
        /// 变化后的悬停标记 id；`None` 表示没有悬停。
        hovered_marker: Option<MarkerId>,
        /// 变化后的固定标记 id；`None` 表示没有固定详情。
        active_marker: Option<MarkerId>,
    },
    /// 手动实时订阅状态变化（含失败与通道关闭）。
    RealtimeStatusChanged {
        /// 变化后的实时订阅状态。
        status: RealtimeStatus,
    },
    /// 窗格数量/顺序、任一窗格的 id/kind/height_ratio 或最大化状态实际变化时
    /// （忽略 `y_axes` 与仅 indicators 变化）。
    PanesChanged {
        /// 变化后的完整窗格配置（含隐藏窗格、价格轴与指标绑定），保持当前顺序。
        panes: Vec<Pane>,
        /// 变化后的最大化窗格；`None` 表示未最大化。
        maximized: Option<PaneId>,
    },
    /// Overlay 编辑历史的可撤销/可重做能力与栈深度变化（编辑、撤销、重做、清空或恢复）。
    ///
    /// 能力位只报告历史栈是否非空，不包含参数弹窗、文本编辑或指针手势等临时门禁。
    HistoryChanged {
        /// 是否存在可撤销历史条目。
        can_undo: bool,
        /// 是否存在可重做历史条目。
        can_redo: bool,
        /// 可撤销条目数。
        undo_depth: usize,
        /// 可重做条目数。
        redo_depth: usize,
    },
    /// 一次缩放/平移动作实际改变视口后（在 `VisibleRangeChanged` 之后），`kind` 区分动作。
    ViewportAction {
        /// 动作所属的窗格。
        pane: PaneId,
        /// 动作类型（缩放或平移）。
        kind: ViewportActionKind,
        /// 动作完成后的横向视口。
        viewport: Viewport,
    },
    /// 主图蜡烛被用户单击（未拖动、未命中 Overlay/标记/控件）时。
    CandleBarClicked {
        /// 命中的主图价格窗格。
        pane: PaneId,
        /// 命中蜡烛在序列中的下标（含 forming）。
        data_index: usize,
        /// 命中的 bar 副本。
        bar: Bar,
    },
    /// 用户结束一次窗格分隔条拖动时。
    PaneDividerDragged {
        /// 被拖动分隔条的索引（`i` 表示 pane `i` 与 `i+1` 之间）。
        divider_index: usize,
        /// 分隔条左侧（上方）的 pane。
        left: PaneId,
        /// 分隔条右侧（下方）的 pane。
        right: PaneId,
    },
    /// 用户按下已注册的自定义快捷键组合且未被模态或显式内置绑定消费时。
    CustomHotkey {
        /// 应用自定义动作标识。
        id: SmolStr,
    },
    /// 恢复路径（宿主模态回写）下请求宿主编辑指定文本类 Overlay。
    ///
    /// 携带进入编辑时的文本；View 不创建内联输入框、不消费字符输入，等待宿主调用
    /// `commit_overlay_text_edit` 或 `cancel_overlay_text_edit` 结束本次编辑。
    OverlayTextEditRequested {
        /// 进入编辑的文本类 Overlay。
        overlay: OverlayId,
        /// 进入编辑时的当前文本。
        current_text: String,
    },
    /// 一次文本编辑会话结束（提交、取消或对象失效/工作区恢复导致自动取消）。
    OverlayTextEditClosed {
        /// 本次编辑会话的对象。
        overlay: OverlayId,
        /// 是否按宿主提交写回了文本；取消/自动取消/同值关闭为 false。
        committed: bool,
    },
}

/// 动态事件订阅的稳定 ID；由对应 `ChartEventListener` 单调分配，移除后不复用。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChartEventSubscriptionId(u64);

type EventHandlerFn = Arc<dyn Fn(&ChartEvent) + Send + Sync>;

#[derive(Default)]
struct EventListenerState {
    next_id: u64,
    handlers: Vec<(ChartEventSubscriptionId, EventHandlerFn)>,
}

#[derive(Clone, Default)]
struct SharedListener {
    state: Arc<Mutex<EventListenerState>>,
}

impl SharedListener {
    fn lock(&self) -> MutexGuard<'_, EventListenerState> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// 可克隆的图表事件监听器。
///
/// 未注册回调时为空，派发不做任何事；同一监听器的克隆共享回调表，因此在克隆上
/// 增删回调会影响已安装到 View 的副本。`with_handler` 仍创建只含一个回调的新监听器，
/// 不修改原监听器或其克隆。回调按注册顺序同步执行，相等性按共享表身份比较（两个空监听器也相等）。
/// `Debug` 只输出回调数量，不泄露闭包内部状态。
#[derive(Clone, Default)]
pub struct ChartEventListener {
    shared: SharedListener,
}

impl ChartEventListener {
    /// 空监听器：不接收事件。
    pub fn new() -> Self {
        Self::default()
    }

    /// 链式创建只含这一个回调的新监听器；不修改原监听器/克隆中的已有回调。
    pub fn with_handler<F>(self, handler: F) -> Self
    where
        F: Fn(&ChartEvent) + Send + Sync + 'static,
    {
        let fresh = Self::new();
        let _ = fresh.add_handler(handler);
        fresh
    }

    /// 追加一个回调并返回其订阅 ID；克隆共享同一回调表。
    ///
    /// 相同回调多次追加会得到不同 ID 并分别调用。回调内可安全调用本监听器的
    /// 增删方法，派发使用调用开始时的快照，本轮不会看到回调自身新加/移除的项。
    pub fn add_handler<F>(&self, handler: F) -> ChartEventSubscriptionId
    where
        F: Fn(&ChartEvent) + Send + Sync + 'static,
    {
        let mut state = self.shared.lock();
        state.next_id = state.next_id.wrapping_add(1);
        if state.next_id == 0 {
            state.next_id = 1;
        }
        let id = ChartEventSubscriptionId(state.next_id);
        state.handlers.push((id, Arc::new(handler)));
        id
    }

    /// 按 ID 移除回调；ID 未知或已移除返回 false。
    pub fn remove_handler(&self, id: ChartEventSubscriptionId) -> bool {
        let mut state = self.shared.lock();
        let Some(index) = state
            .handlers
            .iter()
            .position(|(candidate, _)| *candidate == id)
        else {
            return false;
        };
        state.handlers.remove(index);
        true
    }

    /// 移除全部回调并返回移除数量；下一步订阅 ID 仍单调递增、不复用。
    pub fn clear_handlers(&self) -> usize {
        let mut state = self.shared.lock();
        let count = state.handlers.len();
        state.handlers.clear();
        count
    }

    /// 当前已注册回调数量。
    pub fn handler_count(&self) -> usize {
        self.shared.lock().handlers.len()
    }

    /// 是否至少注册了一个回调。
    pub fn has_handler(&self) -> bool {
        !self.shared.lock().handlers.is_empty()
    }

    /// 同步派发一个事件；空监听器为空操作，否则按注册顺序调用快照中的每个回调。
    pub fn dispatch(&self, event: &ChartEvent) {
        let handlers: Vec<EventHandlerFn> = {
            let state = self.shared.lock();
            state
                .handlers
                .iter()
                .map(|(_, handler)| Arc::clone(handler))
                .collect()
        };
        for handler in handlers {
            handler(event);
        }
    }
}

impl fmt::Debug for ChartEventListener {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ChartEventListener")
            .field("handler", &self.has_handler())
            .field("handler_count", &self.handler_count())
            .finish()
    }
}

impl PartialEq for ChartEventListener {
    fn eq(&self, other: &Self) -> bool {
        if Arc::ptr_eq(&self.shared.state, &other.shared.state) {
            return true;
        }
        !self.has_handler() && !other.has_handler()
    }
}

impl Eq for ChartEventListener {}
