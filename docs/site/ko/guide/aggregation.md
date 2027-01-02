---
title: 틱 집계
description: "klinegp-agg로 거래 틱을 여러 주기의 OHLCV 바로 집계합니다. 고정 및 달력 버킷, 시간대, 이슈, 시드, 거래대금, 스냅샷을 다룹니다."
---

# 틱 집계

`klinegp-agg`는 개별 `TradeTick` 거래를 하나 이상의 설정된 `Period`에 대한 OHLCV `Bar` 값으로 바꾸는 선택적이고 독립적인 크레이트입니다. 차트 크레이트와 분리되어 있으며, 아무것도 렌더링하지 않고, 네트워크 연결을 열지 않으며, `Series`에 아무것도 쓰지 않습니다. 출력을 어떻게 사용할지는 호스트가 결정합니다.

## 개요

`TickAggregator`는 유효한 각 틱을 설정된 모든 주기에 원자적으로 적용하고, 설정 순서대로 주기마다 하나의 `PeriodUpdate`가 담긴 `AggregationBatch`를 반환합니다. 각 업데이트는 새로 형성 중인 바, 누적된 거래대금, 롤오버로 마감된 이전 바(`closed`)를 담습니다. 무시된 틱은 `TickIssue`를 보고하고 상태를 전혀 바꾸지 않습니다.

- 결정론적: 같은 틱, 설정, 시간대는 항상 같은 바와 이슈를 만듭니다.
- 다중 주기: 틱 하나가 한 번에 여러 주기를 갱신하거나 롤할 수 있습니다.
- 고정 및 달력 버킷: 고정 명목 기간은 UTC epoch에 정렬되고, 주·월·연은 `ChartTimeZone`의 로컬 달력 경계를 따릅니다.
- 명시적 이슈: 잘못된 틱, 거래 시간이 아닌 틱, 중복 틱, 순서가 어긋난 틱은 부작용이 전혀 없습니다.
- 시드와 스냅샷: 첫 `push` 전에 `seed`로 마감된 기록을 로드하고, `snapshot`으로 형성 중이거나 가장 최근에 마감된 바를 읽습니다.
- 거래대금은 `Bar`와 별도로 추적되며 `Bar`에 필드가 추가되지 않습니다.

## 설치

```toml
[dependencies]
klinegp-agg = "0.10.0"
```

이 크레이트의 직접 의존성은 `klinegp-core`와 `thiserror`입니다. 기본 빌드는 GPUI, TUI, `jiff` 또는 다른 시간대 의존성을 가져오지 않지만, `klinegp-core` 자체의 전이 의존성(예: `serde`)은 그대로 적용됩니다.

## 빠른 시작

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

`AggregationConfig::new(periods)`는 기본적으로 `ChartTimeZone::fixed(TimeZoneOffset::UTC)`에 세션이 없습니다. 달력 버킷을 바꾸려면 `with_timezone`을, 틱 타임스탬프를 필터링하려면 `with_session`을 사용하세요. 저장소 예제는 다중 주기 롤오버, 시드된 기록, 거부된 비거래 시간 틱, IANA DST 주를 다룹니다:

```sh
cargo run -p klinegp-agg --example synthetic_ticks
cargo run -p klinegp-agg --features iana-timezone --example synthetic_ticks
```

## API

모든 공개 항목은 크레이트 루트(`klinegp_agg`)에서 내보냅니다.

| 항목 | 종류 | 용도 |
| --- | --- | --- |
| `TradeTick { ts_ms, price, volume, turnover }` | 구조체 | 거래 하나. `ts_ms`는 UTC 밀리초이며 `price`와 `volume`은 유한하고 음수가 아니어야 합니다. `turnover: Some(_)`도 유한하고 음수가 아니어야 하며 `None`은 `price * volume`으로 폴백합니다. |
| `TradingSession` | 트레이트 | `is_open(&self, utc_ms: i64) -> bool`이 틱 타임스탬프를 필터링하며 `None`은 항상 열림을 뜻합니다. 버킷 경계는 바꾸지 않습니다. |
| `AggregationConfig` | 구조체 | 공개 필드 `periods`, `timezone`, `session`. `new(periods)`는 세션 없는 UTC가 기본이며 `with_timezone`, `with_session` 빌더를 제공합니다. |
| `TickAggregator` | 구조체 | `new(config)`가 주기를 검증하고 `config()`, `seed(period, bars)`, `push(tick)`, `snapshot(period)`를 제공합니다. |
| `AggregationBatch` | 구조체 | 설정 순서대로 `updates: Vec<PeriodUpdate>`(무시되면 비어 있음)와 `issued: TickDisposition`. |
| `PeriodUpdate` | 구조체 | `period`, 현재 형성 중인 `bar`, 그 `turnover`, `closed: Option<ClosedBar>`. |
| `ClosedBar` | 구조체 | 롤오버로 마감된 바의 최종 `bar`와 `turnover`. |
| `TickDisposition` | 열거형 | `Applied` 또는 `Ignored(TickIssue)`. |
| `TickIssue` | 열거형 | `OutOfOrder`, `Duplicate`, `NotTradingTime`, `InvalidTick(TickField)`. |
| `TickField` | 열거형 | `Price`, `Volume`, `Turnover`. |
| `AggregationConfigError` | 열거형 | `TickAggregator::new`에서 나오는 `EmptyPeriods`, `DuplicatePeriod(period)`, `InvalidPeriod(period)`. |
| `SeedError` | 열거형 | `UnknownPeriod`, `AlreadyStarted`, `AlreadySeeded`, `InvalidBar`, `NotAligned`, `NotIncreasing`. |

