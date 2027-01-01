---
title: チャートとペイン
description: チャートスタイル、マルチペインレイアウト、最新価格ライン、クロスヘア tooltip、LOD 描画閾値を説明します。
---

# チャートとペイン

このページでは、メイン価格ペインが何を描画するか、そしてチャートがどのようにペインへ分割されるかを説明します。6 種類の `ChartStyle` 形状、`ChartLayout` と `Pane` の設定、オプションの最新価格ライン、クロスヘアとその OHLC tooltip、そして大規模シリーズの応答性を保つ詳細度（LOD）の閾値です。データ、インジケーター、軸スケールにはそれぞれ専用のガイドがあります。末尾の関連リンクを参照してください。

## チャートスタイル

`ChartStyle` はメインシリーズの描画方法を選択します。影響するのはメインのローソク足シリーズのみで、インジケーター出力、軸、出来高ペイン、基礎データは変わりません。`ChartStyle::CandleSolid` が既定値で、従来の描画と一致します。

| スタイル | 描画 |
|---|---|
| `ChartStyle::CandleSolid` | 全高のヒゲを持つ塗りつぶしローソク足。既定値。 |
| `ChartStyle::CandleStroke` | すべてのローソク足が中空の輪郭で、上ヒゲと下ヒゲを実体の周囲に分けて描画します。 |
| `ChartStyle::CandleUpStroke` | 上昇のローソク足（`close > open`）は中空、それ以外は塗りつぶし。 |
| `ChartStyle::CandleDownStroke` | 下落のローソク足（`close < open`）は中空、それ以外は塗りつぶし。 |
| `ChartStyle::Ohlc` | 高値と安値の縦線に、左側の始値ティックと右側の終値ティックを加えたもの。実体の塗りつぶしはありません。 |
| `ChartStyle::Area` | 終値の折れ線とプロット下端までの半透明塗りつぶし。孤立した単一点は小さな点で描画します。 |

- 色はテーマから取得します。`close >= open` は `Theme::up`（フラットバーは上昇として扱う）、それ以外は `Theme::down` を使用し、`Area` の線には `Theme::series_palette[0]` を使います。枠線、ヒゲ、フラットバー、グラデーションの個別設定はありません。
- `ChartStyle::ALL` は 6 つのスタイルを固定順で列挙します：塗りつぶし、全中空、上昇中空、下落中空、OHLC、エリア。
- `ChartStyle::as_str()` は安定した snake_case 名（`candle_solid`、`candle_stroke`、`candle_up_stroke`、`candle_down_stroke`、`ohlc`、`area`）を返します。シリアライズ形式と同一で、ホストの表示や永続化に利用できます。
- 実行時は `chart_style()` で現在のスタイルを読み、`set_chart_style(style, cx) -> bool` で切り替えます。実際に変化した場合はシーンキャッシュを無効化して再描画を要求するだけで、データやビューポートには触れません。`ChartConfig.chart_style` は初期スタイルを設定します。

## ペインとレイアウト

`ChartLayout { panes, x_axis_height, y_axis_width, gap }` は、上から下へ積み重なるペインと、共有される下部時間軸、外部価格軸の幅、ペイン間のギャップを記述します。レイアウトの解決は純粋関数で、panic せず、退化した空間は 0 にクランプされます。

| 定数 | 既定値 | 意味 |
|---|---|---|
| `DEFAULT_TIME_AXIS_HEIGHT` | 28.0 | 下部共有時間軸の高さ（論理 px）。 |
| `DEFAULT_PRICE_AXIS_WIDTH` | 76.0 | 各外部価格軸の幅（論理 px）。 |
| `DEFAULT_PANE_GAP` | 0.0 | 隣接ペイン間のギャップ（論理 px）。 |
| `MIN_PANE_HEIGHT` | 60.0 | 各ペインの最小高さ（論理 px）。 |
| `DIVIDER_HIT_TOLERANCE` | 4.0 | 仕切りバーのヒット帯の半高さ（論理 px）。 |

