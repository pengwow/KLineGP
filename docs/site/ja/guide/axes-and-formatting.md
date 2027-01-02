---
title: 軸とフォーマット
description: ペインごとの複数 Y 軸、価格スケールモード、軸レイアウトオプション、表示精度とタイムゾーン、目盛りと tooltip のフォーマッターを説明します。
---

# 軸とフォーマット

すべてのペインは順序付きの Y 軸リストと共有の下部時間軸を 1 つ持ちます。ペインは主軸に加えて、どちらかの側に外部軸または内部軸を追加して表示でき、それぞれが独自の価格スケールモード、方向、固定範囲を持ちます。フォーマットはその上に重なります：`DisplayOptions` は精度、桁区切り、末尾ゼロを制御し、チャート単位の `ChartTimeZone` がタイムスタンプごとに時間軸ラベル、バブル、tooltip の時刻を制御し、省略可能なコールバックが軸の目盛りラベルと OHLC tooltip の行を置き換えます。

## 複数の Y 軸

`YAxis` 値は 1 つの軸を構成します。ペインは描画順に `y_axes` へ保存します。

| フィールド | 型 | 意味 |
|---|---|---|
| `id` | `YAxisId` | ペイン内で安定した識別子。`YAxisId::PRIMARY` は `YAxisId(0)` で既定です。 |
| `side` | `YAxisSide` | `Left` または `Right`。外部軸では側を選び、内部軸ではラベル帯を載せる描画領域の辺を選びます。 |
| `inside` | `bool` | 外部の幅を確保せず、描画領域内のラベル帯に軸を描画します。 |
| `mode` | `PriceScaleMode` | 価格マッピングモード：`Linear`、`Log`、`Percent`。 |
| `reverse` | `bool` | `true` のとき縦方向の価格方向を反転します（高い価格ほど下に表示されます）。 |
| `range` | `AxisRange` | `Auto` または固定の生価格範囲。 |

`YAxis::right_linear()` は既定で、既定レイアウトが作成するすべてのペインのテンプレートです：id `YAxisId::PRIMARY`、side `Right`、外部（`inside = false`）、`Linear`、`reverse = false`、`AxisRange::Auto`。`YAxis::new(id, side, mode)` は指定した id、side、mode 以外は同じ既定値で追加の軸を作成します。`with_inside`、`with_reverse`、`with_range`、`with_auto_range` をチェーンして調整します。

## 軸の意味論

- 1 つのペイン内では `y_axes` の最初の項目が主軸です。`None` でバインドされたインジケーター、または存在しない id にバインドされたインジケーターはその主軸にフォールバックします。
- `inside = true` の軸は描画領域内のラベル帯だけを占有し、描画領域の幅を縮めません。
- 同じ側の各外部軸は、設定された Y 軸幅をそれぞれ占有します。左側と右側の外部軸はそれぞれ自分の側の幅を消費します。
- 軸レイアウトは、軸、バインディング、モード、レイアウトオプションのいずれかが変わるたびに再解決されます。インジケーターのバインディングは軸定義とは別に保存されます。

## 軸の範囲

- `AxisRange` には `Auto`（既定）と `Fixed { min, max }` の 2 形式があります。Auto は可視のバインド済みデータからスケールし、Fixed は与えられた生価格ドメインを使い自動範囲計算を無効にします。
- 固定範囲は両方の境界が有限で `min < max` のときだけ有効です。それ以外の固定範囲は `Auto` にフォールバックします。
- 固定範囲と `PriceScaleMode::Log` の組み合わせでは、さらに `min > 0` が必要です。
- `Percent` は正の基準価格を得るために自動スケーリングを実行し、その結果のスケールに固定の下限と上限を適用します。

## 価格スケールモード

| モード | マッピングとラベルの意味論 |
|---|---|
| `PriceScaleMode::Linear` | 生価格を描画領域の高さに線形にマッピングします。目盛りと tooltip には生価格を表示します。 |
| `PriceScaleMode::Log` | 価格の自然対数を線形にマッピングします。0 以下の価格はマッピングできず、固定範囲には `min > 0` が必要です。 |
| `PriceScaleMode::Percent` | 位置マッピングは `Linear` と同じです。`reference_price` は最初の可視バーの終値で、パーセントラベルと変換に使われます。 |

`ChartConfig.price_scale_mode` はメインペインの主軸のモードを上書きします。それ以外の軸は各自の `YAxis.mode` を使い続けます。非主軸や別ペインの軸を変更するには `update_y_axis` を使用します。

