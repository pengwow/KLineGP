# KLineGP

语言：[简体中文](README.zh-CN.md) | [English](README.md)

KLineGP 是使用 Rust 编写的桌面金融 K 线图表组件：`klinegp-core` 负责数据、坐标、指标、画线与场景构建等纯计算，`klinegp-gpui` 基于 GPUI 0.3 负责离屏准备、绘制、文本缓存与输入适配，`klinegp` 提供统一门面和带版本的 Overlay JSON 持久化。

它是可嵌入桌面应用的 Rust 库。同仓 Demo 用同一套 Rust/GPUI 代码渲染图表：`demo/preview-web/` 是 GPUI Web（`wasm32-unknown-unknown`）静态预览，在浏览器中运行；`demo/preview-desktop/` 是用 gpui-kit 构建窗口外壳的原生桌面预览。它们本身都不抓取行情、不连接交易接口，也不包含完整交易终端。宿主负责提供 `Bar`/`Tick`/成交额数据，并通过 `Series`、`DataLoader` 与 `Tick` 注入图表。

当前发布版本为 `0.1.0`，许可证为 Apache-2.0。

## 界面预览

> Web 预览（GPUI Web / WebAssembly，合成演示数据，需要支持 WebGPU 或 WebGL2 的桌面浏览器）：[https://pengwow.github.io/KLineGP/](https://pengwow.github.io/KLineGP/) · 源码与本地构建：[demo/preview-web/](demo/preview-web/README.md)。

Web 预览演示离线且确定性的 Tick 模拟播放、最新价虚线，以及带最近成交的动态盘口。全部行情数据（包括 K 线、盘口档位与成交）均为确定性合成数据，不是实时行情，也不是真实盘口或撮合结果。

两个预览的**单图工作台**默认还演示一个编译期 Rust 自定义指标 `CHANNEL`（最高最低通道，默认窗口 20）：主图图例显示 `CHANNEL(20)` 的 `UPPER` / `LOWER` / `MID` 三个输出，指标弹层的主图分组可开关它，图例的「参数」入口可修改「窗口 / Window」。定义由 [custom_indicator.rs](demo/preview-data/src/custom_indicator.rs) 同时提供给 Web 与桌面预览；两个「性能矩阵」视图保持原有固定内置负载，不加载 CHANNEL。

![KLineGP Web 预览：KLINE-DEMO 在 1m 周期的 1× Tick 模拟播放中，展示 68.85 的蓝色最新价虚线，以及右侧动态盘口与最近成交](demo/preview-web/assets/readme-overview.jpg)

<p align="center"><sub>Web 预览：KLINE-DEMO · 1m · 1× Tick 模拟播放（Ticks 6、Bars 20,001、Last 68.85）。图中 K 线、盘口与最近成交均为确定性合成数据。</sub></p>

Web 预览还有一个独立的「**性能矩阵**」视图，用于在浏览器内观测性能：`1×1`–`4×4` 张相互独立的图表，每格可选 `2,000`/`20,000`/`100,000` 根（总根数预算 400,000），支持轻量/标准/分析剖面、多标的/多周期维度、同步脉冲/自动平移驱动，预热 60 帧后采样 600 帧，并可导出原始 JSON。HUD 展示主线程 rAF 回调节拍与可相加的图表 CPU 工作；它不是显示 FPS 或 GPU 完成时间，不套用固定 60 Hz 的通过/失败门禁，也不与 native 数值比较。控件、口径与边界见 [demo/preview-web/README.md](demo/preview-web/README.md)。

![KLineGP Web 性能矩阵：4×4 共 16 张独立 K 线图，每格 20,000 根、轻量剖面与同步脉冲；完成后的 HUD 展示回调节拍与图表 CPU 工作](demo/preview-web/assets/matrix-overview.jpg)

<p align="center"><sub>Web 性能矩阵（本地 Chrome / WebGPU，1280×720 CSS，DPR 2）：4×4 × 每格 20,000 根 × 轻量剖面 × 同步脉冲。HUD 是浏览器内观测，不是 native 基准或实际显示 FPS 的声明。</sub></p>

> 桌面预览（原生桌面窗口，gpui-kit 1.0 外壳 + `KLineChartView`，确定性合成数据）：运行 `cargo run --manifest-path demo/preview-desktop/Cargo.toml` · 源码与说明：[demo/preview-desktop/](demo/preview-desktop/README.md)。

![KLineGP 桌面预览：深色 gpui-kit 外壳、可折叠自选侧栏、四窗格蜡烛图、可调宽盘口与最近成交、底部状态栏](demo/preview-desktop/assets/readme-overview.jpg)

<p align="center"><sub>桌面预览：KLINE-DEMO · 1m · 中文界面 · 深色主题 · MA/VOL/MACD/RSI（截图为 CHANNEL 接入前）。窗口外壳、侧栏、可拖拽盘口分栏与状态栏来自 gpui-kit；图表仍由 KLineChartView 绘制。</sub></p>

桌面预览还有第二个视图「**性能矩阵**」：一屏放入多张各自独立的 `KLineChartView`（默认 4×4 × 每格 20,000 根 × 轻量剖面 × 同步脉冲），由同一个帧时钟推进，并用顶部 HUD 显示真实 `FrameStats` 统计，可导出 JSON。本机 release 实测（Apple M4、macOS arm64；默认 4×4×20k 负载 3 次 600 帧运行的中位数）：平均 60.00 FPS、帧间隔 P95 16.68 ms、长帧 0 次、图表核心工作 P95 2.35 ms。这里的“工作”是场景构建 + 文本整形 + 绘制编码三段独占阶段之和，不含壳/HUD/GPUI 布局/present/GPU，也不代表整帧成本。全部 8 个实测负载（W0–W5，加上 2×2 与 3×3 线性度点；各 3 次 release 运行）平均 FPS 都是 60.00，帧间隔 P95 在 16.676–16.699 ms 之间；图表核心工作 P95 从 0.89 ms（1×1）到 3.50 ms（3×3 四窗格分析），14,400 个采样帧中仅 3 帧超过 20 ms（21.6–24.1 ms，集中在两次运行里）。其余组合与其他机器未测。标题栏可切换视图；控件、口径与边界见 [demo/preview-desktop/README.md](demo/preview-desktop/README.md)。

![KLineGP 桌面预览的性能矩阵：4×4 共 16 张独立 K 线图，顶部为实时帧统计 HUD](demo/preview-desktop/assets/matrix-overview.jpg)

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
- `ChartConfig::show_last_price_line`（默认关闭）在主图最新收盘价处绘制水平虚线，并在右侧价格轴显示匹配的价格标签；随 `push_tick` / `set_data` 更新，价格超出当前可见范围时隐藏，是显示图元而非可编辑 Overlay。原生 `KLineChartView` 的标签不会被窄价格轴丢弃：气泡右缘贴住价格轴右缘，放不下时向左伸入主图（宽度按保留小数尾零的预留文本估算，同一数值区间内不随 tick 抖动）；与气泡垂直相交的价格轴刻度文本不绘制。
- 六种主图形态：`CandleSolid`、`CandleStroke`、`CandleUpStroke`、`CandleDownStroke`、`Ohlc`、`Area`；`KLineChartView::set_chart_style` 可在运行时切换。
- 27 个内置指标：`Ma`、`Ema`、`Vol`、`Macd`、`Boll`、`Kdj`、`Rsi`、`Sma`、`Bbi`、`Bias`、`Brar`、`Cci`、`Dmi`、`Cr`、`Psy`、`Dma`、`Trix`、`Obv`、`Vr`、`Wr`、`Mtm`、`Sar`、`Ao`、`Roc`、`Pvt`、`Emv`、`Avp`；输出图元为折线、柱状与圆点。
- core 与 View 提供编译期 Rust 自定义指标：`IndicatorDefinition` / `IndicatorRegistry` 定义并注册（每个 `KLineChartView` 独立），`Indicator` / `IndicatorState` 提供增量计算；`register_indicator` 注册后用 `create_registered_indicator` 或 `create_registered_indicator_on_axis` 创建实例，沿用图例输出切换、参数弹窗与 Y 轴绑定。首版只支持数值参数、现有 Line/Histogram/Circle 输出和单标的/周期，不支持脚本/DSL/Python、动态库、热加载或任意新图元。完整示例：[custom_indicator.rs](crates/klinegp-gpui/examples/custom_indicator.rs)。
- 18 个内置 Overlay：`TrendLine`、`Ray`、`HorizontalLine`、`VerticalLine`、`Rect`、`Fibonacci`、`FibRetracement`、`HorizontalRay`、`HorizontalSegment`、`VerticalRay`、`VerticalSegment`、`StraightLine`、`PriceLine`、`ParallelChannel`、`ParallelStraightLine`、`Brush`、`SimpleAnnotation`、`SimpleTag`。
- Overlay 使用数据坐标锚点，支持创建、命中、选择、整体拖动、锚点编辑、吸附、锁定、显隐、运行时样式修改与可配置工具栏。`ParallelChannel`/`ParallelStraightLine` 需要依次放置 3 个锚点：前两个确定方向，第三个确定同方向的另一条线；通道在 `style.fill = true` 时以半透明带填充裁剪到主图，`fill = false` 时只画两条边界。`Brush` 是按住拖动采样的自由笔画，保留 1..=1024 个连续时间、原始价格锚点，默认不做 OHLC/整数吸附；整条笔画是一个对象，可整体拖动/锁定/显隐/删除，无逐点手柄，实线绘为开放折线、虚线逐段绘制且忽略填充。`SimpleAnnotation`/`SimpleTag` 是单锚点文本类，`text` 必须为非空单行且不超过 160 个字符：单击创建后使用占位 `"Text"`，宿主可用 `Overlay::with_text` 构造或 `KLineChartView::set_overlay_text` 原子改文；标注为调色板色圆点、引线与无背景文字，标签额外使用调色板色圆角底和 `theme.bg` 文字，布局夹在主图内。`klinegp::overlay_store` 提供带格式版本号的 JSON 序列化/反序列化、未知版本拒绝与重复 id 校验；旧固定工具 JSON 省略 `text`，文本类内容在同一 v1 信封中保存。

### 事件标记

- 可选的只读事件标记层把宿主拥有的 `ChartMarker` 数据绘制在主价格窗格：文本气泡可贴靠某根 K 线的最高/最低点（`MarkerAnchor::Bar`），或锚定到精确的时间/价格点（`MarkerAnchor::Point`），方向取 `Above` 或 `Below`。同一侧的气泡按宿主顺序确定性避让：后出现的标记向外移动，没有可用位置时仅本帧跳过；找不到精确 bar、锚点落在 plot 外或气泡宽于 plot 时同样只在本帧跳过，不修改宿主列表。
- 宿主用 `KLineChartView::replace_markers` 全量提交列表（经 `ChartMarker::validate` / `validate_markers` 事务式校验，列表相同时为 no-op），用 `clear_markers` 撤回；`markers()` 返回宿主传入顺序。标记是纯展示数据，与 `Overlay`、画线工具栏和 `overlay_store` 完全分离，不内置买卖、订单或策略语义。
- 带 `MarkerDetail` 的标记悬停时显示摘要卡；左键点击固定并展开完整标题/摘要/逐行详情。点击另一个气泡切换固定对象，点击当前活动气泡取消固定并回到悬停，点击卡片内消费该次点击，点击外部或按 Escape 关闭详情。卡片可见时抑制 OHLC tooltip（十字光标线、标签与轴气泡仍在），关闭后恢复原 `TooltipFormatter` 行为。
- 标记交互让位给活动画线工具、Overlay 对象/手柄、绘制或拖动会话、分隔条拖动、参数弹窗、Overlay 样式面板与展开的分组菜单。指针离开或失焦只清悬停、保留固定详情；标记被移除、失去 detail 或无法绘制时清理失效的悬停/固定状态，不改写宿主列表。没有 detail 的标记不可交互。
- 新类型、常量与布局/命中辅助函数通过 `klinegp::core` 导出，并在 `klinegp` 门面根重导出。preview-web 单图工作台提供合成示例标记（“示例标记，非策略信号”）。

### 坐标轴、显示与宿主集成

- 同一 pane 可定义多条独立 Y 轴，支持左右位置、反向、固定范围、按轴绑定指标、独立自缩放及按轴坐标换算。
- 支持中/英文界面文案（`Locale`）、深/浅主题、`ThemeOverrides` 局部 token 覆盖与重置、显示精度/千分位/时区偏移选项。
- 可注入 `AxisTickFormatters`（价格轴、时间轴刻度）与 `TooltipFormatter`（OHLC tooltip 内容回调），并有运行时轴尺寸/窗格间距选项 `AxisLayoutOptions`。
- `ChartEvent`、`ChartEventListener` 订阅七类状态变化：可见范围、十字光标、Overlay 列表、当前选择、活动画线工具、标记列表（`MarkersChanged`）与标记交互（`MarkerInteractionChanged`）。原有五类事件的相对顺序不变，两个标记事件按该顺序追加在 `OverlayToolChanged` 之后；监听器安装时以当前状态为基线，不追溯历史。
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
  benchmark.md    性能口径、历史基线与门禁说明
  releasing.md    手动 Release workflow、SemVer 递增与 Trusted Publishing 配置
  images/         由 README.md 引用的截图
scripts/          性能门禁、发布脚本与补充负载脚本
demo/
  preview-web/    GPUI Web 静态预览站（独立 Cargo workspace；Trunk + wasm32-unknown-unknown）
  preview-desktop/ 原生桌面预览（独立 Cargo workspace；gpui-kit 1.0 + KLineChartView）
  preview-data/   两个预览共用的确定性合成行情 crate
```

内部设计记录、ADR、调研笔记与机器相关基线 JSON 仅保留在本地，不随 Git 仓库发布。

`klinegp-core` 必须保持与 GPUI 解耦；CI 会检查 core 的依赖树不含 GPUI，并检查只存在单一 `gpui 0.3.0`。`klinegp-gpui` 的两个 feature 均为可选：

- `gpui-test-support`：仅测试用，开启 GPUI 的 `TestAppContext`；不进入生产依赖树。
- `p17-present-probe`：可选的 present/vsync/帧间隔诊断探针，默认关闭且不用于性能门禁。

## 快速开始

从 [crates.io](https://crates.io/crates/klinegp) 安装（`0.1.0`）：

```toml
[dependencies]
klinegp = "0.1.0"
gpui = "=0.3.0"
```

只使用数据、指标或场景构建而不使用 GPUI 时，可只依赖 `klinegp-core = "0.1.0"`。API 文档见 [docs.rs/klinegp](https://docs.rs/klinegp) / [docs.rs/klinegp-core](https://docs.rs/klinegp-core)，版本变更见 [CHANGELOG.md](CHANGELOG.md)。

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
`custom_indicator` 是编译期 Rust 自定义指标的最小可运行示例。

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

### 编译期 Rust 自定义指标

自定义指标由宿主在自己的 Rust crate 中实现并编译进应用。`IndicatorDefinition` 提供稳定 id、显示名、参数元数据和按参数构建实例的 `build`；`Indicator` / `IndicatorState` 提供输出元数据、预热长度、增量 `step` 与常量大小 `snapshot`。`Indicator::recompute_all` 已有默认实现：从空状态用同一状态机重放；需要独立数学参考时才覆盖。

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

`IndicatorParamSpec::integer` / `decimal` 描述数值参数：标签（编译期静态 `&'static str`）、默认值、包含端点的范围和整数约束；注册时先用默认参数试建并校验输出元数据，创建或更新时再校验实际参数。`set_registered_indicator_params` 是非弹窗的参数更新入口：成功后保留 pane、轴绑定和旧输出可见性，失败不替换旧实例。自定义弹窗与内置弹窗共用输入/焦点/错误状态机，并允许在空字段首位输入负号。

注册只对当前 `KLineChartView` 生效，不自动共享给其它 View 或已有实例。`IndicatorSpec` 统一内置与自定义实例身份；原 `IndicatorRuntime::key` / `IndicatorEntry::key` / `IndicatorSet::key` 查询迁移为 `spec()`、`builtin_key()` 和 `display_name()`。完整实现（窗口长度参数、最高/最低/中价三类输出和窗口创建）见 [examples/custom_indicator.rs](crates/klinegp-gpui/examples/custom_indicator.rs)。

预览接入：`demo/preview-data` 的 `custom_indicator.rs` 提供共享的 `HighLowChannelDef`。Web 的 `preview.rs` 和桌面的 `app.rs` 均在创建单图工作台 `KLineChartView` 后调用 `register_indicator` 与 `create_registered_indicator`，只创建默认的 `CHANNEL(20)` 实例。指标弹层主图分组的「最高最低通道 · Rust 自定义 (20)」/「High-Low Channel · Rust custom (20)」默认勾选；取消时重建的图表不注册它，重新勾选会再注册并创建。参数弹窗的「窗口 / Window」只接受 2–240 的整数，确认后图例显示新的 `CHANNEL(…)`，通道立即按新窗口重建。矩阵视图不调用该接入路径。

首版限制：仅数值参数、现有 `OutputSpec` 的 Line/Histogram/Circle 绘制与颜色语义、当前图表序列（不跨标的/周期）；不支持任意新图元、脚本/DSL/Python、动态库、热加载或持久化/第三方序列化协议。

## 测试与质量门禁

CI 的静态检查与测试口径如下：

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p klinegp-gpui --features gpui-test-support --all-targets -- -D warnings
cargo test --workspace --all-targets
cargo test -p klinegp-gpui --features gpui-test-support --tests
```

性能门禁脚本仅在本地运行，因为机器相关基线 JSON 不随仓库发布。请先在目标机器上生成基线；脚本默认写入被 Git 忽略的 `docs/benchmarks/` 目录：

```sh
# 在固定基线机器上，系统或硬件变化后重新生成
bash scripts/bench_gate.sh --update
bash scripts/frame_gate.sh --update
bash scripts/fullview_gate.sh --update

# 运行 15% P95 回归门禁
bash scripts/bench_gate.sh
bash scripts/frame_gate.sh
bash scripts/fullview_gate.sh
```

P7 是纯 core 场景构建的离线 P95，P8 是 100k 数据真实窗口帧工作 P95，P10 是 1M 全览真实窗口帧工作 P95；后两者要求固定机器与已登录、未锁屏的 GUI 会话，不能拿托管 runner 的数值直接与本地基线比较。回归阈值为超过对应 P95 基线 15%，门禁不会自动放宽阈值。

**最近一次本地验证记录（0.1.0 发布准备，2026-12-22）**：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo clippy -p klinegp-gpui --features gpui-test-support --all-targets -- -D warnings` 与 CI 依赖守卫通过；`cargo test --workspace --all-targets` 561 项、CI 同口径的 `gpui-test-support` 测试 70 项通过；`RUSTDOCFLAGS="-D warnings" cargo doc --no-deps -p klinegp` 通过。`cargo package --workspace --no-verify --allow-dirty` 成功生成三个包，`cargo publish --dry-run --allow-dirty -p klinegp-core` 通过；`klinegp-gpui` 的 publish dry-run 在 `klinegp-core` 尚未上传前按预期无法解析依赖。2026-12-22 已将三个 crate（`klinegp-core`、`klinegp-gpui`、`klinegp`）的 0.1.0 实际发布到 crates.io，并创建 tag `v0.1.0` 与 GitHub Release；本轮未重跑 P7/P8/P10 性能门禁。

**上一轮本地验证记录（预览接入自定义指标，2026-12-22）**：`cargo test --manifest-path demo/preview-data/Cargo.toml` 13 项、`cargo test --manifest-path demo/preview-desktop/Cargo.toml` 10 项通过；`cargo check` 通过（桌面预览，以及 `demo/preview-web` + `wasm32-unknown-unknown`）；三个 preview workspace 的 `cargo fmt --all -- --check` 与 `git diff --check` 通过。桌面 driver 实测默认图例 `CHANNEL(20) UPPER LOWER MID`，指标弹层可取消并重新勾选 CHANNEL，参数从 20 改为 30 生效后图例为 `CHANNEL(30)`；Web 未做浏览器点击实测（本机没有 Trunk / wasm-bindgen CLI）。三个 preview crate 的 clippy 仍有既有 warning，本轮未改无关代码；本轮未重跑根 workspace 测试与 P7/P8/P10 性能门禁。

**更早本地验证记录（自定义指标，2026-12-21）**：`cargo test --workspace --all-targets` 561 项测试（84 个测试结果条目，含 doc-tests）通过，`cargo test -p klinegp-gpui --features gpui-test-support --tests` 143 项测试（31 个测试结果条目）通过；fmt、两套严格 clippy 与 `git diff --check` 通过；`custom_indicator` 示例通过 `cargo check`。本轮未重跑 P7/P8/P10 性能门禁，没有新的性能结论。

**P41 本地验证记录（2026-12-20）**：workspace 552 项测试（81 个测试二进制）与 GPUI feature 140 项测试（30 个二进制）通过，fmt、两套严格 clippy 与 `git diff --check` 通过。本地门禁未全绿：P7 首跑/复跑分别 FAIL 54.709/58.375 µs（+96.56%/+109.73%）；P8/P10 需要未锁屏桌面，本轮桌面会话锁定时未启动，均无结果。未改基线、阈值或固定 workload，不能宣称性能保持或门禁通过。

## 已知边界与后续

- 性能：P7 最近两次失败，P8/P10 因桌面锁定未执行、无结果；需要在空闲、未锁屏的固定机/运行器上解锁复验并定位资源噪声与真实退化；人工逐像素截图验收也不是现有自动测试的替代品。
- Overlay：目前 18 个内置种类，路线列出的内置类型均有对应实现；已提供默认关闭的可选选中样式面板（`ChartConfig::overlay_style_editor`，主题 8 色、实线/虚线、1.5/3/6 px、填充、百分比标签、重置，316×132 浮层，图表区不足 332×148 或参数弹窗时隐藏）。另有默认关闭的可选分组工具栏（`ChartConfig::overlay_toolbar_groups`，顶层选择/线条/水平垂直/形态/文本/删除/锁定/可选主题，共 7/8 个按钮，四组下拉菜单覆盖全部 18 种画线工具；600px 含主题为 1 行 30px，300px 为 2 行 60px，同组再点/Escape/菜单外点击收起，菜单已展开时悬停其他分组按钮可切换菜单（菜单关闭时悬停不展开；悬停切换后的首次点击固定为正常展开、再次点击才收起）；菜单展开且图表聚焦时，无修饰键方向键/Home/End 或 Tab/Shift+Tab 在菜单内循环移动待确认高亮（焦点保留图表包装层），Enter/Space 提交高亮工具，Escape 收起，无高亮时 Enter/Space 不提交，鼠标点击分组或菜单项后焦点回图表）。默认平铺固定工具栏仍为 21/22 个按钮并在 600px 下换为 3 行。仍无自定义 Overlay 注册、自定义分组/重排/搜索、菜单关闭时的悬停自动展开、子菜单、滚动或对所有子控件/编程聚焦的通用焦点陷阱；样式面板无任意 RGB/透明度、任意线宽输入、多选、样式复制或撤销栈。文本类仍无画布内输入/弹窗编辑器、输入法组合编辑、字体/字号/多行/富文本或旋转，仅支持单行纯文本、固定 12px 字号与主题配色、最多 160 字符，内容由宿主在创建或运行时 API 设置。自由画笔最多 1024 个点，暂无按距离节流、平滑、压感、橡皮擦或撤销栈。新工具、样式面板与分组工具栏均未纳入性能门禁 workload。
- 扩展面：已提供 View 级 Rust 自定义指标定义注册表和创建/参数 API（见“编译期 Rust 自定义指标”）。自定义指标仍是编译期实现，不支持脚本/DSL/Python、动态库、热加载、自定义图元、跨标的/周期或第三方序列化协议。尚未提供自定义 Overlay/图元注册；快捷键目前映射预定义动作，不提供任意回调注册或全局快捷键。
- 导出（库 API）：目前仅有场景级 SVG 字符串导出，库本身未提供 PNG/JPEG/BMP 位图导出、剪贴板复制或设备倍率控制；Web 预览的 PNG 按钮导出当前宿主画布快照，不属于库 API。
- 事件标记：第一版只读、只在主价格窗格绘制。不支持标记的创建/编辑/拖动/删除、图标或图片、自定义形状、任意 RGB、富文本、指标窗格标记、标记级键盘逐项导航/Tab 聚焦/无障碍语义、动画、程序化打开或选择，也不写入 `overlay_store`。气泡只避让其他气泡（可能盖住蜡烛、指标线、价格轴刻度或图例）；高密度标记在主图边缘可能被跳过。卡片文字按估算宽度折行/截断，不支持滚动。`Series` 变化后宿主必须按时间语义重新提交标记；失效锚点只在本帧跳过，失效的悬停/固定状态会被清理，但不改写宿主列表。
- 集成：`ChartEventListener` 支持共享多回调的注册顺序同步广播、订阅 ID 移除与清空，View 提供带基线语义的动态订阅 API；覆盖七类状态事件（原有五类加 `MarkersChanged` 与 `MarkerInteractionChanged`），尚未提供更细的交互/主题/指标事件域或优先级/条件过滤/异步队列；时区仅支持固定 UTC 偏移，不解析 IANA 时区或夏令时。
- 数据：项目不内置真实行情源或实时订阅生命周期，需宿主自行接入并调用加载器/tick 推送。

## 文档索引

- [变更日志](CHANGELOG.md)：各版本的主要变更与兼容范围。
- [性能基线说明](docs/benchmark.md)：P7–P17 口径、环境、历史基线与本地复跑命令。
- [发布流程](docs/releasing.md)：手动 Release workflow、SemVer 递增参数、crates.io Trusted Publishing 配置与失败恢复。
- [Web 预览站说明](demo/preview-web/README.md)：静态 GPUI Web 预览的运行、构建与部署。
- [桌面预览说明](demo/preview-desktop/README.md)：原生 gpui-kit 桌面预览的运行与界面说明。

## 许可证

Apache License 2.0，详见 [LICENSE](LICENSE)。
