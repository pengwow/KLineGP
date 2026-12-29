---
title: イベント
description: 13 種類の ChartEvent バリアント（12 種類の状態バッチイベントと CustomHotkey）、固定のディスパッチ順、ChartEventListener、動的サブスクリプションのベースライン意味論。
---

# イベント

KLineGP は 13 種類の `ChartEvent` バリアントでホストコードへ通知します。そのうち 12 種類は公開状態の変化を報告し、固定順の状態バッチを構成し、ビューが変更を適用した後に同期的にディスパッチされるため、コールバックは公開状態の一貫したスナップショットを観察します。13 番目の `CustomHotkey { id: SmolStr }` はアクションイベントで、カスタムホットキーが一致したときに単独でディスパッチされます。イベントは公開値だけを運び、エンティティや可変参照は含みません。`ChartEvent` は `#[non_exhaustive]` なので、定義元クレート外の `match` には `_` のフォールバックアームが必要です。

## イベントモデル

- `ChartEvent` のペイロードは公開値のみを含みます。状態イベントでは変更後の状態値を、`CustomHotkey` ではバインドの動作 `id`（`klinegp` と `klinegp-gpui` が再エクスポートする `SmolStr`）を運び、`KLineChartView` やエンティティハンドル、可変参照は含みません。
- 1 回の操作が複数のイベントを生成することがあります（たとえば Overlay の追加はリストと選択の両方を変えることがあります）。それらは固定の順序でディスパッチされます。
- リスナーコールバックが登録されていない場合、ビューはスナップショットも比較も行わないため、アイドルパスにオーバーヘッドはありません。
- 状態バッチのイベントは実際の変更の後にのみ発行されます。同じ値の設定や状態を変えない要求（デスクトップウィンドウ内の `ToggleFullscreen`、非 Web ビルドの `RedrawCanvas`）ではイベントは出ません。`CustomHotkey` は純粋なアクション通知で、カスタムホットキーが一致するたびに、状態スナップショットの比較なしに発行されます。

## イベント

