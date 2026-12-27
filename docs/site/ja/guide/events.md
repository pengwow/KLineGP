---
title: イベント
description: 8 種類の ChartEvent バリアント、固定のディスパッチ順、ChartEventListener、動的サブスクリプションのベースライン意味論を説明します。
---

# イベント

KLineGP は 8 種類の `ChartEvent` バリアントを通じて、公開状態の変化をホストコードへ通知します。イベントは変化後の状態値だけを運び、エンティティや可変参照は含みません。ディスパッチは同期的で、ビューが変更を適用した後に実行されるため、コールバックは公開状態の一貫したスナップショットを観察します。

## イベントモデル

- `ChartEvent` のペイロードは公開状態の値のみを含みます。GPUI エンティティ、可変参照、クロージャハンドルは運びません。
- 1 回の操作が複数のイベントを生成することがあります（たとえば Overlay の追加はリストと選択の両方を変えることがあります）。それらは固定の順序でディスパッチされます。
- リスナーコールバックが登録されていない場合、ビューはスナップショットも比較も行わないため、アイドルパスにオーバーヘッドはありません。
- イベントは実際の変化があった後にのみ発行されます。同じ値を設定しても何も起きず、イベントはディスパッチされません。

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

## ディスパッチ順とルール

- 固定順は `VisibleRangeChanged`、`CrosshairChanged`、`OverlaysChanged`、`SelectionChanged`、`OverlayToolChanged`、`MarkersChanged`、`MarkerInteractionChanged`、`RealtimeStatusChanged` です。
- 元の 5 イベントの相対順は変わりません。2 つのマーカーイベントは `OverlayToolChanged` の後に追加され、先に `MarkersChanged`、次に `MarkerInteractionChanged` が来ます。
- `RealtimeStatusChanged` は既存の 7 種類のイベントの後に追加され、`RealtimeStatus` が実際に変わったとき（失敗とチャネル閉鎖を含む）にのみ発火します。購読からドレインされたリアルタイム更新のバッチは到着順に適用され、更新ごとではなくバッチ末尾で 1 回だけイベントを発行します。
- ディスパッチは登録順による同期ブロードキャストです。ハンドラーはディスパッチ開始時にスナップショットへ集められるため、コールバック中に追加または削除されたコールバックは現在のラウンドに影響しません。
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
use klinegp::ChartEvent;

let subscription = chart.update(cx, |view, _cx| {
    view.subscribe_chart_events(|event| {
        if let ChartEvent::VisibleRangeChanged {
            bar_count,
            auto_follow,
            ..
        } = event
        {
            println!("visible bars: {bar_count}, auto-follow: {auto_follow}");
        }
    })
});

// Later, remove only that callback again; removing the last one drops the baseline.
chart.update(cx, |view, _cx| {
    view.unsubscribe_chart_events(subscription)
});
```

## 制限

- 状態イベントは 8 種類だけです。より細かなインタラクション、テーマ変更、インジケーター更新のための別ドメインはありません。
- 優先度、条件フィルター、デバウンス、非同期キューはサポートされません。コールバックは発行元の呼び出し内で同期的に実行されます。
- ワイルドカードサブスクリプションはありません。コールバックはすべてのイベントを受け取り、関心のあるバリアントを自分で照合する必要があります。
- イベントのペイロードは公開状態の値のみを含み、ビュー、シーン、可変ハンドルを公開しません。
- コールバックはビューを変更したり、再入更新を同期的に引き起こしたりしてはいけません。そのような処理は後のフレームにスケジュールしてください。

## 関連リンク

- [組み込み](embedding.md) — ビューをマウントし、イベントリスナーを接続し、ホスト状態を配線する。
- [イベントマーカー](markers.md) — マーカーのデータ、インタラクション、2 つのマーカーイベントバリアント。
- [描画とオーバーレイ](overlays.md) — `OverlaysChanged`、`SelectionChanged`、`OverlayToolChanged` を駆動する Overlay 操作。
- [View API リファレンス](api-view.md) — グループ別ビューリファレンスのイベントサブスクリプションメソッド。