## 軸のビュー API

| メソッド | 動作 |
|---|---|
| `y_axes(pane)` | ペインの設定済み Y 軸を描画順で返します。最初が主軸です。未知のペインでは `None`。 |
| `y_axis(pane, axis_id)` | 安定した id で設定済みの軸を 1 つ検索します。 |
| `y_axis_layouts(pane)` | 最新レイアウトにおけるペインの全軸の解決済み矩形。初回レイアウト前や未知のペインでは `None`。 |
| `axis_scales(pane)` | 直近に構築されたシーンによる軸ごとの解決済み価格スケール。何も構築されていない場合やシーンキャッシュが古い場合は `None`。 |
| `price_scale(pane)` | ペインの主軸の解決済み `PriceScale`。 |
| `add_y_axis(pane, axis, cx)` | 実行時に軸を追加します。id の重複や未知のペインは `false` を返します。`y_axes` が空だった場合、新しい軸が主軸になります。 |
| `update_y_axis(pane, axis, cx)` | 同じ id の軸を置き換えます。未知の id や同じ値は `false` を返します。 |
| `remove_y_axis(pane, axis_id, cx)` | 軸を 1 つ削除します。削除された軸に明示的にバインドされたインジケーターは主軸（`None`）にリセットされます。主軸を削除すると、`None` バインディングは新しい最初の軸に自動で従います。軸が残らない場合、ペインは再び暗黙の `YAxisId::PRIMARY` を使用します。 |
| `set_indicator_axis(id, y_axis_id, cx)` | インジケーターをそのペインの 1 つの軸にバインドします。`None` や未知の id は主軸を意味します。バインディングが変わらない場合は `false` を返します。 |
| `convert_to_pixel_on_axis(pane, axis_id, data_index, price)` | 連続データインデックスと生価格を、指定した軸を使ってシーンローカルの論理ピクセルに変換します。未知軸へのフォールバックはありません。未知の軸、未描画のシーン、無効化されたキャッシュ、非有限入力は `None` を返します。 |
| `convert_timestamp_to_pixel_on_axis(pane, axis_id, timestamp_ms, price)` | 指定した軸で UTC ミリ秒のタイムスタンプから始める同じ変換を行います。 |
| `convert_from_pixel_on_axis(pane, axis_id, position)` | 指定した軸での逆変換です。 |

`*_on_axis` 変換はその軸の解決済みスケールを使用するため、`reverse` と固定範囲は返される y 座標に反映されます。通常の `convert_to_pixel` と `convert_from_pixel` は常にペインの主軸を使用します。

## 軸レイアウトオプション

`AxisLayoutOptions` はレイアウト解決で使う 3 つの共有寸法を保持します。既定値はレイアウト定数です：

| フィールド | 型 | 既定の定数 |
|---|---|---|
| `x_axis_height` | `f64` | `DEFAULT_TIME_AXIS_HEIGHT`（28 論理 px） |
| `y_axis_width` | `f64` | `DEFAULT_PRICE_AXIS_WIDTH`（76 論理 px） |
| `gap` | `f64` | `DEFAULT_PANE_GAP`（0 論理 px） |

- `AxisLayoutOptions::new(x_axis_height, y_axis_width, gap)` は検証なしで値を作成します。`is_valid()` は 3 つすべてが有限かつ非負であることを要求します（0 は有効です）。
- `with_x_axis_height`、`with_y_axis_width`、`with_gap` をチェーンして個々のフィールドを調整します。
- `axis_layout_options()` は現在のオプションを読み取り、`set_axis_layout_options(options, cx)` はそれらをアトミックに置き換えます。不正な値や変わらない値は、レイアウト、キャッシュ、状態を変更せずに `false` を返します。成功した呼び出しは最新の利用可能な矩形でレイアウトを再解決し、再描画を要求します。
- `x_axis_height` は下部時間軸で共有され、`y_axis_width` は各外部価格軸の幅、`gap` は隣接するペインを分離します。

## 表示オプション

`DisplayOptions` は数値とタイムゾーン接尾辞の表示を制御し、`Copy` のままです。既定値は `price_precision = None`、`volume_precision = None`、`group_thousands = true`、`trim_trailing_zeros = true`、`show_timezone_suffix = false` です。タイムゾーンの規則は `DisplayOptions` ではなくチャート単位の `ChartTimeZone` にあります。削除された `timezone` フィールドと `format_tooltip_time` メソッドの移行方法は[バージョンと互換性](migration.md)を参照してください。

