# KLineGP Preview Web

`demo/preview-web/` 是 KLineGP 的静态 Web 预览站：同一套 `klinegp-core` + `klinegp-gpui` Rust 代码通过 **GPUI Web（`wasm32-unknown-unknown`）** 在浏览器中绘制四窗格 K 线图表，并演示 **Tick 模拟播放、最新价虚线、动态盘口与最近成交**，以及独立的 **性能矩阵** 视图：一屏运行多张独立 `KLineChartView`，用真实 `FrameStats` 在浏览器内观察回调节拍与图表 CPU 工作。页面仅使用 Rust 生成的确定性合成行情（含模拟盘口与成交），不是实时行情或真实撮合；不连接行情服务、不需要后端、不包含 API Key。

单图工作台通过共享只读目录加载两个自定义指标：`CHANNEL`（最高最低通道，默认窗口 20，定义在 [custom_indicator.rs](../preview-data/src/custom_indicator.rs)）与 0.4 的 `STEPBAND`（上轨 `OutputDraw::Step` + 下轨 `OutputDraw::Band { other }`，定义在 [step_band.rs](../preview-data/src/step_band.rs)）；目录由 [catalog.rs](../preview-data/src/catalog.rs) 一次构建，与桌面预览共用同一实现；性能矩阵不加载它们。

