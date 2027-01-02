---
title: ティック集約
description: "klinegp-agg で取引ティックを複数期間の OHLCV バーに集約。固定・暦バケット、タイムゾーン、問題報告、シード、売買代金、スナップショットを説明します。"
---

# ティック集約

`klinegp-agg` は、個別の `TradeTick` 取引を、設定した 1 つ以上の `Period` の OHLCV `Bar` 値に変換するオプションの独立クレートです。チャート向けクレートとは分離されており、描画もネットワーク接続も行わず、`Series` にも書き込みません。出力の使用方法はホストが決めます。

## 概要

`TickAggregator` は各有効ティックを、設定されたすべての期間にアトミックに適用し、設定順に期間ごと 1 つの `PeriodUpdate` を含む `AggregationBatch` を返します。各更新は、新しく形成中のバー、その累積売買代金、およびロールオーバーで確定した前のバー（`closed`）を運びます。無視されたティックは `TickIssue` を報告し、状態を変更しません。

- 決定的：同じティック、設定、タイムゾーンは常に同じバーと問題を生成します。
- 複数期間：1 つのティックで複数の期間を一度に更新またはロールできます。
- 固定バケットと暦バケット：固定の公称期間は UTC エポックに揃えられ、週・月・年は `ChartTimeZone` のローカル暦境界に従います。
- 明示的な問題：不正、非取引時間、重複、順序外のティックは副作用がありません。
- シードとスナップショット：最初の `push` の前に `seed` で確定済み履歴を読み込み、`snapshot` で形成中または最新の確定済みバーを読み取ります。
- 売買代金は `Bar` とは別に追跡されます。`Bar` にフィールドは追加されません。

## インストール

```toml
[dependencies]
klinegp-agg = "0.10.0"
```

このクレートの直接の依存は `klinegp-core` と `thiserror` です。既定のビルドでは GPUI、TUI、`jiff` その他のタイムゾーン依存クレートを取得しませんが、`klinegp-core` 自身の推移的依存（`serde` など）はそのまま適用されます。

## クイックスタート

```rust
use std::sync::Arc;

use klinegp_agg::{AggregationConfig, TickAggregator, TradeTick, TradingSession};
use klinegp_core::Period;

struct RegularSession;

impl TradingSession for RegularSession {
    fn is_open(&self, utc_ms: i64) -> bool {
        const OPEN: i64 = 9 * 3_600_000 + 30 * 60_000;
        const CLOSE: i64 = 16 * 3_600_000;
        let time_of_day = utc_ms.rem_euclid(24 * 3_600_000);
        (OPEN..CLOSE).contains(&time_of_day)
    }
}

fn main() {
    let config = AggregationConfig::new([Period::Min1, Period::Min5, Period::Hour1])
        .with_session(Arc::new(RegularSession));
    let mut agg = TickAggregator::new(config).expect("valid periods");

    let batch = agg.push(TradeTick {
        ts_ms: 1_704_188_400_000, // 2024-01-02T09:40:00Z
        price: 102.0,
        volume: 10.0,
        turnover: None, // falls back to price * volume
    });
    assert_eq!(batch.updates.len(), 3);
    let min5 = batch
        .updates
        .iter()
        .find(|update| update.period == Period::Min5)
        .expect("Min5 is configured");
    println!("Min5 ts={} close={} turnover={}", min5.bar.ts, min5.bar.close, min5.turnover);
}
```

`AggregationConfig::new(periods)` は既定で `ChartTimeZone::fixed(TimeZoneOffset::UTC)` かつセッションなしになります。暦バケットを変更するには `with_timezone`、ティックのタイムスタンプをフィルタリングするには `with_session` を使用します。リポジトリのサンプルは、複数期間のロールオーバー、シードされた履歴、拒否された非取引時間ティック、IANA の DST 週を扱います：

```sh
cargo run -p klinegp-agg --example synthetic_ticks
cargo run -p klinegp-agg --features iana-timezone --example synthetic_ticks
```

## API

すべての公開項目はクレートルート（`klinegp_agg`）からエクスポートされます。

