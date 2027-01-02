---
title: 設定とレイアウト
description: ChartConfig の全フィールドと既定値、既定の分析レイアウト、ペイン種別、インジケーターバインディングを説明します。
---

# 設定とレイアウト

`ChartConfig` は `KLineChartView` の構築時設定です。メインチャートの初期スタイル、メインペインの主軸に対する価格モードの上書き、ビューポートパラメーター、ペインレイアウト、インジケーターバインディング、表示オプション、チャートのタイムゾーン、レスポンシブ価格軸オプション、テーマ上書き、フォーマッター、ホットキーを保持します。このページではすべてのフィールドと既定値を列挙し、次に既定の分析レイアウトと、構築時と実行時 setter の間での設定の分かれ方を説明します。

## ChartConfig のフィールド

| フィールド | 型 | 既定値 | 用途 |
|---|---|---|---|
| `chart_style` | `ChartStyle` | `ChartStyle::CandleSolid` | メインシリーズの描画形状。 |
| `price_scale_mode` | `PriceScaleMode` | `PriceScaleMode::Linear` | メインペインの主軸の価格スケールモードを上書きします。他の軸は各自の `YAxis.mode` を維持します。 |
| `bar_width` | `f64` | `DEFAULT_BAR_WIDTH`（8.0） | バーごとの論理 px 単位の初期バー間隔。 |
| `right_padding_ratio` | `f64` | `DEFAULT_RIGHT_PADDING_RATIO`（0.08） | 描画領域の幅に対する右パディングの比率。 |
| `font_family` | `Option<SharedString>` | `None` | フォントファミリー。`None` は GPUI の既定 `.SystemUIFont` を使用します。 |
| `diagnostics` | `bool` | `false` | 初回フレームと 60 フレームごとの描画診断を出力します。描画の意味論は変えません。 |
| `layout` | `ChartLayout` | `ChartLayout::analysis_default()` | 各ペインが参照するインジケーター id を含む初期ペインレイアウト。 |
| `indicators` | `Vec<IndicatorBinding>` | `default_analysis_indicators()` | 構築時に消費される初期インジケーターバインディング。 |
| `load_page_size` | `usize` | `DEFAULT_LOAD_LIMIT`（500） | `load_latest` と older ページリクエストが要求するバー数。 |
| `overlay_toolbar` | `bool` | `false` | `true` のときラップする Overlay ツールバーをチャートの上に描画します。 |
| `display` | `DisplayOptions` | `DisplayOptions::default()` | グローバルの価格・出来高精度、桁区切り、末尾ゼロ、tooltip 接尾辞。銘柄ごとの精度は実行時の上書きであり、`ChartConfig` のフィールドではありません。 |
| `time_zone` | `ChartTimeZone` | `ChartTimeZone::default()`（`Fixed(TimeZoneOffset::UTC)`） | チャート単位のタイムゾーン：時間軸ラベル、十字カーソルのバブル、tooltip の時刻と接尾辞に使います。`ChartTimeZone::fixed(offset)`、`ChartTimeZone::resolver(Arc<dyn TimeZoneResolver>)`、または `iana-timezone` feature 有効時の `ChartTimeZone::iana(identifier)` で設定します。 |
| `theme_toggle` | `bool` | `false` | `overlay_toolbar` も `true` のときテーマボタンを追加します。 |
| `overlay_toolbar_groups` | `bool` | `false` | ツールバー表示時に 18 個の描画ツールを 4 つのグループ化メニューへ折り畳みます。 |
| `overlay_style_editor` | `bool` | `false` | チャート右上に `316 × 166` の選択 Overlay スタイルパネルを表示します（8 色スウォッチ、Solid / Dashed / Dotted、線幅プリセット、hex カスタム色入力、塗りつぶし、ラベル、リセット、閉じる）。 |
| `show_last_price_line` | `bool` | `false` | 最新終値に破線の水平線を描き、右軸に対応する価格タグを表示します。 |
| `responsive_price_axis` | `bool` | `false` | ウィンドウビューポート幅によるレスポンシブな価格軸切り替えを有効にします。ビューポート幅が `COMPACT_PRICE_AXIS_BREAKPOINT`（1280 論理 px）未満の場合、価格軸はコンパクトスタイルを使用します：`COMPACT_PRICE_AXIS_WIDTH`（56 論理 px）、11px の価格目盛りとバブルテキスト、6px のラベル余白、18px のバブル高さ。それ以外は `layout.y_axis_width` と標準スタイル（12px/8px/20px）を維持します。変更されるのは価格目盛り、最新価格タグ、十字カーソルの価格バブルだけで、時間軸、OHLC tooltip、グリッド線、その他のプリミティブは変わりません。`layout.y_axis_width` は広い画面の基準値のままで、`axis_layout_options()` はコンパクト幅ではなく設定値を返します。 |
| `locale` | `Locale` | `Locale::ZhCn` | UI 言語。 |
| `tick_formatters` | `AxisTickFormatters` | 空 | 省略可能な価格軸と時間軸の目盛りラベルコールバック。 |
| `tooltip_formatter` | `TooltipFormatter` | 空 | 省略可能な OHLC tooltip 行コールバック。 |
| `theme_overrides` | `ThemeOverrides` | 空 | 基本テーマの上に適用する部分的なトークン上書き。 |
| `hotkeys` | `HotkeyBindings` | default | 組み込みナビゲーションキーが有効で、`with_binding` の上書きも `with_custom_binding` のアプリ独自ショートカットもありません。暗黙の既定レイヤーには未修飾の `[`（PreviousMarker）と `]`（NextMarker）のマーカーナビゲーションキーが含まれます。`with_builtin_enabled(false)` は他の組み込み既定とともにこれらを無効化しますが、それらのキーに対する明示的な `with_binding` は依然として優先されます。 |
| `zoom_enabled` | `bool` | `true` | ユーザーのジェスチャーとショートカットによるズーム（ホイール、キーボードズーム、`ZoomIn`/`ZoomOut`）を許可します。プログラムによる `zoom_at_*` は常に利用できます。 |
| `scroll_enabled` | `bool` | `true` | ユーザーのジェスチャーとショートカットによるパン（左ボタンドラッグ、キーボードナビゲーション、`Scroll*`）を許可します。プログラムによる `scroll_*` と `set_viewport` は常に利用できます。 |
| `history_capacity` | `usize` | `DEFAULT_HISTORY_CAPACITY`（100） | Overlay 編集履歴の容量。`0` で履歴記録を無効にします。[描画とオーバーレイ](overlays.md)を参照してください。 |

