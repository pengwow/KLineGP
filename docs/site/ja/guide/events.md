---
title: イベント
description: 16 種類の ChartEvent バリアント（10 種類の状態バッチイベント、ジェスチャー/アクションイベント、CustomHotkey、2 種類のホストモーダルテキスト編集イベント）、固定のディスパッチ順、ChartEventListener、動的サブスクリプションのベースライン意味論。
---

# イベント

KLineGP は 16 種類の `ChartEvent` バリアントでホストコードへ通知します。そのうち 10 種類は公開状態の変化を報告し、固定順の状態バッチを構成し、ビューが変更を適用した後に同期的にディスパッチされるため、コールバックは一貫したスナップショットを観察します。`ViewportAction`、`CandleBarClicked`、`PaneDividerDragged` は状態イベントの後に追加されるジェスチャー/アクションイベントです。`CustomHotkey` はカスタムホットキーバインディングが一致したときに単独でディスパッチされます。`OverlayTextEditRequested` と `OverlayTextEditClosed` はホストモーダルのテキスト編集ループを閉じます。イベントは公開値だけを運び、エンティティや可変参照は含みません。`ChartEvent` は `#[non_exhaustive]` なので、定義元クレート外の `match` には `_` のフォールバックアームが必要です。

## イベントモデル

- `ChartEvent` のペイロードは公開値のみを含みます：状態イベントでは変更後の状態値、`CustomHotkey` ではバインドのアクション `id`（`SmolStr`、`klinegp` と `klinegp-gpui` が再エクスポート）を運びます。`KLineChartView`、エンティティハンドル、可変参照は決して含みません。
- 1 回の操作が複数のイベントを生成することがあります（たとえば Overlay の追加はリストと選択の両方を変えることがあります）。それらは固定の順序でディスパッチされます。
- リスナーコールバックが登録されていない場合、ビューはスナップショットも比較も行わないため、アイドルパスにオーバーヘッドはありません。
- 状態バッチのイベントは実際の変更の後にのみ発行されます。同じ値の設定や状態を変えない要求ではイベントは出ません。アクションイベント（`CustomHotkey`、`OverlayTextEditRequested`、`OverlayTextEditClosed`）は通知であり、トリガーとなる操作で状態スナップショットの比較なしに発行されます。

## イベント