| バリアント | ペイロード | 発火タイミング |
|---|---|---|
| `VisibleRangeChanged` | `{ viewport: Viewport, auto_follow: bool, range: Option<Range<usize>>, bar_count: usize }` | ビューポート、自動追従フラグ、メインの可視範囲、シリーズ長のいずれかが変わったとき。`range` はオーバースキャンを含む `PaneId(0)` の可視範囲で、レイアウト前は `None` です。`bar_count` は形成中のバーを含みます。 |
| `CrosshairChanged` | `{ crosshair: Option<CrosshairState> }` | スナップされた十字カーソルの状態が変わったとき。`None` にクリアされた場合も含みます。 |
| `OverlaysChanged` | `{ overlays: Vec<Overlay> }` | Overlay のリスト、アンカー、スタイル、ロック、可視性が変わったとき。ペイロードは非表示やロック済みを含む全 Overlay のコピーで、ホスト順です。選択だけの変更やアクティブツールだけの変更では発火しません。 |
| `SelectionChanged` | `{ selected_overlay: Option<OverlayId> }` | 選択された Overlay が変わったとき。選択解除も含みます。 |
| `OverlayToolChanged` | `{ tool: Option<OverlayKind> }` | アクティブな描画ツールが変わったとき。選択モード（`None`）に戻った場合も含みます。 |
| `MarkersChanged` | `{ markers: Vec<ChartMarker> }` | `replace_markers` または `clear_markers` でマーカーリストが実際に変わったとき。ペイロードはホスト順の全マーカーのコピーです。 |
| `MarkerInteractionChanged` | `{ hovered_marker: Option<MarkerId>, active_marker: Option<MarkerId> }` | ホバープレビューまたは固定詳細の状態が変わったとき。クリアされた場合も含みます。 |
| `RealtimeStatusChanged` | `{ status: RealtimeStatus }` | リアルタイム購読の状態が実際に変わったとき：開始・停止、購読の成功・失敗、更新チャネルの閉鎖、またはロード・切り替え・データ置換による自動クリーンアップ。実際の状態変化ごとに 1 回だけ発火します。 |
| `PanesChanged` | `{ panes: Vec<Pane>, maximized: Option<PaneId> }` | 構成されたペインレイアウトが実際に変わったとき。ペインの数と順序、各ペインの `id`、`kind`、`height_ratio`、および最大化ペインを比較し、`y_axes` または `indicators` だけの変更では発火しません。`panes` は最大化中でも完全な構成レイアウトで、`maximized` は一時的な最大化ペインを別途報告します。`create_indicator_pane` / `create_registered_indicator_pane`、成功した `set_pane_height_ratio`、`remove_indicator`（空になったインジケーターペインの自動削除を含む）、`remove_pane`、`set_pane_maximized` で発火し、区切り線のドラッグ終了時に比率が実際に変わった場合にも発火します。 |
| `ViewportAction` | `{ pane: PaneId, kind: ViewportActionKind, viewport: Viewport }` | ズームまたはスクロール操作が横方向のビューポートを実際に変えたとき。状態イベントの後（`VisibleRangeChanged` の後）に、1 操作につき 1 イベントでディスパッチされます。`ViewportActionKind` は `{ Zoom, Scroll }`：ホイールズームはポインターが当たった可視ペインの `Zoom`；キーボードの `Plus`/`Minus` は `Zoom`、左右の矢印 / `PageUp` / `PageDown` / `Home` / `End` は実効レイアウトの最初の可視ペインの `Scroll`；左ドラッグのパンはボタンが押されたペインの `Scroll`（ポインターがペインをまたいでも同じ、当たったペインにフォールバック）；プログラムによる `zoom_at_*` は `Zoom`、`scroll_*` / `scroll_to_real_time` は `Scroll` で、ペインは指定されたペインまたは実効レイアウトの最初の可視ペインです。`set_viewport` は発火しません。無操作、無効な対象、無効化されたスイッチ、プロット外の入力は発火しません。`auto_follow` だけの変化はビューポート操作ではありません。 |
| `CandleBarClicked` | `{ pane: PaneId, data_index: usize, bar: Bar }` | ユーザーがメインペインのローソク足を左クリックしたとき。メイン価格ペインが可視で、押下と解放が同じメインローソク足スロットとペインに当たり、ポインターの移動が `DRAG_START_THRESHOLD_PX`（3 論理 px）以内である必要があります。`data_index` は `[0, len)` 内の丸められたローソク足スロットインデックス（クランプなし）で、形成中のバーを含みます。`bar` はイベント時点の現在の `Series` から読み取られ、`Series::get(data_index)` と一致します。空白領域、右側の余白、価格軸、他のペイン、凡例のヒット、Overlay のヒット、アクティブな Overlay ツールまたはセッション、マーカーバブル、Overlay ツールバー、インジケーターパラメーターダイアログ、グループ化メニュー、スタイルパネルとそのポップアップ、再試行バナー、区切り線、アクティブなマーカー、非表示のメインペインでは発火しません。ズームまたはスクロールが無効でもクリック通知は抑制されません。 |
| `PaneDividerDragged` | `{ divider_index: usize, left: PaneId, right: PaneId }` | ユーザーがペイン区切り線のドラッグを終えたとき（マウス解放、ドラッグを終えるマウス退出、フォーカス喪失）。1 回のドラッグにつき正確に 1 回発火します。`divider_index` は `resizing_divider()` と一致し、`left` / `right` はドラッグ開始時の隣接ペイン id です。ドラッグ中に `PanesChanged` は発火しません。終了時は比率が実際に変わった場合にのみ先に `PanesChanged` が発火し、その後に `PaneDividerDragged` が続きます。移動のない解放では `PaneDividerDragged` のみが発火します。プログラムによる終了やキャンセルでは発火しません。 |
| `CustomHotkey` | `{ id: SmolStr }` | `CustomHotkeyBinding`（`with_custom_binding`）の組み合わせが一致（モーダル UI や `with_binding` に未消費）。単独ディスパッチで状態スナップショットのバッチ外。 |

## ディスパッチ順とルール

