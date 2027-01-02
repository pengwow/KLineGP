---
title: 终端 TUI
description: "终端只读分析指南：klinegp-tui 与 klinegp CLI 的安装、键位与鼠标、宿主提供的 Overlay 与 Marker、tick/bar 更新、兼容性与边界。"
---

# 终端 TUI

`klinegp-tui` 是第二套渲染端：它把同一份 `klinegp-core` 场景映射到 `ratatui_core::Buffer`。启用 `app` feature 可获得 `TuiApp`、`Input`、`PointerInput`、回放状态与确定性数据辅助；仓库内的 `klinegp-cli` 用 crossterm 终端循环包装这些状态，安装的二进制名为 `klinegp`。终端不复制任何图表语义：视口、轴比例尺、图例、十字光标、Overlay、Marker 与命中测试均来自 `ChartState`、`compose_chart_scene` 与 core 的命中函数。

## 只读支持矩阵

| 领域 | 支持 | 边界 |
| --- | --- | --- |
| 场景渲染 | 同一套 core 场景：主图 + 成交量两窗格、MA(20)/MA(60)/VOL、蜡烛、坐标轴、图例、LOD、truecolor/256/16/mono 调色板与 CJK 宽度文本 | 只读渲染端；不新增终端专属图表语义 |
| 十字光标与 tooltip | 键盘 `H`/`L`/`K`/`J` 与 `c`、指针悬停；图例数值与 tooltip 来自共享场景 | 只读；不固定 tooltip |
| 时区 | 图表级 `TuiApp::time_zone()` / `set_time_zone(zone)`（默认 `ChartTimeZone::fixed(TimeZoneOffset::UTC)`）；轴标签、气泡与 tooltip 时间按各自时间戳用固定偏移、宿主 `TimeZoneResolver` 或受 feature 控制的 IANA 解析器解析 | 无交互式时区选择器、无 CLI 时区参数、无工作区持久化；下一帧渲染会用新时区重建场景 |
| Overlay | 宿主通过 `replace_overlays` 提供列表；点击或 `set_selected_overlay` 选择单个 | 终端内不创建、不拖动、不编辑锚点或文本、不持久化 |
| 事件 Marker | 宿主通过 `replace_markers` 提供列表；0.8.0 通过 `layout_marker_frame_panes` 在每个有效窗格上布局并命中测试标记，通过共享 core 场景渲染 `Bubble`/`Dot`/`Flag` 形状与调色板或自定义 RGBA 颜色，并为带 `detail` 的 Marker 更新悬停状态（不绘制可见的悬停摘要或卡片） | 不显示固定详情卡片、不支持固定、编辑或标记键盘导航 |
| Marker 键盘导航与视图联动 | 不支持 | `PreviousMarker`/`NextMarker` 与 `ChartLinkGroup` 仅 GPUI 支持；TUI 没有 `HotkeyAction` 标记导航，也没有组联动 |
| Marker 持久化 | 仅宿主侧：宿主可用 `klinegp::marker_store` v1 JSON | 未接入 CLI/TUI；宿主自行校验、存储并通过 `replace_markers` 重新提交标记 |
| 鼠标 | 移动悬停十字光标或 Marker 形状（Dot 的 8px 矩形与单元格重叠时也会命中）；左键选择 Overlay | 无拖拽编辑、滚轮缩放或完整鼠标交互 |
| 控制 | 播放/暂停、1×/4×/16× 速度、明/暗主题、九周期循环、重置、平移、缩放、跟随 | CLI 中仅合成数据回放；真实数据由宿主负责 |
| 宿主更新 | `apply_tick` 与 `apply_bar` 转发到 `Series` 并刷新指标 | 宿主负责把 tick 对齐到 bar 桶并提供数据源 |
| 快照 | 默认参数下 `--once` 与 `--ansi` 保持 0.5.0 字节输出 | `--play`/`--speed` 与 `--csv` 同时出现会被拒绝 |

## 安装与运行

`klinegp-tui` 已发布到 crates.io。`klinegp-cli` 为 `publish = false`；请从仓库检出运行（二进制名 `klinegp`）。

