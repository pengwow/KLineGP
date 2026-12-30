# KLineGP

[English](README.md) | [简体中文](README.zh-CN.md)

KLineGP 是高性能的 Rust 原生金融图表库，提供 GPUI 桌面与终端 TUI 两套渲染端。`klinegp-core` 负责数据、坐标、指标、画线与场景构建等纯计算；`klinegp-gpui` 基于 GPUI 0.3 提供离屏准备、绘制、文本缓存与输入适配；`klinegp` 是统一门面，并提供带版本号的 Overlay JSON 持久化；`klinegp-tui` 将同一套 core 场景栅格化到终端，其可选的 `app` feature 提供平台无关的终端状态与输入，供原生 `klinegp-cli` 命令和浏览器演示共用。

这个库用于嵌入宿主应用：窗口或终端由宿主创建，行情通过 `Series`、`DataLoader` 与 `Tick` 注入。仓库内的 Web、桌面与终端预览使用确定性合成数据渲染同一套 Rust 图表语义；它们都不连接行情源，也不包含完整交易终端。

当前发布版本为 `0.5.0`，以 Apache-2.0 许可发布。

**文档中心（站点根路径）：** [中文文档](https://pengwow.github.io/KLineGP/zh/) · [English docs](https://pengwow.github.io/KLineGP/)

**完整 Web Demo：** [打开完整 Demo](https://pengwow.github.io/KLineGP/preview-web/)

## Web 预览

![KLineGP Web 预览：KLINE-DEMO 1m 在 1× Tick 模拟播放中，蓝色最新价虚线位于 68.85，右侧是动态盘口与最近成交](demo/preview-web/assets/readme-overview.jpg)

<p align="center"><sub>Web 预览：KLINE-DEMO · 1m · 1× Tick 模拟播放（Ticks 6、Bars 20,001、Last 68.85）。图中的图表、盘口与最近成交均为确定性合成数据；截图为 CHANNEL 自定义指标接入前。</sub></p>

Web 预览是基于 GPUI Web/WebAssembly 的静态构建，面向支持 WebGPU 或 WebGL2 的桌面浏览器。它演示离线的确定性 Tick 播放、最新价虚线、带最近成交的动态盘口，以及浏览器内运行的回调节拍与图表 CPU 观测矩阵。源码、构建步骤与内嵌协议：[demo/preview-web/README.md](demo/preview-web/README.md)。

## 主要特性

- **图表：** 四窗格分析或单窗格布局、六种主图形态、27 个内置指标、编译期 Rust 自定义指标，以及 18 个内置 Overlay（支持创建、编辑、锁定、显隐与样式）。
- **事件标记：** 主价格窗格上只读、由宿主拥有的标记层——`ChartMarker` 气泡支持 bar/point 锚点、悬停与固定详情卡片，以及独立的 `MarkersChanged` / `MarkerInteractionChanged` 图表事件。不属于 `Overlay` 或 `overlay_store`；行为与限制见能力指南。
- **宿主集成：** 多条独立 Y 轴、中英文界面、深/浅主题、可注入的刻度与 tooltip 格式化器、图表事件、快捷键，以及已求解场景的 SVG 导出。
- **数据与规模：** 已收盘与正在形成的 bar、经 `DataLoader` 的异步历史加载、经 `push_tick` 的 tick 合并、四档 LOD 与 64-bar 块摘要，支撑大序列。
- **终端图表（首期）：** `klinegp-tui` 把共享的 core 场景映射到 `ratatui-core` 缓冲，支持 truecolor/256/16/mono、CJK 宽度文本与 mono 形状冗余；`klinegp-cli` 提供两窗格图表、合成/CSV 输入、键盘平移/缩放/跟随/重置与 `--once`/`--ansi` 快照。浏览器演示还提供合成 Tick 播放（播放/暂停、1×/4×/16×）、主题与周期控制。鼠标、Overlay、Marker、弹窗与实时数据尚未包含。
- **持久化：** 带版本号的 `overlay_store` JSON，拒绝未知版本与重复 id。

## 安装

从 [crates.io](https://crates.io/crates/klinegp) 安装库（`0.5.0`）：

```sh
cargo add klinegp
```

也可以直接写入 `Cargo.toml`；使用 GPUI 渲染的宿主需使用与 `klinegp-gpui` 一致的 `gpui` 版本：

```toml
[dependencies]
klinegp = "0.5.0"
gpui = "=0.3.0"
```

只使用数据、指标或场景构建而不使用 GPUI 时，可只依赖 `klinegp-core = "0.5.0"`：

```sh
cargo add klinegp-core
```

只使用终端渲染而不使用 GPUI 时，可依赖 `klinegp-tui = "0.5.0"`。默认构建是纯 `ratatui-core` 栅格化库；启用 `app` 可额外获得平台无关的终端状态、键盘动作与合成 Tick 播放：

```sh
cargo add klinegp-tui
```

```toml
[dependencies]
klinegp-tui = { version = "0.5.0", features = ["app"] }
```

API 文档：[docs.rs/klinegp](https://docs.rs/klinegp) / [docs.rs/klinegp-core](https://docs.rs/klinegp-core) / [docs.rs/klinegp-tui](https://docs.rs/klinegp-tui)。[rust-toolchain.toml](rust-toolchain.toml) 固定 Rust `1.100.0`（edition 2024，含 rustfmt 与 clippy）。

### 终端命令行（CLI）

`klinegp-cli` 尚未发布到 crates.io（`publish = false`）。可从仓库安装 `klinegp` 二进制：

```sh
cargo install --git https://github.com/pengwow/KLineGP.git --locked klinegp-cli
```

或在本地检出中从源码安装：

```sh
cargo install --path crates/klinegp-cli --locked
```

Cargo 会把 `klinegp` 二进制安装到其 bin 目录（`$CARGO_HOME/bin`，默认 `~/.cargo/bin`）。

## 终端图表

`klinegp-tui` 是共享 core 场景的 `ratatui-core` 栅格化库；可选的 `app` feature 提供平台无关的终端应用状态、输入与确定性数据，`klinegp-cli` 再补上原生 crossterm 循环，安装的二进制名为 `klinegp`。首期范围：CSV 与确定性合成数据、主图 + 成交量两窗格、MA(20)/MA(60)/VOL、键盘平移/缩放/跟随/重置，以及 `--once`/`--ansi` 单帧输出。同一套状态与渲染器也通过 WASM 运行在[浏览器 TUI 演示](demo/preview-tui-web/README.md)中，并额外提供合成 Tick 播放（播放/暂停、1×/4×/16×）、深/浅主题与九周期切换。鼠标、Overlay、Marker、弹窗、运行时换标的与实时数据尚未包含。

```sh
cargo run -p klinegp-cli --release -- --once --stats --cols 110 --rows 34
cargo run -p klinegp-cli --release -- --csv crates/klinegp-cli/examples/sample.csv --once
cargo run -p klinegp-cli --release --
```

详见 [klinegp-cli/README.md](crates/klinegp-cli/README.md) 与 [klinegp-tui/README.md](crates/klinegp-tui/README.md)。可交互的[浏览器 TUI 演示](demo/preview-tui-web/README.md) 用 WebAssembly 运行同一套应用；文档首页小电视可在 GPUI 与 TUI 预览之间切换。

## 文档

- **文档中心：** [中文](https://pengwow.github.io/KLineGP/zh/) · [English](https://pengwow.github.io/KLineGP/)
- **指南：** [快速开始](https://pengwow.github.io/KLineGP/zh/guide/getting-started.html) · [嵌入](https://pengwow.github.io/KLineGP/zh/guide/embedding.html) · [能力](https://pengwow.github.io/KLineGP/zh/guide/capabilities.html) · [性能](https://pengwow.github.io/KLineGP/zh/guide/performance.html) · [Web 演示](https://pengwow.github.io/KLineGP/zh/guide/web-demo.html)
- **预览：** [完整 Web Demo](https://pengwow.github.io/KLineGP/preview-web/) · [Web 预览指南](demo/preview-web/README.md) · [桌面预览指南](demo/preview-desktop/README.md)
- **项目记录：** [CHANGELOG.md](CHANGELOG.md) · [性能基准说明](docs/benchmark.md) · [发布指南](docs/releasing.md) · [LICENSE](LICENSE)

## 开发检查

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --all-targets
cargo test -p klinegp-gpui --features gpui-test-support --tests
# 文档中心单元检查（Node 22）；首次先运行：npm --prefix docs/site ci
npm --prefix docs/site run test:unit
```

## 许可证

Apache License 2.0，详见 [LICENSE](LICENSE)。