| フィールド | 型 | 既定値 | 意味 |
|---|---|---|---|
| `price_precision` | `Option<u8>` | `None` | `None` は目盛り間隔または tooltip の値から 2..=12 桁の小数を適応させます。`Some` はその桁数を強制し、`0..=MAX_PRICE_PRECISION` にクランプします。 |
| `volume_precision` | `Option<u8>` | `None` | `None` は従来の小数点以下 2 桁の出来高形式を維持します。`Some` はその桁数を強制し、`0..=MAX_PRICE_PRECISION` にクランプします。 |
| `group_thousands` | `bool` | `true` | 整数部分にのみ `,` の桁区切りを挿入します。 |
| `trim_trailing_zeros` | `bool` | `true` | 末尾の小数ゼロと末尾の小数点を折り畳みます。 |
| `show_timezone_suffix` | `bool` | `false` | tooltip の時刻に解決されたタイムゾーンラベル（例：` UTC+8`、DST 切替をまたぐ場合は ` UTC-5` / ` UTC-4`）を追加します。 |

精度フィールドはどちらも `0..=MAX_PRICE_PRECISION`（12）にクランプされます。たとえば `Some(255)` は 12 桁で整形されます。`SymbolMeta` はグローバルの `DisplayOptions` より優先され、銘柄側の精度が未設定ならグローバル値にフォールバックします。`DisplayOptions::with_symbol_meta(meta)` が唯一の結合入口で、`meta.price_precision.or(display.price_precision)` と `meta.volume_precision.or(display.volume_precision)` を適用します。ビューは現在の銘柄メタデータを実効表示オプションに結合するため、ホストは通常どちらか一方を設定し、手動で組み合わせる必要はありません。

## チャートのタイムゾーン

タイムゾーンは `DisplayOptions` のフィールドではなく、チャート単位の `ChartTimeZone` です。`DisplayOptions` は `Copy` のままです。`ChartTimeZone` は `Clone` ですが `Copy` ではなく、固定オフセット（`ChartTimeZone::fixed(offset)`）とホストのリゾルバー（`ChartTimeZone::resolver(Arc<dyn TimeZoneResolver>)`）の 2 形式があります。`ChartTimeZone::default()` は `ChartTimeZone::fixed(TimeZoneOffset::UTC)` です。

| メソッド | 動作 |
|---|---|
| `fixed(offset)` | `TimeZoneOffset` を包み、すべてのタイムスタンプを同じオフセットとして解決します。 |
| `resolver(Arc<dyn TimeZoneResolver>)` | ホストのリゾルバーでタイムスタンプごとに解決します。 |
| `iana(identifier)` | feature で有効になるコンストラクター。`Result<ChartTimeZone, IanaTimeZoneError>` を返し、`iana-timezone` feature が必要です。 |
| `offset_at(utc_ms)` | その UTC タイムスタンプで解決された `TimeZoneOffset`。 |
| `label_at(utc_ms)` | そのタイムスタンプの表示ラベル。固定ゾーンならオフセットラベル、リゾルバーなら `label_at` の結果。 |
| `format_tooltip_time(ts_ms, show_suffix)` | そのゾーンで `YYYY-MM-DD HH:mm` に整形し、`show_suffix` が真なら空白と `label_at(ts_ms)` を付けます。 |
| `fixed_offset()` | 固定ゾーンでは `Some(TimeZoneOffset)`、リゾルバーでは `None` を返します。 |
| `identifier()` | 利用可能ならリゾルバーの IANA 識別子を返します。固定ゾーンと識別子のないカスタムリゾルバーでは `None` です。 |

`TimeZoneResolver` はホストが実装する trait（`Send + Sync + 'static`）です：`offset_at(&self, utc_ms: i64) -> TimeZoneOffset` は必須、`label_at(&self, utc_ms: i64) -> String` は既定でオフセットラベルを返し、`identifier(&self) -> Option<&str>` の既定値は `None` です。リゾルバーは整形時に表示するタイムスタンプごとに 1 回問い合わせるため、決定的で軽量にしてください。ライブラリはシステムのタイムゾーンや現在時刻を読みません。`TimeZoneOffset` は返すオフセットが `-840..=840` 内であることを保証します。

