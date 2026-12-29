---
title: 이벤트
description: 13가지 ChartEvent 변형(12가지 상태 배치 이벤트와 CustomHotkey), 고정 디스패치 순서, ChartEventListener 및 동적 구독의 기준선 의미.
---

# 이벤트

KLineGP는 13개의 `ChartEvent` 변형으로 호스트 코드에 알립니다. 그중 12개는 공개 상태 변경을 보고하며 고정 순서의 상태 배치를 구성하고, 뷰가 변경을 적용한 뒤 동기적으로 디스패치되므로 콜백은 공개 상태의 일관된 스냅샷을 관찰합니다. 13번째 변형 `CustomHotkey { id: SmolStr }`는 동작 이벤트로 사용자 지정 단축키가 일치할 때 단독으로 디스패치됩니다. 이벤트는 공개 값만 전달하며 엔티티나 가변 참조를 포함하지 않습니다. `ChartEvent`는 `#[non_exhaustive]`이므로 정의 크레이트 밖에서 `match`를 쓸 때 `_` 와일드카드 분기가 필요합니다.

## 이벤트 모델

- `ChartEvent` 페이로드에는 공개 값만 들어 있습니다. 상태 이벤트는 변경된 상태 값을, `CustomHotkey`는 바인딩의 동작 `id`(`klinegp`와 `klinegp-gpui`가 재수출하는 `SmolStr`)를 담으며 `KLineChartView`, 엔티티 핸들, 가변 참조는 절대 담지 않습니다.
- 한 번의 작업이 여러 이벤트를 생성할 수 있습니다(예: Overlay 추가는 목록과 선택 모두를 바꿀 수 있음). 이들은 고정된 순서로 디스패치됩니다.
- 리스너 콜백이 등록되어 있지 않으면 뷰는 스냅샷이나 비교를 수행하지 않으므로 유휴 경로에 오버헤드가 없습니다.
- 상태 배치 이벤트는 실제 변경 뒤에만 발생합니다. 같은 값을 설정하거나 상태를 바꾸지 않는 요청(데스크톱 창 안의 `ToggleFullscreen`, Web이 아닌 빌드의 `RedrawCanvas`)은 이벤트를 만들지 않습니다. `CustomHotkey`는 순수한 동작 알림이므로 사용자 지정 단축키가 일치할 때마다 상태 스냅샷 비교 없이 발생합니다.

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
| `PanesChanged` | `{ panes: Vec<Pane>, maximized: Option<PaneId> }` | 구성된 페인 레이아웃이 실제로 바뀌었을 때. 페인 개수와 순서, 각 페인의 `id`, `kind`, `height_ratio`, 그리고 최대화된 페인을 비교하며 `y_axes` 또는 `indicators`만 바뀌면 발생하지 않습니다. `panes`는 최대화 중에도 전체 구성 레이아웃이고 `maximized`는 임시 최대화 페인을 별도로 보고합니다. `create_indicator_pane` / `create_registered_indicator_pane`, 성공한 `set_pane_height_ratio`, `remove_indicator`(비게 된 지표 페인 자동 제거 포함), `remove_pane`, `set_pane_maximized`에서 발생하며, 구분선 드래그 종료 시 비율이 실제로 바뀐 경우에도 발생합니다. |
| `ViewportAction` | `{ pane: PaneId, kind: ViewportActionKind, viewport: Viewport }` | 확대/축소 또는 스크롤 동작이 가로 뷰포트를 실제로 바꿨을 때. 상태 이벤트 뒤(`VisibleRangeChanged` 뒤)에 동작당 하나의 이벤트로 디스패치됩니다. `ViewportActionKind`는 `{ Zoom, Scroll }`: 휠 확대/축소는 포인터가 닿은 가시 페인의 `Zoom`; 키보드 `Plus`/`Minus`는 `Zoom`, 왼쪽/오른쪽 화살표 / `PageUp` / `PageDown` / `Home` / `End`는 유효 레이아웃의 첫 가시 페인에서 `Scroll`; 왼쪽 드래그 팬은 버튼을 누른 페인의 `Scroll`(포인터가 페인을 넘어가도 동일, 없으면 닿은 페인으로 폴백); 프로그램적 `zoom_at_*`는 `Zoom`, `scroll_*` / `scroll_to_real_time`은 `Scroll`이며 페인은 지정한 페인 또는 유효 레이아웃의 첫 가시 페인입니다. `set_viewport`는 발생하지 않습니다. 무동작, 잘못된 대상, 비활성화된 스위치, 플롯 밖 입력은 발생하지 않습니다. `auto_follow`만 바뀌는 것은 뷰포트 동작이 아닙니다. |
| `CandleBarClicked` | `{ pane: PaneId, data_index: usize, bar: Bar }` | 사용자가 메인 페인 캔들을 왼쪽 클릭했을 때. 메인 가격 페인이 보여야 하고, 누름과 놓음이 같은 메인 캔들 슬롯과 페인에 닿아야 하며, 포인터 이동이 `DRAG_START_THRESHOLD_PX`(3 논리 px) 이하여야 합니다. `data_index`는 `[0, len)` 범위의 반올림된 캔들 슬롯 인덱스(클램프 없음)이며 형성 중인 바를 포함합니다. `bar`는 이벤트 시점의 현재 `Series`에서 읽으며 `Series::get(data_index)`와 일치합니다. 빈 영역, 오른쪽 여백, 가격 축, 다른 페인, 범례 히트, Overlay 히트, 활성 Overlay 도구 또는 세션, 마커 버블, Overlay 도구 모음, 지표 매개변수 대화상자, 그룹화된 메뉴, 스타일 패널과 그 팝업, 재시도 배너, 구분선, 활성 마커, 숨겨진 메인 페인에서는 발생하지 않습니다. 확대/축소 또는 스크롤이 비활성화되어도 클릭 알림은 억제되지 않습니다. |
| `PaneDividerDragged` | `{ divider_index: usize, left: PaneId, right: PaneId }` | 사용자가 페인 구분선 드래그를 마쳤을 때(마우스 놓음, 드래그를 끝내는 마우스 이탈, 포커스 상실). 드래그당 정확히 한 번 발생합니다. `divider_index`는 `resizing_divider()`와 일치하고 `left` / `right`는 드래그 시작 시 인접한 페인 id입니다. 드래그 중에는 `PanesChanged`가 발생하지 않습니다. 종료 시 비율이 실제로 바뀐 경우에만 먼저 `PanesChanged`가 발생하고 이어서 `PaneDividerDragged`가 발생합니다. 이동 없는 놓음은 `PaneDividerDragged`만 발생합니다. 프로그램적 종료나 취소는 발생하지 않습니다. |
| `CustomHotkey` | `{ id: SmolStr }` | `CustomHotkeyBinding`(`with_custom_binding`) 조합 일치(모달 UI나 `with_binding`에 미소비). 단독 디스패치되며 상태 스냅샷 배치 밖. |

