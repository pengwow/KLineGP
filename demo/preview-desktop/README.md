# KLineGP Preview Desktop

`demo/preview-desktop/` 是 KLineGP 的原生桌面 Demo：用 **gpui-kit 1.0** 提供窗口、标题栏、可折叠侧栏、分段导航、状态栏与可拖拽分栏，用仓库自己的 **`KLineChartView`** 绘制四窗格 K 线图，并复用与 [Web 预览](../preview-web/README.md) 相同的确定性合成行情（`klinegp-preview-data`）。它不是另一个图表实现：图表渲染、指标、Overlay 工具栏、十字光标、缩放与指标参数弹窗全部来自 `klinegp-gpui`。

全部行情（K 线、Tick、盘口、最近成交）均为离线合成数据，不是实时行情或真实撮合；不联网、不需要 API Key、不写远程状态。

单图工作台在创建 `KLineChartView` 后挂载共享的只读指标目录（`preview-data::build_demo_catalog`，含 `CHANNEL` 最高最低通道与 0.4 的 `STEPBAND` 阶梯+带状通道，默认窗口均为 20），初始勾选时创建实例；指标面板可在运行时开关它们和全部内置指标，不再重建图表。0.4 的演示控制（逐输出样式、hex 颜色、清除未锁定画线、画线保存/加载与 v1 升级、指标快照导出）与自定义热键（`b` / `Ctrl+L`）集中在指标浮层底部。

标题栏右上角还有第二个视图「**性能矩阵**」：一屏放入 N 张相互独立的 `KLineChartView`（默认 4×4 × 20,000 根 × 轻量剖面 × 同步脉冲），由同一个帧时钟一起推进，并用顶部 HUD 显示真实帧统计；详见下文「性能矩阵」。

![KLineGP Preview Desktop 默认界面：深色 gpui-kit 外壳，左侧自选侧栏，中部四窗格 K 线图，右侧盘口与最近成交，底部状态栏](assets/readme-overview.jpg)

<p align="center"><sub>默认界面（截图为 CHANNEL 接入前）：KLINE-DEMO · 1m · 中文 · 深色 · MA/VOL/MACD/RSI 四窗格。顶部“最新价 · 相对前收”显示 68.99、−0.18、−0.26%。</sub></p>

## 运行

在 macOS arm64、Rust 1.101.0（仓库根 `rust-toolchain.toml`）下验证。在仓库根目录：

```sh
cargo run --manifest-path demo/preview-desktop/Cargo.toml
# 或
cd demo/preview-desktop && cargo run
```

首次构建会拉取 `gpui-kit 1.0.0` 及其依赖，耗时明显长于后续构建。可执行文件名为 `klinegp-preview-desktop`。启动后是 1440×900 的窗口，最小 1120×720；实际高度受桌面可用工作区限制（本轮 driver 会话为 849 逻辑像素）。

`gpui-kit 1.0.0` 依赖的 `gpui` 为 `=0.3.0`，与 KLineGP 的 `gpui` 依赖 pin 一致（`gpui` 版本独立于 KLineGP 版本递增），因此 `Entity<KLineChartView>` 可以直接作为 gpui-kit 壳中的子元素，无需适配层、复制图表或引入 WebView。

## 界面与操作

| 区域 | 内容与行为 |
| --- | --- |
| 标题栏（`TitleBar`） | 品牌 `KLineGP DESKTOP`、`离线行情工作台`；右侧「单图 / 性能矩阵」视图切换、主题快捷按钮（深/浅）与 About 按钮。窗口使用 gpui-kit 的标题栏选项，macOS 左侧留给原生交通灯。 |
| 侧栏（`Sidebar`，238px，可折叠） | 自选列表：`KLINE-DEMO`、`ALPHA`、`BETA`，每项显示最新价与相对前收的涨跌；点击切换标的。下方“查看”：指标、图表设置、关于。底部为版本与离线说明。左上按钮折叠为图标栏，再点展开。 |
| 工作区标题 | 当前标的、描述、最新价与相对前收的涨跌（红跌绿涨）；右侧：指标、设置、导出 SVG 三个按钮。 |
| 周期与回放 | 9 个周期：`1m 5m 15m 30m 1H 4H D W M`（`TabBar::segmented`）。右侧播放条：播放 Tick / 暂停、重置、速度 `1× 4× 16×`。 |
| 图表 | `KLineChartView`：主图 MA(5/10/30/60) + CHANNEL(20)（UPPER / LOWER / MID）+ STEPBAND(20)（0.4：UPPER 阶梯线 + BAND 带状填充）+ VOL + MACD(12,26,9) + RSI(6,12,24)。保留库自带的分组 Overlay 工具栏、0.4 样式面板 v2（Solid/Dashed/Dotted、任意 0.5–8.0 线宽、hex 输入框）、指标参数弹窗、十字光标、缩放和平移；启动时预置一条 `OverlayColor::Custom` + `Dotted` 的演示画线（自动选中，样式面板可见）和一条锁定画线。 |
| 盘口 | 右侧可拖拽分栏（默认 292px，范围 252–380px），`h_resizable` + `resizable_panel`。显示最新价、涨跌、买一/卖一/价差、买卖盘力量条、5 或 8 档订单簿（价格/数量/累计/深度条）与最近 3 笔成交。 |
| 状态栏（`StatusBar`） | 左：待播放/播放中/已暂停 · Tick 数 · K 线数 · 最新价。中：导出成功/失败提示。右：`合成数据 · 离线 · GPUI + gpui-kit`。 |

### 设置与指标