| バリアント | ペイロード | 発火タイミング |
|---|---|---|
| `VisibleRangeChanged` | `{ viewport: Viewport, auto_follow: bool, range: Option<Range<usize>>, bar_count: usize }` | ビューポート、自動追従フラグ、メインの可視範囲、シリーズ長のいずれかが変わったとき。`range` はオーバースキャンを含む `PaneId(0)` の可視範囲で、レイアウト前は `None` です。`bar_count` は形成中のバーを含みます。 |
| `CrosshairChanged` | `{ crosshair: Option<CrosshairState> }` | スナップされたクロスヘアの状態が変わったとき。`None` にクリアされた場合も含みます。 |
| `OverlaysChanged` | `{ overlays: Vec<Overlay> }` | Overlay のリスト、アンカー、スタイル、テキスト、ロック、可視性が変わったとき。ペイロードは非表示やロック済みを含む全 Overlay のコピーで、描画順です。選択だけの変更やアクティブツールだけの変更では発火しません。 |
| `SelectionChanged` | `{ selected_overlay: Option<OverlayId>, selected_overlays: Vec<OverlayId> }` | プライマリ選択または複数選択が変わったとき。選択解除も含みます。`selected_overlays` は描画順、`selected_overlay` はプライマリ id です。 |
| `OverlayToolChanged` | `{ tool: Option<OverlayKind> }` | アクティブな描画ツールが変わったとき。選択モード（`None`）に戻った場合も含みます。 |
| `MarkersChanged` | `{ markers: Vec<ChartMarker> }` | `replace_markers` または `clear_markers` でマーカーリストが実際に変わったとき。ペイロードはホスト順の全マーカーのコピーです。 |
| `MarkerInteractionChanged` | `{ hovered_marker: Option<MarkerId>, active_marker: Option<MarkerId> }` | ホバープレビューまたは固定詳細の状態が変わったとき。クリアされた場合と、`PreviousMarker`/`NextMarker` キーボードナビゲーションがアクティブなマーカーを選択した場合も含みます。 |
| `RealtimeStatusChanged` | `{ status: RealtimeStatus }` | リアルタイム購読の状態が実際に変わったとき：開始・停止、購読の成功・失敗、更新チャネルの閉鎖、またはロード・切り替え・データ置換による自動クリーンアップ。実際の状態変化ごとに 1 回だけ発火します。 |
| `PanesChanged` | `{ panes: Vec<Pane>, maximized: Option<PaneId> }` | 構成されたペインレイアウトが実際に変わったとき。ペインの数と順序、各ペインの `id`、`kind`、`height_ratio`、および最大化ペインを比較し、`y_axes` または `indicators` だけの変更では発火しません。`panes` は最大化中でも完全な構成レイアウトで、`maximized` は一時的な最大化ペインを別途報告します。 |
| `HistoryChanged` | `{ can_undo: bool, can_redo: bool, undo_depth: usize, redo_depth: usize }` | 編集、undo、redo、クリア、ワークスペース復元の後に、Overlay 編集履歴の利用可否またはスタックの深さが変わったとき。機能ビットはスタックが非空であることだけを報告し、パラメーターダイアログ、テキスト編集、ポインタージェスチャーなどの一時的なゲートは含みません。 |
| `ViewportAction` | `{ pane: PaneId, kind: ViewportActionKind, viewport: Viewport }` | ズームまたはスクロール操作が横方向のビューポートを実際に変えたとき。状態イベントの後（`VisibleRangeChanged` の後）に、1 操作につき 1 イベントでディスパッチされます。`ViewportActionKind` は `{ Zoom, Scroll }` です。 |
| `CandleBarClicked` | `{ pane: PaneId, data_index: usize, bar: Bar }` | ユーザーがメインペインのローソク足を左クリックしたとき。押下と解放が `DRAG_START_THRESHOLD_PX`（3 論理 px）以内で同じメインペインのローソク足スロットとペインに当たる必要があります。`data_index` は形成中のバーを含み、`bar` はイベント時点の現在の `Series` と一致します。空白領域、軸、他のペイン、凡例/Overlay/マーカー/ツールバー/ダイアログ/ポップアップのヒット、区切り線、アクティブな Overlay ツールまたはセッションでは何も発行されません。 |
| `PaneDividerDragged` | `{ divider_index: usize, left: PaneId, right: PaneId }` | ユーザーがペイン区切り線のドラッグを終えたとき（マウス解放、ドラッグを終えるマウス退出、フォーカス喪失）。1 回のドラッグにつき正確に 1 回発行されます。`divider_index` は `resizing_divider()` と一致し、`left` / `right` はドラッグ開始時の隣接ペイン id です。ドラッグ中に `PanesChanged` は発行されません。終了時は比率が実際に変わった場合にのみ先に `PanesChanged` が発行され、その後に `PaneDividerDragged` が続きます。 |
| `CustomHotkey` | `{ id: SmolStr }` | `CustomHotkeyBinding`（`with_custom_binding`）の組み合わせが一致（モーダル UI や `with_binding` に未消費）。単独ディスパッチで状態スナップショットのバッチ外です。 |
| `OverlayTextEditRequested` | `{ overlay: OverlayId, current_text: String }` | ホストモーダルのテキスト編集リカバリーパスが、既存の表示中で未ロックのテキスト系 Overlay の編集に入ったとき（`begin_overlay_text_edit` またはダブルクリック）。ビューはホストが `commit_overlay_text_edit` または `cancel_overlay_text_edit` を呼ぶのを待ち、インラインエディターは作成しません。 |
| `OverlayTextEditClosed` | `{ overlay: OverlayId, committed: bool }` | テキスト編集セッションが終了したとき。`committed: true` はテキストを変更した成功コミットの後にのみです。キャンセル、未変更のコミット、Escape、外側のクリック、オブジェクトの削除/非表示/ロック、ワークスペース復元は `committed: false` を発行します。同じ操作からの状態イベントの後に、セッションごとに正確に 1 回常に発行されます。 |

## ディスパッチ順とルール

