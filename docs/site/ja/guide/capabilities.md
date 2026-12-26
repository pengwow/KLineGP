---
title: 機能
description: KLineGP 0.1.0 のデータ読み込み、チャートスタイル、インジケーター、オーバーレイ、軸、イベント、永続化と既知の制限。
---

# 機能

このページでは、KLineGP `0.1.0` の公開インターフェースと、`main` 上にある次の 0.2.0 リリース向け（crates.io には未公開）の読み取り専用イベントマーカー層を説明します。インストールと最初のウィンドウについては[はじめに](getting-started.md)から、組み込みの詳細については[組み込み](embedding.md)を参照してください。

## データと読み込み

- **`Series`** は、確定済みのバー、形成中のバー、省略可能な売買代金列、自動スケーリング用のサマリーを保持します。
- **`Period`** は 9 つの固定期間（`1m`、`5m`、`15m`、`30m`、`1h`、`4h`、`1d`、`1w`、`1M`）を提供し、時刻はすべて UTC ミリ秒です。
- **`DataLoader`** は、リクエストチケットと世代番号で古い応答を拒否する非同期の履歴読み込みを行います。ビューが左端に近づくと過去のページを自動でリクエストし、読み込み中、失敗、再試行の状態を公開し、銘柄と期間の切り替えにも対応します。
- **`push_tick`** は、ホストがプッシュしたティックを形成中のバーに統合するか、新しいバーに繰り越します。ティックを期間のバケットに揃えるのは上流フィードの責任です。
- 市場データはすべてホストが提供します。ライブラリには市場データフィードは含まれていません。下の「既知の制限」を参照してください。

## チャート、インジケーター、描画

- メインチャートのスタイルは 6 種類：`CandleSolid`、`CandleStroke`、`CandleUpStroke`、`CandleDownStroke`、`Ohlc`、`Area`。`KLineChartView::set_chart_style` で実行時に切り替えられます。
- `ChartConfig::default()` は 4 ペインの分析レイアウト（メインチャート、出来高、MACD、RSI）を使用します。`ChartConfig::single_pane()` は 1 ペインに切り替えます。ペインでは、仕切りのドラッグ、凡例からのインジケーター出力の切り替え、インジケーターパラメーターダイアログを利用できます。
- `ChartConfig::show_last_price_line`（既定では無効）は、最新の終値に水平の破線を描き、右軸に対応する価格タグを表示します。`push_tick` と `set_data` の更新に追従し、価格が表示範囲外になると非表示になります。編集可能なオーバーレイではなく、表示用のプリミティブです。
- 組み込みインジケーターは 27 種類：`Ma`、`Ema`、`Vol`、`Macd`、`Boll`、`Kdj`、`Rsi`、`Sma`、`Bbi`、`Bias`、`Brar`、`Cci`、`Dmi`、`Cr`、`Psy`、`Dma`、`Trix`、`Obv`、`Vr`、`Wr`、`Mtm`、`Sar`、`Ao`、`Roc`、`Pvt`、`Emv`、`Avp`。出力プリミティブは折れ線、ヒストグラム、円です。
- 組み込みオーバーレイは 18 種類：`TrendLine`、`Ray`、`HorizontalLine`、`VerticalLine`、`Rect`、`Fibonacci`、`FibRetracement`、`HorizontalRay`、`HorizontalSegment`、`VerticalRay`、`VerticalSegment`、`StraightLine`、`PriceLine`、`ParallelChannel`、`ParallelStraightLine`、`Brush`、`SimpleAnnotation`、`SimpleTag`。
- オーバーレイはデータ座標のアンカーを使用し、作成、ヒットテスト、選択、オブジェクト全体のドラッグ、アンカーの編集、スナップ、ロック、表示/非表示、実行時のスタイル変更、設定可能なツールバーに対応します。`ParallelChannel` と `ParallelStraightLine` は 3 つのアンカーを順番に取ります。最初の 2 つで方向を決め、3 つ目で平行な線の位置を決めます。`style.fill = true` のとき、チャネルは半透明の帯で塗りつぶされ、メインプロットにクリップされます。`Brush` は 1〜1024 個のフリーハンドアンカーを 1 つのオブジェクトとして保持します。`SimpleAnnotation` と `SimpleTag` は単一アンカーのテキストツールで、最大 160 文字の単一行テキストを扱います。
- 省略可能で既定では無効なのは、選択オーバーレイのスタイルパネル（`ChartConfig::overlay_style_editor`）と、18 種類の描画ツールを 4 つのドロップダウングループにまとめるグループ化ツールバー（`ChartConfig::overlay_toolbar_groups`）です。既定ではフラットな固定ツールバーのままです。
- `klinegp::overlay_store` はオーバーレイをバージョン付きの JSON として保存・復元します。`serialize_overlays` / `deserialize_overlays` は `OVERLAY_FORMAT_VERSION`（1）を強制し、各オーバーレイを検証し、未知のバージョンと重複した id を拒否します。

