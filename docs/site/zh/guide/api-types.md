---
title: 核心数据类型
description: klinegp-core 导出的数据、指标、画线、标记、布局、主题与事件类型的字段级速查。
---

# 核心数据类型

本页是 `klinegp-core` 关键类型以及经 `klinegp` 门面重导出类型的字段级速查。数据、指标、画线、标记、布局、比例尺、主题、显示与事件类型按主题分表列出字段与核心语义。完整签名与全部方法见 [docs.rs/klinegp-core](https://docs.rs/klinegp-core) 与 [docs.rs/klinegp](https://docs.rs/klinegp)。

## 门面与模块结构

- `klinegp::core` 重导出 `klinegp-core` crate，包括其模块与顶层类型。
- `klinegp::gpui_adapter` 暴露 GPUI 0.3 适配层（`KLineChartView`、图表元素、painter 与文本缓存）。
- 常用核心与 GPUI 类型直接从 `klinegp` crate 根重导出，因此宿主通常只需依赖 `klinegp`。
- `overlay_store` 门面提供带版本的 Overlay JSON 持久化：`serialize_overlays`、`deserialize_overlays`、`OVERLAY_FORMAT_VERSION` 与 `OverlayEnvelope`。
- `marker_store` 门面（0.8.0 新增）提供带版本的事件标记 JSON 持久化：`serialize_markers`、`deserialize_markers`、`MARKER_FORMAT_VERSION`（1）与 `MarkerEnvelope`；它是纯编解码器，不写文件，也不接触视图。`ChartLinkGroup` 定义在 GPUI 适配层，并由 `klinegp` 重导出。 时区契约 `ChartTimeZone`、`TimeZoneResolver`、`TimeZoneOffset`，以及开启 `iana-timezone` feature 时的 `IanaTimeZone`/`IanaTimeZoneError` 由 `klinegp-core` 与 `klinegp` crate 根导出；`WorkspaceTimeZone` 定义在 `workspace_store` 并由 `klinegp` 重导出。

```rust
use klinegp::core::{Bar, ChartMarker, DataLoader, IndicatorKey, Overlay, Period, Series};
use klinegp::{ChartConfig, KLineChartView, Theme, overlay_store};
```

## 数据与加载类型

| 类型 | 字段与语义 |
|---|---|
| `Bar` | `{ ts: i64, open, high, low, close, volume: f64 }`。`ts` 为 UTC 毫秒。校验要求所有浮点值有限、`volume >= 0`、`high >= max(open, close)` 且 `low <= min(open, close)`；内存布局为 48 字节。 |
| `Tick` | `{ ts: i64, price: f64, volume_delta: f64 }`。`ts` 是由上游行情适配器对齐的桶起始时间；`volume_delta` 必须有限且非负。 |
| `Period` | `#[non_exhaustive]` 枚举：`{ Min1, Min5, Min15, Min30, Hour1, Hour4, Day1, Week1, Month1, Second1, Second5, Second15, Second30, Year1, Custom(PeriodSpec) }`。`PeriodSpec` 为 `{ unit: PeriodUnit, span: u32 }`；`PeriodUnit` 为 `{ Second, Minute, Hour, Day, Week, Month, Year }`。`nominal_ms()` 对固定长度周期（`Second*`、`Min*`、`Hour*`、`Day1` 以及固定单位的自定义跨度）返回 `Some(ms)`，对 `Week1` / `Month1` / `Year1`、日历单位的自定义周期、跨度为 0 与乘法溢出返回 `None`。`is_intraday()` 对秒、分钟、小时周期以及使用这些单位且 `span >= 1` 的自定义周期为真；`label()` 返回 `1m`、`15s`、`1Y`、`2m` 这类短标签。自定义周期 JSON 使用默认外部标签形状 `{"Custom":{"unit":"Minute","span":2}}`；`"Min1"` 等旧 JSON 值仍可读取。 |
| `SymbolId` | 由 `Series` 保存的标的标识。 |
| `SymbolMeta` | `{ price_precision: Option<u8>, volume_precision: Option<u8>, display_name: Option<SmolStr> }`。按标的覆盖价格精度、成交量精度与无障碍名称的展示元数据；精度为 `None` 时回退到 `DisplayOptions`，`display_name` 仅影响无障碍摘要。不作为 `Series` 的一部分序列化，也不被加载器消费。 |
| `Series` | 时间严格递增的 bar 序列，最多包含一根可变的 forming bar 与可选成交额副列。用 `new`、`from_closed` 或 `from_closed_with_turnover` 构造；用 `len`、`get`、`last`、`closed`、`forming` 与 `turnover_at` 读取。 |
| `TickOutcome` | tick 推入结果：`UpdatedForming`、`RolledForming`、`StartedForming` 或 `Dropped(DropReason)`。 |
| `DropReason` | tick 被丢弃的原因：`StaleLowerTs` 或 `AlreadyClosed`，两者都携带被比较的时间戳。 |
| `DataLoader` | 宿主实现的 trait：`load(&self, LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>>`。 |
| `LoadRequest` | `{ symbol: SymbolId, period: Period, before_ts: Option<i64>, limit: usize }`。`before_ts` 为 `None` 表示请求最新页。 |
| `LoadResponse` | `{ bars: Vec<Bar>, turnover: Option<Vec<f64>>, has_more_older: bool }`。`turnover` 存在时必须与 `bars` 等长且每项有限非负。 |
| `LoadError` | `{ message: String, retryable: bool }`。 |
| `LoadKind` | `{ Latest, Older }`：最新页替换或向前前插更早历史。 |
| `LoadStatus` | `{ Idle, Loading, Loaded, Error { message, retryable } }`。 |
| `RequestTicket` | `{ generation: u64, kind: LoadKind, request: LoadRequest }`，用于把异步结果交回控制器。 |
| `LoadApply` | `Stale` 与 `Ignored` 无字段；`Replaced { has_more_older: bool }`、`Prepended { count: usize, has_more_older: bool }` 与 `Failed { retryable: bool }` 携带各自的结果字段。 |
| `DEFAULT_LOAD_LIMIT` | `500`：每页默认请求的 bar 数量。 |

## 指标类型

| 类型 | 字段与语义 |
|---|---|
| `IndicatorKind` | 27 个内置指标的枚举；`IndicatorKind::ALL` 按下表顺序列出全部种类。 |
| `IndicatorId` | `pub struct IndicatorId(pub u32)`，由视图或 `IndicatorSet` 分配。 |
| `IndicatorKey` | `{ kind: IndicatorKind, params: IndicatorParams }`。`default_for` 生成默认参数；快捷构造器创建常用键；`validate()` 校验个数、有限性、整数、范围与参数关系。 |
| `IndicatorBinding` | `{ id: IndicatorId, pane: PaneId, key: IndicatorKey, y_axis_id: Option<YAxisId> }`，在构造视图时使用。 |
| `IndicatorSpec` | 实例身份：`Builtin(IndicatorKey)` 或 `Custom(CustomIndicatorKey)`。 |
| `CustomIndicatorKey` | `{ definition: IndicatorDefId, params: IndicatorParams }`，用 `CustomIndicatorKey::new(def_id, params)` 构造。 |
| `IndicatorDefinition` | 编译期自定义指标 trait：`id`、`name`、`parameters` 与 `build`。 |
| `Indicator` | 计算定义 trait：`outputs`、`warmup`、`create_state` 以及带默认实现的 `recompute_all`。 |
| `IndicatorState` | 增量状态 trait：`step`、可选的 `step_with_turnover` 与常量大小 `snapshot`。 |
| `IndicatorParamSpec` | `{ label: &'static str, default: f64, min: f64, max: f64, integer: bool }`；用 `new`、`integer` 或 `decimal` 构造。 |
| `OutputSpec` | `{ id: OutputId, name, draw: OutputDraw, color: OutputColor }`。 |
| `OutputDraw` | `#[non_exhaustive]` `{ Line, Step, Histogram, Circle, Band { other: OutputId } }`；`Step` 画阶梯线，`Band` 在自身与 `other` 的 `Line`/`Step` 边界间填充。 |
| `OutputColor` | `{ Palette(u8), Volume, Sign, Midpoint, Rising }` 主题颜色语义。 |
| `IndicatorCatalog` / `IndicatorCatalogBuilder` | 跨 View 共享只读定义目录（`register(Arc<dyn IndicatorDefinition>) -> Result<(), IndicatorDefinitionError>` 在 `&mut self` 上返回 `Result`，`build()`、`get`、`len`、`is_empty`、`ids`、`catalog.build(&CustomIndicatorKey)`）；通过 `set_indicator_catalog` 挂载到 View。 |
| `IndicatorOutputStyle` | 逐输出样式覆盖 `{ color: Option<Color>, line_width: Option<f64> }`（`Default` 全 `None`；`validate()` 要求 `line_width` 在 `0.5..=8.0`）；由 `set_indicator_output_style`、`clear_indicator_output_style`、`indicator_output_style` 管理。 |
| `IndicatorSnapshot` / `IndicatorSnapshotSpec` / `IndicatorOutputSnapshot` | 仅捕获的快照 `{ spec, pane, y_axis_id, outputs }`，来自 `view.indicator_snapshots()` / `IndicatorSet::snapshots()`；`spec` 的 serde `tag = "type"` 为 `"builtin"`（`kind`、`params`）或 `"custom"`（`definition`、`params`），输出 `{ visible: bool（默认 true）, style: Option<IndicatorOutputStyle>（默认时省略） }`；辅助方法 `to_indicator_spec()`、`builtin_key()`。 |
| `OutputId` | `pub struct OutputId(pub usize)`，0 基输出下标。 |

## 画线与标记类型

| 类型 | 字段与语义 |
|---|---|
| `Overlay` | `{ id: OverlayId, kind: OverlayKind, anchors: SmallVec<[DataPoint; 2]>, text: Option<String>, style: OverlayStyle, locked: bool, visible: bool }`。 |
| `OverlayId` | `pub struct OverlayId(pub u32)`；新分配的 id 从 1 起。 |
| `OverlayKind` | 18 个内置工具：`TrendLine`、`Ray`、`HorizontalLine`、`VerticalLine`、`Rect`、`Fibonacci`、`FibRetracement`、`HorizontalRay`、`HorizontalSegment`、`VerticalRay`、`VerticalSegment`、`StraightLine`、`PriceLine`、`ParallelChannel`、`ParallelStraightLine`、`Brush`、`SimpleAnnotation`、`SimpleTag`。 |
| `OverlayStyle` | `{ color: OverlayColor, line_width: f64, line_style: OverlayLineStyle, fill: bool, show_labels: bool }`（已移除 `color_index` 字段；改用 `OverlayColor::Palette(i)`）。 |
| `OverlayLineStyle` | `#[non_exhaustive]` `{ Solid, Dashed, Dotted }`；JSON 为 snake_case `"solid"`/`"dashed"`/`"dotted"`（兼容别名 `"Solid"`/`"Dashed"`/`"Dotted"`）；`Dotted` 使用 `Dash { on: 1.5, off: 3.0 }`。 |
| `OverlayColor` | `Palette(u8)`（`0..8` 调色板下标，`index >= 8` 时 `validate()` 返回 `OverlayError::InvalidColorIndex`）或 `Custom(Color)`（任意 RGBA）；serde 为 `{"palette":3}` 或 `{"custom":{"r":1,"g":2,"b":3,"a":128}}`；`resolve(theme)`。 |
| `parse_hex_color` / `format_hex_color` | `parse_hex_color(&str) -> Result<Color, HexColorError>` 解析 trim 后的 `#RRGGBB`/`#RRGGBBAA`，否则返回 `HexColorError::InvalidFormat`；`format_hex_color(Color) -> String` 返回大写 `#RRGGBB`（忽略 alpha）。 |
| `OverlayFilter` / `OverlayRemoval` | 过滤器 `{ kind: Option<OverlayKind>, locked: Option<bool>, visible: Option<bool> }`（`Default` 全 `None`，`matches(&Overlay)`）；`remove_overlays` / `remove_overlays_matching` 返回结果 `{ removed, skipped_locked, skipped_unknown }`（id 来自 `overlay_ids`）。 |
| `DataPoint` | `{ time_ms: f64, price: f64 }`：连续 UTC 毫秒时间与原始价格。 |
| `SnapOptions` | `{ snap_ohlc, price_step, bar_center, crosshair, tolerance_px }`，默认容差为 8 逻辑 px。 |
| `OverlayEnvelope` | `{ version: u32, overlays: Vec<Overlay> }`；写入版本 `OVERLAY_FORMAT_VERSION` 为 `2`，`deserialize_overlays` 接受 `1..=2`（`1` 与 `2`）。 |
| `OverlayClipboard` | `{ version: u32, overlays: Vec<Overlay> }`；`OVERLAY_CLIPBOARD_FORMAT_VERSION = 1`；`OverlayClipboard::new(overlays)` 校验非空、每个 Overlay 合法与 id 唯一，并在负载中保留原始 id。 |
| `OverlayClipboardError` | GPUI 粘贴/再制错误：`InvalidClipboard`、`InvalidOffset`、`InsufficientBarSpacing`、`Overlay(OverlayError)` 或 `IdExhausted`；所有失败路径零副作用。 |
| `ClipboardEnvelopeError` | 门面 JSON 错误：`Json`、`UnsupportedVersion { found, expected }`、`Empty`、`InvalidOverlay { index, source }` 或 `DuplicateId { index, id }`；`serialize_overlay_clipboard` / `deserialize_overlay_clipboard` 暴露 v1 信封。 |
| `PasteOffset` | `{ Auto, None, Data { time_ms, price } }`，用于 `paste_overlays`；`Auto` 将剪贴板包围盒中心映射到十字光标，或在无十字光标时回退到十 bar 等效时间偏移；`None` 保持锚点；`Data` 添加统一有限位移。 |
| `validate_overlay_text` | `validate_overlay_text(kind, text) -> Result<(), OverlayError>`；供 `Overlay::validate` 与宿主模态提交共用的文本规则（非空、不含控制字符/换行、最多 `OVERLAY_TEXT_MAX_CHARS = 160` 个 Unicode 标量；非文本类返回 `UnexpectedText`）。 |
| `ChartMarker` | `{ id: MarkerId, pane: PaneId, anchor: MarkerAnchor, label: String, style: MarkerStyle, detail: Option<MarkerDetail> }`；宿主拥有的只读标记数据。`ChartMarker::new` 将 `pane` 默认为 `PaneId(0)`（主图价格窗格），并提供 `with_pane`、`with_style` 与 `with_detail` 构造器；`pane` 不由 `validate_markers` 校验，布局会跳过有效布局中不存在的窗格。 |
| `MarkerId` | `pub struct MarkerId(pub u64)`，由宿主分配并在标记列表内唯一。 |
| `MarkerAnchor` | `Bar { time_ms: f64, side: MarkerSide }` 或 `Point { time_ms: f64, price: f64, side: MarkerSide }`。 |
| `MarkerSide` | `{ Above, Below }`。 |
| `MarkerStyle` | `{ color: OverlayColor, shape: MarkerShape }`；`Default` 为 `OverlayColor::Palette(0)` + `MarkerShape::Bubble`。`validate()` 接受 `0..8` 的调色板下标与任意 `Custom` RGBA，并将越界调色板下标映射为 `MarkerError::InvalidColorIndex { color_index }`。原 `color_index: u8` 字段已移除（0.8.0）。 |
| `MarkerShape` | `{ Bubble, Dot, Flag }`（`Clone, Copy, Debug, Default, PartialEq, Eq, Hash`；JSON snake_case 为 `bubble`/`dot`/`flag`）。`Bubble` 是默认胶囊标签，`Dot` 是 8×8 的锚点圆点，不带文本/引线/避让，`Flag` 是参与避让的紧凑带内边距标签。 |
| `MarkerDetail` | `{ title: Option<String>, summary: Option<String>, lines: Vec<String> }`；至少需要一项文本。 |
| `MarkerError` | 校验失败：`DuplicateId`、`InvalidLabel`、`InvalidDetail`、`TextTooLong`、`InvalidColorIndex` 或 `NonFiniteAnchor`。 |
| `MarkerBubbleLayout` | `{ id: MarkerId, pane: PaneId, shape: MarkerShape, anchor: Point, bubble_rect: Rect, leader_end: Point, color: OverlayColor }`；最终布局中的一个已放置形状。`bubble_rect` 同时是命中矩形（对 Dot 而言是点的包围盒）；对 Dot 而言 `leader_end` 等于锚点。 |
| `MarkerCardLayout` | `{ marker_id: MarkerId, kind: MarkerCardKind, rect: Rect, lines: Vec<String>, color: OverlayColor }`；`MarkerCardKind` 为 `{ Hover, Active }`。 |
| `MarkerFrameLayout` | `{ bubbles: Vec<MarkerBubbleLayout>, card: Option<MarkerCardLayout>, stats: MarkerLayoutStats }`；`bubbles` 保存所有已放置形状，先按有效窗格顺序、再按宿主列表顺序排列。 |
| `MarkerLayoutStats` | 每帧布局统计：`total`、`placed`、`skipped`、`bubbles`、`dots`、`flags`、`skipped_unknown_pane`、`skipped_missing_bar`、`skipped_non_finite_anchor`、`skipped_outside_plot`、`skipped_too_wide`、`skipped_no_slot` 与 `max_stack_depth`（单个 `(pane, side)` 上已放置标签形状的最大数量，无标签形状时为 0）。不变量：`total == placed + skipped`、`skipped == sum(skipped_*)`、`placed == bubbles + dots + flags`。 |
| `layout_marker_frame_panes` | 多窗格布局入口：`layout_marker_frame_panes(series, viewport, solved, axis_scales, markers, hovered, active) -> MarkerFrameLayout`。`layout_marker_frame` / `layout_marker_bubbles` 仍是 `PaneId(0)` 的单窗格包装；`layout_marker_card` 保持签名不变。 |
| `MarkerEnvelope` / `MarkerEnvelopeError` | `MarkerEnvelope { version: u32, markers: Vec<ChartMarker> }`，带 `new` 与 `validate`；`MARKER_FORMAT_VERSION = 1`。错误变体：`Json(serde_json::Error)`、`UnsupportedVersion { found, expected }`、`InvalidMarker { index, source }` 与 `DuplicateId { index, id }`（0 基下标）。门面函数 `serialize_markers(&[ChartMarker]) -> Result<String, MarkerEnvelopeError>` 与 `deserialize_markers(&str) -> Result<Vec<ChartMarker>, MarkerEnvelopeError>`。严格 JSON：仅接受版本 1（`0`/`2+` 不支持），所有层级都拒绝未知字段，且只做一趟校验（先校验版本，再按索引校验各标记，然后对更早条目做 id 重复检查），任何失败都不产生部分输出。 |

## 布局与比例尺类型

| 类型 | 字段与语义 |
|---|---|
| `Viewport` | `{ right: f64, bar_width: f64, right_padding_ratio: f64 }`。`right` 是绘图区右边界处的连续索引。 |
| `PaneId` | `pub struct PaneId(pub u32)`，0 基。初始布局按顺序分配 id；运行时新建窗格取当前最大 id 的 checked +1，删除窗格不重排其余 id。 |
| `PaneInsert` | `{ After(PaneId), End }`；运行时新建指标窗格的插入位置：插入到指定窗格之后，或追加到完整布局末尾。 |
| `PaneKind` | `{ Main, Volume, Indicator(IndicatorId) }`。 |
| `ChartLayout` | `{ panes: Vec<Pane>, x_axis_height: f64, y_axis_width: f64, gap: f64 }`；`analysis_default()` 与 `single_main()` 构建标准布局。 |
| `Pane` | `{ id: PaneId, kind: PaneKind, height_ratio: f64, y_axes: Vec<YAxis>, indicators: Vec<IndicatorId> }`。 |
| `YAxis` | `{ id: YAxisId, side: YAxisSide, inside: bool, mode: PriceScaleMode, reverse: bool, range: AxisRange }`。 |
| `YAxisId` | `pub struct YAxisId(pub u32)`；`YAxisId::PRIMARY` 为 `YAxisId(0)`。 |
| `YAxisSide` | `{ Left, Right }`。 |
| `AxisRange` | `{ Auto, Fixed { min: f64, max: f64 } }`。 |
| `AxisLayoutOptions` | `{ x_axis_height: f64, y_axis_width: f64, gap: f64 }`，单位为逻辑 px。 |
| `PriceScaleMode` | `{ Linear, Log, Percent }`。 |
| `PriceScale` | `{ mode: PriceScaleMode, min: f64, max: f64, top_pad_ratio: f64, bottom_pad_ratio: f64, reference_price: Option<f64>, reverse: bool }`。 |
| `ChartSceneInput` | 公共场景组装输入；包含 `time_zone: &ChartTimeZone`（0.9.0 起必填）、`selected_overlays: &[OverlayId]`（按绘制顺序的多选）与 `marquee: Option<Rect>`（活动框选矩形）。需更新外部结构体字面量；这些字段都是借用引用。 |

## 主题、显示与格式类型

| 类型 | 字段与语义 |
|---|---|
| `Theme` | 十二个 token：`bg`、`grid`、`axis_line`、`axis_text`、`up`、`down`、`volume_up`、`volume_down`、`crosshair`、`tooltip_bg`、`tooltip_text` 与 `series_palette: [Color; 8]`。 |
| `ThemeOverrides` | 同名十二个 token 的 `Option` 字段；未设置的 token 沿用基主题。 |
| `Color` | `{ r: u8, g: u8, b: u8, a: u8 }`，sRGB 直通（非预乘）alpha。 |
| `DisplayOptions` | `{ price_precision: Option<u8>, volume_precision: Option<u8>, group_thousands: bool, trim_trailing_zeros: bool, show_timezone_suffix: bool }`（`Clone, Copy, Debug, PartialEq`；0.9.0 移除了 `timezone` 字段与 `format_tooltip_time` 方法）。`volume_precision` 默认为 `None`，保持两位成交量小数。`with_symbol_meta(Option<&SymbolMeta>)` 是唯一合并入口：标的精度优先于全局值。 |
| `TimeZoneOffset` | 以分钟计的固定 UTC 偏移（`-840..=840`，东为正），带 `UTC`、返回 `Option<Self>` 的 `new(minutes)` 与生成 `UTC` / `UTC+8` / `UTC+5:30` 形式标签的 `label()`；用于固定 `ChartTimeZone`。 |
| `ChartTimeZone` | 图表级时区：`Fixed(TimeZoneOffset)` 或 `Resolver(Arc<dyn TimeZoneResolver>)`；`Clone` 但不是 `Copy`，`Default` 为 `Fixed(TimeZoneOffset::UTC)`。提供 `fixed(offset)`、`resolver(Arc<dyn TimeZoneResolver>)`、`offset_at(utc_ms) -> TimeZoneOffset`、`label_at(utc_ms) -> String`、`format_tooltip_time(ts_ms, show_suffix) -> String`、`fixed_offset() -> Option<TimeZoneOffset>` 与 `identifier() -> Option<&str>`；相等性按固定偏移的值、resolver 的 `Arc::ptr_eq` 比较。受 feature 控制的 `iana(identifier) -> Result<Self, IanaTimeZoneError>` 需要 `iana-timezone`。 |
| `TimeZoneResolver` | 宿主 trait（`Send + Sync + 'static`）：必须实现 `offset_at(&self, utc_ms: i64) -> TimeZoneOffset`，默认实现 `label_at(&self, utc_ms: i64) -> String`（偏移标签）与 `identifier(&self) -> Option<&str>`（`None`）。每个显示时间戳调用一次；必须具有确定性，且不得读取系统时区或当前时间。 |
| `IanaTimeZone` / `IanaTimeZoneError` | 仅 `iana-timezone` feature：`IanaTimeZone::new(identifier) -> Result<Self, IanaTimeZoneError>` 使用 `jiff 0.2.46` 内置 tzdb 解析 IANA 规则；`UnknownIdentifier(String)` 覆盖空标识与未知名称；`identifier()` 返回保存的名称；标签为 `UTC-5` 这类数值偏移；超出 jiff 范围的时间戳回退 UTC。 |
| `Locale` | `{ ZhCn, EnUs }`；`Locale::ALL` 列出两者，默认 `ZhCn`。 |
| `AxisTickFormatters` | 可选的价格与时间刻度标签回调，用 `new`、`with_price` 与 `with_time` 构造。 |
| `PriceLabelContext` | `{ pane: PaneId, axis_id: YAxisId, mode: PriceScaleMode, value: f64 }`；`value` 始终是原始价格。 |
| `TimeLabelContext` | `{ period: Period, index: usize, timestamp_ms: i64, timezone: TimeZoneOffset }`；`timezone` 是该刻度 `timestamp_ms` 在图表时区下解析出的本地偏移。 |
| `TooltipFormatter` | 可选的 OHLC tooltip 行回调，用 `new` 与 `with_lines` 构造。 |
| `TooltipContext` | `{ pane: PaneId, index: usize, period: Period, bar: Bar, previous_close: Option<f64>, change_percent: Option<f64> }`。 |
| `MAX_TOOLTIP_LINES` | `32`：自定义 tooltip 的最大行数。 |
| `BigNumberStyle` | `{ International, Chinese }`（`Clone, Copy, Debug, PartialEq, Eq`），供 `format_big_number(value: f64, decimals: u8, style: BigNumberStyle) -> String` 使用：`K`/`M`/`B`/`T` 或 `万`/`亿`/`万亿` 后缀，按四舍五入后显示值升档，`decimals` 上限 `MAX_PRICE_PRECISION`（12）。 |

## 事件类型

| 类型 | 字段与语义 |
|---|---|
| `ChartEvent` | 16 个变体：`VisibleRangeChanged`、`CrosshairChanged`、`OverlaysChanged`、`SelectionChanged { selected_overlay, selected_overlays }`、`OverlayToolChanged`、`MarkersChanged`、`MarkerInteractionChanged`、`RealtimeStatusChanged`、`PanesChanged`、`HistoryChanged { can_undo, can_redo, undo_depth, redo_depth }`、`ViewportAction`、`CandleBarClicked`、`PaneDividerDragged`、`CustomHotkey`、`OverlayTextEditRequested { overlay, current_text }` 与 `OverlayTextEditClosed { overlay, committed }`。 |
| `ChartLinkGroup` | GPUI 视图联动句柄（`klinegp_gpui::ChartLinkGroup`，由 `klinegp` 重导出）：`#[derive(Clone)]`，共享的 `Rc<RefCell<...>>` 成员表（非 `Send`/`Sync`；仅限 GPUI 主线程），提供 `new()` 与 `member_count()`（存活的弱成员；惰性清理已释放视图）。成员仅以 `WeakEntity<KLineChartView>` 保存。视图通过 `link_group()` / `set_link_group(Option<ChartLinkGroup>, cx) -> bool` 加入；传入同一组返回 `false`，挂接不会立即同步，切换会从旧组注销，`None` 则退出。仅联动主窗格的可见时间窗口与十字光标；不在 `ChartEvent` 中、不序列化、不进入 `workspace_store`；TUI 不支持。 |
| `HotkeyAction`（标记动作） | 0.8.0 向 `#[non_exhaustive]` 枚举追加 `PreviousMarker` 与 `NextMarker`；默认未修改绑定为 `[`（上一个）与 `]`（下一个），属于 `HotkeyBindings::default_bindings()`，并在 `builtin_enabled` 开启时通过 `default_action_for` 查询。导航覆盖各窗格中带 detail 的已放置标记，按锚点时间、再按宿主顺序排序，并循环。 |
| `RestoreOptions` / `RestoreStrategy` | `RestoreOptions { strategy }`；`RestoreStrategy` 为 `{ Strict, SkipUnknown }`（默认 `Strict`）。`SkipUnknown` 仅跳过未注册自定义指标定义，并在 `RestoreReport` 中记录 `SkippedIndicator { index, id, definition, reason }`。 |
| `WorkspaceEnvelope` | `{ version: u32, overlays: WorkspaceOverlays, indicators: Vec<WorkspaceIndicator>, panes: Vec<WorkspacePane>, chart_style: ChartStyle, display: DisplayOptions, time_zone: WorkspaceTimeZone, theme_overrides: ThemeOverrides }`；`WORKSPACE_FORMAT_VERSION = 2`，内嵌 Overlay 版本 `WORKSPACE_OVERLAY_FORMAT_VERSION = 2`。`WorkspacePane` 包含 `{ pane, kind, height_ratio, y_axes }`。 |
| `WorkspaceTimeZone` | `{ Fixed(TimeZoneOffset), Iana(String) }`。v2 wire 为 `{"kind":"fixed","offset_minutes":480}` 或 `{"kind":"iana","identifier":"Asia/Shanghai"}`；v1 文档（`display.timezone_minutes`）读取时映射为 `Fixed`，写出始终为 v2；自定义 resolver 不可序列化。 |
| `WorkspaceError` | 严格编解码/恢复错误，包括 `Json`、`UnsupportedVersion`、`UnsupportedOverlayVersion`、`UnsupportedTimeZone { reason }`（自定义 resolver 快照、未启用 feature 时读取 IANA、空或未知标识）、`InvalidDisplay { field, reason }`（例如 v1 的 `timezone_minutes` 或 v2 的 `time_zone.offset_minutes`）、`InvalidOverlay`、`DuplicateOverlayId`、`DuplicateIndicatorId`、`DuplicatePaneId`、`UnknownPane`、`UnknownIndicatorInPane`、`UnknownIndicator` 以及参数/范围错误；任何失败都不修改 View。 |
| `CustomHotkeyBinding` / `HotkeyBindingError` | `{ pub id: SmolStr, pub key: HotkeyKey, pub modifiers: Modifiers }`；`new` 拒绝空白 id（`EmptyId`）或超过 128 字节（`IdTooLong`）。用 `HotkeyBindings::with_custom_binding` 绑定（区别于内置 `with_binding`），触发 `ChartEvent::CustomHotkey { id: SmolStr }`。 |
| `ViewportActionKind` | `{ Zoom, Scroll }`：`ViewportAction` 的动作类型。 |
| `ChartEventListener` | 可克隆的回调表，提供 `new`、`with_handler`、`add_handler`、`remove_handler`、`clear_handlers`、`handler_count`、`has_handler` 与 `dispatch`。 |
| `ChartEventSubscriptionId` | 由 `ChartEventListener` 分配的单调订阅 id，移除后不复用。 |

## 限制

- 本页只是字段与语义速查，不是完整 API 参考；详细签名、trait 约束与全部方法链见 docs.rs。
- 部分类型还有更多辅助方法，本页有意省略；行为见各专题指南，签名见 docs.rs。
- 跨 crate 重导出以 `klinegp/src/lib.rs` 为准；门面把 core 模块与无歧义的 GPUI 类型提升到 crate 根，GPUI 模块仍位于 `gpui_adapter` 之下。
- 本页字段描述对应当前发布版本；后续版本的新增项请查阅 CHANGELOG。

## 相关链接

- [View API 速查](api-view.md) — `KLineChartView` 的分组方法表。
- [配置与布局](api-config.md) — `ChartConfig` 字段与默认布局。
- [数据接入](data-integration.md) — 在实际项目中使用 `Series`、`DataLoader` 与 `Tick`。
- [指标](indicators.md) — 内置指标目录与参数规则。
- [画线与覆盖物](overlays.md) — Overlay 工具、样式与 `overlay_store` 持久化。
- [事件标记](markers.md) — 标记校验、布局与交互。
- [事件](events.md) — `ChartEvent` 负载与派发顺序。
- [快速开始](getting-started.md) — 安装 crate 并运行示例。
