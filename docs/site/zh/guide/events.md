---
title: 事件
description: 八类 ChartEvent 的负载与固定派发顺序、ChartEventListener 以及动态订阅的基线语义。
---

# 事件

KLineGP 通过八个 `ChartEvent` 变体向宿主代码通知公开状态变化。事件只携带变化后的状态值，从不携带实体或可变引用。派发是同步的，发生在视图应用变化之后，因此回调看到的是公开状态的一致快照。

## 事件模型

- `ChartEvent` 的负载只包含公开状态值，不携带 GPUI 实体、可变引用或闭包句柄。
- 一次操作可能产生多个事件（例如新增 Overlay 会同时改变列表与选择），它们按固定顺序派发。
- 没有注册监听回调时，视图不做快照也不做比较，因此空闲路径没有额外开销。
- 只有真实变化后才派发事件；写入相同的值是无操作，不派发任何事件。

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

## 派发顺序与规则

- 固定顺序为 `VisibleRangeChanged`、`CrosshairChanged`、`OverlaysChanged`、`SelectionChanged`、`OverlayToolChanged`、`MarkersChanged`、`MarkerInteractionChanged`、`RealtimeStatusChanged`。
- 原有五类事件的相对顺序不变。两个标记事件追加在 `OverlayToolChanged` 之后，先 `MarkersChanged` 后 `MarkerInteractionChanged`。
- `RealtimeStatusChanged` 追加在既有七类事件之后，仅在 `RealtimeStatus` 实际变化时派发（包括失败与通道关闭）。从订阅排空的一批实时更新按到达顺序应用，并在批末统一派发一次事件，而不是每条更新各派发一次。
- 派发是按注册顺序执行的同步广播。派发开始时会把回调收集成快照，因此回调内新增或移除的回调不会影响本轮派发。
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
use klinegp::ChartEvent;

let subscription = chart.update(cx, |view, _cx| {
    view.subscribe_chart_events(|event| {
        if let ChartEvent::VisibleRangeChanged {
            bar_count,
            auto_follow,
            ..
        } = event
        {
            println!("visible bars: {bar_count}, auto-follow: {auto_follow}");
        }
    })
});

// Later, remove only that callback again; removing the last one drops the baseline.
chart.update(cx, |view, _cx| {
    view.unsubscribe_chart_events(subscription)
});
```

## 限制

- 只有八类状态事件，没有更细粒度交互、主题变化或指标更新的独立事件域。
- 不支持优先级、条件过滤、防抖或异步队列；回调在触发调用中同步执行。
- 不支持通配订阅：回调会收到每个事件，需要自行匹配关心的变体。
- 事件负载只包含公开状态值，不暴露视图、场景或可变句柄。
- 回调不得同步修改视图或触发重入更新；这类工作应安排到后续帧执行。

## 相关链接

- [嵌入](embedding.md) — 挂载视图、接入事件监听器并连接宿主状态。
- [事件标记](markers.md) — 标记数据、交互与两个标记事件变体。
- [画线与覆盖物](overlays.md) — 驱动 `OverlaysChanged`、`SelectionChanged` 与 `OverlayToolChanged` 的 Overlay 操作。
- [View API 速查](api-view.md) — 分组视图参考中的事件订阅方法。
