---
title: 操作とショートカット
description: ポインター、ホイール、キーボード操作、既定のホットキーバインディング、ダイアログとツールバーのキーボードナビゲーション、操作の優先順位を説明します。
---

# 操作とショートカット

このページでは、チャートがフォーカスを得た後の応答を説明します：マウス、ホイール、キーボード入力、既定のホットキーバインディング、ダイアログ、メニュー、イベントマーカーが優先される仕組み、そしてホストが提供すべきものです。ウィンドウ、フォーカス、ポインターキャプチャはホストが所有します。KLineGP はグローバルショートカットを登録せず、フォーカスのあるチャートの境界内でのみ入力を処理します。

## ポインターとホイール

- 左ボタンは選択、配置、ドラッグに使用します。メインペインでは、ポインターが `DRAG_START_THRESHOLD_PX = 3.0` 論理 px を超えて移動してからでないとパンが始まらないため、クリックが誤ってドラッグになることはありません。
- ホイールズームは `WHEEL_ZOOM_SENSITIVITY = 0.002` を使用し、ズーム係数はホイールデルタに対して指数的です。
- ポインターの移動でクロスヘアが更新され、バーへスナップして `CrosshairChanged` を発行します。
- 凡例の項目をクリックすると、そのインジケーター出力の可視性が切り替わります。凡例のパラメーター入口をクリックするとパラメーターダイアログが開きます。
- ペインの仕切りバーは、押下位置が仕切りバーのヒット許容範囲内にあるときにドラッグできます。`resizing_divider()` が有効な仕切りバーのドラッグを返します。
- Overlay の配置、選択、オブジェクト全体のドラッグ、アンカーハンドルの編集、ロック/非表示の動作は[描画とオーバーレイ](overlays.md)で、マーカーのホバーとクリック固定は[イベントマーカー](markers.md)で説明しています。
- プラットフォームのプライマリ修飾キー（macOS では Command、それ以外では Control）とクリックの組み合わせで、ドラッグせずに Overlay の選択を切り替えます。空のプロット上で Shift+ドラッグするとマーキーが描かれ、解放時に表示中のオブジェクトが選択されます。選択中の未ロックのオブジェクトをドラッグするとグループ全体が一緒に移動します。
- テキスト編集がホストモーダルの書き戻しを待っている間、Escape でキャンセルされ、外側のクリックはキャンセルして消費され、フォーカス喪失ではホストモーダルがコミットまたはキャンセルできるよう編集状態が保持され、その他のポインター/ホイール/キーのジェスチャーはブロックされます。[描画とオーバーレイ](overlays.md)を参照してください。
- 展開されたグループ化ツールバーメニューの外側をクリックすると折り畳まれます。スタイルパネル、パラメーターダイアログ、展開されたグループ化メニューはチャートのクリックより優先されます。
- メインペインのローソク足への左クリックがしきい値とヒットチェックを通過すると `CandleBarClicked` を発行します。メイン価格ペインが可視で、押下と解放が同じメインローソク足スロットとペインに当たり、ポインターの移動が `DRAG_START_THRESHOLD_PX`（3 論理 px）以内である必要があります。ズームまたはスクロールが無効でもクリック通知は抑制されません。空白領域、軸、凡例、アクティブな Overlay ツール/セッション、マーカーバブル、Overlay ツールバー、パラメーターダイアログ、グループ化メニュー/スタイルパネルのポップアップ、再試行バナー、区切り線、アクティブなマーカー、非表示のメインペインでは発行されません。
- ホイールズームと左ドラッグのパンは、ビューポートが実際に変わった場合、状態イベントの後（`VisibleRangeChanged` の後）に `ViewportAction` を発行します。ホイールズームはポインターが当たった可視ペインの `Zoom`、左ドラッグのパンはボタンが押されたペインの `Scroll`（当たったペインにフォールバック）です。キーボードの `Plus`/`Minus` は `Zoom`、左右の矢印 / `PageUp` / `PageDown` / `Home` / `End` は実効レイアウトの最初の可視ペインの `Scroll` を発行します。`ViewportActionKind` は `{ Zoom, Scroll }` です。無効化されたスイッチと効果のないジェスチャーは `ViewportAction` を発行しません。
- ペインの区切り線をドラッグしている間は `PanesChanged` を発行しません。ユーザーの解放、ドラッグを終えるマウス退出、フォーカス喪失時に、比率が変わった場合のみ先に `PanesChanged` を発行し、続いて正確に 1 回の `PaneDividerDragged` を発行します（`divider_index` は `resizing_divider()` と一致）。移動のない解放は `PaneDividerDragged` のみを発行します。

