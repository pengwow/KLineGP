---
title: View API 速查
description: 按功能分组的 KLineChartView 方法速查，覆盖数据加载、视口控制、指标、覆盖物、标记、事件与导出。
---

# View API 速查

本页是当前发布版本下 `KLineChartView` 公开方法的分组速查。每个表格给出方法名与一句话行为说明；完整参数类型、返回类型与文档注释见 [docs.rs/klinegp](https://docs.rs/klinegp)。方法按功能领域而非源码顺序分组，表中列出的每个方法都可以从宿主代码调用。分步讲解见[数据接入](data-integration.md)、[指标](indicators.md)、[画线与覆盖物](overlays.md)与[能力](capabilities.md)。

宿主的一次典型调用会连续涉及多个分组：

```rust
// Data, viewport, indicator and export calls are all plain methods on the view.
view.set_data(series, cx);
view.set_loader(loader);
view.load_latest(cx);
view.scroll_to_real_time(cx);
if let Some(id) = view.create_indicator(
    PaneId(1),
    IndicatorKey::default_for(IndicatorKind::Macd),
    cx,
) {
    view.open_param_dialog(id, cx);
}
let svg = view.export_svg(&SvgExportOptions::default());
```

返回 `bool` 的方法用于报告状态是否真的发生变化（值未改变、未知 id 或动作不可用时返回 `false`）；分配实例或接收整份列表的方法返回 `Option`、`Result` 或新分配的 id。需要重绘的修改方法接收 GPUI 的 `cx` 上下文并自行通知视图，例外是 `push_tick` 与 `push_bar`：它们只把视图标记为脏，由宿主调度重绘。

## 构造与状态查询

| 方法 | 行为 |
|---|---|
| `new(series, config, theme, cx)` | 用初始序列、`ChartConfig` 与基主题创建视图实体；不创建窗口或 Root。 |
| `layout()` | 当前窗格配置（拖动分隔条后窗格高度比例立即更新）。 |
| `solved_layout()` | 最近一帧求解出的布局；首次绘制前为 `None`。 |
| `maximized_pane()` | 当前最大化的窗格；显示完整布局时为 `None`。 |
| `axis_layout_options()` | 当前时间轴高度、外置价格轴宽度与窗格间距（逻辑 px）。 |
| `set_axis_layout_options(options, cx)` | 原子替换这些轴布局选项；返回是否真的发生变化。 |
| `state()` | 当前核心图表状态：视口、自动跟随、十字光标与 revision。 |
| `viewport()` | 当前视口快照（逻辑 px）。 |
| `interaction()` | 当前核心交互状态（待定拖动、拖动中、十字光标、画线中等）。 |
| `resizing_divider()` | 正在拖动的分隔条索引；0 表示窗格 0 与窗格 1 之间。 |
| `frame_stats()` | 最近一次完成绘制的统计快照（帧耗时、脏标记消费与实时更新次数）。 |
| `marker_layout_stats()` | 最近一次构建场景的 `MarkerLayoutStats`；尚无场景缓存时为默认值。标记/视口变化会在下一次成功 prepaint 后更新它，清空场景缓存后会返回默认值，直到场景重建。 |
| `text_cache_stats()` | 文本缓存累计统计。 |
| `accessibility_summary()` | 随界面语言变化的无障碍摘要：标的、周期、bar 数、画线数、选中项、活动工具与主题。 |

## 窗格

| 方法 | 行为 |
|---|---|
| `create_indicator_pane(key, insert, cx)` | 原子创建新的指标窗格及其内置指标实例；`insert: PaneInsert` 为 `After(PaneId)` 或 `End`。key 非法、`After` 目标未知或 pane/indicator id 耗尽时返回 `None`，布局与状态保持不变。 |
| `create_registered_indicator_pane(key, insert, cx)` | 用已注册的自定义定义执行同样的原子创建；返回 `Result<(PaneId, IndicatorId), IndicatorBuildError>`，目标未知或 id 耗尽时为 `Invalid`。 |
| `remove_pane(pane, cx)` | 移除一个非主图窗格及其指标；主图或未知 id 返回 `false`。其余窗格 id 不重排；删除最大化窗格时先恢复完整布局。 |
| `set_pane_height_ratio(pane, ratio, cx)` | 只写入配置高度权重；要求有限且 `> 0` 的 ratio，返回是否发生变化，成功时派发 `PanesChanged`，不重算几何也不重置交互。 |
| `set_pane_maximized(pane, cx)` | 最大化指定窗格（`Some`）或恢复完整布局（`None`）；只求解单 pane 临时布局，`layout()` 仍保留完整配置。值未变化或窗格未知时返回 `false`。 |

`maximized_pane()` 返回当前最大化的窗格，或 `None`。

## 数据与加载

| 方法 | 行为 |
|---|---|
| `set_data(series, cx)` | 替换序列：把加载控制器重置为 `Idle`、重建指标、清理缓存与十字光标并通知视图。是否贴回右边界由自动跟随决定。 |
| `set_turnover(turnover, cx)` | 设置或清除当前序列的成交额列，并重建指标；返回 `Result<(), SeriesError>`。 |
| `push_tick(tick)` | 把已按桶对齐的 tick 应用到 forming bar；有效更新只置脏并计数，不通知视图。 |
| `push_bar(bar, turnover)` | 通过 `Series::apply_bar` 应用一根完整实时 bar；有效更新只置脏并计数，不通知视图。返回 `Result<BarOutcome, SeriesError>`。 |
| `realtime_status()` | 当前 `RealtimeStatus`：`Idle`、`Unsupported`、`Subscribing`、`Subscribed` 或 `Error`。 |
| `restart_realtime(cx)` | 拆除当前会话并为当前品种与周期发起订阅；返回加载器是否受理。没有加载器或序列为空时状态为 `Idle` 并返回 `false`；加载器不支持订阅时进入 `Unsupported` 并返回 `false`。 |
| `stop_realtime(cx)` | 停止当前订阅会话，返回是否确实释放了状态或资源；状态回到 `Idle`。 |
| `series()` | 当前 `Series` 引用。 |
| `set_loader(loader)` | 安装加载 API 使用的异步 `DataLoader`。 |
| `load_latest(cx)` | 请求最新一页；没有加载器时返回 `false`。 |
| `load_older(cx)` | 请求一页更早历史；仅在已加载、仍有更早历史、序列非空（已有首根 bar）且无 older 请求在途时返回 `true`。 |
| `retry_load(cx)` | 重试最近一次可重试失败；没有加载器或错误不可重试时返回 `false`。 |
| `switch_symbol(symbol, cx)` | 切换品种：清空序列、重建指标、重置视口并发起 Latest 请求；没有加载器时返回 `false`。 |
| `switch_period(period, cx)` | 切换周期，执行同样的重置流程；没有加载器时返回 `false`。 |
| `apply_load_result(ticket, result, cx)` | 按 `RequestTicket` 应用一次加载结果，返回 `LoadApply` 结果（`Stale`、`Ignored`、`Replaced`、`Prepended` 或 `Failed`）。 |
| `load_status()` | 当前 `LoadStatus`（`Idle`、`Loading`、`Loaded` 或 `Error`）。 |
| `loader_generation()` | 当前加载 generation；刷新、切换与 Latest 重试时会递增。 |
| `has_more_older()` | 是否还有更早历史可继续向前翻页。 |
| `is_loading_latest()` | 是否有 Latest 请求在途。 |
| `is_loading_older()` | 是否有更早历史页请求在途。 |
| `is_realtime_dirty()` | 是否有尚未被 prepaint 消费的实时 tick 或 bar 更新。 |
| `load_retry_rect()` | 加载横幅的重试命中区域（横幅当前有效时）。 |
| `load_banner_layout()` | 缓存的加载横幅布局；尚未绘制或已过期时为 `None`。 |

`push_bar` 与 `push_tick` 遵循同一规则：有效更新只置脏并计数，下一帧由宿主调度。当加载器实现了 `subscribe` 且加载后的序列非空时，Latest 加载成功会自动发起实时订阅：`set_loader`、`set_data`、`switch_symbol`、`switch_period`、`load_latest`、Latest 的 `retry_load` 以及丢弃视图都会先拆除当前会话；`load_older` 与 Older 重试不会影响它。订阅失败或不受支持不会改变 `LoadStatus` 或序列。订阅状态变化通过 `RealtimeStatusChanged` 事件报告，位于其他事件类型之后。

## 视口与坐标

| 方法 | 行为 |
|---|---|
| `set_viewport(viewport, cx)` | 程序化更新视口，已知绘图宽度时按合法范围 clamp；同步更新自动跟随，并可能触发自动翻页。只派发 `VisibleRangeChanged`，从不派发 `ViewportAction`。 |
| `scroll_by_distance(pane, distance_px, cx)` | 按像素距离横向滚动；正数朝更晚的数据移动，负数朝更早的数据移动。 |
| `scroll_to_data_index(pane, data_index, cx)` | 把连续数据索引（可为小数）滚动到水平中央并保持当前缩放。 |
| `scroll_to_timestamp(pane, timestamp_ms, cx)` | 把 UTC 毫秒时间戳（允许位于 bar 之间）滚动到水平中央。 |
| `scroll_to_real_time(cx)` | 回到最新数据位置并恢复自动跟随。 |
| `zoom_at_coordinate(pane, factor, anchor_x, cx)` | 以场景局部逻辑 px 的 `anchor_x` 为锚缩放横向视口；`factor > 1` 放大。 |
| `zoom_at_data_index(pane, factor, data_index, cx)` | 以连续数据索引为锚缩放；`factor > 1` 放大。 |
| `zoom_at_timestamp(pane, factor, timestamp_ms, cx)` | 以 UTC 毫秒时间戳为锚缩放；`factor > 1` 放大。 |
| `convert_to_pixel(pane, data_index, price)` | 用最近一次已构建的场景把连续数据索引与价格换算为场景局部逻辑像素。 |
| `convert_timestamp_to_pixel(pane, timestamp_ms, price)` | 从 UTC 毫秒时间戳出发的同名换算。 |
| `convert_from_pixel(pane, position)` | 逆换算：场景局部逻辑像素 → 连续数据索引与价格。 |
| `convert_to_pixel_on_axis(pane, axis_id, data_index, price)` | 按指定 Y 轴换算；未知轴 id 返回 `None`（不回退到主轴）。 |
| `convert_timestamp_to_pixel_on_axis(pane, axis_id, timestamp_ms, price)` | 按指定 Y 轴、从时间戳出发的换算。 |
| `convert_from_pixel_on_axis(pane, axis_id, position)` | 按指定 Y 轴的逆换算。 |
| `visible_range(pane)` | 窗格当前可见的数据下标范围（含每侧 1 根 overscan）。 |
| `zoom_enabled()` | 是否允许用户手势与快捷键缩放；默认 `true`。 |
| `scroll_enabled()` | 是否允许用户手势与快捷键平移；默认 `true`。 |
| `set_zoom_enabled(enabled)` | 启用或禁用用户滚轮/键盘缩放与 `ZoomIn`/`ZoomOut` 动作；等值返回 `false`，且不重绘、不清十字光标或选择。程序化 `zoom_at_*` 始终可用。 |
| `set_scroll_enabled(enabled)` | 启用或禁用用户拖动/键盘平移与 `Scroll*` 动作；等值返回 `false`，且不重绘、不清十字光标或选择。程序化 `scroll_*` 与 `set_viewport` 始终可用。 |

每个 `scroll_*` / `zoom_at_*` 方法在返回 `true` 且视口实际变化时，在 `VisibleRangeChanged` 之后派发一个 `ViewportAction`：`zoom_at_*` 的 kind 为 `Zoom`，`scroll_*` 与 `scroll_to_real_time` 为 `Scroll`；窗格为显式传入的窗格，`scroll_to_real_time` 使用生效布局的第一个可见窗格。`set_viewport` 只派发 `VisibleRangeChanged`，从不派发 `ViewportAction`。全部事件与固定派发顺序见[事件](events.md)。

当视图属于某个 `ChartLinkGroup` 时（见[视图联动](#view-linking-gpui)），对主窗格可见时间窗口或十字光标的任何本地变化——包括手势、这些视口方法、数据/实时更新、尺寸变化、最大化/恢复、紧凑价格轴切换与自动跟随重定位——都会在本地状态更新与本地事件之后广播。同伴视图通过内部路径静默应用联动状态，并各自发出既有的 `VisibleRangeChanged`/`CrosshairChanged` 事件；联动应用从不派发 `ViewportAction`，也不会再广播。

## 指标

| 方法 | 行为 |
|---|---|
| `indicators()` | 当前 `IndicatorSet`（条目、参数键、输出与逐输出可见性）。 |
| `create_indicator(pane, key, cx)` | 在窗格主轴创建内置指标实例；非法键或未知窗格返回 `None`。 |
| `create_indicator_on_axis(pane, key, y_axis_id, cx)` | 创建绑定指定 Y 轴的内置实例；未知轴 id 会归一为主轴。 |
| `remove_indicator(id, cx)` | 删除实例；副图窗格被删空时会一并移除该窗格。 |
| `toggle_indicator_output(id, output_index, cx)` | 翻转单个输出的可见性（与点击图例等效）。 |
| `set_indicator_key(id, key, cx)` | 在弹窗之外替换内置实例的参数键；保留输出可见性，失败时旧实例不变。 |
| `open_param_dialog(id, cx)` | 打开参数弹窗；未知 id 或无参数指标返回 `false`。 |
| `confirm_param_dialog(cx)` | 校验并应用弹窗中的数值；非法输入保留弹窗并显示错误。 |
| `cancel_param_dialog(cx)` | 不修改参数直接关闭弹窗。 |
| `param_dialog()` | 当前参数弹窗状态，或 `None`。 |
| `register_indicator(definition)` | 在本视图注册表注册 Rust `IndicatorDefinition`；拒绝重复 id 与非法元数据。 |
| `indicator_registry()` | 当前视图的自定义指标注册表（不含内置指标）。 |
| `create_registered_indicator(pane, key, cx)` | 用已注册定义在窗格主轴创建实例。 |
| `create_registered_indicator_on_axis(pane, key, y_axis_id, cx)` | 用已注册定义创建绑定指定 Y 轴的实例（未知轴 id 回退主轴）。 |
| `set_registered_indicator_params(id, key, cx)` | 替换已注册实例的参数（仅限同一份定义）；失败时保持旧实例不变。 |
| `set_indicator_catalog(Option<Arc<IndicatorCatalog>>) -> bool` / `indicator_catalog()` | 挂载/卸载跨 View 共享只读目录（仅 `Arc` 变化返回 `true`，不重建也不 `notify`）或读取目录。 |
| `set_indicator_output_style(id, output, style, cx) -> bool` / `clear_indicator_output_style(id, output, cx) -> bool` / `indicator_output_style(id, output)` | 设置/清除/读取逐输出 `IndicatorOutputStyle`；非法或未变化返回 `false` 且不 notify，变更时清场景缓存并 notify。 |
| `indicator_snapshots() -> Vec<IndicatorSnapshot>` | 按添加顺序只读捕获 `IndicatorSnapshot { spec, pane, y_axis_id, outputs }`（无 `notify`/缓存副作用，仅捕获）。 |

## Y 轴

| 方法 | 行为 |
|---|---|
| `y_axes(pane)` | 窗格上已配置的 Y 轴（按绘制顺序，第一个为主轴）。 |
| `y_axis(pane, axis_id)` | 按稳定 id 查找窗格上的某个 Y 轴配置。 |
| `y_axis_layouts(pane)` | 最近一帧布局中各轴的求解矩形。 |
| `axis_scales(pane)` | 最近一次已构建场景中各轴解析出的价格范围。 |
| `price_scale(pane)` | 最近一次已构建场景中主轴的价格范围。 |
| `add_y_axis(pane, axis, cx)` | 运行时追加一个 Y 轴实例；拒绝重复 id 与未知窗格。 |
| `update_y_axis(pane, axis, cx)` | 按 id 替换已有 Y 轴配置。 |
| `remove_y_axis(pane, axis_id, cx)` | 删除 Y 轴；显式绑定到该轴的指标会重置回主轴。 |
| `set_indicator_axis(id, y_axis_id, cx)` | 把指标实例绑定到所在窗格的 Y 轴；`None` 或未知 id 表示主轴。 |

## Overlay 与工具栏

| 方法 | 行为 |
|---|---|
| `overlays()` | 按绘制顺序返回全部 Overlay。 |
| `overlay(id)` | 按 id 查找 Overlay。 |
| `selected_overlay()` | primary 选中的 Overlay id，或 `None`。 |
| `selected_overlays()` | 按绘制顺序返回全部选中 id；隐藏对象不包含在内。 |
| `select_overlay(id, cx)` | 选中指定可见 Overlay。 |
| `select_overlays(ids, primary, cx)` | 原子替换选择：去重并过滤为可见 id，primary 不在结果中时回退到最后一个选中对象或 `None`。 |
| `toggle_overlay_selection(id, cx)` | 切换一个可见对象的选中状态；添加时成为 primary。 |
| `clear_overlay_selection(cx)` | 清空全部选择。 |
| `select_all_overlays(cx)` | 按绘制顺序选中全部可见 Overlay。 |
| `active_overlay_tool()` | 当前活动的一次性画线工具；选择模式下为 `None`。 |
| `set_overlay_tool(tool, cx)` | 激活画线工具或回到选择模式；重置交互暂态并清除十字光标。 |
| `delete_selected_overlay(cx)` | 删除当前 primary 选中的 Overlay；已锁定时不删除（兼容旧单目标 API）。 |
| `delete_selected_overlays(cx)` | 以一条历史删除全部选中未锁定 Overlay；锁定选择保留。 |
| `set_selected_overlays_locked(locked, cx)` / `set_selected_overlays_visible(visible, cx)` | 对选择批量锁定或设置可见性；有实际变化时返回 `true`。 |
| `apply_overlay_style_patch_to_selected(patch, cx)` | 对全部选中未锁定对象应用 `OverlayStylePatch`；只修改提供的字段。 |
| `remove_overlay(id, cx)` | 删除指定 id 的未锁定 Overlay；未知 id 或锁定对象返回 `false` 且无副作用。删除选中项会清空选择；活动画线工具保留，但会丢弃绘制中的草稿并重置指针暂态与十字光标。与 `clear_overlays` 不同，本方法不能删除锁定对象，而 `clear_overlays` 仍会删除锁定对象并清空活动工具。 |
| `overlay_ids(&OverlayFilter) -> Vec<OverlayId>` / `remove_overlays(&[OverlayId], cx) -> OverlayRemoval` | 查询匹配 id 或按去重后的输入删除，锁定对象记入 `skipped_locked`（绝不强删）、未知 id 记入 `skipped_unknown`。仅当删除非空时统一发出一次 `OverlaysChanged` 和至多一次 `SelectionChanged`，否则零副作用。 |
| `remove_overlays_matching(&OverlayFilter, cx) -> OverlayRemoval` | 先查询再删除；不想删锁定对象请传 `locked: Some(false)`。与 `clear_overlays` 不同，绝不强删锁定对象。 |
| `set_selected_overlay_hex_color(hex, cx) -> Result<bool, HexColorError>` | 把 `#RRGGBB`/`#RRGGBBAA` 应用到未锁定的选中 Overlay（格式错 `Err`，未选中/锁定/未变返回 `Ok(false)`）。 |
| `overlay_style_hex_input_rect()` / `overlay_style_hex_input_state()` | 只读 hex 输入框 `Option<Rect>` 与 `Option<(&str, bool)>`（面板隐藏时为 `None`）。 |
| `set_overlay_locked(id, locked, cx)` | 设置锁定状态。 |
| `set_overlay_visible(id, visible, cx)` | 设置可见性；隐藏选中对象会同时清空选择。 |
| `clear_overlays(cx)` | 清除全部 Overlay（含锁定对象），并清空选择与活动工具。 |
| `replace_overlays(overlays, cx)` | 原子替换整个列表；校验失败时当前状态不变。 |
| `create_overlay(kind, anchors, cx)` | 用数据锚点创建已完成的 Overlay 并返回新 id。 |
| `set_overlay_style(id, style, cx)` | 替换 Overlay 样式；非法样式、未知 id 或锁定对象返回 `false`。 |
| `set_overlay_text(id, text, cx)` | 更新未锁定文本类 Overlay 的文本（非空单行，最多 160 个 Unicode 标量）。 |
| `editing_overlay_text()` | 当前等待宿主模态回写的文本类 Overlay id，或 `None`。 |
| `begin_overlay_text_edit(id, cx)` | 对存在、可见、未锁定的文本类对象进入宿主模态编辑状态，阻止撤销/重做与手势，并派发 `OverlayTextEditRequested`。 |
| `commit_overlay_text_edit(id, text, cx)` | 校验并通过 `ChartState::set_overlay_text` 写入宿主文本（一条历史），清编辑态并依次派发 `OverlaysChanged` 与 `OverlayTextEditClosed { committed: true }`；非法/未变/隐藏/锁定情况见画线指南。 |
| `cancel_overlay_text_edit(cx)` | 清编辑态、不写回，并派发 `OverlayTextEditClosed { committed: false }`。 |
| `copy_selected_overlays()` | 返回当前选择的 `Option<OverlayClipboard>`（含锁定/隐藏对象），不修改历史。 |
| `cut_selected_overlays(cx)` | 仅当全部选中对象未锁定时复制并原子删除选择；否则返回 `None` 且零副作用。 |
| `paste_overlays(clipboard, offset, cx)` | 整批校验后分配新 id，保留相对几何/样式/文本/可见性，解锁并选中副本，记录一条历史；返回新 id 或 `OverlayClipboardError`。 |
| `duplicate_selected_overlays(cx)` | 以固定十 bar 等效时间偏移再制选择，不依赖十字光标。 |
| `overlay_hit_at(position)` | 用场景局部逻辑坐标点对锚点手柄与 Overlay 本体做命中测试。 |
| `overlay_handle_rects()` | 当前选中且可见 Overlay 的手柄矩形（场景局部逻辑 px）。 |
| `overlay_toolbar_layout()` | 平铺 Overlay 工具栏的只读布局（窗口局部逻辑 px）；未启用或尚未绘制时为 `None`。 |
| `overlay_toolbar_button_rect(action)` | 最近一帧布局中某个工具栏按钮的矩形。 |
| `expanded_overlay_tool_group()` | 当前展开的工具栏分组（需启用分组模式且菜单已打开）。 |
| `toggle_overlay_tool_group(group, cx)` | 打开、收起或切换分组菜单。 |
| `close_overlay_tool_group(cx)` | 收起当前打开的分组菜单。 |
| `overlay_grouped_toolbar_layout()` | 分组工具栏及其展开菜单的只读布局。 |
| `overlay_style_editor_layout()` | 选中 Overlay 样式面板可见时的只读布局。 |
| `overlay_style_editor_control_rect(action)` | 样式面板中某个控件的矩形。 |
| `apply_overlay_style_editor_action(action, cx)` | 通过 `set_overlay_style` 执行一个样式面板动作。 |
| `apply_overlay_toolbar_action(action, cx)` | 通过公开 Overlay API 执行工具栏动作（选择、工具、删除、锁定切换、主题切换）。 |

## 历史与事务

| 方法 | 行为 |
|---|---|
| `history_depth()` | 返回 `(undo_depth, redo_depth)`。 |
| `can_undo()` / `can_redo()` | 是否有一条可撤销/重做历史。 |
| `undo(cx)` / `redo(cx)` | 恢复上一条/下一条 Overlay 与选择快照；参数弹窗、宿主模态文本编辑、活动指针会话、手势事务或分隔条拖动期间返回 `false` 且不改变状态。 |
| `clear_edit_history(cx)` | 清空两个历史栈；没有历史时返回 `false`。 |
| `begin_edit_transaction()` | 开启宿主多步编辑事务；已有活动事务或历史被禁用时返回 `false`。 |
| `commit_edit_transaction(cx)` | 将事务开始后的全部编辑合并为一条撤销记录提交。 |
| `cancel_edit_transaction(cx)` | 恢复事务前快照且不记录历史。 |

`ChartConfig::history_capacity` 默认 `DEFAULT_HISTORY_CAPACITY`（100）；`0` 禁用历史记录。指针拖动、画线与框选手势使用同一事务机制；选择与历史变化按文档顺序派发 `SelectionChanged`/`OverlaysChanged`/`HistoryChanged`。

## 工作区快照

工作区持久化由 crate 根重导出的自由函数提供（`klinegp::workspace_store`），不是 View 方法：

| 函数 | 行为 |
|---|---|
| `capture_workspace(&view) -> Result<WorkspaceEnvelope, WorkspaceError>` | 捕获 Overlay（内嵌格式 v2）、指标、窗格布局与 Y 轴、`chart_style`、`display`、`time_zone` 与 `theme_overrides`；不包含数据、视口、选择、活动工具、标记交互、语言、快捷键或窗口结构。固定时区保存为 `WorkspaceTimeZone::Fixed`；带 IANA 标识的 resolver 保存为 `WorkspaceTimeZone::Iana`；其他自定义 resolver 返回 `WorkspaceError::UnsupportedTimeZone`。 |
| `serialize_workspace(&envelope)` / `deserialize_workspace(&str)` | 严格 JSON 往返，错误为 `WorkspaceError`；`WORKSPACE_FORMAT_VERSION = 2`。v2 文档把 `time_zone` 写为 `{"kind":"fixed","offset_minutes":480}` 或 `{"kind":"iana","identifier":"Asia/Shanghai"}`，并从 `display` 中移除 `timezone_minutes`；v1 文档（`display.timezone_minutes`）仍可读取，映射为固定时区并保留 `show_timezone_suffix`，再次写出为 v2。读取 v2 的 IANA 时区需要 `iana-timezone` feature。 |
| `apply_workspace(view, cx, &envelope, &RestoreOptions { strategy })` | 原子恢复并返回 `RestoreReport`；仅在所有校验通过后设置捕获的图表时区与显示选项。`RestoreStrategy::Strict` 拒绝任何不一致，`SkipUnknown` 仅跳过未注册自定义指标并在 `skipped_indicators` 中报告。`UnsupportedTimeZone`（自定义 resolver、未启用 feature、空或未知 IANA 标识）或 `InvalidDisplay { field, reason }`（v1 的 `timezone_minutes`、v2 的 `time_zone.offset_minutes`）等失败保持 View 不变。 |

成功恢复会清空选择、活动工具、参数弹窗、样式输入、标记悬停/固定、十字光标、交互暂态与编辑历史；若有待处理文本编辑则以 `OverlayTextEditClosed { committed: false }` 取消，同时保留序列数据、视口、自动跟随、主题基色、语言、快捷键与宿主 markers。

## 事件标记

| 方法 | 行为 |
|---|---|
| `markers()` | 当前事件标记（保持宿主传入顺序）。 |
| `replace_markers(markers, cx)` | 事务式校验并全量替换标记列表；列表相同为 no-op，失败时旧列表与交互状态不变。 |
| `clear_markers(cx)` | 清空全部标记以及悬停与固定详情状态。 |
| `marker_layout_stats()` | 最近一次成功场景构建的每帧 `MarkerLayoutStats`（尚无场景时为默认值）。字段语义与不变量见[事件标记](markers.md)。 |
| `hovered_marker()` | 当前正在显示悬停摘要的标记 id。 |
| `active_marker()` | 当前点击固定详情卡片的标记 id。 |
| `dismiss_marker_detail(cx)` | 只关闭固定的详情卡片，不改动标记列表。 |

标记是纯展示数据，与 Overlay 和工作区快照分离。自 0.8.0 起，`ChartMarker.pane` 可指向有效布局中的任意窗格（默认 `PaneId(0)`），形状为 `Bubble`/`Dot`/`Flag`，颜色使用 `OverlayColor`，键盘动作 `PreviousMarker`/`NextMarker`（默认 `[`/`]`）可跨窗格导航带 detail 的已放置标记；固定卡片与键盘导航仅 GPUI 支持。持久化由宿主通过 `klinegp::marker_store` 完成。语义与限制见[事件标记](markers.md)。

## 视图联动（GPUI） {#view-linking-gpui}

| 方法 | 行为 |
|---|---|
| `link_group()` | 返回当前 `Option<&ChartLinkGroup>`；视图不在任何组中时为 `None`。 |
| `set_link_group(group, cx) -> bool` | 加入、切换或退出链接组：`Some(group)` 先从旧组注销（若有），再把视图的弱实体注册到新组，并把当前时间窗口存为基线；`None` 退出当前组。视图已在该共享组中，或在传入 `None` 时本就未入组，返回 `false`。挂接/切换/退出不会立即同步视口或十字光标，不发通知，也不改变 `ChartState`、场景缓存或事件。 |

`ChartLinkGroup::new()` 创建一个空组；克隆句柄共享同一份成员表（仅主线程可使用）。`member_count()` 报告存活成员并清理已释放视图。成员以弱实体引用保存，因此组绝不会延长视图生命周期；已释放的视图会惰性从组中移除。组由宿主创建并持有（没有全局注册表），不参与序列化、不进入 `workspace_store`，也从不是 `ChartEvent` 负载的一部分。同步契约见[交互与快捷键](interaction.md)。

## 主题、语言与显示

| 方法 | 行为 |
|---|---|
| `theme()` | 当前生效主题（基主题叠加覆盖层）。 |
| `base_theme()` | 未叠加覆盖层的基主题。 |
| `theme_overrides()` | 当前局部覆盖层。 |
| `set_theme(theme, cx)` | 替换基主题；已有覆盖层会保留并继续叠加。 |
| `toggle_theme(cx)` | 切换深/浅色主题（深色切到浅色，其余基主题切到深色）。 |
| `is_light_theme()` | 基主题是否为浅色预设（覆盖层不影响该判定）。 |
| `set_theme_overrides(overrides, cx)` | 替换局部 token 覆盖层；等值返回 `false`。 |
| `clear_theme_overrides(cx)` | 清除全部覆盖并恢复基主题。 |
| `locale()` | 当前界面语言。 |
| `set_locale(locale, cx)` | 切换界面语言，同步翻译已打开的参数弹窗并清理文本/场景缓存。 |
| `display_options()` | 全局显示选项：价格精度、成交量精度、千分位、尾零折叠与 tooltip 后缀。按标的覆盖的值由 `symbol_meta()` 提供。 |
| `set_display_options(options, cx)` | 替换展示格式选项；等值返回 `false`。自 0.9.0 起时区不属于显示选项，请使用 `set_time_zone`。 |
| `time_zone()` | 当前图表级 `ChartTimeZone`（默认 `Fixed(TimeZoneOffset::UTC)`）。 |
| `set_time_zone(zone, cx)` | 替换图表级时区；相等时返回 `false`（固定偏移按值比较，resolver 按 `Arc::ptr_eq`）。真正变化会失效 Scene 缓存、递增 `ui_revision` 并通知；不重建 Entity，也不改变数据、指标、Overlay、选择、视口或数值格式。 |
| `symbol_meta()` | 当前标的的显示元数据；未设置时为 `None`。 |
| `set_symbol_meta(meta, cx)` | 设置或清除标的元数据。两个精度字段都会夹到 `0..=MAX_PRICE_PRECISION`；归一化后的值相等时返回 `false`，不失效场景缓存、不递增 `ui_revision`、不发出通知。值变化时失效缓存、递增 `ui_revision`、发出通知并返回 `true`，不改变序列、指标、视口或 Overlay。 |
| `chart_style()` | 当前主图显示形态。 |
| `set_chart_style(style, cx)` | 切换主图显示形态（蜡烛、OHLC、面积等）；等值返回 `false`。 |
| `tick_formatters()` | 当前价格轴/时间轴刻度格式化器。 |
| `set_tick_formatters(formatters, cx)` | 替换轴刻度格式化器；未设置的轴继续使用内置标签。 |
| `tooltip_formatter()` | 当前 OHLC tooltip 格式化器。 |
| `set_tooltip_formatter(formatter, cx)` | 替换 OHLC tooltip 格式化器；未设置时沿用内置七行。 |
| `hotkeys()` | 当前快捷键配置。 |
| `set_hotkeys(hotkeys)` | 替换快捷键配置；等值返回 `false`。 |

`set_data` 与成功的 `switch_symbol` 会清空 `symbol_meta`；`switch_period` 保留它；因没有加载器而被拒绝的品种切换不会清空它。场景通过 `DisplayOptions::with_symbol_meta` 合并标的精度与全局选项。`SymbolMeta::display_name` 只供 `accessibility_summary()` 使用；坐标轴标签与 tooltip 仍使用数值格式化。

## 事件订阅

| 方法 | 行为 |
|---|---|
| `event_listener()` | 当前宿主事件监听器。 |
| `set_event_listener(listener)` | 设置、替换或清除监听器；新安装的监听器以当前状态作为基线。 |
| `subscribe_chart_events(handler)` | 追加一个回调并返回订阅 id；回调同步执行，且不得在回调内修改当前视图。 |
| `unsubscribe_chart_events(id)` | 移除一个订阅；未知 id 返回 `false`。 |
| `clear_chart_event_subscriptions()` | 移除全部回调并返回被移除的数量。 |
| `chart_event_subscription_count()` | 当前视图上注册的回调数量。 |

## 输入与导出

| 方法 | 行为 |
|---|---|
| `handle_input_event(event, cx)` | 把一条核心 `InputEvent` 交给多窗格交互状态机，返回事件是否被消费。 |
| `export_svg(options)` | 把最近一次已构建的场景导出为独立 SVG 字符串；尚未绘制任何场景时返回 `NotRendered`。 |

## 限制

- 本页只覆盖 `KLineChartView`。`klinegp-core` crate 的类型与方法（数据、指标、覆盖物、布局、场景）见 [docs.rs/klinegp-core](https://docs.rs/klinegp-core) 及下方关联指南。
- 仅测试使用的 `*_for_tests` 辅助方法位于测试 feature 之后，本页有意不列出。
- 本页不展开参数签名；当参数类型不明确时，请以 docs.rs 上当前发布版本的签名为准。
- 配置通常在构造时通过 `ChartConfig` 完成；运行时 setter（`set_theme_overrides`、`set_locale`、`set_display_options`、`set_chart_style`、`set_hotkeys` 等）在值未实际变化时返回 `false`。
- `push_tick`、`push_bar` 与 `set_hotkeys` 自身不请求重绘：实时 tick 或完整 bar 的下一帧由宿主调度，快捷键只影响后续按键匹配。
- `link_group()` / `set_link_group()` 只存在于 GPUI 的 `KLineChartView`；TUI 没有联动。`marker_store` 提供的是自由函数，不是视图方法。
- 工作区持久化仅 GPUI 支持。TUI 提供对称的 `time_zone()` / `set_time_zone(zone) -> bool` 宿主 API（下一帧渲染会用新时区重建场景），但没有工作区存储，也没有交互式时区选择器；两个渲染端都不提供时区选择控件。

## 相关链接

- [数据接入](data-integration.md) — 数据方法背后的加载器、tick 与切换行为。
- [指标](indicators.md) — 内置指标目录、图例与参数弹窗。
- [画线与覆盖物](overlays.md) — Overlay 工具、样式与 `overlay_store` 持久化。
- [能力](capabilities.md) — 完整功能面与已知边界。
- [交互与快捷键](interaction.md) — `ChartLinkGroup` 的同步规则与默认 `[`/`]` 标记绑定。
- [事件标记](markers.md) — 标记窗格、形状、统计与 `marker_store`。