- 状態バッチの固定順序は `VisibleRangeChanged` → `CrosshairChanged` → `PriceScaleChanged` → `VisibleBarsChanged` → `OverlaysChanged` → `MarkersChanged` → `IndicatorReplaced` → `IndicatorRemoved` → `PaneDividerDragged` → `SelectionChanged` → `CrosshairClickChanged` です（状態バッチの順序は不変）。列挙型の宣言では `CustomHotkey` が `PaneDividerDragged` の直後に 13 番目のバリアントとして追加されますが、単独でディスパッチされ、このスナップショット順序には入りません。
- 元の 5 イベントの相対順は変わりません。2 つのマーカーイベントは `OverlayToolChanged` の後に追加され、先に `MarkersChanged`、次に `MarkerInteractionChanged` が来ます。
- `RealtimeStatusChanged` は既存の 7 種類のイベントの後に追加され、`RealtimeStatus` が実際に変わったとき（失敗とチャネル閉鎖を含む）にのみ発火します。購読からドレインされたリアルタイム更新のバッチは到着順に適用され、更新ごとではなくバッチ末尾で 1 回だけイベントを発行します。
- `PanesChanged` は `RealtimeStatusChanged` の後に追加されます。完全なレイアウトのペイン数と順序、各ペインの id、kind、`height_ratio`、および最大化ペインを比較し、`y_axes` と `indicators` だけの変化は無視します。ペイロードは最大化中も含めて完全な構成レイアウトで、`maximized` は別途報告されます。
`ViewportAction`、`CandleBarClicked`、`PaneDividerDragged` はスナップショットバッチ内のすべての状態イベントの後に追加されるアクションイベントです。`CustomHotkey` も状態差分ではなくアクション通知で、`with_custom_binding` のホットキー一致時（組み込み/モーダル UI と `with_binding` の判定後）に即座に発行されます。
- 区切り線のドラッグ中は `PanesChanged` を発火しません。ユーザーの解放、ドラッグを終えるマウス退出、フォーカス喪失時に、比率が実際に変わった場合は先に `PanesChanged`、続いて正確に 1 回の `PaneDividerDragged` を発火します。移動のない解放は `PaneDividerDragged` のみを発火します。プログラムによる終了やキャンセルはドラッグを終了しますが `PaneDividerDragged` は発火しません。
- `CandleBarClicked` は、しきい値と同一スロットのチェックを通過し、可視のメイン価格ペインに当たった左クリックでのみ発火します。`data_index` は形成中のバーを含み、`bar` はイベント時点の現在のシリーズと一致します。クリックとビューポート通知のために新しい公開 API は追加されません。
ディスパッチは同期的で、`subscribe_chart_events` の購読と `ChartEventListener::on_chart_event`（`set_config_view_callback` 経由）の双方へ、リスナー登録順に `CustomHotkey` も含めてブロードキャストされます。
- コールバックはすばやく戻るべきで、現在のビューを同期的に変更したり、同じエンティティの再入更新を引き起こしたりしてはいけません。
- イベントスナップショットはマーカーのリビジョンとホバー/アクティブのマーカー id だけを保存するため、`replace_markers` を一度も呼ばないホストはマーカーイベントを受け取りません。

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
        ChartEvent::CrosshairChanged => {
            // Read public chart state; do not mutate the view inside the callback.
        }
        ChartEvent::PaneDividerDragged { pane_id, split_ratio } => {
            println!("pane {pane_id} split -> {split_ratio:.3}");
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

- `ChartEvent` は 13 バリアント（状態バッチの 12 種類とアプリのホットキー用の `CustomHotkey`）です。より細かなインタラクション、テーマ変更、インジケーター更新のための別ドメインはありません。
- 優先度、条件フィルター、デバウンス、非同期キューはサポートされません。コールバックは発行元の呼び出し内で同期的に実行されます。
- ワイルドカードサブスクリプションはありません。コールバックはすべてのイベントを受け取り、関心のあるバリアントを自分で照合する必要があります。
- イベントのペイロードは公開状態の値のみを含み、ビュー、シーン、可変ハンドルを公開しません。
- コールバックはビューを変更したり、再入更新を同期的に引き起こしたりしてはいけません。そのような処理は後のフレームにスケジュールしてください。

## 関連リンク

- [組み込み](embedding.md) — ビューをマウントし、イベントリスナーを接続し、ホスト状態を配線する。
- [イベントマーカー](markers.md) — マーカーのデータ、インタラクション、2 つのマーカーイベントバリアント。
- [描画とオーバーレイ](overlays.md) — `OverlaysChanged`、`SelectionChanged`、`OverlayToolChanged` を駆動する Overlay 操作。
- [View API リファレンス](api-view.md) — グループ別ビューリファレンスのイベントサブスクリプションメソッド。
