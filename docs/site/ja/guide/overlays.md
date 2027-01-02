---
title: 描画とオーバーレイ
description: 18 種類の組み込みオーバーレイ、アンカーの意味論、編集とスナップ、スタイルオプション、ツールバー、バージョン付き overlay_store JSON の永続化を説明します。
---

# 描画とオーバーレイ

KLineGP はチャート上に描画するための 18 種の組み込み Overlay ツールを提供します。すべての Overlay は画面ピクセルではなくデータ座標のアンカー（UTC ミリ秒の時刻と生の価格単位の価格）として保存されるため、スクロール、ズーム、サイズ変更、履歴の先頭追加を通じても対応するバーに追従し続けます。描画ツールバーと選択オーバーレイのスタイルパネルは `ChartConfig` で明示的に有効にするもので、既定では無効です。イベントマーカーは別の読み取り専用レイヤーであり Overlay ではなく、`overlay_store` に書き込まれることもありません。

## 組み込みツール

`OverlayKind::ALL` はツールバーの順ですべての 18 種のツールを列挙します。アンカー数は `OverlayKind::anchor_count()` に一致します。`Brush` は可変長（`is_freehand()`）で、それ以外は固定です。

| Kind | アンカー数 | 説明 |
|---|---|---|
| `TrendLine` | 2 | 2 つのアンカー間のトレンドセグメント。 |
| `Ray` | 2 | 最初のアンカーから始まり 2 番目のアンカーを通って延びるレイ。 |
| `HorizontalLine` | 1 | アンカーの価格でメインプロットを横切る水平線。 |
| `VerticalLine` | 1 | アンカーの時刻でメインプロットを縦断する垂直線。 |
| `Rect` | 2 | 軸に平行な長方形。`fill` をサポート。 |
| `Fibonacci` | 2 | フィボナッチ拡張レベル（0、0.618、1、1.272、1.618、2.618）。`fill` とパーセントラベルをサポート。 |
| `FibRetracement` | 2 | フィボナッチリトレースメントレベル（0、0.236、0.382、0.5、0.618、0.786、1）。`fill` とパーセントラベルをサポート。 |
| `HorizontalRay` | 2 | 水平レイ：最初のアンカーが出発点で、2 番目のアンカーが左か右かを決めます。 |
| `HorizontalSegment` | 2 | 水平セグメント：価格は最初のアンカー、水平範囲は 2 つのアンカーの時刻にまたがります。 |
| `VerticalRay` | 2 | 垂直レイ：最初のアンカーが出発点で、2 番目のアンカーが上か下かを決めます。 |
| `VerticalSegment` | 2 | 垂直セグメント：時刻は最初のアンカー、垂直範囲は 2 つのアンカーの価格にまたがります。 |
| `StraightLine` | 2 | 両方向に無限に延びる直線。メインプロットにクリップされます。 |
| `PriceLine` | 1 | メインプロットを横切る価格線。価格軸に整形済みの値タグを表示します。 |
| `ParallelChannel` | 3 | 平行チャネル：最初の 2 つのアンカーが基準線を決め、3 番目が平行線を決めます。`fill` をサポート。 |
| `ParallelStraightLine` | 3 | 平行直線：最初の 2 つのアンカーが最初の無限直線を決め、3 番目が平行線を決めます。 |
| `Brush` | 1..=1024 | フリーハンドブラシ：時刻/価格アンカーの連続列。逐点ハンドルはなく、ストローク全体をドラッグ、ロック、非表示、削除できます。 |
| `SimpleAnnotation` | 1 | テキスト注釈：アンカーの点、引出線、プレーンテキスト。単一行、最大 160 文字。 |
| `SimpleTag` | 1 | タグ：アンカーの点、引出線、テーマ色の背景を持つ角丸タグ。単一行、最大 160 文字。 |

`HorizontalRay` と `VerticalRay` では、2 番目のアンカーは方向だけを決めます（水平レイは右または一致で右、垂直レイは下または一致で下）。`ParallelChannel` と `ParallelStraightLine` は 3 つのアンカーを順番に受け取ります：最初の 2 つが方向を決め、3 番目が平行線を位置づけます。

## 作成と編集

### ツールバーのスイッチ

ツールバーとパネルの UI はすべて `ChartConfig` で明示的に有効にします：