- **指标浮层**：主图 MA / EMA / BOLL / 最高最低通道（CHANNEL）/ 阶梯 + 带状（STEPBAND，0.4），副图 VOL / MACD / RSI / KDJ / WR。用 gpui-kit `Checkbox`；勾选/取消走运行时指标与窗格 API（`create_indicator` / `remove_indicator` / `create_indicator_pane` / `remove_pane` / `create_registered_indicator`），主图指标增删不重建图表，副图增删后用 `set_pane_height_ratio` 按与初始布局相同的高度公式重新平衡主图/副图比例；保留回放进度、画线、缩放与视口，浮层保持打开，`完成` 关闭。默认勾选 MA、CHANNEL、STEPBAND、VOL、MACD、RSI。若任一运行时操作失败，选择状态保持不变，回退到原有 `rebuild_chart` 并在状态栏显示错误提示。CHANNEL 与 STEPBAND 的定义由 `preview-data` 的共享目录（`catalog.rs`，分别来自 `custom_indicator.rs` / `step_band.rs`）提供：每次建图/重建挂载同一 `Arc<IndicatorCatalog>`（`set_indicator_catalog`），取消/重新勾选按 `IndicatorSpec::Custom` 的定义 id 精确增删实例，不重建图表。主图图例中两个自定义指标的「参数」可修改「窗口 / Window」（2–240 的整数），确认后按新窗口重算并更新图例参数，例如 `CHANNEL(20)` → `CHANNEL(30)`。
- **0.4 演示控制（指标浮层底部）**：
  - `UPPER 样式` / `BAND 样式`：对 STEPBAND 输出 0/1 循环 `默认 → 强调色 → 粗线 → 默认`（`set_indicator_output_style` / `clear_indicator_output_style`，`indicator_output_style` 回读并显示在状态栏）；`color` 覆盖同时作用于图例与 Band 填充基色，`line_width` 只影响线条与 Band 自身边界线。
  - `应用 #7C4DFF`：调用 `set_selected_overlay_hex_color` 给当前选中未锁定画线应用自定义颜色（未选中/锁定提示 `Ok(false)`，格式错误提示 `HexColorError`）。
  - `清除未锁定`：`remove_overlays_matching(&OverlayFilter { locked: Some(false), .. })`，状态栏显示 `removed` / `skipped_locked` / `skipped_unknown` 计数，预置锁定画线保留。
  - `保存画线` / `加载画线`：用 `overlay_store` v2（`serialize_overlays` / `deserialize_overlays`）读写 `KLINE_OVERLAY_PATH` 或当前目录 `klinegp-overlays-demo.json`（写出 `"version": 2`、`"color"`、snake_case 线型；读取兼容 v1）；`v1 示例` 加载内置 0.3 格式示例（`color_index` + `"Solid"/"Dashed"`），加载后自动映射为 `OverlayColor::Palette`，再次保存即为 v2。
  - `导出指标快照`：调用 `indicator_snapshots()` 只读捕获当前指标实例（内置/自定义定义、参数、pane、`y_axis_id`、输出可见性与样式覆盖）并格式化为 pretty JSON，写到 `KLINE_SNAPSHOT_EXPORT_PATH` 或当前目录 `klinegp-indicator-snapshots-demo.json`；状态栏显示路径与指标数。只捕获、不恢复、不改图表状态；快照恢复依赖 `workspace_store`（0.5），本 Demo 不提供。
  - 自定义热键（`HotkeyBindings::with_custom_binding` + `ChartEvent::CustomHotkey`）：`b` 切换 STEPBAND UPPER 样式（同 `UPPER 样式` 按钮），`Ctrl+L` 清除未锁定画线；参数弹窗 / hex 输入 / 分组菜单等模态优先，内置方向键与缩放不受影响。矩阵不接入 CHANNEL / STEPBAND 与演示画线。
- **大数格式（宿主展示）**：设置浮层提供 `K/M/B/T` 与 `万/亿/万亿` 两档，默认随界面语言（English → `K/M/B/T`，中文 → `万/亿/万亿`）；未手动改过时切换语言会跟随新语言默认，手动选择后保持不变。仅影响宿主文本（状态栏 Tick/K 线计数、盘口累计量/数量与最近成交量），不改变图表价格轴、图例与 tooltip 的格式化；切换即时重渲染，不重建图表。
- **设置浮层**：主题（深色/浅色，壳与图表同步）、语言（中文/English，宿主与 `set_locale` 同步）、6 种蜡烛形态（全实心/全空心/涨空心/跌空心/OHLC/面积图）、价格轴（线性/百分比/对数）、时区（UTC、UTC−8、UTC−5、UTC+1、UTC+8、UTC+9）、交互（`Zoom gestures` / 缩放手势与 `Pan gestures` / 平移手势，默认开启）、盘口面板开关、5/8 档、最近成交开关、大数格式（宿主展示，见下）。
- 主题、语言、蜡烛形态、交互手势开关、大数格式与盘口显示项即时生效且不重建图表（手势开关经 `set_zoom_enabled` / `set_scroll_enabled` 写入当前图表，仅门控用户手势/快捷键，程序化缩放/平移不受影响）；**价格轴切换、恢复默认**会重建图表并停止/重置回放。重置回放也会重置盘口与最近成交。
- **恢复默认**：深色、全实心、线性轴、UTC、手势开关恢复开启、默认盘口（显示、8 档、最近成交开）、中文、大数格式 `万/亿/万亿`（跟随中文默认）；保留当前标的、周期与指标选择，浮层不关闭。清空或重置会丢掉当前画线/缩放。
- 指标与设置的 `完成`、`×` 或点击遮罩关闭浮层。

### 数据与回放

- 3 个标的 × 9 个周期，由 `klinegp-preview-data` 的 `SplitMix64` / `TickFeed` / `OrderBookFeed` 以固定种子生成：`KLINE-DEMO`（默认）、`ALPHA`（高波动）、`BETA`（低波动）。默认 1m 有 20,000 根 K 线。
- **标的元数据**：图表通过 `set_symbol_meta(Some(SymbolMeta { price_precision: Some(2), volume_precision: Some(0), display_name: Some(当前语言 description) }), cx)` 设置标的级展示精度（价格 2 位 / 成交量 0 位）与当前语言显示名；首次建图、`reload_data`（`set_data` 会清空 meta，故在其后重写）、`rebuild_chart` 与 `set_locale` 都会重新写入。
- 切换标的或周期：重新生成序列，保留主题、语言、指标选择、盘口设置、回放速度，停止并重置回放与盘口，刷新侧栏报价。
- **播放**：1× 每 500 ms、4× 每 125 ms、16× 每 31 ms 推一个 tick；每成功 tick 更新 forming bar 的 high/low/close/volume 与最新价；K 线滚动时 K 线计数增加（15/16 ticks 收盘一根，第 17 个 tick 触发）。暂停冻结；切换速度重排计时；`重置` 回到该序列初始状态。播放期间仍可缩放、平移、画线、切主题。
- **涨跌基准**：所有位置（侧栏、工作区标题、盘口）统一相对**前一收盘价**（`previous_close`，即初始序列最后一根已收盘 K 线的 close），不是相对最新价，也不是相对加载时的实时价。初始 `68.99 → −0.18 / −0.26%`。最近成交方向按该 tick 价相对前值（不降为买、下降为卖），仅是合成方向。
- 最近成交在首次播放后出现；默认待播放时显示占位提示。

