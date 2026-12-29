---
title: インジケーター
description: 27 種類の組み込みインジケーターの既定パラメーターと出力、凡例の切り替え、パラメーターダイアログ、Y 軸へのバインドを説明します。
---

# インジケーター

KLineGP は 27 種類の組み込みインジケーターと、カスタムインジケーター向けのコンパイル時 Rust 拡張パスを提供します。すべてのインジケーターは特定の `PaneId` にバインドされたインスタンスで、現在のチャートシリーズを読み取り、そのペイン内に出力を描画し、独自の凡例エントリ、出力可視性フラグ、パラメーターダイアログを持ちます。このページでは既定値と出力付きの組み込みカタログを示したうえで、インスタンスの作成、管理、パラメーター設定、Y 軸へのバインドを扱います。

## 位置づけ

- `ChartConfig::default()` は 4 ペインの分析レイアウトを使用し、5 つのインジケーターインスタンスをバインドします：メイン価格ペイン（`PaneId(0)`）に MA(20) と MA(60)、出来高ペインに VOL、MACD ペインに MACD(12, 26, 9)、RSI ペインに RSI(6, 12, 24)。
- `ChartConfig::single_pane()` は 1 ペイン、インジケーターなしで開始します。
- インジケーターは現在のチャートシリーズのみから計算されます。他の銘柄や期間には及びません。シリーズを切り替えると、すべてのインスタンスが新しいデータに対して再構築されます。
- インジケーターインスタンスはチャートビューごとです。組み込みセットは固定で、カスタムインジケーターは `KLineChartView` ごとに Rust で登録し、同じビュー API で作成します。

## コア概念

| 型 | 役割 |
|---|---|
| `IndicatorKind` | 27 種類の組み込み種別の列挙。`IndicatorKind::ALL` は表の順ですべてを列挙し、`default_params()` は既定のパラメーター配列を返し、`name()` は短い表示名（`MA`、`BOLL`、`MACD`、...）を返し、`param_count()` と `param_labels_for(locale)` はパラメーターを記述します。 |
| `IndicatorParams` | 順序付きの `f64` パラメーター配列。 |
| `IndicatorKey` | `{ kind: IndicatorKind, params: IndicatorParams }`。`IndicatorKey::new(kind, params)`（検証なし）、`IndicatorKey::default_for(kind)`、または `IndicatorKey::ma(20)`、`IndicatorKey::macd(12, 26, 9)`、`IndicatorKey::rsi(&[6, 12, 24])` のような省略コンストラクタで構築します。`validate()` は個数、有限性、整数制約、範囲、関係を検査します。`display_name()` は `MACD(12,26,9)` のようなラベルを整形します。 |
| `IndicatorId` | ビュー/`IndicatorSet` が割り当てる `u32` 識別子（`pub struct IndicatorId(pub u32)`）。 |
| `IndicatorBinding` | 初期バインドエントリ：`{ id, pane, key, y_axis_id }`。ビュー構築時に消費されます。 |
| `IndicatorSpec` | インスタンスの同一性：`Builtin(IndicatorKey)` または `Custom(CustomIndicatorKey)`。 |
| `IndicatorSet` | ビューが保持するセット：エントリ、出力の可視性、パラメーターキー。`view.indicators()` で読み取ります（`len`、`entries`、`entry(id)`、`spec(id)`、`builtin_key(id)`、`is_visible(id, output)`）。 |
| `Indicator` | 計算定義：`outputs()`（`OutputSpec` のリスト）、`warmup()`、`create_state()`、および既定の `recompute_all()`。 |
| `IndicatorState` | 増分ステートマシン：`step(&Bar, &mut [f64])`、省略可能な `step_with_turnover`、固定サイズの `snapshot()`。 |
| `OutputSpec` | 1 つの出力：`id: OutputId`、`name`、`draw: OutputDraw`、`color: OutputColor`。 |

`create_indicator(&IndicatorKey) -> Option<Box<dyn Indicator>>` は有効なキーから単体の組み込みインジケーターを構築します（不正なキーは `None` を返します）。ビュー API も内部で同じ検証を使うため、不正なキーがインスタンスを作成したり置き換えたりすることはありません。

