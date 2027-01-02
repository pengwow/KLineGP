---
title: バージョンと互換性
description: バージョン方針とホストのアップグレードガイド。0.9.0、0.8.0、0.7.0、0.4.0、0.3.0、0.2.0 の変更、互換性メモ、移行手順を説明します。
---

# バージョンと互換性

KLineGP はセマンティックバージョニングに従います。現在のリリースは `0.9.0` で、最初の公開リリースは `0.1.0`（2026-12-22）でした。バージョンがまだ 1.0 未満のため、マイナーリリースに破壊的な API 変更が含まれることがあります。このページではバージョン方針と、最近のマイナーリリースで導入されたソースコードレベルの変更を説明します。

現在のリリースのインストールピンは[はじめに](getting-started.md)に記載されており、ワークスペースの Cargo マニフェストと一致しています。以下の各節は永続的なリリースノートとして保持され、直前のマイナーリリースやそれより古いバージョンからのアップグレードに利用できます。

## バージョン方針

- リリースは `SemVer` に従います。`1.0.0` より前はマイナーリリースに破壊的な API 変更が含まれることがあり、パッチリリースは修正用に予約されています。
- 現在のバージョンは `0.9.0` で、最初の公開バージョンは `0.1.0`（2026-12-22 リリース）です。
- リリース `0.2.0`（2026-12-25 リリース）では読み取り専用のイベントマーカーレイヤーが追加されました。それより前のバージョンからアップグレードするホスト向けに、下記にその変更を残しています。
- バージョン履歴とリリースごとの注記はリポジトリの [CHANGELOG.md](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md) にあります。
- リリース済みバージョンの API シグネチャは [docs.rs/klinegp](https://docs.rs/klinegp) と [docs.rs/klinegp-core](https://docs.rs/klinegp-core) に公開されています。
- クレートのバージョンは `overlay_store` JSON 形式バージョンとは独立に SemVer に従います。形式バージョンが変わらない限り、保存済みオーバーレイの移行は不要です。
- GPUI は正確に固定されています。KLineGP をアップグレードする際は、混在させるのではなく、はじめに記載された対応する GPUI ピンを使用してください。

以下の各リリース節は、変更を導入したバージョンごとにまとめた永続的な記録です。新しいバージョンが公開されても、公開済みのアップグレード注記は書き換えられません。

アップグレードで 1 つ以上のマイナーリリースを飛ばす場合は、依存関係、enum、構造体の移行手順を漏らさないよう、間にあるすべての節を順番に確認してください。

## 0.10.0 の追加

0.10.0 では、取引ティックを複数期間の OHLCV バーに集約するオプションの `klinegp-agg` クレートが追加されます。既存のクレートと並んで公開される独立したクレートであり、既存のクレートは公開 API と動作を維持するため、`0.9.0` からのアップグレードにソースコードの変更は不要です。ティックを集約するには `klinegp-agg = "0.9.0"` を追加し、[ティック集約](aggregation.md)を参照してください。現在のリリースのインストールピンは[はじめに](getting-started.md)に記載されています。ワークスペースのバージョン `0.9.0` から `0.10.0` への更新は、手作業ではなくリリースフローが処理します。

## 0.9.0 の破壊的変更と追加

0.9.0 はマーケットタイムのリリースです。タイムゾーンは `DisplayOptions` からチャート単位の `ChartTimeZone` に移り、タイムスタンプごとに解決され、オプションで IANA/DST をサポートします。1.0 より前のマイナーリリースとしてソースレベルとワイヤー形式の変更を含むため、`0.8.0` からのアップグレードには次の更新が必要です：

1. **`DisplayOptions` はタイムゾーンを持たなくなりました：** `timezone: TimeZoneOffset` フィールドと `format_tooltip_time(ts_ms)` メソッドが削除されます。`DisplayOptions` は `Copy` のままで、`show_timezone_suffix` は残ります。完全な構造体リテラルを更新し、代わりにチャートのタイムゾーンを設定してください（`ChartConfig.time_zone`、`view.set_time_zone`、`TuiApp::set_time_zone`、または `ChartSceneInput.time_zone`）。tooltip の時刻は `ChartTimeZone::format_tooltip_time(ts_ms, options.show_timezone_suffix)` でフォーマットします。
2. **新しいタイムゾーン契約：** `ChartTimeZone`（`Fixed(TimeZoneOffset)` または `Resolver(Arc<dyn TimeZoneResolver>)`、`Clone` だが `Copy` ではない、既定は `Fixed(UTC)`、`fixed`、`resolver`、`offset_at`、`label_at`、`format_tooltip_time`、`fixed_offset`、`identifier` と feature ゲートの `iana` を提供）と `TimeZoneResolver`（`offset_at`、既定実装の `label_at` と `identifier`）は `klinegp-core` と `klinegp` ファサードからエクスポートされます。`TimeZoneOffset`、`format_time_label_in_zone`、`format_tooltip_time_in_zone`、`time_ticks` はシグネチャと固定オフセット出力を維持します。軸の目盛り、クロスヘアのバブル、tooltip の時刻、接尾辞、`TimeLabelContext.timezone` はすべてタイムスタンプごとに解決されます。`TimeLabelContext.timezone` はその目盛りで解決されたオフセットを意味します。
3. **`time_ticks_with_options` を削除：** `time_ticks_with_zone(series, viewport, plot, min_spacing_px, &options, &time_zone)` を使ってください。`options` パラメーターは呼び出し箇所の互換性のために残ります。タイムゾーンは `ChartTimeZone` からのみ取得されます。
4. **シーン入力とビルダー：** `ChartSceneInput` に必須の借用フィールド `time_zone: &ChartTimeZone` が追加されます。`build_pane_crosshair_with_options_and_tooltip_formatter_and_style` と `build_crosshair_with_options_and_tooltip_formatter` は `options` の直後に `time_zone: &ChartTimeZone` パラメーターを追加します。単純な変種はシグネチャを維持し、固定 UTC でフォーマットします。外部の構造体リテラルと呼び出し元を更新してください。
5. **GPUI と TUI のホスト API：** `ChartConfig` に `time_zone: ChartTimeZone`（既定 `Fixed(UTC)`、`ChartConfig` は `Clone` のまま）が追加されます。`KLineChartView::time_zone()` と `set_time_zone(zone, cx) -> bool`。変更時はシーンキャッシュを無効化し、`ui_revision` を増やし、通知します。同値は `false` を返します（固定オフセットは値で比較、リゾルバーは `Arc::ptr_eq`）。`set_display_options` はタイムゾーンに触れなくなりました。`TuiApp::time_zone()` / `set_time_zone(zone) -> bool` も同様で、次のフレームでシーンを再構築します。どちらのレンダラーもインタラクティブなタイムゾーンセレクターは追加しません。
6. **オプションの `iana-timezone` feature：** `klinegp-core`、`klinegp-gpui`、`klinegp-tui`、`klinegp` で既定無効です。`IanaTimeZone`、`IanaTimeZoneError`、`ChartTimeZone::iana(&str) -> Result<_, IanaTimeZoneError>` を追加し、他の crate へ feature を転送します。tzdb を同梱する `jiff 0.2.46` に支えられます。既定ビルドの依存集合は変わりません。`klinegp` は core と gpui に feature を転送し、ワークスペースの IANA 読み書きを可能にします。
7. **ワークスペース形式 v2：** `WORKSPACE_FORMAT_VERSION` は `2`。`WorkspaceEnvelope` に `time_zone: WorkspaceTimeZone` が追加され、`display` から `timezone_minutes` が削除されます（`show_timezone_suffix` は保持）。`capture_workspace(&view)` は `Result<WorkspaceEnvelope, WorkspaceError>` を返すようになりました。カスタムリゾルバーは `WorkspaceError::UnsupportedTimeZone` を返します。v2 のワイヤーは `"time_zone":{"kind":"fixed","offset_minutes":480}` または `{"kind":"iana","identifier":"Asia/Shanghai"}` を使います。v1 ドキュメントは引き続き読み込め（`display.timezone_minutes` は固定ゾーンにマップされ、`show_timezone_suffix` は保持）、書き出しは常に v2 です。IANA ワークスペースの読み込み・適用には `iana-timezone` feature が必要です。空または不明な識別子、不正なオフセット、不明な kind は明示的に失敗し、`apply_workspace` の失敗時はビューを変更しません。`WorkspaceError` に `UnsupportedTimeZone { reason }` が追加されます。不正なオフセットは `InvalidDisplay` を使い、フィールドは `timezone_minutes`（v1）または `time_zone.offset_minutes`（v2）です。
8. **変更なし：** `ChartEvent` は 16 変体のまま、`overlay_store` と `marker_store` の形式は不変、`TimeZoneOffset` と固定オフセットのフォーマット出力は不変、タイムゾーン UI や CLI フラグも追加されません。`Bar.ts` は UTC ミリ秒のままです。タイムゾーンは表示テキストと `TimeLabelContext.timezone` のみを変更します。

移行例：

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

## 0.8.0 の破壊的変更と追加

0.8.0 はマルチペインのイベントマーカーとチャートリンクのリリースです。1.0 前のマイナーリリースとして、ソースコードレベルの変更を含みます。`0.7.1` からのアップグレードには次の更新が必要です：

1. **`ChartMarker` にペインが追加：** `ChartMarker` は `id` の後に `pub pane: PaneId` を持ちます。`ChartMarker::new` は `PaneId(0)`（メイン価格ペイン）を設定し、`with_pane(pane)` で変更します。完全な構造体リテラルに `pane: PaneId(0)` を追加するか、`ChartMarker::new(...).with_pane(...)` で構築してください。また、網羅的な分解にこのフィールドを含めるか `..` を使用してください。`pane` は `MarkerError` で検証されません。レイアウトは実効レイアウトにないペインをスキップします。
2. **`MarkerStyle` のフィールド変更：** `{ color: OverlayColor, shape: MarkerShape }` が `{ color_index: u8 }` を置き換えます。`MarkerStyle::default()` は `OverlayColor::Palette(0)` と `MarkerShape::Bubble` なので、旧 `MarkerStyle { color_index: n }` は `MarkerStyle { color: OverlayColor::Palette(n), shape: MarkerShape::Bubble }` になります（パレット 0 と Bubble を意図している場合は `MarkerStyle::default()`）。範囲外のパレットインデックスは引き続き `MarkerError::InvalidColorIndex { color_index }` を返し、`OverlayColor::Custom(Color)` が受理されるようになりました。`MarkerShape::{Bubble, Dot, Flag}` は snake_case の `bubble`/`dot`/`flag` としてシリアライズされます。
3. **レイアウト構造体の変更：** `MarkerBubbleLayout` は `color_index` を `color: OverlayColor` に置き換え、`pane: PaneId` と `shape: MarkerShape` を追加します。`MarkerCardLayout.color_index` は `color: OverlayColor` になります。`MarkerFrameLayout` は `stats: MarkerLayoutStats`（`klinegp-core` と `klinegp` からエクスポートされる新しい公開型）を追加します。外部の構造体リテラルと分解（レイアウトのモックを含む）を更新してください。新しいマルチペイン入口 `layout_marker_frame_panes(series, viewport, solved, axis_scales, markers, hovered, active)` が追加され、`layout_marker_frame`/`layout_marker_bubbles` は `PaneId(0)` 用の単一ペインラッパーのままで、`layout_marker_card` はシグネチャを維持します。
4. **`HotkeyAction` にマーカーアクションが追加：** `PreviousMarker` と `NextMarker` が新しいバリアントです。列挙型は `#[non_exhaustive]` なので、外部の match には新しいアームまたはワイルドカードアームが必要です。既定の未修飾 `[`/`]` バインディングは `HotkeyBindings::default_bindings()` と `default_action_for` の一部で、他の既定と同様に `builtin_enabled` でゲートされます。明示的な `with_binding` が上書きします。ナビゲーションは既存の `MarkerInteractionChanged` のみを発行し、ターゲットがない場合はキーを消費しません。
5. **新しい `marker_store` ファサード：** `klinegp::marker_store`（関数と型はクレートルートで再エクスポート）は `MARKER_FORMAT_VERSION = 1`、`MarkerEnvelope`、`MarkerEnvelopeError`、`serialize_markers`、`deserialize_markers` を追加します。形式 v1 は新規で、読み込むべき旧バージョンはありません。`overlay_store` v1/v2 と `workspace_store` v1 は変わらず、マーカーはワークスペーススナップショットに追加されません。
6. **新しい `ChartLinkGroup` GPUI API：** `ChartLinkGroup`（`klinegp-gpui` で定義、`klinegp` が再エクスポート）、`KLineChartView::link_group()`、`set_link_group(Option<ChartLinkGroup>, cx) -> bool`。ビューごとにオプトインで、ホストが作成しクローンしたハンドルで保持し、弱参照メンバーのみを保存し、メインペインの時間ウィンドウとクロスヘアのみを同期します。TUI はサポートしません。
7. **イベントと形式の安定性：** `ChartEvent` は 16 バリアントのままです（マーカーナビゲーションやリンクのためのバリアントは追加されません）。`MarkersChanged` は新しい `ChartMarker` フィールドを運び、`ChartConfig` は変わらず、新しい実行時依存関係も追加されません。

移行例：`let style = MarkerStyle { color: OverlayColor::Palette(3), shape: MarkerShape::Bubble };` が `let style = MarkerStyle { color_index: 3 };` を置き換えます。マーカーリテラルは `ChartMarker { id, pane: PaneId(0), anchor, label, style, detail }` または望ましくは `ChartMarker::new(id, anchor, label)?.with_pane(PaneId(0)).with_style(style)` になります。`view.replace_markers(markers, cx)` は変わりません。`bubble.color_index` の参照は `bubble.color` になり、`bubble.shape` / `bubble.pane` が新たに検査に使えます。

## 0.7.0 の破壊的変更と追加

0.7.0 はクリエイティブワークスペースのリリースです。`0.6.0` からアップグレードすると、以下のソースコードレベルの変更と追加が発生します：

1. **`ChartEvent` のペイロードとバリアント：** `SelectionChanged` は `{ selected_overlay: Option<OverlayId>, selected_overlays: Vec<OverlayId> }`（描画順の完全な選択）を運ぶようになりました。3 つのバリアントが追加されました：`HistoryChanged { can_undo, can_redo, undo_depth, redo_depth }`、`OverlayTextEditRequested { overlay, current_text }`、`OverlayTextEditClosed { overlay, committed }`（合計 16 バリアント）。`SelectionChanged` の網羅的な分解を更新し、`#[non_exhaustive]` 列挙型では `_` のフォールバックアームを残してください。
2. **`ChartSceneInput` のフィールド：** 借用参照の `selected_overlays: &[OverlayId]` と `marquee: Option<Rect>` を追加します。外部の構造体リテラルを更新してください。
3. **`ChartConfig` のフィールド：** `history_capacity: usize`（既定 `DEFAULT_HISTORY_CAPACITY = 100`、`0` で履歴記録を無効化）を追加します。完全な構造体リテラルを更新するか、`..Default::default()` / `..ChartConfig::single_pane()` を使用してください。
4. **`HotkeyAction` と既定値：** `CopySelectedOverlays`、`CutSelectedOverlays`、`PasteOverlays`、`DuplicateSelectedOverlays`、`SelectAllOverlays`、`DeleteSelectedOverlays` を追加します。クレート外の網羅的な match には新しいアームが必要です。既定の Delete/Backspace は、従来の `DeleteSelectedOverlay`（プライマリのみ）ではなく `DeleteSelectedOverlays`（選択中のすべての未ロック Overlay、1 つの履歴エントリー）をトリガーするようになりました。従来のバリアントはホストのバインディング用に残りますが、既定のバインディングはありません。プラットフォームのプライマリ+C/X/V/D/A の編集既定値は暗黙のレイヤーとして解決されます（`bindings()` では返されません）。明示的な `with_binding` とカスタムバインディングの後、組み込みナビゲーションの前に評価されます。`default_action_for` がそれを問い合わせ、`HotkeyBindings::with_builtin_enabled(false)` で無効になります（`set_hotkeys` または `ChartConfig.hotkeys` を通じてバインディングを適用します）。
5. **ワークスペース永続化：** 新しい `klinegp::workspace_store`（`WORKSPACE_FORMAT_VERSION = 1`、ネストされた overlay ドキュメント v2）が `WorkspaceEnvelope`、`WorkspaceOverlays`、`WorkspacePane`、`WorkspaceIndicator`、`RestoreOptions`、`RestoreStrategy::{Strict, SkipUnknown}`、`RestoreReport`、`SkippedIndicator`、`WorkspaceError`、`capture_workspace`、`serialize_workspace`、`deserialize_workspace`、`apply_workspace` を追加します。Overlays、インジケーター、ペイン/Y 軸、チャートスタイル、表示オプション、テーマ上書きをキャプチャします。データ、ビューポート、選択、ロケール、ホットキー、ウィンドウ構造は永続化しません。`overlay_store` は形式バージョン 2 のままなので、既存の Overlay JSON の移行は不要です。
6. **Overlay のクリップボードと複製：** `OverlayClipboard`（`OVERLAY_CLIPBOARD_FORMAT_VERSION = 1`）、`OverlayClipboardError`、`PasteOffset::{Auto, None, Data}`、`ClipboardEnvelopeError` を持つファサードの `serialize_overlay_clipboard` / `deserialize_overlay_clipboard`、およびビューメソッド `copy_selected_overlays`、`cut_selected_overlays`、`paste_overlays`、`duplicate_selected_overlays` を追加します。
7. **テキスト編集（ホストモーダルのフォールバック）：** 0.7.0 の IME スパイクは実際の CJK IME 検証を完了しなかったため IME ゲートは失敗し、キャンバス内のインラインエディターも ASCII のみのエディターも出荷されません。`validate_overlay_text`、`editing_overlay_text`、`begin_overlay_text_edit`、`commit_overlay_text_edit`、`cancel_overlay_text_edit`、および `OverlayTextEditRequested`/`OverlayTextEditClosed` イベントを追加します。ホストは自身のモーダル入力コントロール（IME を含む）でテキストを編集し、commit/cancel を呼び出します。テキストのルールは変わりません（非空、単一行、制御文字なし、最大 160 の Unicode スカラー）。
8. **追加の選択 API と履歴 API：** `selected_overlays`、`select_overlays`、`toggle_overlay_selection`、`clear_overlay_selection`、`select_all_overlays`、`set_selected_overlays_locked`、`set_selected_overlays_visible`、`apply_overlay_style_patch_to_selected`、`delete_selected_overlays`、`history_depth`、`can_undo`、`can_redo`、`undo`、`redo`、`clear_edit_history`、`begin_edit_transaction`、`commit_edit_transaction`、`cancel_edit_transaction`。プラットフォーム修飾キーのクリックで選択を切り替え、空のプロットで Shift+ドラッグするとマーキー選択が始まり、選択中の未ロックオブジェクトをドラッグするとグループ全体が移動します。

## 0.4.0 の互換性の変更と追加

0.4.0 は 2026-12-29 にリリースされました。`0.3.0` から `0.4.0` へのアップグレードでは、次のソースレベルおよびシリアライズの変更があります：

1. **`OverlayStyle` の色フィールド：** `color_index: u8` が `color: OverlayColor` に置き換わります（パレットインデックス `0..8` は `OverlayColor::Palette(i)`、任意の RGBA は `OverlayColor::Custom(color)`。旧 `color_index: 0` は `OverlayColor::Palette(0)` に相当）。旧 JSON の `color_index` もデシリアライズでき、`Palette` にマッピングされます。
2. **`OverlayLineStyle`：** `#[non_exhaustive]` と `Dotted` バリアントが追加され、クレート外の `match` には `_` アームが必要です。JSON 出力が `"Solid"`/`"Dashed"` から snake_case の `"solid"`/`"dashed"`（と `"dotted"`）に変わり、読み込みはエイリアスで両方の表記を受理します。
3. **`overlay_store` のバージョン：** `OVERLAY_FORMAT_VERSION` と書き込まれる `"version"` が `2` になります（スタイルは `"color"` と snake_case の `line_style` を出力）。`deserialize_overlays` は引き続きバージョン `1` と `2`（`1..=2`）を読み込み、v1 データは次回の `serialize_overlays` 保存時に v2 へアップグレードされます。
4. **`OutputDraw` のバリアント：** もともと `#[non_exhaustive]` だった列挙型に `Step` と `Band { other: OutputId }` が追加され、既存の `_` フォールバックはそのまま使えます。
5. **`ChartEvent::CustomHotkey`：** もともと `#[non_exhaustive]` だった `ChartEvent` の末尾（`PaneDividerDragged` の後）に追加され、合計 13 バリアントになりました。外部の `match` には `_` を残してください。[イベント](events.md)の説明の通り、`CustomHotkey` は単独でディスパッチされ、12 イベントの状態スナップショットバッチには入りません。
6. **スタイルパネルのレイアウト構造：** `OverlayStyleEditorLayout` に `hex_input_rect` が追加されます（全体リテラル/分解ではフィールド追加か `..` が必要）。固定高さは `132`→`166`（最小領域 `332×148`→`332×182`）。`controls` は 17→18 件に変わりインデックスが移動します（線種 `8..11`、線幅 `11..14`、塗り/ラベル/リセット/閉じる `14..18`）。`layout.control(...)` の使用を推奨します。
7. **スタイルパネルの操作 enum：** `OverlayStyleEditorAction` は `#[non_exhaustive]` ではなく、`SetCustomColor(Color)` が追加されるため、外部の網羅的 `match` には腕の追加または `_` が必要です。`SetLineWidth` はプリセット限定ではなく、任意の有限値 `0.5..=8.0` を受け付けます（プリセットは `1.5`/`3.0`/`6.0` のまま）。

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

`0.4.0` の新機能（[カスタムインジケーター](custom-indicators.md)、[描画とオーバーレイ](overlays.md)、[インタラクション](interaction.md)、[軸とフォーマット](axes-and-formatting.md)を参照）：
- カスタムインジケーター：共有読み取り専用 `IndicatorCatalog`、`Step`/`Band` 出力、出力ごとの `IndicatorOutputStyle` 上書き、`view.indicator_snapshots()` による `IndicatorSnapshot` のキャプチャ（キャプチャのみ。一括復元と `workspace_store` の永続化は 0.5 に延期）。
- オーバーレイとホットキーなど：`OverlayColor::Custom` RGBA、`Dotted` 点線、hex 入力（`parse_hex_color`、`set_selected_overlay_hex_color`）、一括クエリと削除（`OverlayFilter`、`overlay_ids`、`remove_overlays`、`remove_overlays_matching`）、カスタムホットキー（`CustomHotkeyBinding`、`with_custom_binding` から `ChartEvent::CustomHotkey` を発行）、`BigNumberStyle` を使った `format_big_number` による大きな数のフォーマット。

## 0.3.0 の破壊的変更と追加

0.3.0 は 2026-12-28 にリリースされました。0.2.0 からアップグレードすると、以下のソースコードレベルの変更が発生します。

- `ChartEvent`、`Layer`、`HotkeyAction`、`OutputDraw`、`Period` が `#[non_exhaustive]` になりました。下流コードの網羅的な match にはワイルドカードの腕（`_`）を追加してください。
- `Period` に `Second1`、`Second5`、`Second15`、`Second30`、`Year1`、`Custom(PeriodSpec)` が追加され、新しい公開型 `PeriodSpec { unit: PeriodUnit, span: u32 }` と `PeriodUnit { Second, Minute, Hour, Day, Week, Month, Year }` が導入されます。`"Min1"` などの既存の期間 JSON は読み込めます。カスタム期間は外部タグ形式 `{"Custom":{"unit":"Minute","span":2}}` を使用します。`Custom(PeriodSpec)` がデータを持つため、`Period` はフィールドなしの列挙型ではなくなりました。`period as u8` のような整数キャストはコンパイルできなくなります。下の `tag` マッピングのような明示的な `match`、`label()`、または serde に置き換えてください。
- `DisplayOptions` の `price_precision` と `group_thousands` の間に `volume_precision: Option<u8>` が追加されます。完全な構造体リテラルにはフィールドを追加するか、`..Default::default()` を使用してください。網羅的な分解パターンも同様に、フィールドを追加するか `..` を使用してください。
- `SymbolMeta` は core クレートとファサードから公開され、ビューに `set_symbol_meta(meta, cx)` と `symbol_meta()` が追加されます。`set_symbol_meta` はどちらの精度フィールドも `0..=12` にクランプします。正規化後の値が同じ場合は `false` を返し、シーンキャッシュの無効化、`ui_revision` の加算、通知は行いません。変更時はキャッシュを無効化し、`ui_revision` を加算して通知します。`set_data` と成功した `switch_symbol` はメタデータをクリアし、`switch_period` は保持し、ローダーがないために失敗した銘柄切り替えでは変更しません。`SymbolMeta::display_name` はアクセシビリティ要約にのみ影響します。`DisplayOptions::with_symbol_meta` が唯一の結合入口で、銘柄の精度を優先し、グローバルオプションをフォールバックにします。
- `ChartConfig` の末尾に 2 つの `bool` フィールド `zoom_enabled` と `scroll_enabled` が追加され、どちらも既定で `true` です。完全な構造体リテラルには両方のフィールドを追加するか、`..Default::default()`（または `ChartConfig::single_pane()` などの別の基点）を使用してください。網羅的な分解パターンも同様に追加するか `..` を使用してください。どちらも実行時にビューの getter/setter で再描画なしに切り替えられます。`PaneInsert` と新しいペイン、オーバーレイ、ビューポートのメソッドは追加 API です。`overlay_store` JSON のバージョンは変わりません。
- `ChartEvent`（すでに `#[non_exhaustive]`）は `RealtimeStatusChanged` の後に 4 つのバリアントを追加します：`PanesChanged { panes: Vec<Pane>, maximized: Option<PaneId> }`、`ViewportAction { pane: PaneId, kind: ViewportActionKind, viewport: Viewport }`、`CandleBarClicked { pane: PaneId, data_index: usize, bar: Bar }`、`PaneDividerDragged { divider_index: usize, left: PaneId, right: PaneId }`。新しい公開型 `ViewportActionKind { Zoom, Scroll }` も追加されます。ワイルドカードの腕を持つ既存の match は引き続きコンパイルでき、既存の 7 種類のイベントと `RealtimeStatusChanged` の意味と相対順は変わりません。`set_pane_height_ratio` は成功時に `PanesChanged` を発行するようになりました。プログラムによる `zoom_at_*` と `scroll_*`（`scroll_to_real_time` を含む）は、ビューポートが実際に変わった場合に `VisibleRangeChanged` の後に `ViewportAction` を発行します。`set_viewport` は引き続き `VisibleRangeChanged` のみを発行します。Cargo、バージョン、`overlay_store` に変更はありません。

移行例：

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

## 0.2.0 の破壊的変更

`0.2.0` リリースは読み取り専用のイベントマーカーレイヤーを追加し、網羅的にマッチングする下流コードに対して 2 つのソースレベルの破壊的変更をもたらします：

- `ChartEvent` に 2 つの新しいバリアント `MarkersChanged` と `MarkerInteractionChanged` が追加されました。`ChartEvent` に対する下流の網羅的 `match` には、両方のバリアントの分岐またはワイルドカードアームを追加する必要があります。
- `Layer` に新しい `Marker` バリアントが追加されました。`Layer` に対する下流の網羅的 `match` には `Layer::Marker` 分岐を追加する必要があります。マーカーのバブルは `Layer::Marker` に描画され、引出線は `Layer::Overlay`、詳細カードは `Layer::Tooltip` に残ります。
- イベントのディスパッチ順は並べ替えではなく拡張されました：元の 5 種類のイベントは相対順を維持し、2 つのマーカーイベントは `OverlayToolChanged` の後に追加され、先に `MarkersChanged`、次に `MarkerInteractionChanged` が来ます。イベントスナップショットはマーカーのリビジョンとマーカーインタラクション id だけを保存します。

## 0.2.0 で追加されたもの

- `klinegp-core` と `klinegp` ファサードの両方からエクスポートされる読み取り専用マーカー型とヘルパー：`ChartMarker`、`MarkerId`、`MarkerAnchor`（`Bar` と `Point`）、`MarkerSide`（`Above` と `Below`）、`MarkerStyle`（テーマパレットのインデックス 0..8）、`MarkerDetail`、`MarkerError`、および `validate_markers` と、バブル、カード、フレームのレイアウトおよびヒットテスト用ヘルパー。
- 新しいビューのマーカー API：

| ビューメソッド | 動作 |
|---|---|
| `markers` | 現在のマーカーをホスト順で返します。ホストがリストを提出するまでは空です。 |
| `replace_markers` | 完全なマーカーリストをトランザクション的に検証して置き換えます。同一のリストは no-op です。 |
| `clear_markers` | マーカーとホバー/固定詳細状態をクリアします。 |
| `hovered_marker` | 現在ホバー要約を表示しているマーカー id（存在する場合）。 |
| `active_marker` | 詳細カードが固定されているマーカー id（存在する場合）。 |
| `dismiss_marker_detail` | マーカーリストを変更せず、固定された詳細カードだけを閉じます。 |

- `preview-web` の単一チャートワークベンチは、「Example markers · not strategy signals」/「示例标记，非策略信号」とラベル付けされた合成のホスト所有サンプルマーカーを表示します。マトリックスビューとデスクトッププレビューは変わりません。
- `0.2.0` は狭いビューポート向け価格軸の公開項目も追加します。`COMPACT_PRICE_AXIS_BREAKPOINT`、`COMPACT_PRICE_AXIS_WIDTH`、`PriceAxisStyle`、`_with_style` 接尾辞を持つシーンビルダーヘルパーなどです。完全なリストは CHANGELOG と docs.rs にあります。

## アップグレード手順

1. 依存バージョンを更新します。`klinegp = "0.9.0"` を使用して `gpui = "=0.3.0"` を固定します。計算カーネルだけが必要なホストは `klinegp-core = "0.9.0"` にのみ依存できます。
2. 0.9.0 へのアップグレードでは、`DisplayOptions` のリテラルから `timezone` を削除し、`DisplayOptions::format_tooltip_time` の呼び出しを `ChartTimeZone::format_tooltip_time` に置き換え、`ChartSceneInput` と 2 つの完全なクロスヘアビルダーに `time_zone` を追加し、`time_ticks_with_options` を `time_ticks_with_zone` に置き換え、`capture_workspace` の `Result` を処理し、タイムゾーンを `ChartConfig.time_zone` / `set_time_zone` に移します。ワークスペース v1 JSON は引き続き読み込め、v2 として書き戻されます。IANA ゾーンが必要な場合のみ `iana-timezone` を有効にします。
3. 0.8.0 へのアップグレードでは、`ChartMarker` の構造体リテラルに `pane` を追加し、`MarkerStyle` の値を `{ color, shape }` に書き換え（例示コードでは `MarkerStyle { color_index: n }` は `MarkerStyle { color: OverlayColor::Palette(n), shape: MarkerShape::Bubble }` になります）、`MarkerBubbleLayout`/`MarkerCardLayout`/`MarkerFrameLayout` のリテラルと分解を更新し、網羅的な `HotkeyAction` の match で `PreviousMarker`/`NextMarker` をカバーします（列挙型は `#[non_exhaustive]`）。`marker_store` と `ChartLinkGroup` の採用は任意です。
4. `#[non_exhaustive]` になった enum（`ChartEvent`、`Layer`、`HotkeyAction`、`OutputDraw`、`Period`）の下流の網羅的 match にワイルドカードアーム（`_`）を追加します。
5. `period as u8` のような `Period` の整数キャストを、明示的な `match`、`label()`、serde に置き換えます。カスタム期間は `PeriodSpec`（`unit: PeriodUnit, span`）と外部タグ形式 JSON `{"Custom": ...}` を使い、`"Min1"` などの既存値は引き続き読み込めます。
6. 完全な構造体リテラルと網羅的な分解を更新します。`DisplayOptions` に `volume_precision`、`ChartConfig` に `zoom_enabled`、`scroll_enabled`、`history_capacity`、`ChartSceneInput` に `selected_overlays`/`marquee` を追加するか、`..Default::default()`（または `ChartConfig::single_pane()` などの基点）とパターンの `..` を使用してください。0.7.0 へのアップグレードでは、`SelectionChanged` の分解と、網羅的な `HotkeyAction`/`ChartEvent` の match も更新してください。新しい `SymbolMeta` とビューメソッドの採用は任意です。
7. Delete/Backspace の 0.7.0 の動作変更を確認してください：既定の一括削除がプライマリのみの削除に代わります。ホストが従来の単一対象の動作を必要とする場合は、`HotkeyAction::DeleteSelectedOverlay` を明示的にバインドするか `delete_selected_overlay` を呼び出してください。従来のアクションに既定のバインディングはありません。
8. `0.2.0` より前（`0.1.0` など）からアップグレードする場合は、上の `0.2.0` の節も適用してください：明示的な `Layer` の match で `Layer::Marker` を処理し、`ChartEvent` の `MarkersChanged` と `MarkerInteractionChanged` をカバーします（明示的な分岐またはワイルドカードアーム）。`replace_markers` と読み取り専用マーカーのモデルは[イベントマーカー](markers.md)を参照してください。
9. 新しい API を呼び出さないホストに動作変更は必要ありません。`overlay_store` v1 JSON は引き続き読み込め、次回保存時に v2 へアップグレードされます。追加の完全なリスト（新しい `ChartEvent` バリアント、ペイン、オーバーレイ、ビューポートの API を含む）は CHANGELOG と docs.rs を確認してください。

0.2.0 のマーカーイベントを明示的に扱いつつ、追加される `ChartEvent` バリアントにも対応させるには、次のようにワイルドカードアームを残します：

```rust
match event {
    ChartEvent::MarkersChanged { .. } => {}
    ChartEvent::MarkerInteractionChanged { .. } => {}
    _ => {}
}
```

## 互換性とプラットフォーム

- ツールチェーン：Rust 1.101.0（edition 2024）。GPUI は `gpui = "=0.3.0"` に固定されています。
- リリース環境の検証：リリースチェックと公開は Linux x86_64（`ubuntu-latest`）で実行されます。CI は Linux x86_64 と Windows x86_64 でワークスペースのビルドと `klinegp-core`・GPUI のヘッドレステストを実行します。実ウィンドウ検証とパフォーマンス予算のベースラインは引き続き `macOS arm64` のみです。
- ライセンス：Apache-2.0。
- 永続化：`overlay_store` v1 JSON は引き続き読み込め、次回保存時に v2 へアップグレードされます。0.4 はフォーマットバージョン `2` を書き出します。`workspace_store` はフォーマットバージョン `2` を書き出し、v1 も引き続き読み込めます（`display.timezone_minutes` は固定ゾーンにマップされます）。`marker_store` はイベントマーカー用の新しい独立した v1 形式で、ワークスペーススナップショットの一部ではありません。

## 0.1.0 より前

以前の公開 API は存在しなかったため、`0.1.0` より前のバージョンに対する移行の約束はありません。

## 関連リンク

- [はじめに](getting-started.md) — 現在のリリースをインストールし、固定されたツールチェーンを揃える。
- [機能](capabilities.md) — 全機能面と既知の境界。
- [イベントマーカー](markers.md) — マーカーのデータモデル、検証、インタラクション、制限。
- [イベント](events.md) — `ChartEvent` のペイロード、ディスパッチ順、サブスクリプション。