| フィールド | 既定値 | 効果 |
|---|---|---|
| `overlay_toolbar` | `false` | チャートの上に折り返す Overlay ツールバーを描画します（1 行 30 論理 px）。 |
| `overlay_toolbar_groups` | `false` | `overlay_toolbar` と併用すると、18 種の描画ツールを 4 つのドロップダウングループに折りたたみます。 |
| `theme_toggle` | `false` | `overlay_toolbar` と併用すると、ツールバーの末尾にテーマ切り替えボタンを追加します。 |
| `overlay_style_editor` | `false` | Overlay が選択されている間、チャート領域の右上にスタイルエディターパネルを表示します。 |

### プログラム API

| メソッド | 動作 |
|---|---|
| `create_overlay(kind, anchors, cx) -> Result<OverlayId, OverlayError>` | データアンカーで完成済みの Overlay を作成し、新しい id を割り当て、既定のスタイル（未ロック、表示）を使用して id を返します。検証に失敗した場合は何も変更しません。 |
| `overlays() -> &[Overlay]` | 描画順ですべての Overlay を返します。 |
| `overlay(id) -> Option<&Overlay>` | id で 1 つの Overlay を検索します。 |
| `selected_overlay() -> Option<OverlayId>` | 現在選択されている Overlay の id。 |
| `select_overlay(id, cx) -> bool` | 表示中の Overlay を選択します。 |
| `delete_selected_overlay(cx) -> bool` | 選択中の Overlay を削除します。ロックされている場合は削除しません。 |
| `remove_overlay(id, cx) -> bool` | 指定した id のロックされていない Overlay を削除します。未知の id やロックされたオブジェクトは副作用なく `false` を返します。選択中の Overlay を削除すると選択をクリアします。アクティブな描画ツールは維持され、描画中の草稿は破棄され、ポインターの一時状態とクロスヘアはリセットされ、開いているグループ化メニューは閉じられます。事後のクリーンアップは `delete_selected_overlay` と同じです。 |
| `set_overlay_locked(id, locked, cx) -> bool` | ロック/解除を行います。ロックされたオブジェクトはドラッグ、スタイル変更、削除ができません。 |
| `set_overlay_visible(id, visible, cx) -> bool` | 表示/非表示を切り替えます。非表示のオブジェクトは描画されず、ヒットテストもされません。選択中のオブジェクトを隠すと選択が解除されます。 |
| `clear_overlays(cx) -> bool` | すべての Overlay（ロックされたものも含む）を強制的に削除し、選択とアクティブなツールをクリアします。 |
| `replace_overlays(overlays, cx) -> Result<(), OverlayError>` | リスト全体をアトミックに置き換えます（インポートの経路）。検証に失敗した場合は現在の状態を変更しません。 |
| `set_overlay_tool(Option<OverlayKind>, cx) -> bool` | 一度限りの描画ツールを有効にします。`None` で選択モードに戻ります。 |
| `active_overlay_tool() -> Option<OverlayKind>` | アクティブな描画ツール（あれば）。 |

### 操作

- 描画ツールはアンカーを 1 つずつ配置します。ツールを選び、アンカーを順に置くと、必要なアンカー数に達したときに Overlay が作成されます。ツールを切り替えたりキャンセルしたりすると、未完成の下書きは破棄されます。
- ヒットテストは最初に選択中の Overlay のアンカーハンドルを検査し、次に描画順の逆順でオブジェクト本体を検査します。オブジェクト全体のドラッグはすべてのアンカーを一緒に移動し、アンカーハンドルを使うと個別のアンカーを編集できます（ブラシには逐点ハンドルがなく、ストローク全体が一緒に移動します）。
- ロックされたオブジェクトも選択や本体のヒットは可能ですが、ドラッグ、スタイル変更、削除はできません。
- 非表示のオブジェクトは描画されず、ヒットテストにも参加しません。
- `overlay_hit_at(position)` と `overlay_handle_rects()` はヒットテストとハンドルのジオメトリを公開し、独自のアフォーダンスを描画したり自動入力を駆動したりするホストに利用されます。

### スナップ

アンカーを配置またはドラッグするとき、ビューは `SnapOptions` を使って画面位置をデータ座標にスナップします：

| フィールド | 既定値 | 意味 |
|---|---|---|
| `snap_ohlc` | `true` | `tolerance_px` 以内で、最も近いバーの open/high/low/close に縦方向をスナップします。 |
| `price_step` | `Some(1.0)` | 価格をステップの最も近い倍数にスナップします。`Some(1.0)` は整数価格、`None` は無効化します。 |
| `bar_center` | ツール種別ごと | 時刻を最も近いバーの開始 `ts` にスナップします。水平/垂直線ファミリーは既定で `true`、他のツールは `false`（連続時間マッピング）。 |
| `crosshair` | `None` | 省略可能なクロスヘアのターゲット。許容範囲内では最も優先度が高く、時間と価格の両方を採用します。 |
| `tolerance_px` | `8.0` | OHLC、価格ステップ、クロスヘアのスナップで共有する画面距離の許容値（論理 px）。 |

