---
title: 組み込み
description: GPUI ホストに KLineChartView をマウントし、ペインとテーマを設定してデータを注入し、イベントの購読とオーバーレイの永続化を行う方法と、各トピックガイドへのリンク。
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

同じ設定で、チャートスタイル、初期インジケーター、任意のオーバーレイツールバーとスタイルパネル、表示フォーマット、ロケール、フォーマッター、テーマオーバーライド、ホットキーも制御します。すべてのフィールドと既定値は[設定とレイアウト](api-config.md)に、実行時メソッドは[View API リファレンス](api-view.md)にあります。

## データ

市場データはすべてホストが提供します。空のデータから始めるには、空の `Series` を作成して `KLineChartView::new` に渡し、バーの読み込みが完了したら `set_data` で注入します。

履歴を段階的に読み込む場合、`DataLoader` はリクエストチケットと世代番号を備えた非同期読み込み、左端に近づいたときの過去ページの自動リクエスト、読み込み中・失敗・再試行の状態を提供します。`push_tick` はホストがプッシュしたティックを形成中のバーに統合するか、新しいバーに繰り越します。KLineGP には市場データフィードやネットワーククライアントは含まれていません。ホストが独自のフィードを統合し、ローダー、ティックプッシュ、完全なバーのプッシュ API を呼び出します。`DataLoader::subscribe` を実装すれば、ビューがリアルタイム購読セッションを自動的に管理します。ローダー、ティック、バープッシュ、ページングの API は[データ連携](data-integration.md)で扱います。

## テーマとロケール

`Theme` 引数はチャートのパレットを選択します：`Theme::dark()` または `Theme::light()`。`Locale` はチャート自身の UI 文字列を選択します：簡体字中国語なら `Locale::ZhCn`、英語なら `Locale::EnUs` です。どちらもチャートに属し、ホストが管理します。たとえば実行時に `set_theme` や `set_locale` を呼び出します。

`ThemeOverrides`、`DisplayOptions`、`ChartStyle`、各種フォーマッターは[テーマと外観](theming.md)と[軸とフォーマット](axes-and-formatting.md)で説明しています。

## インジケーターとオーバーレイ

インジケーターには専用のガイドがあります：[インジケーター](indicators.md)は 27 種類の組み込みインジケーター、凡例の出力切り替え、パラメーターダイアログ、Y 軸への割り当てを扱い、[カスタムインジケーター](custom-indicators.md)はコンパイル時の Rust インジケーターを扱います。オーバーレイ、描画ツールバー、スタイルパネル、`overlay_store` は[描画とオーバーレイ](overlays.md)で扱います。

## チャートイベントとマーカー

`ChartEvent` には 16 個のバリアントがあります：`ChartEventListener` は 10 個の状態バッチイベント（`HistoryChanged` を含む）とジェスチャー/アクションイベントに加え、単独の `CustomHotkey` と 2 つのホストモーダルテキスト編集イベントを配信し、登録順の同期ブロードキャスト、購読 ID による解除、新しいリスナーの基準を現在の状態に設定する動作に対応します。バリアント一覧、ペイロード、ディスパッチ順序は[イベント](events.md)にあります。

0.2.0 以降、ビューは読み取り専用のイベントマーカー層も受け付けます。0.8.0 からは `ChartMarker.pane` が実効レイアウト内の任意のペイン（既定はメインの価格ペイン `PaneId(0)`）を対象とし、`Bubble`/`Dot`/`Flag` 形状と `OverlayColor` の色を使用します。`KLineChartView::replace_markers` で `ChartMarker` の完全な一覧を渡し、`clear_markers` でクリアし、`markers()` で読み戻します。`marker_layout_stats()` はフレームごとのスキップ数を報告します。マーカーは表示専用で、`Overlay`、描画ツールバー、`overlay_store` とは分離されています。データモデル、レイアウト、`marker_store` 永続化、インタラクションの規則は[イベントマーカー](markers.md)にあります。

## オーバーレイの永続化

`klinegp::overlay_store` はオーバーレイの一覧をバージョン付きの JSON に変換します。`serialize_overlays` は検証を行い、現在の `OVERLAY_FORMAT_VERSION`（`2`）を書き出します。`deserialize_overlays` はバージョン `1` と `2`（`1..=2`）を受理し、それ以外のバージョン、無効なオーバーレイ、重複した id を拒否します。JSON 形式は[描画とオーバーレイ](overlays.md)で説明しています。

## 次のステップ

- [機能](capabilities.md) — 機能マップと全体的な制限。
- [Web デモ](web-demo.md) — ブラウザープレビューとローカルビルド。
- [Web プレビューガイド](https://github.com/pengwow/KLineGP/blob/main/demo/preview-web/README.md) と [デスクトッププレビューガイド](https://github.com/pengwow/KLineGP/blob/main/demo/preview-desktop/README.md) — リポジトリ内の 2 つのプレビューとそのコントロール。