## 軸、表示、ホスト統合

- 1 つのペインに、左右の配置、反転、固定範囲、軸ごとのインジケーター割り当て、独立した自動スケーリング、軸ごとの座標変換を備えた複数の独立 Y 軸を定義できます。
- 中国語/英語の UI テキストのローカライズ（`Locale`）、ダーク/ライトテーマ、`ThemeOverrides` による部分的なトークンの上書きとリセット、表示精度、桁区切り、タイムゾーンオフセットのオプション。
- 価格軸と時間軸の目盛り用に注入可能な `AxisTickFormatters` と、OHLC ツールチップの内容用の `TooltipFormatter`、さらに `AxisLayoutOptions` の実行時の軸サイズとペイン間隔オプション。
- **イベントマーカー（未リリース、0.2.0 目標）**：省略可能な読み取り専用のマーカー層が、ホストが所有する `ChartMarker` データをメインの価格ペインに描画します。`MarkerAnchor::Bar` はテキストの吹き出しを、そのバーの高値/安値に `MarkerSide::Above` または `MarkerSide::Below` の側でアンカーします。`MarkerAnchor::Point` は正確な時刻/価格の点にアンカーします。同じ側の吹き出しはホストの順序で決定的にレイアウトされ、空きがなくなった場合はそのフレームではスキップされます。
- ホストは `KLineChartView::replace_markers` で完全な一覧を渡し（`ChartMarker::validate` / `validate_markers` によるトランザクション検証、同一の一覧なら何も変更しません）、`clear_markers` で撤回し、`markers()` でホストの順序のまま読み戻します。`MarkerDetail` を持つマーカーにホバーすると概要カードが表示され、左クリックで完全な詳細カードが固定されます。カードの外をクリックするか Escape キーを押すと閉じます。マーカーカードが表示されている間は OHLC ツールチップが抑制され、カードを閉じると元の `TooltipFormatter` の動作に戻ります。マーカーは純粋な表示データであり、`Overlay`、描画ツールバー、`overlay_store` とは分離されています。売買、注文、戦略の意味は持ちません。新しい型とヘルパーは `klinegp::core` からエクスポートされ、`klinegp` ファサードのルートでも再エクスポートされます。
- `ChartEvent` と `ChartEventListener` は 7 種類の状態変化を扱います：表示範囲（`VisibleRangeChanged`）、クロスヘア（`CrosshairChanged`）、オーバーレイ一覧（`OverlaysChanged`）、現在の選択（`SelectionChanged`）、アクティブな描画ツール（`OverlayToolChanged`）、マーカー一覧（`MarkersChanged`）、マーカー操作（`MarkerInteractionChanged`）。従来の 5 種類は相対順を保ち、2 つのマーカーイベントはその順で `OverlayToolChanged` の後に追加されます。新しいリスナーの基準は現在の状態です（履歴は再生されません）。
- `HotkeyKey`、`HotkeyAction`、`HotkeyBinding`、`HotkeyBindings` は、フォーカスされたチャート内でのキーの上書き、組み込みキーの無効化、定義済みチャートアクションの実行に対応します。`ChartConfig.hotkeys` が既定値を提供し、`hotkeys()` と `set_hotkeys()` が実行時にバインディングを置き換えます。
- `KLineChartView::export_svg` は、ウィンドウのスクリーンショットに依存せず、解決済みのシーンを SVG 文字列としてエクスポートします。
- 基本的なアクセシビリティ：Tab キーによるフォーカス移動、キーボード操作、`accessibility_summary()` のテキスト。

## 大規模データとパフォーマンス

- 4 段階の LOD、Series の 64 バー単位のブロック要約、インジケーターの増分同期、正確な列集約により、100k〜1M 本のバーでの操作と全表示レンダリングに対応します。
- 計測方法、ワークロード、制限は[パフォーマンス](performance.md)に記載しています。本ページではベンチマーク表を繰り返しません。

## コンパイル時の Rust カスタムインジケーター

ホスト自身の Rust クレートでカスタムインジケーターを実装してコンパイルします。`IndicatorDefinition` は安定した id、表示名、パラメーターメタデータ、パラメーター化された `build` ファクトリーを提供します。`Indicator` / `IndicatorState` は出力メタデータ、ウォームアップ長、増分 `step`、固定サイズの `snapshot` を提供します。`Indicator::recompute_all` には既定実装があり、空の状態から同じステートマシンを再生します。独立した数学的リファレンスが必要な場合にのみ上書きしてください。

`IndicatorDefinition` / `IndicatorRegistry` は `KLineChartView` ごとに定義を登録します。`register_indicator` の後、`create_registered_indicator` または `create_registered_indicator_on_axis` でインスタンスを作成します。凡例の出力切り替え、パラメーターダイアログ、Y 軸への割り当てを再利用します。