`TickIssue`, `TickField`, `TickDisposition`, `AggregationConfigError`, `SeedError`는 `#[non_exhaustive]`이므로 외부 match에는 와일드카드 암이 필요합니다.

## 버킷 의미론

### 고정 명목 기간

양의 명목 기간을 가진 주기(`Second1`/`Second5`/`Second15`/`Second30`, `Min1`/`Min5`/`Min15`/`Min30`, `Hour1`/`Hour4`, `Day1`, 초/분/시간/일 단위의 `Custom` 범위)는 UTC epoch에 정렬됩니다. 버킷 시작은 `ts_ms.div_euclid(nominal_ms) * nominal_ms`입니다. 설정된 시간대는 이 버킷을 바꾸지 않습니다. `Day1`은 로컬 하루나 거래일이 아니라 고정 24시간 UTC 버킷입니다.

### 달력 주기

`Week1`, `Month1`, `Year1`과 1단위 이상인 `Custom` 주/월/연 범위는 설정된 `ChartTimeZone`(기본 고정 UTC)의 로컬 달력 경계를 따릅니다. 주는 로컬 월요일 00:00, 월은 1일 00:00, 연은 1월 1일 00:00에 시작합니다.

### DST와 가장 이른 시점

달력 버킷의 `bar.ts`는 로컬 벽시계 시간이 그 버킷에 속하는 가장 이른 UTC 시점입니다. 봄 forward 갭 때문에 버킷 시작이 로컬에 존재하지 않으면 점프 이후 첫 시점에 버킷이 시작됩니다. fall-back으로 로컬 시간이 반복되면 더 이른 발생을 사용합니다. 따라서 `Week1` 버킷은 전환을 가로지를 때 167시간 또는 169시간 동안 이어질 수 있습니다.

### 사용자 정의 앵커

`Custom` 달력 범위는 고정 앵커에서 연속 단위를 묶습니다. 주는 1969-12-29(1970-01-01이 속한 주의 월요일)부터, 월은 1970-01부터, 연은 1970년부터 셉니다. `0`인 범위, 오버플로하는 고정 범위, 고정 또는 달력 의미가 없는 주기는 `AggregationConfigError::InvalidPeriod`로 거부됩니다.

버킷 산술은 `i128` 중간값을 사용하고 `i64` 범위로 clamp하므로 임의의 `i64` 타임스탬프도 panic이나 overflow 없이 동작합니다. 빈 버킷은 바를 만들지 않습니다. 바는 틱이 처음 그 버킷에 도착할 때만 생성됩니다.

## 이슈

`push`는 고정된 순서로 검사합니다: 필드 검증, 세션, 중복, 순서 어긋남 또는 마감된 버킷, 그 다음 적용. 어떤 실패든 빈 `updates`와 함께 `TickDisposition::Ignored(issue)`를 반환하고, 마지막으로 적용된 타임스탬프와 틱, 형성 중인 바, 거래대금을 포함한 모든 상태 요소를 그대로 둡니다. 나중의 유효한 틱은 정상적으로 계속 동작합니다.

| 이슈 | 발생 조건 |
| --- | --- |
| `InvalidTick(TickField)` | 필드가 유한하지 않거나 음수입니다. `Price`, `Volume`, `Turnover` 순서에서 첫 번째 잘못된 필드를 보고합니다. |
| `NotTradingTime` | 설정된 `TradingSession::is_open`이 틱 타임스탬프에 대해 `false`를 반환했습니다. |
| `Duplicate` | 틱이 `ts_ms`, `price`, `volume`, `turnover` 모두에서 직전에 적용된 틱과 정확히 같습니다. 같은 밀리초라도 필드가 다른 틱은 서로 다른 거래입니다. |
| `OutOfOrder` | `ts_ms`가 마지막으로 적용된 타임스탬프보다 이르거나, 설정된 어떤 주기의 버킷이 그 주기의 마지막 버킷보다 이르거나, 형성 중인 바가 없는데 마감되었거나 시드된 버킷과 같습니다. |

