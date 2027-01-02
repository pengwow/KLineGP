---
title: 配置与布局
description: ChartConfig 全字段与默认值，以及默认分析布局、窗格类型与指标绑定。
---

# 配置与布局

`ChartConfig` 是 `KLineChartView` 的构造期配置，承载初始主图形态、主图窗格主轴的价格模式覆盖、视口参数、窗格布局、指标绑定、显示选项、图表时区、响应式价格轴选项、主题覆盖、格式化器与快捷键。本页列出每个字段及其默认值，然后说明默认分析布局，以及配置在构造期与运行时 setter 之间的分工。

## ChartConfig 字段

| 字段 | 类型 | 默认值 | 作用 |
|---|---|---|---|
| `chart_style` | `ChartStyle` | `ChartStyle::CandleSolid` | 主图序列的绘制形态。 |
| `price_scale_mode` | `PriceScaleMode` | `PriceScaleMode::Linear` | 覆盖主图窗格主轴的价格轴模式；其他轴仍使用各自的 `YAxis.mode`。 |
| `bar_width` | `f64` | `DEFAULT_BAR_WIDTH`（8.0） | 初始每根 bar 的间距（逻辑 px / bar）。 |
| `right_padding_ratio` | `f64` | `DEFAULT_RIGHT_PADDING_RATIO`（0.08） | 右侧留白占绘图区宽度的比例。 |
| `font_family` | `Option<SharedString>` | `None` | 字体族；`None` 使用 GPUI 默认的 `.SystemUIFont`。 |
| `diagnostics` | `bool` | `false` | 打印首帧与每 60 帧的渲染诊断；不影响渲染语义。 |
| `layout` | `ChartLayout` | `ChartLayout::analysis_default()` | 初始窗格布局，包括各窗格引用的指标 id。 |
| `indicators` | `Vec<IndicatorBinding>` | `default_analysis_indicators()` | 构造时消费的初始指标绑定。 |
| `load_page_size` | `usize` | `DEFAULT_LOAD_LIMIT`（500） | `load_latest` 与更早分页请求每次请求的 bar 数量。 |
| `overlay_toolbar` | `bool` | `false` | 为 `true` 时在图表上方渲染自动换行的 Overlay 工具栏。 |
| `display` | `DisplayOptions` | `DisplayOptions::default()` | 全局价格与成交量精度、千分位、尾零与 tooltip 后缀；按标的精度是运行时覆盖，不是 `ChartConfig` 字段。 |
| `time_zone` | `ChartTimeZone` | `ChartTimeZone::default()`（`Fixed(TimeZoneOffset::UTC)`） | 图表级时区：用于时间轴标签、十字光标气泡、tooltip 时间与后缀。可设为 `ChartTimeZone::fixed(offset)`、`ChartTimeZone::resolver(Arc<dyn TimeZoneResolver>)`，或在启用 `iana-timezone` feature 时设为 `ChartTimeZone::iana(identifier)`。 |
| `theme_toggle` | `bool` | `false` | `overlay_toolbar` 也为 `true` 时追加主题按钮。 |
| `overlay_toolbar_groups` | `bool` | `false` | 显示工具栏时把 18 种画线工具折叠为四个分组菜单。 |
| `overlay_style_editor` | `bool` | `false` | 在图表右上角显示 `316 × 166` 的选中 Overlay 样式面板（8 个色板色块、Solid / Dashed / Dotted、线宽预设、hex 自定义颜色输入、填充、标签、重置、关闭）。 |
| `show_last_price_line` | `bool` | `false` | 在最后一根收盘价处绘制横向虚线，并在右侧轴显示同色价格标签。 |
| `responsive_price_axis` | `bool` | `false` | 按窗口视口宽度响应式切换价格轴。视口宽度小于 `COMPACT_PRICE_AXIS_BREAKPOINT`（1280 逻辑 px）时，价格轴使用紧凑样式：`COMPACT_PRICE_AXIS_WIDTH`（56 逻辑 px）、11px 价格刻度与气泡文本、6px 标签内缩、18px 气泡高度；否则保持 `layout.y_axis_width` 与标准样式（12px/8px/20px）。只影响价格轴刻度、最新价标签与十字光标价格气泡；时间轴、OHLC tooltip、网格与其它图元不变。`layout.y_axis_width` 仍为宽屏基准值，`axis_layout_options()` 返回配置值而非紧凑宽度。 |
| `locale` | `Locale` | `Locale::ZhCn` | 界面语言。 |
| `tick_formatters` | `AxisTickFormatters` | 空 | 可选的价格轴与时间轴刻度标签回调。 |
| `tooltip_formatter` | `TooltipFormatter` | 空 | 可选的 OHLC tooltip 行回调。 |
| `theme_overrides` | `ThemeOverrides` | 空 | 叠加在基主题之上的局部 token 覆盖。 |
| `hotkeys` | `HotkeyBindings` | default | 启用内置导航键，无 `with_binding` 覆盖绑定，也无 `with_custom_binding` 应用自定义快捷键。隐式默认层包含未修改的 `[`（PreviousMarker）与 `]`（NextMarker）标记导航键；`with_builtin_enabled(false)` 会把它们与其他内置默认键一并禁用，而针对这些键的显式 `with_binding` 仍然优先。 |
| `zoom_enabled` | `bool` | `true` | 允许用户手势与快捷键缩放（滚轮、键盘缩放与 `ZoomIn`/`ZoomOut`）；程序化 `zoom_at_*` 始终可用。 |
| `scroll_enabled` | `bool` | `true` | 允许用户手势与快捷键平移（左键拖动、键盘导航与 `Scroll*`）；程序化 `scroll_*` 与 `set_viewport` 始终可用。 |
| `history_capacity` | `usize` | `DEFAULT_HISTORY_CAPACITY`（100） | Overlay 编辑历史容量；`0` 禁用历史记录。见[画线与覆盖物](overlays.md)。 |

