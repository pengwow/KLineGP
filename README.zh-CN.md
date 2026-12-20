# KLineGP

语言：[简体中文](README.zh-CN.md) | [English](README.md)

KLineGP 是使用 Rust 编写的桌面金融 K 线图表组件：`klinegp-core` 负责数据、坐标、指标、画线与场景构建等纯计算，`klinegp-gpui` 基于 GPUI 0.3 负责离屏准备、绘制、文本缓存与输入适配，`klinegp` 提供统一门面和带版本的 Overlay JSON 持久化。

它是可嵌入桌面应用的 Rust 库；同仓的 `demo/preview-web/` 提供 GPUI Web（`wasm32-unknown-unknown`）静态预览，用同一套 Rust/GPUI 代码在浏览器中绘制图表。它本身不抓取行情、不连接交易接口，也不包含完整交易终端。宿主负责提供 `Bar`/`Tick`/成交额数据，并通过 `Series`、`DataLoader` 与 `Tick` 注入图表。

当前 workspace 版本为 `0.1.0`，许可证为 Apache-2.0。

## 界面预览

> Web 预览（GPUI Web / WebAssembly，合成演示数据，需要支持 WebGPU 或 WebGL2 的桌面浏览器）：[https://pengwow.github.io/KLineGP/](https://pengwow.github.io/KLineGP/) · 源码与本地构建：[demo/preview-web/](demo/preview-web/README.md)。

Web 预览演示离线且确定性的 Tick 模拟播放、最新价虚线，以及带最近成交的动态盘口。全部行情数据（包括 K 线、盘口档位与成交）均为确定性合成数据，不是实时行情，也不是真实盘口或撮合结果。

![KLineGP Web 预览：KLINE-DEMO 在 1m 周期的 1× Tick 模拟播放中，展示 68.85 的蓝色最新价虚线，以及右侧动态盘口与最近成交](demo/preview-web/assets/readme-overview.jpg)

<p align="center"><sub>Web 预览：KLINE-DEMO · 1m · 1× Tick 模拟播放（Ticks 6、Bars 20,001、Last 68.85）。图中 K 线、盘口与最近成交均为确定性合成数据。</sub></p>

其余截图来自仓库内真实运行的 GPUI 示例窗口（macOS 2x，深/浅主题使用同一组确定性合成演示数据，不包含真实行情）：

![KLineGP 四窗格分析视图：深色主题、主图蜡烛与均线、成交量、MACD、RSI，以及悬停在右侧的十字光标和 OHLC tooltip](docs/images/analysis-dark.webp)

<p align="center"><sub>四窗格分析视图：主图 + 成交量 + MACD + RSI，十字光标与 OHLC tooltip</sub></p>

| 画线工作台 · 深色 | 画线工作台 · 浅色 |
|:---:|:---:|
| ![KLineGP 画线工作台深色主题：绿色填充的平行通道、紫色虚线平行直线、蓝色趋势线与工具栏](docs/images/overlays-dark.webp) | ![KLineGP 画线工作台浅色主题：同样的平行通道、平行直线和趋势线，展示可切换主题与工具栏](docs/images/overlays-light.webp) |

<p align="center"><sub>画线工作台（P33 视觉基线）：平行通道（3 锚点、可填充）与平行直线，以及深/浅主题切换；后续新增的画笔、标注与标签已加入工具栏，未重拍这张历史截图</sub></p>

## 主要能力

### 数据与加载

- `Series` 支持已收盘 bar、正在形成的 bar、可选成交额副列与自缩放摘要；`Period` 提供固定周期，时间统一为 UTC 毫秒。
- `DataLoader` 提供异步历史数据加载、请求票据与 generation 防过期响应；接近左边界时自动请求更早分页，支持加载中/失败/重试提示、切换品种与周期。
- `push_tick` 将宿主推送的 tick 合并到 forming bar 或滚动出新 bar；上游负责 tick 的周期桶对齐。

### 图表、指标与画线

- 默认四 pane 分析布局（主图、成交量、MACD、RSI），可用 `ChartConfig::single_pane()` 切为单 pane；支持拖动分隔条、图例切换输出与指标参数弹窗。
- `ChartConfig::show_last_price_line`（默认关闭）在主图最新收盘价处绘制水平虚线，并在右侧价格轴显示匹配的价格标签；随 `push_tick` / `set_data` 更新，价格超出当前可见范围时隐藏，是显示图元而非可编辑 Overlay。
- 六种主图形态：`CandleSolid`、`CandleStroke`、`CandleUpStroke`、`CandleDownStroke`、`Ohlc`、`Area`；`KLineChartView::set_chart_style` 可在运行时切换。
- 27 个内置指标：`Ma`、`Ema`、`Vol`、`Macd`、`Boll`、`Kdj`、`Rsi`、`Sma`、`Bbi`、`Bias`、`Brar`、`Cci`、`Dmi`、`Cr`、`Psy`、`Dma`、`Trix`、`Obv`、`Vr`、`Wr`、`Mtm`、`Sar`、`Ao`、`Roc`、`Pvt`、`Emv`、`Avp`；输出图元为折线、柱状与圆点。
- core 提供 `Indicator` trait、`IndicatorRuntime` 与 `IndicatorSet` 扩展原语；View 的运行时增删接口当前管理内置指标实例。
- 18 个内置 Overlay：`TrendLine`、`Ray`、`HorizontalLine`、`VerticalLine`、`Rect`、`Fibonacci`、`FibRetracement`、`HorizontalRay`、`HorizontalSegment`、`VerticalRay`、`VerticalSegment`、`StraightLine`、`PriceLine`、`ParallelChannel`、`ParallelStraightLine`、`Brush`、`SimpleAnnotation`、`SimpleTag`。
- Overlay 使用数据坐标锚点，支持创建、命中、选择、整体拖动、锚点编辑、吸附、锁定、显隐、运行时样式修改与可配置工具栏。`ParallelChannel`/`ParallelStraightLine` 需要依次放置 3 个锚点：前两个确定方向，第三个确定同方向的另一条线；通道在 `style.fill = true` 时以半透明带填充裁剪到主图，`fill = false` 时只画两条边界。`Brush` 是按住拖动采样的自由笔画，保留 1..=1024 个连续时间、原始价格锚点，默认不做 OHLC/整数吸附；整条笔画是一个对象，可整体拖动/锁定/显隐/删除，无逐点手柄，实线绘为开放折线、虚线逐段绘制且忽略填充。`SimpleAnnotation`/`SimpleTag` 是单锚点文本类，`text` 必须为非空单行且不超过 160 个字符：单击创建后使用占位 `"Text"`，宿主可用 `Overlay::with_text` 构造或 `KLineChartView::set_overlay_text` 原子改文；标注为调色板色圆点、引线与无背景文字，标签额外使用调色板色圆角底和 `theme.bg` 文字，布局夹在主图内。`klinegp::overlay_store` 提供带格式版本号的 JSON 序列化/反序列化、未知版本拒绝与重复 id 校验；旧固定工具 JSON 省略 `text`，文本类内容在同一 v1 信封中保存。

### 坐标轴、显示与宿主集成

- 同一 pane 可定义多条独立 Y 轴，支持左右位置、反向、固定范围、按轴绑定指标、独立自缩放及按轴坐标换算。
- 支持中/英文界面文案（`Locale`）、深/浅主题、`ThemeOverrides` 局部 token 覆盖与重置、显示精度/千分位/时区偏移选项。
- 可注入 `AxisTickFormatters`（价格轴、时间轴刻度）与 `TooltipFormatter`（OHLC tooltip 内容回调），并有运行时轴尺寸/窗格间距选项 `AxisLayoutOptions`。
- `ChartEvent`、`ChartEventListener` 订阅五类状态变化：可见范围、十字光标、Overlay 列表、当前选择、活动画线工具。
- `HotkeyKey`、`HotkeyAction`、`HotkeyBinding`、`HotkeyBindings` 支持焦点内键位覆盖、禁用内置键和执行预定义图表动作；`ChartConfig.hotkeys` 设默认值，`hotkeys()`/`set_hotkeys()` 运行时替换。
- 当前通过 `KLineChartView::export_svg` 将已求解场景导出为 SVG 字符串；不依赖窗口截图。
- 基础无障碍支持：Tab 可聚焦、键盘操作与 `accessibility_summary()` 摘要文本。

### 大数据与性能工程

- 四档 LOD、Series 64-bar 块摘要、指标增量同步与精确列聚合，支撑 10 万至 100 万 bar 的交互与全览。
- 仓库包含固定负载的离线场景构建基准、真实窗口帧工作基准与 1M 全览基准；这些是 KLineGP 自身的回归门禁，不是与其它库的横评。

## 仓库结构

```text
crates/
  klinegp-core/   纯计算内核；不依赖 GPUI
  klinegp-gpui/   GPUI 0.3 适配层、KLineChartView/Element、painter、文本缓存与输入事件
  klinegp/        统一门面：重导出 core/gpui，并提供 overlay_store 持久化
docs/
  adr/            架构决策记录与索引
  research/       功能差距与补齐路线
  superpowers/    各阶段规格、报告与验证证据
  benchmark.md    性能口径、历史基线与门禁说明
  benchmarks/     P7/P8/P10 固定机器基线 JSON
scripts/          性能门禁与补充负载脚本
demo/
  preview-web/    GPUI Web 静态预览站（独立 Cargo workspace；Trunk + wasm32-unknown-unknown）
```

`klinegp-core` 必须保持与 GPUI 解耦；CI 会检查 core 的依赖树不含 GPUI，并检查只存在单一 `gpui 0.3.0`。`klinegp-gpui` 的两个 feature 均为可选：

- `gpui-test-support`：仅测试用，开启 GPUI 的 `TestAppContext`；不进入生产依赖树。
- `p17-present-probe`：可选的 present/vsync/帧间隔诊断探针，默认关闭且不用于性能门禁。

## 快速开始

工具链由 [rust-toolchain.toml](rust-toolchain.toml) 固定为 Rust `1.100.0`（edition 2024，含 rustfmt/clippy）。宿主直接依赖图表库时，需使用与 `klinegp-gpui` 一致的 `gpui 0.3.0`。真实窗口示例需要可用的桌面会话，性能基线以 macOS arm64 固定机为准。

```sh
# 编译检查与全量测试
cargo check --workspace
cargo test --workspace --all-targets

# 启用 GPUI 测试支持的完整测试套件
cargo test -p klinegp-gpui --features gpui-test-support --tests

# 运行真实窗口示例
cargo run --release -p klinegp-gpui --example basic_candles
```

更多可运行入口位于 `crates/klinegp-gpui/examples/`：`loader_demo`（历史加载与自动翻页）、`realtime_feed`（实时 tick）、`p6_overlay_demo`（Overlay 画线与编辑），以及 `p7_bench`/`p8_scale_bench`/`p10_fullview_bench` 等基准示例。`basic_candles` 提供 `--crosshair-demo`、`--p6-demo --showcase`（README 画线展示组合）、`--zoom-check`、`--frame-bench` 等命令行入口，具体以示例源码和阶段报告为准。

### 嵌入 GPUI 宿主

宿主负责创建窗口与 `Entity`，并在 `Render` 中把图表实体挂入布局。下面是最小挂载示例：

```rust
use gpui::{Context, Entity, Render, Window, div, prelude::*};
use klinegp::{ChartConfig, KLineChartView, Series, Theme};

struct ChartHost {
    chart: Entity<KLineChartView>,
}

impl ChartHost {
    fn new(series: Series, cx: &mut Context<Self>) -> Self {
        let chart = cx.new(|cx| {
            KLineChartView::new(series, ChartConfig::single_pane(), Theme::dark(), cx)
        });
        Self { chart }
    }
}

impl Render for ChartHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.chart.clone())
    }
}
```

默认 `ChartConfig::default()` 使用四 pane 分析布局；从空数据开始时可先构造空 `Series`，再用 `set_data` 注入。示例中的 `ChartHost` 只负责挂载，实际应用还需在 `gpui_platform::application()` 中创建窗口并注册该实体。

## 测试与质量门禁

CI 的静态检查与测试口径如下：

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p klinegp-gpui --features gpui-test-support --all-targets -- -D warnings
cargo test --workspace --all-targets
cargo test -p klinegp-gpui --features gpui-test-support --tests
```

性能门禁脚本（结果以对应阶段报告为准）：

```sh
bash scripts/bench_gate.sh --baseline docs/benchmarks/p7-baseline.json
bash scripts/frame_gate.sh --baseline docs/benchmarks/p8-frame-baseline.json
bash scripts/fullview_gate.sh --baseline docs/benchmarks/p10-fullview-baseline.json
```

P7 是纯 core 场景构建的离线 P95，P8 是 100k 数据真实窗口帧工作 P95，P10 是 1M 全览真实窗口帧工作 P95；后两者要求固定机器与已登录、未锁屏的 GUI 会话，不能拿托管 runner 的数值直接与本地基线比较。回归阈值为超过对应 P95 基线 15%，门禁不会自动放宽阈值。

**最近一次本地验证记录（P41，2026-12-20）**：workspace 552 项测试（81 个测试二进制）与 GPUI feature 140 项测试（30 个二进制）通过，fmt、两套严格 clippy 与 `git diff --check` 通过。本地门禁未全绿：P7 首跑/复跑分别 FAIL 54.709/58.375 µs（+96.56%/+109.73%）；P8/P10 需要未锁屏桌面，本轮确认 `CGSSessionScreenIsLocked=true` 后未启动，均无结果。未改基线、阈值或固定 workload，不能宣称性能保持或门禁通过。详见 [P41 报告](docs/superpowers/specs/2026-12-20-klinegp-p41-multi-event-subscriptions-report.md)；P40 见 [P40 报告](docs/superpowers/specs/2026-12-20-klinegp-p40-grouped-toolbar-hover-switch-report.md)。

## 已知边界与后续

- 性能：P7 最近两次失败，P8/P10 因桌面锁定未执行、无结果；需要在空闲、未锁屏的固定机/运行器上解锁复验并定位资源噪声与真实退化；人工逐像素截图验收也不是现有自动测试的替代品。
- Overlay：目前 18 个内置种类，路线列出的内置类型均有对应实现；已提供默认关闭的可选选中样式面板（`ChartConfig::overlay_style_editor`，主题 8 色、实线/虚线、1.5/3/6 px、填充、百分比标签、重置，316×132 浮层，图表区不足 332×148 或参数弹窗时隐藏）。另有默认关闭的可选分组工具栏（`ChartConfig::overlay_toolbar_groups`，顶层选择/线条/水平垂直/形态/文本/删除/锁定/可选主题，共 7/8 个按钮，四组下拉菜单覆盖全部 18 种画线工具；600px 含主题为 1 行 30px，300px 为 2 行 60px，同组再点/Escape/菜单外点击收起，菜单已展开时悬停其他分组按钮可切换菜单（菜单关闭时悬停不展开；悬停切换后的首次点击固定为正常展开、再次点击才收起）；菜单展开且图表聚焦时，无修饰键方向键/Home/End 或 Tab/Shift+Tab 在菜单内循环移动待确认高亮（焦点保留图表包装层），Enter/Space 提交高亮工具，Escape 收起，无高亮时 Enter/Space 不提交，鼠标点击分组或菜单项后焦点回图表）。默认平铺固定工具栏仍为 21/22 个按钮并在 600px 下换为 3 行。仍无自定义 Overlay 注册、自定义分组/重排/搜索、菜单关闭时的悬停自动展开、子菜单、滚动或对所有子控件/编程聚焦的通用焦点陷阱；样式面板无任意 RGB/透明度、任意线宽输入、多选、样式复制或撤销栈。文本类仍无画布内输入/弹窗编辑器、输入法组合编辑、字体/字号/多行/富文本或旋转，仅支持单行纯文本、固定 12px 字号与主题配色、最多 160 字符，内容由宿主在创建或运行时 API 设置。自由画笔最多 1024 个点，暂无按距离节流、平滑、压感、橡皮擦或撤销栈。新工具、样式面板与分组工具栏均未纳入性能门禁 workload。
- 扩展面：core 具备指标 trait 扩展原语，但还没有 View 级自定义指标工厂/注册表、自定义 Overlay/图元注册或稳定的第三方序列化协议；快捷键目前映射预定义动作，不提供任意回调注册或全局快捷键。
- 导出（库 API）：目前仅有场景级 SVG 字符串导出，库本身未提供 PNG/JPEG/BMP 位图导出、剪贴板复制或设备倍率控制；Web 预览的 PNG 按钮导出当前宿主画布快照，不属于库 API。
- 集成：`ChartEventListener` 支持共享多回调的注册顺序同步广播、订阅 ID 移除与清空，View 提供带基线语义的动态订阅 API；仍覆盖五类状态事件，尚未提供更细的交互/主题/指标事件域或优先级/条件过滤/异步队列；时区仅支持固定 UTC 偏移，不解析 IANA 时区或夏令时。
- 数据：项目不内置真实行情源或实时订阅生命周期，需宿主自行接入并调用加载器/tick 推送。

这些边界中的一部分已在 [功能差距与补齐路线](docs/research/2026-12-19-klinegp-feature-gap-roadmap.md) 中形成建议；该文档是 P18C 基线快照，P19 之后已完成的指标/画线/图表形态/多轴/本地化/格式化/主题/事件/快捷键等进展请以各阶段报告为准。

## 文档索引

- [ADR 索引](docs/adr/README.md)：关键设计取舍与状态。
- [性能基线说明](docs/benchmark.md)：P7–P17 口径、环境、历史基线与复跑命令；P19–P41 的门禁结果见各阶段报告。
- [功能差距与补齐路线（P18C 快照）](docs/research/2026-12-19-klinegp-feature-gap-roadmap.md)：仍待补齐的 P2/P3 事项与优先级依据。
- [Web 预览站设计与可行性分析](docs/superpowers/specs/2026-12-20-klinegp-preview-web-design.md)：`demo/preview-web` 的目录、单线程 WASM 构建、Pages 部署与验收边界。
- [P30 主题覆盖报告](docs/superpowers/specs/2026-12-20-klinegp-p30-theme-overrides-report.md)
- [P31 事件订阅报告](docs/superpowers/specs/2026-12-20-klinegp-p31-chart-events-report.md)
- [P32 快捷键与历史验证报告](docs/superpowers/specs/2026-12-20-klinegp-p32-hotkeys-report.md)
- [P33 平行通道与平行直线报告](docs/superpowers/specs/2026-12-20-klinegp-p33-parallel-overlays-report.md)
- [P34 自由画笔报告](docs/superpowers/specs/2026-12-20-klinegp-p34-brush-report.md)
- [P35 文本标注与标签报告](docs/superpowers/specs/2026-12-20-klinegp-p35-text-overlays-report.md)
- [P36 选中 Overlay 样式编辑面板报告](docs/superpowers/specs/2026-12-20-klinegp-p36-overlay-style-editor-report.md)
- [P37 可选分组 Overlay 工具栏报告](docs/superpowers/specs/2026-12-20-klinegp-p37-grouped-toolbar-report.md)
- [P38 分组 Overlay 工具栏键盘导航报告](docs/superpowers/specs/2026-12-20-klinegp-p38-grouped-toolbar-keyboard-report.md)
- [P39 分组 Overlay 工具栏 Tab 焦点闭环报告](docs/superpowers/specs/2026-12-20-klinegp-p39-grouped-toolbar-tab-navigation-report.md)
- [P40 分组 Overlay 工具栏悬停切换报告](docs/superpowers/specs/2026-12-20-klinegp-p40-grouped-toolbar-hover-switch-report.md)
- [P41 可增删的多事件订阅报告](docs/superpowers/specs/2026-12-20-klinegp-p41-multi-event-subscriptions-report.md)（最新验证摘要见上文）
- 阶段报告与证据目录：`docs/superpowers/specs/`；早期设计规格与历史记录也位于 `docs/superpowers/`。

## 许可证

Apache License 2.0，详见 [LICENSE](LICENSE)。