時間軸の目盛りラベル、十字カーソルの時間軸バブル、OHLC tooltip の時刻、`show_timezone_suffix` のラベル、`TimeLabelContext.timezone` はすべて、表示対象の bar／目盛りのタイムスタンプで解決されます。したがって可視範囲が DST の切替をまたぐ場合、両側がそれぞれのオフセットで整形されます：`America/New_York` では 2024-03-10 07:00Z に `UTC-5` から `UTC-4` へ切り替わり（ローカル表示は 01:xx の次が 03:xx で 02:xx を飛ばします）、2024-11-03 06:00Z に `UTC-4` から `UTC-5` へ戻ります（ローカルの 01:xx 時間帯が連続する 2 つの UTC 時間で繰り返されます。bar は各自のタイムスタンプを保ち、重複削除や並べ替えは行いません）。`Period::Day1` 以上のラベルは各 bar 自身のタイムスタンプのローカル日付を使います。

### IANA タイムゾーンと DST

省略可能な `iana-timezone` feature は `klinegp-core`、`klinegp-gpui`、`klinegp-tui`、`klinegp` で既定無効です。有効にすると `jiff 0.2.46` に同梱されたタイムゾーンデータベースを使い、`IanaTimeZone`、`IanaTimeZoneError`、`ChartTimeZone::iana(identifier)` を追加します。システムの zoneinfo やネットワークは使用せず、既定ビルドは `jiff` をコンパイルも依存もしません。

```toml
[dependencies]
klinegp = { version = "0.8.0", features = ["iana-timezone"] }
# 計算カーネルのみの場合：
# klinegp-core = { version = "0.8.0", features = ["iana-timezone"] }
```

```rust
use klinegp::{ChartConfig, ChartTimeZone, DisplayOptions};

let zone = ChartTimeZone::iana("America/New_York")?;
let options = DisplayOptions {
    show_timezone_suffix: true,
    ..DisplayOptions::default()
};
// 06:45Z = ローカル 01:45（UTC-5）、07:00Z = ローカル 03:00（UTC-4）。
assert_eq!(zone.format_tooltip_time(1_710_053_100_000, options.show_timezone_suffix), "2024-03-10 01:45 UTC-5");
assert_eq!(zone.format_tooltip_time(1_710_054_000_000, options.show_timezone_suffix), "2024-03-10 03:00 UTC-4");
let config = ChartConfig {
    time_zone: zone.clone(),
    display: options,
    ..ChartConfig::single_pane()
};
// 実行時の変更。ゾーンが変わらなければ false を返します。
view.set_time_zone(zone, cx);
```

- `IanaTimeZone::new(identifier)` と `ChartTimeZone::iana(identifier)` は名前を検証し、空または未知の識別子には `IanaTimeZoneError::UnknownIdentifier` を返します。`IanaTimeZone::identifier()` と `ChartTimeZone::identifier()` は IANA 名を返します。
- 既定のラベルは `UTC-5` や `UTC+5:30` のような数値オフセットで、EST/EDT のような曖昧な略称は使いません。略称が必要な場合はカスタムリゾルバーで `TimeZoneResolver::label_at` を上書きしてください。
- `IanaTimeZone` は歴史的な秒単位オフセットをゼロ方向に切り捨て（19 世紀の地方平均時にのみ関係）、表現範囲外のタイムスタンプは UTC にフォールバックします。panic はしません。
- この feature は IANA 規則のみを提供します。カスタムカレンダー、取引セッション、ローカル時刻でのバケット整列、オンラインの tzdb 更新は対象外です。`Bar.ts` は UTC ミリ秒のままです。

GPUI では構築時に `ChartConfig.time_zone` を設定するか、実行時に `view.set_time_zone(zone, cx)` を呼びます。TUI は `TuiApp::time_zone()` と `set_time_zone(zone)` を公開します。どちらのレンダラーもタイムスタンプごとにゾーンを解決し、インタラクティブなタイムゾーン選択 UI は追加しません。

## 目盛りと tooltip のフォーマッター

`AxisTickFormatters` は最大 2 つの省略可能なコールバックを保持し、既定では空です。未設定のコールバックは組み込みラベルを維持します。コールバックは表示テキストのみを置き換え、目盛り位置、範囲、グリッド線、十字カーソル、データ値を変更しません。