```rust
let id = chart.update(cx, |view, cx| {
    view.register_indicator(Arc::new(HighLowChannelDef))
        .expect("valid custom definition");
    view.create_registered_indicator(
        PaneId(0),
        CustomIndicatorKey::new("example.high-low-channel", [20.0]),
        cx,
    )
    .expect("registered key")
});
```

`IndicatorParamSpec::integer` / `decimal` は数値パラメーターを記述します：コンパイル時の `&'static str` ラベル、既定値、両端を含む範囲、整数制約です。登録時はまず既定値でビルドし、出力メタデータを検証します。次に作成または更新時に実際のパラメーターを検証します。`set_registered_indicator_params` はダイアログを使わない更新の入口です。成功時はペイン、軸の割り当て、既存の出力表示状態を維持し、失敗時は古いインスタンスを変更しません。登録は現在の `KLineChartView` にのみ影響します。完全なサンプルは [`crates/klinegp-gpui/examples/custom_indicator.rs`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs) にあります。

初版の制限：数値パラメーターのみ、既存の `OutputSpec` の Line/Histogram/Circle の描画と色の意味論、現在のチャート系列のみ（銘柄や期間をまたぐ処理なし）。スクリプト/DSL/Python、動的ライブラリ、ホットリロード、任意の新しいプリミティブ、永続化やサードパーティのシリアル化プロトコルには対応しません。

## 既知の制限

- **タイムゾーン：** 固定の UTC オフセットのみ対応し、IANA タイムゾーンや夏時間には対応しません。
- **データ：** 実際の市場データソースやリアルタイム購読のライフサイクルはありません。ホストがこれらを統合し、ローダー API とティックプッシュ API を自身で呼び出す必要があります。
- **拡張性：** カスタムインジケーターはコンパイル時のみです。スクリプト/DSL/Python、動的ライブラリ、ホットリロード、カスタムグラフィック、銘柄や期間をまたぐ処理、サードパーティのシリアル化プロトコルはありません。カスタムのオーバーレイ/グラフィック登録には対応していません。ホットキーは定義済みアクションのみをマッピングし、任意のコールバック登録やグローバルホットキーには対応しません。省略可能なグループ化ツールバーは、カスタムのグループ化、並べ替え、検索を追加しません。
- **エクスポート：** ライブラリは `export_svg` によるシーンレベルの SVG 文字列のエクスポートのみを提供します。PNG/JPEG/BMP のビットマップエクスポート、クリップボードへのコピー、デバイススケール係数の制御はありません。Web プレビューの PNG ボタンはホストのキャンバスをスナップショットしますが、これはプレビューホストの挙動であり、ライブラリ API ではありません。
- **イベント：** `ChartEventListener` は 7 種類の状態イベント（従来の 5 種類に `MarkersChanged` と `MarkerInteractionChanged` を追加）を扱います。より細かいインタラクション、テーマ、インジケーターのイベントドメインはなく、優先度、条件フィルター、非同期キューもありません。リスナーは登録順に同期的にブロードキャストします。
- **イベントマーカー（未リリース、0.2.0 目標）：** 初版は読み取り専用で、メインの価格ペインにのみ描画します。マーカーの作成、編集、ドラッグ、削除、アイコンや画像、カスタム形状、任意の RGB、リッチテキスト、インジケーターペイン上のマーカー、マーカー単位のキーボードナビゲーション、Tab フォーカス、アクセシビリティセマンティクス、アニメーション、プログラムによる開閉や選択、`overlay_store` への永続化には対応しません。吹き出しは他の吹き出しだけを避けます（ローソク足、インジケーター線、軸、凡例に重なることがあります）。高密度のマーカーはプロットの端でスキップされることがあります。カードのテキストは推定幅に基づいて折り返しや切り詰めを行い、スクロールには対応しません。`Series` の変更後、ホストは時間の意味に従ってマーカーを再提供する必要があります。古いアンカーはそのフレームではスキップされ、古いホバー状態やアクティブ状態はホストの一覧を変更せずにクリアされます。
- **オーバーレイ編集の制限：** スタイルパネルはテーマ色、実線/破線、プリセット線幅、塗りつぶし、パーセントラベル、リセットを提供します。任意の RGB/不透明度や任意の線幅、複数選択、スタイルのコピー、アンドゥスタックはありません。テキストツールは固定 12px の単一行プレーンテキスト（最大 160 文字）で、キャンバス内エディター、IME 変換、フォントやサイズの制御、リッチテキスト、回転はありません。`Brush` は最大 1024 個のアンカーを保持し、ポイントごとのハンドル、筆圧、消しゴム、アンドゥスタックはありません。
