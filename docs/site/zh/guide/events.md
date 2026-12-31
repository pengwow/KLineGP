---
title: 事件
description: 16 个 ChartEvent 变体（10 个状态批次事件、手势/动作事件、CustomHotkey 与两个宿主模态文本编辑事件）、固定派发顺序、ChartEventListener 与动态订阅基线语义。
---

# 事件

KLineGP 通过 16 个 `ChartEvent` 变体通知宿主代码。其中 10 个变体报告公开状态变化并组成固定顺序的状态批次，在 View 应用变化后同步派发，使回调观察到一致的公开状态快照。`ViewportAction`、`CandleBarClicked` 与 `PaneDividerDragged` 是追加在状态事件之后的手势/动作事件；`CustomHotkey` 在自定义热键匹配时单独派发；`OverlayTextEditRequested` 与 `OverlayTextEditClosed` 闭合宿主模态文本编辑链路。事件只携带公开值，绝不包含 Entity 或可变引用。`ChartEvent` 是 `#[non_exhaustive]`，crate 之外的 `match` 必须包含 `_` 回退分支。

## 事件模型

- `ChartEvent` 负载只包含公开值：状态事件携带变化后的状态值；`CustomHotkey` 携带绑定动作 `id`（`SmolStr`，由 `klinegp` 与 `klinegp-gpui` 重导出）。它绝不包含 `KLineChartView`、Entity 句柄或可变引用。
- 一次操作可能产生多个事件（例如新增 Overlay 同时改变列表与选择），它们按固定顺序派发。
- 没有注册任何监听器回调时，View 不做快照也不做比较，空闲路径没有额外开销。
- 状态批次事件只在真实变化后发出：设置相同值或无效果请求不会产生事件。动作事件（`CustomHotkey`、`OverlayTextEditRequested`、`OverlayTextEditClosed`）是通知，在触发操作时发出，不比较状态快照。

## 事件