무시된 `push`를 포함한 모든 `push`는 집계기를 시작시킵니다. 이후의 `seed`는 `SeedError::AlreadyStarted`를 반환합니다.

## 시드

`seed(period, bars)`는 첫 `push` 전에 마감된 과거 바를 로드하며, 설정된 주기마다 최대 한 번입니다. 각 바는 순서대로 검증됩니다: `Bar::validate`, 엄격히 증가하는 `ts`, 해당 주기와 설정된 시간대에 대해 `ts == bucket_start`. 첫 실패는 `SeedError`를 반환하고 아무것도 쓰지 않습니다.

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

성공적인 시드 후 마지막 바는 가장 최근에 마감된 바로 취급됩니다. `snapshot(period)`는 새 형성 바가 열릴 때까지 그 바를 반환하며, 시드된 버킷의 틱은 `OutOfOrder`입니다. 더 새로운 버킷의 틱은 `closed = None`인 형성 바를 엽니다. 빈 슬라이스는 상태를 바꾸지 않고 그 주기를 시드됨으로 표시합니다.

`snapshot(period)`는 현재 형성 중인 바를, 그렇지 않으면 가장 최근의 마감되었거나 시드된 바를 반환합니다. 알 수 없거나 시드되지 않은 주기는 `None`을 반환합니다.

## 거래대금과 Series 연결

각 틱은 설정된 모든 주기의 형성 바에 `turnover = tick.turnover.unwrap_or(tick.price * tick.volume)`를 더합니다. `PeriodUpdate.turnover`는 현재 형성 중인 총계이고 `ClosedBar.turnover`는 마감된 바의 최종 총계입니다. 새 형성 바는 그것을 연 틱부터 다시 시작합니다.

거래대금 값은 음수가 아니며 절대 NaN이 아닙니다. 일반적인 크기에서는 유한하지만, 곱이나 누적 합이 `f64`를 오버플로하는 극단적인 유한 입력은 panic 없이 `+infinity`를 낳습니다. 유한성은 하드 보장이 아닙니다.

`Bar`는 기존 필드를 유지합니다. 크레이트는 GPUI, TUI, `Series` API를 절대 호출하지 않습니다. `PeriodUpdate.bar`를 `Series`에 쓸지, `turnover`를 `Series` 거래대금 사이드카(예를 들어 `Series::set_turnover`)에 저장할지는 호스트가 결정합니다. 그 외의 바와 거래대금은 호스트 소유입니다.

## `iana-timezone` feature

`iana-timezone` feature는 기본 꺼짐이며 `klinegp-core/iana-timezone`을 전달합니다. 크레이트 자체는 `jiff`에 의존하지 않습니다. 달력 버킷이 IANA 시간대와 DST 규칙을 따라야 할 때 활성화하세요:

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

2024-03-10 DST 주에서 위의 첫 틱은 로컬 월요일 2024-03-04 00:00 EST에 시작하는 `Week1` 버킷, 즉 2024-03-04T05:00:00Z(`1_709_528_400_000`)에 들어갑니다. 다음 주는 로컬 월요일 2024-03-11 00:00 EDT, 2024-03-11T04:00:00Z(`1_710_129_600_000`)에서 시작하므로 그 주는 167시간입니다. 과거/미래 전환에도 같은 가장 이른 시점 규칙이 적용됩니다.

feature가 없으면 고정 오프셋과 사용자 정의 `TimeZoneResolver` 구현이 여전히 달력 버킷을 구동하지만 `ChartTimeZone::iana`는 사용할 수 없고 기본 빌드는 `jiff` 의존성을 추가하지 않습니다.

## 한계와 비목표

- 내장 거래 달력, 휴일 표, 거래일 귀속, 야간 세션 버킷화가 없습니다. `TradingSession`은 개별 틱 타임스탬프만 필터링하며 버킷 경계를 재정의하지 않습니다.
- 시장 데이터 피드, 네트워크 클라이언트, 거래소 프로토콜, 온라인 시간대 데이터베이스 갱신이 없습니다.
- 집계기 상태의 영속성, 직렬화, 체크포인팅이 없으며 다중 심볼이나 다중 피드 라우팅도 없습니다.
- GPUI/TUI 통합, 렌더링, UI가 없습니다. 집계기는 헤드리스입니다.
- `Series` 쓰기가 없습니다. 바와 거래대금 저장소는 호스트가 소유합니다.
- 주문 매칭, 포지션, 리스크 제어가 없습니다.
- 빈 버킷은 합성 바로 채워지지 않으며 각 주기는 형성 바 하나만 노출합니다. `snapshot`은 거래대금 없는 바를 반환합니다.

관련: [기능](capabilities.md), [시작하기](getting-started.md), [데이터 연동](data-integration.md), [축과 서식](axes-and-formatting.md), [버전과 호환성](migration.md).
