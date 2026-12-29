---
title: 事件标记
description: 宿主拥有的只读事件标记：ChartMarker 数据模型、校验、布局、交互与限制。
---

# 事件标记

事件标记层绘制由宿主拥有并提交的可选只读标注。标记是绘制在主价格窗格上的纯展示数据，与 `Overlay`、画线工具栏和 `overlay_store` 完全分离，也不内置买卖、订单或策略语义。

## 定位

- 宿主拥有标记数据，并把完整列表提交给视图。在宿主调用 `replace_markers` 之前不会显示任何标记。
- 标记是纯展示数据，不会进入 `Overlay` 列表、画线工具或 `overlay_store`。
- 标记只绘制在主价格窗格上；指标窗格、成交量窗格和其他窗格都不渲染标记。
- 视图从不分配标记 id、改写列表、排序或持久化；宿主负责分配 id 并维护自己的顺序。

## 数据模型

`ChartMarker` 是标记的数据单元，字段如下：

| 字段 | 类型 | 含义 |
|---|---|---|
| `id` | `MarkerId` | 宿主指定的稳定标识（`MarkerId(pub u64)`），必须在列表内唯一。 |
| `anchor` | `MarkerAnchor` | 气泡的锚点：某根 bar 的最高/最低点，或精确的时间与价格点。 |
| `label` | `String` | 气泡内显示的短文本。 |
| `style` | `MarkerStyle` | 主题调色板中的颜色选择。 |
| `detail` | `Option<MarkerDetail>` | 可选的悬停摘要与固定详情结构化文本；没有详情的标记不可交互。 |

`MarkerAnchor` 提供两种锚定方式：

| 变体 | 字段 | 含义 |
|---|---|---|
| `MarkerAnchor::Bar` | `{ time_ms: f64, side: MarkerSide }` | 贴靠时间戳与 `time_ms` 完全相等的 bar 的最高或最低点。若当前 `Series` 中没有该精确时间戳的 bar，标记仅在该帧跳过。 |
| `MarkerAnchor::Point` | `{ time_ms: f64, price: f64, side: MarkerSide }` | 使用主价格比例尺锚定到精确的连续时间与价格点。 |

相关类型：

- `MarkerSide::{Above, Below}` 把气泡放在锚点上方或下方；`Bar` 锚点在 `Above` 时使用 bar 的最高价，在 `Below` 时使用最低价。
- `MarkerStyle { color_index: u8 }` 索引主题的 8 色 `series_palette`，必须在 `0..8` 内，默认 0。
- `MarkerDetail { title: Option<String>, summary: Option<String>, lines: Vec<String> }` 保存卡片文本。`title` 缺省时回退为标记的 `label`；`summary` 缺省时取 `lines` 的第一条；至少必须有一项文本。

`ChartMarker::new(id, anchor, label)` 构造并校验一个默认样式且无详情的标记。`with_style` 与 `with_detail` 附加样式与详情；`validate()` 校验每个字段。

## 校验上限

| 规则 | 上限 |
|---|---|
| 标记 id | 在列表内唯一；重复 id 返回 `MarkerError::DuplicateId`。 |
| 气泡标签 | 非空单行文本、不含控制字符，最多 32 个字符。 |
| 详情标题 | 最多 64 个字符。 |
| 详情摘要 | 最多 120 个字符。 |
| 详情正文 | 最多 8 条，每条最多 160 个字符。 |
| 颜色下标 | `color_index < 8`，否则返回 `MarkerError::InvalidColorIndex`。 |
| 锚点数值 | `time_ms` 与 `price` 必须有限，否则返回 `MarkerError::NonFiniteAnchor`。 |

`validate_markers(&[ChartMarker]) -> Result<(), MarkerError>` 逐个校验标记并拒绝重复 id，遇到第一个错误即返回。错误可以通过 `MarkerTextField::{Label, Title, Summary, DetailLine}` 与 `MarkerAnchorField::{TimeMs, Price}` 定位字段。

| `MarkerError` 变体 | 含义 |
|---|---|
| `DuplicateId { id }` | 同一个 `MarkerId` 在列表中出现了多次。 |
| `InvalidLabel` | 标签为空、纯空白、多行或含控制字符。 |
| `InvalidDetail` | 详情没有任何文本、含空行或控制字符行，或行数过多。 |
| `TextTooLong { field, max_chars }` | 某个文本字段超过字符上限。 |
| `InvalidColorIndex { color_index }` | 调色板下标大于或等于 8。 |
| `NonFiniteAnchor { field }` | 锚点坐标不是有限值。 |

## 提交与校验

| 视图方法 | 行为 |
|---|---|
| `replace_markers(markers, cx)` | 先用 `validate_markers` 校验完整列表并返回 `Result<(), MarkerError>`。失败时旧标记、交互状态、缓存与事件均不变。列表完全相同时为无操作。成功时标记 revision 递增；悬停或固定 id 仅在对应 id 仍存在且仍有 `MarkerDetail` 时保留，存在固定标记时会清空悬停标记。 |
| `clear_markers(cx)` | 清空全部标记以及悬停与固定状态；列表原本为空时返回 `false`。 |
| `markers()` | 按宿主顺序返回当前标记；在调用 `replace_markers` 之前为空。 |
| `hovered_marker()` | 当前正在显示悬停摘要的标记 id，或 `None`。 |
| `active_marker()` | 当前固定详情卡片的标记 id，或 `None`。 |
| `dismiss_marker_detail(cx)` | 只关闭固定的详情卡片；没有固定标记时返回 `false`。它不修改标记列表，也不设置悬停标记。 |

