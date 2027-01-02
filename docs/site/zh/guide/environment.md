---
title: 环境与平台
description: 工具链与 GPUI 版本要求、已验证平台、feature 开关、Web 预览浏览器要求与构建工具。
---

# 环境与平台

本页汇总使用与构建 KLineGP 的环境要求：固定的 Rust 与 GPUI 版本、实际验证过的平台、可选 feature 开关、Web 预览的浏览器要求，以及文档站与预览所用的构建工具。

## 工具链与依赖版本

- Rust `1.101.0` 由 `rust-toolchain.toml` 固定，使用 edition 2024，并包含 rustfmt 与 clippy 组件。
- GPUI 精确固定：`gpui = "=0.3.0"`。直接依赖图表库的宿主必须使用同一 GPUI 版本。
- 原生窗口宿主还需要把 `gpui_platform` 固定到 `=0.3.0`，并使用与仓库示例相同的 feature 集：`default-features = false`，features 为 `["font-kit", "wayland", "runtime_shaders", "x11", "multithreaded"]`。
- CI 依赖守卫要求 `klinegp-core` 的依赖树不含 gpui、只允许单一 `gpui 0.3.0`，且禁止重复的 gpui 版本。

## 依赖

依赖门面并打开原生窗口的宿主，其依赖块如下：

```toml
[dependencies]
klinegp = "0.10.0"
gpui = "=0.3.0"
gpui_platform = { version = "=0.3.0", default-features = false, features = ["font-kit", "wayland", "runtime_shaders", "x11", "multithreaded"] }
```

只需要数据、指标与场景构建的宿主可以只依赖 `klinegp-core`，不需要 GPUI，也不需要原生窗口宿主。

## 平台与桌面会话

- 发布检查与 crates.io 发布在 Linux x86_64（`ubuntu-latest`）上运行，执行与主 CI 门禁相同的格式、clippy、workspace 测试、GPUI headless 测试、依赖守卫与文档检查；真实窗口验证与性能基线仍仅在 macOS arm64 上进行。
- 主 CI 门禁（`fmt-clippy-tests-deps`）运行在 Linux x86_64（`ubuntu-latest`）上：`cargo fmt --all -- --check`、workspace 与启用 `gpui-test-support` 的 `klinegp-gpui` clippy、`cargo test --workspace --all-targets`、GPUI `gpui-test-support` headless 测试目标、依赖守卫与发布脚本单元测试。
- CI 另含 Linux x86_64（`ubuntu-latest`）与 Windows x86_64（`windows-latest`）跨平台矩阵：`cargo check --workspace --all-targets`、`cargo test -p klinegp-core --all-targets`，以及 `cargo test -p klinegp-gpui --features gpui-test-support` headless 测试（与主门禁相同的 GPUI headless 测试目标集）。
- Linux runner 安装 GPUI 构建依赖 `build-essential`、`pkg-config`、`libfontconfig-dev`、`libwayland-dev`、`libxkbcommon-dev`、`libxcb1-dev`、`libxkbcommon-x11-dev`、`libx11-xcb-dev`、`libxcb-randr0-dev`、`libxcb-xfixes0-dev`、`libvulkan1` 与 `mesa-vulkan-drivers`；Windows runner 使用预装的 MSVC C++ 工具与 Windows SDK。
- 真实窗口与性能门禁不在 Linux/Windows 运行。
- 真实窗口示例与 P8/P10 性能门禁需要已登录且未锁屏的桌面会话。
- 托管 CI runner 上的数值不能与固定机器基线直接比较。

## Feature 开关

| Feature | 作用 | 默认状态 |
|---|---|---|
| `gpui-test-support` | 仅测试用：通过 `gpui/test-support` 启用 GPUI `TestAppContext` 支持。 | 关闭；不进入生产依赖树。 |
| `p17-present-probe` | 可选 P17A present/vsync 帧间隔诊断探针；启用 `gpui/profiler`。 | 关闭；P7/P8/P10 门禁不启用，不改变生产或门禁输出。 |

## Web 预览环境

- Web 预览是面向 `wasm32-unknown-unknown` 的静态 GPUI Web 构建。
- 面向支持 `WebGPU` 或 `WebGL2` 的桌面浏览器。
- 全部行情都是确定性合成数据；预览不需要后端，也不需要 API Key。
- 首屏只显示海报，点击启动后才按需加载预览脚本与 WASM。
- 嵌入模式 `?embed=1&lang=en|zh` 隐藏原顶栏，并固定 `1280×596` 逻辑视口。
- 低于 960px 或粗指针时，文档中心首页终端与内嵌预览切换为触控布局；完整 Demo 本身没有触控布局，位于 `/preview-web/`。

## 构建工具

- 文档站仅在构建期使用 `Node 22` 与 `VitePress 1.6.4`。仓库根目录没有 `package.json` 与 `node_modules`，Node 不进入运行时或 Cargo 依赖图。
- 构建 Web 预览需要 `wasm32-unknown-unknown` 目标、`Trunk 0.22.2` 与 `wasm-bindgen-cli 0.2.130`，并与 `Cargo.lock` 对齐。
- 桌面预览是独立 Cargo workspace，用 `cargo run --manifest-path demo/preview-desktop/Cargo.toml` 启动。

## 性能基线环境

回归门禁使用固定 `macOS arm64` 基线机器（`Apple M4`）与 `15%` P95 规则：当当前 P95 超过基线 P95 乘以 1.15 时门禁阻断。完整口径见[性能](performance.md)与仓库中的 `docs/benchmark.md`。

## 限制

- 发布检查在 Linux x86_64（`ubuntu-latest`）上运行；真实窗口与性能验证仍仅限 `macOS arm64`，Linux/Windows CI 不代表真实窗口或性能验证。
- Web 预览面向桌面浏览器，不承诺移动端或触控 SLA。
- WASM 首次加载体积较大，慢网下可能需要明显等待。

## 相关链接

- [快速开始](getting-started.md) — 安装 crate 并构建第一个窗口。
- [性能](performance.md) — 负载、15% P95 规则与门禁命令。
- [Web Demo](web-demo.md) — 浏览器预览与嵌入模式。
- [本地开发与贡献](local-development.md) — 本地校验、预览构建与文档站命令。
- [版本与兼容](migration.md) — 版本历史与兼容性说明。
