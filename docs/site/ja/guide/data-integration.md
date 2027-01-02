---
title: データ連携
description: データモデル、期間、非同期 DataLoader のページング、push_tick、リアルタイム購読、銘柄と期間の切り替え、よくある落とし穴を説明します。
---

# データ連携

市場データはすべてホストが提供します。KLineGP はバーとティックの保存、検証、集計、描画を行いますが、市場データフィードとネットワーククライアントは含みません。`DataLoader` はオプションで `subscribe` を実装してリアルタイム更新を提供でき、ビューが購読セッションを管理して受信したティックと完全なバーを適用します。このページではデータモデル（`Bar`、`Tick`、`Series`、`Period`）、`DataLoader` による非同期の履歴ロード、リアルタイムの `push_tick` と購読、銘柄と期間の切り替え、そしてホスト統合でよくつまずく落とし穴を扱います。ビュー自体の組み込みは[組み込み](embedding.md)から始めてください。

## データモデル

### Bar

`Bar` は生の数値単位で表した 1 本の OHLCV バーで、メモリレイアウトは 48 バイトに固定されています。

| フィールド | 型 | 単位とルール |
|---|---|---|
| `ts` | `i64` | バーの開始時刻（UTC ミリ秒）。厳密増加は `Bar` 単体ではなく `Series` が検査します。 |
| `open` | `f64` | 始値。生の価格単位。 |
| `high` | `f64` | 高値。生の価格単位。 |
| `low` | `f64` | 安値。生の価格単位。 |
| `close` | `f64` | 終値。生の価格単位。 |
| `volume` | `f64` | 出来高。生の出来高単位で、非負である必要があります。 |

`Bar::validate`（バーが `Series` に入る際にも実行されます）は次を強制します：

- すべての浮動小数点フィールド（`open`、`high`、`low`、`close`、`volume`）が有限であること；
- `volume >= 0`；
- `high >= max(open, close)` かつ `low <= min(open, close)`。

価格が正であることは要求されません。`ts` はシリーズ内で厳密に増加する必要がありますが、このルールは `Series` に属するため、単体のバーは隣のバーが分かる前でも構築できます。

### Tick

`Tick` は、上流フィードがすでにバーのバケットに揃えた市場の増分です。

| フィールド | 型 | 単位とルール |
|---|---|---|
| `ts` | `i64` | バーバケットの開始時刻（UTC ミリ秒）。上流で揃え済み。 |
| `price` | `f64` | 約定価格。生の価格単位で、有限である必要があります。 |
| `volume_delta` | `f64` | このティックの出来高増分。有限かつ非負である必要があります。 |

`Tick::validate` は非有限の価格、非有限の出来高増分、負の増分を拒否します。ライブラリはティックのタイムスタンプを期間の境界に丸めることはありません。本ページ末尾の落とし穴を参照してください。

### Series

`Series` はビューが描画するコンテナで、時間について厳密に増加する確定済みバーの配列に、最大 1 本の形成中のバー（最新の未確定バー）を加えたものです。

- 構築：`Series::new(symbol, period)` は空のシリーズを作成します（`revision = 0`、`epoch = 0`）。`Series::from_closed(symbol, period, bars)` は確定済みバーから構築します。`Series::from_closed_with_turnover(symbol, period, bars, turnover)` は揃えられた売買代金列も付加します。どちらのコンストラクタもアトミックで、不正なバーや売買代金値が 1 つでもあれば呼び出し全体が失敗し、部分的なシリーズは返されません。
- 読み取り：`len()` は確定済みバーと形成中のバーを数え、`len_closed()` は確定済みバーのみを数えます。`is_empty()` はどちらも存在しないときに true です。`get(index)` はまず確定済みバーをインデックスし、次に形成中のバーを参照します。`last()` は形成中のバーを優先します。`closed()` は確定済みのスライスを返し、`forming()` は省略可能な形成中のバーを返します。
- 売買代金のサイドカー列：すべてのバー（確定済み + 形成中）に揃った、省略可能なバーごとの売買代金列です。不明な位置は `NaN` として保存されます。既知の値は `turnover_at(index)` で読み取ります。範囲外のインデックス、列の不存在、不明な位置の場合は `None` を返します。`set_turnover(Option<Vec<f64>>)` で列を設定または解除します。指定する値は有限かつ非負で、長さはバー数と一致する必要があります。
- バージョニング：`revision()` は有効な変更（追加、ティック更新、先頭への追加、売買代金の変更）ごとに増加します。`epoch()` は履歴の原点で、過去の履歴を先頭に追加したとき、または売買代金列が変わったとき（サイドカーを確立する最初の `append_closed_with_turnover` 呼び出しを含む）に増加し、インジケーターにゼロからの再構築を指示します。より新しいバーの追加だけでは `epoch()` は変わりません。ただし、その追加が売買代金サイドカーを確立する最初の `append_closed_with_turnover` 呼び出しである場合を除きます。
- 期間はメタデータ：`Series` は表示とリクエストの意味論のためだけに `Period` を保持し、ティックをバケットに集計することはありません。

