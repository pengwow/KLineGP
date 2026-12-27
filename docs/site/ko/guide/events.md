---
title: 이벤트
description: 8가지 ChartEvent 배리언트, 고정 디스패치 순서, ChartEventListener, 동적 구독의 기준선 의미를 설명합니다.
---

# 이벤트

KLineGP는 8가지 `ChartEvent` 배리언트를 통해 공개 상태 변경을 호스트 코드에 알립니다. 이벤트는 변경된 상태 값만 전달하며 엔티티나 가변 참조는 포함하지 않습니다. 디스패치는 동기적으로 뷰가 변경을 적용한 뒤 발생하므로 콜백은 공개 상태의 일관된 스냅샷을 관찰합니다.

## 이벤트 모델

- `ChartEvent` 페이로드는 공개 상태 값만 포함합니다. GPUI 엔티티, 가변 참조, 클로저 핸들은 전달하지 않습니다.
- 한 번의 작업이 여러 이벤트를 생성할 수 있습니다(예: Overlay 추가는 목록과 선택 모두를 바꿀 수 있음). 이들은 고정된 순서로 디스패치됩니다.
- 리스너 콜백이 등록되어 있지 않으면 뷰는 스냅샷이나 비교를 수행하지 않으므로 유휴 경로에 오버헤드가 없습니다.
- 이벤트는 실제 변경이 있은 뒤에만 발생합니다. 같은 값을 설정하면 아무 일도 일어나지 않으며 이벤트가 디스패치되지 않습니다.

## 이벤트

| 배리언트 | 페이로드 | 발생 시점 |
|---|---|---|
| `VisibleRangeChanged` | `{ viewport: Viewport, auto_follow: bool, range: Option<Range<usize>>, bar_count: usize }` | 뷰포트, 자동 추종 플래그, 메인 가시 범위 또는 시리즈 길이가 바뀌었을 때. `range`는 오버스캔을 포함한 `PaneId(0)`의 가시 범위이며 레이아웃 전에는 `None`입니다. `bar_count`는 형성 중인 바를 포함합니다. |
| `CrosshairChanged` | `{ crosshair: Option<CrosshairState> }` | 스냅된 십자선 상태가 바뀌었을 때. `None`으로 지워졌을 때도 포함합니다. |
| `OverlaysChanged` | `{ overlays: Vec<Overlay> }` | Overlay 목록, 앵커, 스타일, 잠금 또는 표시 여부가 바뀌었을 때. 페이로드는 숨겨졌거나 잠긴 것까지 포함한 모든 Overlay의 복사본이며 호스트 순서입니다. 선택만 바뀌거나 활성 도구만 바뀌면 발생하지 않습니다. |
| `SelectionChanged` | `{ selected_overlay: Option<OverlayId> }` | 선택된 Overlay가 바뀌었을 때. 선택 해제도 포함합니다. |
| `OverlayToolChanged` | `{ tool: Option<OverlayKind> }` | 활성 그리기 도구가 바뀌었을 때. 선택 모드(`None`)로 돌아갈 때도 포함합니다. |
| `MarkersChanged` | `{ markers: Vec<ChartMarker> }` | `replace_markers` 또는 `clear_markers`를 통해 마커 목록이 실제로 바뀌었을 때. 페이로드는 호스트 순서의 모든 마커 복사본입니다. |
| `MarkerInteractionChanged` | `{ hovered_marker: Option<MarkerId>, active_marker: Option<MarkerId> }` | 호버 미리보기 또는 고정 세부 상태가 바뀌었을 때. 지워졌을 때도 포함합니다. |
| `RealtimeStatusChanged` | `{ status: RealtimeStatus }` | 실시간 구독 상태가 실제로 바뀌었을 때: 시작 또는 중지, 구독 성공 또는 실패, 업데이트 채널 종료, 또는 로드·전환·데이터 교체로 인한 자동 정리. 실제 상태 변화마다 한 번만 발생합니다. |

## 디스패치 순서와 규칙

- 고정 순서는 `VisibleRangeChanged`, `CrosshairChanged`, `OverlaysChanged`, `SelectionChanged`, `OverlayToolChanged`, `MarkersChanged`, `MarkerInteractionChanged`, `RealtimeStatusChanged`입니다.
- 원래 다섯 이벤트의 상대적 순서는 그대로입니다. 두 마커 이벤트는 `OverlayToolChanged` 뒤에 추가되며 먼저 `MarkersChanged`, 다음 `MarkerInteractionChanged`가 옵니다.
- `RealtimeStatusChanged`는 기존 7가지 이벤트 뒤에 추가되며 `RealtimeStatus`가 실제로 바뀔 때(실패와 채널 종료 포함)에만 발생합니다. 구독에서 드레인된 실시간 업데이트 배치는 도착 순서대로 적용되며 업데이트마다가 아니라 배치 끝에서 한 번만 이벤트를 내보냅니다.
- 디스패치는 등록 순서에 따른 동기 브로드캐스트입니다. 핸들러는 디스패치가 시작될 때 스냅샷으로 수집되므로 콜백 중에 추가되거나 제거된 콜백은 현재 라운드에 영향을 주지 않습니다.
- 콜백은 빨리 반환해야 하며 현재 뷰를 동기적으로 수정하거나 같은 엔티티의 재진입 업데이트를 유발해서는 안 됩니다.
- 이벤트 스냅샷은 마커 리비전과 호버/활성 마커 ID만 저장하므로 `replace_markers`를 한 번도 호출하지 않은 호스트는 마커 이벤트를 받지 않습니다.

