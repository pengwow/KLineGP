# KLineGP TUI spike — ratatui 0.30.2

这是用于验证「KLineGP 能否提供命令行金融图表」的隔离 spike，**不是生产适配层**。
它不修改根 workspace 或任何既有 crate，只消费 `klinegp-core` 的纯计算与 Scene 能力。

> **历史验证已结束。** 生产入口为 `crates/klinegp-tui`（终端渲染库）与 `crates/klinegp-cli`（二进制 `klinegp`）；本目录保留用于对照当时的复刻成本与性能基线，其 `src/scene.rs` 的场景组装副本不参与生产。

![KLineGP TUI 110×34 彩色快照](snapshots/klinegp-tui-110x34.png)

## 验证了什么

- 直接复用 `klinegp-core` 的数据、MA/VOL 指标、自动范围、布局、价格/时间轴与 Scene，不依赖 GPUI。
- 将 `Scene` 的四类图元映射到 ratatui `Buffer`：Quad 用单元格背景，Line/Polyline 用 Unicode Braille 子格点（2×4/格），Text 用终端单元。
- 支持裁剪、虚线、透明度合成、truecolor / 256 / 16 / mono 四种颜色模式。
- 两窗格（主图 + 成交量）、EnUs locale 下的 MA(20)/MA(60)/VOL 图例、最新价标签。
- 合成数据和 CSV；交互平移/缩放/跟随最新/重置；`--once`、`--ansi` 快照输出。
- 端到端测试使用 ratatui `Buffer` 断言，不依赖真实终端或 GPU。

## 运行

在仓库根目录执行（目录自带 `[workspace]`，不会加入根 workspace）：

```sh
cargo run --manifest-path demo/preview-tui/Cargo.toml --release -- --help
cargo run --manifest-path demo/preview-tui/Cargo.toml --release --
cargo run --manifest-path demo/preview-tui/Cargo.toml --release -- --once --stats --cols 110 --rows 34
cargo run --manifest-path demo/preview-tui/Cargo.toml --release -- --symbol ALPHA --period D --once
cargo run --manifest-path demo/preview-tui/Cargo.toml --release -- --csv demo/preview-tui/examples/sample.csv --once --cols 100 --rows 28
```

若 `~/.cargo` 不可写（例如沙箱环境），可在命令前加：

```sh
CARGO_HOME="$PWD/target/cargo-home" CARGO_TARGET_DIR="$PWD/target/tui-demo"
```

交互按键：`h`/`l` 或左右方向键平移，`+`/`-` 缩放，`f` 跟随最新，`r` 重置，`q`/`Esc` 或 Ctrl-C 退出。
非 TTY 环境自动退化为单帧纯文本输出；`--ansi` 可输出带颜色的单帧快照。

## 输入格式

CSV 每行 `ts,open,high,low,close[,volume]`，`ts` 为 Unix 毫秒；首行非数字时按表头忽略。
`examples/sample.csv` 是 96 根确定性合成日线。

## 检查与当前实测

```sh
cargo test --manifest-path demo/preview-tui/Cargo.toml
cargo clippy --manifest-path demo/preview-tui/Cargo.toml --all-targets -- -D warnings
cargo fmt --manifest-path demo/preview-tui/Cargo.toml --all -- --check
```

本环境（Rust 1.100.0，macOS arm64）实测：

- 15 个测试通过（12 个库测试 + 3 个 bin 测试），clippy `-D warnings` 通过。
- ratatui 0.30.2；crates.io 元数据 MSRV 为 Rust 1.88.0，edition 2024，MIT。
- release 单帧 110×34，20 次独立进程的中位数：Scene 构建约 43 µs，栅格化约 100 µs；
  该尺寸一帧约 4055 个 Braille 点、188 个 Quad、113 条 Line、2 条 Polyline、15 个 Text，跳过 0 个图元。
  这是单次快照的观测值，不是端到端 60fps 或大序列基准。

## 生产化前要补的

- **共享场景组装**：本 demo 的 `src/scene.rs` 是从 `klinegp-gpui/src/view.rs` 的私有 `build_scene_data` 复刻的子集。生产化必须先把完整场景组装下沉为两种渲染器共用的纯函数，避免轴线、指标、LOD、剪裁语义漂移。
- **终端字宽排版**：核心图例按像素字号估算字宽，直接输出会粘连（本 demo 已过滤无可点击的 `Params` 动作）。生产适配器需要按 cell 宽度重排图例、标签与气泡；CJK 宽字符需要单独快照验证。
- **字体度量**：Text 目前统一压成 1 个 cell 高，字号只用于位置近似；不同终端字体/行高会改变观感。8×16 只是虚拟逻辑像素，不代表真实 cell 尺寸。
- **颜色叠加**：一个 cell 只有一个前景色；同一格内叠加不同颜色的线条会互相覆盖。线宽被压成 1 个 Braille 点，圆角被忽略，填充多边形用 Braille 点近似。
- **交互完整性**：demo 只做了直接视口平移/缩放，尚未接入 core 的 `InteractionMachine`、鼠标十字光标、Overlay、Marker、参数弹窗、实时加载。
- **数据与平台**：仅合成数据和 CSV；未连接行情源；未在 Linux/Windows 终端实测。

## 结论

**可行性成立，但正确的落点是新增终端渲染器和共享场景组装，而不是把 ratatui 塞进 GPUI。**
已按该边界落地：`klinegp-core` 新增共享场景组装，`klinegp-gpui` 改为调用同一函数；`klinegp-tui` 负责 Scene → Buffer 栅格化，`klinegp-cli` 负责终端生命周期、参数、数据源与键盘交互（复用 core 的 `ChartState`/`Action`）。详见仓库内调研报告、设计稿与实施计划。
