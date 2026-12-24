---
title: 快速开始
description: 安装 KLineGP 0.1.0，匹配固定的 Rust 与 GPUI 版本，并运行首批示例。
---

# 快速开始

KLineGP 是面向 GPUI 桌面应用的 Rust 原生 K 线图表引擎。它是一个嵌入宿主应用的库：窗口、数据和布局由宿主负责，KLineGP 提供图表视图、指标、画线工具与场景构建。

工作区包含三个 crate：

- `klinegp`：统一门面，重导出 core 与 GPUI 适配层，并提供带版本号的 Overlay JSON 持久化。
- `klinegp-core`：纯计算内核，负责数据、坐标、指标、画线工具与场景构建；不依赖 GPUI，可单独用于数据、指标或场景工作。
- `klinegp-gpui`：GPUI 0.3 适配层，负责离屏准备、绘制、文本缓存与输入适配。

## 环境要求

- **Rust 1.100.0**：仓库通过 [`rust-toolchain.toml`](https://github.com/pengwow/KLineGP/blob/main/rust-toolchain.toml) 固定工具链，使用 edition 2024，并包含 rustfmt 与 clippy。
- **GPUI 恰好为 0.3.0**：直接依赖图表库的宿主必须使用与 `klinegp-gpui` 一致的 `gpui 0.3.0`，以 `gpui = "=0.3.0"` 固定版本。
- **可用的桌面会话**：真实窗口示例需要可用的桌面会话。

## 安装

KLineGP `0.1.0` 以 Apache-2.0 许可证发布在 [crates.io](https://crates.io/crates/klinegp)。在宿主的 `Cargo.toml` 中加入门面与匹配的 GPUI 依赖：

```toml
[dependencies]
klinegp = "0.1.0"
gpui = "=0.3.0"
```

只使用数据、指标与场景构建而不使用 GPUI 时，可只依赖 `klinegp-core`：

```toml
[dependencies]
klinegp-core = "0.1.0"
```

API 文档：[docs.rs/klinegp](https://docs.rs/klinegp) 与 [docs.rs/klinegp-core](https://docs.rs/klinegp-core)。版本历史见 [CHANGELOG.md](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md)。

## 构建与测试

在仓库根目录执行：

```sh
# Compile checks and full tests
cargo check --workspace
cargo test --workspace --all-targets

# Full test suite with GPUI test support
cargo test -p klinegp-gpui --features gpui-test-support --tests

# Run a real-window example
cargo run --release -p klinegp-gpui --example basic_candles
```

## 示例

可运行示例位于 `crates/klinegp-gpui/examples/`。统一使用 `cargo run --release -p klinegp-gpui --example <name>` 启动；上一节运行的就是 `basic_candles`。

- [`basic_candles`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs)：真实窗口示例入口，同时提供 `--crosshair-demo`、`--p6-demo --showcase`、`--zoom-check` 与 `--frame-bench` 等命令行模式。
- [`loader_demo`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/loader_demo.rs)：历史数据加载与自动翻页。
- [`realtime_feed`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/realtime_feed.rs)：实时 tick。
- [`p6_overlay_demo`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p6_overlay_demo.rs)：Overlay 画线与编辑。
- [`custom_indicator`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs)：最小的可运行编译期 Rust 自定义指标示例。

## 下一步

- [嵌入](embedding.md)：在 GPUI 宿主中挂载 `KLineChartView`，选择布局，注入数据，并接入事件与 Overlay 持久化。
- [能力](capabilities.md)：数据加载、图表形态、指标、画线、坐标轴、事件与当前边界。
- [Web 演示](web-demo.md)：浏览器预览及本地运行方式。
- <a href="../../preview-web/" target="_blank" rel="noopener">完整 Web Demo</a>：带 GPUI 顶栏与完整控件的完整预览。
