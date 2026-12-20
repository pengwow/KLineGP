# KLineGP Preview Web

`demo/preview-web/` 是 KLineGP 的静态 Web 预览站：同一套 `klinegp-core` + `klinegp-gpui` Rust 代码通过 **GPUI Web（`wasm32-unknown-unknown`）** 在浏览器中绘制四窗格 K 线图表。页面只使用 Rust 生成的确定性合成行情，不连接行情服务、不需要后端、不包含 API Key。

在线预览：[https://pengwow.github.io/KLineGP/](https://pengwow.github.io/KLineGP/)，由 GitHub Actions 部署到 GitHub Pages。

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
  src/preview.rs            # PreviewApp：顶栏 + KLineChartView 实体；画线工具栏/主题开关
  src/data.rs               # SplitMix64 合成 20,000 根 1m bar
  assets/fonts/             # IBM Plex Sans Regular/Bold + OFL.txt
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
- 图表：`ChartConfig::default()` 四窗格分析布局（主图 + VOL + MACD + RSI），`Locale::EnUs`，启用分组 Overlay 工具栏、样式编辑面板与主题切换按钮；20,000 根合成 1 分钟 bar。
- 顶栏为预览宿主信息（KLineGP Preview / Synthetic data · GPUI Web (WASM)）与右侧的 English / 中文 分段语言切换（选中态为蓝底白字），不参与图表交互；默认英语，切换后图表工具栏、图例、菜单、指标弹窗随 `KLineChartView::set_locale` 立即翻译，并同步 `<html lang>` 与页面标题。语言不持久化，刷新回到英语。
- 调试参数：`?backend=webgl` 强制 WebGL2、`?backend=webgpu` 强制 WebGPU；不传时使用 GPUI 的 Auto（WebGPU 优先，失败回退 WebGL2）。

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
- 浏览器端交互与性能记录见[实施与验证记录](../../docs/superpowers/specs/2026-12-20-klinegp-preview-web-report.md)；native 测试/性能结论不能直接等同于 Web 结果。
