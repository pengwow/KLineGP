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
    ChartMarker, CrosshairState, MarkerId, Overlay, OverlayId, OverlayKind, Viewport,
};

use crate::realtime::RealtimeStatus;

/// 图表公开状态变化事件；只携带变化后的值，不携带 Entity 或可变引用。
///
/// 单次操作可能同时产生多个事件（例如新增 Overlay 同时改变对象列表与选择）；
/// View 按 `VisibleRangeChanged`、`CrosshairChanged`、`OverlaysChanged`、
/// `SelectionChanged`、`OverlayToolChanged`、`MarkersChanged`、
/// `MarkerInteractionChanged`、`RealtimeStatusChanged` 的固定顺序派发。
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
        /// 变化后的选中 id；`None` 表示无选择。
        selected_overlay: Option<OverlayId>,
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