## 期間

`Period` は `#[non_exhaustive]` の列挙型です。従来の `Min1`、`Min5`、`Min15`、`Min30`、`Hour1`、`Hour4`、`Day1`、`Week1`、`Month1` に加えて、`Second1`、`Second5`、`Second15`、`Second30`、`Year1`、`Custom(PeriodSpec)` を定義します。ライブラリ内のタイムスタンプはすべて UTC ミリ秒です。`Period` はリクエストと表示の意味論のためのメタデータにすぎません。`Series` はティックを期間境界に揃えたり、バーへ集計したりしません。ホストはリクエストされた期間で既に集約済みのバーを提供します。

`PeriodSpec { unit: PeriodUnit, span: u32 }` はスパンと `PeriodUnit::{Second, Minute, Hour, Day, Week, Month, Year}` を組み合わせます。たとえば `Period::Custom(PeriodSpec { unit: PeriodUnit::Minute, span: 2 }).label()` は `2m` を返し、`Period::Custom(PeriodSpec { unit: PeriodUnit::Second, span: 5 })` は UTC の時刻ラベルを `HH:mm:ss` として整形します。

| バリアント | `label()` の例 | `nominal_ms()` |
|---|---|---|
| `Min1`..`Day1` | `1m`、`5m`、`15m`、`30m`、`1h`、`4h`、`1d` | 固定のミリ秒長で `Some(...)` |
| `Week1`、`Month1`、`Year1` | `1w`、`1M`、`1Y` | `None`。暦に依存 |
| `Second1`、`Second5`、`Second15`、`Second30` | `1s`、`5s`、`15s`、`30s` | `Some(1000)`..`Some(30000)` |
| `Custom(PeriodSpec)` | `{span}` と単位接尾辞（`s`、`m`、`h`、`d`、`w`、`M`、`Y`） | Second/Minute/Hour/Day かつ span が 0 でなくオーバーフローしない場合のみ `Some(...)`。Week/Month/Year、span 0、オーバーフローは `None` |

`nominal_ms()` は `Week1` / `Month1` / `Year1`、カスタムの `Week` / `Month` / `Year` 単位、span 0、オーバーフローに `None` を返します。`is_intraday()` は秒・分・時間のすべてのバリアントと、単位が Second、Minute、Hour で `span >= 1` のカスタム期間に true です。`label()` は表のような短いラベル（`15s`、`1Y`、`2m` など）を返します。カスタム期間は既定の外部タグ形式 `{"Custom":{"unit":"Minute","span":2}}` でシリアライズされ、`"Min1"` などの既存 JSON も読み込めます。

## 履歴ロード

### DataLoader トレイト

```rust
pub trait DataLoader: Send + Sync {
    fn load(&self, req: LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>>;

    // Optional: the default returns None, meaning real-time subscription is unsupported.
    fn subscribe(
        &self,
        req: SubscribeRequest,
        sink: RealtimeSink,
    ) -> Option<RealtimeSubscribeFuture> {
        None
    }
}
```

`BoxFuture<T>` は `Pin<Box<dyn Future<Output = T> + Send + 'static>>` です。ライブラリは非同期ランタイムに依存しません。ホストは `load` をスレッドプール、エグゼキュータのタイマー、またはすでに完了した future を返す同期フェイクで実装できます。

`LoadRequest` は 1 ページのリクエストを記述します：