- `Pane { id: PaneId, kind: PaneKind, height_ratio, y_axes, indicators }` は、ペイン ID、意味的な種別、正規化前の高さの重み、価格軸、表示するインジケーターインスタンス ID（凡例順）を保持します。
- `PaneKind` には 3 つのバリアントがあります：`Main`（ローソク足とメインチャートのインジケーター）、`Volume`（出来高サブペイン）、`Indicator(IndicatorId)`（そのインスタンスに紐づくインジケーターサブペイン）。`PaneId` は 0 始まりの不透明な識別子です。初期レイアウトは順に割り当て、実行時に作成されたペインは現在の最大 id の checked +1 を取り、ペインを削除しても残りは振り直されません。
- `ChartLayout::analysis_default()` は高さ比率 `[0.52, 0.16, 0.16, 0.16]` の 4 ペイン分析レイアウトを構築します：`PaneId(0)` は MA20/MA60 にバインドされた `Main`、`PaneId(1)` は VOL にバインドされた `Volume`、`PaneId(2)` は MACD ペイン、`PaneId(3)` は RSI ペインです。各ペインは単一の `YAxis::right_linear()` 軸を使用します。
- `ChartLayout::single_main()` は比率 1.0 でインジケーターなしの単一 `Main` ペインを構築します。`ChartConfig::single_pane()` はこれと空のインジケーターリストを組み合わせて使用します。
- 仕切りバーのドラッグ：2 つのペインの境界から `DIVIDER_HIT_TOLERANCE`（4.0 論理 px）以内で押下するとドラッグが始まり、その隣接する 2 ペインの高さ比率だけを調整します。各ペインは少なくとも `MIN_PANE_HEIGHT`（60 論理 px）を保ち、2 ペインの合計高さが小さすぎる場合は均等に分割します。
- ビューは `layout()`、`solved_layout()`（最新フレームで解決されたレイアウト。初回描画前は `None`）、`resizing_divider()`（現在ドラッグ中の仕切りバーのインデックス）を公開します。
- 実行時のペイン：`create_indicator_pane(key, PaneInsert, cx)` と `create_registered_indicator_pane(key, PaneInsert, cx)` はインジケーターペインとそのインスタンスをアトミックに追加します。`PaneInsert::After(PaneId)` は既存のペインの後ろに挿入し、ターゲットが未知の場合は何も変更せずに失敗します。`PaneInsert::End` は完全なレイアウトの末尾に追加します。新しいペインは既定で高さ比率 0.16 と単一の右側線形軸を持ち、既存の比率は変更されません。検証が失敗した場合は空のペインも、インジケーター集合・レイアウト・キャッシュの変更も残りません。
- ペイン id は安定しています。初期レイアウトは順に割り当て、実行時に作成されたペインは現在の最大 id の checked +1 を取り、ペインを削除しても残りは振り直されません。`remove_pane(pane, cx)` はメイン以外のペインとそのインジケーターを削除します（メインは拒否されます）。`remove_indicator` は非メインペインの最後のインジケーターが消えたとき引き続きそのペインを自動削除します。最大化中のペインを削除する場合（この自動削除を含む）は先に完全なレイアウトへ戻します。
- `set_pane_height_ratio(pane, ratio, cx)` は設定の高さ比率だけを変更します（有限かつ `> 0`）。ジオメトリの再解決やインタラクションのリセットは行いません。`set_pane_maximized(pane, cx)` / `maximized_pane()` は 1 ペインを最大化するか `None` で完全なレイアウトに戻します。一時的な単一ペインのレイアウトだけを解決するため、`layout()` は完全な構成を保持します。隠れているペインの `visible_range`、ピクセル変換、`y_axis_layouts`、`axis_scales`、`price_scale` は `None` を返し、`x_axis` は最大化ペインの下端に従います。
- 別のペインを最大化してメインペインが隠れているとき、メインペインの Overlay、メインペインのイベントマーカー、マーカー詳細カード、最新価格ライン/バブルは描画されずヒットテストもされません（`overlay_hit_at` と `overlay_handle_rects` は空を返し、アクティブな Overlay ツールもインジケーターペイン上で描画を開始できません）。`pane` が最大化されたペインのマーカーはそのペインのプロットでレイアウトされヒットテストされます。メインペインを復元するか最大化を解除すると、それらのレイヤーが再構築されます。
- `PanesChanged` は構成されたレイアウトが実際に変わったときに発行されます：ペインの数または順序、いずれかのペインの `id`、`kind`、`height_ratio`、または最大化ペイン。ペイロードは最大化中も完全な構成レイアウトを運び `maximized` を別途報告し、`y_axes` または `indicators` だけの変化は無視されます。`set_pane_height_ratio` は成功時に発行し、ペインの作成/削除、`set_pane_maximized`、`remove_indicator` がペインを削除したとき、区切り線のドラッグ終了時に比率が変わった場合も発行します。
- 区切り線のドラッグ中は `PanesChanged` を発行しません。ユーザーの解放、ドラッグを終えるマウス退出、フォーカス喪失時に、比率が実際に変わった場合のみ先に `PanesChanged` を発行し、続いて正確に 1 回の `PaneDividerDragged` を発行します（`divider_index` は `resizing_divider()` と一致し、左右はドラッグ開始時の隣接ペイン id）。移動のない解放は `PaneDividerDragged` のみを発行します。プログラムによる終了やキャンセルでは `PaneDividerDragged` を発行しません（ドラッグ中の比率の変化は、後続または即時の `PanesChanged` に現れる場合があります）。