### SVG 导出

`导出 SVG` 调用 `KLineChartView::export_svg(&SvgExportOptions::default())`，通过 `cx.prompt_for_new_path` 打开**原生保存对话框**，默认文件名 `klinegp-<symbol>-<period>.svg`（例如 `klinegp-kline-demo-1m.svg`）。保存成功/失败在状态栏中央显示提示；取消对话框静默返回。导出是**仅图表 Scene 的矢量 SVG**（主图、指标窗格、图表内工具栏按当前图表配置渲染），**不包含** gpui-kit 壳、侧栏、盘口、状态栏，也不保证与屏幕像素级一致；文字显示依赖查看器字体。

自动化验证覆盖：环境变量 `KLINE_DESKTOP_EXPORT_PATH` 设置时跳过原生保存框，直接把 SVG 写到该路径。这是 driver 自动化用的测试通道，正常使用不要设置；未设置时始终走原生对话框。

## 性能矩阵（第二视图）

点标题栏的「性能矩阵」进入。它把 N 张各自的 `KLineChartView`（不是位图，也不是共享一个图表的切片）放进同一屏，由一个 `on_next_frame` 帧时钟在每帧推进全部格，并在顶部显示真实 `FrameStats` 统计。单图工作台的标的/周期/指标/缩放状态保留；在矩阵里切到别的视图不会重置矩阵。切到矩阵时若单图回放正在播放，会先暂停回放（避免两个时钟/负载混在一起）。标题栏主题按钮同时作用于壳与所有格。矩阵内的标签固定中文。

![KLineGP 性能矩阵默认就绪态：标题栏切换、顶部四块 HUD、控制条，以及 4×4 共 16 张独立 K 线图，每格带代码、周期、最新价与涨跌](assets/matrix-overview.jpg)

<p align="center"><sub>默认就绪态：4×4 × 每格 20,000 根 × 轻量（单主图 + MA5 + 最新价线）× 多标的 × 同步脉冲，总 320,000 根。图为 gpui-kit driver 在 debug 构建下的真实窗口离屏截图，尚未开始采样（HUD 显示 “—”）；<b>不是性能证据</b>，release 实测见下。</sub></p>

### 控件

| 控件 | 选项 | 说明 |
| --- | --- | --- |
| 布局 | `2×2 / 3×3 / 4×4 / 5×5 / 6×6`，以及 行 / 列 的 `−` `+` | 默认 4×4。快捷档是正方形；行/列可在 1–6 内任意组合（总格数 ≤ 36），自定义组合时快捷档不高亮。 |
| 数据 / 格 | `2,000 / 20,000 / 100,000` | 默认 20,000。每个格用自己的一份 `Series`；预算是 `格数 × 根数`（4×4×20k=320,000；6×6×20k=720,000；4×4×100k=1,600,000）。 |
| 维度 | `多标的`（默认）/ `多周期` / `标的×周期` | 多标的：`(index % 36, 1m)`，16/25/36 个不同合成标的；多周期：同一 ORBIT 按 `1m 5m 15m 30m 1H 4H D W M` 循环；标的×周期：行=标的、列=周期。数据来自 `klinegp-preview-data::matrix` 的 36 个确定性代码宇宙。 |
| 剖面 | `轻量`（默认）/ `标准` / `分析` | 轻量 = 单主图 + MA5 + 最新价线（紧凑轴 17/46 px）；标准 = 主图 + VOL（MA 默认组）；分析 = 默认四窗格 MA/VOL/MACD/RSI。三者的 `ChartConfig` 都与工作台一样：关闭 diagnostics、Overlay 工具栏、样式编辑器与图表内主题按钮。 |
| 驱动 | `同步脉冲`（默认）/ `自动平移` | 同步脉冲：每帧对每格 `push_tick` 一次（N 个 tick/帧，W1 即 16 个/帧）；自动平移：每帧把每格 viewport 左移 3 根 bar（新数据不推进，tick/s 为 0）。 |
| 开始 / 暂停 / 继续 | 主按钮 | 就绪/完成/失败 →「开始」：重建数据快照 → 预热 60 帧（丢弃）→ 采样 600 帧 → 自动停。预热或采样中 →「暂停」（保持进度，可继续）；暂停中 →「继续」（不把暂停时长计入帧间隔）。完成后按「开始」会重新从干净快照来一轮。 |
| 重置 | 次按钮 | 丢弃本轮统计，重建初始快照，回到就绪态。修改任何一个配置也会自动重置到就绪态（不会自动开始）。 |
| 导出 JSON | 次按钮 | 采样为空时只提示「暂无可导出的样本」；否则打开原生保存框，默认文件名 `klinegp-matrix-<行>x<列>-<根数>-<剖面>-<驱动>-<维度>.json`。与 SVG 导出相同，环境变量 `KLINE_MATRIX_EXPORT_PATH` 可直接写文件（自动化用；正常使用不要设置）。 |

页脚实时显示：配置摘要（`4×4 · 每格 20,000 根 · 轻量 · 多标的`）、导出成功/失败/错误提示、当前单格图表尺寸与 `@scale`、`debug/release`。当 `标准/分析` 且格数 > 4 时，页脚额外显示「重剖面 × 高密度：图例与窗格标签可能重叠（压力负载）」。