| フィールド | 型 | 意味 |
|---|---|---|
| `symbol` | `SymbolId` | ロードする銘柄。 |
| `period` | `Period` | ロードするバーの期間。 |
| `before_ts` | `Option<i64>` | この UTC ミリ秒タイムスタンプより厳密に前のバーだけをリクエストします。`None` は最新ページを要求します。 |
| `limit` | `usize` | このページの最大バー数。 |

`LoadResponse` はページを返します：

| フィールド | 型 | 意味 |
|---|---|---|
| `bars` | `Vec<Bar>` | 確定済みバーの 1 ページ。時間について厳密に増加。 |
| `turnover` | `Option<Vec<f64>>` | 省略可能な売買代金列。`bars` と同じ長さで、各値は有限かつ非負。`None` はこのページに列がないことを意味します。 |
| `has_more_older` | `bool` | さらに前の履歴が存在し、追加のページングが可能かどうか。 |

`LoadError { message, retryable }` は再試行可能なトランスポート失敗と恒久的な失敗（例：未知の銘柄）を区別します。`LoadResponse::new(bars, has_more_older)` は売買代金なしのレスポンスを作る省略記法です。

### 世代、チケット、状態、適用結果

- `LoadKind` は `Latest`（最新ページがシリーズ全体を置き換える）または `Older`（古いページがシリーズの先頭に追加される）です。
- `RequestTicket { generation, kind, request }` はすべてのリクエストに発行されます。レスポンスは同じチケットを付けて返す必要があります。
- `LoadStatus` は `Idle`（まだリクエストしていない）、`Loading`、`Loaded`、または `Error { message, retryable }` です。`is_loading()` と `error()` は便宜的なアクセサーです。
- `LoadApply` はレスポンス適用の結果です：`Stale`（世代不一致：レスポンス全体を破棄し何も変更しない）、`Ignored`（世代は一致するが対応する実行中のリクエストがない、例えば重複や偽造されたレスポンス：副作用なし）、`Replaced { has_more_older }`、`Prepended { count, has_more_older }`、`Failed { retryable }`。
- 世代の意味論：`load_latest`、`switch_symbol`、`switch_period`、および Latest の再試行はそれぞれ世代を進めます。Older の再試行は同じ古いページを再試行できる場合、世代を維持します。チケットの世代が一致しなくなったレスポンスはすべて `Stale` として破棄されるため、以前の銘柄や期間の遅れて届いたページがチャートに再表示されることはありません。世代は一致するが実行中のリクエストがないレスポンスは副作用なしで無視されます。

ホストは自分で `DataLoader::load` を呼び出してバーを `Series` に押し込むべきではありません。リクエストはビューに駆動させ、結果は `apply_load_result` を通して返してください。これはチケットを尊重し、シリーズ、インジケーター、状態、ビューポートをまとめて更新する唯一の場所です。Latest レスポンスを適用すると、`Series` はそのページから再構築されます（`turnover` が指定されていればそれも設定）。不正なバーはロードを再試行可能な `Error` として失敗させ、既存のシリーズは変更しません。Older レスポンスを適用すると、現在の最も古いバーより厳密に古いバーだけが保持され先頭に追加されます。`count` 本を先頭に追加するとビューポートは右へ `count` 本分シフトし、可視内容はその場に留まります。

### ページング、再試行、ビューのメソッド

- 1 ページあたり `DEFAULT_LOAD_LIMIT = 500` 本のバー。`ChartConfig::load_page_size` で上書きできます。`0` は既定値にフォールバックします。
- `AUTO_LOAD_OLDER_EDGE_BARS = 1.0`：ビューポートの右端が左端の合法的なスクロール位置から 1 本分以内に近づくと、状態が `Loaded` で `has_more_older` が true、実行中の older リクエストがなく、自動追従がオフであることを条件に、ビューは自動的に 1 ページ古い履歴をリクエストします。ビューポートが再び左端を離れると自動リクエストは再び有効になります。
- ビューのメソッド：`set_loader(Arc<dyn DataLoader>)` はローダーをインストールします。`load_latest(cx)` は最新ページを要求します。`load_older(cx)` は 1 ページ古い履歴を要求します。`retry_load(cx)` は最後の再試行可能な失敗を再試行します。`switch_symbol(symbol, cx)` と `switch_period(period, cx)` はセッションを切り替えます。`has_more_older()`、`load_status()`、`loader_generation()`、`is_loading_latest()`、`is_loading_older()` はコントローラーの状態を報告します。
- `load_latest` はローダーが設定されていないとき `false` を返します。`load_older` は状態が `Loaded`、`has_more_older` が true、シリーズが空でなく、older リクエストが実行中でないときだけ `true` を返します。`retry_load` はローダーが設定されていない、または現在のエラーが再試行可能でないとき `false` を返します。
- Latest リクエストが実行中の間、チャートはロード中のバナーを描画します。再試行可能な失敗では再試行バナーが描画されます。`load_retry_rect()` と `load_banner_layout()` がそのジオメトリを公開します（再試行のヒット領域は非 `None`）。バナーをクリックすると `retry_load` が呼ばれます。