## 組み込みインジケーター

この表は `IndicatorKind::ALL` の順ですべての 27 種別を列挙します。既定パラメーターは `IndicatorKind::default_params()` の順に、その位置の `param_labels_for` ラベル付きで示します。出力は出力インデックスの順です。

| Kind | 名前 | 既定パラメーター | 出力（プリミティブ） |
|---|---|---|---|
| `Ma` | MA | `[20]`（期間） | `MA`（折れ線） |
| `Ema` | EMA | `[20]`（期間） | `EMA`（折れ線） |
| `Vol` | VOL | `[]` | `VOL`（ヒストグラム、Volume 色） |
| `Macd` | MACD | `[12, 26, 9]`（ファスト、スロー、シグナル） | `DIF`（折れ線）、`DEA`（折れ線）、`MACD`（ヒストグラム、Sign 色） |
| `Boll` | BOLL | `[20, 2]`（期間、倍率） | `MID`、`UPPER`、`LOWER`（折れ線） |
| `Kdj` | KDJ | `[9, 3, 3]`（期間、K 平滑、D 平滑） | `K`、`D`、`J`（折れ線） |
| `Rsi` | RSI | `[6, 12, 24]`（期間 1、期間 2、期間 3） | `RSI6`、`RSI12`、`RSI24`（折れ線、名称はパラメーターに依存） |
| `Sma` | SMA | `[12, 2]`（期間、ウェイト） | `SMA`（折れ線） |
| `Bbi` | BBI | `[3, 6, 12, 24]`（期間 1、期間 2、期間 3、期間 4） | `BBI`（折れ線） |
| `Bias` | BIAS | `[6, 12, 24]`（期間 1、期間 2、期間 3） | `BIAS6`、`BIAS12`、`BIAS24`（折れ線、名称はパラメーターに依存） |
| `Brar` | BRAR | `[26]`（期間） | `BR`、`AR`（折れ線） |
| `Cci` | CCI | `[20]`（期間） | `CCI`（折れ線） |
| `Dmi` | DMI | `[14, 6]`（期間、ADX 期間） | `PDI`、`MDI`、`ADX`、`ADXR`（折れ線） |
| `Cr` | CR | `[26, 10, 20, 40, 60]`（期間、MA1 期間、MA2 期間、MA3 期間、MA4 期間） | `CR`、`MA1`、`MA2`、`MA3`、`MA4`（折れ線） |
| `Psy` | PSY | `[12, 6]`（期間、MA 期間） | `PSY`、`MAPSY`（折れ線） |
| `Dma` | DMA | `[10, 50, 10]`（期間 1、期間 2、MA 期間） | `DMA`、`AMA`（折れ線） |
| `Trix` | TRIX | `[12, 9]`（期間、MA 期間） | `TRIX`、`MATRIX`（折れ線） |
| `Obv` | OBV | `[30]`（MA 期間） | `OBV`、`MAOBV`（折れ線） |
| `Vr` | VR | `[26, 6]`（期間、MA 期間） | `VR`、`MAVR`（折れ線） |
| `Wr` | WR | `[6, 10, 14]`（期間 1、期間 2、期間 3） | `WR1`、`WR2`、`WR3`（折れ線） |
| `Mtm` | MTM | `[12, 6]`（期間、MA 期間） | `MTM`、`MAMTM`（折れ線） |
| `Sar` | SAR | `[2, 2, 20]`（開始加速係数、加速ステップ、最大加速係数） | `SAR`（円、Midpoint 色） |
| `Ao` | AO | `[5, 34]`（短期期間、長期期間） | `AO`（ヒストグラム、Rising 色） |
| `Roc` | ROC | `[12, 6]`（期間、MA 期間） | `ROC`、`MAROC`（折れ線） |
| `Pvt` | PVT | `[]` | `PVT`（折れ線） |
| `Emv` | EMV | `[14, 9]`（期間、MA 期間） | `EMV`、`MAEMV`（折れ線） |
| `Avp` | AVP | `[]` | `AVP`（折れ線） |

