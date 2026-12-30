---
title: 版本与兼容
description: 版本策略与宿主升级指南，涵盖 0.4.0、0.3.0 与 0.2.0 的变更、兼容性说明与迁移步骤。
---

# 版本与兼容

KLineGP 遵循语义化版本（SemVer）。当前版本是 `0.5.0`；首个公开版本是 `0.1.0`（2026-12-22）。由于版本仍在 1.0 以下，minor 版本可能包含破坏性 API 变化。本页说明版本策略以及近期 minor 版本引入的源码级变更。

当前发布版本的安装 pin 见[快速开始](getting-started.md)，并与工作区 Cargo 清单保持一致。下文各段作为永久版本记录保留，方便宿主从上一 minor 或更早版本升级。

## 版本策略

- 版本遵循 `SemVer`。在 `1.0.0` 之前，minor 版本可能包含破坏性 API 变化，patch 版本只用于修复。
- 当前版本为 `0.5.0`；首个公开版本为 `0.1.0`（2026-12-22 发布）。
- `0.2.0`（2026-12-25 发布）新增了只读事件标记层；下文保留其变更说明，供从更早版本升级的宿主参考。
- 版本历史与各版本说明见仓库 [CHANGELOG.md](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md)。
- 已发布版本的 API 签名见 [docs.rs/klinegp](https://docs.rs/klinegp) 与 [docs.rs/klinegp-core](https://docs.rs/klinegp-core)。
- crate 版本遵循 SemVer，独立于 `overlay_store` JSON 格式版本；格式版本不变即表示已存储的覆盖物无需迁移。
- GPUI 采用精确版本固定；升级 KLineGP 时请使用快速开始中列出的匹配 GPUI pin，不要混用 GPUI 版本。

下文每个版本小节都是按引入该变更的版本归档的永久记录。新版本发布时不会改写已发布版本的升级说明。

升级时如果跨过一个或多个 minor 版本，请按顺序阅读中间每个版本的小节，以免遗漏依赖、枚举或结构体的迁移步骤。

## 0.4.0 的兼容性变更与新增

0.4.0 于 2026-12-29 发布；从 `0.3.0` 升级到 `0.4.0` 包含以下源码级与序列化变更：

1. **`OverlayStyle` 颜色字段：** `color_index: u8` 替换为 `color: OverlayColor`（调色板下标 `0..8` 用 `OverlayColor::Palette(i)`，任意 RGBA 用 `OverlayColor::Custom(color)`；旧 `color_index: 0` 对应 `OverlayColor::Palette(0)`）。旧 JSON 中的 `color_index` 仍可反序列化并映射为 `Palette`。
2. **`OverlayLineStyle`：** 新增 `#[non_exhaustive]` 和 `Dotted` 变体，外部 crate 的 `match` 需要补 `_` 分支。JSON 序列化从 `"Solid"`/`"Dashed"` 改为 snake_case 的 `"solid"`/`"dashed"`（以及 `"dotted"`），反序列化通过别名兼容两种写法。
3. **`overlay_store` 版本：** `OVERLAY_FORMAT_VERSION` 与写出的 `"version"` 升级为 `2`（样式写 `"color"` 与 snake_case `line_style`）。`deserialize_overlays` 仍接受版本 `1` 和 `2`（`1..=2`），旧 v1 数据可直接读入，并在下次 `serialize_overlays` 保存时升级为 v2。
4. **`OutputDraw` 变体：** 原本已是 `#[non_exhaustive]` 的枚举新增 `Step` 与 `Band { other: OutputId }`，原有 `_` 兜底分支保持不变即可。
5. **`ChartEvent::CustomHotkey`：** 在原本已是 `#[non_exhaustive]` 的 `ChartEvent` 末尾（`PaneDividerDragged` 之后）追加（现共 13 个变体）。外部 `match` 仍需保留 `_` 分支。按[事件](events.md)中的更新说明，`CustomHotkey` 单独派发，不进入 12 事件的状态快照批次。
6. **样式面板布局结构：** `OverlayStyleEditorLayout` 新增 `hex_input_rect` 字段（完整字面量/解构需补字段或 `..`），固定高度 `132`→`166`（最小可用区域 `332×148`→`332×182`）。`controls` 由 17 项变为 18 项，索引偏移：线型 `8..11`、线宽 `11..14`、填充/标签/重置/关闭 `14..18`；建议用 `layout.control(...)` 替代硬编码索引。
7. **样式面板动作枚举：** `OverlayStyleEditorAction` 未标 `#[non_exhaustive]` 且新增 `SetCustomColor(Color)`，外部穷举 `match` 需补分支或 `_`；`SetLineWidth` 由仅接受预设改为接受任意 `0.5..=8.0` 有限值（预设按钮仍为 `1.5`/`3.0`/`6.0`）。

```rust
use klinegp_core::{Color, OverlayColor, OverlayLineStyle, OverlayStyle};

let style = OverlayStyle {
    color: OverlayColor::Palette(3), // or OverlayColor::Custom(Color { r: 51, g: 102, b: 204, a: 255 })
    line_style: OverlayLineStyle::Dotted,
    ..OverlayStyle::default()
};
let name = match style.line_style {
    OverlayLineStyle::Solid => "solid",
    OverlayLineStyle::Dashed => "dashed",
    OverlayLineStyle::Dotted => "dotted",
    _ => "other", // required outside crate: OverlayLineStyle is now #[non_exhaustive]
};
let _ = name;
```

`0.4.0` 新增能力（详见[自定义指标](custom-indicators.md)、[画线与覆盖物](overlays.md)、[交互](interaction.md)与[坐标轴与显示](axes-and-formatting.md)）：
- 自定义指标：共享只读 `IndicatorCatalog`、`Step`/`Band` 输出、逐输出 `IndicatorOutputStyle` 覆盖，以及通过 `view.indicator_snapshots()` 捕获 `IndicatorSnapshot`（仅捕获；批量恢复和 `workspace_store` 持久化推迟到 0.5）。
- Overlay 与热键等：`OverlayColor::Custom` RGBA、`Dotted` 点线、hex 输入（`parse_hex_color`、`set_selected_overlay_hex_color`）、批量查询与删除（`OverlayFilter`、`overlay_ids`、`remove_overlays`、`remove_overlays_matching`）、自定义热键（`CustomHotkeyBinding`、`with_custom_binding` 发出 `ChartEvent::CustomHotkey`），以及 `format_big_number` 配合 `BigNumberStyle` 的大数格式化。

## 0.3.0 的破坏性变更与新增

0.3.0 于 2026-12-28 发布，从 0.2.0 升级会带来以下源码级变化。

- `ChartEvent`、`Layer`、`HotkeyAction`、`OutputDraw` 与 `Period` 现在标记为 `#[non_exhaustive]`。下游穷尽 match 必须增加通配分支（`_`）。
- `Period` 新增 `Second1`、`Second5`、`Second15`、`Second30`、`Year1` 与 `Custom(PeriodSpec)`，并新增公开类型 `PeriodSpec { unit: PeriodUnit, span: u32 }` 与 `PeriodUnit { Second, Minute, Hour, Day, Week, Month, Year }`。`"Min1"` 等旧周期 JSON 仍可读取；自定义周期使用外部标签形状 `{"Custom":{"unit":"Minute","span":2}}`。由于 `Custom(PeriodSpec)` 携带数据，`Period` 不再是无字段枚举：`period as u8` 等整数转换不再编译。请改用显式 `match`（例如下方 `tag` 映射）、`label()` 或 serde。
- `DisplayOptions` 在 `price_precision` 与 `group_thousands` 之间新增 `volume_precision: Option<u8>`。所有完整结构体字面量都必须补上该字段，或改用 `..Default::default()`。穷尽解构同理：补上该字段，或使用 `..`。
- `SymbolMeta` 由 core crate 与门面导出，视图新增 `set_symbol_meta(meta, cx)` 与 `symbol_meta()`。`set_symbol_meta` 把两个精度字段夹到 `0..=12`；归一化后的值相等时返回 `false`，不失效场景缓存、不递增 `ui_revision`、不发出通知。值变化时失效缓存、递增 `ui_revision` 并通知。`set_data` 与成功的 `switch_symbol` 会清空元数据，`switch_period` 保留它，因缺少加载器而失败的品种切换不会改动它。`SymbolMeta::display_name` 仅影响无障碍摘要。`DisplayOptions::with_symbol_meta` 是唯一合并入口，标的精度优先，全局选项兜底。
- `ChartConfig` 末尾新增两个 `bool` 字段：`zoom_enabled` 与 `scroll_enabled`，默认均为 `true`。完整结构体字面量须补上这两个字段，或改用 `..Default::default()`（或 `ChartConfig::single_pane()` 等其他基值）；穷尽解构模式须补上它们或使用 `..`。二者可在运行时通过视图 getter/setter 切换且不重绘。`PaneInsert` 与新增的窗格、Overlay 及视口方法均为追加 API；`overlay_store` JSON 版本不变。
- `ChartEvent`（已是 `#[non_exhaustive]`）在 `RealtimeStatusChanged` 之后追加四个变体：`PanesChanged { panes: Vec<Pane>, maximized: Option<PaneId> }`、`ViewportAction { pane: PaneId, kind: ViewportActionKind, viewport: Viewport }`、`CandleBarClicked { pane: PaneId, data_index: usize, bar: Bar }` 与 `PaneDividerDragged { divider_index: usize, left: PaneId, right: PaneId }`，并新增公开类型 `ViewportActionKind { Zoom, Scroll }`。带通配分支的现有 match 继续编译，既有七类事件与 `RealtimeStatusChanged` 的语义和相对顺序不变。`set_pane_height_ratio` 现在成功时会派发 `PanesChanged`。程序化 `zoom_at_*` 与 `scroll_*`（含 `scroll_to_real_time`）现在在视口实际变化时于 `VisibleRangeChanged` 之后派发 `ViewportAction`；`set_viewport` 仍只派发 `VisibleRangeChanged`。Cargo、版本号与 `overlay_store` 均无变更。

迁移示例：

```rust
match event {
    ChartEvent::VisibleRangeChanged { .. } => {}
    _ => {}
}

let display = DisplayOptions {
    volume_precision: None,
    ..Default::default()
};
let effective = display.with_symbol_meta(Some(&SymbolMeta {
    price_precision: Some(4),
    ..Default::default()
}));
let period = Period::Custom(PeriodSpec {
    unit: PeriodUnit::Minute,
    span: 2,
});
let label = period.label();
let tag = match period {
    Period::Min1 => 0,
    Period::Day1 => 6,
    _ => 255,
};
let config = ChartConfig {
    zoom_enabled: false,
    scroll_enabled: false,
    ..ChartConfig::single_pane()
};
```

## 0.2.0 的破坏性变更

`0.2.0` 新增只读事件标记层，这对下游穷尽匹配代码引入了两项源码级破坏性变更：

- `ChartEvent` 新增两个变体 `MarkersChanged` 与 `MarkerInteractionChanged`。下游对 `ChartEvent` 的穷尽 `match` 必须为两个变体新增分支，或增加通配分支。
- `Layer` 新增 `Marker` 变体。下游对 `Layer` 的穷尽 `match` 必须增加 `Layer::Marker` 分支。标记气泡绘制在 `Layer::Marker`，引线仍在 `Layer::Overlay`，详情卡片在 `Layer::Tooltip`。
- 事件派发顺序是追加而非重排：原有五类事件的相对顺序不变，两个标记事件追加在 `OverlayToolChanged` 之后，先 `MarkersChanged` 后 `MarkerInteractionChanged`。事件快照只保存标记 revision 与标记交互 id。

## 0.2.0 新增

- 从 `klinegp-core` 与 `klinegp` 门面同时导出的只读标记类型与辅助：`ChartMarker`、`MarkerId`、`MarkerAnchor`（`Bar` 与 `Point`）、`MarkerSide`（`Above` 与 `Below`）、`MarkerStyle`（主题调色板下标 0..8）、`MarkerDetail` 与 `MarkerError`，以及 `validate_markers` 和气泡、卡片、帧布局及命中辅助函数。
- 新的视图标记 API：

| 视图方法 | 行为 |
|---|---|
| `markers` | 按宿主顺序返回当前标记；宿主提交列表前为空。 |
| `replace_markers` | 事务式校验并全量替换标记列表；列表相同为无操作。 |
| `clear_markers` | 清空标记以及悬停与固定详情状态。 |
| `hovered_marker` | 当前正在显示悬停摘要的标记 id。 |
| `active_marker` | 当前固定详情卡片的标记 id。 |
| `dismiss_marker_detail` | 只关闭固定的详情卡片，不改动标记列表。 |

- `preview-web` 单图工作台会显示宿主拥有的合成示例标记，标注为“示例标记，非策略信号”/“Example markers · not strategy signals”。矩阵视图与桌面预览保持不变。
- `0.2.0` 还包含窄视口价格轴相关的新公开项，包括 `COMPACT_PRICE_AXIS_BREAKPOINT`、`COMPACT_PRICE_AXIS_WIDTH`、`PriceAxisStyle` 以及带 `_with_style` 后缀的场景构建辅助。完整列表见 CHANGELOG 与 docs.rs。

## 升级步骤

1. 更新依赖版本：使用 `klinegp = "0.5.0"` 并固定 `gpui = "=0.3.0"`；只需要计算内核的宿主可以只依赖 `klinegp-core = "0.5.0"`。
2. 为 `#[non_exhaustive]` 枚举 `ChartEvent`、`Layer`、`HotkeyAction`、`OutputDraw` 与 `Period` 的下游穷尽 match 增加通配分支（`_`）。
3. 把 `Period` 的整数转换（如 `period as u8`）改为显式 `match`、`label()` 或 serde。自定义周期使用 `PeriodSpec`（`unit: PeriodUnit, span`）与外部标签 JSON 形式 `{"Custom": ...}`，`"Min1"` 等既有值仍可读取。
4. 更新完整结构体字面量与穷尽解构：为 `DisplayOptions` 补 `volume_precision`、为 `ChartConfig` 补 `zoom_enabled` 与 `scroll_enabled`，或使用 `..Default::default()`（或 `ChartConfig::single_pane()` 等基值）并在模式中使用 `..`。`SymbolMeta` 与新视图方法可按需接入。
5. 如果从早于 `0.2.0` 的版本（如 `0.1.0`）升级，还需执行上文 `0.2.0` 小节的步骤：在显式匹配 `Layer` 时处理 `Layer::Marker`，并覆盖 `ChartEvent` 的 `MarkersChanged` 与 `MarkerInteractionChanged`（显式分支或通配分支）。`replace_markers` 与只读标记模型见[事件标记](markers.md)。
6. 不调用新 API 的宿主无需改变行为；`overlay_store` v1 JSON 仍可读取，并在下次保存时升级为 v2。完整新增列表（含新 `ChartEvent` 变体及窗格、Overlay、视口 API）见 CHANGELOG 与 docs.rs。

如果需要显式处理 0.2.0 的标记事件、同时兼容后续新增的 `ChartEvent` 变体，可以保留如下通配分支：

```rust
match event {
    ChartEvent::MarkersChanged { .. } => {}
    ChartEvent::MarkerInteractionChanged { .. } => {}
    _ => {}
}
```

## 兼容性与平台

- 工具链：Rust 1.100.0 与 edition 2024；GPUI 固定为 `gpui = "=0.3.0"`。
- 发布环境验证：发布检查与发布在 Linux x86_64（`ubuntu-latest`）上运行；CI 在 Linux x86_64 与 Windows x86_64 上执行工作区构建以及 `klinegp-core` 与 GPUI headless 测试；真实窗口验证与性能预算基线仍仅在 macOS arm64 上度量。
- 许可证：Apache-2.0。
- 持久化：`overlay_store` v1 JSON 仍可读取，并在下次保存时升级为 v2；0.4 写出格式版本 `2`。

## 0.1.0 之前

此前不存在更早的公开 API，因此对 `0.1.0` 之前的版本没有迁移承诺。

## 相关链接

- [快速开始](getting-started.md) — 安装当前发布版本并匹配固定工具链。
- [能力](capabilities.md) — 完整功能面与已知边界。
- [事件标记](markers.md) — 标记数据模型、校验、交互与限制。
- [事件](events.md) — `ChartEvent` 负载、派发顺序与订阅。