### 最小ローダーの例

```rust
use std::sync::Arc;
use klinegp_core::Bar;
use klinegp_core::loader::{BoxFuture, DataLoader, LoadError, LoadRequest, LoadResponse};

struct StaticLoader {
    bars: Vec<Bar>,
}

impl DataLoader for StaticLoader {
    fn load(&self, req: LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>> {
        // Move the request parameters and data into the `'static` future first;
        // a real implementation queries the feed by symbol/period/before_ts.
        let mut bars = self.bars.clone();
        let limit = req.limit;
        let has_more_older = req.before_ts.is_some();
        Box::pin(async move {
            bars.truncate(limit);
            Ok(LoadResponse::new(bars, has_more_older))
        })
    }
}

// Inside a host update closure once the view exists:
view.set_loader(Arc::new(StaticLoader { bars }));
view.load_latest(cx);
```

ビューはリクエストを起動し、チケットを保持し、future が完了したときにレスポンスを適用します。このリクエストの実行中にホストが銘柄や期間を切り替えた場合、レスポンスは古い世代のまま届き、`Stale` として破棄されます。

## リアルタイムティック

`push_tick(&mut self, tick: Tick) -> Result<TickOutcome, SeriesError>` は `Series::apply_tick` に転送されます：

| `TickOutcome` | 意味 |
|---|---|
| `UpdatedForming` | 現在の形成中のバーと同じバケット：`high = max`、`low = min`、`close = price`、`volume += volume_delta`。`open` と `ts` は変わりません。 |
| `RolledForming` | ティックが現在の形成中のバーより後の時刻：古い形成中のバーが確定して確定済み配列へ移り、ティックが `open = high = low = close = price` で新しい形成中のバーを開始します。 |
| `StartedForming` | 形成中のバーがなく、ティックが最後の確定済みバーより後（または確定済みバーが存在しない）：ティックが最初の形成中のバーを作成します。 |
| `Dropped(DropReason)` | ティックは破棄され、シリーズは変更されません。 |

`DropReason` は破棄の理由を説明します：

- `StaleLowerTs { tick_ts, forming_ts }`：ティックのタイムスタンプが現在の形成中バケットの開始時刻より前です。
- `AlreadyClosed { tick_ts, last_closed_ts }`：形成中のバーが存在せず、ティックのタイムスタンプが最後の確定済みバーの開始時刻より後ではありません。

ホストにとって重要な 2 つのルール：

1. **`push_tick` は再描画しません。** 有効なティックはビューをダーティとしてマークし、保留中のリアルタイム更新カウンターを増やすだけで、`cx.notify()` は呼びません。再描画はホスト自身がトリガーします。通常は、同じ update やタイマーコールバック内でティックをプッシュした直後に自分のエンティティで `cx.notify()` を呼びます。次の prepaint がダーティフラグを消費し、インジケーターを増分同期し、必要な場合にのみシーンを再構築します。`is_realtime_dirty()` はこのフラグを公開します。
2. **破棄されたティックと不正なティックは何も変更しません。** 破棄されたティックは `revision` とすべてのバーデータを変更しません。価格が非有限、または `volume_delta` が非有限もしくは負のティックは `Err(SeriesError::InvalidTick)` を返し、同じくシリーズを変更しません。

```rust
use klinegp_core::{Tick, TickOutcome};