| 变体 | 负载 | 触发时机 |
|---|---|---|
| `VisibleRangeChanged` | `{ viewport: Viewport, auto_follow: bool, range: Option<Range<usize>>, bar_count: usize }` | 视口、自动跟随标志、主图可见范围或序列长度发生变化。`range` 是 `PaneId(0)` 含 overscan 的可见范围，尚未布局时为 `None`；`bar_count` 含 forming bar。 |
| `CrosshairChanged` | `{ crosshair: Option<CrosshairState> }` | 吸附后的十字光标状态变化，包括清为 `None`。 |
| `OverlaysChanged` | `{ overlays: Vec<Overlay> }` | Overlay 列表、锚点、样式、文本、锁定或显隐变化。负载按绘制顺序复制全部 Overlay（含隐藏与锁定对象）。仅选择或活动工具变化不触发。 |
| `SelectionChanged` | `{ selected_overlay: Option<OverlayId>, selected_overlays: Vec<OverlayId> }` | primary 或多选变化（含取消选择）。`selected_overlays` 按绘制顺序排列，`selected_overlay` 是 primary id。 |
| `OverlayToolChanged` | `{ tool: Option<OverlayKind> }` | 活动画线工具变化，包括回到选择模式（`None`）。 |
| `MarkersChanged` | `{ markers: Vec<ChartMarker> }` | 经 `replace_markers` 或 `clear_markers` 实际改变标记列表。负载按宿主顺序复制全部标记。 |
| `MarkerInteractionChanged` | `{ hovered_marker: Option<MarkerId>, active_marker: Option<MarkerId> }` | 标记悬停预览或固定详情状态变化，包括清理，以及 `PreviousMarker`/`NextMarker` 键盘导航选中 active 标记。 |
| `RealtimeStatusChanged` | `{ status: RealtimeStatus }` | 实时订阅状态实际变化：启动/停止、订阅成功/失败、通道关闭，或由加载、切换、数据替换触发的自动清理。每次实际状态变化只发一次。 |
| `PanesChanged` | `{ panes: Vec<Pane>, maximized: Option<PaneId> }` | 配置的窗格布局实际变化。比较窗格数量与顺序、各窗格的 `id`、`kind`、`height_ratio` 以及最大化窗格；仅 `y_axes` 或 `indicators` 变化不触发。`panes` 始终是完整配置布局（即使有窗格最大化），`maximized` 单独报告临时最大化窗格。 |
| `HistoryChanged` | `{ can_undo: bool, can_redo: bool, undo_depth: usize, redo_depth: usize }` | 编辑、撤销、重做、清空历史或工作区恢复后，Overlay 编辑历史的可用性或栈深度变化。能力位只报告栈是否非空，不包含参数弹窗、文本编辑或指针手势等临时门禁。 |
| `ViewportAction` | `{ pane: PaneId, kind: ViewportActionKind, viewport: Viewport }` | 一次缩放/平移动作实际改变横向视口。在状态事件之后（`VisibleRangeChanged` 之后）派发，每个动作一次。`ViewportActionKind` 为 `{ Zoom, Scroll }`。 |
| `CandleBarClicked` | `{ pane: PaneId, data_index: usize, bar: Bar }` | 用户左键单击主图蜡烛：按下与松开须在 `DRAG_START_THRESHOLD_PX`（3 逻辑 px）内命中同一主图蜡烛槽位与窗格。`data_index` 含 forming bar，`bar` 与事件时当前 `Series` 一致。空白区域、坐标轴、其他窗格、图例/Overlay/标记/工具栏/弹窗/浮层命中、分隔条以及活动 Overlay 工具或会话均不派发。 |
| `PaneDividerDragged` | `{ divider_index: usize, left: PaneId, right: PaneId }` | 用户结束窗格分隔条拖动（鼠标松开、结束拖动的鼠标离开或失焦）。每次拖动恰好一次；`divider_index` 与 `resizing_divider()` 一致，`left` / `right` 是拖动开始时的相邻窗格 id。拖动期间不派发 `PanesChanged`；结束时仅当比例实际变化才先派发 `PanesChanged`，再派发 `PaneDividerDragged`。 |
| `CustomHotkey` | `{ id: SmolStr }` | `CustomHotkeyBinding`（`with_custom_binding`）组合匹配且未被模态/`with_binding` 消费。单独派发，不属于状态快照批次。 |
| `OverlayTextEditRequested` | `{ overlay: OverlayId, current_text: String }` | 宿主模态文本编辑恢复路径对当前存在、可见、未锁定的文本类 Overlay 进入编辑（`begin_overlay_text_edit` 或双击）。View 等待宿主调用 `commit_overlay_text_edit` 或 `cancel_overlay_text_edit`，不创建内联编辑器。 |
| `OverlayTextEditClosed` | `{ overlay: OverlayId, committed: bool }` | 文本编辑会话结束。仅提交成功且文本发生变化时 `committed: true`；取消、同值提交、Escape、点击外部、对象删除/隐藏/锁定与工作区恢复均为 `committed: false`。每次会话恰好一次，并排在同一操作产生的状态事件之后。 |

## 派发顺序与规则