**最新价标签**：轻量档的单格价格轴只有 46 px，`14.25`、`120.47` 这类 5–6 字符标签放不进轴带。现在标签始终绘制，气泡右缘贴住价格轴右缘、向左伸入主图（宽度按保留小数尾零的预留文本估算：`14.2` 与 `14.25` 的气泡同宽，不会随 tick 闪烁）；与气泡垂直相交的价格轴刻度文本不再绘制。详见 [最新价标签修复报告](../../docs/superpowers/specs/2026-12-21-last-price-tag-fix.md)。

### HUD 与指标口径

顶部四块，全部来自真实运行数据；没开始时显示 “—”，不会用占位数字。

1. **实时节拍**：平均 FPS、状态点（就绪 / 预热中 / 采样中 / 已暂停 / 采样完成 / 失败）、进度 `预热 n/60` 或 `样本 n/600`（暂停/采样中还会显示已发生的长帧数）。
2. **帧间隔**：P50 / P95 / P99（ms）与 `长帧 > 20 ms：n 次`。
3. **图表帧工作**：P95、P50（ms）、场景/整形/绘制三段占比条及各自 P95、文本命中率，并标注 `核心阶段 Σ N 图 · 不含壳/HUD/present`。
4. **负载**：`N × 每格根数 = 总根数`、当前剖面、驱动、`tick/s`、`最慢格 P95 ms`、`轴重叠 n 帧`。

```text
采样：开始 → 重建初始快照 → 预热 60 帧（丢弃）→ 采样 600 帧 → 自动停
FPS（平均）    = 采样帧数 / Σ(interval_ms) × 1000
帧间隔         = 相邻两次 after-paint 回调（on_next_frame）的墙钟差
长帧           = 帧间隔 > 20 ms（1.2 × 1000/60；60 Hz 只是参考目标，不是读取硬件刷新率）
图表帧工作(k)  = Σ_图 (scene_build_us + scene_shape_us + paint_us)    # 独占、可加；不含壳/HUD/GPUI 布局/present/GPU
场景/整形/绘制 = 各图对应 stage 求和：Scene 构建（含指标 sync）/ 文本缓存查询与整形 / painter 调用
最慢格         = max_i p95(图 i 的 scene_build_us + scene_shape_us + paint_us)
文本命中       = Σhits / (Σhits + Σmisses)（只算采样帧的增量）
轴重叠/越界    = Σ axis_overlaps / Σ axis_overflows
tick/s         = 采样帧内成功应用的 tick 数 / 采样窗口秒数（不含预热）
分位数         = nearest-rank（排序后 [ceil(p·n) − 1]），同时报告 P50/P95/P99 与 max
```

- **为什么不是 Σ `frame_work_us`**：每个图的 `FrameStats.frame_work_us` 是从它**自己的 render 入口到自己的 paint 结束**。一帧里 16 张图先全部 render、再全部 prepaint/paint，各段时间互相重叠，相加会大于帧墙钟（实测 Σ P95 ≈ 46 ms，而帧间隔 P95 只有 16.68 ms）。所以 HUD 的“图表帧工作”用三段独占阶段之和（W1 的 P95 ≈ 2.35 ms）。`Σ frame_work_us` 与单帧单图最大跨度只保留在导出 JSON 的 `diagnostics.span_sum_us` / `diagnostics.max_chart_span_us`，**不可加、不能当 CPU 占用或与帧间隔比较**，HUD 不显示。
- 有效性：每格 `frame_index` 必须恰好 +1（说明同一帧里每格都重画了），否则该帧记 `invalid_frames`，不进统计；连续无效 > 240 帧会以“失败”停下。W1 的三次 release 运行 invalid 均为 0。
- 健康色：`interval P95 > 1.25×16.667 ms`，或 `长帧率 ≥ 1%`，或出现任意 `axis_overlaps / axis_overflows` 时 HUD 数字/状态点转为警告色；它只是显示提示，判定以 JSON 原始值为准。

### 导出 JSON

`导出 JSON` 写出 `klinegp.matrix_bench.v1`：`schema, created_unix_ms, complete, warmup_frames, warmup_frames_completed, sample_frames, sample_count, invalid_frames, definitions, config, window{chart_width, chart_height, scale_factor}, environment, health, summary, diagnostics, charts[], frames[]`。

- `summary`：`fps_mean, target_frame_ms, interval_ms{count,p50,p95,p99,max,mean}, chart_work_us, scene_build_us, scene_shape_us, paint_us, long_frames, long_frame_pct, ticks_applied, tick_rate, text_cache_hits, text_cache_misses, text_hit_rate, axis_overlap_frames, axis_overflows, slowest_chart_p95_us, slowest_chart_index`。
- `charts[i]`：`index, symbol, period, work_us{dist}`（每图独占三段之和的分布）。
- `frames[i]`：600 条原始采样 `interval_ms, chart_work_us, scene_us, shape_us, paint_us, span_sum_us, max_chart_span_us, hits, misses, axis_overlaps, axis_overflows, ticks`（不剔除离群值）。
- `definitions` 在文件内重述上述口径，`diagnostics` 是那两项不可加的跨度参考。

### 自动基准（环境变量）

适合 release 复现，不需要 driver（driver 只用于功能截图）：

```sh
cargo build --manifest-path demo/preview-desktop/Cargo.toml --release
KLINE_MATRIX_BENCH="4x4:20000:light:pulse:symbols" \
KLINE_MATRIX_BENCH_OUT="$PWD/matrix-w1.json" \
KLINE_MATRIX_BENCH_DELAY_MS=3500 \
  target/release/klinegp-preview-desktop
```

