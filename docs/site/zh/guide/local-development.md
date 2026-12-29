---
title: 本地开发与贡献
description: 仓库结构、本地校验命令、预览构建、性能门禁、文档站工作流与提交约定。
---

# 本地开发与贡献

本页说明如何在仓库中工作：crate 与 demo 的目录结构、与 CI 一致的本地校验命令、文档站工作流、预览构建、性能门禁运行方式，以及变更使用的提交约定。

## 仓库结构

| 路径 | 作用 |
|---|---|
| `crates/klinegp-core` | 纯计算内核；不得依赖 GPUI。 |
| `crates/klinegp-gpui` | GPUI 0.3 适配层：`KLineChartView`、自定义 Element、painter、文本缓存与输入。 |
| `crates/klinegp` | 统一门面以及 `overlay_store`。 |
| `demo/preview-web` | 独立 Cargo workspace 中的静态 GPUI Web 预览。 |
| `demo/preview-tui-web` | 独立 Cargo workspace 中的浏览器 TUI 预览，由 `klinegp-tui`（启用 `app` feature）编译到 WebAssembly。 |
| `demo/preview-desktop` | 独立 Cargo workspace 中的桌面预览。 |
| `demo/preview-data` | 两个预览共用的确定性合成行情与 `CHANNEL` 指标。 |
| `docs/site` | VitePress 文档中心；独立 npm 子项目，仓库根目录没有 npm 文件。 |
| `scripts` | `bench_gate.sh`、`frame_gate.sh`、`fullview_gate.sh`、`bump_version.py`、`publish_crates.sh` 与 `p17b_workloads.sh`。 |
| `.github/workflows` | CI、Pages 与发布工作流。 |

## 本地校验

