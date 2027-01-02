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
| 逐笔聚合 | 使用独立的 `klinegp-agg` crate 将逐笔 `TradeTick` 成交转换为多周期 OHLCV `Bar` 值：固定名义时长桶对齐到 UTC epoch，日历周期遵循 `ChartTimeZone`（默认固定 UTC 偏移，启用可选 `iana-timezone` feature 时支持 IANA/DST），无效、非交易时段、重复或乱序的逐笔成交会以确定性方式报告，且零副作用。不内置交易日历、节假日表、网络行情源或持久化。 | [逐笔聚合](aggregation.md) |
| 图表与窗格 | 使用四窗格分析布局或单窗格，通过 `ChartStyle` 切换 6 种主图形态，在运行时创建/删除指标窗格、设置窗格高度比例并最大化或恢复窗格，显示最新价虚线，悬停查看十字光标 tooltip，用 `zoom_enabled` / `scroll_enabled` 控制用户缩放与平移，并借助 `LOD` 与 `64-bar` 块摘要保持流畅。 | [配置与布局](api-config.md)、[View API 速查](api-view.md)、[性能](performance.md) |
| 终端 TUI | 通过公开的 `klinegp-tui` crate 在终端渲染同一套 core 场景，支持 truecolor、256 色、16 色与单色调色板、盲文子格几何和 CJK 文本；或运行 `klinegp` CLI，用 CSV/合成数据并通过键盘平移、缩放、跟随与重置。键盘十字光标、tooltip 与图例数值、宿主提供的只读 Overlay 与 Marker（鼠标悬停/点击或键盘选择）、播放/速度/主题/周期/重置控制，以及宿主驱动的 `apply_tick`/`apply_bar` 更新见 [终端 TUI](terminal.md)；CLI 提供 `--play`、`--speed`、`--theme`，`--once`/`--ansi` 快照保持稳定。自 0.8.0 起，TUI 在每个窗格上以 Bubble/Dot/Flag 形状以及调色板或自定义 RGBA 颜色布局标记（按终端颜色模式量化），并对标记做悬停命中测试。固定标记详情卡片、标记键盘导航与 `ChartLinkGroup` 联动仅 GPUI 支持，`marker_store` 是宿主侧持久化门面、尚未接入 CLI/TUI，而 TUI 仍是只读分析渲染端，不支持编辑、参数弹窗或实时数据流。TUI 为图表级时区提供 `time_zone()` / `set_time_zone(zone)` 宿主 API，但没有交互式时区选择器或 CLI 参数。 | [终端 TUI](terminal.md)、[快速开始](getting-started.md)、[Web 演示](web-demo.md) |
| 指标 | 使用 27 种内置指标或用 Rust 编写编译期自定义指标（可通过共享只读 `IndicatorCatalog` 跨 View 共享定义），支持 Step/Band 输出、逐输出样式覆盖、快照捕获、图例开关、参数弹窗与 Y 轴绑定。 | [指标](indicators.md)、[自定义指标](custom-indicators.md) |
| 画线与覆盖物 | 使用 18 种内置工具绘图、磁吸调整锚点，用平台修饰键点击多选、Shift 框选与成组拖动，批量锁定/显隐/样式/删除，支持带事务的撤销/重做（`history_capacity`）、版本化剪贴板复制/剪切/粘贴与 `PasteOffset::{Auto, None, Data}` 偏移、再制，以及宿主模态文本编辑（`begin_overlay_text_edit` / `commit_overlay_text_edit` / `cancel_overlay_text_edit`；0.7.0 的 IME 门禁未通过，因此不交付画布内联编辑器）；支持折叠分组工具栏并保存为 `overlay_store` v2 JSON。 | [画线与覆盖物](overlays.md)、[View API 速查](api-view.md) |
| 工作区快照 | 用带版本号的 `workspace_store` v2 JSON（仍可读取 v1）捕获并原子恢复 Overlay、指标、窗格布局/Y 轴、主图形态、显示选项、图表时区与主题覆盖；可选择 `RestoreStrategy::Strict` 或 `SkipUnknown`，校验失败时不修改 View。 | [画线与覆盖物](overlays.md)、[View API 速查](api-view.md) |
| 坐标轴与显示 | 在单个窗格内放置多条 Linear、Log 或 Percent 模式的 Y 轴，调整 `AxisLayoutOptions` 与 `DisplayOptions`，用 `AxisTickFormatters` 和 `TooltipFormatter` 格式化标签，并用 `format_big_number`（`BigNumberStyle`）格式化大数。 | [坐标轴与显示](axes-and-formatting.md) |
| 时区与 DST | 默认使用固定 UTC 偏移，也可把图表级 `ChartTimeZone` 设为固定偏移或宿主 `TimeZoneResolver`；启用可选 `iana-timezone` feature 后可用内置 jiff tzdb 获得 IANA 时区与 DST。时间轴标签、十字光标气泡、tooltip 时间与后缀按各自时间戳独立解析，因此春季跳变与秋季回退逐 bar 显示；GPUI 提供 `ChartConfig.time_zone` / `set_time_zone`，TUI 提供 `TuiApp::time_zone()` / `set_time_zone`。 | [坐标轴与显示](axes-and-formatting.md) |
| 事件与标记 | 通过 `ChartEventListener` 订阅 16 个 `ChartEvent` 变体（状态批次、`HistoryChanged`、手势/动作事件、`CustomHotkey` 与两个宿主模态文本编辑事件），并在任意有效窗格上显示宿主拥有、只读的 `ChartMarker` 标注，支持 Bubble/Dot/Flag 形状、调色板或自定义 RGBA 颜色、悬停摘要与固定详情卡片（GPUI）、`[`/`]` 键盘导航（GPUI）、每帧 `MarkerLayoutStats` 与严格的 `marker_store` v1 JSON。联动一组 GPUI 视图可镜像其主窗格时间窗口与十字光标。 | [事件](events.md)、[事件标记](markers.md)、[交互与快捷键](interaction.md) |
| 视图联动（GPUI） | 将多个 `KLineChartView` 实体放入同一个 `ChartLinkGroup`，按时间跨视图与周期镜像主窗格可见时间窗口与十字光标；挂接是被动的，同伴通过正常状态路径静默应用，只有主窗格/时间轴被联动，且组只持有弱成员。 | [交互与快捷键](interaction.md)、[View API 速查](api-view.md) |
| 主题与语言 | 在深/浅 `Theme` 预设间切换，用 `ThemeOverrides` 覆盖单个 token，选择 `Locale`，并把 `ChartStyle` 与字体族搭配使用。 | [主题与外观](theming.md) |
| 导出与无障碍 | 用 `export_svg` 导出已求解场景，读取 `accessibility_summary`，并通过快捷键用键盘操作图表。 | [View API 速查](api-view.md) |
| 性能与规模 | 凭借四档 `LOD`、`64-bar` 块摘要、指标增量同步，以及带 `P95` 预算的 P7/P8/P10 回归门禁，支持 10 万至 100 万 bar。 | [性能](performance.md) |