- 状態バッチの固定順序は `VisibleRangeChanged` → `CrosshairChanged` → `OverlaysChanged` → `SelectionChanged` → `OverlayToolChanged` → `MarkersChanged` → `MarkerInteractionChanged` → `RealtimeStatusChanged` → `PanesChanged` → `HistoryChanged` です。
- `ViewportAction`、`CandleBarClicked`、`PaneDividerDragged`、`OverlayTextEditRequested`、`OverlayTextEditClosed` は、同じ操作の状態イベントの後に追加されるアクションイベントです（コミットの場合：`HistoryChanged` と `OverlaysChanged`、その後 `OverlayTextEditClosed { committed: true }`）。`CustomHotkey` は `with_custom_binding` のホットキーが一致したときに単独で発行されます。
- 区切り線のドラッグ中は `PanesChanged` を発行しません。ユーザーの解放、ドラッグを終えるマウス退出、フォーカス喪失時に、比率が実際に変わった場合は先に `PanesChanged`、続いて正確に 1 回の `PaneDividerDragged` を発行します。移動のない解放は `PaneDividerDragged` のみを発行します。プログラムによる終了やキャンセルはドラッグを終了しますが `PaneDividerDragged` は発行しません。
- テキスト編集がホストを待っている間、Escape/外側のクリックはキャンセルし、1 回の `OverlayTextEditClosed { committed: false }` を発行します。フォーカス喪失では、ホストモーダルがコミットまたはキャンセルできるよう編集状態を保持し、その他のジェスチャーはブロックされます。オブジェクトの削除、非表示、ロックは、結果として生じる `OverlaysChanged`/`SelectionChanged` と同じバッチで編集をキャンセルします。成功したワークスペース復元は編集履歴をクリアし、該当する場合は `HistoryChanged`、`OverlaysChanged`/`SelectionChanged` を発行し、保留中の編集があった場合は `OverlayTextEditClosed { committed: false }` を発行します。失敗した復元は何も変更せず、何も発行しません。
- ディスパッチは同期的で、`subscribe_chart_events` の購読と `ChartEventListener` ハンドラーの双方へ、`CustomHotkey` も含めてリスナー登録順にブロードキャストされます。
- コールバックはすばやく戻るべきで、現在のビューを同期的に変更したり、同じエンティティの再入更新を引き起こしたりしてはいけません。
- イベントスナップショットはマーカーのリビジョンとホバー/アクティブのマーカー id だけを保存するため、`replace_markers` を一度も呼ばないホストはマーカーイベントを受け取りません。

## マーカー、キーボードナビゲーション、リンクされたビュー

- 0.8.0 は同じ 16 個の `ChartEvent` バリアントを維持します。`MarkersChanged` は `ChartMarker` の完全な値を運ぶため、ペイロードには新しい `pane` フィールドと `style` の `{ color, shape }` が含まれます。新しいマーカーイベント種別はありません。
- キーボードによるマーカーナビゲーション（`HotkeyAction::PreviousMarker` / `NextMarker`、既定 `[`/`]`）はアクティブなマーカーを選択し、ホバーをクリアし、通常の状態バッチパスを通じて `MarkerInteractionChanged` を正確に 1 回発行します。`MarkersChanged`、`SelectionChanged`、`ViewportAction`、`HistoryChanged` は決して発行しません。ナビゲート可能なターゲットがない場合、キーは消費されず何も発行されません。`MarkerDetail` を持たないマーカーはナビゲーションの対象になりません。
- `ChartLinkGroup` はイベントバリアントを追加しません。ローカルのビューポートまたはクロスヘアの変更後、ソースビューは自身の状態更新を完了し、自身のイベントを先に発行します。グループ内のピアはその後、通常の内部パスを通じてリンクされた状態を適用し、ローカル変更とまったく同様に、既存の `VisibleRangeChanged` / `CrosshairChanged` イベントをそれぞれ自身から発行します（1 回のリンクラウンドでビューポートとクロスヘアの両方が変わった場合は 1 つの状態バッチにまとめられ、`VisibleRangeChanged` が `CrosshairChanged` より先です）。リンクされた適用は `ViewportAction` を発行せず、ソースへ再ブロードキャストせず、フィードバックループも引き起こしません。
- リンクされた状態はイベントペイロードに含まれません：`ChartLinkGroup` はホスト側のハンドルです（シリアライズされず、`workspace_store` にも入らず、`ChartEvent` の一部でもありません）。ピアのイベントはソースの操作中に同期的にディスパッチされるため、既存のルールが適用されます：コールバックはビューを同期的に変更したり、同じエンティティの再入更新を引き起こしたりしてはいけません。
- TUI には `HotkeyAction` のマーカーナビゲーションも `ChartLinkGroup` もありません。どちらの仕組みもターミナルレンダラーのイベント集合を変えません。

## リスナーとサブスクリプション

`ChartEventListener` はクローン可能なコールバックテーブルです。クローンは同じテーブルを共有するため、クローン上でハンドラーを追加または削除すると、ビューにインストールされたコピーにも影響します。例外は `with_handler` です。これはそのハンドラーだけを含む新しいリスナーを構築し、元のリスナーとそのクローンを変更しません。

| メソッド | 動作 |
|---|---|
| `ChartEventListener::new()` | イベントを受け取らない空のリスナーを作成します。 |
| `with_handler(handler)` | このハンドラーだけを含む新しいリスナーを返します。元のリスナーとそのクローンは変更されません。 |
| `add_handler(handler)` | `Fn(&ChartEvent) + Send + Sync` コールバックを 1 つ追加し、その `ChartEventSubscriptionId` を返します。同じコールバックを 2 回登録すると異なる id が割り当てられ、2 回呼ばれます。 |
| `remove_handler(id)` | コールバックを 1 つ削除します。未知の id や削除済みの id では `false` を返します。 |
| `clear_handlers()` | すべてのコールバックを削除し、削除した数を返します。サブスクリプション id は単調に増え続け、再利用されません。 |
| `handler_count()` | 現在登録されているコールバックの数。 |
| `has_handler()` | 少なくとも 1 つのコールバックが登録されているかどうか。 |
| `dispatch(&ChartEvent)` | 1 つのイベントをコールバックのスナップショットへ同期的にディスパッチします。空のリスナーでは何もしません。 |

