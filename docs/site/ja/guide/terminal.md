---
title: ターミナル TUI
description: "klinegp-tui と klinegp CLI による読み取り専用の端末分析ガイド。インストール、操作、ホスト提供の Overlay と Marker、tick/bar 更新、互換性と限界を説明します。"
---

# ターミナル TUI

`klinegp-tui` は第 2 のレンダラーで、同じ `klinegp-core` シーンを `ratatui_core::Buffer` にマップします。`app` feature を有効にすると `TuiApp`、`Input`、`PointerInput`、再生状態、決定論的データヘルパーが使えます。リポジトリ内の `klinegp-cli` はその状態を crossterm の端末ループで包み、`klinegp` バイナリとしてインストールされます。端末側でチャート意味論を再実装しません。ビューポート、軸スケール、凡例、十字カーソル、Overlay、Marker、ヒットテストはすべて `ChartState`、`compose_chart_scene`、core のヒット関数に由来します。

## 読み取り専用サポートマトリクス

| 領域 | 対応 | 境界 |
| --- | --- | --- |
| シーン描画 | 同一の core シーン：メイン + 出来高の 2 ペイン、MA(20)/MA(60)/VOL、ローソク、軸、凡例、LOD、truecolor/256/16/mono パレット、CJK 対応テキスト | 読み取り専用レンダラー。端末専用のチャート意味論はなし |
| 十字カーソルとツールチップ | キーボード `H`/`L`/`K`/`J` と `c`、ポインターホバー。凡例値とツールチップは共有シーンから | 読み取り専用。ツールチップの固定表示なし |
| Overlay | `replace_overlays` でホスト提供リストを設定。クリックまたは `set_selected_overlay` で 1 件選択 | 端末内での作成、ドラッグ、アンカー/テキスト編集、永続化なし |
| イベント Marker | `replace_markers` でホスト提供リストを設定。`detail` 付き Marker はホバーでプレビュー | 詳細カード固定表示なし、編集なし、Marker 単位のキーボード移動なし |
| マウス | 移動で十字カーソルまたは Marker バブルをホバー。左クリックで Overlay を選択 | ドラッグ編集、ホイールズーム、完全なマウス操作なし |
| 操作 | 再生/一時停止、1×/4×/16×、ダーク/ライトテーマ、9 周期の循環、リセット、パン、ズーム、追従 | CLI では合成データ再生のみ。実データはホストが所有 |
| ホスト更新 | `apply_tick` と `apply_bar` を `Series` に転送し指標を再同期 | tick のバケット整列とフィードはホストの責務 |
| スナップショット | 既定フラグの `--once` と `--ansi` は 0.5.0 のバイト出力を維持 | `--play`/`--speed` は `--csv` と併用不可 |

## インストールと実行

`klinegp-tui` は crates.io で公開されています。`klinegp-cli` は `publish = false` のため、リポジトリのチェックアウトから実行します（バイナリ名 `klinegp`）。

```sh
cargo add klinegp-tui
cargo run -p klinegp-cli --release -- --rows 30 --cols 100 --play
cargo run -p klinegp-cli --release -- --once --cols 80 --rows 24
cargo run -p klinegp-cli --release -- --csv crates/klinegp-cli/examples/sample.csv --once
```

`--theme <dark|light>` はチャートテーマ、`--color` は端末パレットを独立に選択します。`--play` と `--speed <1x|4x|16x>` は合成データ専用で、`--csv` と併用すると拒否されます。`--once` と `--ansi` は初期フレームだけを出力します。stdin と stdout が両方端末の場合のみ対話セッションになります。

## キーとマウス

- `Space` で合成再生を切り替え、`s` で速度 1× → 4× → 16× を循環、`t` でダーク/ライト、`p` で 9 つの表示周期を循環、`r` でデータとビューポートをリセットします。
- `h`/`l`、`a`/`d`、左右矢印でパン。`+`/`=` と `-`/`_` は 1 セル単位のズーム。`f` は最新 bar に追従。`q`、`Esc`、`Ctrl-C` で終了します。
- `H`/`L`/`K`/`J` は十字カーソルを左右 1 本の可視 bar または上下 1 セル移動し、`c` で消去します。パン、ズーム、リセット、周期変更、ホスト更新は無効になったフォーカスを消去します。
- マウス移動はセル中心をメイン窓へマップし、`detail` 付き Marker バブルが十字カーソルより優先されます。それ以外は十字カーソルが最近傍の bar にスナップします。左クリックはポインター直下の最上位 Overlay を選択し、空白部分のクリックは選択を解除します。領域外への移動や端末フォーカス喪失でポインター状態を消去します。

## ホスト提供の Overlay と Marker