- spec：`<行>x<列>:<每格根数>:<light|standard|analysis>:<pulse|pan>:<symbols|periods|symbol_period>`（如 `1x1:20000:light:pulse:symbols`、`5x5:20000:light:pulse:symbols`、`4x4:100000:light:pan:symbols`、`3x3:20000:analysis:pulse:symbols`、`6x6:20000:light:pulse:symbols`）。启动时读取；非法 spec 打印提示并留在单图工作台。
- 设置后 `DesktopApp` 直接进矩阵，延迟到点后自动「开始」；完成 600 帧写 JSON、stderr 打印 `[matrix-bench] wrote <path>` 并退出。`KLINE_MATRIX_BENCH_OUT` 未设置时写当前目录 `klinegp-matrix-bench.json`。延迟默认 2500 ms，这里用 3500 ms 让窗口先稳定在前台。
- **必须在真实、未被遮挡的前台窗口运行**：macOS 上 GPUI 在窗口不可见（被遮挡/最小化/锁屏）时会停止 display link，采样不会推进；解锁需要你自己完成。driver 模式的帧是离屏 `simulate_next_frame` 泵的，不能拿来测 FPS。
- **driver 截图里的 FPS/毫秒是 debug 值，不是性能数据**。release 实测结果见下。

### 实测（2026-12-21，release、真实窗口）

环境：Apple M4（10 核）/ 16 GB / macOS 27.3 / arm64 / release。单格图表尺寸随网格变化（逻辑 px，@2x）：1×1 `1410×584`、2×2 `701×276.5`、3×3 `464.5×174`、4×4 `346.5×122.5`、5×5 `275.5×92`、6×6 `228.5×71.5`。整窗由 driver 会话观察到是 1440×849 逻辑 px（桌面可用高度小于请求的 1440×900）；release 基准 JSON 只记录单格尺寸。每个负载 **3 次独立运行**，每次预热 60 + 采样 600 帧；全部 **24 个运行**均 `complete=true`、`invalid_frames=0`、`health=nominal`。表中为 3 次中位。

**W1 默认负载（4×4 × 20k × 轻量 × 同步脉冲）对设计目标：**

| 指标 | 三次中位（范围） | 设计目标 | 结论 |
| --- | --- | --- | --- |
| 平均 FPS（采样窗口） | 60.00（60.000–60.001） | ≥ 58 | 达成 |
| 帧间隔 P95 | 16.678 ms（16.675–16.678） | ≤ 20 ms | 达成 |
| 长帧率（> 20 ms） | 0 %（每次 0/600） | < 1 % | 达成 |
| 图表帧工作 P95（修正口径） | 2.353 ms（2.298–2.366） | ≤ 16.7 ms | 在该口径下达成；口径窄于设计原文 |

**全部负载与网格线性度**（W2–W5 只记录、不设门槛；L2/L3 是每格 20k × 轻量 × 同步脉冲的线性度点）：

| ID | 配置 | 图数 / 总根数 | 平均 FPS | 帧间隔 P95 ms | 长帧（3 次合计 / 1800 帧） | 图表工作 P50 / P95（ms） | tick/s |
|---|---|---|---:|---:|---:|---|---:|
| W0 | 1×1 × 20k × 轻量 × 同步脉冲 | 1 / 20,000 | 60.000 | 16.687 | 0 | 0.755 / 0.887 | 60 |
| L2 | 2×2 × 20k × 轻量 × 同步脉冲 | 4 / 80,000 | 60.000 | 16.696 | 0 | 1.251 / 1.514 | 240 |
| L3 | 3×3 × 20k × 轻量 × 同步脉冲 | 9 / 180,000 | 60.000 | 16.699 | 0 | 1.746 / 1.982 | 540 |
| W1 | 4×4 × 20k × 轻量 × 同步脉冲 | 16 / 320,000 | 60.000 | 16.678 | 0 | 2.057 / 2.353 | 960 |
| W2 | 5×5 × 20k × 轻量 × 同步脉冲 | 25 / 500,000 | 60.000 | 16.678 | 0 | 2.162 / 2.449 | 1500 |
| W3 | 4×4 × 100k × 轻量 × 自动平移 | 16 / 1,600,000 | 60.000 | 16.678 | 0 | 2.223 / 2.564 | 0 |
| W4 | 3×3 × 20k × 分析 × 同步脉冲 | 9 / 180,000 | 60.000 | 16.677 | 1（r3 一帧 21.555 ms） | 3.075 / 3.497 | 540 |
| W5 | 6×6 × 20k × 轻量 × 同步脉冲 | 36 / 720,000 | 60.000 | 16.676 | 2（r3：24.140、22.266 ms） | 2.343 / 2.573 | 2160 |

- 全部 24 个运行的帧间隔 P95 在 16.676–16.699 ms；14,400 个采样帧中只有 3 个长帧（W4 r3 一帧、W5 r3 两帧，21.555–24.140 ms，占 0.021%），其余 22 个运行 0 长帧。`health` 全部 nominal。
- 分项 P95 中位（ms）：W0 scene 0.138 / shape 0.019 / paint 0.759；W1 0.209 / 0.047 / 2.130；W2 0.208 / 0.047 / 2.244；W3 0.252 / 0.109 / 2.327；W4 0.292 / 0.109 / 3.141；W5 0.227 / 0.055 / 2.317；L2 0.202 / 0.037 / 1.307；L3 0.200 / 0.041 / 1.805。轴重叠帧与轴越界在 24 个运行中全部为 0。文本命中：W0 99.944%、W1 99.571%、W2 99.424%、W3 96.115%（平移重新整形时间轴标签，最低）、W4 98.751%、W5 99.281%；W3 tick/s=0 是因为自动平移只移动 viewport、不注入 tick。
- **线性度（pulse，20k，轻量）**：N=1/4/9/16/25/36 → 总图表工作 P95 = 0.887/1.514/1.982/2.353/2.449/2.573 ms（次线性，约 2.9 倍 / 36 倍图数；因为格数增加时每格变小、总绘制面积相近）；P95/N = 886.8/378.4/220.2/147.1/98.0/71.5 µs 每格。**不能**读作“每格变便宜”。tick/s 恰为 60×N，说明每帧每格 1 个 tick 的同步负载确实施加了。
- W3（100k × 16、自动平移）仍 60 FPS，但相对 W1（20k × 16、同步脉冲）图表工作 P95 +8.9%、场景构建 P95 +20.5%、整形 P95 +130%；它同时改变了数据量与驱动两个变量，不能单独归因给平移。W4（3×3 分析）仍 60 FPS，图表工作 P95 3.497 ms，是同一网格轻量 L3（1.982 ms）的约 1.76 倍，是本轮最重的图表核心负载（约占 16.7 ms 的 21%）。W5 的 36 格仍 60 FPS（P95 2.573 ms），但界面密度只适合作极限演示。
- 这些数字只代表本机（Apple M4 / macOS 27.3 / arm64）本轮 8 个负载 × 3 次 release 运行；未覆盖的组合（6×6×100k、6×6 分析、多周期/标的×周期维度的性能等）没有数据；无 GPU/present 分项、无 RSS/功耗、无 per-PID 归因；不是跨机/跨端结论或回归门禁基线。