## 宿主职责

- 宿主拥有窗口、GPUI 实体、布局与全部行情数据：它创建 `Entity<KLineChartView>`，保存在自身状态里，并决定图表在界面中的位置。
- KLineGP 提供图表视图、场景构建、输入处理与绘制，只在宿主分配的边界内绘制，不负责开窗或安排布局。
- 库不内置真实行情源或网络客户端；数据通过 `Series`、`DataLoader` 与 `Tick` 注入，实时更新由宿主调用 `push_tick` 或 `push_bar`，宿主也可以实现 `DataLoader::subscribe`，让视图自动管理实时订阅会话。
- 本仓库的 Web 与桌面预览只使用合成数据。

## 全局边界

- **时区：** 时间标签使用图表级 `ChartTimeZone`，按各自时间戳解析。默认支持固定偏移；IANA/DST 规则需要默认关闭的 `iana-timezone` feature 或宿主 `TimeZoneResolver`。没有交互式时区选择 UI，不在线更新 tzdb，不做交易时段或本地时间切桶，`Bar.ts` 始终是 UTC 毫秒；秋季回退可能重复本地标签。见[坐标轴与显示](axes-and-formatting.md)。
- **数据**：不内置真实行情源或网络客户端；宿主自行接入行情源，并通过实现 `DataLoader::subscribe` 提供实时更新，视图可自动管理订阅生命周期；见[数据接入](data-integration.md)。
- **扩展性**：自定义指标仅支持编译期实现。不支持 script/DSL/Python、动态库、热加载或任意自定义图元，也不支持自定义 Overlay/图元注册。`indicator_snapshots()` 捕获指标状态，`workspace_store` 负责批量工作区恢复（含指标、Overlay 与窗格）；文件 I/O 与存储仍由宿主实现；见[自定义指标](custom-indicators.md)与[画线与覆盖物](overlays.md)。
- **导出**：`export_svg` 仅返回场景级 SVG 字符串，不提供 PNG/JPEG/BMP 位图导出；见[View API 速查](api-view.md)。
- **事件**：`ChartEvent` 共 16 个变体：10 个状态批次事件、3 个手势/动作事件（`ViewportAction`、`CandleBarClicked`、`PaneDividerDragged`）、单独派发的 `CustomHotkey` 与两个宿主模态文本编辑事件（`OverlayTextEditRequested`/`OverlayTextEditClosed`）；不提供优先级、条件过滤或异步队列，所有监听器按注册顺序同步广播；见[事件](events.md)。
- **事件标记**：标记层只读，可指向有效布局中存在的任意窗格（默认 `PaneId(0)`）。形状为 `Bubble`（默认）、`Dot` 与 `Flag`；颜色为 `OverlayColor::Palette` 或 `Custom` RGBA；高密度标记在绘图区边缘可能被跳过。`[`/`]` 键盘导航与固定详情卡片仅 GPUI 支持（没有 Tab 聚焦或逐标记无障碍语义），TUI 会渲染并命中测试多窗格标记，但不支持固定卡片或标记键盘导航，`marker_store` v1 为宿主侧持久化，标记也绝不会进入 `overlay_store` 或工作区快照；见[事件标记](markers.md)。
- **视图联动**：`ChartLinkGroup` 只存在于 GPUI 适配层（由 `klinegp` 重导出），TUI 不支持，且只同步主窗格的可见时间窗口与十字光标。窗格、Overlay、标记、选择、活动工具、主题、指标、历史、视口动作与宿主事件都不联动；不支持跨窗口或跨进程同步，没有全局注册表，组既不序列化，也不是 `ChartEvent` 负载的一部分；见[交互与快捷键](interaction.md)。
- **文本编辑**：0.7.0 因 IME 门禁未通过，仅交付宿主模态回写路径；不提供画布内联编辑器、输入法组合、多行或富文本。文本上限为 160 个 Unicode 标量；见[画线与覆盖物](overlays.md)。
- **平台**：发布检查与发布在 Linux x86_64（`ubuntu-latest`）上运行；CI 在 Linux x86_64 与 Windows x86_64 上执行工作区构建以及 `klinegp-core` 与 GPUI headless 测试；真实窗口验证与性能预算基线仍仅在 macOS arm64 上度量。

## 下一步

- [快速开始](getting-started.md)：安装 crate 并打开第一个窗口。
- [嵌入](embedding.md)：挂载图表实体、注入数据并订阅事件。
- [View API 速查](api-view.md)：本页每项能力的运行时方法。
- [性能](performance.md)：负载、测量口径与回归门禁。