## 実行時のズームとスクロールのスイッチ

`ChartConfig.zoom_enabled` と `ChartConfig.scroll_enabled` はどちらも既定で `true` で、ユーザーのジェスチャーとショートカットアクションだけをゲートします：

- `zoom_enabled`：マウスホイールと `HotkeyAction::ZoomIn` / `ZoomOut` アクション（カスタムバインディングを含む）。
- `scroll_enabled`：左ボタンドラッグによるパン、キーボードの矢印 / `PageUp` / `PageDown` / `Home` / `End` ナビゲーション、`HotkeyAction::Scroll*` アクション（`ScrollToRealTime` を含む）。
- スイッチがオフのとき、対応する入力はビューポートや自動追従を変更せず、アクティブな Overlay セッションがない場合は未消費として返されます。プログラムによる `zoom_at_*`、`scroll_*`、`set_viewport` は常に機能します。ズームまたはスクロールを無効にすると対応するジェスチャーアクションだけが無効になり、`CandleBarClicked` 通知はキャンセルされません。
- パラメーターダイアログ、ツールバー、Overlay の描画とドラッグ、マーカー、仕切りバーのドラッグの優先順位は変わりません。
- 現在の値は `zoom_enabled()` / `scroll_enabled()` で読み、`set_zoom_enabled(enabled)` / `set_scroll_enabled(enabled)` で変更します。setter は設定を書くだけで、再描画もシーンキャッシュの無効化も行わず、クロスヘア、選択、アクティブなツールをクリアしません。同じ値なら `false` を返します。

## キーボードショートカット

ショートカットは正規化されたキーと固定のアクションセットを使用します。キー列挙型は名前付きキーと印刷可能文字を分けており、物理キー名が設定に混入しません。

### ホットキーキー

| `HotkeyKey` のバリアント | 正規化キー |
|---|---|
| `Character(char)` | 印刷可能な ASCII 文字 1 つ。英字は小文字化されます。 |
| `ArrowLeft` | 左矢印。 |
| `ArrowRight` | 右矢印。 |
| `ArrowUp` | 上矢印。 |
| `ArrowDown` | 下矢印。 |
| `Home` | Home。 |
| `End` | End。 |
| `PageUp` | PageUp。 |
| `PageDown` | PageDown。 |
| `Plus` | `+` または `=`。 |
| `Minus` | `-` または `_`。 |
| `Escape` | Escape。 |
| `Delete` | Delete。 |
| `Backspace` | Backspace。 |
| `Enter` | Enter または Return。 |
| `Tab` | Tab。 |
| `Space` | スペースキー。 |

### ホットキーアクション