`SnapOptions::for_kind(kind)` はツールごとの既定値を作ります。固定アンカーのツールは OHLC スナップと整数価格ステップ（水平・垂直線ファミリーは `bar_center = true`）になり、`Brush` は OHLC スナップと価格ステップスナップの両方を無効にして、ドラッグされたストロークが元の生パスを保つようにします。スナップの優先順位は、許容範囲内のクロスヘア → 最も近い OHLC 値 → 最も近い価格ステップ → 生の価格、です。

### 構造化データ

`Overlay` はチャート状態に保存されるシリアライズ可能なモデルです：

| フィールド | 型 | 意味 |
|---|---|---|
| `id` | `OverlayId` | 安定した識別子。新しい Overlay は 1 から増加する id を受け取ります。 |
| `kind` | `OverlayKind` | ツール種別。アンカー数とジオメトリを決めます。 |
| `anchors` | `SmallVec<[DataPoint; 2]>` | データ座標のアンカー（`DataPoint { time_ms: f64, price: f64 }`、両方とも有限）。固定ツールはちょうど `anchor_count()` 個のアンカーが必要で、`Brush` は 1 から 1024 個を受け付けます。 |
| `text` | `Option<String>` | `SimpleAnnotation` と `SimpleTag` では必須（非空の単一行、最大 160 文字）。他のツールでは省略されている必要があります。 |
| `style` | `OverlayStyle` | 外観（後述）。 |
| `locked` | `bool` | ロック状態。 |
| `visible` | `bool` | 可視性。 |

### 作成例

```rust
let id = view
    .create_overlay(
        OverlayKind::TrendLine,
        [
            DataPoint { time_ms: 1_704_067_200_000.0, price: 100.0 },
            DataPoint { time_ms: 1_704_153_600_000.0, price: 112.5 },
        ],
        cx,
    )
    .expect("valid anchors");
```

`create_overlay` は挿入の前にアンカー数、アンカーの有限性、スタイルを検証します。失敗した場合、状態、選択、アクティブなツールは変更されません。テキスト系ツール（`SimpleAnnotation`、`SimpleTag`）はプレースホルダーテキスト `"Text"` で始まり、その後 `set_overlay_text` で更新します。

## スタイル

`OverlayStyle` はすべての Overlay の外観を制御します：

| フィールド | 型 | ルールと既定値 |
|---|---|---|
| `color` | `OverlayColor` | `Palette(u8)`（8 色 `series_palette` の `0..8`、既定値 `Palette(0)`）または `Custom(Color)`（任意の sRGB RGBA）。JSON は `{"palette":0}` または `{"custom":{"r":1,"g":2,"b":3,"a":128}}`。 |
| `line_width` | `f64` | 線幅（論理 px）、`0.5..=8.0`。既定値は `1.5`。 |
| `line_style` | `OverlayLineStyle` | `#[non_exhaustive]` な `{ Solid, Dashed, Dotted }`（既定値 `Solid`、JSON は `"solid"` / `"dashed"` / `"dotted"`、読み込み時は `"Solid"` / `"Dashed"` / `"Dotted"` も受理）。`Dotted` は `Dash { on: 1.5, off: 3.0 }`（SVG `stroke-dasharray="1.5 3"`）。 この `#[non_exhaustive]` 列挙型への外部 `match` には `_` アームが必要です。 |
| `fill` | `bool` | 既定値は `true`。`Rect`、`Fibonacci`、`FibRetracement`、`ParallelChannel` のみが使用します。 |
| `show_labels` | `bool` | 既定値は `true`。`Fibonacci` と `FibRetracement` のみが使用します。 |

`set_overlay_style(id, style, cx) -> bool` は新しいスタイルを検証して適用します。不正なスタイル、未知の id、ロックされたオブジェクトでは状態を変更せず `false` を返します。`set_overlay_text(id, text, cx) -> bool` は未ロックのテキスト系 Overlay のテキストを更新します。テキストは非空、単一行、最大 160 文字である必要があります。

