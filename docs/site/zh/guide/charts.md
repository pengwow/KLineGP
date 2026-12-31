---
title: 图表与窗格
description: 主图六种形态、多窗格布局、最新价虚线、十字光标 tooltip 与 LOD 绘制阈值。
---

# 图表与窗格

本页说明主图价格窗格画了什么，以及图表如何拆分为多个窗格：六种 `ChartStyle` 形态、`ChartLayout` 与 `Pane` 配置、可选的最新价虚线、十字光标及其 OHLC tooltip，以及让大数据量保持流畅的分级绘制阈值。数据、指标与坐标轴刻度各有独立页面，见文末相关链接。

## 图表形态

`ChartStyle` 选择主图序列的绘制方式，只影响主图蜡烛序列：指标输出、坐标轴、成交量窗格与底层数据都不变化。`ChartStyle::CandleSolid` 为默认值，与历史渲染保持一致。

| 形态 | 绘制方式 |
|---|---|
| `ChartStyle::CandleSolid` | 实心蜡烛与贯穿全高的影线；默认值。 |
| `ChartStyle::CandleStroke` | 全部蜡烛为空心轮廓，上下影线在实体两侧分开绘制。 |
| `ChartStyle::CandleUpStroke` | 上涨蜡烛（`close > open`）为空心，其余为实心。 |
| `ChartStyle::CandleDownStroke` | 下跌蜡烛（`close < open`）为空心，其余为实心。 |
| `ChartStyle::Ohlc` | 高低竖线，左侧短横表示开盘价、右侧短横表示收盘价，无实体填充。 |
| `ChartStyle::Area` | 收盘价折线加至绘图区底边的半透明填充；孤立单点绘制小圆点。 |

- 颜色来自主题：`close >= open` 使用 `Theme::up`（平盘视为上涨），否则使用 `Theme::down`；`Area` 的折线使用 `Theme::series_palette[0]`。没有独立的边框色、影线色、平盘色或渐变配置。
- `ChartStyle::ALL` 以固定顺序列出六种形态：实心、全空心、涨空心、跌空心、OHLC、面积。
- `ChartStyle::as_str()` 返回稳定的 snake_case 名称（`candle_solid`、`candle_stroke`、`candle_up_stroke`、`candle_down_stroke`、`ohlc`、`area`），与序列化字符串一致，供宿主显示或持久化选择。
- 运行时通过 `chart_style()` 读取当前形态，通过 `set_chart_style(style, cx) -> bool` 切换。真实变化只失效场景缓存并请求重绘，不改动数据或视口。`ChartConfig.chart_style` 设置初始形态。

## 窗格与布局

`ChartLayout { panes, x_axis_height, y_axis_width, gap }` 描述从上到下排列的窗格，以及底部共享时间轴、外置价格轴宽度和窗格间距。布局求解是纯函数，不会 panic，极小空间会被夹到 0。

| 常量 | 默认值 | 含义 |
|---|---|---|
| `DEFAULT_TIME_AXIS_HEIGHT` | 28.0 | 底部共享时间轴高度，逻辑 px。 |
| `DEFAULT_PRICE_AXIS_WIDTH` | 76.0 | 每个外置价格轴宽度，逻辑 px。 |
| `DEFAULT_PANE_GAP` | 0.0 | 相邻窗格间距，逻辑 px。 |
| `MIN_PANE_HEIGHT` | 60.0 | 每个窗格的最小高度，逻辑 px。 |
| `DIVIDER_HIT_TOLERANCE` | 4.0 | 分隔条命中半宽，逻辑 px。 |

