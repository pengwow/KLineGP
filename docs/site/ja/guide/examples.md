---
title: サンプルとレシピ
description: 実行可能なサンプル一覧と、データ読み込み、Overlay、カスタムインジケーター、イベント、テーマ、SVG エクスポート向けのコピー可能なレシピを説明します。
---

# サンプルとレシピ

このページはリポジトリ内の実行可能なサンプルを索引化し、一般的なホストタスク向けの短くコピー可能なレシピをまとめます。サンプルは `crates/klinegp-gpui/examples/` にあり、通常は `cargo run --release -p klinegp-gpui --example <name>` で起動します（開発時のデバッグでは `--release` を外します）。すべて決定論的な合成データのみで動作し、市場フィードに接続したり取引端末を実装したりするものはありません。

## サンプル一覧

| サンプル | 示す内容 | 主なフラグと注記 |
|---|---|---|
| `basic_candles` | 100,000 本の合成 1 分足を備えた実ウィンドウの入口。 | `--crosshair-demo`、`--p6-demo --showcase`、`--zoom-check`、`--frame-bench`（P8 実ウィンドウフレームゲート）などのモードに対応。 |
| `loader_demo` | 非同期 `DataLoader` の履歴読み込み、自動ページング、失敗後の再試行。 | `--delay-ms`、`--run-secs`、`--auto-retry`。 |
| `realtime_feed` | 合成データの 100 tick/s のリアルタイムティック配信。 | `--duration-secs`、`--ticks-per-sec`。 |
| `p6_overlay_demo` | Overlay の描画と編集。 | `basic_candles --p6-demo --showcase` が組み合わせのショーケースです。 |
| `custom_indicator` | 最小のコンパイル時カスタムインジケーター（`HighLowChannelDef` / `CHANNEL`、既定ウィンドウ 20、範囲 2–240）。 | `cargo run -p klinegp-gpui --example custom_indicator`。 |
| `p0_spike` | 100,000 本の合成ローソク足向けの自己完結した初期 GPUI プローブ。公開ライブラリ API を呼ばず、本番コードではありません。 | `--autodrive`、`--probes`。 |
| `p7_bench` | オフラインの純粋コアシーン構築ベンチマーク（P7）。 | `--json`、`--write-baseline`、`--baseline`。 |
| `p8_scale_bench` | 1M bar のヘッドレスシーンストレスプローブ（CI ゲートには組み込まれていません）。 | `--json`、`--write-baseline`、オプションの `--baseline`。 |
| `p10_fullview_bench` | 1M フルビューのフレームワーク負荷ベンチマーク（P10）。 | `--present-probe` は `p17-present-probe` feature が必要です。 |
| `p17b_workloads` | 補助的な実ウィンドウワークロード：ズーム、リアルタイム、ワイド。 | `--workload` に `zoom`、`realtime`、`wide` を指定。 |
| `realtime_subscription` | 実ウィンドウで `set_loader` + `load_latest` 後の `DataLoader::subscribe` 自動購読、`RealtimeUpdate::Bar` のプッシュ、`stop_realtime` 呼び出し、`subscribe_chart_events` で `RealtimeStatusChanged` 遷移を出力する様子を示します。 | `--run-secs`、`--interval-ms`。数秒後に自動終了します。 |
| `showcase_0_3` | 0.3 のホスト機能を実ウィンドウで総覧：カスタム `Period`（`PeriodSpec`/`PeriodUnit`）、tick 購読と `restart_realtime`/`stop_realtime`、`SymbolMeta` と `set_symbol_meta`、`create_overlay`/`remove_overlay`、`create_indicator_pane` とペインの高さ・最大化・削除、zoom/scroll スイッチ、`push_bar`、そして `RealtimeStatusChanged`・`PanesChanged`・`ViewportAction`・`CandleBarClicked`・`PaneDividerDragged` のイベント集計。 | 約 5 秒後に自動終了し、`[showcase-0.3]` ログを出力します。ネットワークには接続しません。 |
| `custom_extensions_0_4` | 1 つの `IndicatorCatalog` を共有する 2 つの `KLineChartView`：出力ごとのスタイル、`Step`/`Band` 描画、インジケータースナップショット、カスタムホットキーイベント、Overlay の一括フィルタリング、大きな数値のフォーマット。 | `cargo run -p klinegp-gpui --example custom_extensions_0_4`；組み込みの合成データを使用；`b` / `Ctrl+C` を押す前にチャートをクリックしてフォーカスします。 |

P8 回帰ゲートは実ウィンドウの `basic_candles --frame-bench` ワークロードを実行します。`p8_scale_bench` は別個の 1M bar ヘッドレスシーンストレスプローブであり、CI ゲートには組み込まれていません。

## レシピ

以下のスニペットはホスト側のスケッチです：`view` は GPUI エンティティ内で `ChartConfig` を使って作成した `KLineChartView`、`cx` はそのコンテキスト、`loaded_series` と `tick` は例示用の変数です。シグネチャはクレートのソースと一致します。完全なデータの意味論は[データ連携](data-integration.md)にあります。

### 1. 空シリーズでの起動、データ投入、ティック

