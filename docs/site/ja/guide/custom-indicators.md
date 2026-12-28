---
title: カスタムインジケーター
description: KLineChartView でコンパイル時の Rust カスタムインジケーターを実装、登録、作成、再構成する方法を説明します。
---

# カスタムインジケーター

カスタムインジケーターは、ホストのクレートにコンパイルされる通常の Rust コードで、固定された組み込みインジケーターのセットを拡張します。定義は `IndicatorDefinition` を実装し、数値パラメーターのメタデータを提供して、増分方式の `Indicator` を構築します。ホストは特定の `KLineChartView` に定義を登録し、そこからインスタンスを作成し、後からビューを再構築せずにインスタンスのパラメーターを置き換えられます。

このページでは拡張契約を説明し、`HighLowChannelDef` の例を順に追い、ビュー API と制限を列挙します。組み込みインジケーターの動作は[インジケーター](indicators.md)で扱います。

## 位置づけ

- カスタムインジケーターはコンパイル時にホスト自身の Rust クレートへコンパイルされます。スクリプト、動的ライブラリ、ホットリロード、実行時登録プロトコルはありません。
- レジストリは 1 つの `KLineChartView` インスタンスに属し、グローバルなテーブルではありません。あるチャートに定義を登録しても別のビューからは見えません。
- 初版は数値パラメーターのみをサポートし、既存の出力プリミティブ（折れ線、ヒストグラム、円）と既存のテーマ色の意味論を再利用します。
- 登録済みインスタンスは組み込みインスタンスと同じように動作します。ペインの凡例に参加し、軸の自動範囲計算に加わり、共通のパラメーターダイアログを開き、同じビューメソッドで Y 軸にバインドされます。

## インターフェース

### IndicatorDefinition

`IndicatorDefinition` は 1 つのカスタムインジケーターのコンパイル時記述です。その `id` は `IndicatorSpec` に保存される安定した識別子で、`name` は凡例とパラメーターダイアログに表示される基本表示名（自動付加されるパラメーター接尾辞を除く）です。

| メソッド | 契約 |
|---|---|
| `id(&self) -> &str` | 安定した定義 id。128 バイト以下の空でない ASCII 識別子である必要があります。`.`、`_`、`-`、`:` が使用でき、例として `example.high-low-channel` があります。 |
| `name(&self) -> &str` | 空でない基本表示名。パラメーター値はレジストリが付加する（`NAME(p1,p2)`）ため、名前には含めません。 |
| `parameters(&self) -> &'static [IndicatorParamSpec]` | インスタンス順の数値パラメーターメタデータ。既定実装は空のスライスを返します。 |
| `build(&self, params: &IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError>` | 検証済みパラメーターから 1 つの計算インスタンスを構築します。ファクトリが値を拒否する場合は `IndicatorBuildError::Invalid` を返します。 |

### Indicator

`Indicator` は出力を記述し、それらを計算する増分ステートマシンを作成します。このトレイトは `Send + Sync` で、組み込みとカスタムの両方のインジケーターで共有されます。

| メソッド | 契約 |
|---|---|
| `outputs(&self) -> &[OutputSpec]` | 少なくとも 1 つの出力。`OutputId` は 0 から始まり連続している必要があり、出力名は空でなく一意である必要があります。 |
| `warmup(&self) -> usize` | 最初の `warmup` 本のバー（`0..warmup`）はすべての出力で欠損値を返します。 |
| `create_state(&self) -> Box<dyn IndicatorState>` | 空の状態から開始し、1 本ずつバーを進める増分状態を作成します。 |
| `recompute_all(&self, series: &Series) -> Vec<Vec<f64>>` | 出力優先順の完全な参照結果。既定実装は新しい状態から同じ増分 `step_with_turnover` と形成中用 `snapshot` を再生します。独立した数学的参照と照合したい場合にのみオーバーライドしてください。 |

### IndicatorState

`IndicatorState` は増分計算の単位です。ビューはバーごとに 1 回進め、スナップショットを使って確定済みの状態を変更せずに形成中のバーを再計算します。

| メソッド | 契約 |
|---|---|
| `step(&mut self, bar: &Bar, out: &mut [f64])` | 1 本のバーを進めます。`out.len()` は出力数に等しく、欠損値には `f64::NAN` を書き込みます。 |
| `step_with_turnover(&mut self, bar: &Bar, turnover: Option<f64>, out: &mut [f64])` | そのバーの既知の売買代金サイドカー値（省略可能）を伴って 1 本のバーを進めます。既定実装は `step` に委譲するため、売買代金を考慮しないインジケーターはオーバーライド不要です。 |
| `snapshot(&self) -> Box<dyn IndicatorState>` | 形成中のバーを再計算するために使う固定サイズの状態コピー。履歴出力配列をコピーしてはいけません。 |