`OverlayColor::resolve(theme)` は `Palette(index)` を `theme.series_palette[index % 8]` に解決し、`Custom(color)` はそのまま返します。`OverlayColor::validate()` は `index >= 8` の `Palette` を `OverlayError::InvalidColorIndex` として拒否します。`Custom` の RGBA はパレット制限を受けず、塗りつぶしは従来の固定アルファ規則を維持します。旧 `color_index: 0` は `OverlayColor::Palette(0)` と同義です。hex ユーティリティ：`parse_hex_color(&str) -> Result<Color, HexColorError>` は trim 後に ASCII hex の `#RRGGBB`（アルファ 255）または `#RRGGBBAA` のみを受理し、それ以外は `HexColorError::InvalidFormat`（マルチバイト UTF-8 でも安全）を返します。`format_hex_color(Color) -> String` はアルファを無視した大文字の `#RRGGBB` を返します。

```rust
use klinegp_core::{OverlayColor, OverlayLineStyle, OverlayStyle, format_hex_color, parse_hex_color};

let custom = parse_hex_color("#3366cc80")?;
assert_eq!(format_hex_color(custom), "#3366CC"); // ignores alpha
let style = OverlayStyle {
    color: OverlayColor::Custom(custom), // or OverlayColor::Palette(3)
    line_style: OverlayLineStyle::Dotted,
    ..OverlayStyle::default()
};
assert!(style.validate().is_ok());
```

`ChartConfig::overlay_style_editor` を有効にすると、選択中の Overlay のスタイルパネルが右上に表示されます。サイズは `316 × 166` 論理 px（`OVERLAY_STYLE_EDITOR_WIDTH` / `OVERLAY_STYLE_EDITOR_HEIGHT`、高さは `132` から `166` へ変更）で余白は `8`、利用可能なチャート領域が `332 × 182` 未満の場合やパラメーターダイアログ表示中は非表示になります。

- パネルのアクションコントロールは 18 個（`controls.len() == 18`、末尾は `Close`）です：8 色のスウォッチ、3 つの等幅線種ボタン（`Solid` / `Dashed` / `Dotted`）、3 つの線幅プリセット（`1.5`、`3.0`、`6.0`）、塗りつぶし、パーセントラベル、リセット。`OverlayStyleEditorAction::SetCustomColor(Color)` でカスタム色を適用し、`SetLineWidth(width)` は `0.5..=8.0` の任意の有限値を受け付け、NaN や範囲外では `false` を返します。現在のツールに適用されないコントロールやロック中オブジェクトのコントロールは無効化されます。
- 下部の hex 入力欄（`OverlayStyleEditorLayout::hex_input_rect`）はクリックするとチャートにフォーカスし、バッファは空から始まります。`#RRGGBB` または `#RRGGBBAA` を入力でき（Enter 時に `#` がなければ自動補完）、有効な Enter で確定して入力状態を終了します。無効な入力は枠線が赤くなり、Overlay を変更せず入力状態を維持します。Backspace で削除してエラーを消し、Escape でキャンセルします。入力中は Delete と矢印キーを消費して Overlay の誤削除や移動を防ぎます。別のボタンをクリック、パネルを閉じる、選択変更、パラメーターダイアログを開く、ウィンドウ縮小でパネルが非表示になると入力状態を終了します。ロック中のオブジェクトでは hex 欄は半透明でクリックできません。
- ホスト向けヘルパー：`set_selected_overlay_hex_color(hex, cx) -> Result<bool, HexColorError>` は形式不正で `Err`（状態変更なし）、未選択・ロック中・色が未変化の場合に `Ok(false)`、新しい色を適用すると `Ok(true)` を返します。読み取り専用の `overlay_style_hex_input_rect()` と `overlay_style_hex_input_state() -> Option<(&str, bool)>`（`(buffer, has_error)`）はパネル非表示時に `None` を返し、古いバッファは返しません。

## 一括クエリと削除