- 固定状态批次顺序为 `VisibleRangeChanged` → `CrosshairChanged` → `OverlaysChanged` → `SelectionChanged` → `OverlayToolChanged` → `MarkersChanged` → `MarkerInteractionChanged` → `RealtimeStatusChanged` → `PanesChanged` → `HistoryChanged`。
- `ViewportAction`、`CandleBarClicked`、`PaneDividerDragged`、`OverlayTextEditRequested` 与 `OverlayTextEditClosed` 是追加在同一操作状态事件之后的动作事件（提交时为 `HistoryChanged`、`OverlaysChanged`，随后是 `OverlayTextEditClosed { committed: true }`）。`CustomHotkey` 在 `with_custom_binding` 热键匹配时单独派发。
- 拖动窗格分隔条期间不派发 `PanesChanged`。用户松开、结束拖动的鼠标离开或失焦时，仅当比例变化才先派发 `PanesChanged`，随后恰好一次 `PaneDividerDragged`；无位移的松开只派发 `PaneDividerDragged`。程序化结束或取消结束拖动但不派发 `PaneDividerDragged`。
- 文本编辑等待宿主回写期间，Escape/点击外部会取消并派发一次 `OverlayTextEditClosed { committed: false }`；失焦保留编辑态以便宿主模态提交或取消，其他手势被阻止。对象删除、隐藏或锁定会在结果 `OverlaysChanged`/`SelectionChanged` 同批取消编辑。成功的工作区恢复清空编辑历史，按需派发 `HistoryChanged`、`OverlaysChanged`/`SelectionChanged`，最后在存在待处理编辑时派发 `OverlayTextEditClosed { committed: false }`。失败的恢复不改变状态也不派发事件。
- 派发是同步的，按监听器注册顺序广播到 `subscribe_chart_events` 订阅和 `ChartEventListener` 回调，包括 `CustomHotkey`。
- 回调应快速返回，且不得在回调内同步修改当前 View 或触发同一 Entity 的重入更新。
- 事件快照只保存标记修订号与悬停/固定标记 id，因此宿主从未调用 `replace_markers` 时不会收到标记事件。

## 标记、键盘导航与联动视图

- 0.8.0 保留同样的 16 个 `ChartEvent` 变体。`MarkersChanged` 携带完整的 `ChartMarker` 值，因此其负载包含新的 `pane` 字段与 `style` `{ color, shape }`；不存在新的标记事件类型。
- 键盘标记导航（`HotkeyAction::PreviousMarker` / `NextMarker`，默认 `[`/`]`）选中 active 标记、清除悬停，并通过正常状态批次路径恰好派发一次 `MarkerInteractionChanged`。它从不派发 `MarkersChanged`、`SelectionChanged`、`ViewportAction` 或 `HistoryChanged`；没有可导航目标时按键不被消费，也不派发任何事件。没有 `MarkerDetail` 的标记永远不会成为导航目标。
- `ChartLinkGroup` 不新增事件变体。本地视口或十字光标变化后，源视图先完成自身状态更新并派发自身事件；组内同伴随后通过正常内部路径应用联动状态，并各自像本地变化一样派发既有的 `VisibleRangeChanged` / `CrosshairChanged` 事件（一轮联动中的视口与十字光标变化合并为一个状态批次，`VisibleRangeChanged` 在 `CrosshairChanged` 之前）。联动应用从不派发 `ViewportAction`，从不向源视图回播，也绝不触发反馈循环。
- 联动状态不携带在事件负载中：`ChartLinkGroup` 是宿主侧句柄（不序列化、不在 `workspace_store` 中、不是 `ChartEvent` 的一部分）。同伴的事件在源视图操作期间同步派发，因此既有规则适用：回调不得同步修改视图或触发同一实体的重入更新。
- TUI 没有 `HotkeyAction` 标记导航，也没有 `ChartLinkGroup`；两者都不改变终端渲染器中的事件集合。

## 监听器与订阅

`ChartEventListener` 是可克隆的回调表。克隆共享同一张表，因此在克隆上增删回调会影响已安装到 View 的副本。`with_handler` 是例外：它构造只包含该回调的新监听器，不修改原监听器及其克隆。

| 方法 | 行为 |
|---|---|
| `ChartEventListener::new()` | 创建不接收任何事件的空监听器。 |
| `with_handler(handler)` | 返回只包含该回调的新监听器；原监听器及克隆不变。 |
| `add_handler(handler)` | 追加一个 `Fn(&ChartEvent) + Send + Sync` 回调并返回其 `ChartEventSubscriptionId`。相同回调注册两次会得到不同 id 并调用两次。 |
| `remove_handler(id)` | 移除一个回调；未知或已移除的 id 返回 `false`。 |
| `clear_handlers()` | 移除全部回调并返回移除数量。订阅 id 保持单调递增且永不复用。 |
| `handler_count()` | 当前注册的回调数量。 |
| `has_handler()` | 是否至少注册了一个回调。 |
| `dispatch(&ChartEvent)` | 同步向回调快照派发一个事件；空监听器为空操作。 |