- `Pane { id: PaneId, kind: PaneKind, height_ratio, y_axes, indicators }` 保存窗格标识、语义类型、归一化前的高度权重、价格轴列表，以及该窗格展示的指标实例 id（顺序即图例顺序）。
- `PaneKind` 有三个变体：`Main`（蜡烛与主图指标）、`Volume`（成交量副图）与 `Indicator(IndicatorId)`（绑定到该实例的指标副图）。`PaneId` 是 0 基不透明标识：初始布局按顺序分配，运行时新建窗格取当前最大 id 的 checked +1，删除窗格不重排其余 id。
- `ChartLayout::analysis_default()` 构造四窗格分析布局，高度比例 `[0.52, 0.16, 0.16, 0.16]`：`PaneId(0)` 为绑定 MA20/MA60 的 `Main`，`PaneId(1)` 为绑定 VOL 的 `Volume`，`PaneId(2)` 为 MACD 窗格，`PaneId(3)` 为 RSI 窗格。每个窗格都使用单个 `YAxis::right_linear()` 轴。
- `ChartLayout::single_main()` 构造单个 `Main` 窗格，比例 1.0 且无指标；`ChartConfig::single_pane()` 使用它并配合空指标列表。
- 拖动分隔条：在相邻两窗格边界 `DIVIDER_HIT_TOLERANCE`（4.0 逻辑 px）范围内按下开始拖动，只调整这两个相邻窗格的高度比例。每个窗格至少保持 `MIN_PANE_HEIGHT`（60 逻辑 px）；两窗格合计高度过小时等分处理。
- 视图提供 `layout()`、`solved_layout()`（最近一帧求解出的布局，首帧绘制前为 `None`）与 `resizing_divider()`（当前正在拖动的分隔条下标）。
- 运行时窗格：`create_indicator_pane(key, PaneInsert, cx)` 与 `create_registered_indicator_pane(key, PaneInsert, cx)` 原子创建一个指标窗格及其指标实例。`PaneInsert::After(PaneId)` 插入到已有窗格之后，目标未知时失败且不产生变化；`PaneInsert::End` 追加到完整布局末尾。新窗格默认高度比例 0.16、单个右侧线性轴，且不改动已有比例；任何校验失败都不会留下空窗格、改动指标集合、布局或缓存。
- 窗格 id 保持稳定：初始布局按顺序分配，运行时新建窗格取当前最大 id 的 checked +1，删除窗格从不重排其余 id。`remove_pane(pane, cx)` 移除非主图窗格及其指标（主图会被拒绝）；`remove_indicator` 仍会在非主图窗格最后一个指标被删后自动移除该窗格。删除最大化窗格（包括由该自动移除触发）时先恢复完整布局。
- `set_pane_height_ratio(pane, ratio, cx)` 只修改配置高度权重（有限且 `> 0`）；不重算几何也不重置交互。`set_pane_maximized(pane, cx)` / `maximized_pane()` 最大化单个窗格或用 `None` 恢复完整布局：只求解单 pane 临时布局，`layout()` 仍保留完整配置。隐藏窗格的 `visible_range`、像素换算、`y_axis_layouts`、`axis_scales` 与 `price_scale` 返回 `None`，`x_axis` 跟随最大化窗格底部。
- 最大化非主图从而隐藏主图时，主图 Overlay、主图事件标记、标记详情卡与最新价线/气泡不绘制也不参与命中（`overlay_hit_at` 与 `overlay_handle_rects` 返回空，活动 Overlay 工具也不能在指标窗格上开始绘制）；`pane` 为最大化窗格的标记会在该窗格的绘图区中布局并参与命中，恢复主图或取消最大化后重建这些图层。
- `PanesChanged` 在配置的布局实际变化时派发：窗格数量或顺序、任一窗格的 `id`、`kind` 或 `height_ratio`，或最大化窗格；负载携带完整配置布局（最大化时亦然）并单独报告 `maximized`，仅 `y_axes` 或 `indicators` 变化被忽略。`set_pane_height_ratio` 成功时派发它，窗格创建/删除、`set_pane_maximized`、`remove_indicator` 移除窗格时以及分隔条拖动结束且比例变化时也会派发。
- 分隔条拖动期间不派发 `PanesChanged`；用户松开、结束拖动的鼠标离开或失焦时，仅当比例实际变化才先派发 `PanesChanged`，随后恰好一次 `PaneDividerDragged`（`divider_index` 与 `resizing_divider()` 一致，左右为拖动开始时的相邻窗格 id）。无位移的松开只派发 `PaneDividerDragged`；程序化结束或取消不派发 `PaneDividerDragged`（拖动期间的比例变化仍可能在随后或立即的 `PanesChanged` 中体现）。

`ChartConfig.responsive_price_axis`（默认 `false`）在视口宽度小于 1280 逻辑 px 时把价格轴切换为紧凑样式，包括 56px 轴宽与更小的刻度、气泡文字；配置的 `layout.y_axis_width` 仍是宽屏基准值。精确阈值与尺寸见[配置与布局](api-config.md)。

## 最新价虚线

`ChartConfig.show_last_price_line` 默认 `false`。开启后，主图在最新收盘价绘制水平虚线，并在右侧价格轴显示同色标签。