- `OverlayFilter { kind: Option<OverlayKind>, locked: Option<bool>, visible: Option<bool> }` の `Default` はすべて `None` で、`matches(&Overlay)` は `Some` の条件をすべて AND 評価します。`view.overlay_ids(&filter) -> Vec<OverlayId>` は描画順に一致する id を副作用なしで返します。
- `view.remove_overlays(ids: &[OverlayId], cx) -> OverlayRemoval` は初出順に重複を除去し、`OverlayRemoval { removed, skipped_locked, skipped_unknown }` を返します（各リストも初出入力順・重複なし）。ロック中のオブジェクトは強制削除されず `skipped_locked` に入り、存在しない id は `skipped_unknown` に入ります。`removed` が空でない場合のみ一度の後始末を行い、`OverlaysChanged` 1 回と最大 1 回の `SelectionChanged`（選択中の Overlay が削除された場合のみ選択解除）を `OverlaysChanged` → `SelectionChanged` の順で発行します。空入力またはすべてスキップされた場合は副作用ゼロ（revision 不変、`notify` なし、イベントなし、十字線やドラフトも消去しません）です。
- `view.remove_overlays_matching(&filter, cx) -> OverlayRemoval` は `overlay_ids(&filter)` で id を求めてから `remove_overlays` を呼びます。`locked: None` でロック中オブジェクトに一致した場合は `skipped_locked` に報告されるため、ロック解除済みのみ削除するには `OverlayFilter { locked: Some(false), ..Default::default() }` を渡してください。これらと異なり、`clear_overlays` はロック中を含むすべての Overlay を強制削除します。

## ツールバー

- `overlay_toolbar = true` かつ `overlay_toolbar_groups = false`（既定）のとき、ツールバーは 21 個のボタン（`theme_toggle` が有効なら 22 個）が平らに並んだ行になります：選択、18 種のツール、削除、ロック、そして省略可能なテーマ切り替え。ボタンは利用可能な幅に応じて折り返します。
- `overlay_toolbar_groups = true` のとき、18 種のツールは 4 つのドロップダウングループ（線、レベル、図形、テキスト）に折りたたまれ、トップレベルには選択、4 つのグループ、削除、ロック、省略可能なテーマボタンだけが残ります。
- 展開されたグループメニューでは、ArrowDown / Tab で前方へ、ArrowUp / Shift+Tab で後方へ移動し、Home / End で端へジャンプし、Enter または Space でハイライトされたツールを確定し、Escape でメニューを閉じます。
- フラットツールバーとグループ化ツールバーはどちらも省略可能です。独自の UI を描画するホストは `apply_overlay_toolbar_action` を通じて同じアクションをプログラム的に実行できます。

## overlay_store での永続化

`klinegp::overlay_store` は Overlay をバージョン付きの JSON として保存・復元します。JSON にはデータ座標とスタイルのみが含まれ、画面ピクセルやバーのインデックスは含まれません。

- `OVERLAY_FORMAT_VERSION` は `2` です。`serialize_overlays` は `"version": 2`、`"color": {"palette": ...}`（v2 の出力に `color_index` は含まれません）、snake_case の `"solid"` / `"dashed"` / `"dotted"` 線種を書き出します。バージョンフィールドはエンベロープに属し、個々の Overlay には属しません。
- `serialize_overlays(&[Overlay]) -> Result<String, OverlayEnvelopeError>` は最初にすべての Overlay を検証して JSON エンベロープを生成します。失敗時は部分的な出力を生成しません。
- `deserialize_overlays(&str) -> Result<Vec<Overlay>, OverlayEnvelopeError>` はバージョン `1..=2`（`1` と `2`）を受理します。`0` や `> 2` は `UnsupportedVersion { found, expected: 2 }` を返します。v1 の読み込みでは `color_index` を `OverlayColor::Palette(...)` にマッピングし、`"Solid"` / `"Dashed"` も読み込めます。`color` と `color_index` が両方ある場合は `color` が優先されます。次回の `serialize_overlays` の保存時に v2 形式へ自動アップグレードされます。
- エラーは `OverlayEnvelopeError::Json`、`UnsupportedVersion { found, expected }`、`InvalidOverlay { index, source }`、`DuplicateId { index, id }` です。したがって未知のバージョン、不正な Overlay、重複した id は黙って修復されるのではなく拒否されます。

v2 の JSON では `OverlayId` は数値、`kind` は `"TrendLine"` などのバリアント名文字列となり、`line_style` は snake_case、`color` はオブジェクトになります。`text` はテキスト系ツールにのみ現れます：

```json
{
  "version": 2,
  "overlays": [
    {
      "id": 1,
      "kind": "TrendLine",
      "anchors": [
        { "time_ms": 1704067200000.0, "price": 100.0 },
        { "time_ms": 1704153600000.0, "price": 110.0 }
      ],
      "style": {
        "color": { "palette": 0 },
        "line_width": 1.5,
        "line_style": "solid",
        "fill": true,
        "show_labels": true
      },
      "locked": false,
      "visible": true
    }
  ]
}
```

