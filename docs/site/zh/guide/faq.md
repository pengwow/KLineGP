---
title: 常见问题
description: 常见安装、数据、指标、画线、事件标记、Web 演示与性能问题的排查。
---

# 常见问题

本页汇总安装、数据、指标、画线、事件标记、Web 演示与性能方面的常见问题。每个答案都列出相关指南页面，方便进一步查看完整说明。

## 安装与版本

### 为什么编译时报 GPUI 版本不匹配？

直接依赖图表库的宿主必须使用与 `klinegp-gpui` 相同的 GPUI 版本。请精确固定 `gpui = "=0.3.0"`，并使用 Rust 1.101 与 edition 2024。仓库固定了工具链，使用其他 GPUI 版本会导致类型与 trait 不匹配。

```toml
[dependencies]
klinegp = "0.10.0"
gpui = "=0.3.0"
```

**相关链接：** [快速开始](getting-started.md)、[版本与兼容](migration.md)。

### 应该使用哪个版本？

使用 crates.io 上当前最新发布的版本；上方安装片段中的版本即当前发布版本，也是本文档的基线。它包含 0.8 的事件标记模型（多窗格 `ChartMarker`、`MarkerShape::{Bubble, Dot, Flag}`、`MarkerStyle { color, shape }`、`MarkerLayoutStats`、`[`/`]` 键盘导航与 `marker_store` v1 JSON）和 GPUI 的 `ChartLinkGroup` 视图联动，0.7 的工作区持久化与创作 API，共享指标目录与 `Step`/`Band` 输出、逐输出样式覆盖、`IndicatorSnapshot` 捕获、自定义 RGBA 与点线覆盖物样式及 hex 输入、批量删除覆盖物、自定义热键与 `format_big_number` 等 0.4 能力，以及实时订阅（`DataLoader::subscribe` 与 `push_bar`）、秒级与自定义周期及 `SymbolMeta`、运行时指标窗格、按 id 删除 Overlay 等更早的能力。版本变化记录在[版本与兼容](migration.md)与仓库 CHANGELOG 中。

**相关链接：** [版本与兼容](migration.md)、[快速开始](getting-started.md)。

## 数据

### 为什么图表空白或只有一条线？

请确认 `Series` 在 `set_data` 或 `load_latest` 之后非空，每根 `Bar` 都通过校验（数值有限、`high >= max(open, close)`、`low <= min(open, close)`、`volume >= 0`），且时间戳严格递增。序列变化后还要由宿主调用 `cx.notify()` 触发重绘。如果序列只有一根 bar，图表确实只会绘制一根蜡烛。

**相关链接：** [数据接入](data-integration.md)、[核心数据类型](api-types.md)。

### 为什么推入 tick 后图表不更新？

`Tick.ts` 必须由上游行情源按周期桶对齐。有效的 `push_tick` 只会把视图标记为脏，不会调用 `cx.notify()`，因此宿主需要自行调度重绘。过期或重复的 tick 会返回 `Dropped` 且不改变状态，非法 tick 会返回错误。

**相关链接：** [数据接入](data-integration.md)。

### 为什么历史加载或翻页不触发？

先调用 `set_loader`，再调用 `load_latest`。只有在已经加载、`has_more_older` 为真且没有 older 请求在途时，`load_older` 才会发起请求。没有加载器时，`switch_symbol` 与 `switch_period` 返回 `false`。generation 变化后才返回的响应会按 `RequestTicket` 被丢弃。

**相关链接：** [数据接入](data-integration.md)、[View API 速查](api-view.md)。

### 为什么时区不对？