- 虚线与标签跟随最后一根 K 线的收盘价，随 `push_tick` 与 `set_data` 更新；价格离开可见范围时整条线与标签隐藏，而不是夹到边缘。
- 它是画在绘图区上的显示图元，不是可编辑 Overlay：不在 Overlay 列表中，不能被选中、拖动、改样式或删除。
- 标签气泡的右缘贴住价格轴右缘，且宽度不小于价格轴宽度。价格轴过窄时气泡向左伸入主图；宽度按未折叠尾零的预留文本估算，因此同一数值区间内不会随 tick 抖动。
- 与气泡垂直相交的价格轴刻度文本不绘制，避免气泡出现残缺或重复读数。

## 十字光标与 tooltip

指针移动会更新十字光标，它吸附到最近的 bar 并发出 `CrosshairChanged`。悬停某根 bar 会显示 OHLC tooltip，默认七行。

- `TooltipFormatter` 只替换 tooltip 的行文本与行数；不改变十字线、轴气泡、命中窗格、数据或视口。
- 格式化器最多返回 `MAX_TOOLTIP_LINES = 32` 行，超出部分截断为前 32 行。返回空列表会隐藏 tooltip；保留的任一行纯空白或含控制字符（包括换行或制表符）时，整个结果回退到内置七行。
- 事件标记的固定详情卡片可见时，OHLC tooltip 会被抑制；关闭卡片后恢复原有 `TooltipFormatter` 行为。

## LOD 与大数据

`LodLevel` 按 `bar_width`（逻辑 px/bar）选择绘制策略。`decide_lod(bar_width)` 把该值映射到对应等级；NaN、负值与 0 映射为 `Column`。

| 等级 | `bar_width`（逻辑 px/bar） | 绘制方式 |
|---|---|---|
| `LodLevel::Full` | `>= 3.0` | 每根 bar 实体 Quad 加影线 Line。 |
| `LodLevel::Thin` | `[1.5, 3.0)` | 1px 实体加影线。 |
| `LodLevel::Line` | `[0.6, 1.5)` | 仅高低价竖线。 |
| `LodLevel::Column` | `< 0.6`（含 NaN、负数或 0） | 按像素列聚合，每列一条竖线。 |

- `ChartStyle` 回退：除 `Area` 外的所有形态在 `Thin` 回退为细实体；所有形态在 `Line` 与 `Column` 回退为高低价竖线或按像素列聚合。
- `Area` 在 `Full` 与 `Thin` 绘制收盘折线与填充，在 `Line` 与 `Column` 使用相同的密集回退，避免高密度下为逐 bar 轮廓或填充付出成本。
- `Series` 为 closed bar 维护 `64-bar` 块摘要（全局极值与每块最小/最大/开盘/收盘）。配合指标增量同步与精确按列聚合，大数据量仍能保持流畅；固定负载与门禁见[性能](performance.md)。

## 示例：初始形态、运行时切换与查询

在 `ChartConfig` 中设置初始形态，视图创建后再在运行时切换：

```rust
let config = ChartConfig {
    chart_style: ChartStyle::CandleStroke,
    show_last_price_line: true,
    ..ChartConfig::default()
};
// Switch styles at runtime: only the scene cache is invalidated and a repaint requested.
view.set_chart_style(ChartStyle::Ohlc, cx);
```

`chart_style()` 返回当前形态，`set_chart_style` 在形态未变化时返回 `false`；两者都不会修改数据、指标、Overlay 或视口。窗格几何可通过 `layout()` 与 `solved_layout()` 查询，分隔条拖动状态可通过 `resizing_divider()` 查询。

## 限制

- 蜡烛颜色固定使用 `Theme::up` 与 `Theme::down`，`Area` 固定使用 `Theme::series_palette[0]`；没有独立的边框、影线、平盘色或渐变配置。
- 最新价虚线仅用于显示：它不是 Overlay，不能编辑；最新价超出可见价格轴范围时虚线与标签会隐藏。
- 窗格最小高度为 60 逻辑 px；可用高度过小时退化为等分，不会 panic。
- 标记详情卡片固定显示期间，OHLC tooltip 被抑制。

## 相关链接

- [配置与布局](api-config.md) — `ChartConfig` 字段，包括 `chart_style`、`show_last_price_line`、`layout` 与 `single_pane`。
- [坐标轴与显示](axes-and-formatting.md) — `YAxis`、价格轴模式与标签格式化器。
- [主题与外观](theming.md) — 为蜡烛、面积填充与最新价虚线着色的主题 token。
- [性能](performance.md) — LOD 分级、64-bar 块摘要与回归门禁。
- [画线与覆盖物](overlays.md) — 最新价虚线与可编辑 Overlay 的区别。
- [View API 速查](api-view.md) — 布局、形态与导出查询的完整方法列表。