`IndicatorKey::validate` が強制するパラメーターのルール：

- `Ma`、`Ema`：期間は `1..=1000` の整数。`Vol`：パラメーターなし。`Pvt`、`Avp`：パラメーターなし。
- `Macd`：3 つのパラメーターはすべて `1..=1000` の整数で、`fast < slow`。
- `Boll`：期間は `2..=1000` の整数、倍率は `0.1..=10.0` の有限小数。
- `Kdj`、`Rsi`：3 つの整数で、それぞれ `1..=1000`。
- `Sma`：期間とウェイトは `1..=1000` の整数で、ウェイトは期間を超えてはなりません。
- `Ao`：短期と長期の期間は `1..=1000` の整数で、短期は長期より小さくなければなりません。
- `Sar`：3 つの有限小数で `0.01..=100.0`、開始係数は最大係数を超えてはなりません。
- 残りの期間系パラメーター（`Bbi`、`Bias`、`Brar`、`Cci`、`Dmi`、`Cr`、`Psy`、`Dma`、`Trix`、`Obv`、`Vr`、`Wr`、`Mtm`、`Roc`、`Emv`）は `1..=1000` の整数です。

出力の描画プリミティブは `OutputDraw::Line`（折れ線）、`OutputDraw::Histogram`（ゼロ基準線からの棒）、`OutputDraw::Circle`（バー位置に有限値ごとに 1 つの点）です。色は表示レイヤーが現在のテーマに対して解決します：

- `OutputColor::Palette(i)` は `theme.series_palette[i % 8]` を使用します。
- `OutputColor::Volume` は、バーの終値が始値以上なら `theme.volume_up`、そうでなければ `theme.volume_down` を使用します。
- `OutputColor::Sign` は、値が `>= 0` なら `theme.up`、そうでなければ `theme.down` を使用します。
- `OutputColor::Midpoint` は、値がバーの `(high + low) / 2` 未満なら `theme.up`、そうでなければ `theme.down` を使用します。バーが存在しない場合は点をスキップします。
- `OutputColor::Rising` は、値が前のバーの生の出力より大きければ `theme.up`、そうでなければ `theme.down` を使用します（前の値が存在しないか非有限の場合は負の無限大とみなします）。したがって最初のバーは上昇として色付けされます。

## ビューでのインスタンス追加と管理

| メソッド | 動作 |
|---|---|
| `create_indicator(pane, key, cx) -> Option<IndicatorId>` | ペインの主軸にインスタンスを作成します。不正なキーや未知のペインでは状態を変更せずに失敗します（`None` を返します）。 |
| `create_indicator_on_axis(pane, key, y_axis_id: Option<YAxisId>, cx) -> Option<IndicatorId>` | 同様ですが特定の Y 軸にバインドします。未知の軸 id は主軸に正規化されます。 |
| `remove_indicator(id, cx) -> bool` | インスタンスとその凡例/自動範囲バインドを削除します。メイン以外のペインにインジケーターが残っていない場合、そのペインも削除されます（メインペインは常に保持されます）。 |
| `create_indicator_pane(key, insert: PaneInsert, cx) -> Option<(PaneId, IndicatorId)>` | `create_indicator` と同様に組み込みキーを検証してから、新しいインジケーターペインとそのインスタンスをアトミックに作成します。`PaneInsert::After(pane)` は既存のペインの後ろに挿入し（未知のターゲットでは失敗）、`PaneInsert::End` はレイアウトの末尾に追加します。新しいペインは既定で高さ比率 0.16 と 1 つの右側線形軸を持ち、インジケーターは現在のシリーズに即座に同期してその新しいペインに属します。失敗時は何も変わりません。 |
| `remove_pane(pane, cx) -> bool` | メイン以外のペインをそのインジケーターとともに削除します。メインまたは未知の id では `false`。残りのペイン id は振り直されず、`remove_indicator` の自動削除規則（メイン以外のペインにインジケーターが残っていなければそのペインも削除）は維持されます。 |
| `indicators() -> &IndicatorSet` | 現在のエントリ、パラメーターキー、出力、出力ごとの可視性を読み取ります。 |
| `toggle_indicator_output(id, output_index, cx) -> bool` | 1 つの出力の可視性を反転します。凡例でその出力をクリックするのと同じです。 |