### 出力と色

`OutputSpec` は 1 つの出力宣言です：`{ id: OutputId, name, draw: OutputDraw, color: OutputColor }`。`OutputId` は `outputs()` への 0 始まりのインデックスです。

- `OutputDraw::Line` は有限値を通る折れ線を描画します。
- `OutputDraw::Histogram` はゼロ基準線から測る棒を描画します。
- `OutputDraw::Circle` は有限値ごとにバー位置へ 1 つの点を描画します。

`OutputColor` は表示レイヤーが現在のテーマに対して解決します：

| 値 | 解決される色の意味 |
|---|---|
| `OutputColor::Palette(u8)` | `theme.series_palette[index % 8]` を使用します。 |
| `OutputColor::Volume` | バーが始値以上で終われば `theme.volume_up`、そうでなければ `theme.volume_down` を使用します。 |
| `OutputColor::Sign` | 値が `>= 0` なら `theme.up`、そうでなければ `theme.down` を使用します。 |
| `OutputColor::Midpoint` | 値がバーの `(high + low) / 2` 未満なら `theme.up`、そうでなければ `theme.down` を使用します。バーが欠損している場合は点をスキップします。 |
| `OutputColor::Rising` | 値が前のバーの生の出力より大きければ `theme.up`、そうでなければ `theme.down` を使用します（欠損または非有限は負の無限大として扱います）。 |

### パラメーター

`IndicatorParamSpec` は 1 つの数値パラメーターを記述します。そのフィールドテーブルはパラメーターダイアログと検証の間で共有されます：

| フィールド | 型 | 意味 |
|---|---|---|
| `label` | `&'static str` | パラメーターダイアログのフィールドラベル。空白のみは許可されません。 |
| `default` | `f64` | 新しいインスタンスと、定義プロトタイプの登録時に使われる値。 |
| `min` | `f64` | 境界を含む下限。 |
| `max` | `f64` | 境界を含む上限。 |
| `integer` | `bool` | 値とメタデータが整数である必要があるかどうか。 |

`IndicatorParamSpec::new(label, default, min, max, integer)`、`IndicatorParamSpec::integer(label, default, min, max)`、`IndicatorParamSpec::decimal(label, default, min, max)` で仕様を構築します。

- 登録時はメタデータを検証します：ラベルが空白でないこと、境界と既定値がすべて有限であること、`min <= max` であること、既定値が境界を含む範囲内にあること、整数パラメーターのメタデータが整数であること。
- インスタンスの作成または更新時はすべての値を検証します：有限であること、必要な場合は整数であること、境界を含む範囲内にあること。

### 同一性、レジストリ、エラー

| 型 | 役割 |
|---|---|
| `CustomIndicatorKey` | インスタンスキー `{ definition: IndicatorDefId, params: IndicatorParams }`。`CustomIndicatorKey::new(def_id, params)` で構築します。 |
| `IndicatorSpec` | インスタンスの同一性：`Builtin(IndicatorKey)` または `Custom(CustomIndicatorKey)`。 |
| `IndicatorDefId` | 検証済みの定義 id。`is_valid()` が ASCII 識別子ルールを検査します。 |
| `IndicatorRegistry` | ビューごとの定義テーブルで、`new`、`len`、`is_empty`、`definition`、`register`、`build` を持ちます。組み込みは列挙されません。 |
| `IndicatorDefinitionError` | 登録失敗：メタデータが `Invalid` または定義 id の `Duplicate`。登録に失敗した場合は何も保存されません。 |
| `IndicatorBuildError` | インスタンスの作成または再構成の失敗：`UnknownDefinition` またはパラメーターの `Invalid`。 |

## 定義の実装

[`crates/klinegp-gpui/examples/custom_indicator.rs`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs) のコンパイル可能な例は、ローリング高値/安値チャネルを構築します。その形はあらゆるカスタムインジケーターの推奨テンプレートです：

