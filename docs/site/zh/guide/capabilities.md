---
title: 能力
description: KLineGP 0.1.0 的数据加载、图表形态、指标、画线、坐标轴、事件、持久化能力与已知边界。
---

# 能力

本页说明 KLineGP `0.1.0` 的公开能力，以及位于 `main`、面向下一个 0.2.0 版本（尚未发布到 crates.io）的只读事件标记层。安装与第一个窗口见[快速开始](getting-started.md)，宿主接入细节见[嵌入](embedding.md)。

## 数据与加载

- **`Series`**：保存已收盘 bar、正在形成的 bar、可选成交额副列与自缩放摘要。
- **`Period`**：提供九个固定周期——`1m`、`5m`、`15m`、`30m`、`1h`、`4h`、`1d`、`1w`、`1M`；时间统一为 UTC 毫秒。
- **`DataLoader`**：异步加载历史数据，使用请求票据与 generation 拒绝过期响应；接近左边界时自动请求更早分页，提供加载中、失败与重试状态，并支持切换品种与周期。
- **`push_tick`**：把宿主推送的 tick 合并到正在形成的 bar，或滚动出新 bar；tick 的周期桶对齐由上游行情源负责。
- 全部行情数据由宿主提供；库本身不内置行情源（详见下文“已知边界”）。

## 图表、指标与画线

- 六种主图形态：`CandleSolid`、`CandleStroke`、`CandleUpStroke`、`CandleDownStroke`、`Ohlc`、`Area`；`KLineChartView::set_chart_style` 可在运行时切换。
- `ChartConfig::default()` 使用四窗格分析布局（主图、成交量、MACD、RSI）；`ChartConfig::single_pane()` 切为单窗格。窗格支持拖动分隔条、从图例切换指标输出与指标参数弹窗。
- `ChartConfig::show_last_price_line` 默认关闭；开启后在最新收盘价处绘制水平虚线，并在右侧价格轴显示匹配的价格标签。它跟随 `push_tick` / `set_data` 更新，价格离开可见范围时隐藏，是显示图元而非可编辑的 Overlay。
- 27 个内置指标：`Ma`、`Ema`、`Vol`、`Macd`、`Boll`、`Kdj`、`Rsi`、`Sma`、`Bbi`、`Bias`、`Brar`、`Cci`、`Dmi`、`Cr`、`Psy`、`Dma`、`Trix`、`Obv`、`Vr`、`Wr`、`Mtm`、`Sar`、`Ao`、`Roc`、`Pvt`、`Emv`、`Avp`；输出图元为折线、柱状与圆点。
- 18 个内置 Overlay：`TrendLine`、`Ray`、`HorizontalLine`、`VerticalLine`、`Rect`、`Fibonacci`、`FibRetracement`、`HorizontalRay`、`HorizontalSegment`、`VerticalRay`、`VerticalSegment`、`StraightLine`、`PriceLine`、`ParallelChannel`、`ParallelStraightLine`、`Brush`、`SimpleAnnotation`、`SimpleTag`。
- Overlay 使用数据坐标锚点，支持创建、命中测试、选择、整体拖动、锚点编辑、吸附、锁定、显隐、运行时样式修改与可配置工具栏。`ParallelChannel` 与 `ParallelStraightLine` 需依次放置三个锚点：前两个确定方向，第三个确定平行的另一条线；`style.fill = true` 时通道以半透明带填充并裁剪到主图。`Brush` 把 1 至 1024 个自由手绘锚点保存为一个对象；`SimpleAnnotation` 与 `SimpleTag` 是单锚点文本工具，文本为单行、最多 160 个字符。
- 以下两项可选且默认关闭：选中 Overlay 的样式面板（`ChartConfig::overlay_style_editor`），以及把 18 种画线工具折叠为四个下拉组的工具栏（`ChartConfig::overlay_toolbar_groups`）。默认仍是平铺固定工具栏。
- `klinegp::overlay_store` 以带版本号的 JSON 保存与恢复 Overlay：`serialize_overlays` / `deserialize_overlays` 强制 `OVERLAY_FORMAT_VERSION`（1）、校验每个 Overlay，并拒绝未知版本与重复 id。