| `HotkeyAction` のバリアント | 動作 |
|---|---|
| `ScrollLeft` | 1 ステップ左へパン（既定は Left）。 |
| `ScrollRight` | 1 ステップ右へパン（既定は Right）。 |
| `ScrollPageUp` | 1 ページ左へパン（既定は PageUp）。 |
| `ScrollPageDown` | 1 ページ右へパン（既定は PageDown）。 |
| `ScrollToStart` | 許可される最も左の位置へ移動（既定は Home）。 |
| `ScrollToEnd` | 自動追従できる最も右の位置へ移動（既定は End）。 |
| `ScrollToRealTime` | 最新位置へ戻り、自動追従を再度有効にします。 |
| `ZoomIn` | プロット中央を中心に拡大（既定は `+`/`=`）。 |
| `ZoomOut` | プロット中央を中心に縮小（既定は `-`/`_`）。 |
| `Cancel` | 現在の操作をキャンセルするかクロスヘアをクリア（既定は Escape）。 |
| `DeleteSelectedOverlay` | レガシーアクション：プライマリ選択中の Overlay を未ロックの場合に削除します。既存のホストコードのために残されていますが、0.7.0 では既定のバインディングはありません。 |
| `CopySelectedOverlays` | 選択中のすべての Overlay をビュー内クリップボードにコピーします（既定はプラットフォームのプライマリ+C）。 |
| `CutSelectedOverlays` | 選択中のすべての未ロック Overlay をアトミックにコピーして削除します。ロック中が混在する選択は拒否されます（既定はプラットフォームのプライマリ+X）。 |
| `PasteOverlays` | `PasteOffset::Auto` のルールでビュー内クリップボードを貼り付けます（既定はプラットフォームのプライマリ+V）。 |
| `DuplicateSelectedOverlays` | 固定の時間オフセットで選択を複製します（既定はプラットフォームのプライマリ+D）。 |
| `SelectAllOverlays` | 表示中のすべての Overlay を選択します（既定はプラットフォームのプライマリ+A）。 |
| `DeleteSelectedOverlays` | 選択中のすべての未ロック Overlay を 1 つの履歴エントリーとして削除します（既定は Delete と Backspace）。 |
| `ToggleTheme` | 上書きを維持したままダークとライトの基本テーマを切り替えます。 |
| `PreviousMarker` | 前のナビゲート可能なイベントマーカーを選択します（アンカー時刻順、ラップ）。既定は `[`。ターゲットが存在する場合のみキーを消費します。 |
| `NextMarker` | 次のナビゲート可能なイベントマーカーを選択します（アンカー時刻順、ラップ）。既定は `]`。ターゲットが存在する場合のみキーを消費します。 |
| `Suppress` | アクションを実行せずにキーを飲み込みます。 |

### 既定のバインディング

組み込みキーが有効でカスタムバインディングがない場合、チャートはキーを次のようにマップします：

| キー | 既定アクション |
|---|---|
| `ArrowLeft` | `ScrollLeft` |
| `ArrowRight` | `ScrollRight` |
| `PageUp` | `ScrollPageUp` |
| `PageDown` | `ScrollPageDown` |
| `Home` | `ScrollToStart` |
| `End` | `ScrollToEnd` |
| `Plus`（`+`/`=`） | `ZoomIn` |
| `Minus`（`-`/`_`） | `ZoomOut` |
| `Escape` | `Cancel`：操作をキャンセルし、メニューとダイアログを閉じ、クロスヘアをクリアします。 |
| プラットフォームのプライマリ+C / X / V / D / A | `CopySelectedOverlays` / `CutSelectedOverlays` / `PasteOverlays` / `DuplicateSelectedOverlays` / `SelectAllOverlays`。プラットフォームのプライマリ修飾キーは macOS では Command、それ以外では Control です。 |
| `Delete` / `Backspace` | `DeleteSelectedOverlays`：選択中のすべての未ロック Overlay を 1 つの履歴エントリーで削除します。ロックされた選択は保持されます。 |
| `[` | `PreviousMarker`：詳細カードを持つ前の配置済みマーカーを選択します。 |
| `]` | `NextMarker`：詳細カードを持つ次の配置済みマーカーを選択します。 |

`ScrollToRealTime` と `ToggleTheme` には既定のバインドがありません。`with_binding` でキーに割り当てます。既定の Undo/Redo キーバインディングはありません。ホストはビューの `undo`/`redo` API を呼び出します。プラットフォームの編集既定値と `[`/`]` のマーカー既定値は、`HotkeyBindings::default_bindings()` が公開する別の暗黙の既定レイヤーとして解決されます：`default_action_for(key, modifiers)` がそれを問い合わせ（`builtin_enabled` が false の場合は `None` を返します）、明示的な `bindings()` リストは空のままです。解決順序は明示的な `with_binding` → アプリケーションの `with_custom_binding` → `builtin_enabled` が true の間の既定レイヤー（プラットフォームの編集キーと `[`/`]` マーカーナビゲーション） → `builtin_enabled` が true のときの組み込みコアナビゲーションです。`HotkeyBindings::with_builtin_enabled(false)` は暗黙の既定値も無効にします（返されたバインディングを `set_hotkeys` で適用するか、`ChartConfig.hotkeys` で渡します）が、`[` や `]` に対する明示的な `with_binding` は先に確認されるため引き続き機能します。
- キーボードのパンは 1 ステップあたりプロット幅の `KEYBOARD_PAN_FRACTION = 0.1` 移動し、キーボードのズームは `KEYBOARD_ZOOM_FACTOR = 1.2` を乗算または除算します。どちらもコアのステートマシン定数です。

