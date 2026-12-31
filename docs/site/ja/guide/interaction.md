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

`ScrollToRealTime` と `ToggleTheme` には既定のバインドがありません。`with_binding` でキーに割り当てます。既定の Undo/Redo キーバインディングはありません。ホストはビューの `undo`/`redo` API を呼び出します。プラットフォームの編集既定値は別の暗黙の既定レイヤーとして解決されます：`default_action_for(key, modifiers)` がそれを問い合わせ、明示的な `bindings()` リストは空のままです。解決順序は明示的な `with_binding` → アプリケーションの `with_custom_binding` → プラットフォームの編集既定値 → `builtin_enabled` が true のときの組み込みナビゲーションです。`set_builtin_enabled(false)` は暗黙の編集既定値も無効にします。
- キーボードのパンは 1 ステップあたりプロット幅の `KEYBOARD_PAN_FRACTION = 0.1` 移動し、キーボードのズームは `KEYBOARD_ZOOM_FACTOR = 1.2` を乗算または除算します。どちらもコアのステートマシン定数です。

### カスタムバインディングと実行時の置き換え

- バインディングは `HotkeyKey`、`Modifiers` 値、`HotkeyAction` を組み合わせたもので、`HotkeyBinding::new(key, modifiers, action)` で構築します。マッチングには 5 つすべての修飾キーフラグ（`control`、`alt`、`shift`、`platform`、`function`）が完全一致する必要があります。
`HotkeyBindings::new()` は既定の設定を生成します。`with_binding`（組み込みアクションの上書きバインド）は `key + modifiers` を組み込みの `HotkeyAction` に対応づけ、`custom_bindings()` は `with_custom_binding` で追加したアプリ独自アクションのバインドを返し、`custom_action_for(key, modifiers)` は最後に一致したカスタム `id` を返します（last-wins：同じ `key + modifiers` は後から追加した方が優先されます）。
- `ChartConfig.hotkeys` は初期バインディングを設定します。`hotkeys()` は現在の値を読み、`set_hotkeys(hotkeys) -> bool` は実行時に置き換えます。同じ値の場合は `false` を返します。
チャートでキーイベントを処理する際の優先順位は、チャートのフォーカス確認 → モーダルなパラメーターダイアログのキー編集 / スタイルパネルの hex 入力 / グループツールバーメニューのキーナビゲーション / マーカー詳細の Escape → `with_binding` の明示的なバインド（`action_for` → `execute_hotkey_action`） → `with_custom_binding` のカスタムアクションのバインド（last-wins） → `builtin_enabled` による組み込みの矢印・ズーム・Escape ナビゲーション、の順です。`set_builtin_enabled(false)` は組み込みナビゲーションを無効化しますが（`builtin_enabled` がこのスイッチを読みます）、カスタムバインドはそのスイッチ判定より前に実行されるため有効なままです。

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

## タッチと狭い画面

- 960 px 未満または粗いポインターの場合は、ドキュメントホームページのターミナルと埋め込みプレビューがタッチレイアウトに切り替わり、ホストコントロール（再生/一時停止、テーマ、期間、速度、リセット）が埋め込み iframe を操作します。完全版デモ自体にはタッチレイアウトがありません。
- iframe は 1280×596 の固定論理ビューポートを維持して比例縮小されるため、タッチでフレーム内のチャートを直接操作することはありません。
- チャートを直接操作するには完全版デモが必要です。[Web デモ](web-demo.md)を参照してください。

## 制限

- `with_binding` はキーを定義済みの `HotkeyAction` バリアントにのみ対応づけます。`with_custom_binding` はチャート内の任意のコールバックを実行したり状態を直接変更したりせず、`ChartEvent::CustomHotkey` をホストのリスナーに通知し、ホストが処理を行います。任意のキーシーケンスや OS グローバルなホットキー登録は引き続きありません。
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