## 坐标轴、显示与宿主集成

- 同一窗格可定义多条独立 Y 轴，支持左右放置、反向、固定范围、按轴绑定指标、独立自缩放与按轴坐标换算。
- 支持中/英文界面文案（`Locale`）、深/浅主题、`ThemeOverrides` 局部 token 覆盖与重置，以及显示精度、千分位分组与时区偏移选项。
- 可注入价格轴与时间轴的刻度格式化器 `AxisTickFormatters` 与 OHLC tooltip 内容回调 `TooltipFormatter`，并提供运行时的轴尺寸与窗格间距选项 `AxisLayoutOptions`。
- **事件标记（未发布，目标 0.2.0）**：可选的只读标记层把宿主拥有的 `ChartMarker` 数据绘制在主价格窗格。`MarkerAnchor::Bar` 把文本气泡贴靠到某根 K 线的最高/最低点（`MarkerSide::Above` 或 `MarkerSide::Below` 侧），`MarkerAnchor::Point` 锚定到精确的时间/价格点。同一侧的气泡按宿主顺序确定性避让，没有可用位置时仅本帧跳过。
- 宿主用 `KLineChartView::replace_markers` 全量提交列表（经 `ChartMarker::validate` / `validate_markers` 事务式校验，列表相同时为 no-op），用 `clear_markers` 撤回，并用 `markers()` 按宿主顺序读回。带 `MarkerDetail` 的标记悬停显示摘要卡片，左键固定并展开完整详情卡片，点击外部或按 Escape 关闭。标记卡片可见时 OHLC tooltip 被抑制，卡片关闭后恢复原有 `TooltipFormatter` 行为。标记是纯展示数据，与 `Overlay`、画线工具栏和 `overlay_store` 完全分离，不内置买卖、订单或策略语义。新增类型与辅助函数从 `klinegp::core` 导出并在 `klinegp` 门面根重导出。
- `ChartEvent` 与 `ChartEventListener` 覆盖七类状态变化：可见范围（`VisibleRangeChanged`）、十字光标（`CrosshairChanged`）、Overlay 列表（`OverlaysChanged`）、当前选择（`SelectionChanged`）、活动画线工具（`OverlayToolChanged`）、标记列表（`MarkersChanged`）与标记交互（`MarkerInteractionChanged`）。原有五类保持相对顺序，两个标记事件按该顺序追加在 `OverlayToolChanged` 之后；监听器安装时以当前状态为基线，不追溯历史。
- `HotkeyKey`、`HotkeyAction`、`HotkeyBinding` 与 `HotkeyBindings` 支持在获得焦点的图表内覆盖按键、禁用内置键并执行预定义图表动作；`ChartConfig.hotkeys` 提供默认值，`hotkeys()` 与 `set_hotkeys()` 在运行时替换绑定。
- `KLineChartView::export_svg` 把已求解场景导出为 SVG 字符串，不依赖窗口截图。
- 基础无障碍支持：Tab 焦点遍历、键盘操作与 `accessibility_summary()` 摘要文本。

## 大数据与性能

- 四档 LOD、Series 64-bar 块摘要、指标增量同步与精确列聚合，支持 10 万至 100 万 bar 的交互与全览渲染。
- 测量口径、负载与限制见[性能](performance.md)；本页不重复基准表。

## 编译期 Rust 自定义指标

在宿主自己的 Rust crate 中实现并编译自定义指标。`IndicatorDefinition` 提供稳定 id、显示名、参数元数据与按参数构建实例的 `build` 工厂；`Indicator` / `IndicatorState` 提供输出元数据、预热长度、增量 `step` 与常量大小 `snapshot`。`Indicator::recompute_all` 已有默认实现，会从空状态重放同一状态机；只有需要独立数学参考时才覆盖。