## 디스패치 순서와 규칙

- 상태 배치의 고정 순서는 `VisibleRangeChanged` → `CrosshairChanged` → `PriceScaleChanged` → `VisibleBarsChanged` → `OverlaysChanged` → `MarkersChanged` → `IndicatorReplaced` → `IndicatorRemoved` → `PaneDividerDragged` → `SelectionChanged` → `CrosshairClickChanged`입니다(상태 배치 순서는 그대로). 열거형 선언에서 `CustomHotkey`는 `PaneDividerDragged` 바로 뒤 13번째 변형으로 추가되지만 단독으로 디스패치되어 이 스냅샷 배치 순서에 들어가지 않습니다.
- 원래 다섯 이벤트의 상대적 순서는 그대로입니다. 두 마커 이벤트는 `OverlayToolChanged` 뒤에 추가되며 먼저 `MarkersChanged`, 다음 `MarkerInteractionChanged`가 옵니다.
- `RealtimeStatusChanged`는 기존 7가지 이벤트 뒤에 추가되며 `RealtimeStatus`가 실제로 바뀔 때(실패와 채널 종료 포함)에만 발생합니다. 구독에서 드레인된 실시간 업데이트 배치는 도착 순서대로 적용되며 업데이트마다가 아니라 배치 끝에서 한 번만 이벤트를 내보냅니다.
- `PanesChanged`는 `RealtimeStatusChanged` 뒤에 추가됩니다. 전체 레이아웃의 페인 개수와 순서, 각 페인의 id, kind, `height_ratio`, 그리고 최대화된 페인을 비교하며 `y_axes`와 `indicators`만 바뀌는 변화는 무시합니다. 페이로드는 최대화 중에도 전체 구성 레이아웃이고 `maximized`는 별도로 보고됩니다.
`ViewportAction`, `CandleBarClicked`, `PaneDividerDragged`는 스냅샷 배치에서 모든 상태 이벤트 뒤에 오는 동작 이벤트입니다. `CustomHotkey`도 상태 차이가 아닌 동작 알림이며 `with_custom_binding` 단축키가 일치하면(내장/모달 UI와 `with_binding` 검사 후) 즉시 발생합니다.
- 구분선 드래그 중에는 `PanesChanged`를 발생시키지 않습니다. 사용자의 놓음, 드래그를 끝내는 마우스 이탈, 포커스 상실 시 비율이 실제로 바뀐 경우 먼저 `PanesChanged`, 이어서 정확히 한 번의 `PaneDividerDragged`를 발생시킵니다. 이동 없는 놓음은 `PaneDividerDragged`만 발생시킵니다. 프로그램적 종료나 취소는 드래그를 끝내지만 `PaneDividerDragged`를 발생시키지 않습니다.
- `CandleBarClicked`는 임계값과 동일 슬롯 검사를 통과하고 보이는 메인 가격 페인에 닿은 왼쪽 클릭에만 발생합니다. `data_index`는 형성 중인 바를 포함하고 `bar`는 이벤트 시점의 현재 시리즈와 일치합니다. 클릭과 뷰포트 알림을 위한 새 공개 API는 없습니다.
디스패치는 동기적이며 `subscribe_chart_events` 구독과 `ChartEventListener::on_chart_event`(`set_config_view_callback`으로 설치) 모두에 `CustomHotkey`를 포함해 리스너 등록 순서대로 브로드캐스트합니다.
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