**无效运行与遮挡**：凡窗口不可见或被切走，GPUI 的 macOS display link 会暂停；恢复后采样会带着巨大间隔继续。本次上午 W1 的第一次自动运行因激活扰动（500 ms 间隔 + 一串 33 ms 帧、mean 55.7 FPS）判无效删除；下午补测时也出现过 95 s / 8.9 s / 17.2 s 间隔与若干次超时运行，全部判无效、删除并重跑，最终 `bench/` 只有上述 24 个有效运行。判定标准：`complete=true`、`sample_count=600`、`interval P50≈16.67 ms`、`interval max<100 ms`；W4 r3 与 W5 r3 的 3 个 21–24 ms 小长帧是真实样本，已保留并计入上表。**跑基准时请保持窗口在前台、约 15 s 内不要切窗口。** 完整报告、逐次 JSON、长帧索引与线性度见本地过程文档（`docs/superpowers/` 已被 `.gitignore` 忽略）：`docs/superpowers/specs/2026-12-21-klinegp-matrix-implementation-report.md`、`docs/superpowers/evidence/2026-12-21-matrix-implementation/`（`shots/`、`bench/w0…w5`、`bench/l2…l3`、`bench/all-workloads-summary.json`、`bench/w1-summary-median.json`）。

## 目录

```text
demo/preview-desktop/
  Cargo.toml / Cargo.lock       # 独立 workspace；gpui-kit = "=1.0.0"、klinegp、klinegp-preview-data
  src/main.rs                   # application / init / 主题 / open_window + TitleBar options
  src/app.rs                    # DesktopApp 状态、动作、播放循环、重建与导出；共享目录挂载、预置画线、自定义热键与 overlay_store 演示
  src/shell.rs                  # TitleBar（含 单图/性能矩阵 切换）/ Sidebar / 工作区标题 / 周期与回放 / h_resizable / StatusBar
  src/panels.rs                 # 盘口与最近成交、指标（含 0.4 演示控制）/设置/关于浮层
  src/indicators.rs             # IndicatorSelection、build_layout_and_indicators 与自定义指标定义 id 映射
  src/playback.rs               # PlaybackSpeed / PlaybackState
  src/matrix.rs                 # 性能矩阵：配置、多实例网格、HUD/控制条、帧时钟、JSON 报告、自动基准入口
  src/format.rs                 # 价格、百分比、计数、时区、蜡烛样式标签、导出文件名
  assets/readme-overview.jpg    # README 概览图（由 driver 截图缩放得到）
  assets/matrix-overview.jpg    # README 性能矩阵概览图（driver 就绪态截图缩至 1800×1061）
  README.md
demo/preview-data/src/matrix_metrics.rs  # 共享纯统计：FrameSample/Dist/nearest-rank/summarize/health（无 GPUI 依赖，5 项单测）
demo/preview-data/src/custom_indicator.rs # 共享 CHANNEL 自定义指标：元数据、参数校验、状态机与单测
demo/preview-data/src/step_band.rs        # 0.4 STEPBAND 自定义指标：OutputDraw::Step + Band { other } 输出与单测
demo/preview-data/src/catalog.rs          # 0.4 共享只读 IndicatorCatalog：一次构建 CHANNEL + STEPBAND，跨 View 共享
demo/preview-data/              # 共享合成行情 crate（独立 workspace；含矩阵 36 标的序列/tick feed、纯统计与自定义指标定义）
demo/preview-web/               # 既有 GPUI Web 预览，改为依赖 klinegp-preview-data
```

`src/app.rs` 是唯一可变状态所有者；`shell.rs`/`panels.rs` 是渲染方法，读取 `&DesktopApp` 并通过 `cx.listener` 派发动作。`matrix.rs` 是第二个屏幕的独立视图实体（含自己的帧时钟与导出）；统计口径由共享 crate `klinegp-preview-data::matrix_metrics` 提供。`indicators.rs`/`playback.rs`/`format.rs` 为纯逻辑并有单测。壳色使用 gpui-kit `cx.theme()` 语义色；行情涨跌及盘口使用市场配色；图表主题由 `KLineChartView::set_theme` 控制。`app.rs` 的 `new_workbench_chart` 是单图工作台唯一创建入口（挂载共享目录、按选择创建 CHANNEL/STEPBAND、安装自定义热键与事件订阅并预置 0.4 演示画线），矩阵不使用它；`preview-data::custom_indicator` 与 `preview-data::step_band` 提供共享定义、输出、状态机与单测。

## 验证

```sh
# 单测（共享数据 16 项：含 CHANNEL 2 项、STEPBAND 2 项、共享目录 1 项、矩阵统计 5 项与 36 标的序列/tick feed；桌面 17 项：含 CHANNEL/STEPBAND 选择与映射、矩阵配置 4 项、pane_ratios 与 4→5 副图比例更新、0.4 样式循环/热键路由/v1→v2 升级/指标快照导出形状 4 项与大数格式断言）
cargo test --manifest-path demo/preview-data/Cargo.toml
cargo test --manifest-path demo/preview-desktop/Cargo.toml --locked

# 格式与编译
cargo fmt --manifest-path demo/preview-desktop/Cargo.toml -- --check
cargo build --manifest-path demo/preview-desktop/Cargo.toml --locked
cargo build --manifest-path demo/preview-desktop/Cargo.toml --features driver

# 既有 Web 预览在抽出共享 crate 后仍可编译（需 wasm 目标）
cargo check --manifest-path demo/preview-web/Cargo.toml --target wasm32-unknown-unknown
```