`display` 仍是全局兜底，包括 `price_precision` 与 `volume_precision`。`SymbolMeta` 不属于 `ChartConfig`，请在运行时用 `set_symbol_meta(meta, cx)` 设置。标的精度覆盖对应的全局精度，未设置的标的字段回退到 `display`。

## 构造器

| 构造器 | 结果 |
|---|---|
| `ChartConfig::default()` | 四窗格分析布局、五个默认指标绑定，其余字段均为默认值。 |
| `ChartConfig::single_pane()` | 单个主图窗格且没有指标；其余字段与 `ChartConfig::default()` 相同。 |

## 默认分析布局

`ChartLayout` 保存 `panes: Vec<Pane>` 以及共享的 `x_axis_height`、`y_axis_width` 与 `gap`。其默认值为 `DEFAULT_TIME_AXIS_HEIGHT`（28 逻辑 px）、`DEFAULT_PRICE_AXIS_WIDTH`（76 逻辑 px）与 `DEFAULT_PANE_GAP`（0 逻辑 px）；`MIN_PANE_HEIGHT` 为 60 逻辑 px。`AxisLayoutOptions` 使用相同的三个默认值。

`ChartLayout::analysis_default()` 构建四个窗格，高度比例为 `[0.52, 0.16, 0.16, 0.16]`：

| 窗格 | 类型 | 高度比例 | 指标 | Y 轴 |
|---|---|---|---|---|
| `PaneId(0)` | `PaneKind::Main` | 0.52 | `IndicatorId(0)`、`IndicatorId(1)` | `vec![YAxis::right_linear()]` |
| `PaneId(1)` | `PaneKind::Volume` | 0.16 | `IndicatorId(2)` | `vec![YAxis::right_linear()]` |
| `PaneId(2)` | `PaneKind::Indicator(IndicatorId(3))` | 0.16 | `IndicatorId(3)` | `vec![YAxis::right_linear()]` |
| `PaneId(3)` | `PaneKind::Indicator(IndicatorId(4))` | 0.16 | `IndicatorId(4)` | `vec![YAxis::right_linear()]` |

`ChartLayout::single_main()` 构建一个比例为 1.0、没有指标的 `PaneId(0)` 主窗格。`PaneKind` 有三个变体：`Main` 表示蜡烛主图窗格，`Volume` 表示成交量窗格，`Indicator(IndicatorId)` 表示携带主导指标 id 的指标副图窗格。

每个 `Pane` 包含以下字段：

| 字段 | 类型 | 含义 |
|---|---|---|
| `id` | `PaneId` | 0 基窗格标识。 |
| `kind` | `PaneKind` | 窗格语义类型。 |
| `height_ratio` | `f64` | 求解布局时被归一化的高度权重。 |
| `y_axes` | `Vec<YAxis>` | 窗格价格轴；第一个是主轴。 |
| `indicators` | `Vec<IndicatorId>` | 窗格引用的指标实例 id，按图例顺序排列。 |