```sh
cargo add klinegp-tui
cargo run -p klinegp-cli --release -- --rows 30 --cols 100 --play
cargo run -p klinegp-cli --release -- --once --cols 80 --rows 24
cargo run -p klinegp-cli --release -- --csv crates/klinegp-cli/examples/sample.csv --once
```

`--theme <dark|light>` 选择图表主题；`--color` 独立选择终端调色板。`--play` 与 `--speed <1x|4x|16x>` 仅适用于合成数据，与 `--csv` 同时出现会被拒绝；`--once` 与 `--ansi` 仍只输出初始帧。仅当 stdin 与 stdout 都是终端时才进入交互会话。

## 键位与鼠标

- `Space` 切换合成回放；`s` 循环速度 1× → 4× → 16×；`t` 切换明/暗主题；`p` 循环九个显示周期；`r` 重置数据与视口。
- `h`/`l`、`a`/`d` 或方向键平移；`+`/`=` 与 `-`/`_` 按一格步进缩放；`f` 跟随最新 bar；`q`、`Esc` 或 `Ctrl-C` 退出。
- `H`/`L`/`K`/`J` 让十字光标左/右移动一个可见 bar 或上/下移动一格；`c` 清除。平移、缩放、重置、切换周期以及宿主数据更新都会清除失效的焦点状态。
- 鼠标移动把单元格中心映射到主图：带 `detail` 的 Marker 形状优先于十字光标，否则十字光标吸附到最近的 bar。Dot 标记只有 8px 宽，因此当单元格中心命中没有找到标记时，TUI 还会匹配 8px 命中矩形与悬停单元格严格重叠的任意 Dot——每个可见绘制的圆点都有可悬停的单元格，而 Bubble/Flag 的命中区域仍仅按单元格中心判定。左键选择指针下最上层 Overlay，点击主图空白处清除选择。离开区域或终端失去焦点会清除指针状态。

## 宿主提供的 Overlay 与 Marker

两个列表均由宿主拥有；终端应用只做校验、保存与渲染。`replace_overlays` 委托给 `ChartState`，`replace_markers` 通过 `validate_markers` 校验；被拒绝的输入不会改动之前的列表与悬停状态。替换 Marker 列表时，若悬停 id 不再存在或没有 `detail`，悬停会被清除。标记可以指向有效布局中的任意窗格（默认 `PaneId(0)`）；TUI 使用多窗格 core 入口布局它们并对最终布局做命中测试，因此因最大化其他窗格而被隐藏的窗格在该帧没有标记悬停。三种形状与自定义 RGBA 颜色都通过同一套 core 场景渲染；低色数终端按既有颜色模式规则量化自定义 RGB。TUI 会跟踪标记悬停状态（`hovered_marker()`），但不绘制可见的悬停摘要；固定详情卡片、标记键盘导航与视图联动在 TUI 中均未实现。

```rust
use klinegp_core::{
    ChartMarker, DataPoint, MarkerAnchor, MarkerDetail, MarkerId, MarkerShape, MarkerSide,
    MarkerStyle, Overlay, OverlayColor, OverlayId, OverlayKind, PaneId, Period,
};
use klinegp_tui::{ColorMode, Input, PointerInput, TuiApp};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor)?;
    let bar = app.series().last().expect("synthetic bars");
    let overlay = Overlay::new(
        OverlayId(1),
        OverlayKind::HorizontalLine,
        [DataPoint { time_ms: bar.ts as f64, price: bar.close }],
    )?;
    app.replace_overlays(vec![overlay])?;
    app.set_selected_overlay(Some(OverlayId(1)));
    app.replace_markers(vec![ChartMarker {
        id: MarkerId(7),
        pane: PaneId(0),
        anchor: MarkerAnchor::Bar { time_ms: bar.ts as f64, side: MarkerSide::Above },
        label: "CPI".to_owned(),
        style: MarkerStyle { color: OverlayColor::Palette(0), shape: MarkerShape::Flag },
        detail: Some(MarkerDetail { title: None, summary: None, lines: vec!["Consumer Price Index".to_owned()] }),
    }])?;
    app.handle_input(Input::CursorLeft);
    app.handle_pointer(PointerInput::Move { column: 40, row: 12 });
    Ok(())
}
```

## 宿主驱动更新