```rust
let id = view
    .create_indicator(
        PaneId(1),
        IndicatorKey::default_for(IndicatorKind::Macd),
        cx,
    )
    .expect("valid key and existing pane");

// Toggle the visibility of output index 1 (DEA), then change the parameters.
view.toggle_indicator_output(id, 1, cx);
view.set_indicator_key(id, IndicatorKey::macd(8, 21, 5), cx);

// Removing the last indicator of a non-main pane also removes that pane.
view.remove_indicator(id, cx);
```

新しいインスタンスは現在のシリーズに対して直ちに同期され、すべての出力は最初から表示されます。`create_indicator` / `create_indicator_on_axis` は選択、アクティブな描画ツール、ビューポートを変更しません。

## 凡例、出力、パラメーター

- **凡例：** 各ペインはインジケーターの短い名前（`MA(20)`、`MACD(12,26,9)`、`VOL`、...）を出力とともに表示します。出力エントリをクリックするとその出力が切り替わり、`toggle_indicator_output` の呼び出しと同等です。非表示の出力は描画時およびペインの軸の自動スケーリング時にスキップされます。十字カーソルをチャート上に置くと、表示中の各出力にホバー中のバーの値が追加されます（例：`MA(20): 1203.45`、`DIF: 0.153`）。値はバーに追従し、ポインターが外れるとラベルのみに戻ります。ウォームアップ中、欠損、範囲外のバーでは値を表示しません。
- **パラメーターダイアログ：** `open_param_dialog(id, cx)` は組み込みまたは登録済みカスタムインスタンスのダイアログを開きます（未知の id や `Vol` のようなパラメーターのないインジケーターでは `false` を返します）。`confirm_param_dialog(cx)` は編集値を検証して適用します（不正な値ではダイアログを開いたままにしエラーを表示します）。`cancel_param_dialog(cx)` は変更なしで閉じます。`param_dialog()` は現在のダイアログ状態、または `None` を返します。
- **ダイアログ外でのパラメーター更新：** `set_indicator_key(id, key, cx)` はダイアログ外でパラメーターキーを置き換えます。新しいキーを検証し、ランタイムを再構築し、現在のシリーズと同期し、既存の出力可視性を保持し（新しい出力は既定で表示）、そのインスタンスのダイアログが開いていれば閉じます。不正なキーや未知の id は `false` を返し、古いインスタンスを変更しません。

## Y 軸へのバインド

`set_indicator_axis(id, y_axis_id: Option<YAxisId>, cx)` はインスタンスをそのペインの Y 軸にバインドします。`None` はペインの主軸（最初に構成された軸、既定では右側の線形軸）を意味し、未知の軸 id は `None` に正規化されます。このバインドはシーンキャッシュを無効にして再描画を要求するだけで、インジケーターデータを再計算しません。複数軸のレイアウトとカスタム軸の構成は [View API リファレンス](api-view.md) の軸 API で説明しています。

## カスタムインジケーター

カスタムインジケーターはホストのクレートにコンパイルされる通常の Rust コードで、ビューごとに登録されます。スクリプト、動的ライブラリ、ホットリロードは関与しません。

