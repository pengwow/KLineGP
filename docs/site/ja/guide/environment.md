---
title: 環境とプラットフォーム
description: ツールチェーンと GPUI バージョンの要件、検証済みプラットフォーム、feature フラグ、Web プレビューのブラウザー要件、ビルドツールを説明します。
---

# 環境とプラットフォーム

このページは KLineGP の利用とビルドに必要な環境要件をまとめます：固定された Rust と GPUI のバージョン、実際に検証されているプラットフォーム、オプションの feature フラグ、Web プレビューのブラウザー要件、ドキュメントサイトとプレビューで使うビルドツールです。

## ツールチェーンと依存バージョン

- Rust `1.101.0` は `rust-toolchain.toml` で固定され、edition 2024 と rustfmt、clippy コンポーネントが含まれます。
- GPUI は正確に固定されます：`gpui = "=0.3.0"`。チャートライブラリに直接依存するホストは同じ GPUI バージョンを使う必要があります。
- ネイティブウィンドウのホストはさらに、リポジトリのサンプルと同じ feature セットで `gpui_platform` を `=0.3.0` に固定する必要があります：`default-features = false` と features `["font-kit", "wayland", "runtime_shaders", "x11", "multithreaded"]`。
- CI の依存ガードは、`klinegp-core` の依存ツリーに gpui が含まれないこと、`gpui 0.3.0` が単一であること、重複した gpui バージョンが存在しないことを強制します。

## 依存関係

ファサードに依存してネイティブウィンドウを開くホストの依存ブロックは次のようになります：

```toml
[dependencies]
klinegp = "0.10.0"
gpui = "=0.3.0"
gpui_platform = { version = "=0.3.0", default-features = false, features = ["font-kit", "wayland", "runtime_shaders", "x11", "multithreaded"] }
```

データ、インジケーター、シーン構築のみが必要なホストは、GPUI もネイティブウィンドウホストも使用せずに `klinegp-core` に依存できます。

## プラットフォームとデスクトップセッション

- リリースチェックと crates.io への公開は Linux x86_64（`ubuntu-latest`）で実行され、プライマリ CI ゲートと同じフォーマット、clippy、ワークスペーステスト、GPUI ヘッドレステスト、依存関係ガード、ドキュメントチェックを通過します。実ウィンドウ検証とパフォーマンスベースラインは引き続き `macOS arm64` のみです。
- 主要な CI ゲート（`fmt-clippy-tests-deps`）は Linux x86_64（`ubuntu-latest`）で実行されます：`cargo fmt --all -- --check`、workspace と `gpui-test-support` を有効にした `klinegp-gpui` の clippy、`cargo test --workspace --all-targets`、GPUI の `gpui-test-support` headless テスト対象、依存関係ガード、リリーススクリプトの単体テストです。
- CI には Linux x86_64（`ubuntu-latest`）と Windows x86_64（`windows-latest`）のクロスプラットフォームマトリックスも含まれます：`cargo check --workspace --all-targets`、`cargo test -p klinegp-core --all-targets`、そして `cargo test -p klinegp-gpui --features gpui-test-support` による headless テスト（主要ゲートと同じ GPUI headless テスト対象セット）です。
- Linux ランナーは GPUI のビルド依存関係 `build-essential`、`pkg-config`、`libfontconfig-dev`、`libwayland-dev`、`libxkbcommon-dev`、`libxcb1-dev`、`libxkbcommon-x11-dev`、`libx11-xcb-dev`、`libxcb-randr0-dev`、`libxcb-xfixes0-dev`、`libvulkan1`、`mesa-vulkan-drivers` をインストールし、Windows ランナーはプリインストールされた MSVC C++ ツールと Windows SDK を使用します。
- 実ウィンドウと性能ゲートは Linux/Windows では実行されません。
- 実ウィンドウのサンプルと P8/P10 の性能ゲートは、ログイン済みでロックされていないデスクトップセッションを必要とします。
- ホスト型 CI ランナーで計測した数値は、固定マシンのベースラインと直接比較できません。

## Feature フラグ

| Feature | 効果 | 既定 |
|---|---|---|
| `gpui-test-support` | テスト専用：`gpui/test-support` を通じて GPUI `TestAppContext` のサポートを有効にします。 | オフ；本番の依存ツリーには決して含まれません。 |
| `p17-present-probe` | オプションの P17A present/vsync フレーム間隔診断プローブ；`gpui/profiler` を有効にします。 | オフ；P7/P8/P10 ゲートでは有効にならず、本番やゲートの出力を変えません。 |

## Web プレビュー環境

- Web プレビューは `wasm32-unknown-unknown` 向けの静的な GPUI Web ビルドです。
- 対象は `WebGPU` または `WebGL2` をサポートするデスクトップブラウザーです。
- 市場データはすべて決定論的な合成データで、プレビューにバックエンドや API キーは不要です。
- 最初の画面にはポスターのみが表示され、起動をクリックするとプレビュースクリプトと WASM がオンデマンドで読み込まれます。
- 埋め込みモード `?embed=1&lang=en|zh` は元のトップバーを隠し、`1280×596` の論理ビューポートに固定します。
- 960 px 未満または粗いポインターの場合は、ドキュメントホームページのターミナルと埋め込みプレビューがタッチレイアウトに切り替わります。完全版デモ自体にはタッチレイアウトがなく、`/preview-web/` にあります。

## ビルドツール

- ドキュメントサイトは `Node 22` と `VitePress 1.6.4` をビルド時のみ使用します。リポジトリのルートには `package.json` も `node_modules` もなく、Node がランタイムや Cargo の依存グラフに入ることはありません。
- Web プレビューのビルドには `wasm32-unknown-unknown` ターゲット、`Trunk 0.22.2`、`wasm-bindgen-cli 0.2.130` が必要で、`Cargo.lock` と整合させます。
- デスクトッププレビューは独立した Cargo workspace で、`cargo run --manifest-path demo/preview-desktop/Cargo.toml` で起動します。

## 性能ベースライン環境

回帰ゲートは固定の `macOS arm64` ベースラインマシン（`Apple M4`）と `15%` P95 ルールを使用します。現在の P95 がベースライン P95 に 1.15 を掛けた値を超えるとゲートがブロックします。完全な計測定義は[パフォーマンス](performance.md)とリポジトリの `docs/benchmark.md` にあります。

## 制限

- リリースチェックは Linux x86_64（`ubuntu-latest`）で実行されます。実ウィンドウとパフォーマンスの検証は引き続き `macOS arm64` に限定され、Linux/Windows の CI は実ウィンドウやパフォーマンスの検証を表しません。
- Web プレビューはデスクトップブラウザーを対象とし、モバイルやタッチの SLA を約束しません。
- 初回の WASM 読み込みは比較的大きいため、遅いネットワークでは目立つ時間がかかることがあります。

## 関連リンク

- [はじめに](getting-started.md) — クレートをインストールし、最初のウィンドウをビルドします。
- [パフォーマンス](performance.md) — ワークロード、15% P95 ルール、ゲートコマンド。
- [Web デモ](web-demo.md) — ブラウザープレビューと埋め込みモード。
- [ローカル開発と貢献](local-development.md) — ローカル検証、プレビュービルド、ドキュメントサイトのコマンド。
- [バージョンと互換性](migration.md) — バージョン履歴と互換性の注意点。