## 리스너와 구독

`ChartEventListener`는 복제 가능한 콜백 테이블입니다. 복제본은 같은 테이블을 공유하므로 복제본에서 핸들러를 추가하거나 제거하면 뷰에 설치된 복사본에도 영향을 줍니다. 예외는 `with_handler`입니다. 이는 해당 핸들러만 포함하는 새 리스너를 만들고 원래 리스너와 복제본을 수정하지 않습니다.

| 메서드 | 동작 |
|---|---|
| `ChartEventListener::new()` | 이벤트를 받지 않는 빈 리스너를 만듭니다. |
| `with_handler(handler)` | 이 핸들러만 포함하는 새 리스너를 반환합니다. 원래 리스너와 복제본은 수정되지 않습니다. |
| `add_handler(handler)` | `Fn(&ChartEvent) + Send + Sync` 콜백 하나를 추가하고 `ChartEventSubscriptionId`를 반환합니다. 같은 콜백을 두 번 등록하면 다른 ID가 할당되고 두 번 호출됩니다. |
| `remove_handler(id)` | 콜백 하나를 제거합니다. 알 수 없거나 이미 제거된 ID면 `false`를 반환합니다. |
| `clear_handlers()` | 모든 콜백을 제거하고 제거한 개수를 반환합니다. 구독 ID는 단조 증가하며 재사용되지 않습니다. |
| `handler_count()` | 현재 등록된 콜백 수. |
| `has_handler()` | 콜백이 하나 이상 등록되어 있는지 여부. |
| `dispatch(&ChartEvent)` | 이벤트 하나를 콜백 스냅샷에 동기적으로 디스패치합니다. 빈 리스너에서는 아무 일도 하지 않습니다. |

뷰는 이 기본 요소들을 이벤트 기준선도 유지하는 구독 API로 감쌉니다:

| 뷰 메서드 | 동작 |
|---|---|
| `event_listener()` | 현재 리스너에 대한 참조를 반환합니다. |
| `set_event_listener(listener)` | 리스너를 설치, 교체 또는 지웁니다. 같은 공유 테이블이나 동등하게 빈 리스너가 이미 설치되어 있으면 `false`를 반환합니다. 새로 설치한 비어 있지 않은 리스너는 현재 상태를 기준선으로 시작합니다. |
| `subscribe_chart_events(handler)` | 뷰의 리스너에 콜백 하나를 추가하고 `ChartEventSubscriptionId`를 반환합니다. 첫 콜백이 그 시점의 기준선을 설치합니다. |
| `unsubscribe_chart_events(id)` | 구독 하나를 제거합니다. 알 수 없는 ID면 `false`를 반환합니다. 마지막 콜백을 제거하면 기준선이 폐기됩니다. |
| `clear_chart_event_subscriptions()` | 뷰에서 모든 콜백을 제거하고 제거한 개수를 반환합니다. 기준선이 폐기됩니다. |
| `chart_event_subscription_count()` | 뷰에 현재 등록된 콜백 수. |

- 리스너를 설치하거나 첫 구독을 추가하면 현재 상태를 기준선으로 사용합니다. 과거 변경은 재생되지 않습니다.
- 마지막 콜백을 제거하면 기준선이 폐기됩니다. 다음 구독은 그 시점의 상태에서 시작하며 공백 기간에 일어난 변경을 내보내지 않습니다.
- 동적으로 추가/제거할 때는 `event_listener()`가 반환한 공유 리스너를 변경하는 대신 뷰 구독 API를 선호하세요. 후자는 기준선 재설정을 우회합니다.
- 구독 ID는 리스너가 단조 증가로 할당하며 제거 후 재사용되지 않으며 ID를 발급한 리스너에 대해서만 의미가 있습니다.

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

## 제한

- 상태 이벤트는 8가지뿐입니다. 더 세밀한 인터랙션, 테마 변경, 지표 업데이트를 위한 별도 도메인은 없습니다.
- 우선순위, 조건 필터, 디바운스, 비동기 큐는 지원되지 않습니다. 콜백은 발생 호출 안에서 동기적으로 실행됩니다.
- 와일드카드 구독은 없습니다. 콜백은 모든 이벤트를 받으며 관심 있는 배리언트를 직접 일치시켜야 합니다.
- 이벤트 페이로드는 공개 상태 값만 포함하며 뷰, 씬, 가변 핸들을 노출하지 않습니다.
- 콜백은 뷰를 수정하거나 재진입 업데이트를 동기적으로 유발해서는 안 됩니다. 그런 작업은 이후 프레임으로 예약하세요.

## 관련 링크

- [임베딩](embedding.md) — 뷰를 마운트하고 이벤트 리스너를 연결하며 호스트 상태를 배선합니다.
- [이벤트 마커](markers.md) — 마커 데이터, 인터랙션, 두 마커 이벤트 배리언트.
- [드로잉과 오버레이](overlays.md) — `OverlaysChanged`, `SelectionChanged`, `OverlayToolChanged`를 구동하는 Overlay 작업.
- [View API 빠른 참조](api-view.md) — 그룹별 뷰 참조의 이벤트 구독 메서드.
