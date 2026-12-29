---
title: 能力
description: KLineGP 的能力地图，覆盖数据、图表、指标、画线、坐标轴、事件、主题、导出、性能与全局边界。
---

# 能力

本页按领域梳理 KLineGP 提供的能力，并指向每个领域的专题指南；同时说明宿主与库各自的职责，以及所有嵌入方式都适用的全局边界。

## 能力地图

| 领域 | 可以做什么 | 指南 |
| --- | --- | --- |
| 数据与加载 | 用 `Series` 承载已收盘与正在形成的 bar，覆盖固定、秒/年与自定义 `Period` 变体，通过 `push_tick` 与 `Tick` 合并实时更新，用 `push_bar` 应用完整 bar，或通过 `DataLoader::subscribe` 自动订阅实时 `Tick`/`Bar` 更新，并用 `DataLoader`、请求 generation 与重试状态异步分页加载历史数据。 | [数据接入](data-integration.md)、[核心数据类型](api-types.md) |
| 图表与窗格 | 使用四窗格分析布局或单窗格，通过 `ChartStyle` 切换 6 种主图形态，在运行时创建/删除指标窗格、设置窗格高度比例并最大化或恢复窗格，显示最新价虚线，悬停查看十字光标 tooltip，用 `zoom_enabled` / `scroll_enabled` 控制用户缩放与平移，并借助 `LOD` 与 `64-bar` 块摘要保持流畅。 | [配置与布局](api-config.md)、[View API 速查](api-view.md)、[性能](performance.md) |
| 指标 | 使用 27 个内置指标或编写编译期 Rust 自定义指标，从图例切换输出，在参数弹窗中编辑参数，并把指标绑定到 Y 轴。 | [指标](indicators.md)、[自定义指标](custom-indicators.md) |
| 画线与覆盖物 | 用 18 个内置工具画线，支持锚点编辑与吸附、锁定与显隐、用 `remove_overlay` 按 id 删除未锁定的 Overlay、在样式面板中修改选中对象样式、把工具栏折叠为分组，并以 `overlay_store` v1 JSON 保存覆盖物。 | [画线与覆盖物](overlays.md)、[View API 速查](api-view.md) |
| 坐标轴与显示 | 在同一窗格放置多条 Y 轴（Linear、Log、Percent），调整 `AxisLayoutOptions` 与 `DisplayOptions`，并用 `AxisTickFormatters` 和 `TooltipFormatter` 定制标签。 | [坐标轴与显示](axes-and-formatting.md) |
| 事件与标记 | 通过 `ChartEventListener` 订阅 12 类 `ChartEvent`，并展示宿主拥有的只读 `ChartMarker` 气泡，支持悬停摘要与固定详情卡片。 | [事件](events.md)、[事件标记](markers.md) |
| 主题与语言 | 在深/浅 `Theme` 预设间切换，用 `ThemeOverrides` 覆盖单个 token，选择 `Locale`，并把 `ChartStyle` 与字体族搭配使用。 | [主题与外观](theming.md) |
| 导出与无障碍 | 用 `export_svg` 导出已求解场景，读取 `accessibility_summary`，并通过快捷键用键盘操作图表。 | [View API 速查](api-view.md) |
| 性能与规模 | 凭借四档 `LOD`、`64-bar` 块摘要、指标增量同步，以及带 `P95` 预算的 P7/P8/P10 回归门禁，支持 10 万至 100 万 bar。 | [性能](performance.md) |

## 宿主职责

- 宿主拥有窗口、GPUI 实体、布局与全部行情数据：它创建 `Entity<KLineChartView>`，保存在自身状态里，并决定图表在界面中的位置。
- KLineGP 提供图表视图、场景构建、输入处理与绘制，只在宿主分配的边界内绘制，不负责开窗或安排布局。
- 库不内置真实行情源或网络客户端；数据通过 `Series`、`DataLoader` 与 `Tick` 注入，实时更新由宿主调用 `push_tick` 或 `push_bar`，宿主也可以实现 `DataLoader::subscribe`，让视图自动管理实时订阅会话。
- 本仓库的 Web 与桌面预览只使用合成数据。

## 全局边界

- **时区**：时间标签仅支持固定 UTC 偏移，不支持 IANA 时区或夏令时；见[坐标轴与显示](axes-and-formatting.md)。
- **数据**：不内置真实行情源或网络客户端；宿主自行接入行情源，并通过实现 `DataLoader::subscribe` 提供实时更新，视图可自动管理订阅生命周期；见[数据接入](data-integration.md)。
- **扩展性**：自定义指标仅支持编译期实现。不支持 script/DSL/Python、动态库、热加载或任意自定义图元，也不支持自定义 Overlay/图元注册；见[自定义指标](custom-indicators.md)。
- **导出**：`export_svg` 仅返回场景级 SVG 字符串，不提供 PNG/JPEG/BMP 位图导出；见[View API 速查](api-view.md)。
- **事件**：`ChartEventListener` 覆盖十二类状态事件，不提供更细的事件域、优先级、条件过滤或异步队列，所有监听器按注册顺序同步广播；见[事件](events.md)。
- **事件标记**：标记层只读，只在主价格窗格绘制；不提供标记级键盘导航或 Tab 聚焦，高密度标记在主图边缘可能被跳过，标记也不会写入 `overlay_store`；见[事件标记](markers.md)。
- **平台**：发布产物在 macOS arm64 上验证；CI 在 Linux x86_64 与 Windows x86_64 上执行工作区构建以及 `klinegp-core` 与 GPUI headless 测试；性能预算基线仅在 macOS arm64 上度量。

## 下一步

- [快速开始](getting-started.md)：安装 crate 并打开第一个窗口。
- [嵌入](embedding.md)：挂载图表实体、注入数据并订阅事件。
- [View API 速查](api-view.md)：本页每项能力的运行时方法。
- [性能](performance.md)：负载、测量口径与回归门禁。
