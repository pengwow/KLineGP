---
title: ローカル開発と貢献
description: リポジトリレイアウト、ローカル検証コマンド、プレビュービルド、パフォーマンスゲート、ドキュメントサイトのワークフロー、コミット規約を説明します。
---

# ローカル開発と貢献

このページはリポジトリでの作業方法を説明します：クレートとデモのレイアウト、CI を踏襲するローカル検証コマンド、ドキュメントサイトのワークフロー、プレビューのビルド方法、パフォーマンスゲートの実行方法、変更のコミット規約です。

## リポジトリレイアウト

| パス | 役割 |
|---|---|
| `crates/klinegp-core` | 純粋な計算カーネル。GPUI に依存してはいけません。 |
| `crates/klinegp-gpui` | GPUI 0.3 アダプター：`KLineChartView`、カスタム要素、ペインター、テキストキャッシュ、入力。 |
| `crates/klinegp` | 統一ファサードと `overlay_store`。 |
| `demo/preview-web` | 独自 Cargo workspace の静的な GPUI Web プレビュー。 |
| `demo/preview-tui-web` | 独自 Cargo workspace のブラウザー TUI プレビュー。`klinegp-tui`（`app` feature 有効）を WebAssembly にビルドします。 |
| `demo/preview-desktop` | 独自 Cargo workspace のデスクトッププレビュー。 |
| `demo/preview-data` | 両プレビューが共有する決定論的な合成市場データと `CHANNEL` インジケーター。 |
| `docs/site` | VitePress ドキュメントセンター。独立した npm サブプロジェクトで、リポジトリのルートに npm ファイルはありません。 |
| `scripts` | `bench_gate.sh`、`frame_gate.sh`、`fullview_gate.sh`、`bump_version.py`、`publish_crates.sh`、`p17b_workloads.sh`。 |
| `.github/workflows` | CI、Pages、リリースのワークフロー。 |

## ローカル検証

