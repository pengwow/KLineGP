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
| `SimpleAnnotation` | 1 | テキスト注釈：アンカーの点、引出線、背景なしのテキスト。単一行、最大 160 文字。 |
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
| `color_index` | `u8` | テーマの 8 色の `series_palette` へのインデックスで `0..8`。既定値は `0`。 |
| `line_width` | `f64` | 線幅（論理 px）、`0.5..=8.0`。既定値は `1.5`。 |
| `line_style` | `OverlayLineStyle` | `Solid`（既定）または `Dashed`。 |
| `fill` | `bool` | 既定値は `true`。`Rect`、`Fibonacci`、`FibRetracement`、`ParallelChannel` のみが使用します。 |
| `show_labels` | `bool` | 既定値は `true`。`Fibonacci` と `FibRetracement` のみが使用します。 |

`set_overlay_style(id, style, cx) -> bool` は新しいスタイルを検証して適用します。不正なスタイル、未知の id、ロックされたオブジェクトでは状態を変更せず `false` を返します。`set_overlay_text(id, text, cx) -> bool` は未ロックのテキスト系 Overlay のテキストを更新します。テキストは非空、単一行、最大 160 文字である必要があります。

`ChartConfig::overlay_style_editor` を有効にすると、Overlay を選択したときにチャート領域の右上隅にスタイルパネルが表示されます。パネルには 8 色のテーマカラー、実線/破線、プリセット幅 1.5 / 3 / 6 px、塗りつぶしの切り替え、パーセントラベルの切り替え、リセットが用意されます。選択中のツールに当てはまらないコントロール（およびロックされたオブジェクトに属するコントロール）は無効になります。パネルはインジケーターパラメーターダイアログが開いているとき、または利用可能なチャート領域が小さすぎるときは非表示になります。パネルのヘッダーにある × ボタンは、オブジェクトを削除せずに選択を解除してパネルを隠します。

## ツールバー

- `overlay_toolbar = true` かつ `overlay_toolbar_groups = false`（既定）のとき、ツールバーは 21 個のボタン（`theme_toggle` が有効なら 22 個）が平らに並んだ行になります：選択、18 種のツール、削除、ロック、そして省略可能なテーマ切り替え。ボタンは利用可能な幅に応じて折り返します。
- `overlay_toolbar_groups = true` のとき、18 種のツールは 4 つのドロップダウングループ（線、レベル、図形、テキスト）に折りたたまれ、トップレベルには選択、4 つのグループ、削除、ロック、省略可能なテーマボタンだけが残ります。
- 展開されたグループメニューでは、ArrowDown / Tab で前方へ、ArrowUp / Shift+Tab で後方へ移動し、Home / End で端へジャンプし、Enter または Space でハイライトされたツールを確定し、Escape でメニューを閉じます。
- フラットツールバーとグループ化ツールバーはどちらも省略可能です。独自の UI を描画するホストは `apply_overlay_toolbar_action` を通じて同じアクションをプログラム的に実行できます。

## overlay_store での永続化

`klinegp::overlay_store` は Overlay をバージョン付きの JSON として保存・復元します。JSON にはデータ座標とスタイルのみが含まれ、画面ピクセルやバーのインデックスは含まれません。

- `OVERLAY_FORMAT_VERSION` は `1` です。バージョンフィールドはエンベロープに属し、個々の Overlay には属しません。
- `serialize_overlays(&[Overlay]) -> Result<String, OverlayEnvelopeError>` は最初にすべての Overlay を検証して JSON エンベロープを生成します。失敗時は部分的な出力を生成しません。
- `deserialize_overlays(&str) -> Result<Vec<Overlay>, OverlayEnvelopeError>` はエンベロープを解析し、バージョン、すべての Overlay、id の一意性を検証します。
- エラーは `OverlayEnvelopeError::Json`、`UnsupportedVersion { found, expected }`、`InvalidOverlay { index, source }`、`DuplicateId { index, id }` です。したがって未知のバージョン、不正な Overlay、重複した id は黙って修復されるのではなく拒否されます。

v1 の JSON は serde の既定のフィールド名を使用します：`OverlayId` は数値としてシリアライズされ、列挙型のバリアントはバリアント名の文字列としてシリアライズされ、`text` はテキスト系ツールにのみ現れます。

```json
{
  "version": 1,
  "overlays": [
    {
      "id": 1,
      "kind": "TrendLine",
      "anchors": [
        { "time_ms": 1704067200000.0, "price": 100.0 },
        { "time_ms": 1704153600000.0, "price": 110.0 }
      ],
      "style": {
        "color_index": 0,
        "line_width": 1.5,
        "line_style": "Solid",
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
let restored = deserialize_overlays(&json).expect("v1 envelope");
view.replace_overlays(restored, cx).expect("valid overlays");
```

JSON テキストの永続化（ファイル、データベース列、ホスト設定）はホストの責務です。`overlay_store` は I/O を行いません。

## 制限

- カスタム Overlay の登録はありません。18 種の組み込みツールは固定で、イベントマーカーは別のレイヤーであり `overlay_store` に保存されません。
- テキスト系ツールにはキャンバス内エディター、IME 変換のサポート、フォントやサイズの制御がありません。テキストは単一行のプレーンテキストで、12 px 固定、最大 160 文字です。
- `Brush` は最大 1024 個のアンカーを保持し、逐点ハンドル、筆圧、消しゴムはありません。
- 複数選択、スタイルのコピー、元に戻すスタック、任意の RGB や不透明度、検証済みの `0.5..=8.0` 範囲を超える任意の線幅はありません（スタイルパネルは 1.5 / 3 / 6 px のプリセットを提供します）。
- グループ化ツールバーはカスタムのグループ化、並べ替え、検索を追加しません。
- スタイルの編集、テキストの編集、ロックの変更は自動的に永続化されません。保存したいときはホストが `serialize_overlays` を呼びます。

## 関連リンク

- [機能](capabilities.md) — 独立したイベントマーカー層を含む、公開インターフェースの全体。
- [インジケーター](indicators.md) — ペインとスタイルパネルを共有するインジケーターインスタンス。
- [View API リファレンス](api-view.md) — Overlay とツールバー API のグループ別メソッド表。
- [Web デモ](web-demo.md) — 描画ツールをインタラクティブに試せるブラウザプレビュー。
