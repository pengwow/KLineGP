---
title: パフォーマンス
description: P7、P8、P10 のパフォーマンスゲートが何を測定するのか、15% の P95 回帰ルールの仕組み、その背後にある固定ワークロードについて説明します。
---

# パフォーマンス

KLineGP のパフォーマンスゲートは、チャート自体の回帰チェックです。固定の合成ワークロードを実行し、現在の P95 を同じマシンで取得したベースラインと比較します。ライブラリ間の比較、FPS の保証、モバイルやマルチプラットフォーム向けの SLA ではありません。

## ゲートが測定する内容

- **P7：オフラインの純粋なコアによるシーン構築 P95。** ヘッドレスの `scene_build_us` 指標が対象とするのは、純粋なコアのシーン構築のみです。レイアウト、インジケーターの同期と計算、自動スケーリング、ティック、ペイン、ローソク足、インジケーター、軸、凡例、オーバーレイ、`SceneBuilder::finish()` を含みます。GPUI ウィンドウを作成せず、GPUI の描画とエンコード、画面表示、垂直同期、ウィンドウのフレーム間隔は含みません。固定ワークロードは、1280×720 の論理ビューポートに 100,000 本の 1 分足合成バー、4 ペイン、5 つのインジケーター割り当て、7 つのオーバーレイ、30 フレームのウォームアップ、600 フレームのサンプリングです。
- **P8：100k ワークロードの実ウィンドウでのフレーム処理 P95。** `frame_work_us` はシーン構築と GPUI の描画・エンコードを含みますが、画面表示、垂直同期、GPU のフレーム間隔は含みません。固定ワークロードは、1280×720 の実ウィンドウに 100,000 本の 1 分足合成バー、既定の 4 ペイン、5 つのインジケーター割り当て、7 つのオーバーレイを置き、実ウィンドウの `basic_candles --frame-bench` サンプルで駆動する 420 フレームのパンスイープです。
- **P10：1M 全表示ワークロードの実ウィンドウでのフレーム処理 P95。** このゲートは同じ `frame_work_us` 指標を使い、1,000,000 本の 1 分足合成バーを `bar_width = 0.001`（完全にズームアウトし、すべてのバーを表示）で扱います。4 ペイン、5 つのインジケーター、7 つのオーバーレイがあり、`p10_fullview_bench` で駆動する 420 フレームのスイープです。固定の全表示ワークロードは Column LOD の経路を実行します。このワークロードと後続の LOD、ブロック要約、キャッシュの検証については、完全なノートで説明しています。

P9、P11 以降の調査、その他の検証（1M ヘッドレス、ズーム、リアルタイム、代替ウィンドウのワークロードを含む）は、新しい結果として本ページでは繰り返しません。[完全なベンチマークノート](https://github.com/pengwow/KLineGP/blob/main/docs/benchmark.md)を参照してください。

## ベースラインと 15% ルール

ベースラインはマシン固有で、固定の macOS arm64 ベースラインマシン（Apple M4）で生成されます。CPU、OS、ツールチェーン、主要な依存関係を変更した場合は、そのマシンで新しいベースラインを生成する必要があります。P8 と P10 にはさらに、実際にログイン済みでロックされていない GUI セッションが必要です。ホスト型ランナーの数値は、ローカルのベースライン実行と直接比較できません。

現在の P95 がベースライン P95 に `(1 + 0.15)` を掛けた値を上回る場合、つまりベースラインより 15% を超えて高い場合、ゲートはブロックします。ゲートはしきい値を自動的に緩和しません。スクリプトは、結果を黙って解釈し直すのではなく、マシンの不一致や無効なベースラインを個別に報告します。

`frame_work_us` は GPU の画面表示と垂直同期を除外しているため、エンドツーエンドのフレームレートを保証しません。結果は取得した固定環境と固定ワークロードに限定され、他のハードウェア、他のワークロード、モバイルやマルチプラットフォーム向けのものではありません。

## ゲートの実行

ベースラインの JSON ファイルはローカルにあり、`docs/benchmarks/` 以下で git の対象外です。まず対象マシンで生成し、マシンや OS の変更後に更新してから、ゲートを実行します：

```sh
# Regenerate on the fixed baseline machine
# after an OS or hardware change
bash scripts/bench_gate.sh --update
bash scripts/frame_gate.sh --update
bash scripts/fullview_gate.sh --update

# Run the 15% P95 regression gates
bash scripts/bench_gate.sh
bash scripts/frame_gate.sh
bash scripts/fullview_gate.sh
```

ゲートスクリプトは [bench_gate.sh](https://github.com/pengwow/KLineGP/blob/main/scripts/bench_gate.sh)、[frame_gate.sh](https://github.com/pengwow/KLineGP/blob/main/scripts/frame_gate.sh)、[fullview_gate.sh](https://github.com/pengwow/KLineGP/blob/main/scripts/fullview_gate.sh) です。P7 は [p7_bench.rs](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p7_bench.rs)、P8 は [basic_candles.rs](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs)、P10 は [p10_fullview_bench.rs](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p10_fullview_bench.rs) を使用します。完全なワークロード定義、計測の詳細、後続の検証は[ベンチマークノート](https://github.com/pengwow/KLineGP/blob/main/docs/benchmark.md)にあります。