ビューはこれらのプリミティブを、イベントベースラインも維持するサブスクリプション API でラップします：

| ビューメソッド | 動作 |
|---|---|
| `event_listener()` | 現在のリスナーへの参照を返します。 |
| `set_event_listener(listener)` | リスナーをインストール、置き換え、またはクリアします。同じ共有テーブルや同等に空のリスナーがすでにインストールされている場合は `false` を返します。新しくインストールされた空でないリスナーは、現在の状態をベースラインとして開始します。 |
| `subscribe_chart_events(handler)` | ビューのリスナーにコールバックを 1 つ追加し、その `ChartEventSubscriptionId` を返します。最初のコールバックがその時点のベースラインをインストールします。 |
| `unsubscribe_chart_events(id)` | サブスクリプションを 1 つ削除します。未知の id では `false` を返します。最後のコールバックを削除するとベースラインが破棄されます。 |
| `clear_chart_event_subscriptions()` | ビューからすべてのコールバックを削除し、削除した数を返します。ベースラインは破棄されます。 |
| `chart_event_subscription_count()` | ビューに現在登録されているコールバックの数。 |

- リスナーのインストールまたは最初のサブスクリプション追加は、現在の状態をベースラインとして使用します。過去の変化は再生されません。
- 最後のコールバックを削除するとベースラインが破棄されます。次のサブスクリプションはその時点の状態から開始し、空白期間に起きた変化を発行しません。
- 動的な追加/削除には、`event_listener()` が返す共有リスナーを変更するのではなく、ビューのサブスクリプション API を優先してください。後者はベースラインのリセットを迂回します。
- サブスクリプション id はリスナーが単調に割り当て、削除後に再利用されず、発行したリスナーに対してのみ意味を持ちます。

```rust
let subscription = view.subscribe_chart_events(|event| {
    match event {
        ChartEvent::CrosshairChanged { .. } => {
            // Read public chart state; do not mutate the view inside the callback.
        }
        ChartEvent::HistoryChanged { can_undo, .. } => {
            println!("can undo: {can_undo}");
        }
        ChartEvent::OverlayTextEditRequested { overlay, current_text } => {
            // Open the host modal with current_text and later call commit/cancel.
            println!("edit {overlay:?}: {current_text}");
        }
        ChartEvent::CustomHotkey { id } => {
            // Standalone application hotkey event; id is a SmolStr.
            println!("custom hotkey: {id}");
        }
        _ => {} // ChartEvent is #[non_exhaustive]; keep a wildcard arm outside its crate.
    }
});

view.unsubscribe_chart_events(subscription);
```

## 制限

- `ChartEvent` は 0.8.0 でも変わらず 16 バリアントです：10 種類の状態バッチイベント、3 種類のジェスチャー/アクションイベント（`ViewportAction`、`CandleBarClicked`、`PaneDividerDragged`）、`CustomHotkey`、2 種類のホストモーダルテキスト編集イベント。より細かなインタラクション、テーマ変更、インジケーター更新、マーカーナビゲーション、リンクされたビューの状態、リンクグループのメンバーシップのための別ドメインはありません。
- 優先度、条件フィルター、デバウンス、非同期キューはサポートされません。コールバックは発行元の呼び出し内で同期的に実行されます。
- ワイルドカードサブスクリプションはありません。コールバックはすべてのイベントを受け取り、関心のあるバリアントを自分で照合する必要があります。
- イベントのペイロードは公開状態の値のみを含み、ビュー、シーン、可変ハンドルを公開しません。
- コールバックはビューを変更したり、再入更新を同期的に引き起こしたりしてはいけません。そのような処理は後のフレームにスケジュールしてください。

## 関連リンク

- [組み込み](embedding.md) — ビューをマウントし、イベントリスナーを接続し、ホスト状態を配線する。
- [イベントマーカー](markers.md) — マーカーのデータ、ペイン、形状、キーボードナビゲーション、2 つのマーカーイベントバリアント。
- [描画とオーバーレイ](overlays.md) — `OverlaysChanged`、`SelectionChanged`、`HistoryChanged`、`OverlayTextEditRequested`、`OverlayTextEditClosed` を駆動する Overlay 操作。
- [View API リファレンス](api-view.md) — グループ別ビューリファレンスのイベントサブスクリプションメソッド。
