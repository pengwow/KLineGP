---
title: 데이터 연동
description: 데이터 모델, 주기, 비동기 DataLoader 페이징, push_tick, 실시간 구독, 심볼과 주기 전환, 일반적인 함정을 설명합니다.
---

# 데이터 연동

모든 시장 데이터는 호스트가 제공합니다. KLineGP는 바와 틱을 저장, 검증, 집계, 렌더링하지만 시장 데이터 피드와 네트워크 클라이언트는 포함하지 않습니다. `DataLoader`는 선택적으로 `subscribe`를 구현해 실시간 업데이트를 제공할 수 있으며, 뷰가 구독 세션을 관리하고 수신한 틱과 완전한 바를 적용합니다. 이 페이지에서는 데이터 모델(`Bar`, `Tick`, `Series`, `Period`), `DataLoader`를 통한 비동기 기록 로드, 실시간 `push_tick`과 구독, 심볼과 주기 전환, 그리고 호스트 통합에서 가장 자주 걸리는 함정을 다룹니다. 뷰 자체의 마운트는 [임베딩](embedding.md)부터 시작하세요.

## 데이터 모델

### Bar

`Bar`는 원시 숫자 단위의 OHLCV 바 하나이며 메모리 레이아웃은 48바이트로 고정됩니다.

| 필드 | 타입 | 단위 및 규칙 |
|---|---|---|
| `ts` | `i64` | 바 시작 시간(UTC 밀리초). 엄격한 증가는 `Bar` 단독이 아니라 `Series`가 검사합니다. |
| `open` | `f64` | 시가. 원시 가격 단위. |
| `high` | `f64` | 최고가. 원시 가격 단위. |
| `low` | `f64` | 최저가. 원시 가격 단위. |
| `close` | `f64` | 종가. 원시 가격 단위. |
| `volume` | `f64` | 거래량. 원시 거래량 단위이며 음수가 아니어야 합니다. |

`Bar::validate`(바가 `Series`에 들어갈 때도 실행됨)는 다음을 강제합니다:

- 모든 부동소수점 필드(`open`, `high`, `low`, `close`, `volume`)는 유한해야 합니다.
- `volume >= 0`
- `high >= max(open, close)`이고 `low <= min(open, close)`입니다.

가격이 양수일 필요는 없습니다. `ts`는 시리즈 내에서 엄격히 증가해야 하는데, 이 규칙은 `Series`에 속하므로 단일 바는 이웃 바를 알기 전에도 생성할 수 있습니다.

### Tick

`Tick`은 업스트림 피드가 이미 바 버킷에 맞춘 시장 증분입니다.

| 필드 | 타입 | 단위 및 규칙 |
|---|---|---|
| `ts` | `i64` | 바 버킷 시작 시간(UTC 밀리초). 업스트림에서 정렬됨. |
| `price` | `f64` | 체결 가격. 원시 가격 단위이며 유한해야 합니다. |
| `volume_delta` | `f64` | 이 틱의 거래량 증분. 유한하고 음수가 아니어야 합니다. |

`Tick::validate`는 유한하지 않은 가격, 유한하지 않은 거래량 증분, 음수 증분을 거부합니다. 라이브러리는 틱 타임스탬프를 주기 경계로 반올림하지 않습니다. 이 페이지 끝의 함정을 참고하세요.

### Series

`Series`는 뷰가 그리는 컨테이너로, 시간에 대해 엄격히 증가하는 마감된 바 배열에 최대 한 개의 형성 중인 바(최신의 아직 마감되지 않은 바)를 더한 것입니다.