### カスタムバインディングと実行時の置き換え

- バインディングは `HotkeyKey`、`Modifiers` 値、`HotkeyAction` を組み合わせたもので、`HotkeyBinding::new(key, modifiers, action)` で構築します。マッチングには 5 つすべての修飾キーフラグ（`control`、`alt`、`shift`、`platform`、`function`）が完全一致する必要があります。
`HotkeyBindings::new()` は既定の設定を生成します。`with_binding`（組み込みアクションの上書きバインド）は `key + modifiers` を組み込みの `HotkeyAction` に対応づけ、`custom_bindings()` は `with_custom_binding` で追加したアプリ独自アクションのバインドを返し、`custom_action_for(key, modifiers)` は最後に一致したカスタム `id` を返します（last-wins：同じ `key + modifiers` は後から追加した方が優先されます）。
- `ChartConfig.hotkeys` は初期バインディングを設定します。`hotkeys()` は現在の値を読み、`set_hotkeys(hotkeys) -> bool` は実行時に置き換えます。同じ値の場合は `false` を返します。
チャートでキーイベントを処理する際の優先順位は、チャートのフォーカス確認 → モーダルなパラメーターダイアログのキー編集 / スタイルパネルの hex 入力 / グループツールバーメニューのキーナビゲーション / マーカー詳細の Escape（マーカーがアクティブなとき） → `with_binding` の明示的なバインド（`action_for` → `execute_hotkey_action`） → `with_custom_binding` のカスタムアクションのバインド（last-wins） → `default_action_for` を通じて照会される既定バインディング（プラットフォームの編集キー、`[`/`]` マーカーナビゲーション、いずれも `builtin_enabled` が true の間のみ） → `builtin_enabled` による組み込みの矢印・ズーム・Escape ナビゲーション、の順です。`HotkeyBindings::with_builtin_enabled(false)` は既定レイヤーと組み込みコアナビゲーションを無効化しますが（`builtin_enabled` がこのスイッチを読みます）、明示的な上書きやカスタムバインドはそのスイッチ判定より前に確認されるため有効なままです。バインディングは `set_hotkeys` または `ChartConfig.hotkeys` を通じて適用します。

```rust
use klinegp_core::Modifiers;
use klinegp_gpui::{HotkeyAction, ChartConfig, HotkeyBindings, HotkeyKey};

// All five Modifiers flags must match exactly; this binding presses only Shift.
let shift = Modifiers {
    shift: true,
    ..Modifiers::default()
};

let hotkeys = HotkeyBindings::new()
    .with_binding(HotkeyKey::Character('l'), shift, HotkeyAction::ScrollLeft)
    .with_binding(HotkeyKey::Character('t'), Modifiers::default(), HotkeyAction::ToggleTheme)
    .with_builtin_enabled(true);

let config = ChartConfig {
    hotkeys: hotkeys.clone(),
    ..ChartConfig::default()
};

// Replace at runtime: returns false when the value is equal.
let changed = view.set_hotkeys(config.hotkeys.clone());
```

### アプリケーション独自のホットキー

- `CustomHotkeyBinding { pub id: SmolStr, pub key: HotkeyKey, pub modifiers: Modifiers }`（`Clone, Debug, PartialEq, Eq` を導出）。`CustomHotkeyBinding::new(id: impl Into<SmolStr>, key: HotkeyKey, modifiers: Modifiers) -> Result<CustomHotkeyBinding, HotkeyBindingError>` は空白のみでない UTF-8 バイト長 `1..=128` の id を要求（`id` はアプリのアクション id 文字列、最大 128 バイト）。検証エラーは `HotkeyBindingError`（`thiserror` によるエラー列挙：`EmptyId` は空または空白のみ、`IdTooLong` は 128 バイト超）。
- `HotkeyBindings::with_custom_binding(binding) -> Self` はビルダー形式でバインドを追加し、`custom_bindings() -> &[CustomHotkeyBinding]` は追加順にスライスを返し、`custom_action_for(key, modifiers) -> Option<&SmolStr>` は一致する id を返します。置き換える場合は `HotkeyBindings` を作り直すか `custom_bindings()` から再構築してください。組み込み `HotkeyAction` を上書きする `with_binding(key, modifiers, action)` と、イベントとして発行されるアプリの動作 id を割り当てる `with_custom_binding(binding)` を混同しないでください。
- カスタムバインドは `with_builtin_enabled(false)` で組み込みナビゲーションを無効にしても、組み込みスイッチの前に評価されるため動作します。カスタムバインドが一致すると常にそのキーを消費し（`stop_propagation`）、ホストがリスナーを一つも登録していなくてもパニックせず、ビューポートにも影響しません。一致時には `subscribe_chart_events` のコールバックと `ChartEventListener` の実装へ、単独の `ChartEvent::CustomHotkey { id: SmolStr }` をディスパッチします。チャート状態のスナップショットは変更せず、状態比較バッチにも入りません。`klinegp` と `klinegp-gpui` はどちらも `SmolStr`、`CustomHotkeyBinding`、`HotkeyBindingError` を再エクスポートしています。

