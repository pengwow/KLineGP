---
title: 事件标记
description: 宿主拥有的只读事件标记——ChartMarker 窗格、Bubble/Dot/Flag 形状、marker_store JSON、布局统计、校验与键盘导航。
---

# 事件标记

事件标记层绘制由宿主拥有并提交的可选只读标注。标记是展示数据：每个 `ChartMarker` 通过 `pane` 指明所属窗格（默认 `PaneId(0)`，即主价格窗格），因此标记可以附着在主窗格，或附着在有效布局中的任意指标/成交量窗格上。它们与 `Overlay`、画线工具栏和 `overlay_store` 完全分离，也不内置买卖、订单或策略语义。

## 定位

- 宿主拥有标记数据，并把完整列表提交给视图。在宿主调用 `replace_markers` 之前不会显示任何标记。
- 标记是纯展示数据，不会进入 `Overlay` 列表、画线工具、`overlay_store` 或 `workspace_store`。
- 只有当标记的 `pane` 存在于有效布局中、拥有有效绘图区并具有主 `PriceScale` 时才会绘制。未知窗格、因最大化其他窗格而被隐藏的窗格，以及没有主价格比例尺的窗格会在该帧被跳过（见[布局统计](#layout-statistics)）。
- 视图从不分配标记 id、改写列表、排序或持久化；宿主负责分配 id 并维护自己的顺序。

## 数据模型

`ChartMarker` 是标记的数据单元，字段如下：

| 字段 | 类型 | 含义 |
|---|---|---|
| `id` | `MarkerId` | 宿主指定的稳定标识（`MarkerId(pub u64)`），必须在列表内唯一。 |
| `pane` | `PaneId` | 标记所属窗格；`PaneId(0)` 为主价格窗格。`ChartMarker::new` 会设为 `PaneId(0)`；`with_pane(pane)` 可修改。 |
| `anchor` | `MarkerAnchor` | 标记的锚点：某根 bar 的最高/最低点，或精确的时间与价格点。 |
| `label` | `String` | 显示在 Bubble/Flag 形状内的短文本；对 Dot 不绘制，但仍作为详情卡片标题的回退。 |
| `style` | `MarkerStyle` | 颜色（`OverlayColor`）与形状（`MarkerShape`）。 |
| `detail` | `Option<MarkerDetail>` | 可选的悬停摘要与固定详情结构化文本；没有详情的标记不可交互。 |

`MarkerAnchor` 提供两种锚定方式：

| 变体 | 字段 | 含义 |
|---|---|---|
| `MarkerAnchor::Bar` | `{ time_ms: f64, side: MarkerSide }` | 贴靠时间戳与 `time_ms` 完全相等的 bar 的最高或最低点。若当前 `Series` 中没有该精确时间戳的 bar，标记仅在该帧跳过。 |
| `MarkerAnchor::Point` | `{ time_ms: f64, price: f64, side: MarkerSide }` | 使用所在窗格的主价格比例尺锚定到精确的连续时间与价格点。 |

相关类型：

- `MarkerSide::{Above, Below}` 把标记放在锚点上方或下方；`Bar` 锚点在 `Above` 时使用 bar 的最高价，在 `Below` 时使用最低价。
- `MarkerStyle { color: OverlayColor, shape: MarkerShape }` 选择颜色与形状。`MarkerStyle::default()` 为 `OverlayColor::Palette(0)` 与 `MarkerShape::Bubble`。`MarkerStyle::validate()` 接受 `index < 8` 的 `OverlayColor::Palette(index)` 以及任意 `OverlayColor::Custom(Color)` RGBA；越界的调色板下标映射为 `MarkerError::InvalidColorIndex { color_index }`。旧版 `color_index: u8` 字段已在 0.8.0 移除——请改用 `color: OverlayColor::Palette(n)`。
- `MarkerShape::{Bubble, Dot, Flag}`：`Bubble`（默认）是圆角胶囊标签；`Dot` 是位于锚点的固定 8×8 圆点；`Flag` 是紧凑的带内边距矩形标签。几何与避让规则见[布局与避让](#layout-and-collision-avoidance)。
- `MarkerDetail { title: Option<String>, summary: Option<String>, lines: Vec<String> }` 保存卡片文本。`title` 缺省时回退为标记的 `label`；`summary` 缺省时取 `lines` 的第一条；至少必须有一项文本。

`ChartMarker::new(id, anchor, label)` 构造并校验一个带 `pane: PaneId(0)`、默认样式且无详情的标记。`with_pane`、`with_style` 与 `with_detail` 附加这些取值；`validate()` 校验每个字段。

## 校验上限

| 规则 | 上限 |
|---|---|
| 标记 id | 在列表内唯一；重复 id 返回 `MarkerError::DuplicateId`。 |
| 气泡标签 | 非空单行文本、不含控制字符，最多 32 个字符。 |
| 详情标题 | 最多 64 个字符。 |
| 详情摘要 | 最多 120 个字符。 |
| 详情正文 | 最多 8 条，每条最多 160 个字符。 |
| 颜色 | `MarkerStyle::color` 必须通过 `OverlayColor::validate()`：`Palette(index)` 要求 `index < 8`，否则返回 `MarkerError::InvalidColorIndex { color_index }`；`Custom` RGBA 始终接受。 |
| 锚点数值 | `time_ms` 与 `price` 必须有限，否则返回 `MarkerError::NonFiniteAnchor`。 |

`validate_markers(&[ChartMarker]) -> Result<(), MarkerError>` 逐个校验标记并拒绝重复 id，遇到第一个错误即返回。错误可以通过 `MarkerTextField::{Label, Title, Summary, DetailLine}` 与 `MarkerAnchorField::{TimeMs, Price}` 定位字段。`pane` 字段不由 `validate_markers` 校验：`MarkerError` 不增加 pane 变体，布局会跳过有效布局中不可用的窗格。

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
| `marker_layout_stats()` | 返回最近一次构建场景的 `MarkerLayoutStats`；尚未构建任何场景时为默认值（GPUI `KLineChartView`）。 |
| `hovered_marker()` | 当前正在显示悬停摘要的标记 id，或 `None`。 |
| `active_marker()` | 当前固定详情卡片的标记 id，或 `None`。 |
| `dismiss_marker_detail(cx)` | 只关闭固定的详情卡片；没有固定标记时返回 `false`。它不修改标记列表，也不设置悬停标记。 |

- 校验是事务式的：视图在改动任何状态前先完整计算并校验列表，因此只要有一个非法标记就会拒绝整次提交。
- 视图保持宿主顺序，从不重新分配或重排 id。
- 成功提交会使场景缓存失效、请求重绘并派发相应的标记事件。

```rust
use klinegp::{ChartMarker, MarkerAnchor, MarkerDetail, MarkerId, MarkerShape, MarkerSide, MarkerStyle, OverlayColor, PaneId};

let marker = ChartMarker::new(
    MarkerId(1),
    MarkerAnchor::Bar {
        time_ms: 1_704_067_200_000.0,
        side: MarkerSide::Above,
    },
    "Earnings",
)
.expect("valid marker")
.with_pane(PaneId(1))
.with_style(MarkerStyle {
    color: OverlayColor::Palette(3),
    shape: MarkerShape::Flag,
})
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

## 布局与避让 {#layout-and-collision-avoidance}

`layout_marker_frame_panes(series, viewport, solved, axis_scales, markers, hovered, active)` 为每个有效窗格布局；`layout_marker_frame` 与 `layout_marker_bubbles` 仍是 `PaneId(0)` 的单窗格包装。所有坐标均为场景局部逻辑像素。

- **Bubble**（默认）：12px 文本、22px 高度、左右内边距 8px、圆角 11px、与锚点间距 8px、引线宽 1px。标签以锚点 x 为中心并水平 clamp 到绘图区内缩 4px 处；Above 顶部为 `anchor.y - 8 - 22`，Below 顶部为 `anchor.y + 8`。Bubble 是标签形状，参与避让。
- **Dot**：以锚点投影为中心的固定 `8 × 8` 圆点（半径 4）。不绘制文本与引线，不避让也不推动其他形状，其命中矩形为圆点的包围盒。它的 `label` 仍为必填，并用作详情卡片标题的回退。
- **Flag**：紧凑矩形标签，高 18px、左右内边距 6px、圆角 2px，以锚点 x 为中心并水平 clamp 到绘图区内缩 4px 处；使用相同的 8px 间距，以及与 Bubble 相同的 1px 锚点到标签引线。Flag 是标签形状，参与避让。
- `klinegp-core` 导出的几何常量：`MARKER_DOT_DIAMETER`（8.0）、`MARKER_FLAG_HEIGHT`（18.0）、`MARKER_FLAG_PAD_X`（6.0）、`MARKER_FLAG_RADIUS`（2.0）、`MARKER_BUBBLE_HEIGHT`（22.0）、`MARKER_BUBBLE_PAD_X`（8.0）、`MARKER_BUBBLE_RADIUS`（11.0）、`MARKER_ANCHOR_GAP`（8.0）、`MARKER_STACK_GAP`（4.0）、`MARKER_EDGE_MARGIN`（4.0）与 `MARKER_LEADER_WIDTH`（1.0）。
- 避让按 `(pane, side)` 分组：不同窗格的标记从不碰撞，每个窗格又拆分为 `Above` 与 `Below` 两组。标签形状（Bubble 与 Flag）按**宿主列表顺序**逐个放置；当矩形与已放置矩形相交时，它会被推离锚点，直到不再相交或超出绘图区 4px 内缩范围。高度相同时每步等于形状自身高度加 `MARKER_STACK_GAP`（Bubble 26px、Flag 22px）；高度混合时以阻挡者的外边缘为基准：Above 顶部 = `blocker.top - MARKER_STACK_GAP - own height`，Below 顶部 = `blocker.bottom + MARKER_STACK_GAP`，相邻之间至少保持 4px。没有空间的标记会在该帧跳过（`no_slot`）；它从不翻转侧别，也从不移动已放置的形状。Dot 既不避让也不阻挡其他形状，因此圆点与标签可以重叠。
- 宽于 `plot.width - 2 × 4px` 的标签会被跳过并计入 `too_wide`。
- `MarkerFrameLayout.bubbles` 保留原名，保存所有已放置的标记形状：先按有效窗格顺序，再按各窗格内的宿主列表顺序排列（形状不改变标记顺序）。`hit_marker_bubble` 逆序搜索该列表，因此视觉上最顶层的形状胜出。命中测试使用最终布局，因此绘制矩形与命中矩形永不漂移。
- 每帧最多布局一个详情卡片；active 优先于 hovered。卡片按既有规则放在所属窗格的绘图区内（形状右侧 14px，放不下时改放左侧，再 clamp 到 6px 边距），其强调/边框颜色使用标记解析后的 `OverlayColor`；文本尺寸计算与截断不变。
- 跳过原因按帧统计，从不修改宿主列表。每个标记的优先级：`unknown_pane`（窗格不在有效布局中或无主 `PriceScale`） → `missing_bar`（Bar 锚点没有精确时间戳/数据缺失） → `non_finite_anchor`（投影非有限） → `outside_plot`（锚点在窗格绘图区外） → 仅标签形状：`too_wide` → `no_slot`。

## 布局统计 {#layout-statistics}

`MarkerLayoutStats` 每帧生成，并通过 `MarkerFrameLayout.stats` 暴露；`KLineChartView::marker_layout_stats()` 返回最近一次构建场景的统计（尚无场景时为默认值）。

| 字段 | 含义 |
|---|---|
| `total` | 宿主列表中的标记数量。 |
| `placed` | 本帧已放置的形状数量。 |
| `skipped` | 本帧跳过的标记数量。 |
| `bubbles` / `dots` / `flags` | 按形状统计已放置数量。 |
| `skipped_unknown_pane` | 窗格不在有效布局中或缺少主比例尺。 |
| `skipped_missing_bar` | Bar 锚点没有精确时间戳或数据缺失。 |
| `skipped_non_finite_anchor` | 投影/转换非有限（包括视口非有限）。 |
| `skipped_outside_plot` | 锚点在所属窗格绘图区外；有限且非正的 `bar_width` 也归入此类。 |
| `skipped_too_wide` | 标签形状宽于绘图区内缩允许的宽度。 |
| `skipped_no_slot` | 绘图区内没有可避让的位置。 |
| `max_stack_depth` | 单个 `(pane, side)` 上成功放置的标签形状最大数量（包括第一个）；无标签形状时为 0。这是放置数量，不是对碰撞链深度的断言。 |

- 每帧不变量：`total == placed + skipped`、`skipped == sum of skipped_* fields`、`placed == bubbles + dots + flags`。
- 生命周期：`layout_marker_frame*` 把统计附加到 `MarkerFrameLayout.stats`；`BuiltScene.marker_layout` 随场景缓存它。`replace_markers`/`clear_markers` 与视口变化不会重置统计；它们在下一次成功 prepaint 后更新。清空场景缓存的布局变化会返回默认值，直到场景重建。

## 交互

- 只有带 `MarkerDetail` 的标记可交互。没有详情的标记仍绘制，但忽略悬停与点击。
- 悬停可交互的已放置标记会显示摘要卡；命中矩形为最终形状矩形（对 Dot 是圆点包围盒）。左键点击会固定该标记并展开包含标题、摘要和全部详情行的完整卡片。
- 点击另一个可交互标记会切换固定对象。点击当前固定的标记会取消固定并回到悬停状态。
- 点击卡片内部会消费该次点击并保持卡片打开；点击外部或按 `Escape` 会关闭固定卡片。
- 标记卡片可见期间 OHLC tooltip 会被抑制；卡片关闭后恢复原 `TooltipFormatter`。
- 指针离开或失焦只清除悬停，保留固定标记。
- 当标记被移除、失去详情或无法绘制（被跳过、离屏或无可用位置）时，失效的悬停或固定状态会被清理，且不改写宿主列表。
- **键盘导航**（GPUI）：`HotkeyAction::PreviousMarker` 与 `HotkeyAction::NextMarker` 默认在无修饰键下绑定到 `[` 与 `]`。可导航集合是当前布局中已放置（任意形状、任意窗格）且带 `MarkerDetail` 的标记；它们按锚点时间升序排列，时间相同按宿主列表顺序，并在两端循环。当 active 标记在集合中时，Previous/Next 移到相邻项；不在时（或 active 标记失效、不在集合中），Next 选中第一项，Previous 选中最后一项。选中会设置 `active_marker`、清除 `hovered_marker` 并发出一次既有 `MarkerInteractionChanged` 事件；它不写历史，也不改变视口或 Overlay。没有目标时按键不被消费。固定卡片遵循既有卡片/输入让位规则（`marker_cards_allowed`）；见[交互与快捷键](interaction.md)。

## 持久化：`marker_store`

`klinegp::marker_store`（也在 `klinegp` crate 根重导出）在完整标记列表与带版本号的 JSON 之间转换。它是纯编解码器：不做任何文件 I/O，不会自动加载，也从不调用视图的 `replace_markers`。

- `MARKER_FORMAT_VERSION = 1`；文档为 `{"version":1,"markers":[...]}`，每个 `ChartMarker` 对应一个对象，字段为 `id`、`pane`、`anchor`、`label`、`style` 与 `detail`。JSON 形式：锚点 `{"bar":{"time_ms":...,"side":"above"}}` 或 `{"point":{"time_ms":...,"price":...,"side":"below"}}`；样式 `{"color":{"palette":2},"shape":"bubble"}` 或 `{"color":{"custom":{"r":...,"g":...,"b":...,"a":...}},"shape":"dot"}`；side 与 shape 使用 snake_case（`above`/`below`、`bubble`/`dot`/`flag`）。
- 公开 API：`MarkerEnvelope { version: u32, markers: Vec<ChartMarker> }`，带 `new` 与 `validate`；`serialize_markers(&[ChartMarker]) -> Result<String, MarkerEnvelopeError>` 与 `deserialize_markers(&str) -> Result<Vec<ChartMarker>, MarkerEnvelopeError>`。
- `MarkerEnvelopeError::{Json(serde_json::Error), UnsupportedVersion { found, expected }, InvalidMarker { index, source }, DuplicateId { index, id }}`；`index` 是 `markers` 中的 0 基位置。
- 严格性：仅接受 `version == 1`（`0` 与 `2+` 返回 `UnsupportedVersion`）；所有层级（信封、标记、样式、详情以及 `MarkerAnchor` 负载内部）都拒绝未知字段，同时拒绝未知枚举标签与缺失字段。校验方式与 `overlay_store` 一致：先校验版本，再对 `markers` 做一趟遍历，按 0 基索引校验每个标记，并与更早条目检查 id 重复；首个失败胜出（`InvalidMarker { index, source }`，或对较晚条目返回 `DuplicateId { index, id }`）。`serialize_markers` 会先校验；任何失败都返回 `Err`，不返回部分列表或 JSON。
- `marker_store` v1 是新格式，没有更早版本需要迁移。`overlay_store` v1/v2 不变，`workspace_store` 写出 v2 并仍可读取 v1，标记不是工作区快照的一部分。

## 让位规则

标记交互会让位给更高优先级的交互：

- 活动的画线工具、Overlay 对象或手柄，以及正在进行的绘制或拖动会话。
- 窗格分隔条拖动、打开的参数弹窗与 Overlay 样式面板。
- 展开的分组工具栏菜单。

上述任一状态处于活动状态时，悬停会被清除，点击会交给常规命中测试路径处理。参数弹窗与样式面板 hex 输入会在快捷键之前消费键盘输入，因此它们在活动状态时 `[`/`]` 不会导航；分组工具栏菜单展开时，只要存在目标，标记导航仍会选中 active 标记，但 `marker_cards_allowed` 为 false（参数弹窗、分组菜单或样式面板打开）期间固定卡片保持隐藏，与既有卡片让位规则一致。

## 事件

标记变化通过两个 `ChartEvent` 变体报告：

- `MarkersChanged { markers: Vec<ChartMarker> }` 在 `replace_markers` 或 `clear_markers` 实际改变列表时触发；负载携带新字段（`pane`、`style.color`、`style.shape`）。
- `MarkerInteractionChanged { hovered_marker: Option<MarkerId>, active_marker: Option<MarkerId> }` 在悬停或固定状态变化时触发，包括键盘导航。

负载、派发顺序与订阅 API 见[事件](events.md)。从未调用 `replace_markers` 的宿主不会收到标记事件。联动组之间从不交换标记、active 标记或卡片。

## 限制

- 标记是只读的：无法从图表内部创建、编辑、拖动或删除标记。
- 标记可以指向有效布局中的任意窗格，但锚定只使用该窗格的主价格轴；次级 Y 轴不锚定标记。因最大化其他窗格而被隐藏的窗格在该帧跳过。
- 只有三种内置形状（`Bubble`、`Dot`、`Flag`）；不支持自定义形状、图标、图片、富文本或动画，Dot 有意不绘制标签文本。
- 颜色为 8 色 `series_palette` 的 `OverlayColor::Palette(index)` 或 `OverlayColor::Custom(Color)` RGBA。
- 键盘导航（`[`/`]`）、悬停摘要卡片与固定详情卡片仅 GPUI 支持；TUI 会跟踪标记悬停状态但不绘制悬停摘要卡片，也没有固定详情卡片、标记键盘导航或 `ChartLinkGroup` 联动（见[终端 TUI](terminal.md)）。不提供 Tab 聚焦、逐标记无障碍语义或程序化打开/选择 API。
- 标记不写入 `overlay_store` 或 `workspace_store`。`Series` 变化后宿主必须按时间语义重新提交标记；失效锚点在该帧跳过。如需持久化，请使用宿主侧的 `marker_store`。
- 卡片文本按估算宽度截断且不支持滚动；高密度标记可能在绘图区边缘被跳过。

## 相关链接

- [事件](events.md) — 16 个图表事件以及标记事件的派发方式。
- [画线与覆盖物](overlays.md) — 与只读标记分离的用户手绘对象。
- [能力](capabilities.md) — 完整功能面与全局边界。
- [View API 速查](api-view.md) — `KLineChartView` 上标记方法与 `marker_layout_stats()` 的分组参考。
- [交互与快捷键](interaction.md) — 默认 `[`/`]` 绑定与 `ChartLinkGroup` 联动。
