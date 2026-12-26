---
title: 組み込み
description: GPUI ホストに KLineChartView をマウントし、ペインとテーマを設定し、データを注入して、チャートイベントの監視とオーバーレイの永続化を行います。
---

# 組み込み

KLineGP は、ウィンドウを所有するアプリケーション内の GPUI エンティティとして組み込まれます。ホストは `Entity<KLineChartView>` を作成して自身の状態に保持し、`Render` からレイアウトにマウントします。KLineGP は与えられた境界内にチャートを描画します。

## 最小構成のホスト

ホストがウィンドウと `Entity` を作成し、`Render` 内でチャートエンティティをレイアウトにマウントします。最小のマウント例：

```rust
use gpui::{Context, Entity, Render, Window, div, prelude::*};
use klinegp::{ChartConfig, KLineChartView, Series, Theme};

struct ChartHost {
    chart: Entity<KLineChartView>,
}

impl ChartHost {
    fn new(series: Series, cx: &mut Context<Self>) -> Self {
        let chart = cx.new(|cx| {
            KLineChartView::new(
                series,
                ChartConfig::single_pane(),
                Theme::dark(),
                cx,
            )
        });
        Self { chart }
    }
}

impl Render for ChartHost {
    fn render(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div().size_full().child(self.chart.clone())
    }
}
```

この例はエンティティをマウントするだけです。実際のアプリケーションでは、`gpui_platform::application()` 内でプラットフォームのウィンドウとアプリケーションを作成し、レイアウトにホストを配置する必要があります。実際に動作するウィンドウの例は [`basic_candles` サンプル](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs)を参照してください。

## 設定

`ChartConfig::default()` は 4 ペインの分析レイアウト（メインチャート、出来高、MACD、RSI）を構築します。`ChartConfig::single_pane()` は他の既定値を維持しつつ、インジケーターを割り当てない単一のメインペインを使用します。

同じ設定で、チャートスタイル、初期インジケーター、任意のオーバーレイツールバーと選択オーバーレイのスタイルパネル、表示フォーマット、ロケール、ティックとツールチップのフォーマッター、テーマオーバーライド、ホットキーも制御します。多くのフィールドはビューの実行時メソッドからも変更できます。

## データ

市場データはすべてホストが提供します。空のデータから始めるには、空の `Series` を作成して `KLineChartView::new` に渡し、バーの読み込みが完了したら `set_data` で注入します。

`Series` は確定済みのバー、形成中のバー、省略可能な売買代金列、自動スケーリング用のサマリーに対応します。`Period` は固定の期間を提供し、時刻はすべて UTC ミリ秒です。

履歴を段階的に読み込む場合、`DataLoader` は非同期読み込みを提供します。リクエストチケットと世代番号で古い応答を拒否し、左端に近づくと自動で過去のページをリクエストし、読み込み中・失敗・再試行の状態を公開し、銘柄と期間の切り替えにも対応します。`push_tick` はホストがプッシュしたティックを形成中のバーに統合するか、新しいバーに繰り越します。ティックを期間のバケットに揃えるのは上流フィードの責任です。KLineGP には市場データフィードや購読ライフサイクルは含まれていません。ホストが独自のものを統合し、ローダー API とティックプッシュ API を呼び出します。

## テーマとロケール

`Theme` 引数はチャートのパレットを選択します：`Theme::dark()` または `Theme::light()`。`Locale` はチャート自身の UI 文字列を選択します：簡体字中国語なら `Locale::ZhCn`、英語なら `Locale::EnUs` です。どちらもチャートに属し、ホストが管理します。たとえば実行時に `set_theme` や `set_locale` を呼び出します。`ThemeOverrides` は部分的なトークンの上書きとリセットを行い、`DisplayOptions` は表示精度、桁区切り、タイムゾーンオフセットを扱います。

## チャートイベント

`ChartEvent` と `ChartEventListener` は 7 種類の状態変化を扱います：表示範囲（`VisibleRangeChanged`）、クロスヘア（`CrosshairChanged`）、オーバーレイ一覧（`OverlaysChanged`）、現在の選択（`SelectionChanged`）、アクティブな描画ツール（`OverlayToolChanged`）、マーカー一覧（`MarkersChanged`）、マーカー操作（`MarkerInteractionChanged`）。従来の 5 種類は相対順を保ち、2 つのマーカーイベントは `OverlayToolChanged` の後に追加されます。新しいリスナーの基準は現在の状態です（履歴は再生されません）。リスナーは共有された複数コールバックの登録順の同期ブロードキャスト、購読 ID による解除、クリアに対応します。ビューは基準状態の意味論を持つ動的購読 API を公開しています。

`main` 上にあり、次の 0.2.0 リリース（未リリース）向けのビューは、メインの価格ペイン上に読み取り専用のイベントマーカー層も受け付けます。`ChartMarker` の完全な一覧を `KLineChartView::replace_markers` で渡し（`ChartMarker::validate` / `validate_markers` によるトランザクション検証、同一の一覧なら何も変更しません）、`clear_markers` で撤回し、`markers()` でホストの順序のまま読み取ります。マーカーは `MarkerAnchor::Bar` または `MarkerAnchor::Point` と `MarkerSide::Above` / `MarkerSide::Below` を使用します。任意の `MarkerDetail` を付けると、ホバー時の概要とクリックで固定される詳細カードを追加できます。マーカーカードを開いている間は、カードを閉じるまで OHLC ツールチップが抑制されます。マーカーは表示専用で、`Overlay`、描画ツールバー、`overlay_store` とは分離されています。完全な挙動と制限は[機能](capabilities.md)を参照してください。

## オーバーレイの永続化

`klinegp::overlay_store` はオーバーレイの一覧をバージョン付きの JSON に変換します。`serialize_overlays` は検証を行い、現在の `OVERLAY_FORMAT_VERSION`（1）を書き出します。`deserialize_overlays` は未知のバージョン、無効なオーバーレイ、重複した id を拒否します。オーバーレイはドキュメント内にデータ座標のアンカーとスタイルを保持します。

## 次のステップ

- [機能](capabilities.md) — 完全な機能一覧と既知の制限。
- [Web デモ](web-demo.md) — ブラウザープレビューとローカルビルド。
- [Web プレビューガイド](https://github.com/pengwow/KLineGP/blob/main/demo/preview-web/README.md) と [デスクトッププレビューガイド](https://github.com/pengwow/KLineGP/blob/main/demo/preview-desktop/README.md) — リポジトリ内の 2 つのプレビューとそのコントロール。