View 在这些原语之上封装了同时维护事件基线的订阅 API：

| View 方法 | 行为 |
|---|---|
| `event_listener()` | 返回当前监听器引用。 |
| `set_event_listener(listener)` | 安装、替换或清除监听器；同一共享表或同样为空的监听器已安装时返回 `false`。新安装的非空监听器以当前状态为基线，不追溯历史。 |
| `subscribe_chart_events(handler)` | 向 View 监听器追加一个回调并返回 `ChartEventSubscriptionId`。首个回调安装时建立基线。 |
| `unsubscribe_chart_events(id)` | 移除一个订阅；未知 id 返回 `false`。移除最后一个回调时丢弃基线。 |
| `clear_chart_event_subscriptions()` | 移除 View 上全部回调并返回移除数量；丢弃基线。 |
| `chart_event_subscription_count()` | 当前注册在 View 上的回调数量。 |

- 安装监听器或添加第一个订阅时以当前状态为基线，不重放历史变化。
- 移除最后一个回调会丢弃基线；下一次订阅从当时状态开始，不补发空窗期间的变化。
- 动态增删优先使用 View 订阅 API，而不是修改 `event_listener()` 返回的共享监听器（绕过基线重置）。
- 订阅 id 由监听器单调分配，移除后永不复用，且只对发放它的监听器有意义。

```rust
let subscription = view.subscribe_chart_events(|event| {
    match event {
        ChartEvent::CrosshairChanged { .. } => {
            // Read public chart state; do not mutate the view inside the callback.
        }
        ChartEvent::HistoryChanged { can_undo, .. } => {
            println!("can undo: {can_undo}");
        }
        ChartEvent::OverlayTextEditRequested { overlay, current_text } => {
            // Open the host modal with current_text and later call commit/cancel.
            println!("edit {overlay:?}: {current_text}");
        }
        ChartEvent::CustomHotkey { id } => {
            // Standalone application hotkey event; id is a SmolStr.
            println!("custom hotkey: {id}");
        }
        _ => {} // ChartEvent is #[non_exhaustive]; keep a wildcard arm outside its crate.
    }
});

view.unsubscribe_chart_events(subscription);
```

## 限制

- `ChartEvent` 共 16 个变体，0.8.0 保持不变：10 个状态批次事件、3 个手势/动作事件（`ViewportAction`、`CandleBarClicked`、`PaneDividerDragged`）、`CustomHotkey` 以及两个宿主模态文本编辑事件。没有更细交互、主题变化、指标更新、标记导航、联动状态或链接组成员关系的独立事件域。
- 不支持优先级、条件过滤、防抖或异步队列；回调在派发调用期间同步执行。
- 不支持通配订阅：回调会收到全部事件，需自行匹配关心的变体。
- 事件负载只包含公开状态值，不暴露 View、场景或可变句柄。
- 回调不得修改 View 或同步触发重入更新；此类工作应安排到后续帧。

## 相关链接

- [嵌入](embedding.md) — 挂载 View、接入事件监听器并连接宿主状态。
- [事件标记](markers.md) — 标记数据、窗格、形状、键盘导航与两个标记事件变体。
- [画线与覆盖物](overlays.md) — 驱动 `OverlaysChanged`、`SelectionChanged`、`HistoryChanged`、`OverlayTextEditRequested` 与 `OverlayTextEditClosed` 的 Overlay 操作。
- [View API 速查](api-view.md) — 分组视图参考中的事件订阅方法。