`ChartConfig.responsive_price_axis`（既定値 `false`）は、ビューポート幅が 1280 論理 px 未満のときに価格軸をコンパクトスタイルへ切り替えます。56 px の軸幅と、より小さな目盛りおよびバブルテキストを含みます。設定された `layout.y_axis_width` はワイドスクリーンの基準値のままです。正確な閾値とサイズは[設定とレイアウト](api-config.md)を参照してください。

## 最新価格ライン

`ChartConfig.show_last_price_line` の既定値は `false` です。有効にすると、メインペインは最新の終値に水平の破線を描き、右側の価格軸に同じ色のラベルを表示します。

- 線は最後のバーの終値に追従し、`push_tick` と `set_data` で更新されます。価格が可視範囲から外れた場合は、端にクランプされるのではなく、線とラベルの両方が非表示になります。
- これはプロット上に描かれる表示用プリミティブであり、編集可能な Overlay ではありません。Overlay リストに含まれず、選択、ドラッグ、スタイル変更、削除はできません。
- ラベルバブルの右端は価格軸の右端に揃い、幅は軸幅より小さくなることはありません。軸が狭すぎる場合、バブルは左へメインプロット内に伸びます。幅は末尾ゼロを畳み込む前の予約テキストから推定されるため、同じ値域内でティックごとに揺らぎません。
- バブルと垂直方向に交差する価格軸の目盛りラベルは描画されないため、バブルに欠けた値や重複した値が現れることはありません。

## クロスヘアと tooltip

ポインターを移動するとクロスヘアが更新され、最も近いバーへスナップして `CrosshairChanged` を発行します。バーにホバーすると OHLC tooltip が表示され、既定では 7 行です。

- `TooltipFormatter` は tooltip の行テキストと行数のみを置き換えます。クロスヘア、軸のバブル、ヒットしたペイン、データ、ビューポートは変更しません。
- フォーマッターは最大 `MAX_TOOLTIP_LINES = 32` 行を返せます。超えた行は先頭 32 行に切り詰められます。空リストを返すと tooltip が非表示になります。保持された行のいずれかが空白のみ、または制御文字（改行やタブを含む）を含む場合、結果全体が組み込みの 7 行にフォールバックします。
- イベントマーカーの固定詳細カードが表示されている間は OHLC tooltip が抑止されます。カードを閉じると元の `TooltipFormatter` の動作に戻ります。