在线预览：[https://pengwow.github.io/KLineGP/preview-web/](https://pengwow.github.io/KLineGP/preview-web/)，由 GitHub Actions 部署到 GitHub Pages；双语文档中心位于 [https://pengwow.github.io/KLineGP/](https://pengwow.github.io/KLineGP/)。

![KLineGP Preview Web：KLINE-DEMO 1m 在 1× Tick 模拟播放中，蓝色最新价虚线位于 68.85，右侧是动态盘口与最近成交](assets/readme-overview.jpg)

<p align="center"><sub>预览截图（截图为 CHANNEL 接入前）：KLINE-DEMO · 1m · 1× Tick 模拟播放（Ticks 6、Bars 20,001、Last 68.85）。图中的行情、盘口与最近成交均为确定性合成数据。</sub></p>

![KLineGP Web 性能矩阵：4×4 独立 K 线图，每格 20,000 根、轻量剖面、同步脉冲；顶部是回调节拍、图表 CPU 工作与运行/缓存/布局 HUD，底部显示导出 JSON 的反馈](assets/matrix-overview.jpg)

<p align="center"><sub>Web 性能矩阵：本地 Chrome（WebGPU）· 1280×720 CSS · DPR 2 · 4×4 × 20,000 根 × Light × Symbols × Pulse · 600 帧采样完成。HUD 的“工作”是各格场景构建 + 文本整形 + 绘制阶段之和，不含宿主/GPU，不代表实际显示 FPS。</sub></p>

## 技术栈

- Rust `1.101.0`（继承仓库根 `rust-toolchain.toml`）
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
  src/embed.rs              # 内嵌 URL 解析、klinegp-preview v1 协议与 postMessage 桥
  src/preview.rs            # PreviewApp：顶部导航（宽屏双行、窄屏紧凑换行，含 Chart / Matrix 切换）、Tick 播放条、盘口面板、弹层、PNG 导出与全屏；内嵌单图 KLineChartView 实体（含 CHANNEL 注册）
  src/matrix.rs             # Web 性能矩阵：多实体网格、配置控件、FrameStats HUD、rAF 采样、JSON 导出
  ../preview-data/          # 共享 klinegp-preview-data：3 标的 × 9 周期、36 码矩阵序列/tick feed、纯统计 matrix_metrics、CHANNEL 自定义指标
  assets/fonts/             # IBM Plex Sans Regular/Bold + OFL.txt
  assets/readme-overview.jpg # README 首屏预览截图
  assets/matrix-overview.jpg # README Web 性能矩阵截图
  assets/favicon.svg
```

## 本地开发

```sh
# 在仓库根目录：安装 wasm 目标与构建工具
rustup target add wasm32-unknown-unknown --toolchain 1.101.0
cargo install trunk --version 0.22.2 --locked
cargo install wasm-bindgen-cli --version 0.2.130 --locked

cd demo/preview-web
trunk serve                 # http://127.0.0.1:8080，单独开发完整 Demo
```

`trunk serve` 适合单独开发完整 Demo（此时是根路径）；要验证文档中心主页、同源 iframe 与 `/preview-web/` 前缀，请使用下面的合并站点流程，不要同时起 VitePress 与 Trunk 两个开发服务器。

发布构建（GitHub Pages 项目站点，预览基路径为 `/KLineGP/preview-web/`）：

```sh
trunk build --release --public-url /KLineGP/preview-web/
# 产物在 demo/preview-web/dist/，不提交到 git
```

GitHub Pages 只维护一份站点 base：统一工作流把 `SITE_BASE_PATH` 规范为前后都带 `/` 的单个值（默认 `/KLineGP/`），再由它派生预览的 public URL `<base>preview-web/`。自定义域名时把 `SITE_BASE_PATH` 设为 `/`，派生出的预览 public URL 就是 `/preview-web/`；VitePress 与 Trunk 都使用这一份 base。

### 本地合并站点（文档中心 + 预览）

在仓库根目录安装 `docs/site` 的锁定依赖，构建两个产物，再用 `docs/site` 的脚本合并并以同一前缀提供：

```sh
npm --prefix docs/site ci
npm --prefix docs/site run docs:build
(cd demo/preview-web && trunk build --release --public-url /KLineGP/preview-web/)
(cd demo/preview-tui-web && trunk build --release --public-url /KLineGP/preview-tui/)
npm --prefix docs/site run assemble
node docs/site/tests/serve-merged.mjs    # http://127.0.0.1:4173/KLineGP/
```

`assemble` 把 VitePress 产物放到 `_site/` 根、把两个预览产物分别放到 `_site/preview-web/` 与 `_site/preview-tui/`；`serve-merged.mjs` 用同一个 `/KLineGP/` 前缀提供 `_site`（端口可用 `PORT` 覆盖）。合并站点是本地验证 `/preview-web/` 前缀、同源 iframe 与内嵌协议的方式；不要用两个不同端口的开发服务器代替。

## 页面行为

- 以下行为针对完整 Demo（未带 `embed=1`）；内嵌模式的差异见下文「内嵌模式与宿主协议」。
- 启动：`web_init` → 单线程 `WebPlatform`（`CanvasFontFallback::EmojiAndCjk`）`run_embedded(...)` → 注册字体 → 打开单个 GPUI 顶层窗口；`ApplicationHandle` 保存在 `thread_local` 中直到页面结束。
- 首帧：GPUI 的 canvas 被追加到 `body`；`PreviewApp` 第一帧渲染时移除 `#boot` 加载占位。
- **默认图表**：宿主用显式 `ChartConfig`（自定义 Pane / IndicatorBinding）构建 `KLineChartView`：深色主题、主图 + VOL + MACD(12,26,9) + RSI(6,12,24) 四窗格，主图叠加 MA(5/10/30/60)。单图工作台创建图表后挂载共享只读目录（`IndicatorCatalog`，含 `CHANNEL` 默认窗口 20、UPPER / LOWER / MID 三输出与 `STEPBAND` 默认窗口 20、UPPER 阶梯线 / BAND 带状输出），初始勾选时创建实例，所以默认图例在主图一侧显示 `CHANNEL(20) UPPER LOWER MID 参数` 与 `STEPBAND(20) UPPER BAND 参数`；指标弹层可在运行时开关它们。保留图表自带的分组 Overlay 工具栏、0.4 样式编辑面板 v2（Solid/Dashed/Dotted、任意 0.5–8.0 线宽、hex 输入框）与指标参数弹窗；完整 Demo 启动时预置一条 `OverlayColor::Custom` + `Dotted` 的演示画线（自动选中，样式面板可见）和一条锁定画线，嵌入模式（`embed=1`）不预置演示画线以保持精简。图表内置主题切换按钮在预览配置中关闭，主题统一由宿主控制。
- **最新价虚线**：主图按最后一根 K 线 `close` 绘制蓝色（`theme.series_palette[0]`）水平虚线（线宽 1、6/4 逻辑 px 节拍），横跨主图 plot，并在右侧价格轴显示同色价格标签（文字用 `theme.bg`）。Ready 时位于初始最新收盘价；Tick 播放时每个成功 tick 更新 forming close 并触发场景重绘，虚线与价格标签随最新价同步移动（首 tick 68.93、6 ticks 68.85 等），暂停冻结，Reset / 切换标的或周期后取新序列最后一根 close；切换主题会改用对应主题的蓝色。它由 `ChartConfig.show_last_price_line = true` 开启（库默认 false，不影响既有调用方），是绘制在 `Layer::Overlay` 的普通场景图元，不是可选中/拖拽/删除的 Overlay 对象，也不新增设置项；会随 PNG 导出。
- **右侧价格轴随视口自适应**：完整 Demo 开启 `ChartConfig.responsive_price_axis = true`，窗口视口宽度 `< 1280px` 时使用紧凑样式：价格轴宽度 76 → 56 逻辑 px，价格刻度与最新价/十字光标价格气泡字号 12 → 11px、轴标签内缩 8 → 6px、气泡高度 20 → 18px、气泡左右内边距每侧 8 → 4px；视口 `≥ 1280px` 保持宽屏基准（`layout.y_axis_width` 仍为 76px）。切回宽屏会自动恢复，不重建图表实体、不清空画线或缩放；时间轴、网格、OHLC tooltip 与性能矩阵保持原样。嵌入模式（`embed=1`）显式关闭该开关并保持标准价格轴与固定逻辑视口。
- **合成数据**：3 个标的 `KLINE-DEMO`（默认）、`ALPHA`（高波动）、`BETA`（低波动）；9 个周期 `1m / 5m / 15m / 30m / 1H / 4H / D / W / M`。每个标的与周期由固定种子确定性生成，bar 数依次为 20,000 / 12,000 / 6,000 / 4,000 / 4,000 / 2,000 / 1,200 / 600 / 360。不请求行情源，也不使用 API Key。切换标的或周期只替换数据，保留当前设置与指标。图表通过 `set_symbol_meta` 设置标的级精度（价格 2 位、成交量 0 位）与当前语言的显示名；首次建图、`reload_data`（`set_data` 清空 meta 后重写）、`rebuild_chart` 与 `set_locale` 都会重新写入。
- **双行顶部导航**（固定深色；视口窄于 1280px 时切换为可换行的紧凑顶栏，隐藏徽章、GitHub 外链与右侧说明，并保留盘口开关）：第一行是品牌、标的按钮（打开 Synthetic symbols 弹层）、9 个周期分段按钮、Synthetic data 徽标、English / 中文 分段切换与 GitHub ↗ 入口（`cx.open_url` 打开仓库）；第二行是 Undo / Redo / Indicators / Timezone / Settings / Theme: Dark|Light / Export PNG / Fullscreen 按钮与右侧 `Synthetic data · GPUI Web (WASM)` 状态。按钮带 hover、focus 样式与 `Role::Button` / `aria_label`，文本随语言切换。
- **Tick 模拟播放**（第三行播放条，固定深色）：提供 `Play ticks` / `Pause`、`Reset`、`1× / 4× / 16×` 速度与状态点。播放后 GPUI Web 定时任务按当前速度调用 `KLineChartView::push_tick`；`data.rs` 的 `TickFeed` 从最后一根已收盘 K 线之后开始生成确定性合成 tick，逐 tick 更新当前 forming K 线的 high/low/close/volume，每 16 个 tick 收盘一根并开始下一根（第 17 个 tick 触发滚动），数据增长时保持自动跟随。状态区显示 Ready / Playing / Paused、Ticks、Bars 与最新价，中英文与逗号计数同步。暂停后计数与画面冻结；Reset、切换标的/周期、切换价格轴与 Restore defaults 会重置数据或重建图表，但保留当前播放/暂停状态与速度，并从新序列的 Tick 进度重新开始：播放中继续自动播放，暂停时保持暂停；指标选择改为运行时增删指标/窗格，不重建图表，也不重置 Tick 进度、画线、缩放或视口；主题、语言与显示时区切换不打断播放。
- **动态盘口面板**（宽屏 ≥1280px 默认显示为右侧固定 252px 侧栏，随主题切换明暗；窄屏默认收起为可开关浮层）：展示 `Market depth / 盘口深度` 状态点、最新价与相对初始基准的涨跌、买一 / 卖一 / 价差、买盘 / 卖盘挂单量占比，以及 5 或 8 档订单簿（卖盘从高到低、买盘从高到低，各档含价格、数量、累计量与相对深度条）。下方最近成交显示最新 3 笔的价格、数量与方向标记；方向由该 Tick 价格相对前值决定（不降显示 `Buy / 买盘`，下降显示 `Sell / 卖盘`），只是合成涨跌方向，不代表真实主动买卖。`OrderBookFeed` 使用独立 SplitMix64 种子，在 Ready 时生成初始快照；每个 Tick 依据合成价格方向重建价差与各档分布，最近成交取该 Tick 的价格、成交量增量与上述合成方向。Tick 暂停时盘口与成交冻结；Reset、切换标的 / 周期、价格轴与 Restore defaults 会换回对应新序列的初始快照；切换主题、语言、时区不重置盘口。窄屏下默认不显示盘口，点击顶部的 `Market depth / 盘口` 按钮后以覆盖在图表右侧的浮层展开（不挤占图表宽度），再次点击或按浮层右上角 × 收起；窗口恢复到 1280px 及以上时自动回到常驻侧栏，重新缩窄则恢复默认收起。全部为离线合成数据，不接盘口或逐笔行情。
- **指标弹层**：主图可勾选 MA（显示 MA5/10/30/60 四条）、EMA(20)、BOLL(20,2)、最高最低通道 · Rust 自定义 (20)、阶梯 + 带状 · 目录自定义 (20)；副图可勾选 VOL、MACD、RSI、KDJ(9,3,3)、WR(6,10,14)。勾选/取消走运行时指标与窗格 API（`create_indicator` / `remove_indicator` / `create_indicator_pane` / `remove_pane` / `create_registered_indicator`），主图指标增删不重建图表，副图增删后用 `set_pane_height_ratio` 按与初始布局相同的高度公式重新平衡主图/副图比例；保留 Tick 播放、画线、缩放与视口，宿主 Indicators 弹层保持打开，便于连续调整，点击 × 或弹层外遮罩关闭。若任一运行时操作失败，选择状态保持不变，回退到原有 `rebuild_chart` 并在浏览器控制台记录错误。`CHANNEL` 与 `STEPBAND` 默认勾选，定义由 `preview-data` 的共享目录（`catalog.rs`）提供；初始勾选时创建实例，运行时取消/重新勾选按 `IndicatorSpec::Custom` 的定义 id 精确增删实例，不重建图表。主图图例中两个自定义指标的「参数」可修改「窗口 / Window」（2–240 的整数）；确认后按新窗口重算并更新图例参数，例如 `CHANNEL(20)` → `CHANNEL(30)`。
- **0.4 演示控制（指标弹层底部）**：`UPPER 样式` / `BAND 样式` 对 STEPBAND 输出 0/1 循环 `默认 → 强调色 → 粗线 → 默认`（`set_indicator_output_style` / `clear_indicator_output_style`）；`应用 #7C4DFF` 调用 `set_selected_overlay_hex_color` 给当前选中未锁定画线应用自定义颜色；`清除未锁定` 用 `remove_overlays_matching(&OverlayFilter { locked: Some(false), .. })` 并显示 `OverlayRemoval` 三个计数；`导出画线 JSON` 通过 `overlay_store` v2（`serialize_overlays`）用浏览器 Blob 下载 `klinegp-overlays-<symbol>-<period>.json`（`"version": 2`、`"color"`、snake_case 线型）；`加载 v1 示例` / `加载 v2 示例` 用内置 0.3/0.4 示例文档演示 `color_index` → `Palette` 升级与 v2 读取；`导出指标快照`（`Export snapshots JSON`）调用 `indicator_snapshots()` 只读捕获当前指标实例（内置/自定义定义、参数、pane、`y_axis_id`、输出可见性与样式覆盖）并以 Blob 下载 `klinegp-indicator-snapshots.json`，只捕获、不恢复、不改状态（恢复属 `workspace_store` 0.5）。自定义热键（`HotkeyBindings::with_custom_binding` + `ChartEvent::CustomHotkey`）：`b` 切换 STEPBAND UPPER 样式，`Ctrl+L` 清除未锁定画线；反馈显示在底部浮层提示，参数弹窗 / hex 输入 / 分组菜单等模态优先。
- **0.7 撤销 / 重做按钮**：顶栏第二行动作区新增 `Undo / 撤销` 与 `Redo / 重做` 按钮（`preview-undo-overlay` / `preview-redo-overlay`），分别调用 `KLineChartView::undo` / `redo`；0.7 没有默认 Undo/Redo 快捷键，因此由宿主提供可见入口。按钮可用态读取 `can_undo()` / `can_redo()`，预览宿主订阅 `ChartEvent::HistoryChanged` 置脏标记并在既有 50 ms 轮询里 `cx.notify()` 刷新；空栈或被门禁阻止时底部浮层提示 `Nothing to undo/redo` / `没有可撤销/重做的操作`。指标弹层底部同时提示撤销/重做无默认快捷键（请用顶栏按钮），以及 Web 端 `Ctrl+点击` 多选、`Shift+拖动` 框选、`Ctrl+C/X/V/D` 编辑画线。
- **时区弹层**：提供固定 UTC 偏移 UTC / UTC−8 / UTC−5 / UTC+1 / UTC+8 / UTC+9，不处理夏令时规则。选择后只改变时间轴与 tooltip 的显示时区（tooltip 时间带 `UTC+8` 这类后缀），不修改 bar 的时间戳；选择后弹层关闭。
- **设置弹层**：图表主题深色 / 浅色、蜡烛形态 Solid / Hollow / Up hollow / Down hollow / OHLC / Area、价格轴 Linear / Percent / Log、`Interaction / 交互` 分组（`Zoom gestures / 缩放手势`、`Pan gestures / 平移手势`，默认 On / 开启），以及 `Market data / 盘口数据` 分组：`Market data panel / 动态盘口面板`（默认 On / 开启）、`Order book depth / 订单簿档位`（默认 8，可选 5 / 8）、`Recent trades / 最近成交`（默认 On / 显示），以及 `Big-number format (host UI) / 大数格式（宿主展示）` 分组：`K/M/B/T` 与 `万/亿/万亿` 两档（默认随语言：English → `K/M/B/T`，中文 → `万/亿/万亿`；未手动改过时切换语言会跟随，手动选择后保持不变）。大数格式仅影响宿主文本（状态栏计数、盘口累计/数量与最近成交量），不改变图表价格轴、图例与 tooltip；主题、蜡烛形态、交互手势、大数格式与盘口选项即时生效（第二行 Theme 按钮也可快捷切换；切浅色时宿主顶栏保持深色、盘口面板随图表切换为浅色）；手势开关经 `set_zoom_enabled` / `set_scroll_enabled` 写入当前图表，只门控用户手势/快捷键，不重建图表、不清缓存、不打断播放。切换价格轴会重建图表。盘口选项只更新宿主面板，不重建图表、不清空画线/缩放、不打断 Tick 播放；关闭面板后图表占满剩余宽度，重新开启恢复。Restore defaults 将主题、蜡烛形态、价格轴、时区、交互手势（均开启）、盘口选项（面板 On、8 档、最近成交 On）与大数格式（跟随当前语言默认）恢复默认，保留当前标的、周期、语言与指标，并重置 Tick 进度，保留当前播放/暂停状态：播放中会从新序列继续自动播放，暂停时保持暂停；Done 按钮或 × 关闭。
- **PNG 导出**：Export PNG 把当前 GPUI canvas 通过 `toDataURL('image/png')` 下载为 `klinegp-<symbol>-<period>.png`（例如 `klinegp-kline-demo-1m.png`），画面包含顶栏、主图（含最新价虚线）、指标窗格及当前显示的右侧盘口与最近成交，尺寸等于当前 canvas 的 CSS 像素尺寸（不做 DPR 超采样，也不重排布局）。
- **全屏**：Fullscreen 对 `documentElement` 请求 Fullscreen API，已全屏时再次点击退出；是否允许全屏与退出方式由浏览器决定（Chromium 中可用同一按钮退出）。
- **语言**：默认英语。切换 English / 中文 后，宿主按钮、状态、设置弹层与盘口面板（最新价、买卖一、价差、买卖力度、订单簿列名与方向、最近成交）以及图表工具栏、图例、菜单、指标参数弹窗随 `KLineChartView::set_locale` 立即翻译，并同步 `<html lang>` 与页面标题（`KLineGP 预览 — GPUI Web`）；同时重新写入 `set_symbol_meta` 的当前语言显示名。语言依赖浏览器 CJK 字体回退；语言、Tick 播放状态、盘口设置以及所有预览状态均不持久化，刷新后恢复默认（英文、KLINE-DEMO、1m、深色、Candles Solid、Linear、UTC、默认指标、Tick Ready/0 ticks、盘口面板 On / 8 档 / 最近成交 On、手势开关均 On）。
- **调试参数**：`?backend=webgl` 强制 WebGL2、`?backend=webgpu` 强制 WebGPU；不传时使用 GPUI 的 Auto（WebGPU 优先，失败回退 WebGL2）。矩阵入口、自动采样和 JSON 下载参数见下文「性能矩阵（Web）」。

## 内嵌模式与宿主协议

完整 Demo（`/preview-web/`）保留原有顶栏（含 Tick 状态条）与全部控件，只有 URL 查询串明确带 `embed=1` 时才进入内嵌模式。文档中心主页的终端用 `/preview-web/?embed=1&lang=en|zh` 加载内嵌预览。

### 内嵌 URL 与视图

- `?embed=1&lang=en|zh` 开启内嵌模式；`lang` 只接受 `en` 或 `zh`，缺失、未知或其他值都回退为 `en`。没有 `embed=1`（包括 `embed=0`）时保持完整 Demo。
- 在第一个窗口打开前，语言写入 `<html lang>`，并设置 `data-klinegp-embed` 与 `data-klinegp-embed-view="chart"`；内嵌模式从第一帧布局起就不生成 GPUI 顶栏（含 Tick 状态条），强制单图 Chart 视图，并忽略 `matrix` 参数。
- 逻辑视口固定为 1280×596（完整 Demo 为 1280×720）。`backend=webgl|webgpu` 调试参数照常保留并生效；其余预览 URL 参数不改变内嵌视图。
- 完整 Demo 不会自动进入内嵌模式，只有查询串带 `embed=1` 才启用。

### 消息协议（`klinegp-preview`，version 1）

消息是 JSON 对象（`protocol` 为 `klinegp-preview`，`version` 为 `1`），用 `postMessage(object, window.location.origin)` 发送。桥在 [src/embed.rs](src/embed.rs) 中实现，`PreviewApp` 的渲染钩子发布真实快照；所有状态都读自 iframe 的真实应用状态。

iframe → host：

```json
{ "protocol": "klinegp-preview", "version": 1, "type": "ready", "state": { "playing": false, "theme": "dark", "period": "1m", "speed": "1x" } }
```

```json
{ "protocol": "klinegp-preview", "version": 1, "type": "state", "requestId": 3, "state": { "playing": true, "theme": "light", "period": "5m", "speed": "4x" } }
```

```json
{ "protocol": "klinegp-preview", "version": 1, "type": "state", "state": { "playing": false, "theme": "dark", "period": "15m", "speed": "1x" } }
```

启动失败时，预览页会在加载阶段发送一条不带 `requestId` 的 `error` 消息；宿主收到后立即进入不可用状态，而不是等待启动超时：

```json
{ "protocol": "klinegp-preview", "version": 1, "type": "error", "code": "graphics", "message": "WebGL2 and WebGPU are unavailable" }
```

`code` 只能是 `graphics`、`wasm`、`network` 或 `boot`：`graphics` 表示浏览器没有可用的 WebGPU / WebGL2，或 GPUI 两个图形后端都初始化失败；`wasm` 表示浏览器不能运行 WebAssembly；`network` 表示预览脚本或 WASM 资源加载失败；`boot` 表示其他启动期错误。`message` 只用于控制台诊断，宿主不会把它插入页面或执行；`ready` 之后收到的 `error` 不会覆盖已经运行中的预览。

host → iframe：

```json
{ "protocol": "klinegp-preview", "version": 1, "type": "setPlaying", "requestId": 1, "playing": true }
```

```json
{ "protocol": "klinegp-preview", "version": 1, "type": "setTheme", "requestId": 2, "theme": "light" }
```

```json
{ "protocol": "klinegp-preview", "version": 1, "type": "setPeriod", "requestId": 3, "period": "5m" }
```

```json
{ "protocol": "klinegp-preview", "version": 1, "type": "setSpeed", "requestId": 4, "speed": "4x" }
```

```json
{ "protocol": "klinegp-preview", "version": 1, "type": "reset", "requestId": 5 }
```

`ready` 在首帧渲染后只发送一次，不带 `requestId`，携带当时的真实快照。`state` 在快照变化时发送：命令回复带触发它的 `requestId`，只有与唯一待确认命令匹配时才生效；非命令引起的变化不带 `requestId`。快照字段：

| 字段 | 类型 | 合法值 |
| --- | --- | --- |
| `playing` | boolean | `true` / `false` |
| `theme` | string | `dark` / `light` |
| `period` | string | `1m`、`5m`、`15m`、`30m`、`1h`、`4h`、`1d`、`1w`、`1M` |
| `speed` | string | `1x`、`4x`、`16x` |

`setPlaying`、`setTheme`、`setPeriod`、`setSpeed` 都是目标值（target value），不是相对切换；`setPeriod` 与 `reset` 不改变当前播放/暂停状态，`reset` 重新加载数据并保留当前的速度、周期和主题。`reset` 不更换 iframe；POWER 关闭后再打开（以及重试）会丢弃旧 iframe、创建全新会话。宿主每个会话的 `requestId` 从 1 开始，每条命令递增 1，同一时间只允许一条待确认命令。命令确认超时为 2 秒，启动超时为 60 秒（从开始加载到收到 `ready`）；超时会进入不可用状态。移动端首次加载需要下载数 MB 的 WASM，60 秒窗口给慢网留出余量；预览页在加载 WASM 前先探测 WebAssembly 与 WebGL2/WebGPU，缺失时立即发送 `error`，GPUI 图形初始化失败与资源加载失败也会尽快上报，不必等满超时。

### 校验与生命周期

- 双向同源：iframe 只接受 `event.origin === window.location.origin` 且 `event.source === window.parent` 的消息；host 只接受 `event.origin === window.location.origin` 且 `event.source === iframe.contentWindow`（当前 iframe 窗口）的消息。发送方只传当前精确 origin 作为 `targetOrigin`，宿主绝不把 `targetOrigin` 设为通配符 `"*"`。
- 精确白名单：只接受上面列出的精确字段；缺字段、额外字段、类型错误、`protocol`/`version` 不符、未知 `type`、非法枚举或非正整数的 `requestId` 都会被静默拒绝，不更新读数、不回显，也不写入 HTML。
- 消息只按 JSON 严格解析，不使用 `eval`，也不把消息内容插入 HTML。
- 收到 `ready` 之前、iframe 已销毁或切换、或者 `requestId` 不匹配时，消息不会被当成有效确认；迟到的旧会话消息不会影响当前会话。
- 主页终端在等待确认期间禁用 PLAY/PAUSE、THEME、RESET、TIME、SPEED 五个实时控件；POWER 与 FULL DEMO 始终可用。读数和后续状态只采用 iframe 返回的真实快照，不做乐观本地更新。

## 性能矩阵（Web）

顶栏第一行的 **Chart / 图表** 与 **Matrix / 性能矩阵** 切换。进入矩阵会暂停单图 Tick 回放并保留单图状态；离开矩阵会停住矩阵帧循环，回到单图后回放保持暂停。两者不共用帧时钟。矩阵把每格作为独立的 `KLineChartView` 实体放进同一个 GPUI 窗口，由同一个 `on_next_frame` 回调推进；主题按钮同时切换所有格的图表主题（宿主壳保持深色）。语言切换会更新矩阵文案与格内图表语言；正在运行时会重置本次运行。

### 负载与控件

- 网格：`1×1 / 2×2 / 3×3 / 4×4`；每格根数：`2k / 20k / 100k`；默认 **2×2 × 20,000 根 = 80,000 根**、轻量剖面、多标的、同步脉冲。进入页面不自动开跑，点击 **Start sampling / 开始采样** 才开始。
- 维度：`Symbols / 多标的`（不同代码、1m）、`Periods / 多周期`（同一代码、9 个周期）、`Symbol × Period / 标的×周期`（行取代码、列取周期）。数据直接复用 `klinegp-preview-data` 的 36 个矩阵代码及 `build_matrix_series` / `matrix_tick_feed`。
- 剖面：`Light / 轻量`（主图 + MA5，轴线紧凑）、`Standard / 标准`（主图 MA5/10/30/60 + VOL）、`Analysis / 分析`（默认 MA + VOL + MACD + RSI）。三种剖面均为固定内置负载，不含单图工作台的 `CHANNEL` 自定义指标。`4×4` 叠加重剖面属于压力演示，子窗格会被压得很小、可读性下降。
- 驱动：`Pulse / 同步脉冲` 每帧给每格推送一个 tick；`Auto pan / 自动平移` 每帧将每格视口左移 3 根。
- 负载预算：总根数（格数 × 每格根数）**不超过 400,000**；超限的选择不会生效，底部会提示。`100k` 可用于 `1×1` 与 `2×2`；`4×4×20k = 320,000` 可以运行。修改网格、根数、维度、剖面或驱动会重建格子并回到就绪；`Reset` 同样重建。

### 采样与 HUD 口径

点击开始后，使用新鲜确定性快照重建所有格子，先 **预热 60 帧**，再收集 **600 个**有效样本。暂停期间不排新帧，继续时清空上一回调时间，不把暂停间隔计入；`Reset` 或配置变化丢弃当前样本。预热期间允许布局稳定并更新尺寸基准；进入采样后如果图表尺寸或 DPR 变化会重置。标签页发生 `visibilitychange` 或页面被隐藏也会重置本次运行（rAF/计时不可再视为当前页面的稳定表现）。

HUD 只展示以下真实观测，不做通过/失败判定，也不与 native 结果比较：

- **CALLBACK CADENCE / 回调节拍**：`callbacks/s = sample_count / (sum(interval_ms) / 1000)`，以及相邻 rAF after-paint 回调墙钟间隔的 P50/P95/P99；`>20 ms` 次数是相对 60 Hz 的参考标签（1.2 × 1000/60），**不是实际显示 FPS**。浏览器没有向页面提供真实屏幕刷新率；120/144 Hz 显示器上这个固定阈值只作参考。
- **CHART CPU WORK / FRAME / 每帧图表 CPU 工作**：每帧对所有格求 `scene_build_us + scene_shape_us + paint_us` 再相加；这些是独占阶段，可跨格相加。不含宿主壳/HUD、GPUI 布局、present 与 GPU 实际完成时间。HUD 同时显示 work P50/P95/P99、各阶段 P95、文本缓存命中率、最慢单格 P95、轴重叠帧数、轴溢出次数、无效帧与 tick/s。
- `FrameStats.frame_work_us` 是每个图从 render 入口到 paint 结束的跨度，多个格的跨度互相重叠，**不能相加当作 CPU 时间**；它只保存在 JSON 的 `diagnostics.span_sum_us` / `max_chart_span_us` 与逐帧 `span_sum_us` 中，HUD 不展示。
- `paint_us` 只是 CPU 侧绘制调用的墙钟；WebGPU 的 submit/present 异步，不能据此宣称每次提交都已在屏幕上呈现。`invalid_frames` 是各格 `frame_index` 没有逐格连续推进的采样回调次数；超过 240 会失败停止。
- 结果只代表当前机器、浏览器版本、视口、DPR、GPU 驱动与当时的页面可见性，只适合同环境相对比较。一次运行期间不要改变窗口大小、DPR 或切换到其他标签页。

### JSON 报告与 URL 参数

- `Export JSON / 导出 JSON` 在已有样本时通过浏览器 Blob 下载；文件名如 `klinegp-web-matrix-4x4-20000-light-pulse-symbols.json`，schema 为 `klinegp.web_matrix.v1`。报告含 `config`、`definitions`、`window`（`FrameStats` 报告的 chart 宽高/缩放、CSS viewport 与 DPR）、`environment`（含 `requested_backend` 与 `actual_backend`、user agent、`hardware_concurrency`、构建类型）、`summary`、`charts`（逐格 P50/P95/P99）、`frames`（600 帧原始样本）与 `diagnostics`。不含 desktop 的 health 判定，只在 `definitions.health` 说明无门禁。
- `?matrix=1` 直接打开矩阵视图。
- `?spec=4x4:20000:light:pulse:symbols` 指定 `RxC:每格根数:剖面:驱动:维度`；不合规的 spec 回退默认配置。
- `&autorun=1` 在页面可见后自动开始预热/采样；`&download=1` 在完成后自动下载一次 JSON；自动下载是否受浏览器下载策略限制由浏览器决定。采样阶段与进度会写入 `document.title`（例如 `KLineGP · matrix complete`），便于自动化等待。
- `?backend=webgl` / `?backend=webgpu` 仍可强制后端；Auto 的失败回退与强制后端共用同一测量口径。

示例：`http://127.0.0.1:8080/?matrix=1&spec=4x4:20000:light:pulse:symbols&autorun=1&download=1`。

## GitHub Pages 发布

`.github/workflows/pages.yml` 是唯一的 Pages 工作流：文档中心与 Web 预览在同一次运行中原子发布，要么一起上线，要么都不上线。

- 触发：`push` 到 `main`、相关路径的 `pull_request`，以及 `workflow_dispatch`。
- `base` job 规范化唯一的站点 base（`SITE_BASE_PATH`，默认 `/KLineGP/`，可由同名仓库变量覆盖）并输出给后续 job；预览 public URL 由它派生为 `<base>preview-web/`。
- `build-docs`（Node 22，在 `docs/site` 中 `npm ci` 后 `npm run docs:build`）与 `build-preview-web`（Rust `1.101.0`、`wasm32-unknown-unknown`、固定 Trunk `0.22.2` 与 wasm-bindgen-cli `0.2.130`、release 构建）在 `base` 之后并行执行，并各自上传普通 Actions artifact。
- `bundle` 校验并合并两个产物：文档在 `_site` 根，预览在 `_site/preview-web/`。
- 只有 `main` 的 `push` 或 `main` 上的手动 `workflow_dispatch` 才上传唯一的 Pages artifact 并运行唯一的 `deploy` job；`pull_request` 只构建与校验，不部署。
- 首次启用：仓库 Settings → Pages → Build and deployment → Source 选 **GitHub Actions**（`pengwow/KLineGP` 已完成；fork 或重建仓库时需自行设置）。

## 已知边界

- V1 只部署单线程 WASM（稳定 Rust）。GPUI Web 的多线程需要 nightly 且站点需发送 COOP/COEP 响应头；GitHub Pages 不支持自定义响应头，因此多线程留待其他静态托管。
- 默认界面英语，可通过顶栏切换简体中文。中文按 GPUI Web 的 `CanvasFontFallback::EmojiAndCjk` 使用浏览器字体补字（未打包 CJK 字体），依赖浏览器/系统的 CJK 字体覆盖；任意中文输入与复杂换行不在验证范围。
- 面向桌面浏览器（需要 WebGPU 或 WebGL2）；不承诺移动端/触摸。默认数据量为 20,000 根合成 bar，不宣传 native 的 100 万 bar 性能。
- 所有预览状态（含 Tick 播放的 forming bar、计数、速度选择、盘口快照与最近成交，以及矩阵配置、采样进度和报告）只保存在当前页面的 GPUI 内存中；无 URL 参数时刷新或重新打开会恢复默认（画线可由 `导出画线 JSON` 下载，或加载内置 v1/v2 示例，不做本地持久化）。主题、蜡烛形态、语言与时区显示由图表即时切换；盘口面板、订单簿档位、最近成交选项与交互手势开关只改宿主显示状态，不重建图表也不打断播放；指标选择通过运行时指标/窗格 API 增删，不重建图表、不清画线/缩放，也不重置 Tick 进度；价格轴与 Restore defaults 通过重建图表实现，因此会清空画线、缩放和图表内弹窗（宿主设置/指标弹层保留打开），并重置 Tick 进度，但保留当前播放/暂停状态：播放中会在新序列上继续自动播放，暂停时保持暂停。
- 最新价虚线始终跟随图表最后一根 K 线的 close，不单独保存状态；用户平移/缩放使该价格落在当前价格轴可见范围外时整条线与标签隐藏（不夹到边缘）。价格轴可用但过窄时标签气泡向右缘对齐并向左伸入绘图区，只有价格轴零宽或高度不足时才省略标签、保留虚线。它绘制在用户 Overlay 之后、十字光标之前；不属于 Overlay 列表，无法单独拖动或删除。
- 时区是固定 UTC 偏移，不是 IANA 时区库，不计算夏令时；真实市场数据、标的搜索、自选列表、账户、交易与服务器端图表导出不在本轮范围内。PNG 为当前画布位图，不含额外分辨率选项。
- Tick 播放与盘口均为纯离线模拟：价格随机游走与成交量增量由固定种子生成，每根固定 16 tick；订单簿由独立 `OrderBookFeed` 围绕最新合成价生成，最多 8 档，最新价 ± 1–3 个最小变动价位的价差、各档挂单量与买卖偏置均不是真实撮合结果；最近成交仅显示方向 / 价格 / 数量三列，方向由合成价格相对前值标注为 `Buy / 买盘` 或 `Sell / 卖盘`，不是真实主动买卖，也不含逐笔序号、交易所时间或真实成交分布；不会按墙上时钟对齐真实开闭市时间，不连接 WebSocket/行情服务。图表的缩放、平移、画线等交互在播放期间仍可用。
- 性能矩阵是浏览器内观测演示，不是基准门禁或跨端结论：数值随机器、浏览器、DPR、视口、后端、GPU 驱动与页面可见性变化，只适合同环境相对比较；固定 20 ms 只是 60 Hz 参考标签。4×4 叠加 Standard/Analysis 属于压力演示，不保证可读性；400,000 根预算也不是硬件极限。自动下载可能受浏览器策略限制。
- 浏览器端交互与性能为本地观察结果；native 的矩阵数据不能直接等同于 Web 结果，Web 的单次运行也不能直接当作稳定的基准结论。

## 本地验证（2026-12-22）

`cargo check --manifest-path demo/preview-web/Cargo.toml --target wasm32-unknown-unknown` 与 `cargo fmt --manifest-path demo/preview-web/Cargo.toml --all -- --check` 通过。`demo/preview-data` 的 13 项单测（含 CHANNEL 元数据/参数校验与状态机 2 项）通过；单图工作台 CHANNEL 的注册、开关与参数编辑在桌面预览的 gpui-kit driver 中实测。Web 端本轮只完成 wasm 编译检查，没有做浏览器点击实测（本机没有 Trunk / wasm-bindgen CLI）。`cargo clippy` 仍有既有 warning，未改无关代码。

## 本地验证（2026-12-28）

`cargo check --manifest-path demo/preview-web/Cargo.toml --target wasm32-unknown-unknown` 通过（同步刷新 `demo/preview-web/Cargo.lock`：path crate 版本更新为 0.3.0，并为 `klinegp-gpui` 补上 `async-channel` 依赖）；`cargo check --manifest-path demo/preview-web/Cargo.toml --target wasm32-unknown-unknown --tests` 通过，新增的 `pane_ratios` / indicator key 映射单测通过类型检查；`cargo fmt --manifest-path demo/preview-web/Cargo.toml --all -- --check` 与 `git diff --check` 通过。`cargo test --manifest-path demo/preview-web/Cargo.toml` 未能在宿主运行：宿主目标需要编译 gpui_platform_apple 的 Metal shader，而本机只有 CommandLineTools、缺少 `metal` 工具（`xcrun: error: unable to find utility "metal"`），构建在编译预览 crate 之前失败；wasm 目标也没有浏览器测试运行器，因此这些单测未实际执行。未做浏览器点击与视觉实测。

## 本地验证（2026-12-29）

0.4 Demo 适配后：`cargo check --manifest-path demo/preview-web/Cargo.toml --target wasm32-unknown-unknown` 与 `--tests` 均通过；`cargo clippy --locked --target wasm32-unknown-unknown --all-targets` 零警告；`cargo fmt --manifest-path demo/preview-web/Cargo.toml --all -- --check` 通过；`demo/preview-data` 的 16 项单测通过（含 `step_band` 2 项与 `catalog` 1 项）；新增 Web 单测（`step_band_default_selection_is_enabled`、`next_output_style_cycles_default_accent_alternate`、`demo_hotkeys_route_custom_actions`、`legacy_v1_overlays_fixture_upgrades_to_v2` 及更新后的 indicator key 映射断言）只通过 wasm 目标类型检查，未在宿主或浏览器中执行（原因同上：缺少 `metal` 工具、无浏览器测试运行器）。当轮未做浏览器点击与视觉实测（共享目录、STEPBAND 渲染与降级、样式覆盖、预置画线与样式面板 v2、hex 应用、批量清理、画线导出/加载与自定义热键）；同日随后用 Trunk + 有头 Chrome 补齐，见下。

**2026-12-29 补记（P1-1 大数格式宿主展示 / P1-2 指标快照导出 / 有头 Chrome 实测）**：`cargo check --locked --manifest-path demo/preview-web/Cargo.toml --target wasm32-unknown-unknown` 与 `--tests` 通过、`cargo fmt --all -- --check` 通过；新增 Web 单测 `host_big_number_formatting_matches_style`、`indicator_snapshot_export_json_shape` 仍只通过 wasm 目标类型检查，未在宿主或浏览器测试运行器执行。用本地 `trunk` 生成的 `dist`（wasm 已含 `Export snapshots JSON` 与 `Big-number format (host UI)` 字符串）以 `python3 -m http.server` 根路径托管，Playwright 驱动有头 Chrome（`channel: 'chrome'`，headless:false，1440×900@2x，locale en-US，WebGPU）实测：首屏 `Bars 20.00K`、STEPBAND 阶梯/带状渲染、样式面板 v2；hex 输入 `#00E676` 生效，Dashed/3px 激活态；Indicators 弹层 `Export overlays JSON`、加载 v1 后再导出、`Export snapshots JSON` 三处 Blob 下载均成功（初始/加载 v1 后导出的画线分别为 v2 的 `custom #00E676 dotted 1.5` + 锁定线，以及 `palette 0/3` + `solid/dashed`；快照 9 个指标，隐藏 UPPER 后 STEPBAND outputs 为 `visible:false/true`）；图例隐藏 UPPER 后填充消失只剩 BAND 下轨、恢复后填充回来；`b` 热键切 STEPBAND UPPER 为强调黄 2.5px、再按粗青 4px；`Ctrl+L` `removed=1`，未锁定 TrendLine 消失且锁定虚线保留；Settings 切 `万/亿/万亿` 后 `Bars 2.00万`、盘口累计 `1873.00`，切回 `K/M/B/T` 后 `Bars 20.00K`。控制台仅有静态托管下 Trunk dev websocket 占位符与 integrity preload 警告。证据：`docs/superpowers/evidence/2026-12-29-0.4-demo-adaptation/web-shots/` 与同目录 `web-overlays-initial.json`、`web-overlays-after-v1.json`、`web-snapshots-hidden.json`（gitignored）。