// `ts` must already be aligned to the start of the bar bucket by the feed adapter.
let tick = Tick {
    ts: 1_704_067_260_000,
    price: 101.25,
    volume_delta: 12.0,
};
match view.push_tick(tick) {
    Ok(TickOutcome::UpdatedForming) => { /* same bucket: forming bar merged */ }
    Ok(TickOutcome::RolledForming) => { /* previous forming bar closed, new one started */ }
    Ok(TickOutcome::StartedForming) => { /* first forming bar created */ }
    Ok(TickOutcome::Dropped(reason)) => { /* stale or already-closed tick; state unchanged */ }
    Err(error) => { /* invalid tick; series unchanged */ }
}

// push_tick never notifies the view. The host schedules the repaint itself:
cx.notify();
```

## リアルタイム購読

`DataLoader::subscribe` はオプションのリアルタイム契約です。デフォルト実装は `None` を返すため、`load` だけを実装する既存のローダーは変更なしでコンパイルでき、動作も変わりません。リアルタイム更新をプッシュしたいローダーが `subscribe` を実装します。ビューは購読が必要なときに現在の銘柄と期間でそれを呼び出します。

| 型 | 役割 |
|---|---|
| `SubscribeRequest` | 現在表示中の銘柄と期間に対応する購読パラメーター `{ symbol, period }`。 |
| `RealtimeSink` | ビューが作成するスレッド安全な送信端。ローダーは独自のフィードスレッドから `send(update)` を呼びます。`send` は UI をブロックせず、購読が停止または置き換えられると `Err(RealtimeSinkClosed)` を返します。 |
| `RealtimeUpdate` | 1 件の更新：バケットに揃えられたティックの `Tick(Tick)`、または完全なバーの `Bar(RealtimeBar)`。 |
| `RealtimeBar` | `{ bar: Bar, turnover: Option<f64> }`。`Some` は形成中のバーに売買代金を書き込み（必要なら列を作成し）、`None` は現在の売買代金の位置を変更しません。 |
| `RealtimeSubscription` | 購読 future の完了時に返されるハンドル。`unsubscribe(&self)` はフィードを停止し、冪等で任意のスレッドから呼べ、ネットワーク IO を待ってブロックしてはいけません。 |
| `RealtimeSubscribeFuture` | `subscribe` が返すボックス化された future。`Result<Box<dyn RealtimeSubscription>, LoadError>` に解決します。 |

`RealtimeStatus` は 5 つの状態を持つ `#[non_exhaustive]` 列挙型です：`Idle`（購読セッションなし）、`Unsupported`（ローダーの `subscribe` が `None` を返した）、`Subscribing`（購読 future が保留中）、`Subscribed`（更新が sink を流れる）、`Error { message, retryable }`（購読の失敗または更新チャネルの閉鎖）。

### 手動制御と自動ライフサイクル

`realtime_status()` は現在の `RealtimeStatus` を返します。`restart_realtime(cx)` は現在のセッションを破棄し、現在の銘柄と期間で新しい購読を開始します。ローダーがリクエストを受理すると `true` を返します。ローダーがない場合やシリーズが空の場合は `Idle` になって `false` を返し、ローダーが `subscribe` を実装していない場合は `Unsupported` になって `false` を返します。`stop_realtime(cx)` はセッションを停止してリソースを解放し、実際に何かを停止したかどうかを返します。

ビューは購読も自動的に管理します：

- Latest のロードが成功しシリーズが空でなく、ローダーが `subscribe` を実装している場合、ビューは新しいデータの購読を開始します。`load_latest`、`switch_symbol`、`switch_period`、`set_data`、`set_loader`、Latest の `retry_load`、ビューの破棄は、先に以前のセッションを破棄します。`load_older` と Older の再試行は現在の購読に触れません。
- 購読の失敗や非対応は `LoadStatus` や `Series` のデータを変更しません。購読エラーや更新チャネルの閉鎖は `Error { message, retryable }` になります。`restart_realtime(cx)` を呼び出して再購読できます。
- 破棄または置き換え後、古い sink は `RealtimeSinkClosed` で失敗し、新しいセッションを汚染しません。セッションが置き換えられた後に完了した購読 future は直ちに退訂され、現在の状態を上書きしません。
- `Unsupported` は自動再試行されません。`subscribe` に対応するローダーをインストールした後、`restart_realtime(cx)` を呼び出してください。