**2026-12-22 本地验证（CHANNEL 预览接入）**：`cargo test --manifest-path demo/preview-data/Cargo.toml` 13 项与 `cargo test --manifest-path demo/preview-desktop/Cargo.toml` 10 项通过；桌面 `cargo check`、Web 的 `cargo check --target wasm32-unknown-unknown`、三个 preview workspace 的 `cargo fmt --all -- --check` 和 `git diff --check` 通过。driver 实测默认图例 `CHANNEL(20) UPPER LOWER MID`、指标浮层取消/重新勾选 CHANNEL、参数 20→30 生效；`cargo clippy` 仍报告本文件无关代码上的既有 warning，本轮没有清理。Web 未做浏览器点击实测（本机没有 Trunk / wasm-bindgen CLI）。

**2026-12-28 本地验证（0.3 运行时指标 / 交互开关 / SymbolMeta）**：同步刷新 `demo/preview-desktop/Cargo.lock`（path crate 版本更新为 0.3.0，并为 `klinegp-gpui` 补上 `async-channel` 依赖）后，`cargo test --manifest-path demo/preview-desktop/Cargo.toml --locked` 13 项通过（新增 `pane_ratios_matches_the_layout_formula`、`indicator_key_mapping_matches_the_layout` 与 `fifth_sub_pane_skips_panes_already_at_the_target_ratio`），`cargo check --locked` 与 `cargo fmt --all -- --check` 通过。`cargo clippy --locked --all-targets -- -D warnings` 仍因既有 lint（`field_reassign_with_default`、`manual_is_multiple_of`、`too_many_arguments`、`redundant_closure`、测试中的 `bool_comparison`）失败，新增代码未引入新的 warning。未做真实窗口目检/点击验证：运行时指标切换、交互开关与失败回退仅通过编译与单测覆盖。

**2026-12-29 本地验证（0.4 Demo 适配：共享目录 / STEPBAND / 逐输出样式 / 样式面板 v2 / 热键 / 批量删除 / overlay_store v2）**：`cargo test --manifest-path demo/preview-data/Cargo.toml` 16 项通过（新增 `step_band` 2 项与 `catalog` 1 项）；`cargo test --locked --manifest-path demo/preview-desktop/Cargo.toml` 16 项通过（新增 `next_output_style_cycles_default_accent_alternate`、`demo_hotkeys_route_custom_actions`、`legacy_v1_overlays_fixture_upgrades_to_v2`，并更新指标选择/映射断言）；`cargo check --locked` 与 `cargo fmt --all -- --check` 通过；`cargo clippy --locked --all-targets` 零警告。未做真实窗口目检/点击验证：目录创建与参数弹窗、STEPBAND 渲染与隐藏 `other` 降级、逐输出样式与图例联动、预置画线与样式面板 v2、hex 应用、批量清理、保存/加载与 v1 升级、自定义热键均只通过编译与单测覆盖，待后续 driver 会话补充截图验证。

**2026-12-29 本地验证（0.4 Demo 适配收尾：P1-1 大数格式宿主展示 / P1-2 指标快照导出）**：`cargo test --locked --manifest-path demo/preview-desktop/Cargo.toml` 17 项通过（新增 `indicator_snapshot_export_json_shape`；`formats_counts_prices_and_timezones` 补 `format_big_number` 断言：`123_456_789 → 123.46M / 1.23亿`、`999_999.6 → 1.00M`、`999 → 999.00` 与两种语言默认风格）。`cargo fmt --all -- --check` 通过。driver 真实窗口实测（窗口参数 1440×900，截图为 2880×1702，即 1440×851 逻辑像素）：大数格式默认中文 `万/亿/万亿`（状态栏 `K 线 2.00万 根`、盘口累计 `1873.00`），设置面板切到 `K/M/B/T` 后状态栏 `20.00K`、盘口累计 `1.87K`，再切回中文恢复，只改宿主文本；指标浮层 `导出指标快照` 写出 9 个指标（含 `demo.step-band` 自定义定义与 style 覆盖），隐藏 UPPER 后导出 outputs 为 `visible:false/true`。同轮真实窗口还验证了 0.4 交互（见下）。证据：`docs/superpowers/evidence/2026-12-29-0.4-demo-adaptation/`（`snapshots.json`、`snapshots-hidden.json`、`overlays.json`、`overlays-after-clear.json`、`shots/` 与 `driver-*.txt/.out`；gitignored）。

### gpui-kit 官方 driver（本地自动化验证）

`driver` feature 只用于本地调试（默认关闭，不进入正式构建）：

```sh
cd demo/preview-desktop
cargo build --features driver
printf 'wait 200\nscreenshot /tmp/klinegp.png\nquit\n' > /tmp/driver-script.txt
GPUI_KIT_DRIVER=stdin GPUI_KIT_DRIVER_SIZE=1440x900 \
  "$CARGO_TARGET_DIR/debug/klinegp-preview-desktop" < /tmp/driver-script.txt
```

driver 从 stdin 读 JSONL 命令、向 stdout 写 JSONL 结果；支持 `windows`、`find`、`click id:…` / `click label:…`、`drag x y to x y`、`wait ms`、`screenshot path`、`quit` 等。带空格的 label 需要给整个 selector 加引号（`click "label:5 档"`）。截图是 2x：1440×849 逻辑窗口得到 2880×1698 像素。本轮所有界面验证都用 gpui-kit 官方 driver 完成（未使用 CUA）；driver 截图不包含 macOS 原生交通灯。`KLINE_DESKTOP_EXPORT_PATH` 配合 `click id:header-export` 可无对话框验证导出成功/失败路径。

已验证场景：默认界面、最小窗口、15m/ALPHA 切换、指标 EMA/BOLL 与取消 MACD、浅色主题、English、UTC+8、Percent 轴、全空心、5 档、隐藏/恢复盘口、重置设置、1×/16× 播放、暂停、重置、侧栏折叠、盘口拖拽、About、导出成功/失败，以及“播放中导出不打断回放”；CHANNEL 默认显示、指标浮层取消/重新勾选，以及参数 20→30 后图例变为 `CHANNEL(30)`。