自 0.9.0 起时区位于图表级：`DisplayOptions` 不再有 `timezone` 字段或 `format_tooltip_time`；需要 tooltip 时间带标签时开启 `DisplayOptions` 的 `show_timezone_suffix`。把 `ChartConfig.time_zone`（或在 GPUI 调用 `view.set_time_zone(zone, cx)`、在 TUI 调用 `app.set_time_zone(zone)`）设为 `ChartTimeZone::fixed(TimeZoneOffset::new(minutes)?)`；偏移接受 `-840..=840` 分钟。需要 IANA 时区与夏令时时，启用 `iana-timezone` feature 并使用 `ChartTimeZone::iana("America/New_York")`，或提供 `TimeZoneResolver`。标签与 tooltip 按每根 bar 的时间戳解析，因此跨越 DST 切换的区间两侧偏移不同，秋季回退的重复小时可能让两根不同的 bar 显示相同的本地时间。数据时间戳始终是 UTC 毫秒。

**相关链接：** [坐标轴与显示](axes-and-formatting.md)。

## 指标

### 为什么我的自定义指标不显示？

请确认已用 `register_indicator` 注册定义，`create_registered_indicator` 的目标窗格存在于布局中，并且指标至少声明一个输出且名称唯一。`warmup` 期内输出为 `NaN` 属于正常现象。未知定义或非法参数会返回 `IndicatorBuildError`。

**相关链接：** [自定义指标](custom-indicators.md)、[指标](indicators.md)。

### 为什么修改参数失败或弹窗打不开？

自定义指标使用 `set_registered_indicator_params` 更新参数；只接受同一份定义，非法参数会返回错误并保持旧实例不变。没有参数的内置指标（如 VOL）调用 `open_param_dialog` 会返回 `false`。

**相关链接：** [自定义指标](custom-indicators.md)、[指标](indicators.md)。

## 画线与覆盖物

### 为什么画线工具栏或样式面板不出现？

`overlay_toolbar`、`overlay_toolbar_groups` 与 `overlay_style_editor` 默认都为 `false`，需要在 `ChartConfig` 中开启。当可用图表区域小于 332×148 逻辑 px 或参数弹窗打开时，样式面板也会隐藏，并且需要先选中一个 Overlay。

**相关链接：** [画线与覆盖物](overlays.md)、[配置与布局](api-config.md)。

### 为什么恢复 `overlay_store` JSON 失败？

反序列化接受格式版本 `1` 与 `2`（`1..=2`，当前格式为 v2），并拒绝超出该范围的版本（`0` 或大于 `2`）、非法 Overlay 数据、重复 id 与非法 JSON。v1 的 `color_index` 与 `"Solid"` / `"Dashed"` 仍可读取；用 `serialize_overlays` 保存时会写出 v2。恢复前请校验文档版本与每个 Overlay，并确保列表内 id 唯一。

**相关链接：** [画线与覆盖物](overlays.md)、[核心数据类型](api-types.md)。

## 事件与标记

### 为什么标记不显示或卡片不可交互？

先调用 `replace_markers`。`Bar` 锚点时间必须精确命中当前序列中的一根 bar；`pane` 不在有效布局中的标记（包括因最大化其他窗格而被隐藏的窗格）、`Point` 落在绘图区外、标签宽于绘图区或高密度标记没有可用位置的，只会在该帧跳过。`marker_layout_stats()` 返回的 `MarkerLayoutStats` 会按原因细分跳过计数。标记可以指向任意有效窗格（默认 `PaneId(0)`），形状为 `Bubble`/`Dot`/`Flag`，颜色为调色板或自定义 RGBA，且只有带 `MarkerDetail` 的标记可交互。活动画线工具、Overlay、拖动会话、弹窗或展开菜单处于活动状态时交互会让位；标记不会写入 `overlay_store` 或 `workspace_store`。

**相关链接：** [事件标记](markers.md)、[事件](events.md)。

### 为什么 `[`/`]` 标记导航没反应？

只有当最近一次场景中已放置的标记带有 `MarkerDetail` 时，导航才有目标；被布局跳过的标记、没有 detail 的标记或隐藏窗格中的标记都不计入。它仅 GPUI 支持，且只通过默认热键层启用：`with_builtin_enabled(false)` 会关闭默认的 `[`/`]` 绑定（显式的 `with_binding` 仍然有效），更高优先级的弹窗或菜单会先执行。没有目标时按键不被消费，也不发送任何事件。见[交互与快捷键](interaction.md)。

