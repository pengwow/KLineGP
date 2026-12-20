# KLineGP Preview Web

`demo/preview-web/` 是 KLineGP 的静态 Web 预览站：同一套 `klinegp-core` + `klinegp-gpui` Rust 代码通过 **GPUI Web（`wasm32-unknown-unknown`）** 在浏览器中绘制四窗格 K 线图表，并演示 **Tick 模拟播放、最新价虚线、动态盘口与最近成交**。页面仅使用 Rust 生成的确定性合成行情（含模拟盘口与成交），不是实时行情或真实撮合；不连接行情服务、不需要后端、不包含 API Key。

在线预览：[https://pengwow.github.io/KLineGP/](https://pengwow.github.io/KLineGP/)，由 GitHub Actions 部署到 GitHub Pages。

![KLineGP Preview Web：KLINE-DEMO 1m 在 1× Tick 模拟播放中，蓝色最新价虚线位于 68.85，右侧是动态盘口与最近成交](assets/readme-overview.jpg)

<p align="center"><sub>预览截图：KLINE-DEMO · 1m · 1× Tick 模拟播放（Ticks 6、Bars 20,001、Last 68.85）。图中的行情、盘口与最近成交均为确定性合成数据。</sub></p>

设计与可行性分析见 [docs/superpowers/specs/2026-12-20-klinegp-preview-web-design.md](../../docs/superpowers/specs/2026-12-20-klinegp-preview-web-design.md)。

## 技术栈

- Rust `1.100.0`（继承仓库根 `rust-toolchain.toml`）
- GPUI `=0.3.0`，GPUI Web 后端，稳定版**单线程**路径：`gpui_platform` 关闭默认特性并使用 `gpui_platform::single_threaded_web()`
- Trunk `0.22.2` + `wasm-bindgen-cli 0.2.130`（与 `Cargo.lock` 对齐）
- 独立 Cargo workspace 与独立 `Cargo.lock`，不在根 workspace 内；通过 path 依赖使用 `../../crates/klinegp`
- 随包字体 IBM Plex Sans Regular/Bold（SIL OFL 1.1，见 `assets/fonts/OFL.txt`）

## 目录

```text
demo/preview-web/
  Cargo.toml / Cargo.lock   # 独立 workspace 与锁文件
  Trunk.toml                # dist、本地 dev server、watch 路径
  index.html                # 静态壳、加载占位、favicon；Trunk 注入 WASM 入口
  src/main.rs               # web_init、单线程 Application、注册字体、run_embedded
  src/preview.rs            # PreviewApp：双行顶部导航、Tick 播放条、右侧动态盘口面板、标的/周期与指标/设置/时区弹层、PNG 导出与全屏；内嵌 KLineChartView 实体
  src/data.rs               # 3 个合成标的 × 9 个周期 + TickFeed + OrderBookFeed；SplitMix64 确定性行情/tick/盘口，不联网
  assets/fonts/             # IBM Plex Sans Regular/Bold + OFL.txt
  assets/readme-overview.jpg # README 首屏预览截图
  assets/favicon.svg
```

## 本地开发

```sh
# 在仓库根目录：安装 wasm 目标与构建工具
rustup target add wasm32-unknown-unknown --toolchain 1.100.0
cargo install trunk --version 0.22.2 --locked
cargo install wasm-bindgen-cli --version 0.2.130 --locked

cd demo/preview-web
trunk serve                 # http://127.0.0.1:8080
```

发布构建（GitHub Pages 项目站点，基路径为 `/KLineGP/`）：

```sh
trunk build --release --public-url /KLineGP/
# 产物在 demo/preview-web/dist/，不提交到 git
```

需要自定义域名时，把 `--public-url` 改为 `/`（或在仓库变量 `PREVIEW_PUBLIC_URL` 中覆盖）。

## 页面行为

- 启动：`web_init` → 单线程 `WebPlatform`（`CanvasFontFallback::EmojiAndCjk`）`run_embedded(...)` → 注册字体 → 打开单个 GPUI 顶层窗口；`ApplicationHandle` 保存在 `thread_local` 中直到页面结束。
- 首帧：GPUI 的 canvas 被追加到 `body`；`PreviewApp` 第一帧渲染时移除 `#boot` 加载占位。
- **默认图表**：宿主用显式 `ChartConfig`（自定义 Pane / IndicatorBinding）构建 `KLineChartView`：深色主题、主图 + VOL + MACD(12,26,9) + RSI(6,12,24) 四窗格，主图叠加 MA(5/10/30/60)。保留图表自带的分组 Overlay 工具栏、样式编辑面板与指标参数弹窗；图表内置主题切换按钮在预览配置中关闭，主题统一由宿主控制。
- **最新价虚线**：主图按最后一根 K 线 `close` 绘制蓝色（`theme.series_palette[0]`）水平虚线（线宽 1、6/4 逻辑 px 节拍），横跨主图 plot，并在右侧价格轴显示同色价格标签（文字用 `theme.bg`）。Ready 时位于初始最新收盘价；Tick 播放时每个成功 tick 更新 forming close 并触发场景重绘，虚线与价格标签随最新价同步移动（首 tick 68.93、6 ticks 68.85 等），暂停冻结，Reset / 切换标的或周期后取新序列最后一根 close；切换主题会改用对应主题的蓝色。它由 `ChartConfig.show_last_price_line = true` 开启（库默认 false，不影响既有调用方），是绘制在 `Layer::Overlay` 的普通场景图元，不是可选中/拖拽/删除的 Overlay 对象，也不新增设置项；会随 PNG 导出。
- **合成数据**：3 个标的 `KLINE-DEMO`（默认）、`ALPHA`（高波动）、`BETA`（低波动）；9 个周期 `1m / 5m / 15m / 30m / 1H / 4H / D / W / M`。每个标的与周期由固定种子确定性生成，bar 数依次为 20,000 / 12,000 / 6,000 / 4,000 / 4,000 / 2,000 / 1,200 / 600 / 360。不请求行情源，也不使用 API Key。切换标的或周期只替换数据，保留当前设置与指标。
- **双行顶部导航**（固定深色）：第一行是品牌、标的按钮（打开 Synthetic symbols 弹层）、9 个周期分段按钮、Synthetic data 徽标与 English / 中文 分段切换；第二行是 Indicators / Timezone / Settings / Theme: Dark|Light / Export PNG / Fullscreen 按钮与右侧 `Synthetic data · GPUI Web (WASM)` 状态。按钮带 hover、focus 样式与 `Role::Button` / `aria_label`，文本随语言切换。
- **Tick 模拟播放**（第三行播放条，固定深色）：提供 `Play ticks` / `Pause`、`Reset`、`1× / 4× / 16×` 速度与状态点。播放后 GPUI Web 定时任务按当前速度调用 `KLineChartView::push_tick`；`data.rs` 的 `TickFeed` 从最后一根已收盘 K 线之后开始生成确定性合成 tick，逐 tick 更新当前 forming K 线的 high/low/close/volume，每 16 个 tick 收盘一根并开始下一根（第 17 个 tick 触发滚动），数据增长时保持自动跟随。状态区显示 Ready / Playing / Paused、Ticks、Bars 与最新价，中英文与逗号计数同步。暂停后计数与画面冻结；Reset、切换标的/周期、切换价格轴、指标选择与 Restore defaults 会停止并重置播放（切换速度选择保留）；主题、语言与显示时区切换不打断播放。
- **动态盘口面板**（默认显示，右侧固定 252px 深色栏）：展示 `Market depth / 盘口深度` 状态点、最新价与相对初始基准的涨跌、买一 / 卖一 / 价差、买盘 / 卖盘挂单量占比，以及 5 或 8 档订单簿（卖盘从高到低、买盘从高到低，各档含价格、数量、累计量与相对深度条）。下方最近成交显示最新 3 笔的价格、数量与方向标记；方向由该 Tick 价格相对前值决定（不降显示 `Buy / 买盘`，下降显示 `Sell / 卖盘`），只是合成涨跌方向，不代表真实主动买卖。`OrderBookFeed` 使用独立 SplitMix64 种子，在 Ready 时生成初始快照；每个 Tick 依据合成价格方向重建价差与各档分布，最近成交取该 Tick 的价格、成交量增量与上述合成方向。Tick 暂停时盘口与成交冻结；Reset、切换标的 / 周期、价格轴或指标重建、Restore defaults 会换回对应新序列的初始快照；切换主题、语言、时区不重置盘口。全部为离线合成数据，不接盘口或逐笔行情。
- **指标弹层**：主图可勾选 MA（显示 MA5/10/30/60 四条）、EMA(20)、BOLL(20,2)；副图可勾选 VOL、MACD、RSI、KDJ(9,3,3)、WR(6,10,14)。勾选后重建图表实体并自动调整各窗格高度，因此会重置画线、缩放与图表内已打开的弹窗；宿主 Indicators 弹层保持打开，便于连续调整，点击 × 或弹层外遮罩关闭。
- **时区弹层**：提供固定 UTC 偏移 UTC / UTC−8 / UTC−5 / UTC+1 / UTC+8 / UTC+9，不处理夏令时规则。选择后只改变时间轴与 tooltip 的显示时区（tooltip 时间带 `UTC+8` 这类后缀），不修改 bar 的时间戳；选择后弹层关闭。
- **设置弹层**：图表主题深色 / 浅色、蜡烛形态 Solid / Hollow / Up hollow / Down hollow / OHLC / Area、价格轴 Linear / Percent / Log，以及 `Market data / 盘口数据` 分组：`Market data panel / 动态盘口面板`（默认 On / 开启）、`Order book depth / 订单簿档位`（默认 8，可选 5 / 8）、`Recent trades / 最近成交`（默认 On / 显示）。主题、蜡烛形态与盘口选项即时生效（第二行 Theme 按钮也可快捷切换；切浅色时宿主顶栏与盘口栏保持深色）；切换价格轴会重建图表。盘口选项只更新宿主面板，不重建图表、不清空画线/缩放、不打断 Tick 播放；关闭面板后图表占满剩余宽度，重新开启恢复。Restore defaults 将主题、蜡烛形态、价格轴、时区与盘口选项（面板 On、8 档、最近成交 On）恢复默认，保留当前标的、周期、语言与指标，并因重建图表而停止 Tick 播放；Done 按钮或 × 关闭。
- **PNG 导出**：Export PNG 把当前 GPUI canvas 通过 `toDataURL('image/png')` 下载为 `klinegp-<symbol>-<period>.png`（例如 `klinegp-kline-demo-1m.png`），画面包含顶栏、主图（含最新价虚线）、指标窗格及当前显示的右侧盘口与最近成交，尺寸等于当前 canvas 的 CSS 像素尺寸（不做 DPR 超采样，也不重排布局）。
- **全屏**：Fullscreen 对 `documentElement` 请求 Fullscreen API，已全屏时再次点击退出；是否允许全屏与退出方式由浏览器决定（Chromium 中可用同一按钮退出）。
- **语言**：默认英语。切换 English / 中文 后，宿主按钮、状态、设置弹层与盘口面板（最新价、买卖一、价差、买卖力度、订单簿列名与方向、最近成交）以及图表工具栏、图例、菜单、指标参数弹窗随 `KLineChartView::set_locale` 立即翻译，并同步 `<html lang>` 与页面标题（`KLineGP 预览 — GPUI Web`）。语言依赖浏览器 CJK 字体回退；语言、Tick 播放状态、盘口设置以及所有预览状态均不持久化，刷新后恢复默认（英文、KLINE-DEMO、1m、深色、Candles Solid、Linear、UTC、默认指标、Tick Ready/0 ticks、盘口面板 On / 8 档 / 最近成交 On）。
- **调试参数**：`?backend=webgl` 强制 WebGL2、`?backend=webgpu` 强制 WebGPU；不传时使用 GPUI 的 Auto（WebGPU 优先，失败回退 WebGL2）。

## GitHub Pages 发布

`.github/workflows/preview-web.yml`：

- `push` 到 `main` / `workflow_dispatch`：构建并部署 Pages artifact；PR 只构建不部署。
- 触发路径：`demo/preview-web/**`、`crates/klinegp/**`、`.github/workflows/preview-web.yml`。
- 首次启用：仓库 Settings → Pages → Build and deployment → Source 选 **GitHub Actions**（`pengwow/KLineGP` 已完成；fork 或重建仓库时需自行设置）。
- 可选仓库变量 `PREVIEW_PUBLIC_URL`（默认 `/KLineGP/`）。

## 已知边界

- V1 只部署单线程 WASM（稳定 Rust）。GPUI Web 的多线程需要 nightly 且站点需发送 COOP/COEP 响应头；GitHub Pages 不支持自定义响应头，因此多线程留待其他静态托管。
- 默认界面英语，可通过顶栏切换简体中文。中文按 GPUI Web 的 `CanvasFontFallback::EmojiAndCjk` 使用浏览器字体补字（未打包 CJK 字体），依赖浏览器/系统的 CJK 字体覆盖；任意中文输入与复杂换行不在验证范围。
- 面向桌面浏览器（需要 WebGPU 或 WebGL2）；不承诺移动端/触摸。默认数据量为 20,000 根合成 bar，不宣传 native 的 100 万 bar 性能。
- 所有状态（含 Tick 播放的 forming bar、计数、速度选择、盘口快照与最近成交）只保存在当前页面的 GPUI 内存中：刷新或重新打开会恢复默认。主题、蜡烛形态、语言与时区显示由图表即时切换；盘口面板、订单簿档位与最近成交选项只改宿主显示状态，不重建图表也不打断播放；价格轴、指标选择与 Restore defaults 通过重建图表实现，因此会清空画线、缩放和图表内弹窗（宿主设置/指标弹层保留打开），并停止、重置 Tick 播放。
- 最新价虚线始终跟随图表最后一根 K 线的 close，不单独保存状态；用户平移/缩放使该价格落在当前价格轴可见范围外时整条线与标签隐藏（不夹到边缘），价格轴过窄时只省略价格标签、保留虚线。它绘制在用户 Overlay 之后、十字光标之前；不属于 Overlay 列表，无法单独拖动或删除。
- 时区是固定 UTC 偏移，不是 IANA 时区库，不计算夏令时；真实市场数据、标的搜索、自选列表、账户、交易与服务器端图表导出不在本轮范围内。PNG 为当前画布位图，不含额外分辨率选项。
- Tick 播放与盘口均为纯离线模拟：价格随机游走与成交量增量由固定种子生成，每根固定 16 tick；订单簿由独立 `OrderBookFeed` 围绕最新合成价生成，最多 8 档，最新价 ± 1–3 个最小变动价位的价差、各档挂单量与买卖偏置均不是真实撮合结果；最近成交仅显示方向 / 价格 / 数量三列，方向由合成价格相对前值标注为 `Buy / 买盘` 或 `Sell / 卖盘`，不是真实主动买卖，也不含逐笔序号、交易所时间或真实成交分布；不会按墙上时钟对齐真实开闭市时间，不连接 WebSocket/行情服务。图表的缩放、平移、画线等交互在播放期间仍可用。
- 浏览器端交互与性能记录见[实施与验证记录](../../docs/superpowers/specs/2026-12-20-klinegp-preview-web-report.md)；native 测试/性能结论不能直接等同于 Web 结果。