### 更新の適用とバーの意味論

ビューは UI エグゼキューター上でキュー済みの更新をバッチでドレインします。バッチ内では `Series::apply_tick` または `Series::apply_bar` を通じて到着順に適用され、有効で破棄されていない更新だけがビューをダーティにし、保留中のリアルタイム更新カウンターを増やします。バッチの終わりにはイベントが 1 回だけ発行され、再描画通知は最大 1 回です。不正・古い・破棄された更新は何も変更せず、panic もしません。sink は UI をブロックしません。送信はフレームを待たずにキューに入り、送信レートはホストが制御し、成功した送信は黙って破棄されません。

`push_bar(&mut self, bar: Bar, turnover: Option<f64>) -> Result<BarOutcome, SeriesError>` は `Series::apply_bar` に転送され、`push_tick` と同様にビューへ通知しません。次の再描画はホストがスケジュールします。`Series::apply_bar` の意味論：

- 形成中のバーがある場合：同じ `ts` のバーは形成中のバーを全量置換（`UpdatedForming`、`max`/`min` のマージなし）。より後の `ts` は古い形成中のバーをそのまま確定させ新しい形成中のバーを開始（`RolledForming`）。より前の `ts` は `StaleLowerTs { bar_ts, forming_ts }` で破棄。
- 形成中のバーがない場合：`ts` が最後の確定済みバー以前のバーは `AlreadyClosed { bar_ts, last_closed_ts }` で破棄。そうでなければ最初の形成中のバーになります（`StartedForming`）。
- `BarOutcome` は `UpdatedForming`、`RolledForming`、`StartedForming`、`Dropped(BarDropReason)`。バーと明示的な `turnover` は変更前に検証され、破棄または不正なバーはシリーズとその `revision` を変更しません。
- 売買代金 sidecar は形成中のバーに追随します。最初の `Some` は履歴バーの列を作成し（未知位置は `NaN`）、`epoch` を進めます。後の `Some` は現在の形成中位置を上書きし、`None` は既存値を保ち、新しい形成中のバーは未知位置を追加します。確定済みバーは書き換えられません。

非同期ランタイムに依存しない最小の `subscribe` 実装：

```rust
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use klinegp_core::loader::{
    BoxFuture, DataLoader, LoadError, LoadRequest, LoadResponse, RealtimeSink,
    RealtimeSubscribeFuture, RealtimeSubscription, RealtimeUpdate, SubscribeRequest,
};
use klinegp_core::{Bar, RealtimeBar};

struct DemoLoader;

struct DemoSubscription {
    stop: Arc<AtomicBool>,
}

impl RealtimeSubscription for DemoSubscription {
    fn unsubscribe(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

impl DataLoader for DemoLoader {
    fn load(&self, _req: LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>> {
        // A non-empty Latest page lets the view start the subscription automatically.
        let bars = vec![Bar {
            ts: 1_704_067_200_000,
            open: 100.0,
            high: 101.0,
            low: 99.0,
            close: 100.5,
            volume: 10.0,
        }];
        Box::pin(async move { Ok(LoadResponse::new(bars, false)) })
    }

    fn subscribe(
        &self,
        _req: SubscribeRequest,
        sink: RealtimeSink,
    ) -> Option<RealtimeSubscribeFuture> {
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = stop.clone();
        std::thread::spawn(move || {
            let mut ts = 1_704_067_260_000_i64;
            while !thread_stop.load(Ordering::SeqCst) {
                let update = RealtimeUpdate::Bar(RealtimeBar {
                    bar: Bar {
                        ts,
                        open: 100.0,
                        high: 101.0,
                        low: 99.0,
                        close: 100.5,
                        volume: 10.0,
                    },
                    turnover: Some(1_000.0),
                });
                if sink.send(update).is_err() {
                    break; // Unsubscribed or replaced: the sink is closed.
                }
                ts += 60_000;
                std::thread::sleep(Duration::from_millis(100));
            }
        });
        let subscription: Box<dyn RealtimeSubscription> = Box::new(DemoSubscription { stop });
        Some(Box::pin(async move { Ok(subscription) }))
    }
}
```