**相关链接：** [事件标记](markers.md)、[交互与快捷键](interaction.md)。

### 为什么 marker_store JSON 加载或保存失败？

`klinegp::marker_store` 只接受格式版本 `1`（其他版本返回 `UnsupportedVersion`），在所有层级（包括锚点负载内部）拒绝未知字段、未知枚举标签与缺失字段，先按索引校验每个标记再检查重复 id，任何失败都不返回部分列表。`serialize_markers` 会先校验。该编解码器不做任何文件 I/O，也从不调用 `replace_markers`；`overlay_store` 与 `workspace_store` 是独立的格式，永不包含标记。

**相关链接：** [事件标记](markers.md)、[核心数据类型](api-types.md)。

### 为什么联动的图表不跟随我的操作？

视图必须通过 `set_link_group` 共享同一个 `ChartLinkGroup` 句柄；加入是被动的，因此首次同步发生在主窗格可见时间窗口或十字光标的下一次本地变化时，而不是挂接时。只有主窗格（`PaneId(0)`）的时间窗口与十字光标被联动——其他窗格、Overlay、标记、选择、工具、主题与指标从不同步。成员在某轮中若没有有效的主窗格绘图区、`Series` 为空，或目标 `bar_width` 超出 `[MIN_BAR_WIDTH, MAX_BAR_WIDTH]` 会被跳过；位于目标首根 bar 之前或可见绘图区之外的十字光标会被清除，而不是保留旧值。`ChartLinkGroup` 仅 GPUI 支持，TUI 不支持。

**相关链接：** [交互与快捷键](interaction.md)、[View API 速查](api-view.md)。

### 为什么事件回调没收到事件？

请确认已经安装监听器或订阅，并注意首次安装会以当前状态作为基线，不追溯历史。从未调用 `replace_markers` 的宿主不会收到标记事件，回调内也不得同步修改视图。一次操作还可能按固定顺序产生多个事件。

**相关链接：** [事件](events.md)、[View API 速查](api-view.md)。

## Web 演示

### Web 演示需要什么环境，嵌入时如何工作？

Web 演示需要支持 WebGPU 或 WebGL2 的桌面浏览器。首屏不加载 WASM，用户点击启动后才会按需下载，且全部为合成数据。视口低于 960px 或使用粗指针时采用触控布局。iframe 保持固定逻辑尺寸，不会直接操作画面内部图表；`embed=1` 会隐藏预览顶栏。完整演示位于 `/preview-web/`。

**相关链接：** [Web 演示](web-demo.md)、[嵌入](embedding.md)。

## 性能

### 性能门禁到底保证什么？

P7、P8 与 P10 是固定工作负载的回归门禁，采用 15% P95 阈值。它们不是 FPS 承诺、跨库对比或移动端 SLA。基线来自固定的 macOS arm64 机器，因此托管 runner 上的结果不能直接比较；门禁要求 `p95` 测量值接近记录基线，而不是匹配绝对耗时。

**相关链接：** [性能](performance.md)、[基准说明](https://github.com/pengwow/KLineGP/blob/main/docs/benchmark.md)。

## 扩展边界

### 哪些功能不支持？

不支持自定义 Overlay 注册、脚本/DSL/Python 指标、PNG/JPEG 导出以及自定义行情源。`export_svg` 只返回最近一次已构建场景的场景级 SVG 字符串，不输出位图。自定义指标仅支持编译期 Rust。

**相关链接：** [能力](capabilities.md)、[View API 速查](api-view.md)。

## 相关链接

- [快速开始](getting-started.md) — 安装 crate 并运行首批示例。
- [能力](capabilities.md) — 完整功能面与已知边界。
- [版本与兼容](migration.md) — 版本策略与升级步骤。
- [Web 演示](web-demo.md) — 浏览器预览与嵌入行为。
