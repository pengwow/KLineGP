# Core Data Types

This page is a field-level quick reference for the key types exported by `klinegp-core` and re-exported through the `klinegp` facade. Data, indicator, overlay, marker, layout, scale, theme, display and event types are grouped in tables with their fields and core semantics. Full signatures and every method live on [docs.rs/klinegp-core](https://docs.rs/klinegp-core) and [docs.rs/klinegp](https://docs.rs/klinegp).

## Facade and module layout

- `klinegp::core` re-exports the `klinegp-core` crate, including its modules and top-level types.
- `klinegp::gpui_adapter` exposes the GPUI 0.3 adapter layer (`KLineChartView`, the chart element, painter and text cache).
- Common core and GPUI types are re-exported directly from the `klinegp` crate root, so host code usually depends on `klinegp` alone.
- The `overlay_store` facade provides versioned Overlay JSON persistence: `serialize_overlays`, `deserialize_overlays`, `OVERLAY_FORMAT_VERSION` and `OverlayEnvelope`.
- The `marker_store` facade (new in 0.8.0) provides versioned event-marker JSON persistence: `serialize_markers`, `deserialize_markers`, `MARKER_FORMAT_VERSION` (1) and `MarkerEnvelope`; it is a pure codec and does not write files or touch a view. `ChartLinkGroup` is defined in the GPUI adapter and re-exported by `klinegp`. The time zone contracts `ChartTimeZone`, `TimeZoneResolver`, `TimeZoneOffset` and, with the `iana-timezone` feature, `IanaTimeZone`/`IanaTimeZoneError` are exported from `klinegp-core` and the `klinegp` crate root; `WorkspaceTimeZone` is defined in `workspace_store` and re-exported by `klinegp`.

```rust
use klinegp::core::{Bar, ChartMarker, DataLoader, IndicatorKey, Overlay, Period, Series};
use klinegp::{ChartConfig, KLineChartView, Theme, overlay_store};
```

## Data and loading types

| Type | Fields and semantics |
|---|---|
| `Bar` | `{ ts: i64, open, high, low, close, volume: f64 }`. `ts` is UTC milliseconds. Validation requires finite values, `volume >= 0`, `high >= max(open, close)` and `low <= min(open, close)`. The in-memory layout is 48 bytes. |
| `Tick` | `{ ts: i64, price: f64, volume_delta: f64 }`. `ts` is the bucket start timestamp aligned by the upstream feed; `volume_delta` must be finite and non-negative. |
| `Period` | `#[non_exhaustive]` enum: `{ Min1, Min5, Min15, Min30, Hour1, Hour4, Day1, Week1, Month1, Second1, Second5, Second15, Second30, Year1, Custom(PeriodSpec) }`. `PeriodSpec` is `{ unit: PeriodUnit, span: u32 }`; `PeriodUnit` is `{ Second, Minute, Hour, Day, Week, Month, Year }`. `nominal_ms()` returns `Some(ms)` for fixed-length periods (`Second*`, `Min*`, `Hour*`, `Day1` and fixed-unit custom spans) and `None` for `Week1` / `Month1` / `Year1`, calendar custom units, zero spans and overflow. `is_intraday()` is true for second, minute and hour periods and custom spans with those units when `span >= 1`; `label()` returns short labels such as `1m`, `15s`, `1Y` and `2m`. Custom JSON uses the default externally tagged shape `{"Custom":{"unit":"Minute","span":2}}`; older JSON values such as `"Min1"` remain readable. |
| `SymbolId` | Instrument identifier stored by a `Series`. |
| `SymbolMeta` | `{ price_precision: Option<u8>, volume_precision: Option<u8>, display_name: Option<SmolStr> }`. Per-symbol display overrides for price precision, volume precision and accessible naming. Unset precision falls back to `DisplayOptions`; `display_name` only affects accessible summaries. Not serialized as part of `Series` and not consumed by loaders. |
| `Series` | Time-ascending bars with a unique optional forming bar and an optional turnover sidecar. Construct with `new`, `from_closed` or `from_closed_with_turnover`; read with `len`, `get`, `last`, `closed`, `forming` and `turnover_at`. |
| `TickOutcome` | Result of a tick push: `UpdatedForming`, `RolledForming`, `StartedForming` or `Dropped(DropReason)`. |
| `DropReason` | Why a tick was dropped: `StaleLowerTs` or `AlreadyClosed` (both carry the compared timestamps). |
| `DataLoader` | Host-implemented trait: `load(&self, LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>>`. |
| `LoadRequest` | `{ symbol: SymbolId, period: Period, before_ts: Option<i64>, limit: usize }`. `before_ts` is `None` for the newest page. |
| `LoadResponse` | `{ bars: Vec<Bar>, turnover: Option<Vec<f64>>, has_more_older: bool }`. `turnover`, when present, must match `bars` in length and contain finite non-negative values. |
| `LoadError` | `{ message: String, retryable: bool }`. |
| `LoadKind` | `{ Latest, Older }`: newest-page replacement or prepending older history. |
| `LoadStatus` | `{ Idle, Loading, Loaded, Error { message, retryable } }`. |
| `RequestTicket` | `{ generation: u64, kind: LoadKind, request: LoadRequest }` used to return an asynchronous result to the controller. |
| `LoadApply` | `Stale` and `Ignored` carry no fields; `Replaced { has_more_older: bool }`, `Prepended { count: usize, has_more_older: bool }` and `Failed { retryable: bool }` carry their result details. |
| `DEFAULT_LOAD_LIMIT` | `500`: default number of bars requested per page. |

## Indicator types

| Type | Fields and semantics |
|---|---|
| `IndicatorKind` | Enum of the 27 built-in indicators; `IndicatorKind::ALL` lists them in table order. |
| `IndicatorId` | `pub struct IndicatorId(pub u32)`, assigned by the view or `IndicatorSet`. |
| `IndicatorKey` | `{ kind: IndicatorKind, params: IndicatorParams }`. `default_for` builds the default parameters; shorthand constructors create common keys; `validate()` checks count, finiteness, integers, ranges and relations. |
| `IndicatorBinding` | `{ id: IndicatorId, pane: PaneId, key: IndicatorKey, y_axis_id: Option<YAxisId> }`, consumed at view construction. |
| `IndicatorSpec` | Instance identity: `Builtin(IndicatorKey)` or `Custom(CustomIndicatorKey)`. |
| `CustomIndicatorKey` | `{ definition: IndicatorDefId, params: IndicatorParams }`, built with `CustomIndicatorKey::new(def_id, params)`. |
| `IndicatorDefinition` | Trait for compile-time custom indicators: `id`, `name`, `parameters` and `build`. |
| `Indicator` | Trait for computation definitions: `outputs`, `warmup`, `create_state` and a default `recompute_all`. |
| `IndicatorState` | Incremental state trait: `step`, an optional `step_with_turnover` and a constant-size `snapshot`. |
| `IndicatorParamSpec` | `{ label: &'static str, default: f64, min: f64, max: f64, integer: bool }`; construct with `new`, `integer` or `decimal`. |
| `OutputSpec` | `{ id: OutputId, name, draw: OutputDraw, color: OutputColor }`. |
| `OutputDraw` | `#[non_exhaustive]` `{ Line, Step, Histogram, Circle, Band { other: OutputId } }`; `Step` draws step lines, `Band` fills between its own and `other`’s `Line`/`Step` boundary. |
| `OutputColor` | `{ Palette(u8), Volume, Sign, Midpoint, Rising }` theme colour semantics. |
| `IndicatorCatalog` / `IndicatorCatalogBuilder` | Shared read-only definition directory (`register(Arc<dyn IndicatorDefinition>) -> Result<(), IndicatorDefinitionError>` on `&mut self`, `build()`, `get`, `len`, `is_empty`, `ids`, `catalog.build(&CustomIndicatorKey)`); attached per view via `set_indicator_catalog`. |
| `IndicatorOutputStyle` | `{ color: Option<Color>, line_width: Option<f64> }` per-output style override (`Default` all `None`; `validate()` allows `line_width` in `0.5..=8.0`); managed with `set_indicator_output_style`, `clear_indicator_output_style`, `indicator_output_style`. |
| `IndicatorSnapshot` / `IndicatorSnapshotSpec` / `IndicatorOutputSnapshot` | Capture-only `{ spec, pane, y_axis_id, outputs }` from `view.indicator_snapshots()` / `IndicatorSet::snapshots()`; `spec` tag `"type"` = `"builtin"` (`kind`, `params`) or `"custom"` (`definition`, `params`), output `{ visible: bool (default true), style: Option<IndicatorOutputStyle> }` (default style omitted); `to_indicator_spec()`, `builtin_key()`. |
| `OutputId` | `pub struct OutputId(pub usize)`, the zero-based output index. |

## Overlay and marker types

| Type | Fields and semantics |
|---|---|
| `Overlay` | `{ id: OverlayId, kind: OverlayKind, anchors: SmallVec<[DataPoint; 2]>, text: Option<String>, style: OverlayStyle, locked: bool, visible: bool }`. |
| `OverlayId` | `pub struct OverlayId(pub u32)`; new ids are allocated starting at 1. |
| `OverlayKind` | 18 built-in tools: `TrendLine`, `Ray`, `HorizontalLine`, `VerticalLine`, `Rect`, `Fibonacci`, `FibRetracement`, `HorizontalRay`, `HorizontalSegment`, `VerticalRay`, `VerticalSegment`, `StraightLine`, `PriceLine`, `ParallelChannel`, `ParallelStraightLine`, `Brush`, `SimpleAnnotation`, `SimpleTag`. |
| `OverlayStyle` | `{ color: OverlayColor, line_width: f64, line_style: OverlayLineStyle, fill: bool, show_labels: bool }` (`color_index` field removed; use `OverlayColor::Palette(i)`). |
| `OverlayLineStyle` | `#[non_exhaustive]` `{ Solid, Dashed, Dotted }`; JSON snake_case `"solid"`/`"dashed"`/`"dotted"` (aliases `"Solid"`/`"Dashed"`/`"Dotted"` also read); `Dotted` uses `Dash { on: 1.5, off: 3.0 }`. |
| `OverlayColor` | `Palette(u8)` (`0..8` palette index, `index >= 8` fails `validate()` with `OverlayError::InvalidColorIndex`) or `Custom(Color)` (any RGBA); serde `{"palette":3}` or `{"custom":{"r":1,"g":2,"b":3,"a":128}}`; `resolve(theme)`. |
| `parse_hex_color` / `format_hex_color` | `parse_hex_color(&str) -> Result<Color, HexColorError>` parses trimmed `#RRGGBB`/`#RRGGBBAA` or `HexColorError::InvalidFormat`; `format_hex_color(Color) -> String` returns uppercase `#RRGGBB` without alpha. |
| `OverlayFilter` / `OverlayRemoval` | Filter `{ kind: Option<OverlayKind>, locked: Option<bool>, visible: Option<bool> }` (`Default` all `None`, `matches(&Overlay)`); result `{ removed, skipped_locked, skipped_unknown }` from `remove_overlays` / `remove_overlays_matching` (ids from `overlay_ids`). |
| `DataPoint` | `{ time_ms: f64, price: f64 }`: continuous UTC-millisecond time and raw price. |
| `SnapOptions` | `{ snap_ohlc, price_step, bar_center, crosshair, tolerance_px }` with a default tolerance of 8 logical px. |
| `OverlayEnvelope` | `{ version: u32, overlays: Vec<Overlay> }`; `OVERLAY_FORMAT_VERSION` is `2` on write and `deserialize_overlays` accepts `1..=2` (`1` and `2`). |
| `OverlayClipboard` | `{ version: u32, overlays: Vec<Overlay> }`; `OVERLAY_CLIPBOARD_FORMAT_VERSION = 1`; `OverlayClipboard::new(overlays)` validates non-empty, each Overlay and unique ids, preserving original ids in the payload. |
| `OverlayClipboardError` | GPUI paste/duplicate failure: `InvalidClipboard`, `InvalidOffset`, `InsufficientBarSpacing`, `Overlay(OverlayError)` or `IdExhausted`; every failure path has zero side effects. |
| `ClipboardEnvelopeError` | Facade JSON error: `Json`, `UnsupportedVersion { found, expected }`, `Empty`, `InvalidOverlay { index, source }` or `DuplicateId { index, id }`; `serialize_overlay_clipboard` / `deserialize_overlay_clipboard` expose the v1 envelope. |
| `PasteOffset` | `{ Auto, None, Data { time_ms, price } }` for `paste_overlays`; `Auto` maps the clipboard bounding-box centre to the crosshair or falls back to a ten-bar-equivalent time shift, `None` keeps anchors, `Data` adds a uniform finite delta. |
| `validate_overlay_text` | `validate_overlay_text(kind, text) -> Result<(), OverlayError>`; shared textual rule used by `Overlay::validate` and host-modal commits (non-empty, no control characters/newlines, at most `OVERLAY_TEXT_MAX_CHARS = 160` Unicode scalars; non-textual kinds return `UnexpectedText`). |
| `ChartMarker` | `{ id: MarkerId, pane: PaneId, anchor: MarkerAnchor, label: String, style: MarkerStyle, detail: Option<MarkerDetail> }`; read-only host-owned marker data. `ChartMarker::new` defaults `pane` to `PaneId(0)` (main price pane), with `with_pane`, `with_style` and `with_detail` builders; `pane` is not validated by `validate_markers` and layout skips panes missing from the effective layout. |
| `MarkerId` | `pub struct MarkerId(pub u64)`, assigned by the host and unique within a marker list. |
| `MarkerAnchor` | `Bar { time_ms: f64, side: MarkerSide }` or `Point { time_ms: f64, price: f64, side: MarkerSide }`. |
| `MarkerSide` | `{ Above, Below }`. |
| `MarkerStyle` | `{ color: OverlayColor, shape: MarkerShape }`; `Default` is `OverlayColor::Palette(0)` + `MarkerShape::Bubble`. `validate()` accepts palette indices `0..8` and any `Custom` RGBA, mapping an out-of-range palette index to `MarkerError::InvalidColorIndex { color_index }`. The former `color_index: u8` field is removed (0.8.0). |
| `MarkerShape` | `{ Bubble, Dot, Flag }` (`Clone, Copy, Debug, Default, PartialEq, Eq, Hash`; JSON snake_case `bubble`/`dot`/`flag`). `Bubble` is the default capsule label, `Dot` an 8×8 anchor dot without text/leader/avoidance, `Flag` a compact padded label that participates in avoidance. |
| `MarkerDetail` | `{ title: Option<String>, summary: Option<String>, lines: Vec<String> }`; at least one text item is required. |
| `MarkerError` | Validation failure: `DuplicateId`, `InvalidLabel`, `InvalidDetail`, `TextTooLong`, `InvalidColorIndex` or `NonFiniteAnchor`. |
| `MarkerBubbleLayout` | `{ id: MarkerId, pane: PaneId, shape: MarkerShape, anchor: Point, bubble_rect: Rect, leader_end: Point, color: OverlayColor }`; one placed shape in the final layout. `bubble_rect` is also the hit rectangle (the dot bounding box for Dot); `leader_end` equals the anchor for Dot. |
| `MarkerCardLayout` | `{ marker_id: MarkerId, kind: MarkerCardKind, rect: Rect, lines: Vec<String>, color: OverlayColor }`; `MarkerCardKind` is `{ Hover, Active }`. |
| `MarkerFrameLayout` | `{ bubbles: Vec<MarkerBubbleLayout>, card: Option<MarkerCardLayout>, stats: MarkerLayoutStats }`; `bubbles` holds all placed shapes ordered by effective pane order then host list order. |
| `MarkerLayoutStats` | Per-frame layout statistics: `total`, `placed`, `skipped`, `bubbles`, `dots`, `flags`, `skipped_unknown_pane`, `skipped_missing_bar`, `skipped_non_finite_anchor`, `skipped_outside_plot`, `skipped_too_wide`, `skipped_no_slot` and `max_stack_depth` (largest placed label-shape count on one `(pane, side)`, 0 with none). Invariants: `total == placed + skipped`, `skipped == sum(skipped_*)`, `placed == bubbles + dots + flags`. |
| `layout_marker_frame_panes` | Multi-pane layout entry: `layout_marker_frame_panes(series, viewport, solved, axis_scales, markers, hovered, active) -> MarkerFrameLayout`. `layout_marker_frame` / `layout_marker_bubbles` remain single-pane wrappers for `PaneId(0)`; `layout_marker_card` keeps its signature. |
| `MarkerEnvelope` / `MarkerEnvelopeError` | `MarkerEnvelope { version: u32, markers: Vec<ChartMarker> }` with `new` and `validate`; `MARKER_FORMAT_VERSION = 1`. Error variants: `Json(serde_json::Error)`, `UnsupportedVersion { found, expected }`, `InvalidMarker { index, source }` and `DuplicateId { index, id }` (0-based indexes). Facade functions `serialize_markers(&[ChartMarker]) -> Result<String, MarkerEnvelopeError>` and `deserialize_markers(&str) -> Result<Vec<ChartMarker>, MarkerEnvelopeError>`. Strict JSON: version 1 only (`0`/`2+` unsupported), unknown fields rejected everywhere, and a single validation pass (version first, then per-index marker validation followed by duplicate-id check against earlier entries), with no partial output. |

## Layout and scale types

| Type | Fields and semantics |
|---|---|
| `Viewport` | `{ right: f64, bar_width: f64, right_padding_ratio: f64 }`. `right` is the continuous index at the plot's right edge. |
| `PaneId` | `pub struct PaneId(pub u32)`, zero-based. Initial layouts assign ids in order; a runtime-created pane takes the current maximum id plus one (checked for overflow), and deleting a pane does not renumber the rest. |
| `PaneInsert` | `{ After(PaneId), End }`; where a new runtime indicator pane is inserted: after the given pane or appended to the end of the full layout. |
| `PaneKind` | `{ Main, Volume, Indicator(IndicatorId) }`. |
| `ChartLayout` | `{ panes: Vec<Pane>, x_axis_height: f64, y_axis_width: f64, gap: f64 }`; `analysis_default()` and `single_main()` build the standard layouts. |
| `Pane` | `{ id: PaneId, kind: PaneKind, height_ratio: f64, y_axes: Vec<YAxis>, indicators: Vec<IndicatorId> }`. |
| `YAxis` | `{ id: YAxisId, side: YAxisSide, inside: bool, mode: PriceScaleMode, reverse: bool, range: AxisRange }`. |
| `YAxisId` | `pub struct YAxisId(pub u32)`; `YAxisId::PRIMARY` is `YAxisId(0)`. |
| `YAxisSide` | `{ Left, Right }`. |
| `AxisRange` | `{ Auto, Fixed { min: f64, max: f64 } }`. |
| `AxisLayoutOptions` | `{ x_axis_height: f64, y_axis_width: f64, gap: f64 }` in logical px. |
| `PriceScaleMode` | `{ Linear, Log, Percent }`. |
| `PriceScale` | `{ mode: PriceScaleMode, min: f64, max: f64, top_pad_ratio: f64, bottom_pad_ratio: f64, reference_price: Option<f64>, reverse: bool }`. |
| `ChartSceneInput` | Public scene-composition input; includes `time_zone: &ChartTimeZone` (required since 0.9.0), `selected_overlays: &[OverlayId]` (draw-order multi-selection) and `marquee: Option<Rect>` (active marquee rectangle). Update external struct literals; these fields are borrowed references. |

## Theme, display and formatting types

| Type | Fields and semantics |
|---|---|
| `Theme` | Twelve tokens: `bg`, `grid`, `axis_line`, `axis_text`, `up`, `down`, `volume_up`, `volume_down`, `crosshair`, `tooltip_bg`, `tooltip_text` and `series_palette: [Color; 8]`. |
| `ThemeOverrides` | The same twelve tokens as `Option` fields; unset tokens follow the base theme. |
| `Color` | `{ r: u8, g: u8, b: u8, a: u8 }` in sRGB with straight (non-premultiplied) alpha. |
| `DisplayOptions` | `{ price_precision: Option<u8>, volume_precision: Option<u8>, group_thousands: bool, trim_trailing_zeros: bool, show_timezone_suffix: bool }` (`Clone, Copy, Debug, PartialEq`; the 0.9.0 `timezone` field and `format_tooltip_time` method were removed). `volume_precision` defaults to `None`, preserving two volume decimals. `with_symbol_meta(Option<&SymbolMeta>)` is the single merge point: symbol values take priority over global values. |
| `TimeZoneOffset` | Fixed UTC offset in minutes (`-840..=840`, east positive) with `UTC`, `new(minutes) -> Option<Self>` and `label()` returning `UTC` / `UTC+8` / `UTC+5:30` style labels; used by fixed `ChartTimeZone` values. |
| `ChartTimeZone` | Chart-level time zone: `Fixed(TimeZoneOffset)` or `Resolver(Arc<dyn TimeZoneResolver>)`; `Clone` but not `Copy`, `Default` = `Fixed(TimeZoneOffset::UTC)`. `fixed(offset)`, `resolver(Arc<dyn TimeZoneResolver>)`, `offset_at(utc_ms) -> TimeZoneOffset`, `label_at(utc_ms) -> String`, `format_tooltip_time(ts_ms, show_suffix) -> String`, `fixed_offset() -> Option<TimeZoneOffset>` and `identifier() -> Option<&str>`; equality compares fixed offsets by value and resolvers by `Arc::ptr_eq`. The feature-gated `iana(identifier) -> Result<Self, IanaTimeZoneError>` requires `iana-timezone`. |
| `TimeZoneResolver` | Host trait (`Send + Sync + 'static`): required `offset_at(&self, utc_ms: i64) -> TimeZoneOffset`, default `label_at(&self, utc_ms: i64) -> String` (the offset label) and default `identifier(&self) -> Option<&str>` (`None`). Called once per displayed timestamp; must be deterministic and must not read the system time zone or current time. |
| `IanaTimeZone` / `IanaTimeZoneError` | `iana-timezone` feature only: `IanaTimeZone::new(identifier) -> Result<Self, IanaTimeZoneError>` resolves IANA rules from the tzdb bundled with `jiff 0.2.46`; `UnknownIdentifier(String)` covers empty and unknown names; `identifier()` returns the saved name; labels are numeric offsets such as `UTC-5`; timestamps outside the jiff range fall back to UTC. |
| `Locale` | `{ ZhCn, EnUs }`; `Locale::ALL` lists both and `ZhCn` is the default. |
| `AxisTickFormatters` | Optional price and time tick label callbacks, built with `new`, `with_price` and `with_time`. |
| `PriceLabelContext` | `{ pane: PaneId, axis_id: YAxisId, mode: PriceScaleMode, value: f64 }`; `value` is always the raw price. |
| `TimeLabelContext` | `{ period: Period, index: usize, timestamp_ms: i64, timezone: TimeZoneOffset }`; `timezone` is the local offset resolved at that tick's `timestamp_ms` under the chart time zone. |
| `TooltipFormatter` | Optional OHLC tooltip line callback, built with `new` and `with_lines`. |
| `TooltipContext` | `{ pane: PaneId, index: usize, period: Period, bar: Bar, previous_close: Option<f64>, change_percent: Option<f64> }`. |
| `MAX_TOOLTIP_LINES` | `32`: maximum number of custom tooltip lines. |
| `BigNumberStyle` | `{ International, Chinese }` (`Clone, Copy, Debug, PartialEq, Eq`) for `format_big_number(value: f64, decimals: u8, style: BigNumberStyle) -> String`: `K`/`M`/`B`/`T` or `万`/`亿`/`万亿` suffixes, rounded display promotion, `decimals` capped at `MAX_PRICE_PRECISION` (12). |

## Event types

| Type | Fields and semantics |
|---|---|
| `ChartEvent` | Sixteen variants: `VisibleRangeChanged`, `CrosshairChanged`, `OverlaysChanged`, `SelectionChanged { selected_overlay, selected_overlays }`, `OverlayToolChanged`, `MarkersChanged`, `MarkerInteractionChanged`, `RealtimeStatusChanged`, `PanesChanged`, `HistoryChanged { can_undo, can_redo, undo_depth, redo_depth }`, `ViewportAction`, `CandleBarClicked`, `PaneDividerDragged`, `CustomHotkey`, `OverlayTextEditRequested { overlay, current_text }` and `OverlayTextEditClosed { overlay, committed }`. |
| `ChartLinkGroup` | GPUI view-linking handle (`klinegp_gpui::ChartLinkGroup`, re-exported by `klinegp`): `#[derive(Clone)]`, shared `Rc<RefCell<...>>` membership table (not `Send`/`Sync`; GPUI main thread only), `new()` and `member_count()` (live weak members; lazily prunes released views). Members are `WeakEntity<KLineChartView>` only. Views join with `link_group()` / `set_link_group(Option<ChartLinkGroup>, cx) -> bool`; same group returns `false`, attach does not sync immediately, switching unregisters the old group and `None` leaves. Links only the main pane's visible time window and crosshair; not in `ChartEvent`, not serialized and not in `workspace_store`; the TUI does not support it. |
| `HotkeyAction` (marker actions) | 0.8.0 appends `PreviousMarker` and `NextMarker` to the `#[non_exhaustive]` enum; default unmodified bindings are `[` (previous) and `]` (next), part of `HotkeyBindings::default_bindings()` and queried through `default_action_for` while `builtin_enabled` is on. Navigation covers placed markers with detail across panes, ordered by anchor time then host order, wrapping. |
| `RestoreOptions` / `RestoreStrategy` | `RestoreOptions { strategy }`; `RestoreStrategy` is `{ Strict, SkipUnknown }` (default `Strict`). `SkipUnknown` skips only unregistered custom indicator definitions and records `SkippedIndicator { index, id, definition, reason }` in `RestoreReport`. |
| `WorkspaceEnvelope` | `{ version: u32, overlays: WorkspaceOverlays, indicators: Vec<WorkspaceIndicator>, panes: Vec<WorkspacePane>, chart_style: ChartStyle, display: DisplayOptions, time_zone: WorkspaceTimeZone, theme_overrides: ThemeOverrides }`; `WORKSPACE_FORMAT_VERSION = 2`, nested overlay version `WORKSPACE_OVERLAY_FORMAT_VERSION = 2`. `WorkspacePane` holds `{ pane, kind, height_ratio, y_axes }`. |
| `WorkspaceTimeZone` | `{ Fixed(TimeZoneOffset), Iana(String) }`. The v2 wire is `{"kind":"fixed","offset_minutes":480}` or `{"kind":"iana","identifier":"Asia/Shanghai"}`; v1 documents (`display.timezone_minutes`) map to `Fixed` on read and are always written as v2; custom resolvers are not serializable. |
| `WorkspaceError` | Strict codec/restore failure variants including `Json`, `UnsupportedVersion`, `UnsupportedOverlayVersion`, `UnsupportedTimeZone { reason }` (custom resolver capture, feature-gated IANA reads, empty or unknown identifiers), `InvalidDisplay { field, reason }` (for example `timezone_minutes` in v1 or `time_zone.offset_minutes` in v2), `InvalidOverlay`, `DuplicateOverlayId`, `DuplicateIndicatorId`, `DuplicatePaneId`, `UnknownPane`, `UnknownIndicatorInPane`, `UnknownIndicator` and parameter/range errors; any failure leaves the view unchanged. |
| `CustomHotkeyBinding` / `HotkeyBindingError` | `{ pub id: SmolStr, pub key: HotkeyKey, pub modifiers: Modifiers }`; `new` rejects blank id (`EmptyId`) or `> 128` bytes (`IdTooLong`). Bound via `HotkeyBindings::with_custom_binding` (unlike built-in `with_binding`); emits `ChartEvent::CustomHotkey { id: SmolStr }`. |
| `ViewportActionKind` | `{ Zoom, Scroll }`; the kind of a `ViewportAction`. |
| `ChartEventListener` | Cloneable callback table with `new`, `with_handler`, `add_handler`, `remove_handler`, `clear_handlers`, `handler_count`, `has_handler` and `dispatch`. |
| `ChartEventSubscriptionId` | Monotonic subscription id allocated by a `ChartEventListener`; never reused after removal. |

## Limits

- This page is a field and semantics quick reference, not a complete API reference. Detailed signatures, trait bounds and every method chain live on docs.rs.
- Some types expose additional helper methods that are intentionally omitted here; consult the guides for behaviour and docs.rs for signatures.
- Cross-crate re-exports are defined by `klinegp/src/lib.rs`; the facade promotes core modules and unambiguous GPUI types to the crate root, while GPUI modules remain under `gpui_adapter`.
- Fields documented here describe the current release; check the CHANGELOG for additions in later versions.

## Related

- [View API Reference](https://pengwow.github.io/KLineGP/guide/api-view.html) — grouped methods on `KLineChartView`.
- [Configuration & Layout](https://pengwow.github.io/KLineGP/guide/api-config.html) — `ChartConfig` fields and default layouts.
- [Data Integration](https://pengwow.github.io/KLineGP/guide/data-integration.html) — using `Series`, `DataLoader` and `Tick` in practice.
- [Indicators](https://pengwow.github.io/KLineGP/guide/indicators.html) — built-in indicator catalogue and parameter rules.
- [Overlays & Drawing](https://pengwow.github.io/KLineGP/guide/overlays.html) — Overlay tools, styling and `overlay_store` persistence.
- [Event Markers](https://pengwow.github.io/KLineGP/guide/markers.html) — marker validation, layout and interaction.
- [Events](https://pengwow.github.io/KLineGP/guide/events.html) — `ChartEvent` payloads and dispatch order.
- [Getting Started](https://pengwow.github.io/KLineGP/guide/getting-started.html) — install the crates and run the examples.

---

Source: https://pengwow.github.io/KLineGP/guide/api-types.html
