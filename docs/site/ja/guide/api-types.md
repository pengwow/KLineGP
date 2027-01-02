---
title: コアデータ型
description: klinegp-core がエクスポートするコアデータ、インジケーター、オーバーレイ、マーカー、レイアウト、テーマ、イベント型のフィールドレベルリファレンス。
---

# コアデータ型

このページは `klinegp-core` がエクスポートし、`klinegp` ファサードを通じて再エクスポートされる主要型のフィールドレベルクイックリファレンスです。データ、インジケーター、オーバーレイ、マーカー、レイアウト、スケール、テーマ、表示、イベントの型を、フィールドとコア意味論を伴う表にまとめています。完全なシグネチャとすべてのメソッドは [docs.rs/klinegp-core](https://docs.rs/klinegp-core) と [docs.rs/klinegp](https://docs.rs/klinegp) にあります。

## ファサードとモジュール構成

- `klinegp::core` は `klinegp-core` クレートを再エクスポートし、そのモジュールとトップレベル型を含みます。
- `klinegp::gpui_adapter` は GPUI 0.3 アダプターレイヤー（`KLineChartView`、チャート要素、ペインター、テキストキャッシュ）を公開します。
- 一般的なコア型と GPUI 型は `klinegp` クレートルートから直接再エクスポートされるため、ホストコードは通常 `klinegp` だけに依存します。
- `overlay_store` ファサードはバージョン付き Overlay JSON 永続化を提供します：`serialize_overlays`、`deserialize_overlays`、`OVERLAY_FORMAT_VERSION`、`OverlayEnvelope`。
- `marker_store` ファサード（0.8.0 で新規）はバージョン付きのイベントマーカー JSON 永続化を提供します：`serialize_markers`、`deserialize_markers`、`MARKER_FORMAT_VERSION`（1）、`MarkerEnvelope`。純粋なコーデックであり、ファイルへの書き込みやビューへの作用は行いません。`ChartLinkGroup` は GPUI アダプターで定義され、`klinegp` が再エクスポートします。 タイムゾーンの契約である `ChartTimeZone`、`TimeZoneResolver`、`TimeZoneOffset`、および `iana-timezone` feature 有効時の `IanaTimeZone`/`IanaTimeZoneError` は `klinegp-core` と `klinegp` クレートルートからエクスポートされます。`WorkspaceTimeZone` は `workspace_store` で定義され、`klinegp` が再エクスポートします。

```rust
use klinegp::core::{Bar, ChartMarker, DataLoader, IndicatorKey, Overlay, Period, Series};
use klinegp::{ChartConfig, KLineChartView, Theme, overlay_store};
```

## データとロードの型

| 型 | フィールドと意味論 |
|---|---|
| `Bar` | `{ ts: i64, open, high, low, close, volume: f64 }`。`ts` は UTC ミリ秒です。検証は値が有限であること、`volume >= 0`、`high >= max(open, close)`、`low <= min(open, close)` を要求します。メモリレイアウトは 48 バイトです。 |
| `Tick` | `{ ts: i64, price: f64, volume_delta: f64 }`。`ts` は上流フィードが揃えたバケット開始タイムスタンプで、`volume_delta` は有限かつ非負である必要があります。 |
| `Period` | `#[non_exhaustive]` の列挙型：`{ Min1, Min5, Min15, Min30, Hour1, Hour4, Day1, Week1, Month1, Second1, Second5, Second15, Second30, Year1, Custom(PeriodSpec) }`。`PeriodSpec` は `{ unit: PeriodUnit, span: u32 }`、`PeriodUnit` は `{ Second, Minute, Hour, Day, Week, Month, Year }` です。`nominal_ms()` は固定長の期間（`Second*`、`Min*`、`Hour*`、`Day1` と固定単位のカスタムスパン）に `Some(ms)` を返し、`Week1` / `Month1` / `Year1`、暦依存のカスタム単位、span 0、乗算オーバーフローには `None` を返します。`is_intraday()` は秒・分・時間の期間と、それらの単位で `span >= 1` のカスタム期間に true です。`label()` は `1m`、`15s`、`1Y`、`2m` などの短いラベルを返します。カスタム期間の JSON は既定の外部タグ形式 `{"Custom":{"unit":"Minute","span":2}}` を使用し、`"Min1"` などの既存 JSON も読み込めます。 |
| `SymbolId` | `Series` が保持する銘柄識別子。 |
| `SymbolMeta` | `{ price_precision: Option<u8>, volume_precision: Option<u8>, display_name: Option<SmolStr> }`。銘柄ごとの価格精度、出来高精度、アクセシブル名の表示上書きです。未設定の精度は `DisplayOptions` にフォールバックし、`display_name` はアクセシビリティ要約にのみ影響します。`Series` の一部としてシリアライズされず、ローダーからも使用されません。 |
| `Series` | 時間について昇順のバー、最大 1 本の省略可能な形成中バー、省略可能な売買代金サイドカー。`new`、`from_closed`、`from_closed_with_turnover` で構築し、`len`、`get`、`last`、`closed`、`forming`、`turnover_at` で読み取ります。 |
| `TickOutcome` | ティック押し込みの結果：`UpdatedForming`、`RolledForming`、`StartedForming`、`Dropped(DropReason)`。 |
| `DropReason` | ティックが破棄された理由：`StaleLowerTs` または `AlreadyClosed`（どちらも比較したタイムスタンプを運びます）。 |
| `DataLoader` | ホストが実装するトレイト：`load(&self, LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>>`。 |
| `LoadRequest` | `{ symbol: SymbolId, period: Period, before_ts: Option<i64>, limit: usize }`。`before_ts` は最新ページでは `None` です。 |
| `LoadResponse` | `{ bars: Vec<Bar>, turnover: Option<Vec<f64>>, has_more_older: bool }`。`turnover` がある場合は `bars` と同じ長さで、有限かつ非負の値を含む必要があります。 |
| `LoadError` | `{ message: String, retryable: bool }`。 |
| `LoadKind` | `{ Latest, Older }`：最新ページの置き換え、または古い履歴の先頭追加。 |
| `LoadStatus` | `{ Idle, Loading, Loaded, Error { message, retryable } }`。 |
| `RequestTicket` | `{ generation: u64, kind: LoadKind, request: LoadRequest }`。非同期の結果をコントローラーへ返すために使います。 |
| `LoadApply` | `Stale` と `Ignored` はフィールドを持ちません。`Replaced { has_more_older: bool }`、`Prepended { count: usize, has_more_older: bool }`、`Failed { retryable: bool }` は結果の詳細を運びます。 |
| `DEFAULT_LOAD_LIMIT` | `500`：1 ページあたりに要求する既定のバー数。 |

## インジケーター型

| 型 | フィールドと意味論 |
|---|---|
| `IndicatorKind` | 27 個の組み込みインジケーターの列挙。`IndicatorKind::ALL` は表の順に列挙します。 |
| `IndicatorId` | `pub struct IndicatorId(pub u32)`。ビューまたは `IndicatorSet` が割り当てます。 |
| `IndicatorKey` | `{ kind: IndicatorKind, params: IndicatorParams }`。`default_for` は既定パラメーターを構築し、省略コンストラクターは一般的なキーを作成し、`validate()` は個数、有限性、整数制約、範囲、関係を検査します。 |
| `IndicatorBinding` | `{ id: IndicatorId, pane: PaneId, key: IndicatorKey, y_axis_id: Option<YAxisId> }`。ビュー構築時に消費されます。 |
| `IndicatorSpec` | インスタンスの同一性：`Builtin(IndicatorKey)` または `Custom(CustomIndicatorKey)`。 |
| `CustomIndicatorKey` | `{ definition: IndicatorDefId, params: IndicatorParams }`。`CustomIndicatorKey::new(def_id, params)` で構築します。 |
| `IndicatorDefinition` | コンパイル時のカスタムインジケーター用トレイト：`id`、`name`、`parameters`、`build`。 |
| `Indicator` | 計算定義用トレイト：`outputs`、`warmup`、`create_state`、既定の `recompute_all`。 |
| `IndicatorState` | 増分状態トレイト：`step`、省略可能な `step_with_turnover`、固定サイズの `snapshot`。 |
| `IndicatorParamSpec` | `{ label: &'static str, default: f64, min: f64, max: f64, integer: bool }`。`new`、`integer`、`decimal` で構築します。 |
| `OutputSpec` | `{ id: OutputId, name, draw: OutputDraw, color: OutputColor }`。 |
| `OutputDraw` | `#[non_exhaustive]` `{ Line, Step, Histogram, Circle, Band { other: OutputId } }`；`Step` は階段線、`Band` は自身と `other` の `Line`/`Step` 境界間を塗ります。 |
| `OutputColor` | `{ Palette(u8), Volume, Sign, Midpoint, Rising }` のテーマ色意味論。 |
| `IndicatorCatalog` / `IndicatorCatalogBuilder` | View 間で共有する読み取り専用の定義カタログ（`&mut self` で `register(Arc<dyn IndicatorDefinition>) -> Result<(), IndicatorDefinitionError>`、`build()`、`get`、`len`、`is_empty`、`ids`、`catalog.build(&CustomIndicatorKey)`）。`set_indicator_catalog` で View に設定します。 |
| `IndicatorOutputStyle` | 出力ごとのスタイル上書き `{ color: Option<Color>, line_width: Option<f64> }`（`Default` は全 `None`、`validate()` は `line_width` を `0.5..=8.0` に制限）。`set_indicator_output_style`、`clear_indicator_output_style`、`indicator_output_style` で操作します。 |
| `IndicatorSnapshot` / `IndicatorSnapshotSpec` / `IndicatorOutputSnapshot` | キャプチャ専用スナップショット `{ spec, pane, y_axis_id, outputs }`（`view.indicator_snapshots()` / `IndicatorSet::snapshots()` から取得）。`spec` の `"type"` タグは `"builtin"`（`kind`、`params`）か `"custom"`（`definition`、`params`）、出力は `{ visible: bool (default true), style: Option<IndicatorOutputStyle> }`（既定のスタイルは省略）。ヘルパー `to_indicator_spec()`、`builtin_key()`。 |
| `OutputId` | `pub struct OutputId(pub usize)`。0 始まりの出力インデックス。 |

## オーバーレイとマーカーの型

| 型 | フィールドと意味論 |
|---|---|
| `Overlay` | `{ id: OverlayId, kind: OverlayKind, anchors: SmallVec<[DataPoint; 2]>, text: Option<String>, style: OverlayStyle, locked: bool, visible: bool }`。 |
| `OverlayId` | `pub struct OverlayId(pub u32)`。新しい id は 1 から割り当てられます。 |
| `OverlayKind` | 18 個の組み込みツール：`TrendLine`、`Ray`、`HorizontalLine`、`VerticalLine`、`Rect`、`Fibonacci`、`FibRetracement`、`HorizontalRay`、`HorizontalSegment`、`VerticalRay`、`VerticalSegment`、`StraightLine`、`PriceLine`、`ParallelChannel`、`ParallelStraightLine`、`Brush`、`SimpleAnnotation`、`SimpleTag`。 |
| `OverlayStyle` | `{ color: OverlayColor, line_width: f64, line_style: OverlayLineStyle, fill: bool, show_labels: bool }`（`color_index` フィールドは削除され、代わりに `OverlayColor::Palette(i)` を使用）。 |
| `OverlayLineStyle` | `#[non_exhaustive]` `{ Solid, Dashed, Dotted }`；JSON は snake_case `"solid"`/`"dashed"`/`"dotted"`（`"Solid"`/`"Dashed"`/`"Dotted"` エイリアスも読込可能）。`Dotted` は `Dash { on: 1.5, off: 3.0 }`。 |
| `OverlayColor` | `Palette(u8)`（`0..8` のパレット番号、`index >= 8` では `validate()` が `OverlayError::InvalidColorIndex`）または `Custom(Color)`（任意の RGBA）。serde は `{"palette":3}` または `{"custom":{"r":1,"g":2,"b":3,"a":128}}`；`resolve(theme)`。 |
| `parse_hex_color` / `format_hex_color` | `parse_hex_color(&str) -> Result<Color, HexColorError>` は trim した `#RRGGBB`/`#RRGGBBAA` を解析し、それ以外は `HexColorError::InvalidFormat`。`format_hex_color(Color) -> String` はアルファなしの大文字 `#RRGGBB` を返します。 |
| `OverlayFilter` / `OverlayRemoval` | フィルター `{ kind: Option<OverlayKind>, locked: Option<bool>, visible: Option<bool> }`（`Default` は全 `None`、`matches(&Overlay)`）。`remove_overlays` / `remove_overlays_matching` の結果 `{ removed, skipped_locked, skipped_unknown }`（id は `overlay_ids` から）。 |
| `DataPoint` | `{ time_ms: f64, price: f64 }`：連続した UTC ミリ秒時刻と生価格。 |
| `SnapOptions` | `{ snap_ohlc, price_step, bar_center, crosshair, tolerance_px }`。既定の許容値は 8 論理 px です。 |
| `OverlayEnvelope` | `{ version: u32, overlays: Vec<Overlay> }`；書き込みバージョン `OVERLAY_FORMAT_VERSION` は `2` で、`deserialize_overlays` は `1..=2`（`1` と `2`）を受理します。 |
| `OverlayClipboard` | `{ version: u32, overlays: Vec<Overlay> }`；`OVERLAY_CLIPBOARD_FORMAT_VERSION = 1`；`OverlayClipboard::new(overlays)` は非空、各 Overlay、id の一意性を検証し、ペイロードの元の id を保持します。 |
| `OverlayClipboardError` | GPUI の貼り付け/複製失敗：`InvalidClipboard`、`InvalidOffset`、`InsufficientBarSpacing`、`Overlay(OverlayError)`、`IdExhausted`。すべての失敗パスは副作用ゼロです。 |
| `ClipboardEnvelopeError` | ファサード JSON エラー：`Json`、`UnsupportedVersion { found, expected }`、`Empty`、`InvalidOverlay { index, source }`、`DuplicateId { index, id }`。`serialize_overlay_clipboard` / `deserialize_overlay_clipboard` が v1 エンベロープを公開します。 |
| `PasteOffset` | `{ Auto, None, Data { time_ms, price } }`（`paste_overlays` 用）。`Auto` はクリップボードのバウンディングボックス中心をクロスヘアにマッピングするか、10 バー相当の時間シフトにフォールバックし、`None` はアンカーを維持し、`Data` は一様な有限差分を加算します。 |
| `validate_overlay_text` | `validate_overlay_text(kind, text) -> Result<(), OverlayError>`。`Overlay::validate` とホストモーダルのコミットが共有するテキスト規則（非空、制御文字/改行なし、最大 `OVERLAY_TEXT_MAX_CHARS = 160` の Unicode スカラー。テキスト系以外の種別は `UnexpectedText` を返します）。 |
| `ChartMarker` | `{ id: MarkerId, pane: PaneId, anchor: MarkerAnchor, label: String, style: MarkerStyle, detail: Option<MarkerDetail> }`。ホストが所有する読み取り専用マーカーデータ。`ChartMarker::new` は `pane` を `PaneId(0)`（メイン価格ペイン）に既定設定し、`with_pane`、`with_style`、`with_detail` ビルダーを持ちます。`pane` は `validate_markers` で検証されず、レイアウトは有効なレイアウトに存在しないペインをスキップします。 |
| `MarkerId` | `pub struct MarkerId(pub u64)`。ホストが割り当て、マーカーリスト内で一意です。 |
| `MarkerAnchor` | `Bar { time_ms: f64, side: MarkerSide }` または `Point { time_ms: f64, price: f64, side: MarkerSide }`。 |
| `MarkerSide` | `{ Above, Below }`。 |
| `MarkerStyle` | `{ color: OverlayColor, shape: MarkerShape }`。`Default` は `OverlayColor::Palette(0)` + `MarkerShape::Bubble` です。`validate()` はパレットインデックス `0..8` と任意の `Custom` RGBA を受理し、範囲外のパレットインデックスを `MarkerError::InvalidColorIndex { color_index }` に対応付けます。旧 `color_index: u8` フィールドは削除されました（0.8.0）。 |
| `MarkerShape` | `{ Bubble, Dot, Flag }`（`Clone, Copy, Debug, Default, PartialEq, Eq, Hash`；JSON は snake_case `bubble`/`dot`/`flag`）。`Bubble` は既定のカプセルラベル、`Dot` はテキスト/リーダー/回避を持たない 8×8 のアンカードット、`Flag` は回避に参加するコンパクトでパディング付きのラベルです。 |
| `MarkerDetail` | `{ title: Option<String>, summary: Option<String>, lines: Vec<String> }`。少なくとも 1 つのテキスト項目が必要です。 |
| `MarkerError` | 検証失敗：`DuplicateId`、`InvalidLabel`、`InvalidDetail`、`TextTooLong`、`InvalidColorIndex`、`NonFiniteAnchor`。 |
| `MarkerBubbleLayout` | `{ id: MarkerId, pane: PaneId, shape: MarkerShape, anchor: Point, bubble_rect: Rect, leader_end: Point, color: OverlayColor }`。最終レイアウトに配置された 1 つの形状。`bubble_rect` はヒット矩形でもあり（Dot ではドットのバウンディングボックス）、`leader_end` は Dot ではアンカーと等しくなります。 |
| `MarkerCardLayout` | `{ marker_id: MarkerId, kind: MarkerCardKind, rect: Rect, lines: Vec<String>, color: OverlayColor }`。`MarkerCardKind` は `{ Hover, Active }`。 |
| `MarkerFrameLayout` | `{ bubbles: Vec<MarkerBubbleLayout>, card: Option<MarkerCardLayout>, stats: MarkerLayoutStats }`。`bubbles` は配置されたすべての形状を、有効なペイン順、次にホストリスト順で保持します。 |
| `MarkerLayoutStats` | フレームごとのレイアウト統計：`total`、`placed`、`skipped`、`bubbles`、`dots`、`flags`、`skipped_unknown_pane`、`skipped_missing_bar`、`skipped_non_finite_anchor`、`skipped_outside_plot`、`skipped_too_wide`、`skipped_no_slot`、`max_stack_depth`（1 つの `(pane, side)` 上に配置されたラベル形状の最大数、配置なしなら 0）。不変条件：`total == placed + skipped`、`skipped == sum(skipped_*)`、`placed == bubbles + dots + flags`。 |
| `layout_marker_frame_panes` | マルチペインのレイアウト入口：`layout_marker_frame_panes(series, viewport, solved, axis_scales, markers, hovered, active) -> MarkerFrameLayout`。`layout_marker_frame` / `layout_marker_bubbles` は `PaneId(0)` 用の単一ペインラッパーのままです。`layout_marker_card` はシグネチャを維持します。 |
| `MarkerEnvelope` / `MarkerEnvelopeError` | `MarkerEnvelope { version: u32, markers: Vec<ChartMarker> }`（`new` と `validate` 付き）；`MARKER_FORMAT_VERSION = 1`。エラーバリアント：`Json(serde_json::Error)`、`UnsupportedVersion { found, expected }`、`InvalidMarker { index, source }`、`DuplicateId { index, id }`（0 始まりのインデックス）。ファサード関数 `serialize_markers(&[ChartMarker]) -> Result<String, MarkerEnvelopeError>` と `deserialize_markers(&str) -> Result<Vec<ChartMarker>, MarkerEnvelopeError>`。厳密な JSON：バージョン 1 のみ（`0`/`2+` は非対応）、未知のフィールドはすべての階層で拒否、単一の検証パス（最初にバージョン、次にインデックスごとのマーカー検証、続いて以前のエントリに対する重複 id チェック）で、部分的な出力はありません。 |

## レイアウトとスケールの型

| 型 | フィールドと意味論 |
|---|---|
| `Viewport` | `{ right: f64, bar_width: f64, right_padding_ratio: f64 }`。`right` は描画領域の右端における連続インデックスです。 |
| `PaneId` | `pub struct PaneId(pub u32)`。0 始まりです。初期レイアウトは順に id を割り当て、実行時に作成されたペインは現在の最大 id の checked +1 を取ります。ペインを削除しても残りの id は振り直されません。 |
| `PaneInsert` | `{ After(PaneId), End }`。実行時に新しいインジケーターペインを挿入する位置：指定したペインの後ろ、または完全なレイアウトの末尾に追加します。 |
| `PaneKind` | `{ Main, Volume, Indicator(IndicatorId) }`。 |
| `ChartLayout` | `{ panes: Vec<Pane>, x_axis_height: f64, y_axis_width: f64, gap: f64 }`。`analysis_default()` と `single_main()` が標準レイアウトを構築します。 |
| `Pane` | `{ id: PaneId, kind: PaneKind, height_ratio: f64, y_axes: Vec<YAxis>, indicators: Vec<IndicatorId> }`。 |
| `YAxis` | `{ id: YAxisId, side: YAxisSide, inside: bool, mode: PriceScaleMode, reverse: bool, range: AxisRange }`。 |
| `YAxisId` | `pub struct YAxisId(pub u32)`。`YAxisId::PRIMARY` は `YAxisId(0)` です。 |
| `YAxisSide` | `{ Left, Right }`。 |
| `AxisRange` | `{ Auto, Fixed { min: f64, max: f64 } }`。 |
| `AxisLayoutOptions` | `{ x_axis_height: f64, y_axis_width: f64, gap: f64 }`（論理 px）。 |
| `PriceScaleMode` | `{ Linear, Log, Percent }`。 |
| `PriceScale` | `{ mode: PriceScaleMode, min: f64, max: f64, top_pad_ratio: f64, bottom_pad_ratio: f64, reference_price: Option<f64>, reverse: bool }`。 |
| `ChartSceneInput` | 公開のシーン合成入力。`time_zone: &ChartTimeZone`（0.9.0 から必須）、`selected_overlays: &[OverlayId]`（描画順の複数選択）、`marquee: Option<Rect>`（アクティブなマーキー矩形）を含みます。外部の構造体リテラルを更新してください。これらのフィールドは借用参照です。 |

## テーマ、表示、フォーマットの型

| 型 | フィールドと意味論 |
|---|---|
| `Theme` | 12 個のトークン：`bg`、`grid`、`axis_line`、`axis_text`、`up`、`down`、`volume_up`、`volume_down`、`crosshair`、`tooltip_bg`、`tooltip_text`、`series_palette: [Color; 8]`。 |
| `ThemeOverrides` | 同じ 12 個のトークンを `Option` フィールドとして持つ。未設定のトークンは基本テーマに従います。 |
| `Color` | `{ r: u8, g: u8, b: u8, a: u8 }`（sRGB、乗算前のストレートアルファ）。 |
| `DisplayOptions` | `{ price_precision: Option<u8>, volume_precision: Option<u8>, group_thousands: bool, trim_trailing_zeros: bool, show_timezone_suffix: bool }`（`Clone, Copy, Debug, PartialEq`；0.9.0 で `timezone` フィールドと `format_tooltip_time` メソッドを削除）。`volume_precision` の既定値は `None` で、従来の 2 桁の出来高表示を維持します。`with_symbol_meta(Option<&SymbolMeta>)` が唯一の結合入口で、銘柄の値がグローバル値より優先されます。 |
| `TimeZoneOffset` | 分単位の固定 UTC オフセット（`-840..=840`、東が正）。`UTC`、`Option<Self>` を返す `new(minutes)`、`UTC` / `UTC+8` / `UTC+5:30` 形式のラベルを返す `label()` を持ち、固定 `ChartTimeZone` で使われます。 |
| `ChartTimeZone` | チャート単位のタイムゾーン：`Fixed(TimeZoneOffset)` または `Resolver(Arc<dyn TimeZoneResolver>)`。`Clone` だが `Copy` ではなく、`Default` は `Fixed(TimeZoneOffset::UTC)`。`fixed(offset)`、`resolver(Arc<dyn TimeZoneResolver>)`、`offset_at(utc_ms) -> TimeZoneOffset`、`label_at(utc_ms) -> String`、`format_tooltip_time(ts_ms, show_suffix) -> String`、`fixed_offset() -> Option<TimeZoneOffset>`、`identifier() -> Option<&str>` を提供し、等価性は固定オフセットを値で、リゾルバーを `Arc::ptr_eq` で比較します。feature で有効になる `iana(identifier) -> Result<Self, IanaTimeZoneError>` には `iana-timezone` が必要です。 |
| `TimeZoneResolver` | ホストの trait（`Send + Sync + 'static`）：`offset_at(&self, utc_ms: i64) -> TimeZoneOffset` が必須、`label_at(&self, utc_ms: i64) -> String`（オフセットラベル）と `identifier(&self) -> Option<&str>`（`None`）は既定実装です。表示するタイムスタンプごとに 1 回呼ばれ、決定的である必要があり、システムのタイムゾーンや現在時刻を読んではなりません。 |
| `IanaTimeZone` / `IanaTimeZoneError` | `iana-timezone` feature 専用：`IanaTimeZone::new(identifier) -> Result<Self, IanaTimeZoneError>` は `jiff 0.2.46` に同梱された tzdb から IANA 規則を解決します。`UnknownIdentifier(String)` は空と未知の名前を扱い、`identifier()` は保存した名前を返し、ラベルは `UTC-5` のような数値オフセットです。jiff の範囲外のタイムスタンプは UTC にフォールバックします。 |
| `Locale` | `{ ZhCn, EnUs }`。`Locale::ALL` は両方を列挙し、`ZhCn` が既定です。 |
| `AxisTickFormatters` | 省略可能な価格と時刻の目盛りラベルコールバック。`new`、`with_price`、`with_time` で構築します。 |
| `PriceLabelContext` | `{ pane: PaneId, axis_id: YAxisId, mode: PriceScaleMode, value: f64 }`。`value` は常に生価格です。 |
| `TimeLabelContext` | `{ period: Period, index: usize, timestamp_ms: i64, timezone: TimeZoneOffset }`。`timezone` はその目盛りの `timestamp_ms` でチャートのタイムゾーンから解決されたローカルオフセットです。 |
| `TooltipFormatter` | 省略可能な OHLC tooltip 行コールバック。`new` と `with_lines` で構築します。 |
| `TooltipContext` | `{ pane: PaneId, index: usize, period: Period, bar: Bar, previous_close: Option<f64>, change_percent: Option<f64> }`。 |
| `MAX_TOOLTIP_LINES` | `32`：カスタム tooltip 行の最大数。 |
| `BigNumberStyle` | `{ International, Chinese }`（`Clone, Copy, Debug, PartialEq, Eq`）。`format_big_number(value: f64, decimals: u8, style: BigNumberStyle) -> String` で `K`/`M`/`B`/`T` または `万`/`亿`/`万亿` 接尾辞を付け、丸め後の表示値で昇格、`decimals` は `MAX_PRICE_PRECISION`（12）上限です。 |

## イベント型

| 型 | フィールドと意味論 |
|---|---|
| `ChartEvent` | 16 バリアント：`VisibleRangeChanged`、`CrosshairChanged`、`OverlaysChanged`、`SelectionChanged { selected_overlay, selected_overlays }`、`OverlayToolChanged`、`MarkersChanged`、`MarkerInteractionChanged`、`RealtimeStatusChanged`、`PanesChanged`、`HistoryChanged { can_undo, can_redo, undo_depth, redo_depth }`、`ViewportAction`、`CandleBarClicked`、`PaneDividerDragged`、`CustomHotkey`、`OverlayTextEditRequested { overlay, current_text }`、`OverlayTextEditClosed { overlay, committed }`。 |
| `ChartLinkGroup` | GPUI ビューリンクハンドル（`klinegp_gpui::ChartLinkGroup`、`klinegp` が再エクスポート）：`#[derive(Clone)]`、共有 `Rc<RefCell<...>>` メンバーシップテーブル（`Send`/`Sync` ではない、GPUI メインスレッド専用）、`new()` と `member_count()`（有効な弱参照メンバー。解放されたビューを遅延的に削除）。メンバーは `WeakEntity<KLineChartView>` のみです。ビューは `link_group()` / `set_link_group(Option<ChartLinkGroup>, cx) -> bool` で参加します。同じグループなら `false` を返し、アタッチは即座に同期せず、切り替えは旧グループから登録解除し、`None` は離脱します。リンクするのはメインペインの可視時間ウィンドウとクロスヘアのみで、`ChartEvent` には含まれず、シリアライズされず、`workspace_store` にも入りません。TUI はサポートしません。 |
| `HotkeyAction`（マーカーアクション） | 0.8.0 は `PreviousMarker` と `NextMarker` を `#[non_exhaustive]` 列挙型に追加します。既定の未修飾バインディングは `[`（前）と `]`（次）で、`HotkeyBindings::default_bindings()` の一部であり、`builtin_enabled` がオンの間 `default_action_for` を通じて照会されます。ナビゲーションはペイン全体にわたる detail 付きの配置済みマーカーを対象とし、アンカー時刻、次にホスト順で並び、ラップします。 |
| `RestoreOptions` / `RestoreStrategy` | `RestoreOptions { strategy }`；`RestoreStrategy` は `{ Strict, SkipUnknown }`（既定 `Strict`）。`SkipUnknown` は未登録のカスタムインジケーター定義のみをスキップし、`SkippedIndicator { index, id, definition, reason }` を `RestoreReport` に記録します。 |
| `WorkspaceEnvelope` | `{ version: u32, overlays: WorkspaceOverlays, indicators: Vec<WorkspaceIndicator>, panes: Vec<WorkspacePane>, chart_style: ChartStyle, display: DisplayOptions, time_zone: WorkspaceTimeZone, theme_overrides: ThemeOverrides }`；`WORKSPACE_FORMAT_VERSION = 2`、ネストされた overlay version `WORKSPACE_OVERLAY_FORMAT_VERSION = 2`。`WorkspacePane` は `{ pane, kind, height_ratio, y_axes }` を保持します。 |
| `WorkspaceTimeZone` | `{ Fixed(TimeZoneOffset), Iana(String) }`。v2 の wire は `{"kind":"fixed","offset_minutes":480}` または `{"kind":"iana","identifier":"Asia/Shanghai"}`。v1 文書（`display.timezone_minutes`）は読み込み時に `Fixed` へ対応付けられ、書き出しは常に v2 です。カスタムリゾルバーはシリアライズできません。 |
| `WorkspaceError` | 厳密なコーデック/復元失敗バリアント：`Json`、`UnsupportedVersion`、`UnsupportedOverlayVersion`、`UnsupportedTimeZone { reason }`（カスタムリゾルバーの撮影、feature 無効時の IANA 読み込み、空または未知の識別子）、`InvalidDisplay { field, reason }`（例：v1 の `timezone_minutes`、v2 の `time_zone.offset_minutes`）、`InvalidOverlay`、`DuplicateOverlayId`、`DuplicateIndicatorId`、`DuplicatePaneId`、`UnknownPane`、`UnknownIndicatorInPane`、`UnknownIndicator`、およびパラメーター/範囲エラー。失敗はビューを変更しません。 |
| `CustomHotkeyBinding` / `HotkeyBindingError` | `{ pub id: SmolStr, pub key: HotkeyKey, pub modifiers: Modifiers }`。`new` は空白のみの id（`EmptyId`）や `> 128` バイト（`IdTooLong`）を拒否。`HotkeyBindings::with_custom_binding`（組み込み `with_binding` とは別）でバインドし、`ChartEvent::CustomHotkey { id: SmolStr }` を発行します。 |
| `ViewportActionKind` | `{ Zoom, Scroll }`：`ViewportAction` のアクション種別。 |
| `ChartEventListener` | クローン可能なコールバックテーブル。`new`、`with_handler`、`add_handler`、`remove_handler`、`clear_handlers`、`handler_count`、`has_handler`、`dispatch` を持ちます。 |
| `ChartEventSubscriptionId` | `ChartEventListener` が割り当てる単調なサブスクリプション id。削除後に再利用されません。 |

## 制限

- このページはフィールドと意味論のクイックリファレンスであり、完全な API リファレンスではありません。詳細なシグネチャ、トレイト境界、すべてのメソッドチェーンは docs.rs にあります。
- 一部の型はここで意図的に省略した追加のヘルパーメソッドを公開しています。動作はガイドを、シグネチャは docs.rs を参照してください。
- クレート間の再エクスポートは `klinegp/src/lib.rs` で定義されます。ファサードはコアモジュールと曖昧さのない GPUI 型をクレートルートへ昇格させ、GPUI モジュールは `gpui_adapter` の下に残ります。
- ここで文書化したフィールドは現在のリリースを対象としています。以降のバージョンでの追加は CHANGELOG を確認してください。

## 関連リンク

- [View API リファレンス](api-view.md) — `KLineChartView` のグループ別メソッド。
- [設定とレイアウト](api-config.md) — `ChartConfig` のフィールドと既定レイアウト。
- [データ連携](data-integration.md) — `Series`、`DataLoader`、`Tick` の実践的な使い方。
- [インジケーター](indicators.md) — 組み込みインジケーターのカタログとパラメータールール。
- [描画とオーバーレイ](overlays.md) — Overlay ツール、スタイリング、`overlay_store` 永続化。
- [イベントマーカー](markers.md) — マーカーの検証、レイアウト、インタラクション。
- [イベント](events.md) — `ChartEvent` のペイロードとディスパッチ順。
- [はじめに](getting-started.md) — クレートをインストールし、サンプルを実行する。