- `IndicatorDefinition` は安定した `id()`（128 バイトまでの非空 ASCII。`.`、`_`、`-`、`:` を使用可能）、表示用の `name()`、`parameters() -> &'static [IndicatorParamSpec]`、および `build(&IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError>` を提供します。
- `IndicatorParamSpec::integer(label, default, min, max)` と `IndicatorParamSpec::decimal(label, default, min, max)` は数値パラメーターを記述します（境界を含む範囲、有限のメタデータ、範囲内の既定値）。
- `Indicator` は `outputs()`（`OutputSpec` の `draw` は `OutputDraw::Line` / `Step` / `Histogram` / `Circle` / `Band` と `OutputColor` セマンティクス）、`warmup()`、`create_state()`（`IndicatorState` は `next(&IndicatorInput)` の増分更新と任意の `compute_batch` 並列計算に対応）を提供します。
- `IndicatorRegistry` は `KLineChartView` に登録された定義を保持します。`register_indicator(Arc<dyn IndicatorDefinition>)` はメタデータを検証し、既定パラメーターでプロトタイプを構築し、出力を検証してから保存します。重複や不正な定義は拒否されます。
- 登録後、`create_registered_indicator(pane, CustomIndicatorKey::new(id, params), cx)` または `create_registered_indicator_on_axis(pane, key, y_axis_id, cx)` でインスタンスを作成します。どちらも `Result<IndicatorId, IndicatorBuildError>` を返し、失敗時に部分的なインスタンスを残しません。登録済みインスタンスは組み込みとまったく同じように凡例の出力切り替え、パラメーターダイアログ、Y 軸バインドを再利用します。`set_registered_indicator_params(id, key, cx)` は既存のカスタムインスタンスのパラメーターを更新します（同じ定義のみ。他の定義、不正なパラメーター、未知の id はエラーを返し古いインスタンスを保持します）。
- `indicator_registry()` は現在のビューのレジストリを返します。登録はそのビューにのみ影響し、既存のインジケーター、レイアウト、シーンを変更しません。
- 各 View の `IndicatorRegistry` に加え、`IndicatorCatalogBuilder` で作った読み取り専用の `IndicatorCatalog` を `view.set_indicator_catalog(Some(Arc<IndicatorCatalog>))` で View 間に共有できます（ローカルレジストリ優先）。`Step` は階段線、`Band { other }` は 2 境界のバンド塗りつぶしを提供し、`set_indicator_output_style` は出力ごとの色・線幅を上書きし、`view.indicator_snapshots()` は直列化可能な仕様・アックスバインド・表示状態・スタイルをキャプチャします（現状はキャプチャのみで復元 API はなし）。詳細は[カスタムインジケーター](custom-indicators.md)を参照してください。

```rust
let id = chart.update(cx, |view, cx| {
    view.register_indicator(Arc::new(HighLowChannelDef))
        .expect("valid custom definition");
    view.create_registered_indicator(
        PaneId(0),
        CustomIndicatorKey::new("example.high-low-channel", [20.0]),
        cx,
    )
    .expect("registered key")
});
```

完全なコンパイル可能な例（定義、状態、登録、ウィンドウ設定）は [`crates/klinegp-gpui/examples/custom_indicator.rs`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs) にあります。

## 制限

- 数値パラメーターのみで、文字列、真偽値、列挙型のパラメーターはありません。
- 出力の描画は `OutputSpec` プリミティブ（Line、Step、Histogram、Circle、Band）を使い、`Band` は 2 本の `Line`/`Step` 境界間を塗りつぶします。任意の描画コールバックはありません。
- インジケーターは現在のチャートシリーズのみを読み取ります。銘柄や期間をまたぐ計算はなく、省略可能な売買代金サイドカー以外のデータソースもありません。
- カスタムインジケーターはコンパイル時の Rust のみです。スクリプト、DSL、Python はなく、動的ライブラリ、ホットリロード、カスタムプリミティブ、サードパーティのシリアライゼーションプロトコルもありません。
- 組み込みセットは 27 種別に固定されています。カスタム種別は `CustomIndicatorKey` で扱い、`IndicatorKind` には追加されません。
- インジケーターと出力の表示状態はメモリ上にあります。`view.indicator_snapshots()` でホストが保存するためにキャプチャでき（現バージョンはキャプチャのみ、ワークスペース永続化は将来のバージョン）、復元はホスト側で行います。

## 関連リンク

- [はじめに](getting-started.md) — クレートをインストールし、最初のウィンドウを開く。
- [機能](capabilities.md) — 公開インターフェースの全体と既知の境界。
- [描画とオーバーレイ](overlays.md) — ペインとスタイルモデルを共有する描画レイヤー。
- [View API リファレンス](api-view.md) — インジケーター管理と Y 軸のグループ別メソッド表。
