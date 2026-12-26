---
title: はじめに
description: KLineGP 0.1.0 をインストールし、固定された Rust と GPUI のバージョンに合わせて、最初のサンプルを実行します。
---

# はじめに

KLineGP は、GPUI で構築するデスクトップアプリケーション向けの Rust ネイティブ K 線チャートエンジンです。アプリケーションに組み込んで使うライブラリであり、ウィンドウ、データ、レイアウトはホストが担当し、KLineGP がチャートビュー、インジケーター、描画ツール、シーン構築を提供します。

ワークスペースには 3 つのクレートがあります：

- `klinegp` — 統合ファサード。コア層と GPUI 層を再エクスポートし、バージョン付きのオーバーレイ JSON 永続化を提供します。
- `klinegp-core` — 純粋な計算カーネル。データ、座標、インジケーター、描画ツール、シーン構築を担います。GPUI に依存せず、データ、インジケーター、シーンに関する処理だけでも単独で利用できます。
- `klinegp-gpui` — GPUI 0.3 アダプター。オフスクリーン準備、描画、テキストキャッシュ、入力アダプテーションを担当します。

## 要件

- **Rust 1.100.0** — リポジトリは [`rust-toolchain.toml`](https://github.com/pengwow/KLineGP/blob/main/rust-toolchain.toml) でツールチェーンを固定し、edition 2024 を使用し、rustfmt と clippy を含みます。
- **GPUI は正確に 0.3.0** — チャートライブラリに直接依存するホストは、`klinegp-gpui` と同じ `gpui 0.3.0` を使用する必要があります。`gpui = "=0.3.0"` で固定してください。
- **デスクトップセッション** — 実ウィンドウのサンプルには、利用可能なデスクトップセッションが必要です。

## インストール

KLineGP `0.1.0` は Apache-2.0 ライセンスで [crates.io](https://crates.io/crates/klinegp) に公開されています。ホストの `Cargo.toml` にファサードと対応する GPUI の依存関係を追加します：

```toml
[dependencies]
klinegp = "0.1.0"
gpui = "=0.3.0"
```

GPUI を使わずにデータ、インジケーター、シーン構築のみを使う場合は、`klinegp-core` だけに依存します：

```toml
[dependencies]
klinegp-core = "0.1.0"
```

API リファレンス：[docs.rs/klinegp](https://docs.rs/klinegp) と [docs.rs/klinegp-core](https://docs.rs/klinegp-core)。バージョン履歴：[CHANGELOG.md](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md)。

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

- [`basic_candles`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs) — 実ウィンドウのエントリーポイント。`--crosshair-demo`、`--p6-demo --showcase`、`--zoom-check`、`--frame-bench` などの CLI モードも提供します。
- [`loader_demo`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/loader_demo.rs) — 履歴の読み込みと自動ページング。
- [`realtime_feed`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/realtime_feed.rs) — リアルタイムティック。
- [`p6_overlay_demo`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p6_overlay_demo.rs) — オーバーレイの描画と編集。
- [`custom_indicator`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs) — 最小構成の、実行可能なコンパイル時 Rust カスタムインジケーター。

## 次のステップ

- [組み込み](embedding.md) — GPUI ホストに `KLineChartView` をマウントし、レイアウトを選び、データを注入して、イベントとオーバーレイ永続化を接続します。
- [機能](capabilities.md) — データ読み込み、チャートスタイル、インジケーター、オーバーレイ、軸、イベント、現在の制限。
- [Web デモ](web-demo.md) — ブラウザープレビューとローカルでの実行方法。
- <a href="../../preview-web/" target="_blank" rel="noopener">完全版 Web デモ</a> — GPUI ヘッダーと独自のコントロールを備えた完全なプレビュー。