保存と復元の往復は 3 回の呼び出しで行います：

```rust
let json = serialize_overlays(view.overlays()).expect("valid overlays");
let restored = deserialize_overlays(&json).expect("v2 envelope");
view.replace_overlays(restored, cx).expect("valid overlays");
```

JSON テキストの永続化（ファイル、データベース列、ホスト設定）はホストの責務です。`overlay_store` は I/O を行いません。

## 選択、マーキー、グループドラッグ

- 選択は描画順で順序付けられます。`selected_overlays()` は選択中のすべての id を返し、`selected_overlay()` はプライマリ id（最後に選択された id、またはハンドルを表示しているオブジェクト）です。非表示のオブジェクトは決して選択されず、候補 id は重複除去され、表示中のオブジェクトに絞り込まれます。
- `select_overlays(ids, primary, cx)` は選択をアトミックに置き換えます。`toggle_overlay_selection(id, cx)` は表示中の 1 つのオブジェクトの選択を切り替えます。`clear_overlay_selection(cx)` と `select_all_overlays(cx)` は一括選択を提供します。いずれも状態が変化したかどうかを返します。
- プラットフォームのプライマリ修飾キー（macOS では Command、それ以外では Control）を押しながら Overlay をクリックすると、ドラッグを開始せずに選択を切り替えます。空のプロット上で Shift+ドラッグするとマーキーが描かれ、解放時に矩形と交差する表示中の Overlay を選択します。空のマーキーは選択をクリアします。空のプロット上の通常のクリックも引き続き選択をクリアします。
- 選択中の未ロックのオブジェクトをドラッグすると、選択グループ全体が同じスナップ済みの時間/価格差分だけ移動します。ロックされたメンバーは固定されたままです。アンカーハンドルは単一オブジェクトの編集に引き続き利用できます。
- 一括編集：`set_selected_overlays_locked`、`set_selected_overlays_visible`、`apply_overlay_style_patch_to_selected`、`delete_selected_overlays`。スタイルパッチは指定されたフィールドだけを変更し、該当する場合はロックされたオブジェクトがスキップされます。選択中のオブジェクトをロック、非表示、削除するとプライマリ選択が更新されます（最後に選択された id または `None` にフォールバック）。

## 元に戻す、やり直し、トランザクション

- 状態を変えるすべての Overlay 変更は、トランザクション外では履歴に記録されます：作成、削除、アンカードラッグ、描画、スタイル、テキスト、ロック、可視性、それらの操作によって引き起こされる選択変更、一括編集、カット/ペースト/複製、ワークスペースの復元（履歴をクリアします）。
- `history_depth()` は `(undo, redo)` を返します。`can_undo()` / `can_redo()` は利用可否を問い合わせます。`undo(cx)` / `redo(cx)` は Overlay と選択を復元します。`clear_edit_history(cx)` は両方のスタックを破棄します。`ChartConfig::history_capacity` は既定で `DEFAULT_HISTORY_CAPACITY`（100）で、`0` は直接編集を許可したまま記録を無効にします。
- ホストの複数ステップ編集は `begin_edit_transaction()` を呼び、続けて `commit_edit_transaction(cx)` で行ってすべての変更を 1 つの undo エントリーにまとめるか、`cancel_edit_transaction(cx)` でトランザクション前のスナップショットに復元します。ポインタードラッグ、描画、マーキーのジェスチャーも同じトランザクション機構を使用します。
- `undo` と `redo` は、パラメーターダイアログが開いているとき、テキスト編集がホストを待っているとき、アクティブなポインターセッションまたはジェスチャートランザクションが存在するとき、ペインの仕切りバーをドラッグしているときは `false` を返し何も変更しません。新しい編集は redo スタックをクリアします。実際の変更は `OverlaysChanged` および/または `SelectionChanged` を発行し、スタックの深さが変わったときはさらに `HistoryChanged` を発行します。

## クリップボード、オフセット、複製