提交变更前在仓库根目录运行：

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p klinegp-gpui --features gpui-test-support --all-targets -- -D warnings
cargo test --workspace --all-targets
cargo test -p klinegp-gpui --features gpui-test-support --tests
cargo run --release -p klinegp-gpui --example basic_candles
```

前四条命令对应 CI 任务；带 feature 的测试覆盖需要 `gpui-test-support` 的 GPUI 测试；最后一条打开真实窗口的 `basic_candles` 示例。

## 测试与约束

- `klinegp-core` 必须与 GPUI 解耦，由 CI 依赖守卫强制检查；只允许单一 `gpui 0.3.0`，禁止重复版本；`gpui-test-support` 仅用于测试。
- 文档站检查包含单测（含 `docs-content.test.mjs` 的 i18n 与内容守卫）、站点检查（`check:site`）与浏览器测试（`test:browser`，Playwright，需要本机 Chrome）；它们是并列的 npm 脚本。
- 浏览器测试使用合并后的 `_site` 产物；`assemble` 合并文档构建结果与 `demo/preview-web/dist`、`demo/preview-tui-web/dist`。
- 两条 `cargo clippy` 命令带 `-D warnings`；`cargo fmt --all -- --check` 是格式检查，`cargo test` 未拒绝 warning。发布工作流会再次运行相同步骤。

## 文档站

`docs/site` 处的文档站是独立 npm 子项目，使用 `Node 22` 与 `VitePress 1.6.4` 构建。先安装锁定依赖（在 `docs/site` 中执行 `npm ci`），然后在仓库根目录使用以下命令：

```sh
npm --prefix docs/site ci
npm --prefix docs/site run docs:dev
npm --prefix docs/site run docs:build
npm --prefix docs/site run test:unit
npm --prefix docs/site run test:browser
npm --prefix docs/site run assemble
npm --prefix docs/site run check:site
```

向文档站新增页面的流程：

1. 在 `docs/site/docs-map.mjs` 的 `SECTIONS` 中加入 slug，并保持 `allSlugs()` 顺序唯一。
2. 在 8 个语言目录新增同构 Markdown：title 与 H1 和 i18n 标题一致、`description` 非空、代码围栏数与代码块一致、相对链接只指向已有 slug。
3. 在 `.vitepress/theme/i18n/*.mjs` 的 `site.guideTopics` 中按 `allSlugs()` 顺序补充标题。
4. 在 `tests/unit/docs-content.test.mjs` 中补充该页 tokens。
5. 运行 `test:unit`、`docs:build` 与 `test:browser`；首页入口与主题标签由 `UI` 派生，无需修改 e2e 常量。

## 预览构建

- 桌面预览：`cargo run --manifest-path demo/preview-desktop/Cargo.toml`。
- Web 与 TUI 预览单独开发：`cd demo/preview-web && trunk serve` 或 `cd demo/preview-tui-web && trunk serve`，需要 Trunk `0.22.2`、`wasm-bindgen-cli 0.2.130`、`wasm32-unknown-unknown` 目标与 Rust `1.100.0`。发布构建分别为 `trunk build --release --public-url /KLineGP/preview-web/` 与 `trunk build --release --public-url /KLineGP/preview-tui/`，产物位于各自 demo 的 `dist/`（不提交）。
- 验证文档首页与同源 iframe 时使用统一的 `_site` 合并流程；不要同时运行 VitePress 与 Trunk 开发服务器。

## 性能门禁

固定负载基线由脚本生成，并被 Git 忽略在 `docs/benchmarks/`。只有在固定基线机器、系统或硬件发生变化后，才应更新基线。

```sh
# Update baselines (only on the fixed machine after an OS or hardware change)
bash scripts/bench_gate.sh --update
bash scripts/frame_gate.sh --update
bash scripts/fullview_gate.sh --update

# 15% P95 regression gates
bash scripts/bench_gate.sh
bash scripts/frame_gate.sh
bash scripts/fullview_gate.sh
```

P7/P8/P10 规则是 `15%` P95 回归门禁；完整口径见[性能](performance.md)与 `docs/benchmark.md`。P8 与 P10 需要未锁屏的 GUI 会话。

## 提交与协作

- 使用 Conventional Commit 前缀（`feat`、`fix`、`docs`、`refactor`、`test`、`chore`），按逻辑拆分为 2–4 个提交。
- 仅保留在本地的工程记录（规划笔记、架构决策记录、调研笔记与机器相关基线文件）不提交；`docs/site/**` 等发布文件才进入 Git。
- 发布流程与版本递增见 `docs/releasing.md` 与 `CHANGELOG.md`；仓库没有单独的贡献者协议文档，以 README 与 CI 为准。

## 限制

- 本地测试与门禁依赖固定 `macOS arm64` 环境。
- 浏览器测试需要本机 Chrome 与合并产物。
- 文档站的 Node 依赖只在构建期使用。

## 相关链接

- [快速开始](getting-started.md) — 安装 crate 并打开第一个窗口。
- [环境与平台](environment.md) — 工具链、feature 开关与构建工具要求。
- [性能](performance.md) — 门禁负载与 15% P95 规则。
- [示例与配方](examples.md) — 可运行示例与宿主配方。
- [能力概览](capabilities.md) — 功能面与全局边界。
- [`CHANGELOG.md`](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md) — 版本历史。
- [`docs/benchmark.md`](https://github.com/pengwow/KLineGP/blob/main/docs/benchmark.md) — 完整基准记录。
- [`docs/releasing.md`](https://github.com/pengwow/KLineGP/blob/main/docs/releasing.md) — 发布流程。
- [`demo/preview-web/README.md`](https://github.com/pengwow/KLineGP/blob/main/demo/preview-web/README.md) — Web 预览指南。
 - [`demo/preview-tui-web/README.md`](https://github.com/pengwow/KLineGP/blob/main/demo/preview-tui-web/README.md) — 浏览器 TUI 预览指南。
- [`demo/preview-desktop/README.md`](https://github.com/pengwow/KLineGP/blob/main/demo/preview-desktop/README.md) — 桌面预览指南。