## LOD と大規模データ

`LodLevel` は `bar_width`（バーあたりの論理 px）から描画戦略を選びます。`decide_lod(bar_width)` は値をレベルへマッピングし、NaN、負値、0 は `Column` になります。

| レベル | `bar_width`（論理 px/bar） | 描画 |
|---|---|---|
| `LodLevel::Full` | `>= 3.0` | バーごとに実体 Quad とヒゲ Line。 |
| `LodLevel::Thin` | `[1.5, 3.0)` | 1px の実体とヒゲ。 |
| `LodLevel::Line` | `[0.6, 1.5)` | 高値・安値の縦線のみ。 |
| `LodLevel::Column` | `< 0.6`（NaN、負数、0 を含む） | ピクセル列ごとに集約し、列ごとに 1 本の縦線。 |

- `ChartStyle` のフォールバック：`Area` を除くすべてのスタイルは `Thin` で細い実体にフォールバックし、すべてのスタイルが `Line` と `Column` で高値・安値の縦線またはピクセル列集約にフォールバックします。
- `Area` は `Full` と `Thin` で終値の折れ線と塗りつぶしを描画し、`Line` と `Column` では同じ高密度フォールバックを使用するため、高密度時にバーごとの輪郭や塗りつぶしのコストを払いません。
- `Series` は確定バーについて `64-bar` ブロックサマリー（全体の極値とブロックごとの最小/最大/始値/終値）を保持し、インジケーターの増分同期と正確な列集約と合わせて大規模シリーズを高速に保ちます。固定ワークロードとゲートは[パフォーマンス](performance.md)を参照してください。

## 例：初期スタイル、実行時の切り替えと照会

`ChartConfig` で初期の形状を設定し、ビューが存在した後に実行時で切り替えます：

```rust
let config = ChartConfig {
    chart_style: ChartStyle::CandleStroke,
    show_last_price_line: true,
    ..ChartConfig::default()
};
// Switch styles at runtime: only the scene cache is invalidated and a repaint requested.
view.set_chart_style(ChartStyle::Ohlc, cx);
```

`chart_style()` は現在の値を返し、`set_chart_style` はスタイルが変わらない場合に `false` を返します。どちらの呼び出しもデータ、インジケーター、Overlay、ビューポートを変更しません。ペインのジオメトリは `layout()` と `solved_layout()`、仕切りバーのドラッグは `resizing_divider()` で照会できます。

## 制限

- ローソク足の色は `Theme::up` と `Theme::down`、`Area` は `Theme::series_palette[0]` に固定されます。枠線、ヒゲ、フラットバー、グラデーションの個別設定はありません。
- 最新価格ラインは表示専用です。Overlay ではなく編集できず、最新価格が可視軸範囲外にあるときは消えます。
- ペインの最小高さは 60 論理 px です。利用可能な高さが小さすぎる場合は panic せず均等分割に退化します。
- マーカー詳細カードが固定されている間は OHLC tooltip が抑止されます。

## 関連リンク

- [設定とレイアウト](api-config.md) — `chart_style`、`show_last_price_line`、`layout`、`single_pane` を含む `ChartConfig` フィールド。
- [軸とフォーマット](axes-and-formatting.md) — `YAxis`、価格スケールモード、ラベルフォーマッター。
- [テーマと外観](theming.md) — ローソク足、エリア塗りつぶし、最新価格ラインを色付けするテーマトークン。
- [パフォーマンス](performance.md) — LOD 段階、64-bar ブロックサマリー、回帰ゲート。
- [描画とオーバーレイ](overlays.md) — 最新価格ラインと編集可能な Overlay の違い。
- [View API リファレンス](api-view.md) — レイアウト、スタイル、エクスポート照会の完全なメソッド一覧。