- `copy_selected_overlays()` は現在の選択（ロック済みまたは非表示のオブジェクトを含む）の `Option<OverlayClipboard>` を返し、履歴は変更しません。選択がなければ `None` を返します。ビュー内のコピーは貼り付けホットキーのソースでもあります。
- `cut_selected_overlays(cx)` は、選択中のすべてのオブジェクトが未ロックで選択が空でない場合に限り、選択をアトミックにコピーして削除します。ロック中と未ロックが混在する選択では副作用なく `None` を返します。`paste_overlays(&clipboard, offset, cx)` は最初にペイロード全体を検証し、現在の最大 id の後に新しい id を割り当て、相対アンカー、スタイル、テキスト、可視性を保持し、コピーをロック解除して選択し（プライマリは最後の新しい id）、1 つの履歴エントリーを記録します。`duplicate_selected_overlays(cx)` はクロスヘアとは無関係に、固定の時間オフセットでコピーして貼り付けます。
- `PasteOffset` の選択肢：`None` はアンカーを変更しません。`Data { time_ms, price }` はすべてのアンカーを同じ有限の差分だけシフトします（非有限またはオーバーフローする結果は拒否されます）。`Auto` はメインのクロスヘアがある場合にそれを使い、クリップボードのアンカーのバウンディングボックスの中心をクロスヘアの時間と価格にマッピングします。クロスヘアがない場合は隣接する確定バーの中央値間隔の 10 倍だけシフトし、バーが 2 本未満の場合は `Period::nominal_ms() × 10` にフォールバックし、公称スパンのない週/月/年期間では `OverlayClipboardError::InsufficientBarSpacing` を返します。どの失敗も状態、選択、履歴を変更しません。
- `OverlayClipboard { version, overlays }` は `OVERLAY_CLIPBOARD_FORMAT_VERSION = 1` を使用します。`OverlayClipboard::new` は空のリスト、無効な Overlay、重複した id を拒否しつつ、ペイロードの元の id を保持します。ファサード経由では `serialize_overlay_clipboard` / `deserialize_overlay_clipboard` が JSON エンベロープを生成・解析し、JSON、バージョン、空、無効な Overlay、重複 id のエラーに対して `ClipboardEnvelopeError` を返します。`color_index` のような旧 v1 の Overlay フィールドは引き続き読み込めます。
- クリップボード JSON はホストが管理します。ホストはシステムクリップボードやストレージを介して往復させ、このビューまたは別のビューに貼り付けることができます。最大 id が異なるビューに貼り付けても、新しい id が割り当てられます。内部のコピースロットは永続化されず、ワークスペーススナップショットの一部でもありません。

## テキスト編集と IME ゲート

0.7.0 の IME スパイクは対応プラットフォームで実際の CJK IME 検証を完了しなかったため IME ゲートは失敗し、リリースは ASCII のみのインラインエディターではなく、ホストモーダルのフォールバックを出荷します。

- `begin_overlay_text_edit(id, cx)` は既存の、表示中で未ロックの `SimpleAnnotation` または `SimpleTag` のみを受け付けます。それ以外は副作用なく false を返します。成功時はホスト待ちの編集状態を設定し、undo/redo とキャンバスのジェスチャーをブロックし、`OverlayTextEditRequested { overlay, current_text }` を発行します。テキスト系 Overlay のダブルクリックも同じ入口を使用します。
- ホストは任意のモーダル入力コントロール（独自の IME 処理を含む）で編集し、`commit_overlay_text_edit(id, text, cx)` または `cancel_overlay_text_edit(cx)` を呼び出します。コミットは `validate_overlay_text` と `Overlay::validate` で検証し（非空、制御文字なしの単一行、最大 160 の Unicode スカラー。改行は拒否されます）、`ChartState::set_overlay_text` を通じて書き込み、1 つの履歴エントリーを記録します。成功すると編集状態をクリアし、`OverlaysChanged` を `OverlayTextEditClosed { overlay, committed: true }` より先に発行します。無効なテキスト、非表示/ロックされたオブジェクト、id の不一致は false を返し、編集状態を保持します。現在のテキストをコミットすると `committed: false` で閉じ、履歴は記録されません。キャンセルは決して書き込まず、`OverlayTextEditClosed { overlay, committed: false }` を発行します。
- Escape、外側のクリック（任意のキャンバス mousedown）、オブジェクトの削除/非表示/ロック、成功したワークスペース復元は、編集を自動的にキャンセルし、正確に 1 回の `OverlayTextEditClosed { committed: false }` を発行します。フォーカス喪失では編集をキャンセルしません。ホストモーダルは通常別ウィンドウで開いてフォーカスを取得するため、ホストがコミットまたはキャンセルでセッションを終了します。失敗したワークスペース復元は編集状態を保持します。待機中はその他のキーボード、ホイール、ポインターのジェスチャーがブロックされ、`editing_overlay_text()` は対象の id を返します。
- テキストは固定 12 px の単一行プレーンテキストのままで、リッチテキスト、複数行、フォント/サイズの制御はありません。`Overlay::validate` のルールは変更されていません。

