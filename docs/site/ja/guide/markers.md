---
title: イベントマーカー
description: ホストが所有する読み取り専用のイベントマーカー。ChartMarker のペイン、Bubble/Dot/Flag 形状、marker_store JSON、レイアウト統計、検証、キーボードナビゲーションを説明します。
---

# イベントマーカー

イベントマーカーレイヤーは、ホストが所有して提供する省略可能な読み取り専用の注釈を描画します。マーカーは表示データです：各 `ChartMarker` は `pane`（既定 `PaneId(0)`、メイン価格ペイン）を通じて属するペインを指定するため、メインペインまたは実効レイアウト内の任意のインジケーター/出来高ペインに付けられます。`Overlay`、描画ツールバー、`overlay_store` とは完全に分離されており、売買、注文、戦略の意味論を組み込みで持ちません。

## 位置づけ

- ホストはマーカーデータを所有し、完全なリストをビューへ渡します。ホストが `replace_markers` を呼ぶまで何も表示されません。
- マーカーは純粋な表示データで、`Overlay` リスト、描画ツール、`overlay_store`、`workspace_store` には決して入りません。
- マーカーは、その `pane` が実効レイアウトに存在し、有効なプロットを持ち、主 `PriceScale` を持つ場合にのみ描画されます。未知のペイン、別のペインを最大化して隠れているペイン、主価格スケールを持たないペインはそのフレームだけスキップされます（[レイアウト統計](#layout-statistics)を参照）。
- ビューはマーカー id の割り当て、リストの書き換え、並べ替え、永続化を行いません。ホストが id を割り当て独自の順序を保ちます。

## データモデル

`ChartMarker` はデータの単位です。そのフィールドは：

| フィールド | 型 | 意味 |
|---|---|---|
| `id` | `MarkerId` | ホストが割り当てる安定した識別子（`MarkerId(pub u64)`）。リスト内で一意である必要があります。 |
| `pane` | `PaneId` | マーカーが属するペイン。`PaneId(0)` はメイン価格ペインです。`ChartMarker::new` は `PaneId(0)` を設定し、`with_pane(pane)` で変更します。 |
| `anchor` | `MarkerAnchor` | マーカーの付く位置。バーの高値/安値の点、または正確な時刻と価格の点です。 |
| `label` | `String` | Bubble/Flag 形状の内側に表示する短いテキスト。Dot では描画されませんが、詳細カードのタイトルフォールバックとして残ります。 |
| `style` | `MarkerStyle` | 色（`OverlayColor`）と形状（`MarkerShape`）。 |
| `detail` | `Option<MarkerDetail>` | ホバー要約と固定詳細用の省略可能な構造化テキスト。詳細のないマーカーはインタラクティブではありません。 |

`MarkerAnchor` は 2 つのアタッチモードから 1 つを選びます：

| バリアント | フィールド | 意味 |
|---|---|---|
| `MarkerAnchor::Bar` | `{ time_ms: f64, side: MarkerSide }` | タイムスタンプが `time_ms` と完全に一致するバーの高値または安値に付けます。現在の `Series` にその正確なタイムスタンプのバーがない場合、マーカーはそのフレームだけスキップされます。 |
| `MarkerAnchor::Point` | `{ time_ms: f64, price: f64, side: MarkerSide }` | ペインの主価格スケールを使って、正確な連続時刻と価格の点に付けます。 |

補助型：

- `MarkerSide::{Above, Below}` はマーカーをアンカーの上または下に配置します。`Bar` アンカーは `Above` にバーの高値、`Below` に安値を使います。
- `MarkerStyle { color: OverlayColor, shape: MarkerShape }` は色と形状を選択します。`MarkerStyle::default()` は `OverlayColor::Palette(0)` と `MarkerShape::Bubble` です。`MarkerStyle::validate()` は `index < 8` の `OverlayColor::Palette(index)` とすべての `OverlayColor::Custom(Color)` RGBA を受理し、範囲外のパレットインデックスは `MarkerError::InvalidColorIndex { color_index }` に対応付けられます。旧 `color_index: u8` フィールドは 0.8.0 で削除されました。代わりに `color: OverlayColor::Palette(n)` を使用してください。
- `MarkerShape::{Bubble, Dot, Flag}`：`Bubble`（既定）は角丸のカプセルラベル、`Dot` はアンカーに置く固定の 8×8 ドット、`Flag` はコンパクトでパディング付きの矩形ラベルです。形状の寸法と回避ルールは[レイアウトと衝突回避](#layout-and-collision-avoidance)を参照してください。
- `MarkerDetail { title: Option<String>, summary: Option<String>, lines: Vec<String> }` はカードのテキストを保持します。`title` が欠けていればマーカーの `label` にフォールバックし、`summary` が欠けていれば `lines` の最初のエントリを使います。少なくとも 1 つのテキスト項目が必要です。

`ChartMarker::new(id, anchor, label)` は `pane: PaneId(0)`、既定スタイル、詳細なしでマーカーを構築して検証します。`with_pane`、`with_style`、`with_detail` がそれらの値を付加し、`validate()` はすべてのフィールドを検査します。

## 検証の上限

| ルール | 上限 |
|---|---|
| マーカー id | リスト内で一意。重複 id は `MarkerError::DuplicateId` で失敗します。 |
| バブルラベル | 空でない 1 行のテキストで制御文字なし、最大 32 文字。 |
| 詳細タイトル | 最大 64 文字。 |
| 詳細要約 | 最大 120 文字。 |
| 詳細行 | 最大 8 エントリ、各エントリ最大 160 文字。 |
| 色 | `MarkerStyle::color` は `OverlayColor::validate()` に合格する必要があります：`Palette(index)` は `index < 8` を要求し、それ以外は `MarkerError::InvalidColorIndex { color_index }`、`Custom` RGBA は常に受理されます。 |
| アンカー数値 | `time_ms` と `price` は有限である必要があり、それ以外は `MarkerError::NonFiniteAnchor`。 |

`validate_markers(&[ChartMarker]) -> Result<(), MarkerError>` はすべてのマーカーを検証し、重複 id を拒否して最初のエラーを返します。エラーは `MarkerTextField::{Label, Title, Summary, DetailLine}` と `MarkerAnchorField::{TimeMs, Price}` を通じてフィールドを特定できます。`pane` フィールドは `validate_markers` で検証されません：`MarkerError` にペインのバリアントは追加されず、レイアウトは実効レイアウトで利用できないペインをスキップします。

| `MarkerError` バリアント | 意味 |
|---|---|
| `DuplicateId { id }` | 同じ `MarkerId` がリストに複数回現れています。 |
| `InvalidLabel` | ラベルが空、空白のみ、複数行、または制御文字を含んでいます。 |
| `InvalidDetail` | 詳細にテキストがない、空白または制御文字の行がある、または行数が多すぎます。 |
| `TextTooLong { field, max_chars }` | テキストフィールドが文字数上限を超えています。 |
| `InvalidColorIndex { color_index }` | パレットインデックスが 8 以上です。 |
| `NonFiniteAnchor { field }` | アンカー座標が有限ではありません。 |

## 提出と検証

| ビューメソッド | 動作 |
|---|---|
| `replace_markers(markers, cx)` | 最初に `validate_markers` で完全なリストを検証し、`Result<(), MarkerError>` を返します。失敗時は古いマーカー、インタラクション状態、キャッシュ、イベントが変更されません。同一のリストは no-op です。成功時はマーカーのリビジョンが増え、ホバーまたは固定の id はその id がまだ存在し `MarkerDetail` を持つ場合のみ残ります。固定中のマーカーが存在する場合はホバー中のマーカーがクリアされます。 |
| `clear_markers(cx)` | すべてのマーカーとホバー/固定状態をクリアします。リストがすでに空の場合は `false` を返します。 |
| `markers()` | 現在のマーカーをホスト順で返します。`replace_markers` が呼ばれるまでは空です。 |
| `marker_layout_stats()` | 最後に構築されたシーンからの `MarkerLayoutStats` を返します。シーンがまだ構築されていない場合は既定値（GPUI `KLineChartView`）。 |
| `hovered_marker()` | 現在ホバー要約を表示しているマーカー id、または `None`。 |
| `active_marker()` | 詳細カードが固定されているマーカー id、または `None`。 |
| `dismiss_marker_detail(cx)` | 固定された詳細カードだけを閉じます。固定中のマーカーがない場合は `false` を返します。マーカーリストを変更せず、ホバー中のマーカーも設定しません。 |

- 検証はトランザクション的です。ビューは状態に触れる前に完全なリストを計算して検証するため、1 つでも不正なマーカーがあれば提出全体が拒否されます。
- ビューはホストの順序を保ち、id を再割り当てしたり並べ替えたりしません。
- 成功した提出はシーンキャッシュを無効にし、再描画を要求し、適切なマーカーイベントを発行します。

```rust
use klinegp::{ChartMarker, MarkerAnchor, MarkerDetail, MarkerId, MarkerShape, MarkerSide, MarkerStyle, OverlayColor, PaneId};

let marker = ChartMarker::new(
    MarkerId(1),
    MarkerAnchor::Bar {
        time_ms: 1_704_067_200_000.0,
        side: MarkerSide::Above,
    },
    "Earnings",
)
.expect("valid marker")
.with_pane(PaneId(1))
.with_style(MarkerStyle {
    color: OverlayColor::Palette(3),
    shape: MarkerShape::Flag,
})
.with_detail(MarkerDetail {
    title: Some("Q4 earnings".to_owned()),
    summary: Some("Revenue beat guidance".to_owned()),
    lines: vec![
        "Revenue +12% year over year".to_owned(),
        "Guidance raised".to_owned(),
    ],
});

view.replace_markers(vec![marker], cx).expect("valid markers");
```

## レイアウトと衝突回避

`layout_marker_frame_panes(series, viewport, solved, axis_scales, markers, hovered, active)` はすべての実効ペインをレイアウトします。`layout_marker_frame` と `layout_marker_bubbles` は `PaneId(0)` 用の単一ペインラッパーのままです。すべての座標はシーンローカルの論理ピクセルです。

- **Bubble**（既定）：12px テキスト、高さ 22px、左右パディング 8px、角丸 11px、アンカーとの間隔 8px、引出線の幅 1px。ラベルはアンカー x を中心に配置され、水平方向はプロット内側 4px にクランプされます。Above の上端は `anchor.y - 8 - 22`、Below の上端は `anchor.y + 8` です。Bubble はラベル形状であり、回避に参加します。
- **Dot**：アンカー投影を中心とする固定の `8 × 8` ドット（半径 4）。テキストも引出線も描かず、他の形状を避けたり押したりしません。ヒット矩形はドットのバウンディングボックスです。`label` は引き続き必須で、詳細カードのタイトルフォールバックとして使われます。
- **Flag**：高さ 18px、左右パディング 6px、角丸 2px のコンパクトな矩形ラベルで、アンカー x を中心に配置され、水平方向はプロット内側 4px にクランプされます。同じ 8px の間隔と、Bubble と同じアンカーからラベルへの 1px の引出線を使います。Flag はラベル形状であり、回避に参加します。
- `klinegp-core` がエクスポートするジオメトリ定数：`MARKER_DOT_DIAMETER`（8.0）、`MARKER_FLAG_HEIGHT`（18.0）、`MARKER_FLAG_PAD_X`（6.0）、`MARKER_FLAG_RADIUS`（2.0）、`MARKER_BUBBLE_HEIGHT`（22.0）、`MARKER_BUBBLE_PAD_X`（8.0）、`MARKER_BUBBLE_RADIUS`（11.0）、`MARKER_ANCHOR_GAP`（8.0）、`MARKER_STACK_GAP`（4.0）、`MARKER_EDGE_MARGIN`（4.0）、`MARKER_LEADER_WIDTH`（1.0）。
- 回避は `(pane, side)` ごとにグループ化されます：異なるペインのマーカーは決して衝突せず、各ペインは `Above` と `Below` のグループに分かれます。ラベル形状（Bubble と Flag）は **ホストリスト順** に 1 つずつ配置され、矩形が配置済みのものと交差する場合は、解消するかプロットの 4px インセットを超えるまでアンカーから押し離されます。同じ高さの場合、各ステップは形状自身の高さに `MARKER_STACK_GAP` を加えた値です（Bubble は 26px、Flag は 22px）。高さが混在する場合、ブロッカーの外側の端が基準になります：Above の上端 = `blocker.top - MARKER_STACK_GAP - own height`、Below の上端 = `blocker.bottom + MARKER_STACK_GAP` で、隣り合うものの間は少なくとも 4px 保たれます。余地のないマーカーはそのフレームだけスキップされ（`no_slot`）、側を反転することはなく、配置済みの形状を動かすこともありません。Dot は他の形状を避けずブロックもしないため、ドットとラベルは重なることがあります。
- `plot.width - 2 × 4px` より幅が広いラベルはスキップされ、`too_wide` として数えられます。
- `MarkerFrameLayout.bubbles` は名前を維持し、配置されたすべてのマーカー形状を保持します：実効ペイン順、次に各ペイン内のホストリスト順で並びます（形状がマーカーの順序を変えることはありません）。`hit_marker_bubble` はこのリストを逆順に検索するため、視覚的に最前面の形状が優先されます。ヒットテストは最終レイアウトを使うため、描画矩形とヒット矩形がずれることはありません。
- 詳細カードは 1 フレームにつき最大 1 つレイアウトされ、アクティブがホバーより優先されます。カードは所有ペインのプロット内に既存の規則で配置され（形状の右 14px、収まらなければ左、その後 6px の余白にクランプ）、アクセント/ボーダー色はマーカーの解決済み `OverlayColor` を使用します。テキストのサイズ計算と切り捨ては変わりません。
- スキップ理由はフレームごとで、ホストリストを変更しません。マーカーごとの優先順位：`unknown_pane`（ペインが実効レイアウトにない、または主 `PriceScale` がない） → `missing_bar`（Bar アンカーに正確なタイムスタンプがない/データがない） → `non_finite_anchor`（投影が非有限） → `outside_plot`（アンカーがペインプロットの外） → ラベル形状のみ：`too_wide` → `no_slot`。

## レイアウト統計

`MarkerLayoutStats` はフレームごとに生成され、`MarkerFrameLayout.stats` として公開されます。`KLineChartView::marker_layout_stats()` は最後に構築されたシーンの統計を返します（シーン前は既定値）。

| フィールド | 意味 |
|---|---|
| `total` | ホストリスト内のマーカー数。 |
| `placed` | このフレームで配置された形状。 |
| `skipped` | このフレームでスキップされたマーカー。 |
| `bubbles` / `dots` / `flags` | 形状別の配置済み形状。 |
| `skipped_unknown_pane` | 実効レイアウトに存在しない、または主スケールがないペイン。 |
| `skipped_missing_bar` | 正確なタイムスタンプがない、またはデータが欠けている Bar アンカー。 |
| `skipped_non_finite_anchor` | 非有限の投影/変換（非有限のビューポートを含む）。 |
| `skipped_outside_plot` | ペインプロット外のアンカー。有限の非正の `bar_width` もここに分類されます。 |
| `skipped_too_wide` | プロットのインセットが許すより幅が広いラベル形状。 |
| `skipped_no_slot` | プロット内に回避位置がない。 |
| `max_stack_depth` | 1 つの `(pane, side)` 上で正常に配置されたラベル形状の最大数（最初の 1 つを含む）。ラベル形状がなければ 0。これは配置数であり、衝突チェーンの深さについての主張ではありません。 |

- フレームごとの不変条件：`total == placed + skipped`、`skipped == sum of skipped_* fields`、`placed == bubbles + dots + flags`。
- ライフサイクル：`layout_marker_frame*` は統計を `MarkerFrameLayout.stats` に付加し、`BuiltScene.marker_layout` がシーンと一緒にキャッシュします。`replace_markers`/`clear_markers` とビューポートの変更は統計をリセットせず、次の描画前処理の成功後に更新します。シーンキャッシュをクリアするレイアウト変更は、シーンが再構築されるまで既定値を返します。

## インタラクション

- `MarkerDetail` を持つマーカーだけがインタラクティブです。詳細のないマーカーは描画されますが、ホバーとクリックを無視します。
- インタラクティブな配置済みマーカーをホバーすると要約カードを表示します。ヒット矩形は最終的な形状の矩形です（Dot では Dot のバウンディングボックス）。左クリックでマーカーを固定し、タイトル、要約、すべての詳細行を含む完全なカードを開きます。
- 別のインタラクティブなマーカーをクリックすると固定対象が切り替わります。現在固定中のマーカーをクリックすると固定が解除され、ホバーに戻ります。
- カード内のクリックは消費され、カードを開いたままにします。外部のクリックまたは `Escape` で固定カードを閉じます。
- マーカーカードが表示されている間は OHLC tooltip が抑制されます。カードが閉じると元の `TooltipFormatter` が復帰します。
- ポインターの離脱またはフォーカス喪失はホバーだけをクリアし、固定中のマーカーを保持します。
- マーカーが削除されたり、詳細を失ったり、描画できなくなったりした場合（スキップ、画面外、スロットなし）、ホストのリストを書き換えずに無効なホバー/固定状態がクリアされます。
- **キーボードナビゲーション**（GPUI）：`HotkeyAction::PreviousMarker` と `HotkeyAction::NextMarker` は既定で未修飾キーの `[` と `]` にバインドされています。ナビゲート可能な集合は、現在のレイアウトに配置され（任意の形状、任意のペイン）、`MarkerDetail` を持つマーカーです。アンカー時刻の昇順で並び、同値はホストリスト順に従って両端でラップします。アクティブなマーカーが集合内にあれば、Previous/Next はその隣へ移動します。ない場合（またはアクティブなマーカーが古いか集合にない場合）、Next は最初を、Previous は最後を選択します。選択すると `active_marker` を設定し、`hovered_marker` をクリアし、既存の `MarkerInteractionChanged` イベントを 1 回発行します。履歴を書き込まず、ビューポートや Overlay も変更しません。ターゲットがない場合、キーは消費されません。固定カードは既存のカード/入力譲渡ルール（`marker_cards_allowed`）に従います。[操作とショートカット](interaction.md)を参照してください。

## 永続化：`marker_store`

`klinegp::marker_store`（`klinegp` クレートルートでも再エクスポート）は完全なマーカーリストをバージョン付き JSON に変換し、また戻します。純粋なコーデックです：ファイル I/O を行わず、自動で読み込まず、ビューの `replace_markers` を呼び出すこともありません。

- `MARKER_FORMAT_VERSION = 1`。ドキュメントは `{"version":1,"markers":[...]}` で、各 `ChartMarker` につき `id`、`pane`、`anchor`、`label`、`style`、`detail` フィールドを持つ 1 オブジェクトです。JSON 形式：アンカーは `{"bar":{"time_ms":...,"side":"above"}}` または `{"point":{"time_ms":...,"price":...,"side":"below"}}`、スタイルは `{"color":{"palette":2},"shape":"bubble"}` または `{"color":{"custom":{"r":...,"g":...,"b":...,"a":...}},"shape":"dot"}`、side と shape は snake_case（`above`/`below`、`bubble`/`dot`/`flag`）です。
- 公開 API：`MarkerEnvelope { version: u32, markers: Vec<ChartMarker> }`（`new` と `validate` 付き）、`serialize_markers(&[ChartMarker]) -> Result<String, MarkerEnvelopeError>`、`deserialize_markers(&str) -> Result<Vec<ChartMarker>, MarkerEnvelopeError>`。
- `MarkerEnvelopeError::{Json(serde_json::Error), UnsupportedVersion { found, expected }, InvalidMarker { index, source }, DuplicateId { index, id }}`。`index` は `markers` 内の 0 始まりの位置です。
- 厳密性：受理されるのは `version == 1` のみです（`0` と `2+` は `UnsupportedVersion` を返します）。未知のフィールドはすべての階層（エンベロープ、マーカー、スタイル、詳細、`MarkerAnchor` ペイロードの内部）で拒否され、未知の列挙ラベルと欠落フィールドも同様です。検証は `overlay_store` と同じです：最初にバージョン、次に `markers` への単一パスで、0 始まりのインデックスでマーカーを検証し、その id を以前のエントリと照合します。最初の失敗が勝ちます（`InvalidMarker { index, source }`、または後のエントリに対する `DuplicateId { index, id }`）。`serialize_markers` は先に検証し、失敗は `Err` を返して部分的なリストや JSON を残しません。
- `marker_store` v1 は新しい形式で、移行すべき旧バージョンはありません。`overlay_store` v1/v2 は変わらず、`workspace_store` は v2 を書き出しつつ v1 も引き続き読み込め、マーカーはワークスペーススナップショットの一部ではありません。

## 優先度と譲渡ルール

マーカーのインタラクションは、より優先度の高いインタラクションに譲ります：

- アクティブな描画ツール、Overlay オブジェクトまたはハンドル、アクティブな描画またはドラッグセッション。
- ペイン間の区切り線のドラッグ、開いているパラメーターダイアログ、Overlay スタイルパネル。
- 展開されたグループ化ツールバーメニュー。

これらのいずれかがアクティブな間は、ホバーがクリアされ、クリックは通常のヒットテストパスへ渡されます。パラメーターダイアログとスタイルパネルの hex 入力はホットキーより前にキーボード入力を消費するため、それらがアクティブな間は `[`/`]` がナビゲートしません。グループ化ツールバーメニューが展開されている場合も、ターゲットが存在すればマーカーナビゲーションはアクティブなマーカーを選択しますが、`marker_cards_allowed` が false（パラメーターダイアログ、グループ化メニュー、スタイルパネルが開いている）の間は固定カードが隠れたままになり、既存のカード譲渡ルールに一致します。

## イベント

マーカーの変更は 2 つの `ChartEvent` バリアントで通知されます：

- `MarkersChanged { markers: Vec<ChartMarker> }` は `replace_markers` または `clear_markers` が実際にリストを変更したときに発火します。ペイロードは新しいフィールド（`pane`、`style.color`、`style.shape`）を運びます。
- `MarkerInteractionChanged { hovered_marker: Option<MarkerId>, active_marker: Option<MarkerId> }` はホバーまたは固定状態が変わったとき、キーボードナビゲーションを含めて発火します。

ペイロード、ディスパッチ順、サブスクリプション API は[イベント](events.md)を参照してください。`replace_markers` を一度も呼ばないホストはマーカーイベントを受け取りません。リンクグループはマーカー、アクティブマーカー、カードを決して交換しません。

## 制限

- マーカーは読み取り専用です。チャートからのマーカーの作成、編集、ドラッグ、削除はありません。
- マーカーは実効レイアウト内の任意のペインを対象とできますが、アンカーはそのペインの主価格軸のみを使用します。副 Y 軸はマーカーのアンカーになりません。別のペインを最大化して隠れているペインはそのフレームだけスキップされます。
- 利用できるのは 3 つの組み込み形状（`Bubble`、`Dot`、`Flag`）だけです。カスタム形状、アイコン、画像、リッチテキスト、アニメーションはなく、Dot は意図的にラベルテキストを描画しません。
- 色は 8 色 `series_palette` 用の `OverlayColor::Palette(index)` または RGBA の `OverlayColor::Custom(Color)` です。
- キーボードナビゲーション（`[`/`]`）、ホバー概要カード、固定詳細カードは GPUI 専用です。TUI は Marker のホバー状態を追跡しますが、ホバー概要カードは描画せず、固定詳細カード、キーボードマーカーナビゲーション、`ChartLinkGroup` リンクもありません（[ターミナル TUI](terminal.md)を参照）。Tab フォーカス、マーカー単位のアクセシビリティ意味論、プログラムによるオープン/選択 API はありません。
- マーカーは `overlay_store` または `workspace_store` に書き込まれません。`Series` が変わった後、ホストは時間の意味論に従ってマーカーを再提出する必要があります。古いアンカーはそのフレームだけスキップされます。永続化が必要な場合は `marker_store`（ホスト側）を使用してください。
- カードのテキストは推定幅と切り捨てを使い、スクロールしません。高密度のマーカーは描画領域の端でスキップされることがあります。

## 関連リンク

- [イベント](events.md) — 16 個のチャートイベントとマーカーイベントのディスパッチ方法。
- [描画とオーバーレイ](overlays.md) — 読み取り専用マーカーとは別のユーザー描画オブジェクト。
- [機能](capabilities.md) — 全機能面とグローバルな境界。
- [View API リファレンス](api-view.md) — `KLineChartView` のグループ別マーカーメソッドと `marker_layout_stats()`。
- [操作とショートカット](interaction.md) — 既定の `[`/`]` バインディングと `ChartLinkGroup` リンク。
