---
title: 错误与校验
description: 公开错误枚举、校验入口、可重试标记以及回调或宿主数据非法时的回退规则。
---

# 错误与校验

本页是公开错误类型与校验入口的速查。KLineGP 通过 `Result`、`bool` 与 `Option` 返回值表达失败；库层没有全局错误回调，也没有日志系统。宿主负责记录或展示错误，并在错误标记为可重试时重试。完整类型定义与文档见 [docs.rs/klinegp](https://docs.rs/klinegp) 与 [docs.rs/klinegp-core](https://docs.rs/klinegp-core)。

## 校验入口

| 校验入口 | 错误类型 |
|---|---|
| `Bar::validate()` 与 `Tick::validate()` | `BarError`、`TickError` |
| `Series::{from_closed, from_closed_with_turnover, append_closed, prepend_closed, apply_tick}` | `SeriesError` |
| `IndicatorKey::validate()` | `IndicatorParamError` |
| `Overlay::validate()` 与 `validate_overlays(&[Overlay])` | `OverlayError` |
| `ChartMarker::validate()` 与 `validate_markers(&[ChartMarker])` | `MarkerError` |
| `OverlayEnvelope::validate()`、`serialize_overlays`、`deserialize_overlays` | `OverlayEnvelopeError` |
| `PriceScale::validate()` | `ScaleError` |
| `IndicatorRegistry::register`、`IndicatorCatalogBuilder::register`、`IndicatorRegistry::build` 以及 View 自定义指标创建或更新（`create_registered_indicator`、`set_registered_indicator_params`） | `IndicatorDefinitionError`；`IndicatorBuildError` |
| `KLineChartView::export_svg` | `SvgExportError` |
| `parse_hex_color(&str)`、`KLineChartView::set_selected_overlay_hex_color(hex, cx)` | `HexColorError` |
| `CustomHotkeyBinding::new(id, key, modifiers)` | `HotkeyBindingError` |

## 按域划分的错误类型

### K 线、tick 与序列

| 错误类型 | 变体 |
|---|---|
| `BarError` | `NonFinite { field }`、`InvalidOhlc { open, high, low, close }`、`NegativeVolume { volume }` |
| `TickError` | `NonFinitePrice`、`NonFiniteVolume`、`NegativeVolumeDelta` |
| `SeriesError` | `Bar`、`NonIncreasingTimestamp { previous, got }`、`PrependNotOlder { existing_ts, got_ts }`、`InvalidTick`、`TurnoverLength { expected, got }`、`InvalidTurnover { index }` |

`BarError::NonFinite { field }` 给出非法字段名（`open`、`high`、`low`、`close` 或 `volume`）。`InvalidOhlc` 在 `high < max(open, close)` 或 `low > min(open, close)` 时报告四个价格。`SeriesError` 透明包装 `Bar` 与 `InvalidTick`，并在时间戳或成交额不匹配时附带出错数值。

### 指标

| 错误类型 | 变体 |
|---|---|
| `IndicatorParamError` | `WrongCount { expected, got }`、`NonFinite`、`NotInteger { index }`、`OutOfRange { index }`、`InvalidRelation(&'static str)` |
| `IndicatorDefinitionError` | `Invalid(String)`、`Duplicate(IndicatorDefId)` |
| `IndicatorBuildError` | `UnknownDefinition(IndicatorDefId)`、`Invalid(String)` |

`InvalidRelation` 承载的关系约束包括 MACD `fast < slow`、SMA `weight <= period`、AO `short < long` 以及 SAR 起始因子不超过上限。调用 `IndicatorParamError::localized_message(locale)` 可获得适合在参数弹窗中展示的本地化文案。

`Band` 校验在注册（`IndicatorRegistry` / `IndicatorCatalogBuilder`）和运行时构建两处都会执行：`other` 越界、自引用（`other` 等于该 Band 自身的 `OutputId`）或目标输出的 `draw` 不是 `Line` / `Step`，在注册时返回 `IndicatorDefinitionError::Invalid`，在运行时构建时返回 `IndicatorBuildError::Invalid`。`IndicatorOutputStyle::validate()` 返回 `bool`：校验 `line_width` 为 `None` 或 `0.5..=8.0` 内的有限值。

### Overlay 与持久化

- `OverlayError::{WrongAnchorCount { kind, expected, got }, NonFiniteAnchor { index, field }, InvalidColorIndex { color_index }, InvalidLineWidth { line_width }, DuplicateId { index, id }, TooManyAnchors { kind, maximum, got }, InvalidText { kind }, TextTooLong { kind, maximum, length }, UnexpectedText { kind }, IdExhausted}`。`InvalidLineWidth` 拒绝 `0.5..=8.0` 之外的值。`InvalidColorIndex` 由 `OverlayColor::validate()` 在 `OverlayColor::Palette` 下标大于等于 8 时返回（错误变体字段名仍为 `color_index`）；`OverlayColor::Custom` 不会触发颜色校验失败。
- `OverlayEnvelopeError::{Json(serde_json::Error), UnsupportedVersion { found, expected }, InvalidOverlay { index, source }, DuplicateId { index, id }}`，`OVERLAY_FORMAT_VERSION = 2`。读取接受版本 `1..=2`（`1` 和 `2`）；`0` 或 `> 2` 返回 `UnsupportedVersion { found, expected: 2 }`。语义非法的 Overlay（锚点错误、调色板下标 >= 8、线宽超出 `0.5..=8.0`）返回 `InvalidOverlay { index, source }`（`source` 为底层 `OverlayError`），而不是 JSON 解析错误。
- `HexColorError` 是由 `thiserror` 实现的错误枚举，目前只有 `HexColorError::InvalidFormat` 一个变体。`parse_hex_color` 对非 trim 后 `#RRGGBB` 或 `#RRGGBBAA` ASCII hex 的输入返回该错误；`set_selected_overlay_hex_color` 将其作为 `Err` 原样返回且不修改状态。
- `HotkeyBindingError` 通过 `thiserror` 实现 `std::error::Error`：`CustomHotkeyBinding::new` 在 `id.trim()` 为空时返回 `HotkeyBindingError::EmptyId`，在 `id.len() > 128` 字节时返回 `HotkeyBindingError::IdTooLong`（恰好 128 字节合法）。`with_custom_binding` 直接接收已构造好的 `CustomHotkeyBinding`。

### 标记

- `MarkerError::{DuplicateId { id }, InvalidLabel, InvalidDetail, TextTooLong { field, max_chars }, InvalidColorIndex { color_index }, NonFiniteAnchor { field }}`；`validate_markers` 还会检查整个列表的 id 唯一性。
- 标记文本限制：`label` 不超过 32 字符，详情 `title` 不超过 64，`summary` 不超过 120，详情最多 8 行且每行不超过 160 字符，`MarkerStyle.color` 中的调色板下标小于 8（自定义 RGBA 颜色不受此限）。文本不做 trim；纯空白文本与控制字符会被拒绝。`ChartMarker.pane` 不由 `MarkerError` 校验。
- `MarkerEnvelopeError::{Json(serde_json::Error), UnsupportedVersion { found, expected }, InvalidMarker { index, source }, DuplicateId { index, id }}`，`MARKER_FORMAT_VERSION = 1`。仅接受版本 1；所有层级（信封、标记、样式、详情以及 `MarkerAnchor` 负载内部）都拒绝未知字段，同时拒绝未知枚举标签与缺失字段。校验在版本检查后只做一趟：各标记按索引校验，随后检查 id 是否与更早条目重复；任何失败都不返回部分列表或 JSON。

### 加载、刻度与 SVG

- `LoadError { message, retryable }`；同一对字段也出现在 `LoadStatus::Error { message, retryable }` 中。`retry_load` 仅在 `retryable` 为 true 时重试；没有 loader 时拒绝重试。
- `ScaleError::{NonFinite, InvalidRange, InvalidPadding, NonPositiveLogRange, InvalidPercentReference}`；`ScaleWarning::{NonPositiveForLog { observed_min }, PercentReferenceFallback}`。警告与降级后的刻度一起返回，而不是作为错误返回。
- `SvgExportError::{InvalidWidth, InvalidHeight, InvalidScale, NotRendered}`；`NotRendered` 仅由视图入口在尚无可绘制场景缓存时产生。

## 降级与回退规则

- **格式化器：** 轴标签回调返回空字符串、纯空白或控制字符文本时回退到内置标签。`TooltipFormatter` 返回空列表会隐藏 tooltip；保留的任一行纯空白或含控制字符时整体回退到内置七行；最多保留前 `MAX_TOOLTIP_LINES = 32` 行。
- **标记：** 窗格不在有效布局中或缺少主价格比例尺（`skipped_unknown_pane`）、Bar 锚点未精确命中（`skipped_missing_bar`）、投影非有限（`skipped_non_finite_anchor`）、Point 锚点越出绘图区（`skipped_outside_plot`）、标签形状宽于绘图区（`skipped_too_wide`），或同侧没有避让空间（`skipped_no_slot`）时，仅本帧跳过该标记；宿主列表不变，`MarkerLayoutStats` 会统计每个类别。失效的悬停或固定 id 会被自动清理。
- **加载：** generation 不匹配时整包丢弃为 `LoadApply::Stale`；没有对应在途请求的重复或伪造响应为 `LoadApply::Ignored`，无副作用；`Failed { retryable }` 决定 `retry_load` 是否可以重试。
- **坐标轴：** 非法的 `AxisRange::Fixed` 回退为 `Auto`；Log 下界非正或 Percent 缺少正基期时降级为 Linear 并给出 `ScaleWarning`。`add_y_axis` 对重复 id 或未知窗格返回 `false`；`create_indicator_on_axis` 将未知轴 id 归一为主轴；`convert_*_on_axis` 对未知轴返回 `None`，不回退。
- **持久化：** `overlay_store` 接受 `1..=2` 版本，拒绝 `1..=2` 之外的版本、非法 Overlay、重复 id 与非法 JSON。`marker_store` 仅接受版本 `1`，拒绝未知字段、非法标记、重复 id 与非法 JSON。`replace_overlays` 和 `replace_markers` 先校验完整列表，失败时保留旧状态。
- **非 `Result` 入口：** `set_overlay_style`、`set_overlay_text` 等 setter 返回 `bool`，失败时不改状态；`create_indicator` 对非法 key 或未知窗格返回 `None`。

## 宿主处理建议

- 先检查 `retryable` 再决定是否提供重试；不可重试的 `LoadError` 应作为永久错误展示。
- 用 `IndicatorParamError::localized_message(locale)` 在指标参数弹窗中显示参数错误。
- 遇到 `UnsupportedVersion` 时不要静默覆盖用户的旧文件，应报告读到的版本与期望版本。
- 记录错误上下文（`index`、`id`、`field`、`kind`），便于定位出错条目。
- 把宿主数据错误视为输入校验失败：在提交前拒绝整批数据。不要依赖库内日志或 panic hook。

## 限制

- 本页只列出公开错误类型与校验或回退约定，不替代 docs.rs 上的 API 文档。
- 部分运行时 API 返回 `bool` 或 `Option`，而不是带类型的错误。
- `LoadError` 只有 `message` 与 `retryable`。
- 库不提供错误码枚举，也没有集中式日志系统。

## 相关链接

- [核心数据类型](api-types.md) — `Bar`、`Tick`、`Series`、`Overlay`、`ChartMarker` 与信封类型。
- [View API 速查](api-view.md) — 运行时方法的返回类型。
- [数据接入](data-integration.md) — 加载、generation 票据与 `LoadApply` 结果。
- [事件标记](markers.md) — 标记文本限制与校验。
- [画线与覆盖物](overlays.md) — Overlay 校验与 `overlay_store` 持久化。