- 定義構造体 `HighLowChannelDef` は id `example.high-low-channel` と表示名 `CHANNEL` を返します。
- 整数パラメーターを 1 つ宣言します。名前は `Window`、既定値は `20`、境界を含む範囲は `2..=240` です。
- リポジトリの例はローカライズされたラベル `"窗口"` を使用します。下のコードブロックは言語間でコードを同一に保つため `"Window"` を使用します。ラベルはコンパイル時の `&'static str` で、そのまま表示されます。
- 計算クラス `HighLowChannel` は 3 つの出力を宣言します：`UPPER`（`Line`、`Palette(0)`）、`LOWER`（`Line`、`Palette(1)`）、`MID`（`Circle`、`Palette(2)`）。
- `warmup()` は `period - 1` を返すため、最初の `period - 1` 本のバーはウィンドウが埋まる間、欠損値を返します。
- 状態はウィンドウ長で上限を設けた `(high, low)` ペアの `VecDeque` を保持し、ウィンドウが埋まったら `UPPER`、`LOWER` とその中点を書き込みます。
- `snapshot()` は固定サイズの状態（ウィンドウとその長さ）を複製し、`recompute_all` は既定実装のままです。

```rust
use std::collections::VecDeque;

use klinegp_core::{
    Bar, Indicator, IndicatorBuildError, IndicatorDefinition, IndicatorParamSpec,
    IndicatorParams, IndicatorState, OutputColor, OutputDraw, OutputId,
    OutputSpec,
};

const DEF_ID: &str = "example.high-low-channel";
const PARAMS: [IndicatorParamSpec; 1] =
    [IndicatorParamSpec::integer("Window", 20.0, 2.0, 240.0)];

struct HighLowChannel {
    period: usize,
    outputs: Vec<OutputSpec>,
}

impl HighLowChannel {
    fn new(period: usize) -> Self {
        let outputs = vec![
            OutputSpec {
                id: OutputId(0),
                name: "UPPER".into(),
                draw: OutputDraw::Line,
                color: OutputColor::Palette(0),
            },
            OutputSpec {
                id: OutputId(1),
                name: "LOWER".into(),
                draw: OutputDraw::Line,
                color: OutputColor::Palette(1),
            },
            OutputSpec {
                id: OutputId(2),
                name: "MID".into(),
                draw: OutputDraw::Circle,
                color: OutputColor::Palette(2),
            },
        ];
        Self { period, outputs }
    }
}

struct HighLowState {
    period: usize,
    window: VecDeque<(f64, f64)>,
}

impl Indicator for HighLowChannel {
    fn outputs(&self) -> &[OutputSpec] {
        &self.outputs
    }

    fn warmup(&self) -> usize {
        self.period - 1
    }

    fn create_state(&self) -> Box<dyn IndicatorState> {
        Box::new(HighLowState {
            period: self.period,
            window: VecDeque::with_capacity(self.period),
        })
    }
}

impl IndicatorState for HighLowState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        self.window.push_back((bar.high, bar.low));
        if self.window.len() > self.period {
            self.window.pop_front();
        }
        if self.window.len() < self.period {
            out.fill(f64::NAN);
            return;
        }
        let upper = self
            .window
            .iter()
            .map(|(high, _)| *high)
            .fold(f64::NEG_INFINITY, f64::max);
        let lower = self
            .window
            .iter()
            .map(|(_, low)| *low)
            .fold(f64::INFINITY, f64::min);
        out[0] = upper;
        out[1] = lower;
        out[2] = (upper + lower) / 2.0;
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(Self {
            period: self.period,
            window: self.window.clone(),
        })
    }
}

struct HighLowChannelDef;

impl IndicatorDefinition for HighLowChannelDef {
    fn id(&self) -> &str {
        DEF_ID
    }

    fn name(&self) -> &str {
        "CHANNEL"
    }

    fn parameters(&self) -> &'static [IndicatorParamSpec] {
        &PARAMS
    }

    fn build(&self, params: &IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError> {
        let period = match params.as_slice() {
            [period] => *period,
            _ => return Err(IndicatorBuildError::invalid("expected one period")),
        };
        if !period.is_finite() || period.fract() != 0.0 || !(2.0..=240.0).contains(&period) {
            return Err(IndicatorBuildError::invalid(
                "period must be an integer between 2 and 240",
            ));
        }
        Ok(Box::new(HighLowChannel::new(period as usize)))
    }
}
```

## 登録、作成、更新