```rust
use klinegp::{ChartEvent, CustomHotkeyBinding, HotkeyKey, SmolStr};
use klinegp_core::Modifiers;

let binding = CustomHotkeyBinding::new(
    "order.cancel_all",
    HotkeyKey::Character('k'),
    Modifiers { control: true, ..Modifiers::default() },
).expect("1..=128 byte non-blank id");
let action_id: &SmolStr = &binding.id;

let hotkeys = view.hotkeys().clone()
    .with_custom_binding(binding)
    .with_builtin_enabled(false); // custom bindings still fire
view.set_hotkeys(hotkeys); // returns false if equal to current

let subscription = view.subscribe_chart_events(|event| {
    if let ChartEvent::CustomHotkey { id } = event {
        println!("custom hotkey action: {id}");
    }
});
// Later: view.unsubscribe_chart_events(subscription);
let _ = action_id;
```

### マーカーのキーボードナビゲーション

- `HotkeyAction::PreviousMarker`（既定 `[`）と `HotkeyAction::NextMarker`（既定 `]`）は、最新のシーンレイアウトで配置され **かつ** `MarkerDetail` を持つマーカーを巡回します。配置されたすべての形状（`Bubble`、`Dot`、`Flag`）とすべてのペインが対象です。配置されていない、スキップされた、画面外の、detail のないマーカーは候補になりません。
- 候補はアンカー時刻（`time_ms`）の昇順で並び、同値の場合はホストリスト順を維持します。ペイン順、形状、レイアウト順はナビゲーション順に影響しません。ナビゲーションは両端でラップし、候補が 1 つだけの場合は両方向ともそれを選択します。
- `active_marker` が候補集合に含まれる場合、Next は次のエントリを、Previous は前のエントリを選択します。アクティブなマーカーがない場合、またはアクティブ id が古いか集合に含まれない場合、Next は最初のエントリを、Previous は最後のエントリを選択します。
- 選択すると `active_marker = Some(id)` を設定し、`hovered_marker` をクリアし、UI リビジョンをインクリメントし（シーンキャッシュキーが変わるため次の描画前処理で再構築されます）、再描画を要求した後、既存のマーカーイベントパスを通じて `MarkerInteractionChanged` を正確に 1 回発行します。Overlay 履歴の書き込みや、ビューポート、Overlay、アクティブツール、テーマ、マーカーリストの変更は行いません。
- シーンがない場合、配置された候補がない場合、detail を持つマーカーがない場合、アクションは `false` を返しキーは消費されないため、通常の処理が続きます。パラメーターダイアログとスタイルパネルの hex 入力はホットキーより前にキーボード入力を消費するため、それらがアクティブな間は `[`/`]` はナビゲートしません。グループ化ツールバーメニューが展開されている場合も `[`/`]` は引き続きナビゲート（マーカーを選択）しますが、固定カードは隠れたままです（パラメーターダイアログ、グループ化メニュー、スタイルパネルが開いている間は `marker_cards_allowed` が false です）。固定カードは既存の `marker_cards_allowed` と入力譲渡のルールに従い、カードが隠れている間もアクティブなマーカーは選択されたまま残ります。
- 既定の `[`/`]` バインディングは暗黙の既定バインディングレイヤーにあります：`default_action_for` は `builtin_enabled` が true のときにそれらを返し、`HotkeyBindings::with_builtin_enabled(false)` で無効になり（`set_hotkeys` または `ChartConfig.hotkeys` を通じて適用）、同じキーに対する明示的な `with_binding`（例えば `]` を `PreviousMarker` に再マッピングする）は既定を上書きし、組み込み既定が無効でも引き続き機能します。プログラムによるマーカーのオープン/選択 API はありません。キーは `HotkeyBindings::with_binding` で設定するか、GPUI のキーイベントを送信してください。TUI ホストはこのナビゲーションを実装していません（[ターミナル TUI](terminal.md)を参照）。