- 생성: `Series::new(symbol, period)`은 빈 시리즈를 만듭니다(`revision = 0`, `epoch = 0`). `Series::from_closed(symbol, period, bars)`는 마감된 바에서 생성하며, `Series::from_closed_with_turnover(symbol, period, bars, turnover)`는 정렬된 거래대금 열도 첨부합니다. 두 생성자 모두 원자적입니다. 잘못된 바나 거래대금 값이 하나라도 있으면 호출 전체가 실패하고 부분 시리즈가 반환되지 않습니다.
- 읽기: `len()`은 마감된 바와 형성 중인 바를 모두 세고, `len_closed()`는 마감된 바만 셉니다. `is_empty()`는 둘 다 없을 때 true입니다. `get(index)`는 먼저 마감된 바를 인덱싱한 다음 형성 중인 바를 참조합니다. `last()`는 형성 중인 바를 우선하고, `closed()`는 마감된 슬라이스를, `forming()`은 선택적 형성 중인 바를 반환합니다.
- 거래대금 사이드카: 모든 바(마감 + 형성 중)에 정렬된 선택적 바별 거래대금 열입니다. 알 수 없는 위치는 `NaN`으로 저장됩니다. 알려진 값은 `turnover_at(index)`로 읽으며, 범위를 벗어난 인덱스, 열이 없음, 알 수 없는 위치이면 `None`을 반환합니다. `set_turnover(Option<Vec<f64>>)`로 열을 설정하거나 해제합니다. 전달하는 값은 유한하고 음수가 아니어야 하며 길이는 바 개수와 일치해야 합니다.
- 버전 관리: `revision()`은 모든 유효한 변경(추가, 틱 업데이트, 앞쪽 삽입, 거래대금 변경)마다 증가합니다. `epoch()`는 기록의 원점으로, 이전 기록을 앞에 삽입하거나 거래대금 열이 바뀔 때(사이드카를 확립하는 첫 `append_closed_with_turnover` 호출 포함) 증가하여 지표에 처음부터 다시 작성하도록 알립니다. 더 새로운 바를 추가만 하는 것은 `epoch()`를 변경하지 않으며, 단 그 추가가 거래대금 사이드카를 확립하는 첫 `append_closed_with_turnover` 호출인 경우는 예외입니다.
- 주기는 메타데이터입니다: `Series`는 표시와 요청 의미론을 위해서만 `Period`를 저장하며 틱을 버킷으로 집계하지 않습니다.

## 주기

`Period`는 `#[non_exhaustive]` 열거형입니다. 기존 `Min1`, `Min5`, `Min15`, `Min30`, `Hour1`, `Hour4`, `Day1`, `Week1`, `Month1` 외에 `Second1`, `Second5`, `Second15`, `Second30`, `Year1`, `Custom(PeriodSpec)`을 정의합니다. 라이브러리의 모든 타임스탬프는 UTC 밀리초입니다. `Period`는 요청과 표시 의미론을 위한 메타데이터일 뿐입니다. `Series`는 틱을 주기 경계에 맞추거나 바으로 집계하지 않습니다. 호스트는 요청한 주기로 이미 버킷화된 바를 제공해야 합니다.

`PeriodSpec { unit: PeriodUnit, span: u32 }`는 범위와 `PeriodUnit::{Second, Minute, Hour, Day, Week, Month, Year}`를 조합합니다. 예를 들어 `Period::Custom(PeriodSpec { unit: PeriodUnit::Minute, span: 2 }).label()`은 `2m`을 반환하고, `Period::Custom(PeriodSpec { unit: PeriodUnit::Second, span: 5 })`는 UTC 시간 레이블을 `HH:mm:ss`로 서식화합니다.

| 변형 | `label()` 예 | `nominal_ms()` |
|---|---|---|
| `Min1`..`Day1` | `1m`, `5m`, `15m`, `30m`, `1h`, `4h`, `1d` | 고정 밀리초 길이의 `Some(...)` |
| `Week1`, `Month1`, `Year1` | `1w`, `1M`, `1Y` | `None`; 달력에 따라 달라짐 |
| `Second1`, `Second5`, `Second15`, `Second30` | `1s`, `5s`, `15s`, `30s` | `Some(1000)`..`Some(30000)` |
| `Custom(PeriodSpec)` | `{span}`과 단위 접미사(`s`, `m`, `h`, `d`, `w`, `M`, `Y`) | Second/Minute/Hour/Day이고 span이 0이 아니며 오버플로가 없을 때만 `Some(...)`; Week/Month/Year, span 0 또는 오버플로는 `None` |

`nominal_ms()`는 `Week1` / `Month1` / `Year1`, 사용자 정의 `Week` / `Month` / `Year` 단위, span 0, 오버플로에 대해 `None`을 반환합니다. `is_intraday()`는 모든 초·분·시간 변형과 단위가 Second, Minute, Hour이면서 `span >= 1`인 사용자 정의 범위에 대해 true입니다. `label()`은 표와 같은 짧은 레이블(`15s`, `1Y`, `2m` 등)을 반환합니다. 사용자 정의 주기는 기본 외부 태그 형식 `{"Custom":{"unit":"Minute","span":2}}`로 직렬화되며 `"Min1"` 같은 기존 JSON 값도 읽을 수 있습니다.