`display` は `price_precision` と `volume_precision` を含むグローバルのフォールバックです。`SymbolMeta` は `ChartConfig` の一部ではないため、実行時に `set_symbol_meta(meta, cx)` で設定します。銘柄の精度は対応するグローバル精度を上書きし、未設定の銘柄フィールドは `display` にフォールバックします。

## コンストラクター

| コンストラクター | 結果 |
|---|---|
| `ChartConfig::default()` | 5 つの既定インジケーターバインディングを持つ 4 ペインの分析レイアウトで、その他のフィールドはすべて既定値。 |
| `ChartConfig::single_pane()` | インジケーターなしの単一メインペイン。その他のフィールドはすべて `ChartConfig::default()` と同じ。 |

## 既定の分析レイアウト

`ChartLayout` は `panes: Vec<Pane>` と共有の `x_axis_height`、`y_axis_width`、`gap` を保持します。既定値は `DEFAULT_TIME_AXIS_HEIGHT`（28 論理 px）、`DEFAULT_PRICE_AXIS_WIDTH`（76 論理 px）、`DEFAULT_PANE_GAP`（0 論理 px）です。`MIN_PANE_HEIGHT` は 60 論理 px です。`AxisLayoutOptions` も同じ 3 つの既定値を使用します。

`ChartLayout::analysis_default()` は高さ比率 `[0.52, 0.16, 0.16, 0.16]` で 4 つのペインを構築します：

| ペイン | 種別 | 高さ比率 | インジケーター | Y 軸 |
|---|---|---|---|---|
| `PaneId(0)` | `PaneKind::Main` | 0.52 | `IndicatorId(0)`、`IndicatorId(1)` | `vec![YAxis::right_linear()]` |
| `PaneId(1)` | `PaneKind::Volume` | 0.16 | `IndicatorId(2)` | `vec![YAxis::right_linear()]` |
| `PaneId(2)` | `PaneKind::Indicator(IndicatorId(3))` | 0.16 | `IndicatorId(3)` | `vec![YAxis::right_linear()]` |
| `PaneId(3)` | `PaneKind::Indicator(IndicatorId(4))` | 0.16 | `IndicatorId(4)` | `vec![YAxis::right_linear()]` |

`ChartLayout::single_main()` は比率 1.0 でインジケーターなしの `PaneId(0)` メインペインを 1 つ構築します。`PaneKind` には 3 つのバリアントがあります：ローソクペイン用の `Main`、出来高ペイン用の `Volume`、先頭インジケーター id を運ぶインジケーターサブペイン用の `Indicator(IndicatorId)` です。

各 `Pane` は次のフィールドを持ちます：

| フィールド | 型 | 意味 |
|---|---|---|
| `id` | `PaneId` | 0 始まりのペイン識別子。 |
| `kind` | `PaneKind` | ペインの意味的な種別。 |
| `height_ratio` | `f64` | レイアウト解決時に正規化される高さの重み。 |
| `y_axes` | `Vec<YAxis>` | ペインの価格軸。最初が主軸です。 |
| `indicators` | `Vec<IndicatorId>` | ペインが参照するインジケーターインスタンス id を凡例順に並べたもの。 |