## ダイアログ、メニュー、グループ化ツールバーのキーボード

- パラメーターダイアログの編集はホットキーより優先されます。ダイアログが開いている間は型入力を受け付け、カスタムインジケーターでは空のフィールドの先頭にマイナス記号を入力でき、確定、キャンセル、エラー表示をサポートします。
- グループ化ツールバーメニューが展開され、チャートのラッパーにフォーカスがあるとき、修飾キーなしの矢印キー、`Home`/`End`、または `Tab`/`Shift+Tab` が、フォーカスをチャートラッパーの外へ移動せずにメニュー内の保留ハイライトを巡回します。`Enter`/`Space` はハイライトされたツールを確定し、`Escape` はメニューを折り畳み、ハイライトがない場合の `Enter`/`Space` は何も確定しません。
- マウスでグループボタンまたはメニュー項目をクリックするとフォーカスがチャートラッパーへ戻るため、キーボード操作をすぐに続けられます。
- メニューが展開されている間、別のグループボタンにホバーするとメニューが切り替わります。ホバーで切り替えた後の最初のクリックは通常の展開として固定され、2 回目のクリックで折り畳まれます。メニューが閉じているときはホバーしても展開しません。

## 操作の優先順位、フォーカス、アクセシビリティ

- イベントマーカーの操作は、アクティブな描画ツール、Overlay オブジェクトまたはハンドル、進行中の描画・ドラッグセッション、仕切りバーのドラッグ、パラメーターダイアログ、スタイルパネル、展開されたグループ化メニューに譲ります。
- フォーカスを失うと（`FocusLost`）、仕切りバーのドラッグが終了し、ダイアログとメニューの状態および進行中のポインターセッションがクリアされます。
- ポインターが離れるとクロスヘアとホバー状態がクリアされ、進行中の操作の一時状態がリセットされます。固定されたマーカー詳細は開いたまま残り、左ボタンを押したままのドラッグは `Leave` を送信しません。
- `Tab` でチャートにフォーカスできます。`accessibility_summary() -> SharedString` は銘柄、期間、バー数、Overlay 数、選択、アクティブツール、テーマのローカライズされた概要を返します。キーボードアクションのマッピングはチャートがフォーカスを持つ間のみ適用されます。

## ビューのリンク（`ChartLinkGroup`）

`ChartLinkGroup` は GPUI 専用でホストが作成する共有ハンドルで、メンバーの `KLineChartView` エンティティ間で **メインペイン**（`PaneId(0)`）の可視時間ウィンドウとクロスヘアをミラーします。依存関係もグローバル状態も追加しません。