両リストはホストが所有し、端末アプリは検証、保持、描画のみを行います。`replace_overlays` は `ChartState` に委譲し、`replace_markers` は `validate_markers` で検証します。拒否された入力は以前のリストとホバー状態を変更しません。Marker リスト置換時、存在しない id または `detail` のない id のホバーは解除されます。

```rust
use klinegp_core::{
    ChartMarker, DataPoint, MarkerAnchor, MarkerDetail, MarkerId, MarkerSide, MarkerStyle,
    Overlay, OverlayId, OverlayKind, Period,
};
use klinegp_tui::{ColorMode, Input, PointerInput, TuiApp};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor)?;
    let bar = app.series().last().expect("synthetic bars");
    let overlay = Overlay::new(
        OverlayId(1),
        OverlayKind::HorizontalLine,
        [DataPoint { time_ms: bar.ts as f64, price: bar.close }],
    )?;
    app.replace_overlays(vec![overlay])?;
    app.set_selected_overlay(Some(OverlayId(1)));
    app.replace_markers(vec![ChartMarker {
        id: MarkerId(7),
        anchor: MarkerAnchor::Bar { time_ms: bar.ts as f64, side: MarkerSide::Above },
        label: "CPI".to_owned(),
        style: MarkerStyle { color_index: 0 },
        detail: Some(MarkerDetail { title: None, summary: None, lines: vec!["Consumer Price Index".to_owned()] }),
    }])?;
    app.handle_input(Input::CursorLeft);
    app.handle_pointer(PointerInput::Move { column: 40, row: 12 });
    Ok(())
}
```

## ホスト駆動の更新

ホストは組み込みフィードなしでリアルタイムデータを駆動します。`apply_tick` は bar バケットに整列済みの `Tick` を受け取り、`apply_bar` は完全な OHLCV `Bar` で forming bar を置換またはロールします。どちらも core の `Series` 結果をそのまま返します。実際の変更時のみ合成再生を一時停止し、指標を再同期し、十字カーソルと Marker ホバーを消去しつつ、ホストの Overlay、Marker、選択中 Overlay を保持します。エラーと `Dropped` 結果は series revision、指標、フォーカス、再生状態を変更しません。CLI は stdin、FIFO、ネットワーク取り込みを追加せず、`playback.ticks`/`rolled_bars` は合成 tick のみを数えます。

```rust
use klinegp_core::{Bar, Period, Tick};
use klinegp_tui::{ColorMode, TuiApp};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor)?;
    let bar = app.series().last().expect("synthetic bars");
    let outcome = app.apply_tick(Tick { ts: bar.ts + 3_600_000, price: bar.close + 0.5, volume_delta: 1.0 })?;
    let _ = outcome;
    let outcome = app.apply_bar(
        Bar { ts: bar.ts + 7_200_000, open: 100.0, high: 101.0, low: 99.0, close: 100.5, volume: 12.0 },
        None,
    )?;
    let _ = outcome;
    Ok(())
}
```

## サイズ、パレット、互換性

- 最小端末サイズは `30x12` で、それより小さい領域では描画せず `terminal too small (need at least 30x12)` を表示します。CJK の全角ラベルはクリップ端で切り詰められ、全角字形の継続セルはプレーン/ANSI スナップショットで省略されます。
- `TuiApp` は端末の作成、イベント読み取り、ファイル操作を行わず、GPUI や crossterm に依存しません。端末ライフサイクル、マウスキャプチャ、crossterm イベントループは `klinegp-cli` のみが担当します。
- 互換性：`Input` は `#[non_exhaustive]` になり、`CursorLeft`、`CursorRight`、`CursorUp`、`CursorDown`、`ClearCursor`、`TogglePlayback`、`CycleSpeed`、`ToggleTheme`、`CyclePeriod` が追加されました。`PointerInput` は新しい公開 enum です。下流の `Input` への `match` にはワイルドカード分岐が必要です。`--once`/`--ansi` の既定出力バイトは 0.5.0 と同一です。

## 非対応（非目標）

- 端末内での Overlay 作成、ドラッグ、ハンドル、アンカー編集、テキスト編集、永続化はありません。Overlay はホストが所有し、ホストが永続化します。
- パラメーターダイアログ、固定の Marker 詳細カード、Marker 単位のキーボード移動、完全なマウスドラッグ/ホイール操作、GPUI とのピクセル一致は対象外です。
- 組み込み市況データ、リアルタイムフィード、取引プロトコルはなく、CLI は実行中の銘柄切替を提供しません。ブラウザ TUI デモは独自のホストブリッジ経由で同じ読み取り専用アプリ状態を公開します。

関連：[機能一覧](capabilities.md)、[はじめに](getting-started.md)、[描画とオーバーレイ](overlays.md)、[イベントマーカー](markers.md)、[操作とショートカット](interaction.md)、[バージョンと互換性](migration.md)、[Web デモ](web-demo.md)。
