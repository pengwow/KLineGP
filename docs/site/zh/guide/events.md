---
title: 事件
description: 十三类 ChartEvent 变体（十二类状态批次事件加 CustomHotkey）的负载、固定派发顺序、ChartEventListener 与动态订阅基线语义。
---

# 事件

KLineGP 通过 13 个 `ChartEvent` 变体通知宿主代码。其中 12 个报告公开状态变化，构成固定顺序的状态批次，在视图应用变化后同步派发，回调观察到的是公开状态的一致快照。第 13 个变体 `CustomHotkey { id: SmolStr }` 是动作事件，在自定义热键命中时单独派发。事件只携带公开值，从不携带实体或可变引用。`ChartEvent` 标记了 `#[non_exhaustive]`，在其所属 crate 之外写 `match` 时必须保留 `_` 兜底分支。

## 事件模型

- `ChartEvent` 负载只包含公开值：状态事件携带变化后的状态值，`CustomHotkey` 携带绑定的动作 `id`（`SmolStr`，由 `klinegp` 和 `klinegp-gpui` 重导出）；从不携带 `KLineChartView`、实体句柄或可变引用。
- 一次操作可能产生多个事件（例如新增 Overlay 会同时改变列表与选择），它们按固定顺序派发。
- 没有注册监听回调时，视图不做快照也不做比较，因此空闲路径没有额外开销。
- 状态批次事件只在真实变化后发出：设置相等的值或发起不改变状态的请求（桌面窗口内的 `ToggleFullscreen`、非 Web 构建的 `RedrawCanvas`）不产生任何事件。`CustomHotkey` 是纯动作通知，每次命中自定义热键都会发出，不经过状态快照比较。

## 事件

| 变体 | 负载 | 触发时机 |
|---|---|---|
| `VisibleRangeChanged` | `{ viewport: Viewport, auto_follow: bool, range: Option<Range<usize>>, bar_count: usize }` | 视口、自动跟随、主图可见范围或序列长度变化。`range` 是 `PaneId(0)` 的可见范围（含 overscan），尚未布局时为 `None`；`bar_count` 包含 forming bar。 |
| `CrosshairChanged` | `{ crosshair: Option<CrosshairState> }` | 吸附的十字光标状态变化，包括被清除为 `None`。 |
| `OverlaysChanged` | `{ overlays: Vec<Overlay> }` | Overlay 列表、锚点、样式、锁定或显隐变化。负载是全部 Overlay 的副本（含隐藏与锁定对象），保持宿主顺序。仅选择或活动工具变化不触发。 |
| `SelectionChanged` | `{ selected_overlay: Option<OverlayId> }` | 选中的 Overlay 变化，包括取消选择。 |
| `OverlayToolChanged` | `{ tool: Option<OverlayKind> }` | 活动画线工具变化，包括回到选择模式（`None`）。 |
| `MarkersChanged` | `{ markers: Vec<ChartMarker> }` | 通过 `replace_markers` 或 `clear_markers` 实际改变了标记列表。负载是全部标记的副本，保持宿主顺序。 |
| `MarkerInteractionChanged` | `{ hovered_marker: Option<MarkerId>, active_marker: Option<MarkerId> }` | 悬停预览或点击固定状态变化，包括被清理。 |
| `RealtimeStatusChanged` | `{ status: RealtimeStatus }` | 实时订阅状态实际发生变化：启动或停止、订阅成功或失败、更新通道关闭，或由加载、切换、替换数据触发的自动清理。每次实际状态变化只派发一次。 |
| `PanesChanged` | `{ panes: Vec<Pane>, maximized: Option<PaneId> }` | 配置的窗格布局实际变化。比较窗格数量与顺序、每个窗格的 `id`、`kind` 与 `height_ratio`，以及最大化窗格；仅 `y_axes` 或 `indicators` 变化不触发。`panes` 是完整配置布局（最大化时仍为完整布局），`maximized` 单独报告临时的最大化窗格。由 `create_indicator_pane` / `create_registered_indicator_pane`、成功的 `set_pane_height_ratio`、`remove_indicator`（含自动移除指标窗格）、`remove_pane`、`set_pane_maximized` 触发，并在分隔条拖动结束且比例实际变化时触发。 |
| `ViewportAction` | `{ pane: PaneId, kind: ViewportActionKind, viewport: Viewport }` | 缩放或平移动作实际改变了横向视口。在状态事件之后（`VisibleRangeChanged` 之后）派发，每次动作一个事件。`ViewportActionKind` 为 `{ Zoom, Scroll }`：滚轮缩放为指针命中的可见窗格上的 `Zoom`；键盘 `Plus`/`Minus` 为 `Zoom`，左/右方向键 / `PageUp` / `PageDown` / `Home` / `End` 为生效布局第一个可见窗格上的 `Scroll`；左键拖动平移为按下时所在窗格上的 `Scroll`，即使指针跨过窗格（缺失时回退到命中窗格）；程序化 `zoom_at_*` 为 `Zoom`，`scroll_*` / `scroll_to_real_time` 为 `Scroll`，窗格为显式传入的窗格或生效布局的第一个可见窗格。`set_viewport` 从不触发它；无操作、无效目标、禁用开关与 plot 外输入不派发；仅 `auto_follow` 变化不算视口动作。 |
| `CandleBarClicked` | `{ pane: PaneId, data_index: usize, bar: Bar }` | 用户左键单击主图蜡烛：主图价格窗格必须可见，按下与松开必须命中同一主图蜡烛槽位与窗格，且指针移动不超过 `DRAG_START_THRESHOLD_PX`（3 逻辑 px）。`data_index` 是 `[0, len)` 内四舍五入的蜡烛槽位下标（不夹取），包含 forming bar；`bar` 在事件时从当前 `Series` 读取，与 `Series::get(data_index)` 一致。空白区域、右侧留白、价格轴、其他窗格、图例命中、Overlay 命中、活动的 Overlay 工具或会话、标记气泡、Overlay 工具栏、指标参数弹窗、分组菜单、样式面板及其弹窗、重试横幅、分隔条、活动标记以及主图隐藏均不派发。禁用缩放或滚动不会取消点击通知。 |
| `PaneDividerDragged` | `{ divider_index: usize, left: PaneId, right: PaneId }` | 用户结束一次窗格分隔条拖动（鼠标松开、结束拖动的鼠标离开或失焦）。每次拖动只派发一次；`divider_index` 与 `resizing_divider()` 一致，`left` / `right` 为拖动开始时相邻窗格的 id。拖动中不派发 `PanesChanged`；结束时，仅当比例实际变化才先派发 `PanesChanged`，随后 `PaneDividerDragged`。无位移的松开只派发 `PaneDividerDragged`；程序化结束或取消不派发它。 |
| `CustomHotkey` | `{ id: SmolStr }` | 命中 `CustomHotkeyBinding`（`with_custom_binding`）绑定的组合键（未被模态界面或 `with_binding` 消费）。单独派发，不属于状态快照批次。 |