`default_analysis_indicators()` は既定レイアウトが使う 5 つの `IndicatorBinding` エントリを返します。各バインディングは `{ id, pane, key, y_axis_id }` で、既定のバインディングはすべて `y_axis_id = None` です。

| バインディング id | インジケーターキー | ペイン | Y 軸 |
|---|---|---|---|
| `IndicatorId(0)` | MA(20) | `PaneId(0)` | `None` |
| `IndicatorId(1)` | MA(60) | `PaneId(0)` | `None` |
| `IndicatorId(2)` | VOL() | `PaneId(1)` | `None` |
| `IndicatorId(3)` | MACD(12,26,9) | `PaneId(2)` | `None` |
| `IndicatorId(4)` | RSI([6,12,24]) | `PaneId(3)` | `None` |

## 構築時と実行時

一部のフィールドは構築時にのみ有効になるか、専用のメソッドで変更する必要があります：

- `font_family` には実行時 setter がなく、ビューの寿命の間は固定です。
- `bar_width` とビューポートは、再び `ChartConfig` を通すのではなく、`set_viewport` とズーム API で更新します。
- `price_scale_mode` はメインペインの主軸のモードを上書きします。それ以外の軸は各自の `YAxis.mode` を使用します。他の軸は `update_y_axis` で個別に変更します。
- `responsive_price_axis` は実行時 setter のない構築時オプションなので、ビューを作成するときに選択します。
- `load_page_size` は構築時にロードコントローラーが消費します。
- `layout` は実行時に `add_y_axis`、`update_y_axis`、`remove_y_axis` とインジケーターの作成/削除メソッドで調整できます。
- `chart_style`、`display`、`time_zone`、`locale`、`tick_formatters`、`tooltip_formatter`、`theme_overrides`、`hotkeys` には実行時 setter があります。[View API リファレンス](api-view.md) のグループ別メソッド表を参照してください。`set_time_zone(zone, cx)` はゾーンが実際に変わるときだけシーンを無効化して通知します。
- `zoom_enabled` と `scroll_enabled` は、実行時に View の getter/setter（`zoom_enabled()`、`set_zoom_enabled(enabled)`、`scroll_enabled()`、`set_scroll_enabled(enabled)`）で切り替えられます。変更は再描画を伴わず、ユーザーのジェスチャーとショートカットだけをゲートし、プログラム API、クロスヘア、選択、シーンキャッシュは変わりません。

## マーカーとビューのリンク

`ChartConfig` はマーカーリストもリンクグループも保持しません。どちらもビュー間で共有される実行時のホスト所有状態です：

- マーカーは `view.replace_markers(list, cx)` で供給し、`clear_markers(cx)` でクリアします。`ChartMarker::pane` の既定値は `PaneId(0)` なので、単一ペインのホストは追加フィールドなしで 0.7 の動作を維持できます。マーカーリストは `workspace_store` や `ChartConfig` の一部ではありません。ホスト側の永続化が必要な場合は `klinegp::marker_store` を使用してください。
- `ChartLinkGroup` はホストが作成し（`ChartLinkGroup::new()`）、`view.set_link_group(Some(group), cx)` で各ビューにハンドルをクローンして共有します。`ChartConfig` のフィールドではなく、シリアライズもされず、ワークスペーススナップショットにも入りません。サポートするのは GPUI ビューだけです。
- マーカーのキーボードナビゲーションは上記の `hotkeys` 設定を使用します。既定の `[`/`]` バインディングは `with_binding` で置き換え、`with_builtin_enabled(false)` で無効化し、実行時に `set_hotkeys` で変更できます。

## 制限

- フィールドの型と既定値はソースコードに従います。このページは `KLineChartView` のメソッドシグネチャを列挙しません。
- `diagnostics` は診断出力のみを制御し、描画の意味論を変えません。
- `load_page_size` はビュー自身のロードコントローラーに影響します。結果を手動で適用するホストは独自のページサイズを決めます。
- `single_pane()` は `layout` と `indicators` だけを変更し、その他のフィールドはすべて `ChartConfig::default()` と同じです。
- `theme_overrides` は `KLineChartView::new` に渡したテーマの上に重ねられ、`set_theme` をまたいで有効のままです。
- マーカーリスト、マーカーのインタラクション状態、リンクグループのメンバーシップは設定ではなく、`workspace_store` によって復元されません。[イベントマーカー](markers.md) と [操作とショートカット](interaction.md) を参照してください。

## 関連リンク

- [View API リファレンス](api-view.md) — 実行時 setter と完全なメソッド表。
- [コアデータ型](api-types.md) — `ChartLayout`、`Pane`、`YAxis`、インジケーターバインディングのフィールドレベルリファレンス。
- [軸とフォーマット](axes-and-formatting.md) — 軸モード、レイアウトオプション、表示オプション。
- [テーマと外観](theming.md) — テーマトークン、上書き、チャートスタイル。