## 기록 로드

### DataLoader 트레이트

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

`BoxFuture<T>`는 `Pin<Box<dyn Future<Output = T> + Send + 'static>>`입니다. 라이브러리는 비동기 런타임에 의존하지 않습니다. 호스트는 `load`를 스레드 풀, 실행기 타이머, 또는 이미 준비된 future를 반환하는 동기 페이크로 구현할 수 있습니다.

`LoadRequest`는 한 페이지의 요청을 설명합니다:

| 필드 | 타입 | 의미 |
|---|---|---|
| `symbol` | `SymbolId` | 로드할 심볼. |
| `period` | `Period` | 로드할 바 주기. |
| `before_ts` | `Option<i64>` | 이 UTC 밀리초 타임스탬프보다 엄격히 이전 바만 요청합니다. `None`은 최신 페이지를 요청합니다. |
| `limit` | `usize` | 이 페이지의 최대 바 수. |

`LoadResponse`는 페이지를 돌려줍니다:

| 필드 | 타입 | 의미 |
|---|---|---|
| `bars` | `Vec<Bar>` | 마감된 바 한 페이지. 시간에 대해 엄격히 증가. |
| `turnover` | `Option<Vec<f64>>` | 선택적 거래대금 열. `bars`와 길이가 같고 모든 값이 유한하며 음수가 아닙니다. `None`은 이 페이지에 열이 없음을 뜻합니다. |
| `has_more_older` | `bool` | 더 이전 기록이 있어 추가 페이징이 가능한지 여부. |

`LoadError { message, retryable }`은 재시도 가능한 전송 실패와 영구적인 실패(예: 알 수 없는 심볼)를 구분합니다. `LoadResponse::new(bars, has_more_older)`는 거래대금 없는 응답을 만드는 단축형입니다.

### 세대, 티켓, 상태 및 적용 결과

- `LoadKind`는 `Latest`(최신 페이지가 시리즈 전체를 대체) 또는 `Older`(이전 페이지가 시리즈 앞에 삽입)입니다.
- `RequestTicket { generation, kind, request }`는 모든 요청에 발급됩니다. 응답은 같은 티켓을 함께 돌려보내야 합니다.
- `LoadStatus`는 `Idle`(아직 요청하지 않음), `Loading`, `Loaded`, 또는 `Error { message, retryable }`입니다. `is_loading()`과 `error()`는 편의 접근자입니다.
- `LoadApply`는 응답 적용의 결과입니다: `Stale`(세대 불일치: 응답 전체를 버리고 아무것도 변경하지 않음), `Ignored`(세대는 일치하지만 대응하는 진행 중 요청이 없음. 예를 들어 중복되거나 위조된 응답: 부작용 없음), `Replaced { has_more_older }`, `Prepended { count, has_more_older }`, `Failed { retryable }`.
- 세대 의미론: `load_latest`, `switch_symbol`, `switch_period` 및 Latest 재시도는 각각 세대를 전진시킵니다. Older 재시도는 같은 이전 페이지를 재시도할 수 있으면 세대를 유지합니다. 티켓의 세대가 더 이상 일치하지 않는 응답은 모두 `Stale`로 버려지므로 이전 심볼이나 주기의 늦게 도착한 페이지가 차트에 다시 나타나는 일은 없습니다. 세대는 일치하지만 진행 중인 요청이 없는 응답은 부작용 없이 무시됩니다.

호스트는 직접 `DataLoader::load`를 호출해 바를 `Series`에 밀어 넣지 말아야 합니다. 요청은 뷰가 구동하게 하고, 결과는 `apply_load_result`를 통해 돌려보내세요. 이곳이 티켓을 존중하고 시리즈, 지표, 상태, 뷰포트를 함께 갱신하는 유일한 지점입니다. Latest 응답을 적용하면 해당 페이지로 `Series`를 다시 작성하며(`turnover`가 제공되면 함께 설정), 잘못된 바는 로드를 재시도 가능한 `Error`로 실패시키고 기존 시리즈는 건드리지 않습니다. Older 응답을 적용하면 현재 가장 오래된 바보다 엄격히 이전인 바만 유지되어 앞에 삽입되며, `count`개의 바를 앞에 삽입하면 뷰포트가 오른쪽으로 `count`만큼 이동해 보이는 내용이 제자리에 유지됩니다.