- **API：** `ChartLinkGroup::new()` は空のグループを作成し、`member_count()` は有効なメンバーを報告し（解放されたビューを遅延的に削除）、`Default` は空のグループを返します。ハンドルは `Clone` で、すべてのクローンが 1 つのメンバーシップテーブルを共有します。`!Send`/`!Sync`（`Rc<RefCell<...>>`）であり、GPUI メインスレッドでのみ使用する必要があります。ビューは `link_group() -> Option<&ChartLinkGroup>` と `set_link_group(Option<ChartLinkGroup>, cx) -> bool` を公開します。`klinegp-gpui` がこの型を定義し、`klinegp` が再エクスポートします。
- **メンバーシップ：** グループは `WeakEntity<KLineChartView>` メンバーのみを保存するため、ビューの寿命を延ばすことはありません。解放されたメンバーは次のメンバーシップ操作または同期時に遅延的に削除されます。グローバルレジストリはありません：ホストがグループを作成し、クローンを配布します。同じ共有グループを渡すと `false` を返します。別のグループを渡すとビューを旧グループから登録解除して新しいグループに登録します。`None` は現在のグループから離脱します。参加/切り替え/離脱はパッシブで、ビューポートやクロスヘアの状態を即座にコピーせず（現在のウィンドウが基準になります）、通知も行わず、`ChartState` やシーンキャッシュも変更しません。グループはどの `ChartEvent` ペイロードの一部でもなく、シリアライズされず、ワークスペーススナップショットにも保存されません。
- **範囲：** リンクされるのはメインペインの可視時間ウィンドウとクロスヘアのみです。他のペイン、Overlay オブジェクト、マーカーリスト/ホバー/アクティブ/詳細カード、選択、アクティブツール、履歴、テーマ、インジケーター、ロケールはリンクされません。KLineGP は TUI 用に `ChartLinkGroup` を実装していません。
- **トリガー：** メインペインの可視時間ウィンドウまたはクロスヘアへの **ローカル** な変更は、ローカルビューが自身の状態を更新し自身のイベントをディスパッチした後に、他のメンバーへブロードキャストされます。これにはポインター/ホイールジェスチャー、`set_viewport`、スクロール/ズーム API、データおよびリアルタイム更新、メインペインのプロット幅を変えるウィンドウやレイアウトのサイズ変更、ペインの最大化/復元、コンパクト価格軸の切り替え、自動追従の自動再配置が含まれます。実際のスナップショット変更のみがブロードキャストされ、変化のないウィンドウ/クロスヘアはブロードキャストしません。グループ外のビューは影響を受けません。
- **時間ウィンドウのマッピング：** ソースのメインペインプロットの左右の端は `x_to_index` を通じて連続インデックスに、ソースの `Series::float_index_to_time` を通じて `[t_left, t_right]` にマッピングされます（有限で `t_right > t_left`、そうでなければそのラウンドはスキップされます）。ターゲットはそれらの時刻を自身の `Series::time_to_float_index` を通じて `j_left`/`j_right` にマッピングします（有限で `j_right > j_left`）。次に `bar_width = target_plot.width / (j_right - j_left)`、`right = j_right` とし、ターゲット自身の `right_padding_ratio` を維持します。変換された `bar_width` が非有限または `[MIN_BAR_WIDTH, MAX_BAR_WIDTH]` の範囲外の場合、そのメンバーは完全にスキップされます。値が歪んだビューへクランプされることはありません。それ以外の場合、ターゲットは内部のリンク適用パス（公開の `set_viewport` ブロードキャストパスではありません）を通じて、通常のビューポート変更と同じ `clamp_viewport`/`is_auto_follow` 計算を適用します。ソースの自動追従フラグはコピーせず、ターゲットデータがソースウィンドウより短い場合は自身のクランプ結果を受け入れます。
- **クロスヘアのマッピング：** ソースクロスヘアのバータイムスタンプ `ts` は、ターゲット内で **包含バー** によって特定されます：`ts_i <= t` を満たす最大インデックス `i`（したがって `t` は `[ts_i, ts_{i+1})` にあるか、最後のバー以降です）。`t` がターゲットの最初のバーより前、またはターゲットが空の場合、ターゲットのクロスヘアはクリアされます。ターゲットバーの中心は、適用されたビューポートの下でのターゲットメインペインのプロット内にある必要があり、そうでなければ古いクロスヘアが残らないようターゲットのクロスヘアはクリアされます。y 座標は `target_plot.top() + clamp((source_y - source_plot.top()) / source_plot.height, 0, 1) × target_plot.height` です。非有限の結果はターゲットのクロスヘアをクリアします。ソースのクロスヘアが `None`（ポインター退出、フォーカス喪失、Escape、手動クリア）の場合は、すべてのメンバーのクロスヘアがクリアされます。変更されたターゲット状態のみが適用されます。
- **適用とイベント：** ピアは変更された状態のみを内部のリンク適用エントリを通じて適用し、通常の `cx.notify()` + `ChartState` パスに従って、変更された種類ごとに既存の `VisibleRangeChanged`/`CrosshairChanged` イベントを自身から 1 回ずつ発行します（1 回のラウンドで両方が変わる場合は 1 つの状態バッチにまとめられ、`VisibleRangeChanged` が `CrosshairChanged` より先です）。リンクされた適用は `ViewportAction` を発行せず、ソースへ再ブロードキャストしません。ソース自身のイベントはピアが更新される前に 1 回だけディスパッチされます。`ChartEvent` のバリアントは変わりません（依然 16 個）。リスナーコールバックは同期的なブロードキャストのままなので、ピアのイベントはソースの操作中にディスパッチされることがあります。コールバックは同じビューを同期的に変更してはいけません（既存のルール）。
- **フィードバックループなし：** グループはラウンド中保持される `syncing` ガードを持ちます（RAII で、アンワインド時もリセットされます）。アクティブな間、同期中のメンバーからのブロードキャスト要求は無視されます。ピアを更新する前に、グループは弱参照メンバーのスナップショットを取り内部の借用を解放するため、メンバーシップを問い合わせるピアのパスが `RefCell` に再入することはできません。各メンバーは 1 ラウンドにつき最大 1 回適用されます。
- **失敗とアタッチ：** 無効なターゲット、ラウンド中に解放されたビュー、実効的なメインペインのプロットがない場合、空のターゲット `Series`、時刻/インデックスの変換失敗は、エラーを出さず他のメンバーを中断せずにそのメンバーをスキップします。ビューポート変換が失敗した場合、そのメンバーはラウンド全体でスキップされます（そのラウンドで古いクロスヘアをクリアしないことも含みます）。有効なメインペインのプロットがないソースはブロードキャストしません。グループへのアタッチはパッシブなので、参加しても既存のビューポートやクロスヘアがコピーされることはありません。