## 제한

- `ChartEvent`에는 13개의 변형(상태 배치 이벤트 12가지와 앱 단축키용 `CustomHotkey`)이 있습니다. 더 세밀한 상호작용, 테마 변경, 지표 업데이트를 위한 별도 도메인은 없습니다.
- 우선순위, 조건 필터, 디바운스, 비동기 큐는 지원되지 않습니다. 콜백은 발생 호출 안에서 동기적으로 실행됩니다.
- 와일드카드 구독은 없습니다. 콜백은 모든 이벤트를 받으며 관심 있는 배리언트를 직접 일치시켜야 합니다.
- 이벤트 페이로드는 공개 상태 값만 포함하며 뷰, 씬, 가변 핸들을 노출하지 않습니다.
- 콜백은 뷰를 수정하거나 재진입 업데이트를 동기적으로 유발해서는 안 됩니다. 그런 작업은 이후 프레임으로 예약하세요.

## 관련 링크

- [임베딩](embedding.md) — 뷰를 마운트하고 이벤트 리스너를 연결하며 호스트 상태를 배선합니다.
- [이벤트 마커](markers.md) — 마커 데이터, 인터랙션, 두 마커 이벤트 배리언트.
- [드로잉과 오버레이](overlays.md) — `OverlaysChanged`, `SelectionChanged`, `OverlayToolChanged`를 구동하는 Overlay 작업.
- [View API 빠른 참조](api-view.md) — 그룹별 뷰 참조의 이벤트 구독 메서드.