0.4（2026-12-29 driver 补充）：hex 输入 `#00E676` 后画线变绿、样式面板 v2 的 Solid/Dashed/Dotted 与 1.5/3/6 px 切换、预置自定义/虚线画线与锁定线、`保存画线` 写 v2 与 `加载 v1 示例` 后再保存升级 v2（`palette 0/3`、`solid/dashed`）、图例隐藏 STEPBAND `UPPER` 后带状填充降级为只剩 `BAND` 下轨并恢复、`b` 热键在 STEPBAND UPPER 上循环强调黄 2.5px/粗青 4px（notice 输出 `color`/`width`）、`Ctrl+L` 清除未锁定画线（未锁定琥珀色像素 7478→0，保存 JSON 仅剩 `locked:true` 的 `HorizontalLine`）、指标快照导出与大数格式切换均已在真实窗口截图验证。注意：`Ctrl+L` 走 `OverlayFilter { locked: Some(false) }`，锁定对象不匹配因此 notice 的 `skipped_locked=0`（锁定线保留由保存 JSON 证明）；图表与样式面板是自定义 Element，driver `find` 不可见，本轮用源码常量换算坐标点击。会话脚本与截图同在 `docs/superpowers/evidence/2026-12-29-0.4-demo-adaptation/`。

性能矩阵同样用 driver 验证（debug、离屏真实窗口；**其 FPS/耗时不作性能证据**）：切到矩阵；2×2/3×3/4×4/5×5/6×6；行/列 `−`/`+` 自定义（5×4、5×3）；数据/格 2,000 与 100,000（2×2×100k=400,000 根）；多周期与标的×周期；轻量/标准/分析；自动平移/同步脉冲；开始→暂停→继续；重置；浅/深主题；导出 JSON 成功（`KLINE_MATRIX_EXPORT_PATH`）；切回单图。关键按钮/页签的 `id:` 或 `label:`：`view-matrix`、`view-workbench`、`matrix-run`、`matrix-reset`、`matrix-export`、`matrix-rows-inc/dec`、`matrix-cols-inc/dec`，tab label 如 `5×5`、`100,000`、`多周期`、`分析`、`自动平移`。截图与 driver 会话记录位于 gitignored 的 `docs/superpowers/evidence/2026-12-21-matrix-implementation/`（`shots/`、`driver-session*.txt|out`）。

## 已知边界

- 本轮只在 **macOS arm64 + Rust 1.101.0** 上编译和运行；Linux/Windows、打包签名与应用分发不在范围。窗口标题与布局未持久化，重启回到默认。
- 行情、设置、指标、回放等状态只保存在内存；只有 `保存画线` / `加载画线` 与 `导出指标快照` 会读写本地 JSON 文件（画线走 `KLINE_OVERLAY_PATH` 或当前目录 `klinegp-overlays-demo.json`，快照走 `KLINE_SNAPSHOT_EXPORT_PATH` 或当前目录 `klinegp-indicator-snapshots-demo.json`），分别用于演示 `overlay_store` v2 与只读 `indicator_snapshots()` 捕获。不接真实行情、账户、交易、新闻、搜索或服务器。订单簿与最近成交是确定性合成结果，不是撮合输出；最近成交方向不是主动买卖统计。时区是固定 UTC 偏移，不含夏令时/IANA 时区。
- 导出只有图表 Scene 的 SVG（库当前能力），没有 PNG/JPEG；不追求与屏幕逐像素一致；不包含壳/盘口。保存对话框的“取消”路径没有自动化断言，只验证了默认走 `prompt_for_new_path` 的代码路径及环境变量覆盖路径。
- 侧栏折叠后只余图标；图标按钮是否有可见 tooltip/键盘焦点未做系统化的键盘遍历验证。图表内部交互沿用库的既有行为与快捷键。
- 最小窗口 1120×720 下已验证无溢出；更小窗口被系统约束拒绝。driver 会话窗口高 849（受桌面高度限制），不据此声称 900 高度下做了验证；同一布局下 849 与 720 都通过。
- 默认界面下 `Percent` 价格轴在窗口内仅见一个 `2%` 刻度，这是 KLineGP 现有轴标签行为，不是宿主布局丢失；未改图表库。
- 指标图例文字与图线在部分截图里看起来重叠，是 KLineGP 现有图例绘制行为；本轮没有修改库。
- 未做真实用户手感的系统化可访问性审计（VoiceOver、全键盘遍历）；gpui-kit driver 的 `find` 已用于确认按钮无障碍标签存在（如“暂停”“播放 Tick”）。
- **性能矩阵的实测覆盖**：W0–W5 与 2×2/3×3 线性度各 3 次（见上）；其余组合（6×6×100k、6×6 分析、多周期/标的×周期维度的性能等）未测，不声称其表现。性能数字只适用于本机这次 release 运行，不含 GPU/present 分项、RSS 或功耗；矩阵没有库层基准可互推。
- 矩阵 HUD 没有迷你 sparkline；矩阵内标签固定中文；`标准/分析` 剖面在 4×4 及以上因单格太矮而不可读（图例、参数按钮与窗格数值标签重叠；`axis_overlaps/axis_overflows` 不统计这种重叠），仅适合低密度或压力测试；6×6 轻量剖面单格 228×71 也很拥挤，仅极限演示。
- 矩阵在窗口被遮挡、最小化或锁屏时不会推进（GPUI macOS 停 display link）；HUD 会停在原处而不报错。要实测请保持窗口在前台可见。矩阵的保存对话框取消路径未自动化；只验证了 `KLINE_MATRIX_EXPORT_PATH` 直写成功与无样本时的提示。
- 基准 JSON 的 `window` 记录单格图表尺寸（W1: 346.5×122.5 @2x），没有记录整窗 bounds；driver 会话整窗 1440×849 受桌面可用高度限制。