### 페이징, 재시도 및 뷰 메서드

- 페이지당 `DEFAULT_LOAD_LIMIT = 500`개의 바. `ChartConfig::load_page_size`로 덮어쓸 수 있으며 `0`은 기본값으로 폴백합니다.
- `AUTO_LOAD_OLDER_EDGE_BARS = 1.0`: 뷰포트의 오른쪽 경계가 왼쪽의 합법적 스크롤 위치에서 한 바 이내로 가까워지면, 상태가 `Loaded`이고 `has_more_older`가 true이며 진행 중인 older 요청이 없고 자동 추적이 꺼져 있을 때 뷰가 자동으로 이전 페이지 하나를 요청합니다. 뷰포트가 다시 왼쪽 경계를 벗어나면 자동 요청이 다시 활성화됩니다.
- 뷰 메서드: `set_loader(Arc<dyn DataLoader>)`는 로더를 설치하고, `load_latest(cx)`는 최신 페이지를 요청하며, `load_older(cx)`는 이전 페이지 하나를 요청하고, `retry_load(cx)`는 마지막 재시도 가능한 실패를 재시도합니다. `switch_symbol(symbol, cx)`와 `switch_period(period, cx)`는 세션을 전환합니다. `has_more_older()`, `load_status()`, `loader_generation()`, `is_loading_latest()`, `is_loading_older()`는 컨트롤러 상태를 보고합니다.
- `load_latest`는 로더가 설정되지 않았을 때 `false`를 반환합니다. `load_older`는 상태가 `Loaded`이고 `has_more_older`가 true이며 시리즈가 비어 있지 않고 older 요청이 진행 중이 아닐 때만 `true`를 반환합니다. `retry_load`는 로더가 없거나 현재 오류가 재시도 가능하지 않으면 `false`를 반환합니다.
- Latest 요청이 진행 중인 동안 차트는 로드 중 배너를 그립니다. 재시도 가능한 실패는 재시도 배너를 그립니다. `load_retry_rect()`와 `load_banner_layout()`이 그 기하 정보를 노출합니다(재시도 히트 영역은 `None`이 아님). 배너를 클릭하면 `retry_load`가 호출됩니다.

### 최소 로더 예시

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

뷰는 요청을 실행하고 티켓을 보관하며 future가 완료되면 응답을 적용합니다. 이 요청이 진행 중일 때 호스트가 심볼이나 주기를 전환하면 응답은 오래된 세대와 함께 도착하고 `Stale`로 버려집니다.

## 실시간 틱

`push_tick(&mut self, tick: Tick) -> Result<TickOutcome, SeriesError>`는 `Series::apply_tick`으로 전달됩니다:

| `TickOutcome` | 의미 |
|---|---|
| `UpdatedForming` | 현재 형성 중인 바와 같은 버킷: `high = max`, `low = min`, `close = price`, `volume += volume_delta`. `open`과 `ts`는 그대로입니다. |
| `RolledForming` | 틱이 현재 형성 중인 바보다 늦음: 이전 형성 바가 마감되어 마감 배열로 이동하고, 틱이 `open = high = low = close = price`로 새 형성 바를 시작합니다. |
| `StartedForming` | 형성 중인 바가 없고 틱이 마지막 마감 바보다 늦음(또는 마감 바가 없음): 틱이 첫 형성 바를 만듭니다. |
| `Dropped(DropReason)` | 틱이 버려지고 시리즈는 변하지 않습니다. |

`DropReason`은 버려진 이유를 설명합니다:

- `StaleLowerTs { tick_ts, forming_ts }`: 틱 타임스탬프가 현재 형성 중인 버킷의 시작 시간보다 이릅니다.
- `AlreadyClosed { tick_ts, last_closed_ts }`: 형성 중인 바가 없고 틱 타임스탬프가 마지막 마감 바의 시작 시간보다 늦지 않습니다.

호스트에게 중요한 두 가지 규칙:

1. **`push_tick`은 다시 그리지 않습니다.** 유효한 틱은 뷰를 더티로 표시하고 대기 중인 실시간 업데이트 카운터를 증가시킬 뿐 `cx.notify()`를 호출하지 않습니다. 다시 그리기는 호스트가 직접 트리거합니다. 보통 같은 update나 타이머 콜백 안에서 틱을 푸시한 직후 자기 엔티티에 `cx.notify()`를 호출합니다. 다음 prepaint가 더티 플래그를 소비하고 지표를 증분 동기화하며 필요한 경우에만 씬을 다시 작성합니다. `is_realtime_dirty()`가 이 플래그를 노출합니다.
2. **버려지거나 잘못된 틱은 아무것도 바꾸지 않습니다.** 버려진 틱은 `revision`과 모든 바 데이터를 변경하지 않습니다. 가격이 유한하지 않거나 `volume_delta`가 유한하지 않거나 음수인 틱은 `Err(SeriesError::InvalidTick)`를 반환하며 역시 시리즈를 변경하지 않습니다.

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

## 실시간 구독

`DataLoader::subscribe`는 선택적 실시간 계약입니다. 기본 구현이 `None`을 반환하므로 `load`만 구현한 기존 로더는 수정 없이 컴파일되고 이전과 동일하게 동작합니다. 실시간 업데이트를 푸시해야 하는 로더가 `subscribe`를 구현하며, 뷰는 구독이 필요할 때 현재 심볼과 주기로 호출합니다.

| 타입 | 역할 |
|---|---|
| `SubscribeRequest` | 뷰가 현재 표시 중인 심볼과 주기에 대한 구독 매개변수 `{ symbol, period }`. |
| `RealtimeSink` | 뷰가 만드는 스레드 안전 전송기. 로더는 자체 피드 스레드에서 `send(update)`를 호출합니다. `send`는 UI를 차단하지 않으며 구독이 중지되거나 대체되면 `Err(RealtimeSinkClosed)`를 반환합니다. |
| `RealtimeUpdate` | 업데이트 하나: 버킷에 정렬된 틱은 `Tick(Tick)`, 완전한 바는 `Bar(RealtimeBar)`. |
| `RealtimeBar` | `{ bar: Bar, turnover: Option<f64> }`. `Some`은 형성 중인 바에 거래대금을 기록하고(필요하면 열을 생성), `None`은 현재 거래대금 위치를 그대로 둡니다. |
| `RealtimeSubscription` | 구독 future가 완료될 때 반환되는 핸들. `unsubscribe(&self)`는 피드를 중지하며 멱등하고 어떤 스레드에서도 호출할 수 있으며 네트워크 IO를 기다리며 블록하면 안 됩니다. |
| `RealtimeSubscribeFuture` | `subscribe`가 반환하는 박싱된 future. `Result<Box<dyn RealtimeSubscription>, LoadError>`로 완료됩니다. |

`RealtimeStatus`는 다섯 가지 상태를 가진 `#[non_exhaustive]` 열거형입니다: `Idle`(구독 세션 없음), `Unsupported`(로더의 `subscribe`가 `None` 반환), `Subscribing`(구독 future 대기 중), `Subscribed`(업데이트가 sink를 통해 흐름), `Error { message, retryable }`(구독 실패 또는 업데이트 채널 종료).

### 수동 제어와 자동 수명 주기

`realtime_status()`는 현재 `RealtimeStatus`를 반환합니다. `restart_realtime(cx)`는 현재 세션을 해체하고 현재 심볼과 주기로 새 구독을 시작합니다. 로더가 요청을 수락하면 `true`를 반환합니다. 로더가 없거나 시리즈가 비어 있으면 `Idle`이 되고 `false`를 반환하며, 로더가 `subscribe`를 구현하지 않으면 `Unsupported`가 되고 `false`를 반환합니다. `stop_realtime(cx)`는 세션을 중지하고 리소스를 해제하며 실제로 중지된 내용이 있었는지 반환합니다.

뷰는 구독도 자동으로 관리합니다:

- Latest 로드가 성공하고 시리즈가 비어 있지 않으며 로더가 `subscribe`를 구현하면 뷰는 새 데이터에 대한 구독을 시작합니다. `load_latest`, `switch_symbol`, `switch_period`, `set_data`, `set_loader`, Latest의 `retry_load`, 뷰 삭제는 먼저 이전 세션을 해체합니다. `load_older`와 Older 재시도는 현재 구독을 건드리지 않습니다.
- 구독 실패나 미지원은 `LoadStatus`나 `Series` 데이터를 바꾸지 않습니다. 구독 오류나 업데이트 채널 종료는 `Error { message, retryable }`가 됩니다. `restart_realtime(cx)`로 다시 구독하세요.
- 해체 또는 대체 후에는 이전 sink가 `RealtimeSinkClosed`로 실패하며 새 세션을 오염시키지 않습니다. 세션이 대체된 뒤 완료된 구독 future는 즉시 해지되며 현재 상태를 덮어쓰지 않습니다.
- `Unsupported`는 자동으로 재시도되지 않습니다. `subscribe`를 지원하는 로더를 설치한 뒤 `restart_realtime(cx)`를 호출하세요.

### 업데이트 적용과 바 의미론

뷰는 UI 실행기에서 대기 중인 업데이트를 배치로 드레인합니다. 배치 안에서는 `Series::apply_tick` 또는 `Series::apply_bar`를 통해 도착 순서대로 적용되며, 유효하고 버려지지 않은 업데이트만 뷰를 더티로 표시하고 대기 중인 실시간 업데이트 카운터를 증가시킵니다. 배치가 끝나면 이벤트를 한 번만 내보내고 다시 그리기 알림은 최대 한 번입니다. 잘못되거나 오래되었거나 버려진 업데이트는 아무것도 바꾸지 않으며 panic하지 않습니다. sink는 UI를 차단하지 않습니다. 전송은 프레임을 기다리지 않고 큐에 들어가며, 전송 속도는 호스트가 제어하고 성공한 전송은 조용히 폐기되지 않습니다.

`push_bar(&mut self, bar: Bar, turnover: Option<f64>) -> Result<BarOutcome, SeriesError>`는 `Series::apply_bar`로 전달되며 `push_tick`처럼 뷰에 알리지 않습니다. 다음 다시 그리기는 호스트가 스케줄합니다. `Series::apply_bar` 의미론:

- 형성 중인 바가 있을 때: 같은 `ts`의 바는 형성 바를 전량 대체(`UpdatedForming`, `max`/`min` 병합 없음); 더 늦은 `ts`는 이전 형성 바를 그대로 마감하고 새 형성 바를 시작(`RolledForming`); 더 이른 `ts`는 `StaleLowerTs { bar_ts, forming_ts }`로 버려집니다.
- 형성 중인 바가 없을 때: `ts`가 마지막 마감 바보다 늦지 않은 바는 `AlreadyClosed { bar_ts, last_closed_ts }`로 버려집니다. 그렇지 않으면 첫 형성 바가 됩니다(`StartedForming`).
- `BarOutcome`은 `UpdatedForming`, `RolledForming`, `StartedForming`, `Dropped(BarDropReason)`입니다. 바와 명시적 `turnover`는 변경 전에 검증되며, 버려지거나 잘못된 바는 시리즈와 `revision`을 바꾸지 않습니다.
- 거래대금 sidecar는 형성 바를 따라갑니다. 첫 `Some`은 히스토리 바의 열을 만들고(알 수 없는 위치는 `NaN`) `epoch`를 전진시킵니다. 이후 `Some`은 현재 형성 위치를 덮어쓰고, `None`은 기존 값을 유지하며, 새 형성 바는 알 수 없는 위치를 추가합니다. 마감된 바는 다시 쓰이지 않습니다.

비동기 런타임에 의존하지 않는 최소 `subscribe` 구현:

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

이 로더를 설치하면 `view.set_loader(Arc::new(DemoLoader)); view.load_latest(cx);`가 초기 페이지를 로드하고, Latest 응답이 성공해 시리즈가 비어 있지 않을 때 구독을 자동으로 시작합니다. 피드 스레드는 `unsubscribe`가 중지 플래그를 설정하거나 `send`가 `RealtimeSinkClosed`를 반환할 때까지 sink로 업데이트를 보냅니다.

## 심볼과 주기 전환

`switch_symbol(symbol, cx)`와 `switch_period(period, cx)`는 `set_loader`로 설치된 로더가 필요하며, 없으면 `false`를 반환하고 뷰를 변경하지 않습니다. 성공하면 뷰는 다음을 수행합니다:

- 진행 중인 응답이 모두 버려지도록 세대를 전진시킵니다(이전 데이터가 다시 나타나지 않음);
- 시리즈를 빈 `Series::new(symbol, period)`로 즉시 대체합니다. 이전 바는 사라지며 "새 페이지가 도착할 때까지 이전 데이터를 유지"하는 모드는 없습니다;
- 빈 시리즈에 대해 모든 지표를 다시 작성합니다;
- 뷰포트를 오른쪽 끝 자동 추적으로 재설정하고 십자선과 상호작용 임시 상태를 지우며, 열려 있는 매개변수 대화상자를 닫습니다;
- 새 심볼 또는 주기에 대한 Latest 요청을 시작합니다.

풍부한 심볼 선택기를 위한 추가 API는 공개되지 않습니다. 심볼과 주기의 출처는 호스트가 정하며 이 두 메서드를 호출하면 됩니다.

## 제한과 일반적인 함정

- **틱은 버킷에 정렬되지 않습니다.** `Series`는 틱 타임스탬프를 주기 경계로 반올림하지 않습니다. 업스트림에서 `ts`를 버킷 시작 시간에 맞추세요. 그렇지 않으면 1분 바 시작 몇 초 후의 틱이 두 번째 버킷을 엽니다.
- **오래되었거나 순서가 어긋난 응답.** `generation`과 `RequestTicket`을 존중하세요. `apply_load_result`를 우회하거나 결과를 `Series`에 직접 쓰지 마세요. 전환 후 늦게 도착한 응답은 설계상 `Stale`입니다. 진행 중인 요청이 없는 중복 또는 위조 응답은 부작용 없이 `Ignored`입니다.
- **빈 시리즈에서 시작하기.** `Series::new`와 `set_data(series, cx)`를 함께 쓰거나 비어 있는 채로 `load_latest`를 호출하세요. `set_data`는 로드 컨트롤러를 `Idle`로 재설정하면서 세대를 단조 증가로 유지하므로 오래된 진행 중 응답이 새 데이터에 적용될 수 없습니다.
- **비유한 숫자와 음수 거래량은 거부됩니다.** NaN 또는 무한대 OHLCV, 음수 거래량, 음수 틱 증분, 증가하지 않는 타임스탬프는 복구되지 않고 거부됩니다. 호스트 데이터는 라이브러리에 넘기기 전에 검증하세요. 잘못된 Latest 페이지는 재시도 가능한 `Error`로 드러납니다.
- **시간대.** `Bar.ts`와 `Tick.ts`는 항상 UTC 밀리초이며 시간대는 표시 텍스트와 `TimeLabelContext.timezone`에만 영향을 줍니다. 차트 수준 `ChartTimeZone`(고정 오프셋, 호스트 리졸버, 또는 `iana-timezone` 활성 시 IANA)을 설정하고 툴팁 접미사에는 `DisplayOptions`의 `show_timezone_suffix`를 켜세요. 레이블과 툴팁은 타임스탬프마다 해석되므로 DST 전환과 fall-back 반복 시간이 bar마다 표시됩니다. 로컬 시간 버킷 정렬이나 거래 세션 처리는 없습니다.
- **이전 페이지는 시간으로 필터링됩니다.** Older 응답은 현재 가장 오래된 바보다 엄격히 이전인 바만 기여합니다. 더 이전 바가 반환되지 않으면 `has_more_older`가 false가 되고 바가 삽입되지 않습니다.
- **피드도, 네트워크 클라이언트도, 타이머도 없습니다.** 라이브러리가 소켓을 열거나 폴링하거나 재구독하지 않습니다. 연결, 전송 계층 재시도(`LoadError { retryable: true }`로 노출하면 내장 배너 재시도를 활용할 수 있음), 실제 `subscribe` 구현은 호스트가 소유합니다. `DataLoader::subscribe`가 구현된 경우에만 뷰가 구독 세션을 구동합니다.

## 관련 링크

- [임베딩](embedding.md) — 뷰 마운트와 호스트 업데이트 라이프사이클.
- [지표](indicators.md) — 시리즈 데이터가 바뀔 때 지표 인스턴스가 다시 작성되는 방식.
- [View API 빠른 참조](api-view.md) — 데이터 및 로드 메서드의 그룹별 시그니처.
