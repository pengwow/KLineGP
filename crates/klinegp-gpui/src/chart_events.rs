//! 图表状态事件与宿主监听器封装。
//!
//! 事件在 View 的统一状态/数据变更之后同步派发；未注册监听器时不做快照或比较。
//! 回调应快速返回，不应在回调内同步修改当前 View 或触发同 Entity 的重入更新。

use std::{fmt, ops::Range, sync::Arc};

use klinegp_core::{CrosshairState, Overlay, OverlayId, OverlayKind, Viewport};

/// 图表公开状态变化事件；只携带变化后的值，不携带 Entity 或可变引用。
///
/// 单次操作可能同时产生多个事件（例如新增 Overlay 同时改变对象列表与选择）；
/// View 按 `VisibleRangeChanged`、`CrosshairChanged`、`OverlaysChanged`、
/// `SelectionChanged`、`OverlayToolChanged` 的固定顺序派发。
#[derive(Clone, Debug, PartialEq)]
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
}

type EventHandlerFn = Arc<dyn Fn(&ChartEvent) + Send + Sync>;

/// 可克隆的图表事件监听器。
///
/// 未设置回调时为空，派发不做任何事；闭包通过 `Arc` 共享，相等性按指针身份比较。
/// `Debug` 只输出是否已设置回调，不泄露闭包内部状态。
#[derive(Clone, Default)]
pub struct ChartEventListener {
    handler: Option<EventHandlerFn>,
}

impl ChartEventListener {
    /// 空监听器：不接收事件。
    pub fn new() -> Self {
        Self::default()
    }

    /// 链式设置事件回调；回调接收只读事件引用，且必须 `Send + Sync + 'static`。
    pub fn with_handler<F>(mut self, handler: F) -> Self
    where
        F: Fn(&ChartEvent) + Send + Sync + 'static,
    {
        self.handler = Some(Arc::new(handler));
        self
    }

    /// 是否设置了回调。
    pub fn has_handler(&self) -> bool {
        self.handler.is_some()
    }

    /// 同步派发一个事件；空监听器为空操作。
    pub fn dispatch(&self, event: &ChartEvent) {
        if let Some(handler) = self.handler.as_ref() {
            handler(event);
        }
    }
}

impl fmt::Debug for ChartEventListener {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ChartEventListener")
            .field("handler", &self.handler.is_some())
            .finish()
    }
}

impl PartialEq for ChartEventListener {
    fn eq(&self, other: &Self) -> bool {
        match (&self.handler, &other.handler) {
            (None, None) => true,
            (Some(left), Some(right)) => Arc::ptr_eq(left, right),
            _ => false,
        }
    }
}

impl Eq for ChartEventListener {}