`IndicatorDefinition` / `IndicatorRegistry` 按 `KLineChartView` 注册定义。调用 `register_indicator` 后，用 `create_registered_indicator` 或 `create_registered_indicator_on_axis` 创建实例；它们复用图例输出切换、参数弹窗与 Y 轴绑定。

```rust
let id = chart.update(cx, |view, cx| {
    view.register_indicator(Arc::new(HighLowChannelDef))
        .expect("valid custom definition");
    view.create_registered_indicator(
        PaneId(0),
        CustomIndicatorKey::new("example.high-low-channel", [20.0]),
        cx,
    )
    .expect("registered key")
});
```

`IndicatorParamSpec::integer` / `decimal` 描述数值参数：编译期 `&'static str` 标签、默认值、包含端点的范围与整数约束。注册时先用默认参数构建并校验输出元数据；创建或更新时再校验实际参数。`set_registered_indicator_params` 是非弹窗的更新入口：成功后保留窗格、轴绑定与既有输出可见性，失败则不改动旧实例。注册只影响当前 `KLineChartView`。完整示例见 [`crates/klinegp-gpui/examples/custom_indicator.rs`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs)。

首版限制：仅支持数值参数、现有 `OutputSpec` 的 Line/Histogram/Circle 绘制与颜色语义，以及当前图表序列（不跨标的或周期）；不支持脚本/DSL/Python、动态库、热加载、任意新图元或第三方序列化协议。

## 已知边界

- **时区**：仅支持固定 UTC 偏移，不支持 IANA 时区或夏令时。
- **数据**：不内置真实行情源，也不提供实时订阅生命周期；宿主需自行接入并调用加载器与 tick 推送 API。
- **扩展性**：自定义指标仅支持编译期实现。不支持 script/DSL/Python、动态库、热加载、自定义图元、跨标的或跨周期，也不支持第三方序列化协议。暂不支持自定义 Overlay/图元注册。快捷键只映射预定义动作，不支持任意回调注册或全局快捷键；可选分组工具栏不提供自定义分组、重排或搜索。
- **导出**：库仅通过 `export_svg` 导出场景级 SVG 字符串，不提供 PNG/JPEG/BMP 位图导出、剪贴板复制或设备倍率控制。Web 预览的 PNG 按钮截取宿主画布，属于预览宿主的界面行为，不是库 API。
- **事件**：`ChartEventListener` 覆盖七类状态事件（原有五类加 `MarkersChanged` 与 `MarkerInteractionChanged`）；不支持更细的交互、主题或指标事件域，也没有优先级、条件过滤或异步队列。监听器按注册顺序同步广播。
- **事件标记（未发布，目标 0.2.0）**：第一版只读，只在主价格窗格绘制。不支持标记的创建/编辑/拖动/删除、图标或图片、自定义形状、任意 RGB、富文本、指标窗格标记、标记级键盘逐项导航/Tab 聚焦/无障碍语义、动画、程序化打开或选择，也不写入 `overlay_store`。气泡只避让其他气泡（可能盖住蜡烛、指标线、价格轴刻度或图例）；高密度标记在主图边缘可能被跳过。卡片文字按估算宽度折行/截断，不支持滚动。`Series` 变化后宿主必须按时间语义重新提交标记；失效锚点只在本帧跳过，失效的悬停/固定状态会被清理，但不改写宿主列表。
- **Overlay 编辑限制**：样式面板提供主题色、实线/虚线、预设线宽、填充、百分比标签与重置；不支持任意 RGB/透明度、任意线宽、多选、样式复制或撤销栈。文本工具仅支持单行纯文本、固定 12px 字号（最多 160 个字符），没有画布内编辑器、输入法组合、字体或字号控制、富文本或旋转。`Brush` 最多保存 1024 个锚点，没有逐点手柄、压感、橡皮擦或撤销栈。