## 派发顺序与规则

- 状态批次的固定顺序为 `VisibleRangeChanged` → `CrosshairChanged` → `PriceScaleChanged` → `VisibleBarsChanged` → `OverlaysChanged` → `MarkersChanged` → `IndicatorReplaced` → `IndicatorRemoved` → `PaneDividerDragged` → `SelectionChanged` → `CrosshairClickChanged`（12 个状态批次事件的相对顺序不变）。在枚举声明中，`CustomHotkey` 紧跟 `PaneDividerDragged` 之后作为第 13 个变体，但它单独派发，绝不进入该快照批次顺序。
- 原有五类事件的相对顺序不变。两个标记事件追加在 `OverlayToolChanged` 之后，先 `MarkersChanged` 后 `MarkerInteractionChanged`。
- `RealtimeStatusChanged` 追加在既有七类事件之后，仅在 `RealtimeStatus` 实际变化时派发（包括失败与通道关闭）。从订阅排空的一批实时更新按到达顺序应用，并在批末统一派发一次事件，而不是每条更新各派发一次。
- `PanesChanged` 追加在 `RealtimeStatusChanged` 之后。比较完整布局的窗格数量与顺序、每个窗格的 id、kind 与 `height_ratio`，以及最大化窗格，忽略仅 `y_axes` 与 `indicators` 的变化。负载为完整配置布局（最大化时亦然），`maximized` 单独报告。
`ViewportAction`、`CandleBarClicked` 和 `PaneDividerDragged` 是追加在所有状态事件之后的快照批次内动作事件。`CustomHotkey` 同样是动作通知而非状态差异：在 `with_custom_binding` 热键命中时（通过内置/模态界面与 `with_binding` 检查之后）立即发出。
- 分隔条拖动期间不派发 `PanesChanged`。在用户松开、结束拖动的鼠标离开或失焦时，若比例实际变化先派发 `PanesChanged`，随后恰好一次 `PaneDividerDragged`；无位移的松开只派发 `PaneDividerDragged`。程序化结束或取消结束拖动，不派发 `PaneDividerDragged`。
- 只有通过阈值与同一槽位检查、命中可见主图价格窗格的左键单击才派发 `CandleBarClicked`；`data_index` 包含 forming bar，`bar` 与事件时的当前序列一致。点击与视口通知不新增公开 API。
派发是同步的，对 `subscribe_chart_events` 订阅与 `ChartEventListener::on_chart_event`（通过 `set_config_view_callback` 安装）都按监听器注册顺序广播，包括 `CustomHotkey`。
- 回调应快速返回，不得在回调内同步修改当前视图或触发同一实体的重入更新。
- 事件快照只保存标记 revision 与悬停/固定标记 id，因此从未调用 `replace_markers` 的宿主不会收到标记事件。