- 校验是事务式的：视图在改动任何状态前先完整计算并校验列表，因此只要有一个非法标记就会拒绝整次提交。
- 视图保持宿主顺序，从不重新分配或重排 id。
- 成功提交会使场景缓存失效、请求重绘并派发相应的标记事件。

```rust
use klinegp::{ChartMarker, MarkerAnchor, MarkerDetail, MarkerId, MarkerSide, MarkerStyle};

let marker = ChartMarker::new(
    MarkerId(1),
    MarkerAnchor::Bar {
        time_ms: 1_704_067_200_000.0,
        side: MarkerSide::Above,
    },
    "Earnings",
)
.expect("valid marker")
.with_style(MarkerStyle { color_index: 3 })
.with_detail(MarkerDetail {
    title: Some("Q4 earnings".to_owned()),
    summary: Some("Revenue beat guidance".to_owned()),
    lines: vec![
        "Revenue +12% year over year".to_owned(),
        "Guidance raised".to_owned(),
    ],
});

view.replace_markers(vec![marker], cx).expect("valid markers");
```

## 布局与避让

- 气泡尺寸固定：字号 12px、高 22px、左右内边距 8px、圆角 11px、与锚点间距 8px、同侧栈间距 4px、与绘图区边缘内缩 4px、引线宽 1px。
- 同侧气泡按宿主顺序确定性布局；发生碰撞时，列表中靠后的气泡向外移动。
- 当没有可用位置、精确 bar 不存在、锚点落在绘图区外或气泡宽于绘图区时，标记仅在该帧跳过；跳过不会修改宿主列表。
- 气泡只避让其他气泡，可能盖住蜡烛、指标线、轴刻度或图例。
- 详情卡片按估算宽度折行与截断，不支持滚动；最大宽度为 `MARKER_CARD_MAX_WIDTH`（320 逻辑 px），并进一步受绘图区宽度限制。

## 交互

- 只有带 `MarkerDetail` 的标记可交互。没有详情的标记仍绘制气泡，但忽略悬停与点击。
- 悬停可交互气泡会显示摘要卡。左键点击会固定该标记并展开包含标题、摘要和全部详情行的完整卡片。
- 点击另一个可交互气泡会切换固定对象。点击当前固定的气泡会取消固定并回到悬停状态。
- 点击卡片内部会消费该次点击并保持卡片打开；点击外部或按 `Escape` 会关闭固定卡片。
- 标记卡片可见期间 OHLC tooltip 会被抑制；卡片关闭后恢复原 `TooltipFormatter`。
- 指针离开或失焦只清除悬停，保留固定标记。
- 当标记被移除、失去详情或无法绘制时，失效的悬停或固定状态会被清理，且不改写宿主列表。

## 让位规则

标记交互会让位给更高优先级的交互：

- 活动的画线工具、Overlay 对象或手柄，以及正在进行的绘制或拖动会话。
- 窗格分隔条拖动、打开的参数弹窗与 Overlay 样式面板。
- 展开的分组工具栏菜单。

上述任一状态处于活动状态时，悬停会被清除，点击会交给常规命中测试路径处理。

## 事件

标记变化通过两个 `ChartEvent` 变体报告：

- `MarkersChanged { markers: Vec<ChartMarker> }` 在 `replace_markers` 或 `clear_markers` 实际改变列表时触发。
- `MarkerInteractionChanged { hovered_marker: Option<MarkerId>, active_marker: Option<MarkerId> }` 在悬停或固定状态变化时触发。

负载、派发顺序与订阅 API 见[事件](events.md)。从未调用 `replace_markers` 的宿主不会收到标记事件。

## 限制

- 标记是只读的：无法从图表内部创建、编辑、拖动或删除标记。
- 标记只在主价格窗格绘制，不支持指标窗格或其他窗格。
- 不支持图标或图片、自定义形状、任意 RGB 颜色、富文本或动画；只能使用 8 色调色板下标。
- 不提供逐标记键盘导航、Tab 聚焦或无障碍语义，也无法通过程序打开或选择标记。
- 标记不写入 `overlay_store`。`Series` 变化后宿主必须按时间语义重新提交标记；失效锚点仅在该帧跳过。
- 卡片文本按估算宽度截断且不支持滚动；高密度标记可能在绘图区边缘被跳过。

## 相关链接

- [事件](events.md) — 13 个图表事件以及标记事件的派发方式。
- [画线与覆盖物](overlays.md) — 与只读标记分离的用户手绘对象。
- [能力](capabilities.md) — 完整功能面与全局边界。
- [View API 速查](api-view.md) — `KLineChartView` 上标记方法的分组参考。