| 項目 | 種類 | 用途 |
| --- | --- | --- |
| `TradeTick { ts_ms, price, volume, turnover }` | struct | 1 件の取引。`ts_ms` は UTC ミリ秒です。`price` と `volume` は有限かつ非負である必要があり、`turnover: Some(_)` は有限かつ非負である必要があります。`None` は `price * volume` にフォールバックします。 |
| `TradingSession` | trait | `is_open(&self, utc_ms: i64) -> bool` はティックのタイムスタンプをフィルタリングします。`None` は常に取引時間中を意味します。バケット境界は変更しません。 |
| `AggregationConfig` | struct | 公開フィールドは `periods`、`timezone`、`session`。`new(periods)` は UTC でセッションなしが既定で、`with_timezone` と `with_session` ビルダーを備えます。 |
| `TickAggregator` | struct | `new(config)` は期間を検証します。`config()`、`seed(period, bars)`、`push(tick)`、`snapshot(period)` を提供します。 |
| `AggregationBatch` | struct | 設定順の `updates: Vec<PeriodUpdate>`（無視された場合は空）と `issued: TickDisposition`。 |
| `PeriodUpdate` | struct | `period`、現在の形成中の `bar`、その `turnover`、および `closed: Option<ClosedBar>`。 |
| `ClosedBar` | struct | ロールオーバーで確定したバーの最終的な `bar` と `turnover`。 |
| `TickDisposition` | enum | `Applied` または `Ignored(TickIssue)`。 |
| `TickIssue` | enum | `OutOfOrder`、`Duplicate`、`NotTradingTime` または `InvalidTick(TickField)`。 |
| `TickField` | enum | `Price`、`Volume` または `Turnover`。 |
| `AggregationConfigError` | enum | `TickAggregator::new` からの `EmptyPeriods`、`DuplicatePeriod(period)` または `InvalidPeriod(period)`。 |
| `SeedError` | enum | `UnknownPeriod`、`AlreadyStarted`、`AlreadySeeded`、`InvalidBar`、`NotAligned` または `NotIncreasing`。 |

`TickIssue`、`TickField`、`TickDisposition`、`AggregationConfigError`、`SeedError` は `#[non_exhaustive]` なので、外部の match にはワイルドカードアームが必要です。

## バケットの意味論

### 固定の公称期間

正の公称期間を持つ期間（`Second1`/`Second5`/`Second15`/`Second30`、`Min1`/`Min5`/`Min15`/`Min30`、`Hour1`/`Hour4`、`Day1`、および `Custom` の秒/分/時/日スパン）は UTC エポックに揃います。バケット開始は `ts_ms.div_euclid(nominal_ms) * nominal_ms` です。設定されたタイムゾーンはこれらのバケットを変更しません。`Day1` は固定の 24 時間 UTC バケットで、ローカルの日でも取引日でもありません。

### 暦期間

`Week1`、`Month1`、`Year1`、および 1 単位以上の `Custom` 週/月/年スパンは、設定された `ChartTimeZone`（既定は固定 UTC）のローカル暦境界に従います。週は現地の月曜 00:00、月は現地の 1 日 00:00、年は現地の 1 月 1 日 00:00 に始まります。

### DST と最早の瞬間

暦バケットの `bar.ts` は、ローカルの壁時計時刻がそのバケットに属する最初の UTC 瞬間です。春の時刻前進のギャップによりバケット開始がローカルに存在しない場合、バケットはジャンプ直後の最初の瞬間に始まります。秋の時刻戻りの間にローカル時刻が繰り返される場合、早い方の出現が使われます。したがって `Week1` バケットは遷移をまたぐと 167 時間または 169 時間続くことがあります。

### カスタムアンカー

`Custom` の暦スパンは固定アンカーから連続する単位をグループ化します。週は 1969-12-29（1970-01-01 を含む週の月曜日）、月は 1970-01、年は 1970 から数えます。スパン `0`、オーバーフローする固定スパン、固定または暦の意味論を持たない期間は `AggregationConfigError::InvalidPeriod` で拒否されます。

バケット演算は `i128` の中間値を使用し `i64` の範囲にクランプするため、任意の `i64` タイムスタンプがパニックやオーバーフローを起こすことはありません。空のバケットはバーを生成しません。バーはティックがそのバケットに初めて入ったときにのみ作成されます。

## 問題

`push` は固定の順序でチェックします：フィールド検証、セッション、重複、順序外または確定済みバケット、その後に適用です。失敗すると、`updates` が空の `TickDisposition::Ignored(issue)` を返し、最後に適用されたタイムスタンプとティック、形成中のバー、売買代金を含むすべての状態コンポーネントを変更しません。以降の有効なティックは通常どおり動作します。

| 問題 | 条件 |
| --- | --- |
| `InvalidTick(TickField)` | フィールドが有限でないか負です。`Price`、`Volume`、`Turnover` の順で最初の不正フィールドが報告されます。 |
| `NotTradingTime` | 設定された `TradingSession::is_open` がそのティックのタイムスタンプに対して `false` を返しました。 |
| `Duplicate` | ティックが直前の適用済みティックと `ts_ms`、`price`、`volume`、`turnover` のすべてで完全に一致します。同じミリ秒でもフィールドが異なるティックは別の取引です。 |
| `OutOfOrder` | `ts_ms` が最後に適用されたタイムスタンプより前、または設定されたいずれかの期間のバケットがその期間の最後のバケットより前、または形成中のバーが存在しない状態で確定済みまたはシード済みのバケットと等しい。 |

無視されたものを含め、あらゆる `push` がアグリゲーターを開始します。後からの `seed` は `SeedError::AlreadyStarted` を返します。

## シード

`seed(period, bars)` は最初の `push` の前に確定済みの履歴バーを読み込み、設定された期間ごとに最大 1 回です。各バーは順に検証されます：`Bar::validate`、次に厳密に増加する `ts`、次にその期間と設定されたタイムゾーンに対する `ts == bucket_start`。最初の失敗で `SeedError` を返し、何も書き込みません。