変更を提出する前にリポジトリのルートでこれを実行します：

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p klinegp-gpui --features gpui-test-support --all-targets -- -D warnings
cargo test --workspace --all-targets
cargo test -p klinegp-gpui --features gpui-test-support --tests
cargo run --release -p klinegp-gpui --example basic_candles
```

最初の 4 つのコマンドは CI ジョブを踏襲します。feature を有効にしたテスト実行は `gpui-test-support` を必要とする GPUI テストをカバーし、最後のコマンドは実ウィンドウの `basic_candles` サンプルを開きます。

## テストと制約

- `klinegp-core` は GPUI から分離されたままである必要があり、CI の依存ガードで強制されます。許可される `gpui 0.3.0` は単一のみで、重複バージョンは拒否されます。`gpui-test-support` はテスト専用です。
- ドキュメントサイトの検証は、ユニットテスト（`docs-content.test.mjs` の i18n とコンテンツガードを含む）、サイトチェック（`check:site`）、ブラウザーテスト（`test:browser`、Playwright、ローカルの Chrome が必要）からなる並列な npm スクリプトです。
- ブラウザーテストは統合された `_site` 出力を使用します。`assemble` はドキュメントビルドと `demo/preview-web/dist`、`demo/preview-tui-web/dist` を統合します。
- 2 つの `cargo clippy` コマンドは `-D warnings` を使用します。`cargo fmt --all -- --check` はフォーマットチェックで、`cargo test` は警告を拒否しません。同じ手順はリリースワークフローでも再実行されます。

## ドキュメントサイト

`docs/site` のドキュメントサイトは `Node 22` と `VitePress 1.6.4` でビルドされる独立した npm サブプロジェクトです。まずロックされた依存関係をインストールし（`docs/site` 内で `npm ci`）、次にリポジトリのルートからこれらのコマンドを使用します：

```sh
npm --prefix docs/site ci
npm --prefix docs/site run docs:dev
npm --prefix docs/site run docs:build
npm --prefix docs/site run test:unit
npm --prefix docs/site run test:browser
npm --prefix docs/site run assemble
npm --prefix docs/site run check:site
```

ドキュメントサイトにページを追加するには：

1. `docs/site/docs-map.mjs` の `SECTIONS` にスラッグを追加し、`allSlugs()` を単一の一意な順序に保ちます。
2. 8 つの言語ディレクトリに同形の Markdown を追加します：タイトルと H1 は i18n タイトルと一致し、`description` は空でなく、フェンス数とコードブロックが一致し、相対リンクは既存のスラッグのみを指します。
3. `.vitepress/theme/i18n/*.mjs` の `site.guideTopics` に `allSlugs()` の順序でタイトルを追加します。
4. `tests/unit/docs-content.test.mjs` にページのトークンを追加します。
5. `test:unit`、`docs:build`、`test:browser` を実行します。ホームページのエントリーとテーマラベルは `UI` から派生するため、エンドツーエンドの定数を変更する必要はありません。

## プレビュービルド

- デスクトッププレビュー：`cargo run --manifest-path demo/preview-desktop/Cargo.toml`。
- Web と TUI プレビューの単体開発：`cd demo/preview-web && trunk serve` または `cd demo/preview-tui-web && trunk serve`。Trunk `0.22.2`、`wasm-bindgen-cli 0.2.130`、`wasm32-unknown-unknown` ターゲット、Rust `1.100.0` が必要です。リリースビルドは `trunk build --release --public-url /KLineGP/preview-web/` と `trunk build --release --public-url /KLineGP/preview-tui/` で、出力は各デモの `dist/` に置かれます（コミットされません）。
- ドキュメントのホームページと同一オリジンの iframe を検証するには、統合された `_site` マージフローを使用してください。VitePress と Trunk の開発サーバーを同時に起動しないでください。

## パフォーマンスゲート

固定ワークロードのベースラインはスクリプトで生成され、`docs/benchmarks/` の下で Git に無視されます。更新はマシン、OS、ハードウェアの変更後に固定ベースラインマシンでのみ許可されます。

```sh
# Update baselines (only on the fixed machine after an OS or hardware change)
bash scripts/bench_gate.sh --update
bash scripts/frame_gate.sh --update
bash scripts/fullview_gate.sh --update

# 15% P95 regression gates
bash scripts/bench_gate.sh
bash scripts/frame_gate.sh
bash scripts/fullview_gate.sh
```

P7/P8/P10 ルールは `15%` P95 回帰閾値です。完全な定義は[パフォーマンス](performance.md)と `docs/benchmark.md` を参照してください。P8 と P10 はロックされていない GUI セッションが必要です。

## コミットと協力

- Conventional Commit の接頭辞（`feat`、`fix`、`docs`、`refactor`、`test`、`chore`）を使用し、変更を 2–4 個の論理的なコミットに分割します。
- ローカル専用のエンジニアリング記録（計画メモ、アーキテクチャ決定記録、調査ノート、マシン固有のベースラインファイル）はコミットしません。`docs/site/**` のような公開ファイルは Git に入れます。
- リリースワークフローとバージョン更新は `docs/releasing.md` と `CHANGELOG.md` に記述されています。別のコントリビューター規約はないため、README と CI が基準です。

## 制限

- ローカルのテストとゲートは固定の `macOS arm64` 環境に依存します。
- ブラウザーテストにはローカルの Chrome と統合出力が必要です。
- ドキュメントサイトの Node 依存関係はビルド時のみ使用されます。

## 関連リンク

- [はじめに](getting-started.md) — クレートをインストールし、最初のウィンドウを開きます。
- [環境とプラットフォーム](environment.md) — ツールチェーン、feature フラグ、ビルドツールの要件。
- [パフォーマンス](performance.md) — ゲートのワークロードと 15% P95 ルール。
- [サンプルとレシピ](examples.md) — 実行可能なサンプルとホスト向けレシピ。
- [機能](capabilities.md) — 機能の範囲と全体的な境界。
- [`CHANGELOG.md`](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md) — バージョン履歴。
- [`docs/benchmark.md`](https://github.com/pengwow/KLineGP/blob/main/docs/benchmark.md) — 完全なベンチマークノート。
- [`docs/releasing.md`](https://github.com/pengwow/KLineGP/blob/main/docs/releasing.md) — リリースワークフロー。
- [`demo/preview-web/README.md`](https://github.com/pengwow/KLineGP/blob/main/demo/preview-web/README.md) — Web プレビューガイド。
 - [`demo/preview-tui-web/README.md`](https://github.com/pengwow/KLineGP/blob/main/demo/preview-tui-web/README.md) — ブラウザー TUI プレビューガイド。
- [`demo/preview-desktop/README.md`](https://github.com/pengwow/KLineGP/blob/main/demo/preview-desktop/README.md) — デスクトッププレビューガイド。