- `AxisTickFormatters::with_price(F)` は読み取り専用コンテキストと組み込みラベルテキストを受け取る `Fn(PriceLabelContext, &str) -> String` コールバックをインストールします。
- `AxisTickFormatters::with_time(F)` は `Fn(TimeLabelContext, &str) -> String` コールバックをインストールします。
- 空、空白のみ、または制御文字を含むコールバック結果は組み込みラベルにフォールバックします。

`PriceLabelContext` は 1 つの価格目盛りを記述します：

| フィールド | 型 | 意味 |
|---|---|---|
| `pane` | `PaneId` | その目盛りを所有するペイン。 |
| `axis_id` | `YAxisId` | その目盛りを所有する軸。暗黙の主軸は `YAxisId::PRIMARY` です。 |
| `mode` | `PriceScaleMode` | その軸が使用する最終的なスケールモード。 |
| `value` | `f64` | 生の価格値。`Percent` モードでもパーセントではなく生の価格が渡されます。 |

`TimeLabelContext` は 1 つの時間目盛りを記述します：

| フィールド | 型 | 意味 |
|---|---|---|
| `period` | `Period` | 現在のシリーズ期間。 |
| `index` | `usize` | 目盛りの 0 始まりのグローバルバーインデックス。 |
| `timestamp_ms` | `i64` | そのバーの UTC ミリ秒タイムスタンプ。 |
| `timezone` | `TimeZoneOffset` | この目盛りのタイムスタンプでチャートのタイムゾーンから解決されたローカルオフセット。 |

`TooltipFormatter` は OHLC tooltip 内容コールバックをラップします。`TooltipFormatter::new()` は空で開始して組み込みの 7 行を維持し、`with_lines(F)` はコンテキストと現在の組み込み行を受け取る `Fn(TooltipContext, &[String]) -> Vec<String>` コールバックをインストールします。

| フィールド | 型 | 意味 |
|---|---|---|
| `pane` | `PaneId` | ヒットしたペイン。単一ペインのビルダーは `PaneId(0)` を使用します。 |
| `index` | `usize` | スナップされたバーの 0 始まりのインデックス。 |
| `period` | `Period` | 現在のシリーズ期間。 |
| `bar` | `Bar` | 生の OHLCV 値を持つスナップ済みバー。 |
| `previous_close` | `Option<f64>` | 前のバーが存在し有限であるときのその終値。 |
| `change_percent` | `Option<f64>` | 計算可能で有限なときの、前の終値に対する変化率。 |

- 返された `Vec` が空の場合 tooltip を隠します。空でない結果は最大 `MAX_TOOLTIP_LINES`（32）行を保持します。
- 保持された行のいずれかが空白または制御文字を含む場合、結果全体が組み込みの 7 行にフォールバックします。
- フォーマッターは十字カーソル、軸のバブル、ヒットペイン、データ、ビューポートを変更しません。

| ビューメソッド | 動作 |
|---|---|
| `tick_formatters()` | 現在の軸目盛りフォーマッター。 |
| `set_tick_formatters(formatters, cx)` | 目盛りフォーマッターを置き換えます。同じ値や同じ共有コールバックの場合は `false` を返します。 |
| `tooltip_formatter()` | 現在の OHLC tooltip フォーマッター。 |
| `set_tooltip_formatter(formatter, cx)` | tooltip フォーマッターを置き換えます。同じ値や同じ共有コールバックの場合は `false` を返します。 |
| `display_options()` | 現在の表示オプション。 |
| `set_display_options(options, cx)` | 表示オプションを置き換えます。何も変わらない場合は `false` を返します。 |

```rust
use klinegp_core::{
    AxisTickFormatters, PriceLabelContext, PriceScaleMode, TooltipContext, TooltipFormatter,
};

let tick_formatters = AxisTickFormatters::new()
    .with_price(|context: PriceLabelContext, text| match context.mode {
        PriceScaleMode::Percent => text.to_owned(),
        PriceScaleMode::Linear | PriceScaleMode::Log => format!("{text} CNY"),
    })
    .with_time(|_context, text| text.to_owned());

view.set_tick_formatters(tick_formatters, cx);

let tooltip_formatter = TooltipFormatter::new().with_lines(|context: TooltipContext, lines| {
    let mut next = lines.to_vec();
    next.push(format!("Range: {:.2}-{:.2}", context.bar.low, context.bar.high));
    next
});

view.set_tooltip_formatter(tooltip_formatter, cx);
```

## 大きな数のフォーマット