## ワークスペーススナップショット

`klinegp::workspace_store` は編集可能なワークスペースをバージョン付き JSON としてキャプチャして復元します（`WORKSPACE_FORMAT_VERSION = 2`、ネストされた Overlay ドキュメントのバージョン `WORKSPACE_OVERLAY_FORMAT_VERSION = 2`）。v2 はチャートのタイムゾーンを `WorkspaceTimeZone`（`fixed` または `iana`）として保存します。v1 ドキュメントは引き続き読み込め（`display.timezone_minutes` は固定ゾーンにマップ）、再び v2 として書き出されます。IANA ゾーンの読み込みと適用には `iana-timezone` feature が必要です。

- `capture_workspace(&view) -> Result<WorkspaceEnvelope, WorkspaceError>` は Overlays、インジケーターインスタンスと設定、ペインレイアウト（高さ比率と Y 軸）、`chart_style`、`display` オプション、`time_zone`、`theme_overrides` を含みます。カスタムリゾルバーは `WorkspaceError::UnsupportedTimeZone` を返します。市場データ、ビューポート、自動追従、選択、アクティブなツール、マーカーのホバー/ピン、ロケール、ホットキー、`SymbolMeta`、ウィンドウ構造は除外されます。
- `serialize_workspace(&envelope) -> Result<String, WorkspaceError>` と `deserialize_workspace(&str) -> Result<WorkspaceEnvelope, WorkspaceError>` はエンベロープ全体を厳密に検証します。未知のフィールド、未対応のバージョン、無効な Overlay、重複した id、無効な値は部分的な結果を残さずに拒否されます。
- `apply_workspace(view, cx, &envelope, &RestoreOptions { strategy }) -> Result<RestoreReport, WorkspaceError>` はアトミックに復元します。`RestoreStrategy::Strict`（既定）はあらゆる不整合を拒否します。`RestoreStrategy::SkipUnknown` は未登録のカスタムインジケーター定義のみをスキップし、`RestoreReport.skipped_indicators` に報告します。スキップされたインジケーターがペインやレイアウトから参照されている場合はエラーになります。検証/構築の失敗はビューを変更しません。成功するとワークスペースのフィールドを置き換え、選択、アクティブなツール、パラメーターダイアログ、スタイル入力、マーカーのホバー/ピン、クロスヘア、インタラクションの一時状態、編集履歴をクリアし、保留中のテキスト編集をキャンセルし、シリーズデータ、ビューポート、自動追従、ベーステーマ、ロケール、ホットキー、ホストのマーカーを保持します。

## 制限

- カスタム Overlay の登録はありません。18 種の組み込みツールは固定で、イベントマーカーは別のレイヤーであり `overlay_store` に保存されません。
- 0.7.0 では IME ゲートに合格しなかったため、テキスト編集はホストモーダルのフォールバックです。キャンバス内のインラインエディターや IME 合成はありません。テキストは単一行のプレーンテキストで、12 px 固定、最大 160 文字、フォントやサイズの制御はありません。
- `Brush` は最大 1024 個のアンカーを保持し、逐点ハンドル、筆圧、消しゴムはありません。
- 線幅は `0.5..=8.0` の有限値である必要があります（パネルのプリセットは 1.5 / 3 / 6、または `SetLineWidth` やコードで範囲内の任意値を指定）。`OverlayColor::Custom` で任意の RGBA を指定でき、塗りつぶしの不透明度は固定で、独立した全体の不透明度コントロールはありません。
- undo 履歴はメモリ内のみです（既定容量 100、ワークスペーススナップショットには永続化されません）。既定の Undo/Redo キーバインディングはないため、ホストは `undo`/`redo` を直接呼び出します。
- グループ化ツールバーはカスタムのグループ化、並べ替え、検索を追加しません。
- スタイルの編集、テキストの編集、ロックの変更は自動的に永続化されません。ホストが保存したいときは `serialize_overlays` または `capture_workspace` を呼び出します。

## 関連リンク

- [機能](capabilities.md) — 独立したイベントマーカー層を含む、公開インターフェースの全体。
- [インジケーター](indicators.md) — ペインとスタイルパネルを共有するインジケーターインスタンス。
- [View API リファレンス](api-view.md) — Overlay とツールバー API のグループ別メソッド表。
- [Web デモ](web-demo.md) — 描画ツールをインタラクティブに試せるブラウザプレビュー。