```rust
use klinegp_agg::{AggregationConfig, TickAggregator};
use klinegp_core::{Bar, Period};

let mut agg = TickAggregator::new(AggregationConfig::new([Period::Min5]))
    .expect("valid aggregation config");
agg.seed(
    Period::Min5,
    &[Bar {
        ts: 1_704_188_100_000, // 2024-01-02T09:35:00Z, aligned to a 5-minute bucket
        open: 100.5,
        high: 102.0,
        low: 100.0,
        close: 101.5,
        volume: 120.0,
    }],
)
.expect("aligned seed bars");
```

シードに成功すると、最後のバーが最新の確定済みバーとして扱われます。`snapshot(period)` は新しい形成中のバーが始まるまでそれを返し、そのシード済みバケット内のティックは `OutOfOrder` になります。より新しいバケットのティックは `closed = None` で形成中のバーを開きます。空のスライスは期間をシード済みとしてマークし、状態を変更しません。

`snapshot(period)` は現在の形成中のバーを返し、なければ最新の確定済みまたはシード済みバーを返します。未知または未シードの期間は `None` を返します。

## 売買代金と Series の配線

各ティックは `turnover = tick.turnover.unwrap_or(tick.price * tick.volume)` を設定されたすべての期間の形成中のバーに加算します。`PeriodUpdate.turnover` は現在の形成中の合計で、`ClosedBar.turnover` は確定したバーの最終合計です。新しい形成中のバーはそれを開いたティックからやり直します。

売買代金値は非負で NaN になりません。通常の大きさでは有限ですが、積または累積和が `f64` をオーバーフローする極端な有限入力ではパニックせず `+infinity` を返します。有限性は厳格な保証ではありません。

`Bar` は既存のフィールドを保ちます。このクレートは GPUI、TUI、`Series` の API を呼びません。ホストが `PeriodUpdate.bar` を自身の `Series` に書き込むかどうか、`turnover` を `Series` の売買代金サイドカー（たとえば `Series::set_turnover`）に保存するかどうかを決めます。バーと売買代金はそれ以外はホストが所有します。

## `iana-timezone` feature

`iana-timezone` feature は既定で無効で、`klinegp-core/iana-timezone` を転送します。クレート自体は `jiff` に依存しません。暦バケットを IANA ゾーンと DST 規則に従わせたい場合に有効にします：

```sh
cargo add klinegp-agg --features iana-timezone
```

```rust
use klinegp_agg::{AggregationConfig, TickAggregator, TradeTick};
use klinegp_core::{ChartTimeZone, Period};

let zone = ChartTimeZone::iana("America/New_York").expect("bundled IANA zone");
let mut agg = TickAggregator::new(
    AggregationConfig::new([Period::Week1]).with_timezone(zone),
)
.expect("valid aggregation config");
let batch = agg.push(TradeTick {
    ts_ms: 1_710_054_000_000, // 2024-03-10T07:00:00Z, Sunday 03:00 EDT
    price: 100.0,
    volume: 1.0,
    turnover: None,
});
assert_eq!(batch.updates[0].bar.ts, 1_709_528_400_000);
```

2024-03-10 の DST 週では、上の最初のティックは、ローカルの月曜 2024-03-04 00:00 EST（2024-03-04T05:00:00Z、`1_709_528_400_000`）に始まる `Week1` バケットに入ります。翌週はローカルの月曜 2024-03-11 00:00 EDT（2024-03-11T04:00:00Z、`1_710_129_600_000`）に始まるため、その週は 167 時間です。過去と将来の遷移も同じ最早瞬間の規則を使用します。

feature なしでも固定オフセットとカスタム `TimeZoneResolver` 実装は暦バケットを駆動できますが、`ChartTimeZone::iana` は利用できず、既定ビルドは `jiff` 依存を追加しません。

## 制限と非目標

- 組み込みの取引暦、休日テーブル、取引日帰属、夜間セッションのバケット化はありません。`TradingSession` は個々のティックのタイムスタンプをフィルタリングするだけで、バケット境界を再定義しません。
- 市場データフィード、ネットワーククライアント、取引所プロトコル、オンラインのタイムゾーンデータベース更新はありません。
- アグリゲーター状態の永続化、シリアライズ、チェックポイント、複数銘柄・複数フィードのルーティングはありません。
- GPUI/TUI の統合、描画、UI はありません。アグリゲーターはヘッドレスです。
- `Series` への書き込みはありません。バーと売買代金の保存はホストが所有します。
- 注文マッチング、ポジション、リスク制御はありません。
- 空のバケットは合成バーで埋められず、各期間は形成中のバーを 1 本だけ公開します。`snapshot` は売買代金なしでバーを返します。

関連：[機能](capabilities.md)、[はじめに](getting-started.md)、[データ連携](data-integration.md)、[軸とフォーマット](axes-and-formatting.md)、[バージョンと互換性](migration.md)。
