---
title: はじめに
description: KLineGP をインストールし、固定された Rust と GPUI のバージョンに合わせて、最初のウィンドウまたは端末チャートを表示し、サンプルを確認します。
---

# はじめに

KLineGP は GPUI とターミナル TUI の描画に対応した高性能な Rust ネイティブ金融チャートエンジンです。アプリケーションに組み込んで使うライブラリであり、ウィンドウまたは端末、データ、レイアウトはホストが担当し、KLineGP がチャートビュー、インジケーター、描画ツール、シーン構築を提供します。

ワークスペースには 6 つのクレートがあります：

- `klinegp` — 統合ファサード。コア層と GPUI 層を再エクスポートし、バージョン付きのオーバーレイ JSON 永続化を提供します。
- `klinegp-core` — 純粋な計算カーネル。データ、座標、インジケーター、描画ツール、シーン構築を担います。GPUI に依存せず、データ、インジケーター、シーンに関する処理だけでも単独で利用できます。
- `klinegp-agg` — 独立したティックから OHLCV への集約クレート。`TradeTick` 入力、複数期間の `Period` バケット、オプションのタイムゾーン/DST 暦境界、シードされた履歴を扱います。`klinegp-core` にのみ依存し、GPUI、TUI、ネットワークの依存関係はありません。詳細は[ティック集約](aggregation.md)を参照してください。
- `klinegp-gpui` — GPUI 0.3 アダプター。オフスクリーン準備、描画、テキストキャッシュ、入力アダプテーションを担当します。
- `klinegp-tui` — 共有 core シーンを端末向けにラスタライズする ratatui レンダラー。truecolor/256/16/mono パレットと点字サブセル幾何に対応し、オプションの `app` feature でプラットフォーム非依存の端末状態、キーボード操作、合成 Tick 再生をネイティブ CLI とブラウザデモに共有します。
- `klinegp-cli` — `klinegp` バイナリとしてインストールされるネイティブ端末ループ。CSV／合成データと `--once` / `--ansi` スナップショットに対応します。

## 要件