`format_big_number(value: f64, decimals: u8, style: BigNumberStyle) -> String` は `BigNumberStyle::{International, Chinese}`（`Clone`、`Copy`、`Debug`、`PartialEq`、`Eq`）で大きな値を接尾辞付きに短縮します。`format_decimal` は従来通りカンマ区切りや末尾ゼロ除去ができる固定小数の書式関数です。

- `decimals` は `MAX_PRICE_PRECISION`（`12`）に丸められます。`NaN`、`inf`、`-inf` は `format_decimal` と同じ（`"NaN"`、`"inf"`、`"-inf"`）です。ゼロ、`-0.0`、ゼロに丸められる小さな負数は符号なしの固定小数（例 `"0.00"`）になり、3 桁カンマは付けません。
- 接尾辞は絶対値が閾値以上のときだけ付きます：`International` は `K`(1e3) / `M`(1e6) / `B`(1e9) / `T`(1e12)、`Chinese` は `万`(1e4) / `亿`(1e8) / `万亿`(1e12)。最小段未満はそのまま固定小数（例 `format_big_number(999.0, 2, BigNumberStyle::International) == "999.00"`）。
- 昇格は**四捨五入後の表示値**で判定し（`International` は隣接比 1000、`Chinese` は 10000、複数段の飛び越しも可）、最高段ではさらに昇格しません：`99_999_996.0`（小数 2 桁、`Chinese`）は `"1.00亿"`、`1.5e16`（`Chinese`）は `"15000.00万亿"` です。負数は `-` を保って絶対値で昇格します（`-1234.5` -> `"-1.23K"`）。

```rust
use klinegp_core::{BigNumberStyle, format_big_number};

assert_eq!(format_big_number(999_999.6, 2, BigNumberStyle::International), "1.00M");
assert_eq!(format_big_number(99_999_996.0, 2, BigNumberStyle::Chinese), "1.00亿");
assert_eq!(format_big_number(1.5e15, 2, BigNumberStyle::International), "1500.00T");
assert_eq!(format_big_number(-1234.5, 2, BigNumberStyle::International), "-1.23K");
```

## 制限

- タイムゾーンはデータを変えません。`Bar.ts` は常に UTC ミリ秒で、タイムゾーンは表示テキスト、十字カーソルのバブル、tooltip、`TimeLabelContext.timezone` にのみ影響します。バケット整列、並び順、`Period` の意味は UTC のままで、ロケール固有の日付パターンはサポートされません。
- IANA/DST 表示には `iana-timezone` feature またはホストの `TimeZoneResolver` が必要です。既定ビルドは固定オフセットのみ対応します。過去の DST 規則は同梱の tzdb に基づき、システムの zoneinfo、オンラインのタイムゾーンデータベース、取引セッション、ローカル時刻でのバケット整列は使用しません。DST の終了時はローカルの壁時計 1 時間が繰り返されるため、別の UTC の bar が同じローカルラベルを表示することがあります。十字カーソルの位置決めとデータ索引は UTC のタイムスタンプと系列インデックスを使い続けます。
- フォーマッターは表示テキストのみを置き換えます。目盛り位置、スケール、範囲、グリッド線、十字カーソル、ヒットテスト、データ、ビューポートは変更できません。
- マーカーの詳細カードが表示されている間は OHLC tooltip が抑制されます。カードが閉じると元の `TooltipFormatter` が復帰します。
- `MAX_TOOLTIP_LINES` はカスタム tooltip 行数を上限付けし、空白または制御文字を含む行が 1 つでもあるとカスタム結果全体が破棄され組み込み行が使われます。
- `DisplayOptions.price_precision` は `MAX_PRICE_PRECISION` で上限付けされます。強制精度は 12 桁を超えられず、`Log` 軸は 0 以下の価格をマッピングできません。

## 関連リンク

- [View API リファレンス](api-view.md) — 軸、表示、フォーマッターの setter をまとめたグループ別メソッド表。
- [設定とレイアウト](api-config.md) — `ChartConfig` のフィールドと既定のペインレイアウト。
- [コアデータ型](api-types.md) — `YAxis`、`DisplayOptions`、`ChartTimeZone`、`TimeZoneResolver`、`TimeZoneOffset`、フォーマッターコンテキストのフィールドレベルリファレンス。
- [テーマと外観](theming.md) — 軸、グリッド線、tooltip、十字カーソルを着色するテーマトークン。