`default_analysis_indicators()` 返回默认布局使用的五个 `IndicatorBinding` 条目。每个绑定为 `{ id, pane, key, y_axis_id }`，所有默认绑定的 `y_axis_id = None`。

| 绑定 id | 指标键 | 窗格 | Y 轴 |
|---|---|---|---|
| `IndicatorId(0)` | MA(20) | `PaneId(0)` | `None` |
| `IndicatorId(1)` | MA(60) | `PaneId(0)` | `None` |
| `IndicatorId(2)` | VOL() | `PaneId(1)` | `None` |
| `IndicatorId(3)` | MACD(12,26,9) | `PaneId(2)` | `None` |
| `IndicatorId(4)` | RSI([6,12,24]) | `PaneId(3)` | `None` |

## 构造期与运行时

部分字段只在构造时生效，或需要通过专门方法修改：

- `font_family` 没有运行时 setter，在视图生命周期内固定。
- `bar_width` 与视口通过 `set_viewport` 及缩放 API 更新，而不是再次修改 `ChartConfig`。
- `price_scale_mode` 覆盖主图窗格主轴的模式；其他轴均使用各自的 `YAxis.mode`。其他轴可用 `update_y_axis` 单独修改。
- `responsive_price_axis` 是没有运行时 setter 的构造期选项，因此应在创建视图时选定。
- `load_page_size` 在构造时交给加载控制器使用。
- `layout` 可以在运行时通过 `add_y_axis`、`update_y_axis`、`remove_y_axis` 以及指标增删方法调整。
- `chart_style`、`display`、`time_zone`、`locale`、`tick_formatters`、`tooltip_formatter`、`theme_overrides` 与 `hotkeys` 都有运行时 setter，见 [View API 速查](api-view.md) 中的分组方法表。`set_time_zone(zone, cx)` 仅在时区真正变化时失效场景并通知。
- `zoom_enabled` 与 `scroll_enabled` 可在运行时通过 View 的 getter/setter（`zoom_enabled()`、`set_zoom_enabled(enabled)`、`scroll_enabled()`、`set_scroll_enabled(enabled)`）切换；修改不重绘，只门控用户手势与快捷键，程序化 API、十字光标、选择与场景缓存保持不变。

## 标记与视图联动

`ChartConfig` 不携带标记列表，也不携带链接组；两者都是运行时由宿主拥有、跨视图共享的状态：

- 标记通过 `view.replace_markers(list, cx)` 提供，通过 `clear_markers(cx)` 清除；`ChartMarker::pane` 默认为 `PaneId(0)`，因此单窗格宿主无需额外字段即可保持 0.7 的行为。标记列表不属于 `workspace_store` 或 `ChartConfig`；如果需要宿主侧持久化，请使用 `klinegp::marker_store`。
- `ChartLinkGroup` 由宿主创建（`ChartLinkGroup::new()`），并通过 `view.set_link_group(Some(group), cx)` 将句柄克隆给各视图共享；它不是 `ChartConfig` 字段，不参与序列化，也不进入工作区快照。仅 GPUI 视图支持它。
- 标记键盘导航使用上文的 `hotkeys` 配置：默认的 `[`/`]` 绑定可以用 `with_binding` 替换，用 `with_builtin_enabled(false)` 禁用，或在运行时通过 `set_hotkeys` 修改。

## 限制

- 字段类型与默认值以源码为准；本页不列出 `KLineChartView` 的方法签名。
- `diagnostics` 只控制诊断打印，不改变渲染语义。
- `load_page_size` 只影响视图自带的加载控制器；自行应用加载结果的宿主可以决定自己的分页大小。
- `single_pane()` 只改变 `layout` 与 `indicators`，其余字段均与 `ChartConfig::default()` 相同。
- `theme_overrides` 叠加在传给 `KLineChartView::new` 的主题之上，并且在 `set_theme` 后继续生效。
- 标记列表、标记交互状态与链接组成员关系都不属于配置，`workspace_store` 也不会恢复它们；见[事件标记](markers.md)与[交互与快捷键](interaction.md)。

## 相关链接

- [View API 速查](api-view.md) — 运行时 setter 与完整方法表。
- [核心数据类型](api-types.md) — `ChartLayout`、`Pane`、`YAxis` 与指标绑定的字段级速查。
- [坐标轴与显示](axes-and-formatting.md) — 轴模式、布局选项与显示选项。
- [主题与外观](theming.md) — 主题 token、覆盖层与图表形态。