このローダーをインストールすると、`view.set_loader(Arc::new(DemoLoader)); view.load_latest(cx);` が初期ページをロードし、Latest レスポンスが成功してシリーズが空でない場合に購読を自動的に開始します。フィードスレッドは `unsubscribe` が停止フラグを立てるか、`send` が `RealtimeSinkClosed` を返すまで sink で更新を送り続けます。

## 銘柄と期間の切り替え

`switch_symbol(symbol, cx)` と `switch_period(period, cx)` は `set_loader` でインストールされたローダーを必要とし、ない場合は `false` を返してビューを変更しません。成功するとビューは次のように動作します：

- 実行中のレスポンスがすべて破棄されるよう世代を進めます（古いデータの再表示なし）；
- シリーズを空の `Series::new(symbol, period)` で直ちに置き換えます。古いバーは消え、「新しいページが届くまで古いデータを保持する」モードはありません；
- 空のシリーズに対してすべてのインジケーターを再構築します；
- ビューポートを右端の自動追従にリセットし、クロスヘアとインタラクションの一時状態をクリアし、開いているパラメーターダイアログを閉じます；
- 新しい銘柄または期間のために Latest リクエストを開始します。

銘柄ピッカーを充実させるための追加 API は公開されていません。銘柄と期間の出所はホストが決め、この 2 つのメソッドを呼びます。

## 制限とよくある落とし穴

- **ティックはバケットに揃えられていません。** `Series` はティックのタイムスタンプを期間の境界に丸めません。上流で `ts` をバケットの開始時刻に揃えてください。さもないと、1 分バーの開始から数秒後のティックが 2 つ目のバケットを開いてしまいます。
- **古い、または順序が乱れたレスポンス。** `generation` と `RequestTicket` を尊重してください。`apply_load_result` を迂回したり、結果を直接 `Series` に書き込んだりしないでください。切り替え後に遅れて届いたレスポンスは設計上 `Stale` です。実行中のリクエストがない重複・偽造レスポンスは副作用なしで `Ignored` になります。
- **空のシリーズから開始する。** `Series::new` に `set_data(series, cx)` を組み合わせるか、空のまま `load_latest` を呼びます。`set_data` はロードコントローラーを `Idle` にリセットしつつ世代を単調増加に保つため、古い実行中のレスポンスが新しいデータに適用されることは決してありません。
- **非有限の数値と負の出来高は拒否されます。** NaN や無限大の OHLCV、負の出来高、負のティック増分、増加しないタイムスタンプは修復されずに拒否されます。ホストのデータは渡す前に検証してください。不正な Latest ページは再試行可能な `Error` として表面化します。
- **タイムゾーン。** `Bar.ts` と `Tick.ts` は常に UTC ミリ秒で、タイムゾーンは表示テキストと `TimeLabelContext.timezone` にのみ影響します。チャート単位の `ChartTimeZone`（固定オフセット、ホストのリゾルバー、または `iana-timezone` 有効時の IANA）を設定し、tooltip の接尾辞には `DisplayOptions` の `show_timezone_suffix` を有効にします。ラベルと tooltip はタイムスタンプごとに解決されるため、DST の切替や戻りで繰り返される時間は bar ごとに表示されます。ローカル時刻でのバケット整列や取引セッション処理はありません。
- **古いページは時刻でフィルタリングされます。** Older レスポンスは現在の最も古いバーより厳密に古いバーだけを寄与します。それより古いバーが返されなければ `has_more_older` は false になり、バーは追加されません。
- **フィードもネットワーククライアントもタイマーもありません。** ライブラリ自体がソケットを開いたり、ポーリングや再購読を行ったりすることはありません。接続、トランスポート層の再試行（`LoadError { retryable: true }` として公開すれば内蔵バナーの再試行を利用できます）、実際の `subscribe` 実装はホストが所有します。`DataLoader::subscribe` が実装されている場合にのみ、ビューが購読セッションを駆動します。

## 関連リンク

- [組み込み](embedding.md) — ビューのマウントとホストの更新ライフサイクル。
- [インジケーター](indicators.md) — シリーズデータが変わったときにインジケーターインスタンスがどう再構築されるか。
- [View API リファレンス](api-view.md) — データとロード関連メソッドのグループ別シグネチャ。
