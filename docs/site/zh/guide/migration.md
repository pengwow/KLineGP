---
title: 版本与兼容
description: 版本策略与宿主升级指南，涵盖 0.9.0、0.8.0、0.7.0、0.4.0、0.3.0 与 0.2.0 的变更、兼容性说明与迁移步骤。
---

# 版本与兼容

KLineGP 遵循语义化版本（SemVer）。当前版本是 `0.9.0`；首个公开版本是 `0.1.0`（2026-12-22）。由于版本仍在 1.0 以下，minor 版本可能包含破坏性 API 变化。本页说明版本策略以及近期 minor 版本引入的源码级变更。

当前发布版本的安装 pin 见[快速开始](getting-started.md)，并与工作区 Cargo 清单保持一致。下文各段作为永久版本记录保留，方便宿主从上一 minor 或更早版本升级。

## 版本策略

- 版本遵循 `SemVer`。在 `1.0.0` 之前，minor 版本可能包含破坏性 API 变化，patch 版本只用于修复。
- 当前版本为 `0.9.0`；首个公开版本为 `0.1.0`（2026-12-22 发布）。
- `0.2.0`（2026-12-25 发布）新增了只读事件标记层；下文保留其变更说明，供从更早版本升级的宿主参考。
- 版本历史与各版本说明见仓库 [CHANGELOG.md](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md)。
- 已发布版本的 API 签名见 [docs.rs/klinegp](https://docs.rs/klinegp) 与 [docs.rs/klinegp-core](https://docs.rs/klinegp-core)。
- crate 版本遵循 SemVer，独立于 `overlay_store` JSON 格式版本；格式版本不变即表示已存储的覆盖物无需迁移。
- GPUI 采用精确版本固定；升级 KLineGP 时请使用快速开始中列出的匹配 GPUI pin，不要混用 GPUI 版本。

下文每个版本小节都是按引入该变更的版本归档的永久记录。新版本发布时不会改写已发布版本的升级说明。

升级时如果跨过一个或多个 minor 版本，请按顺序阅读中间每个版本的小节，以免遗漏依赖、枚举或结构体的迁移步骤。

## 0.10.0 的新增

0.10.0 增加了可选的 `klinegp-agg` crate，用于将逐笔成交聚合为多周期 OHLCV bar。它是一个与现有 crate 一同发布的独立 crate；现有 crate 保持其公开 API 与行为不变，因此从 `0.9.0` 升级无需任何源码改动。如需聚合逐笔成交，请添加 `klinegp-agg = "0.9.0"` 并阅读[逐笔聚合](aggregation.md)；当前发布版本的安装 pin 见[快速开始](getting-started.md)。工作区版本从 `0.9.0` 变为 `0.10.0` 由发布流程处理，而不是手工编辑。

## 0.9.0 的兼容性变更与新增

0.9.0 是市场时间版本：时区从 `DisplayOptions` 上移到图表级 `ChartTimeZone`，按每个时间戳解析，并可选用 IANA/DST 支持。作为 1.0 之前的 minor 版本，它包含源码级与 wire 格式变更；从 `0.8.0` 升级需要以下更新：

1. **`DisplayOptions` 不再携带时区：** 移除 `timezone: TimeZoneOffset` 字段与 `format_tooltip_time(ts_ms)` 方法。`DisplayOptions` 保持 `Copy`；`show_timezone_suffix` 保留。请更新完整结构体字面量，并改为设置图表时区（`ChartConfig.time_zone`、`view.set_time_zone`、`TuiApp::set_time_zone` 或 `ChartSceneInput.time_zone`）。tooltip 时间改用 `ChartTimeZone::format_tooltip_time(ts_ms, options.show_timezone_suffix)` 格式化。
2. **新的时区契约：** `ChartTimeZone`（`Fixed(TimeZoneOffset)` 或 `Resolver(Arc<dyn TimeZoneResolver>)`；`Clone` 但不是 `Copy`；默认 `Fixed(UTC)`；提供 `fixed`、`resolver`、`offset_at`、`label_at`、`format_tooltip_time`、`fixed_offset`、`identifier`；受 feature 控制的 `iana`）与 `TimeZoneResolver`（`offset_at`、默认 `label_at`、默认 `identifier`）由 `klinegp-core` 与 `klinegp` 门面导出。`TimeZoneOffset`、`format_time_label_in_zone`、`format_tooltip_time_in_zone` 与 `time_ticks` 签名和固定偏移输出不变。轴刻度、十字光标气泡、tooltip 时间、后缀与 `TimeLabelContext.timezone` 都按各自时间戳解析；`TimeLabelContext.timezone` 现在表示该刻度解析出的偏移。
3. **移除 `time_ticks_with_options`：** 改用 `time_ticks_with_zone(series, viewport, plot, min_spacing_px, &options, &time_zone)`。`options` 参数为调用点兼容而保留；时区只来自 `ChartTimeZone`。
4. **场景输入与构建器：** `ChartSceneInput` 新增必填借用字段 `time_zone: &ChartTimeZone`。`build_pane_crosshair_with_options_and_tooltip_formatter_and_style` 与 `build_crosshair_with_options_and_tooltip_formatter` 在 `options` 之后新增 `time_zone: &ChartTimeZone` 参数。简化变体签名不变，按固定 UTC 格式化。请更新外部结构体字面量与调用方。
5. **GPUI 与 TUI 宿主 API：** `ChartConfig` 新增 `time_zone: ChartTimeZone`（默认 `Fixed(UTC)`；`ChartConfig` 保持 `Clone`）。`KLineChartView::time_zone()` 与 `set_time_zone(zone, cx) -> bool`；值变化时失效场景缓存、递增 `ui_revision` 并通知，等值返回 `false`（固定偏移按值比较，resolver 按 `Arc::ptr_eq`）。`set_display_options` 不再修改时区。`TuiApp::time_zone()` / `set_time_zone(zone) -> bool` 对称，下一帧重建场景。两端都不新增交互式时区选择器。
6. **可选 `iana-timezone` feature：** 在 `klinegp-core`、`klinegp-gpui`、`klinegp-tui` 与 `klinegp` 上默认关闭；它新增 `IanaTimeZone`、`IanaTimeZoneError`、`ChartTimeZone::iana(&str) -> Result<_, IanaTimeZoneError>`，并在其他 crate 上透传该 feature，由内置 tzdb 的 `jiff 0.2.46` 支撑。默认构建的依赖集合不变。`klinegp` 将 feature 透传给 core 与 gpui，以支持工作区的 IANA 读写。
7. **工作区格式 v2：** `WORKSPACE_FORMAT_VERSION` 为 `2`；`WorkspaceEnvelope` 新增 `time_zone: WorkspaceTimeZone`，`display` 去掉 `timezone_minutes`（保留 `show_timezone_suffix`）。`capture_workspace(&view)` 现在返回 `Result<WorkspaceEnvelope, WorkspaceError>`；自定义 resolver 返回 `WorkspaceError::UnsupportedTimeZone`。v2 wire 使用 `"time_zone":{"kind":"fixed","offset_minutes":480}` 或 `{"kind":"iana","identifier":"Asia/Shanghai"}`。v1 文档仍可读取（`display.timezone_minutes` 映射为固定时区，保留 `show_timezone_suffix`），再次写出为 v2。读取或应用 IANA 工作区需要 `iana-timezone` feature；空/未知标识、非法偏移与未知 kind 都会显式失败，`apply_workspace` 失败时保持 View 不变。`WorkspaceError` 新增 `UnsupportedTimeZone { reason }`；非法偏移使用 `InvalidDisplay`，字段为 `timezone_minutes`（v1）或 `time_zone.offset_minutes`（v2）。
8. **不变项：** `ChartEvent` 仍为 16 个变体，`overlay_store` 与 `marker_store` 格式不变，`TimeZoneOffset` 与固定偏移格式化输出不变，不新增时区 UI 或 CLI 参数。`Bar.ts` 始终是 UTC 毫秒；时区只改变显示文本与 `TimeLabelContext.timezone`。

迁移示例：

```rust
use klinegp_core::{ChartTimeZone, DisplayOptions, TimeZoneOffset, time_ticks_with_zone};

// 0.8: the fixed offset lived in DisplayOptions.
let old_display = DisplayOptions {
    timezone: TimeZoneOffset::new(480).unwrap_or(TimeZoneOffset::UTC),
    show_timezone_suffix: true,
    ..DisplayOptions::default()
};
let old_tooltip = old_display.format_tooltip_time(bar.ts);

// 0.9: the zone is chart-level; DisplayOptions stays Copy without a zone.
let zone = ChartTimeZone::fixed(TimeZoneOffset::new(480).unwrap_or(TimeZoneOffset::UTC));
let display = DisplayOptions {
    show_timezone_suffix: true,
    ..DisplayOptions::default()
};
let ticks = time_ticks_with_zone(&series, &viewport, plot, 80.0, &display, &zone);
let tooltip = zone.format_tooltip_time(bar.ts, display.show_timezone_suffix);

// GPUI: set ChartConfig.time_zone at construction or call view.set_time_zone(zone, cx).
// TUI: app.set_time_zone(zone); workspace: capture_workspace(&view)? now returns a Result.
```

## 0.8.0 的兼容性变更与新增

0.8.0 是多窗格事件标记与图表联动版本。作为 1.0 之前的 minor 版本，它包含源码级变更；从 `0.7.1` 升级需要以下更新：

1. **`ChartMarker` 新增 pane：** `ChartMarker` 现在在 `id` 之后有 `pub pane: PaneId`。`ChartMarker::new` 会设为 `PaneId(0)`（主价格窗格），`with_pane(pane)` 可修改。请为完整结构体字面量补上 `pane: PaneId(0)`（或用 `ChartMarker::new(...).with_pane(...)` 构造），并在穷尽解构中包含该字段或使用 `..`。`pane` 不由 `MarkerError` 校验；布局会跳过不在有效布局中的窗格。
2. **`MarkerStyle` 修改字段：** `{ color: OverlayColor, shape: MarkerShape }` 替换 `{ color_index: u8 }`。`MarkerStyle::default()` 为 `OverlayColor::Palette(0)` 加 `MarkerShape::Bubble`，因此旧的 `MarkerStyle { color_index: n }` 变为 `MarkerStyle { color: OverlayColor::Palette(n), shape: MarkerShape::Bubble }`（若本意就是调色板 0 与 Bubble，也可直接用 `MarkerStyle::default()`）。越界调色板下标仍返回 `MarkerError::InvalidColorIndex { color_index }`，且现在接受 `OverlayColor::Custom(Color)`。`MarkerShape::{Bubble, Dot, Flag}` 序列化为 snake_case 的 `bubble`/`dot`/`flag`。
3. **布局结构体变更：** `MarkerBubbleLayout` 用 `color: OverlayColor` 替换 `color_index`，并新增 `pane: PaneId` 与 `shape: MarkerShape`；`MarkerCardLayout.color_index` 变为 `color: OverlayColor`；`MarkerFrameLayout` 新增 `stats: MarkerLayoutStats`（从 `klinegp-core` 与 `klinegp` 导出的新公开类型）。请更新外部结构体字面量与解构（包括布局 mock）。新增多窗格入口 `layout_marker_frame_panes(series, viewport, solved, axis_scales, markers, hovered, active)`；`layout_marker_frame`/`layout_marker_bubbles` 仍是 `PaneId(0)` 的单窗格包装，`layout_marker_card` 保持签名不变。
4. **`HotkeyAction` 追加标记动作：** `PreviousMarker` 与 `NextMarker` 是新变体。该枚举是 `#[non_exhaustive]`，因此外部 match 需要新分支或通配分支。默认的未修改 `[`/`]` 绑定属于 `HotkeyBindings::default_bindings()` 与 `default_action_for`，与其他默认一样受 `builtin_enabled` 门控；显式 `with_binding` 可覆盖它们。导航只发出既有的 `MarkerInteractionChanged`，没有目标时不消费按键。
5. **新增 `marker_store` 门面：** `klinegp::marker_store`（函数与类型在 crate 根重导出）新增 `MARKER_FORMAT_VERSION = 1`、`MarkerEnvelope`、`MarkerEnvelopeError`、`serialize_markers` 与 `deserialize_markers`。格式 v1 是全新的，没有更早版本可读；`overlay_store` v1/v2 与 `workspace_store` v1 不变，标记也不加入工作区快照。
6. **新增 `ChartLinkGroup` GPUI API：** `ChartLinkGroup`（定义于 `klinegp-gpui`，由 `klinegp` 重导出）、`KLineChartView::link_group()` 与 `set_link_group(Option<ChartLinkGroup>, cx) -> bool`。它按视图选择启用、由宿主创建并通过克隆句柄持有，只保存弱成员，且只同步主窗格时间窗口与十字光标。TUI 不支持。
7. **事件与格式稳定性：** `ChartEvent` 仍为 16 个变体——没有为标记导航或联动新增变体。`MarkersChanged` 携带新的 `ChartMarker` 字段；`ChartConfig` 不变；不新增运行时依赖。

迁移示例：`let style = MarkerStyle { color: OverlayColor::Palette(3), shape: MarkerShape::Bubble };` 替换 `let style = MarkerStyle { color_index: 3 };`；标记字面量变为 `ChartMarker { id, pane: PaneId(0), anchor, label, style, detail }`，或更推荐 `ChartMarker::new(id, anchor, label)?.with_pane(PaneId(0)).with_style(style)`；`view.replace_markers(markers, cx)` 不变。访问 `bubble.color_index` 改为 `bubble.color`，`bubble.shape` / `bubble.pane` 为新增的可检查字段。

## 0.7.0 的兼容性变更与新增

0.7.0 是创作与工作区闭环版本。从 `0.6.0` 升级包含以下源码级变更与新增：

1. **`ChartEvent` 负载与变体：** `SelectionChanged` 现在携带 `{ selected_overlay: Option<OverlayId>, selected_overlays: Vec<OverlayId> }`（完整绘制顺序选择）。追加三个变体：`HistoryChanged { can_undo, can_redo, undo_depth, redo_depth }`、`OverlayTextEditRequested { overlay, current_text }` 与 `OverlayTextEditClosed { overlay, committed }`（共 16 个变体）。请更新对 `SelectionChanged` 的穷尽解构，并为 `#[non_exhaustive]` 枚举保留 `_` 通配分支。
2. **`ChartSceneInput` 字段：** 新增借用字段 `selected_overlays: &[OverlayId]` 与 `marquee: Option<Rect>`；请更新外部结构体字面量。
3. **`ChartConfig` 字段：** 新增 `history_capacity: usize`（默认 `DEFAULT_HISTORY_CAPACITY = 100`；`0` 禁用历史记录）。请更新完整结构体字面量或使用 `..Default::default()` / `..ChartConfig::single_pane()`。
4. **`HotkeyAction` 与默认键位：** 新增 `CopySelectedOverlays`、`CutSelectedOverlays`、`PasteOverlays`、`DuplicateSelectedOverlays`、`SelectAllOverlays` 与 `DeleteSelectedOverlays`；外部穷尽 match 需要新增分支。默认 Delete/Backspace 现在触发 `DeleteSelectedOverlays`（删除全部选中未锁定 Overlay，一条历史）而不是旧 `DeleteSelectedOverlay`（仅 primary）。旧变体仍可供宿主显式绑定，但没有默认键位。平台主修饰键+C/X/V/D/A 编辑默认键位属于隐式默认层（不出现在 `bindings()` 中），位于显式 `with_binding` 与自定义绑定之后、内置导航之前；可用 `default_action_for` 查询，`HotkeyBindings::with_builtin_enabled(false)` 会同时关闭它们（通过 `set_hotkeys` 或 `ChartConfig.hotkeys` 应用绑定）。
5. **工作区持久化：** 新增 `klinegp::workspace_store`（`WORKSPACE_FORMAT_VERSION = 1`，内嵌 Overlay 文档 v2），提供 `WorkspaceEnvelope`、`WorkspaceOverlays`、`WorkspacePane`、`WorkspaceIndicator`、`RestoreOptions`、`RestoreStrategy::{Strict, SkipUnknown}`、`RestoreReport`、`SkippedIndicator`、`WorkspaceError`、`capture_workspace`、`serialize_workspace`、`deserialize_workspace` 与 `apply_workspace`。它捕获 Overlay、指标、窗格/Y 轴、主图形态、显示选项与主题覆盖，不持久化数据、视口、选择、语言、快捷键或窗口结构。`overlay_store` 仍为格式版本 2，既有 Overlay JSON 无需迁移。
6. **Overlay 剪贴板与再制：** 新增 `OverlayClipboard`（`OVERLAY_CLIPBOARD_FORMAT_VERSION = 1`）、`OverlayClipboardError`、`PasteOffset::{Auto, None, Data}`、门面 `serialize_overlay_clipboard` / `deserialize_overlay_clipboard` 与 `ClipboardEnvelopeError`，以及 View 方法 `copy_selected_overlays`、`cut_selected_overlays`、`paste_overlays`、`duplicate_selected_overlays`。
7. **文本编辑（宿主模态恢复路径）：** 0.7.0 的 IME spike 未完成真实 CJK 输入法验证，门禁不通过，因此不交付画布内联编辑器或仅支持 ASCII 的编辑器。新增 `validate_overlay_text`、`editing_overlay_text`、`begin_overlay_text_edit`、`commit_overlay_text_edit`、`cancel_overlay_text_edit` 及 `OverlayTextEditRequested`/`OverlayTextEditClosed` 事件。宿主在自己的模态输入控件（含 IME）中编辑文本并调用提交/取消；文本校验规则不变（非空、单行、无控制字符、最多 160 个 Unicode 标量）。
8. **新增选择与历史 API：** `selected_overlays`、`select_overlays`、`toggle_overlay_selection`、`clear_overlay_selection`、`select_all_overlays`、`set_selected_overlays_locked`、`set_selected_overlays_visible`、`apply_overlay_style_patch_to_selected`、`delete_selected_overlays`、`history_depth`、`can_undo`、`can_redo`、`undo`、`redo`、`clear_edit_history`、`begin_edit_transaction`、`commit_edit_transaction` 与 `cancel_edit_transaction`。平台主修饰键点击切换选择；Shift + 空白绘图区拖动开始框选；拖动选中的未锁定对象会成组移动整个选择。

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

1. 更新依赖版本：使用 `klinegp = "0.9.0"` 并固定 `gpui = "=0.3.0"`；只需要计算内核的宿主可以只依赖 `klinegp-core = "0.9.0"`。
2. 为 0.9.0 升级：从 `DisplayOptions` 字面量中移除 `timezone`，把 `DisplayOptions::format_tooltip_time` 调用替换为 `ChartTimeZone::format_tooltip_time`，为 `ChartSceneInput` 与两个完整十字光标构建器补上 `time_zone`，把 `time_ticks_with_options` 替换为 `time_ticks_with_zone`，处理 `capture_workspace` 返回的 `Result`，并把时区移到 `ChartConfig.time_zone` / `set_time_zone`。工作区 v1 JSON 仍可读取，并会再次写出为 v2；仅在需要 IANA 时区时启用 `iana-timezone`。
3. 为 0.8.0 升级：为 `ChartMarker` 结构体字面量补上 `pane`，将 `MarkerStyle` 值改写为 `{ color, shape }`（示例代码中 `MarkerStyle { color_index: n }` 变为 `MarkerStyle { color: OverlayColor::Palette(n), shape: MarkerShape::Bubble }`），更新 `MarkerBubbleLayout`/`MarkerCardLayout`/`MarkerFrameLayout` 字面量与解构，并在穷尽的 `HotkeyAction` match 中覆盖 `PreviousMarker`/`NextMarker`（该枚举是 `#[non_exhaustive]`）。`marker_store` 与 `ChartLinkGroup` 可按需接入。
4. 为 `#[non_exhaustive]` 枚举 `ChartEvent`、`Layer`、`HotkeyAction`、`OutputDraw` 与 `Period` 的下游穷尽 match 增加通配分支（`_`）。
5. 把 `Period` 的整数转换（如 `period as u8`）改为显式 `match`、`label()` 或 serde。自定义周期使用 `PeriodSpec`（`unit: PeriodUnit, span`）与外部标签 JSON 形式 `{"Custom": ...}`，`"Min1"` 等既有值仍可读取。
6. 更新完整结构体字面量与穷尽解构：为 `DisplayOptions` 补 `volume_precision`，为 `ChartConfig` 补 `zoom_enabled`、`scroll_enabled` 与 `history_capacity`，为 `ChartSceneInput` 补 `selected_overlays`/`marquee`，或在适用处使用 `..Default::default()`（或 `ChartConfig::single_pane()` 等基值）及模式中的 `..`。从 0.7.0 升级时还需更新 `SelectionChanged` 解构以及 `HotkeyAction`/`ChartEvent` 的穷尽 match。`SymbolMeta` 与新视图方法可按需接入。
7. 注意 0.7.0 对 Delete/Backspace 的行为变化：默认批量删除取代仅删除 primary。若宿主需要旧的单目标行为，可显式绑定 `HotkeyAction::DeleteSelectedOverlay` 或调用 `delete_selected_overlay`；旧动作没有默认键位。
8. 如果从早于 `0.2.0` 的版本（如 `0.1.0`）升级，还需执行上文 `0.2.0` 小节的步骤：在显式匹配 `Layer` 时处理 `Layer::Marker`，并覆盖 `ChartEvent` 的 `MarkersChanged` 与 `MarkerInteractionChanged`（显式分支或通配分支）。`replace_markers` 与只读标记模型见[事件标记](markers.md)。
9. 不调用新 API 的宿主无需改变行为；`overlay_store` v1 JSON 仍可读取，并在下次保存时升级为 v2。完整新增列表（含新 `ChartEvent` 变体及窗格、Overlay、视口 API）见 CHANGELOG 与 docs.rs。

如果需要显式处理 0.2.0 的标记事件、同时兼容后续新增的 `ChartEvent` 变体，可以保留如下通配分支：

```rust
match event {
    ChartEvent::MarkersChanged { .. } => {}
    ChartEvent::MarkerInteractionChanged { .. } => {}
    _ => {}
}
```

## 兼容性与平台

- 工具链：Rust 1.101.0 与 edition 2024；GPUI 固定为 `gpui = "=0.3.0"`。
- 发布环境验证：发布检查与发布在 Linux x86_64（`ubuntu-latest`）上运行；CI 在 Linux x86_64 与 Windows x86_64 上执行工作区构建以及 `klinegp-core` 与 GPUI headless 测试；真实窗口验证与性能预算基线仍仅在 macOS arm64 上度量。
- 许可证：Apache-2.0。
- 持久化：`overlay_store` v1 JSON 仍可读取，并在下次保存时升级为 v2；0.4 写出格式版本 `2`。`workspace_store` 写出格式版本 `2`，仍可读取 v1（`display.timezone_minutes` 映射为固定时区）；`marker_store` 是事件标记的新独立 v1 格式，不属于工作区快照。

## 0.1.0 之前

此前不存在更早的公开 API，因此对 `0.1.0` 之前的版本没有迁移承诺。

## 相关链接

- [快速开始](getting-started.md) — 安装当前发布版本并匹配固定工具链。
- [能力](capabilities.md) — 完整功能面与已知边界。
- [事件标记](markers.md) — 标记数据模型、校验、交互与限制。
- [事件](events.md) — `ChartEvent` 负载、派发顺序与订阅。