## 监听器与订阅

`ChartEventListener` 是可克隆的回调表。克隆共享同一张表，因此在克隆上增删回调会影响已安装到视图的副本。`with_handler` 是例外：它创建只含该回调的新监听器，不修改原监听器及其克隆。

| 方法 | 行为 |
|---|---|
| `ChartEventListener::new()` | 创建不接收任何事件的空监听器。 |
| `with_handler(handler)` | 返回只含该回调的新监听器，不修改原监听器及其克隆。 |
| `add_handler(handler)` | 追加一个 `Fn(&ChartEvent) + Send + Sync` 回调并返回其 `ChartEventSubscriptionId`。相同回调注册两次会得到不同 id 并分别调用。 |
| `remove_handler(id)` | 移除一个回调；未知或已移除的 id 返回 `false`。 |
| `clear_handlers()` | 移除全部回调并返回移除数量。订阅 id 保持单调递增且不复用。 |
| `handler_count()` | 当前已注册的回调数量。 |
| `has_handler()` | 是否至少注册了一个回调。 |
| `dispatch(&ChartEvent)` | 把单个事件同步派发给回调快照；空监听器为空操作。 |

视图在这些原语之上封装了同时维护事件基线的订阅 API：

| 视图方法 | 行为 |
|---|---|
| `event_listener()` | 返回当前监听器的引用。 |
| `set_event_listener(listener)` | 安装、替换或清除监听器。相同共享表或两个空监听器已安装时返回 `false`。新安装的非空监听器以当前状态作为基线。 |
| `subscribe_chart_events(handler)` | 向视图监听器追加一个回调并返回 `ChartEventSubscriptionId`。首个回调安装时记录当时基线。 |
| `unsubscribe_chart_events(id)` | 移除一个订阅；未知 id 返回 `false`。移除最后一个回调时丢弃基线。 |
| `clear_chart_event_subscriptions()` | 移除视图上的全部回调并返回移除数量，同时丢弃基线。 |
| `chart_event_subscription_count()` | 当前视图上注册的回调数量。 |

- 安装监听器或添加首个订阅时以当前状态作为基线，不追溯重放历史变化。
- 移除最后一个回调会丢弃基线。下一次订阅以当时状态作为基线，不补发空窗期间发生的变化。
- 动态增删优先使用视图订阅 API，不要修改 `event_listener()` 返回的共享监听器，因为后者绕过基线重设。
- 订阅 id 由监听器单调分配，移除后不复用，且只对发出它的监听器有意义。

```rust
let subscription = view.subscribe_chart_events(|event| {
    match event {
        ChartEvent::CrosshairChanged => {
            // Read public chart state; do not mutate the view inside the callback.
        }
        ChartEvent::PaneDividerDragged { pane_id, split_ratio } => {
            println!("pane {pane_id} split -> {split_ratio:.3}");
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

- `ChartEvent` 共有 13 个变体：十二类状态批次事件加上应用热键专用的 `CustomHotkey`。没有更细粒度交互、主题变化或指标更新的独立事件域。
- 不支持优先级、条件过滤、防抖或异步队列；回调在触发调用中同步执行。
- 不支持通配订阅：回调会收到每个事件，需要自行匹配关心的变体。
- 事件负载只包含公开状态值，不暴露视图、场景或可变句柄。
- 回调不得同步修改视图或触发重入更新；这类工作应安排到后续帧执行。

## 相关链接

- [嵌入](embedding.md) — 挂载视图、接入事件监听器并连接宿主状态。
- [事件标记](markers.md) — 标记数据、交互与两个标记事件变体。
- [画线与覆盖物](overlays.md) — 驱动 `OverlaysChanged`、`SelectionChanged` 与 `OverlayToolChanged` 的 Overlay 操作。
- [View API 速查](api-view.md) — 分组视图参考中的事件订阅方法。