宿主在没有内置行情源的情况下驱动实时数据。`apply_tick` 接收已对齐到 bar 桶的 `Tick`，`apply_bar` 用完整 OHLCV `Bar` 替换或滚动 forming bar；两者原样返回 core 的 `Series` 结果。只有真实变更才会暂停合成回放、重新同步指标并清除十字光标与 Marker 悬停，同时保留宿主 Overlay、Marker 与选中的 Overlay。错误与 `Dropped` 结果不会改变 series revision、指标、焦点或播放状态。CLI 不新增 stdin、FIFO 或网络数据流，`playback.ticks`/`rolled_bars` 只统计合成 tick。

```rust
use klinegp_core::{Bar, Period, Tick};
use klinegp_tui::{ColorMode, TuiApp};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor)?;
    let bar = app.series().last().expect("synthetic bars");
    let outcome = app.apply_tick(Tick { ts: bar.ts + 3_600_000, price: bar.close + 0.5, volume_delta: 1.0 })?;
    let _ = outcome;
    let outcome = app.apply_bar(
        Bar { ts: bar.ts + 7_200_000, open: 100.0, high: 101.0, low: 99.0, close: 100.5, volume: 12.0 },
        None,
    )?;
    let _ = outcome;
    Ok(())
}
```

## 尺寸、调色板与兼容性

- 最小终端尺寸为 `30x12`；更小区域显示 `terminal too small (need at least 30x12)` 而不绘制。CJK 宽字符标签在裁剪边缘截断，纯文本与 ANSI 快照会跳过宽字形的延续单元格。
- 标记颜色：`OverlayColor::Custom` 在 truecolor 下直接渲染；在 256 色、16 色与单色模式下按既有终端调色板规则量化。标记形状、窗格选择与逐窗格避让来自共享 core 布局。
- `TuiApp` 从不创建终端、读取事件或访问文件，也不依赖 GPUI 或 crossterm。只有 `klinegp-cli` 负责终端生命周期、鼠标捕获与 crossterm 事件循环。
- 兼容性：`Input` 现为 `#[non_exhaustive]`，并新增 `CursorLeft`、`CursorRight`、`CursorUp`、`CursorDown`、`ClearCursor`、`TogglePlayback`、`CycleSpeed`、`ToggleTheme`、`CyclePeriod`；`PointerInput` 是新的公开枚举。下游对 `Input` 的 `match` 需要通配分支。自 0.8.0 起，`ChartMarker` 字面量需要 `pane`，`MarkerStyle` 使用 `{ color: OverlayColor, shape: MarkerShape }`；见[版本与兼容](migration.md)。`--once`/`--ansi` 默认输出字节与 0.5.0 保持一致。 自 0.9.0 起，`TuiApp` 新增 `time_zone()` 与 `set_time_zone(zone) -> bool`；`ChartConfig` 与 GPUI 视图暴露同一图表级设置。没有时区选择 UI 或 CLI 参数，默认固定 UTC 输出保持不变。

## 不支持（非目标）

- 终端内不创建、不拖动、不提供手柄、不编辑锚点或文本、不持久化 Overlay；Overlay 仍由宿主拥有并由宿主持久化。
- 无参数弹窗、无固定 Marker 详情卡片、无标记键盘导航（`[`/`]` 仅 GPUI 支持）、无 `ChartLinkGroup` 视图联动、无完整鼠标拖拽或滚轮交互，也不承诺与 GPUI 像素级一致。`marker_store` 未接入 CLI/TUI；宿主可在调用 `replace_markers` 前直接使用它。 TUI 没有时区选择器或 CLI 时区参数（宿主以程序方式设置固定偏移或自定义 resolver；见[坐标轴与显示](axes-and-formatting.md)）。
- 不内置行情数据、无实时数据流或交易协议，CLI 不支持运行时切换标的。浏览器 TUI 演示通过自己的宿主桥接暴露同一套只读应用状态。

相关：[能力](capabilities.md)、[快速开始](getting-started.md)、[画线与覆盖物](overlays.md)、[事件标记](markers.md)、[交互与快捷键](interaction.md)、[版本与兼容](migration.md)、[Web 演示](web-demo.md)。