| ビューメソッド | 動作 |
|---|---|
| `register_indicator(Arc<dyn IndicatorDefinition>)` | このビューのレジストリに定義を登録します。id の重複、不正なメタデータ、拒否された既定パラメーター、既定ビルドの失敗は `IndicatorDefinitionError` を返し、何も書き込みません。登録は後で作成できるようにするだけで、既存のインジケーター、レイアウト、シーンには触れません。 |
| `create_registered_indicator(pane, key, cx)` | ペインの主軸にインスタンスを作成し、`Result<IndicatorId, IndicatorBuildError>` を返します。未知の定義、不正なパラメーター、未知のペイン、枯渇した id は、部分的なインスタンスを残さずエラーを返します。 |
| `create_registered_indicator_on_axis(pane, key, y_axis_id: Option<YAxisId>, cx)` | 上記と同じですが特定の Y 軸にバインドします（`Some` の id はその軸にバインドし、`None` または未知の軸 id は組み込みインジケーターの作成と同様に主軸へ正規化されます）。 |
| `create_registered_indicator_pane(key, insert: PaneInsert, cx)` | 新しいインジケーターペインと登録済みインスタンスをアトミックに作成し、`Result<(PaneId, IndicatorId), IndicatorBuildError>` を返します。未知の定義や不正なパラメーターは元の `IndicatorBuildError`（`UnknownDefinition` または `Invalid`）を保持し、未知の `PaneInsert::After` ターゲットやペイン/インジケーター id の枯渇は `Invalid` を返します。失敗時は部分的なペインやインスタンスを残さず、成功時はインジケーターが現在のシリーズに即座に同期します。 |
| `set_registered_indicator_params(id, key, cx)` | 既存のカスタムインスタンスのパラメーターを置き換え、`Result<bool, IndicatorBuildError>` を返します。同じ定義のみを受け付け、同一のパラメーターは `Ok(false)` を返します。 |
| `indicator_registry()` | ビューの `IndicatorRegistry` への参照を返し、ホストが `len`、`is_empty`、登録済み定義を確認できるようにします。 |

- 成功時、`set_registered_indicator_params` は現在のシリーズからランタイムを再構築し、増分状態をリセットし、ペイン、軸バインディング、出力の可視性を保持し、そのインスタンスのパラメーターダイアログを閉じて再描画を要求します。不正なパラメーター、異なる定義 id、未知のインジケーターはエラーを返し、古いインスタンスを変更しません。
- 登録済みインスタンスは組み込みの凡例、出力切り替え、パラメーターダイアログの入口、Y 軸バインディングを再利用します。ダイアログの確認時、編集値はレジストリに渡され、`IndicatorParamSpec` メタデータ（有限性、整数制約、範囲）に対して検証されます。失敗時はダイアログを開いたままにしてエラーを表示し、古いインスタンスは変更されません。
- レジストリは現在のビューのみに影響します。他のビューは独自の定義とインスタンスを保持します。

```rust
use std::sync::Arc;

use klinegp_core::{CustomIndicatorKey, PaneId};

let indicator_id = chart.update(cx, |view, cx| {
    // The registry belongs to this view; registering the same id twice is an error.
    view.register_indicator(Arc::new(HighLowChannelDef))
        .expect("valid custom indicator definition");

    let id = view
        .create_registered_indicator(
            PaneId(0),
            CustomIndicatorKey::new("example.high-low-channel", [20.0]),
            cx,
        )
        .expect("registered definition and valid parameters");

    // Update the parameters outside the dialog; only the same definition is accepted.
    let changed = view
        .set_registered_indicator_params(
            id,
            CustomIndicatorKey::new("example.high-low-channel", [40.0]),
            cx,
        )
        .expect("same definition with valid parameters");
    assert!(changed);

    assert_eq!(view.indicator_registry().len(), 1);
    id
});
```

## 制限

- 数値パラメーターのみで、文字列、真偽値、列挙型のパラメーター型はありません。
- 出力は `OutputDraw::Line`、`OutputDraw::Histogram`、`OutputDraw::Circle` と既存の `OutputColor` の意味論に限られます。カスタム描画プリミティブはサポートされません。
- インジケーターは現在のチャートシリーズのみを読み取ります。銘柄や期間をまたぐ計算はできず、省略可能な売買代金サイドカーが唯一の追加入力です。
- カスタムインジケーターはコンパイル時の Rust のみです：スクリプト言語、DSL、Python はなく、動的ライブラリ、ホットリロード、カスタムグラフィックプリミティブ、サードパーティのシリアライゼーションプロトコルもありません。
- レジストリは `KLineChartView` ごとに分離されています。共有のグローバルレジストリはなく、ビュー同士は同期されません。
- カスタムインジケーターは永続化されません。インジケーターレイアウト、パラメーター、可視性はメモリ内に残り、保存はホストの責務です。

## 関連リンク

- [インジケーター](indicators.md) — 27 種類の組み込みインジケーター、凡例、出力切り替え、パラメーターダイアログ。
- [View API リファレンス](api-view.md) — インジケーター管理と Y 軸バインディングのグループ別メソッド表。
- [はじめに](getting-started.md) — クレートをインストールし、`custom_indicator` の例を実行します。