## タッチと狭い画面

- 960 px 未満または粗いポインターの場合は、ドキュメントホームページのターミナルと埋め込みプレビューがタッチレイアウトに切り替わり、ホストコントロール（再生/一時停止、テーマ、期間、速度、リセット）が埋め込み iframe を操作します。完全版デモ自体にはタッチレイアウトがありません。
- iframe は 1280×596 の固定論理ビューポートを維持して比例縮小されるため、タッチでフレーム内のチャートを直接操作することはありません。
- チャートを直接操作するには完全版デモが必要です。[Web デモ](web-demo.md)を参照してください。

## 制限

- `with_binding` はキーを定義済みの `HotkeyAction` バリアントにのみ対応づけます。`with_custom_binding` はチャート内の任意のコールバックを実行したり状態を直接変更したりせず、`ChartEvent::CustomHotkey` をホストのリスナーに通知し、ホストが処理を行います。任意のキーシーケンスや OS グローバルなホットキー登録は引き続きありません。
- マーカーのキーボードナビゲーションは、配置され detail を持つマーカーの中からアクティブなマーカーを選択するだけです。プログラムによるオープン API、Tab フォーカス、マーカー単位のアクセシビリティ意味論はありません。
- `ChartLinkGroup` は 1 プロセス内の GPUI ビューのメインペインの時間ウィンドウとクロスヘアのみをリンクします。他のペイン、Overlay、マーカー、選択、ツール、テーマ、インジケーター、履歴は同期せず、ウィンドウ間/プロセス間のサポートもグローバルレジストリもなく、TUI も実装していません。アタッチはパッシブで、変換に失敗したメンバーは歪んだ状態へクランプされるのではなくスキップされます。
- 修飾キーは完全一致が必要で、部分一致や前方一致はありません。
- グループ化ツールバーにはカスタムグループ、並べ替え、検索がありません。
- 各コントロールを順に巡るプログラム的なキーボードフォーカストラップはありません。
- タッチと狭い画面の操作はプレビューホストのみが提供し、チャートビュー自体は提供しません。
- 既定の編集バインディングは `bindings()` では返されません。明示的またはカスタムのバインディングを上書きせず、従来の `DeleteSelectedOverlay` アクションに 0.7.0 の既定キーはありません。
- 組み込みのインラインテキストエディターや IME 入力パスはありません。テキスト編集はホストモーダルの要求/書き戻し API（`begin_overlay_text_edit` / `commit_overlay_text_edit` / `cancel_overlay_text_edit`）を通じて提供されます。

## 関連リンク

- [設定とレイアウト](api-config.md) — `ChartConfig.hotkeys` とその他のビュー設定フィールド。
- [描画とオーバーレイ](overlays.md) — 描画、選択、ドラッグ、ツールバーコントロール。
- [イベントマーカー](markers.md) — マーカーのホバー、固定、Escape による解除。
- [Web デモ](web-demo.md) — 埋め込みプレビューのタッチレイアウトとホストコントロール。
- [イベント](events.md) — `CrosshairChanged` とその他のチャートイベント。