- **Rust 1.101.0** — リポジトリは [`rust-toolchain.toml`](https://github.com/pengwow/KLineGP/blob/main/rust-toolchain.toml) でツールチェーンを固定し、edition 2024 を使用し、rustfmt と clippy を含みます。
- **GPUI は正確に 0.3.0** — チャートライブラリに直接依存するホストは、`klinegp-gpui` と同じ `gpui 0.3.0` を使用する必要があります。`gpui = "=0.3.0"` で固定してください。
- **デスクトップセッション** — 実ウィンドウのサンプルには、利用可能なデスクトップセッションが必要です。

## インストール

KLineGP は Apache-2.0 ライセンスで [crates.io](https://crates.io/crates/klinegp) に公開されています。ホストの `Cargo.toml` にファサードと対応する GPUI の依存関係を追加します：

```toml
[dependencies]
klinegp = "0.10.0"
gpui = "=0.3.0"
```

GPUI を使わずにデータ、インジケーター、シーン構築のみを使う場合は、`klinegp-core` だけに依存します：

```toml
[dependencies]
klinegp-core = "0.10.0"
```

レンダラーから独立したティックから OHLCV への集約が必要な場合は、`klinegp-agg = "0.10.0"` に依存します。暦バケットを IANA ゾーンと DST 規則に従わせる場合は、`iana-timezone` feature を有効にしてください。詳細は[ティック集約](aggregation.md)を参照してください。

API リファレンス：[docs.rs/klinegp](https://docs.rs/klinegp)、[docs.rs/klinegp-core](https://docs.rs/klinegp-core)、[docs.rs/klinegp-agg](https://docs.rs/klinegp-agg)。バージョン履歴：[CHANGELOG.md](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md)。

## 最初のウィンドウ

最小構成のホストは、いくつかの有効な `Bar` から `Series` を構築し、`gpui_platform::application()` の中でチャートを作成して、`Render` を実装するホストエンティティにマウントします。`Bar` のタイムスタンプは UTC ミリ秒で厳密に増加する必要があり、各 bar は `high >= max(open, close)`、`low <= min(open, close)`、`volume >= 0` を満たす必要があります：

```rust
use gpui::{
    Bounds, Context, Entity, Render, Window, WindowBounds, WindowOptions, div, prelude::*, px, size,
};
use klinegp_core::{Bar, Period, Series, Theme};
use klinegp_gpui::{ChartConfig, KLineChartView};

struct ChartHost {
    chart: Entity<KLineChartView>,
}

impl Render for ChartHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.chart.clone())
    }
}

fn main() {
    // ts in UTC milliseconds, strictly increasing; high >= max(open, close), low <= min(open, close), volume >= 0.
    let bars = [
        Bar { ts: 1_704_067_200_000, open: 100.0, high: 101.2, low: 99.4, close: 100.8, volume: 1_200.0 },
        Bar { ts: 1_704_067_260_000, open: 100.8, high: 102.0, low: 100.1, close: 101.5, volume: 980.0 },
        Bar { ts: 1_704_067_320_000, open: 101.5, high: 101.9, low: 100.6, close: 101.0, volume: 1_450.0 },
    ];
    let series = Series::from_closed("DEMO", Period::Min1, bars).expect("valid bars");

    gpui_platform::application().run(move |cx| {
        let bounds = Bounds::centered(None, size(px(960.0), px(600.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |_window, cx| {
                // Hand the series and single-pane config to the view and mount it in the Render host.
                let chart = cx.new(|cx| {
                    KLineChartView::new(series, ChartConfig::single_pane(), Theme::dark(), cx)
                });
                cx.new(|_cx| ChartHost { chart })
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
```

実際のネイティブウィンドウには、同じバージョンで、サンプルと同じ features を持つ `gpui_platform` も必要です：`gpui_platform = { version = "=0.3.0", default-features = false, features = ["font-kit", "wayland", "runtime_shaders", "x11", "multithreaded"] }`。`klinegp-gpui` のサンプルは `klinegp_core` と `klinegp_gpui` からインポートします。`klinegp` ファサードに依存するホストは同じ型を `klinegp` からインポートします。タイトルバー、合成データ、CLI モードを含む完全な実ウィンドウのエントリーポイントは [`basic_candles`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs) を参照し、`cargo run --release -p klinegp-gpui --example basic_candles` で実行します。

## ビルドとテスト

リポジトリのルートで次を実行します：

```sh
# Compile checks and full tests
cargo check --workspace
cargo test --workspace --all-targets

# Full test suite with GPUI test support
cargo test -p klinegp-gpui --features gpui-test-support --tests

# Run a real-window example
cargo run --release -p klinegp-gpui --example basic_candles
```

## サンプル

実行可能なサンプルは `crates/klinegp-gpui/examples/` 以下にあります。`cargo run --release -p klinegp-gpui --example <name>` で実行でき、前の節では `basic_candles` を実行しています。

| サンプル | 用途 | 実行コマンド |
| --- | --- | --- |
| [`basic_candles`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs) | 実ウィンドウのエントリーポイント。`--crosshair-demo`、`--p6-demo --showcase`、`--zoom-check`、`--frame-bench` などのモードも提供します。 | `cargo run --release -p klinegp-gpui --example basic_candles` |
| [`loader_demo`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/loader_demo.rs) | 非同期の履歴読み込み、自動ページング、失敗時の再試行。 | `cargo run --release -p klinegp-gpui --example loader_demo` |
| [`realtime_feed`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/realtime_feed.rs) | リアルタイム tick のプッシュ。 | `cargo run --release -p klinegp-gpui --example realtime_feed` |
| [`p6_overlay_demo`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p6_overlay_demo.rs) | オーバーレイの描画と編集。 | `cargo run --release -p klinegp-gpui --example p6_overlay_demo` |
| [`custom_indicator`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs) | 最小構成のコンパイル時 Rust カスタムインジケーター。 | `cargo run --release -p klinegp-gpui --example custom_indicator` |
| [`p0_spike`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p0_spike.rs) | 初期プロトタイプと検証。 | `cargo run --release -p klinegp-gpui --example p0_spike` |
| [`p7_bench`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p7_bench.rs) | オフラインの純 core シーン構築ベンチマーク。 | `cargo run --release -p klinegp-gpui --example p7_bench` |
| [`p8_scale_bench`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p8_scale_bench.rs) | 100k 規模のワークロード例。 | `cargo run --release -p klinegp-gpui --example p8_scale_bench` |
| [`p10_fullview_bench`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p10_fullview_bench.rs) | 1M フルビューのベンチマーク。 | `cargo run --release -p klinegp-gpui --example p10_fullview_bench` |
| [`p17b_workloads`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p17b_workloads.rs) | 補助ワークロードスクリプトに対応するサンプル。 | `cargo run --release -p klinegp-gpui --example p17b_workloads` |

## 次のステップ

- [組み込み](embedding.md) — GPUI ホストに `KLineChartView` をマウントし、レイアウトを選び、データを注入して、イベントとオーバーレイ永続化を接続します。
- [データ連携](data-integration.md) — `Series`、`DataLoader`、`Tick` でチャートにデータを供給し、tick をプッシュし、銘柄や期間を切り替えます。
- [カスタムインジケーター](custom-indicators.md) — コンパイル時 Rust カスタムインジケーターを実装、登録、設定します。
- [機能](capabilities.md) — データ読み込み、チャートスタイル、インジケーター、オーバーレイ、軸、イベント、現在の制限。
- [Web デモ](web-demo.md) — ブラウザープレビューとローカルでの実行方法。
- <a href="../../preview-web/" target="_blank" rel="noopener">完全版 Web デモ</a> — GPUI ヘッダーと独自のコントロールを備えた完全なプレビュー。