```rust
let series = Series::new("DEMO", Period::Min1);
// Create the view from an empty Series; replace it when data arrives.
view.set_data(loaded_series, cx);
// Realtime tick: a valid update only marks the view dirty and never calls cx.notify();
// the host triggers the redraw after applying the tick.
let outcome = view.push_tick(tick)?;
cx.notify();
```

`Series::new("DEMO", Period::Min1)` は空のシリーズを作成し、`set_data` は読み込み済みシリーズを差し替え、`tick` は `Tick` 値です。`push_tick` は `Result<TickOutcome, SeriesError>` を返し、有効な更新はビューをダーティとしてマークするだけなので、ホストは tick を適用した後に `cx.notify()` を呼びます。

### 2. Overlay の保存と復元

```rust
let json = serialize_overlays(view.overlays()).expect("valid overlays");
let restored = deserialize_overlays(&json).expect("v2 envelope");
view.replace_overlays(restored, cx).expect("valid overlays");
```

`serialize_overlays` と `deserialize_overlays` は `overlay_store` ファサード（`klinegp` クレートが再エクスポート）に由来し、リストを `OVERLAY_FORMAT_VERSION = 2` を持つバージョン付きドキュメントに包みます。`serialize_overlays` は v2 を書き出し、`deserialize_overlays` はバージョン `1` と `2`（`1..=2`）を受理して、v1 データは次回保存時に v2 へ自動アップグレードします。`replace_overlays` は置き換える前にリスト全体を検証するため、不正なエンベロープや Overlay は現在のチャート状態を変更しません。

### 3. カスタムインジケーターの登録と作成

```rust
view.register_indicator(Arc::new(HighLowChannelDef))
    .expect("valid custom indicator definition");
let id = view
    .create_registered_indicator(
        PaneId(0),
        CustomIndicatorKey::new("example.high-low-channel", [20.0]),
        cx,
    )
    .expect("registered indicator");
```

`register_indicator` は定義をこのビューのレジストリに保存し、重複 id や不正なメタデータを拒否します。`create_registered_indicator` は指定したペインにインスタンスを構築し、その `IndicatorId` を返します。`HighLowChannelDef` の実装は[カスタムインジケーター](custom-indicators.md)と `examples/custom_indicator.rs` にあります。

### 4. チャートイベントの購読

```rust
let subscription = view.subscribe_chart_events(|event| {
    if let ChartEvent::VisibleRangeChanged { bar_count, .. } = event {
        println!("bars: {bar_count}");
    }
});
view.unsubscribe_chart_events(subscription);
```

`subscribe_chart_events` はコールバックを追加し、`unsubscribe_chart_events` が受け入れられる `ChartEventSubscriptionId` を返します。コールバックは同期的に実行され、ビューを変更してはいけません。すべてのイベントバリアントと順序は[イベント](events.md)を参照してください。

### 5. テーマ上書きとフォーマッター

```rust
let overrides = ThemeOverrides {
    up: Some(Color { r: 0xF8, g: 0x51, b: 0x49, a: 0xFF }),
    ..ThemeOverrides::new()
};
view.set_theme_overrides(overrides, cx);
```

`ThemeOverrides` は変更したいトークンのみを運びます。`..ThemeOverrides::new()` は他のすべてのトークンを基本テーマのままにします。`set_theme_overrides` は同じ値のときに `false` を返します。`set_tick_formatters` と `set_tooltip_formatter` は `AxisTickFormatters` と `TooltipFormatter` を受け付けます。[軸とフォーマット](axes-and-formatting.md)と[テーマと外観](theming.md)を参照してください。

### 6. SVG のエクスポート、スタイルとテーマの切り替え

```rust
let svg = view
    .export_svg(&SvgExportOptions::default())
    .expect("rendered scene");
std::fs::write("chart.svg", svg).expect("write svg");
view.set_chart_style(ChartStyle::CandleStroke, cx);
view.toggle_theme(cx);
```

`export_svg` は直近に描画されたシーンを単体の SVG 文字列に変換し、初回描画前は `SvgExportError::NotRendered` を返します。`set_chart_style` はメインチャートの形状を切り替え、`toggle_theme` はダークとライトの基本テーマを反転します。どちらもエンティティを再構築せず、データを破棄しません。

## 制限

- サンプルは決定論的な合成データのみを使用し、リアルタイムの市場フィードや取引端末ではありません。
- ベンチマークサンプルはリポジトリローカルの回帰ゲートのためのもので、ライブラリ間の横断比較ではありません。
- 実ウィンドウサンプルと P8/P10 ゲートのみが利用可能なデスクトップセッション（および固定マシンのベースライン）を必要とします。`p7_bench` と `p8_scale_bench` はヘッドレスで、デスクトップセッションを必要としません。

## 関連リンク

- [はじめに](getting-started.md) — クレートをインストールし、最初のウィンドウを開きます。
- [データ連携](data-integration.md) — `Series`、`DataLoader`、`Tick` の完全な意味論。
- [カスタムインジケーター](custom-indicators.md) — `HighLowChannelDef` の完全な定義。
- [描画とオーバーレイ](overlays.md) — Overlay の作成、編集、永続化。
- [テーマと外観](theming.md) — テーマトークンと上書き。
- [イベント](events.md) — イベント購読とバリアント。
- [View API リファレンス](api-view.md) — メソッド一覧と戻り値の型。
