---
title: 이벤트
description: 16가지 ChartEvent 변형(상태 배치 10가지, 제스처/동작 이벤트, CustomHotkey, 호스트 모달 텍스트 편집 이벤트 2가지), 고정 디스패치 순서, ChartEventListener 및 동적 구독의 기준선 의미.
---

# 이벤트

KLineGP는 16개의 `ChartEvent` 변형으로 호스트 코드에 알립니다. 10개 변형은 공개 상태 변경을 보고하며 고정 순서의 상태 배치를 구성하고, 뷰가 변경을 적용한 뒤 동기적으로 디스패치되므로 콜백은 일관된 스냅샷을 관찰합니다. `ViewportAction`, `CandleBarClicked`, `PaneDividerDragged`는 상태 이벤트 뒤에 추가되는 제스처/동작 이벤트입니다. `CustomHotkey`는 사용자 지정 단축키 바인딩이 일치할 때 단독으로 디스패치됩니다. `OverlayTextEditRequested`와 `OverlayTextEditClosed`는 호스트 모달 텍스트 편집 루프를 닫습니다. 이벤트는 공개 값만 전달하며 엔티티나 가변 참조를 포함하지 않습니다. `ChartEvent`는 `#[non_exhaustive]`이므로 정의 크레이트 밖에서 `match`를 쓸 때 `_` 폴백 암이 필요합니다.

## 이벤트 모델

- `ChartEvent` 페이로드에는 공개 값만 들어 있습니다. 상태 이벤트는 변경된 상태 값을, `CustomHotkey`는 바인딩의 동작 `id`(`klinegp`와 `klinegp-gpui`가 다시 내보내는 `SmolStr`)를 담으며 `KLineChartView`, 엔티티 핸들, 가변 참조는 절대 담지 않습니다.
- 한 번의 작업이 여러 이벤트를 생성할 수 있습니다(예: Overlay 추가는 목록과 선택 모두를 바꿀 수 있음). 이들은 고정된 순서로 디스패치됩니다.
- 리스너 콜백이 등록되어 있지 않으면 뷰는 스냅샷이나 비교를 수행하지 않으므로 유휴 경로에 오버헤드가 없습니다.
- 상태 배치 이벤트는 실제 변경 뒤에만 발생합니다. 같은 값을 설정하거나 상태를 바꾸지 않는 요청은 이벤트를 만들지 않습니다. 동작 이벤트(`CustomHotkey`, `OverlayTextEditRequested`, `OverlayTextEditClosed`)는 알림이며 상태 스냅샷을 비교하지 않고 트리거 작업에서 발생합니다.

## 이벤트

| 배리언트 | 페이로드 | 발생 시점 |
|---|---|---|
| `VisibleRangeChanged` | `{ viewport: Viewport, auto_follow: bool, range: Option<Range<usize>>, bar_count: usize }` | 뷰포트, 자동 추종 플래그, 메인 가시 범위 또는 시리즈 길이가 바뀌었을 때. `range`는 오버스캔을 포함한 `PaneId(0)`의 가시 범위이며 레이아웃 전에는 `None`입니다. `bar_count`는 형성 중인 바를 포함합니다. |
| `CrosshairChanged` | `{ crosshair: Option<CrosshairState> }` | 스냅된 십자선 상태가 바뀌었을 때. `None`으로 지워졌을 때도 포함합니다. |
| `OverlaysChanged` | `{ overlays: Vec<Overlay> }` | Overlay 목록, 앵커, 스타일, 텍스트, 잠금 또는 표시 여부가 바뀌었을 때. 페이로드는 숨겨졌거나 잠긴 것까지 포함한 모든 Overlay의 복사본이며 그리기 순서입니다. 선택만 바뀌거나 활성 도구만 바뀌면 발생하지 않습니다. |
| `SelectionChanged` | `{ selected_overlay: Option<OverlayId>, selected_overlays: Vec<OverlayId> }` | 기본 또는 다중 선택이 바뀌었을 때. 선택 해제도 포함합니다. `selected_overlays`는 그리기 순서대로 정렬되고 `selected_overlay`는 기본 id입니다. |
| `OverlayToolChanged` | `{ tool: Option<OverlayKind> }` | 활성 그리기 도구가 바뀌었을 때. 선택 모드(`None`)로 돌아갈 때도 포함합니다. |
| `MarkersChanged` | `{ markers: Vec<ChartMarker> }` | `replace_markers` 또는 `clear_markers`를 통해 마커 목록이 실제로 바뀌었을 때. 페이로드는 호스트 순서의 모든 마커 복사본입니다. |
| `MarkerInteractionChanged` | `{ hovered_marker: Option<MarkerId>, active_marker: Option<MarkerId> }` | 호버 미리보기 또는 고정 세부 상태가 바뀌었을 때. 지워졌을 때와 `PreviousMarker`/`NextMarker` 키보드 탐색이 활성 마커를 선택할 때도 포함합니다. |
| `RealtimeStatusChanged` | `{ status: RealtimeStatus }` | 실시간 구독 상태가 실제로 바뀌었을 때: 시작 또는 중지, 구독 성공 또는 실패, 채널 종료, 또는 로드·전환·데이터 교체로 인한 자동 정리. 실제 상태 변화마다 한 번만 발생합니다. |
| `PanesChanged` | `{ panes: Vec<Pane>, maximized: Option<PaneId> }` | 구성된 패널 레이아웃이 실제로 바뀌었을 때. 패널 개수와 순서, 각 패널의 `id`, `kind`, `height_ratio`, 그리고 최대화된 패널을 비교하며 `y_axes` 또는 `indicators`만 바뀌면 발생하지 않습니다. `panes`는 최대화 중에도 전체 구성 레이아웃이고 `maximized`는 임시 최대화 패널을 별도로 보고합니다. |
| `HistoryChanged` | `{ can_undo: bool, can_redo: bool, undo_depth: usize, redo_depth: usize }` | 편집, 실행 취소, 다시 실행, 지우기 또는 워크스페이스 복원 후 Overlay 편집 기록 사용 가능 여부나 스택 깊이가 바뀌었을 때. 기능 비트는 비어 있지 않은 스택만 보고하며 파라미터 대화상자, 텍스트 편집, 포인터 제스처 같은 일시적 게이트를 포함하지 않습니다. |
| `ViewportAction` | `{ pane: PaneId, kind: ViewportActionKind, viewport: Viewport }` | 확대/축소 또는 스크롤 동작이 가로 뷰포트를 실제로 바꿨을 때. 상태 이벤트 뒤(`VisibleRangeChanged` 뒤)에 동작당 하나의 이벤트로 디스패치됩니다. `ViewportActionKind`는 `{ Zoom, Scroll }`입니다. |
| `CandleBarClicked` | `{ pane: PaneId, data_index: usize, bar: Bar }` | 사용자가 메인 패널 캔들을 왼쪽 클릭했을 때: 누름과 놓음이 `DRAG_START_THRESHOLD_PX`(3 논리 px) 이내에 같은 메인 패널 캔들 슬롯과 패널에 닿아야 합니다. `data_index`는 형성 중인 바를 포함하고 `bar`는 이벤트 시점의 현재 `Series`와 일치합니다. 빈 영역, 축, 다른 패널, 범례/Overlay/마커/도구 모음/대화상자/팝업 히트, 구분선, 활성 Overlay 도구 또는 세션에서는 발생하지 않습니다. |
| `PaneDividerDragged` | `{ divider_index: usize, left: PaneId, right: PaneId }` | 사용자가 패널 구분선 드래그를 마쳤을 때(마우스 놓음, 드래그를 끝내는 마우스 이탈, 포커스 상실). 드래그당 정확히 한 번 발생합니다. `divider_index`는 `resizing_divider()`와 일치하고 `left` / `right`는 드래그 시작 시 인접한 패널 id입니다. 드래그 중에는 `PanesChanged`가 발생하지 않습니다. 종료 시 비율이 실제로 바뀐 경우에만 먼저 `PanesChanged`가 발생하고 이어서 `PaneDividerDragged`가 발생합니다. |
| `CustomHotkey` | `{ id: SmolStr }` | `CustomHotkeyBinding`(`with_custom_binding`) 조합 일치(모달/`with_binding` 소비 밖). 단독으로 디스패치되며 상태 스냅샷 배치의 일부가 아닙니다. |
| `OverlayTextEditRequested` | `{ overlay: OverlayId, current_text: String }` | 호스트 모달 텍스트 편집 복구 경로가 기존의 표시 중이고 잠금 해제된 텍스트 Overlay의 편집에 들어갔을 때(`begin_overlay_text_edit` 또는 더블클릭). 뷰는 호스트가 `commit_overlay_text_edit` 또는 `cancel_overlay_text_edit`를 호출할 때까지 기다리며 인라인 편집기를 만들지 않습니다. |
| `OverlayTextEditClosed` | `{ overlay: OverlayId, committed: bool }` | 텍스트 편집 세션이 끝났을 때. `committed: true`는 텍스트를 바꾼 성공적인 커밋 뒤에만 해당합니다. 취소, 변경 없는 커밋, Escape, 바깥쪽 클릭, 객체 삭제/숨김/잠금, 워크스페이스 복원은 `committed: false`를 발생시킵니다. 같은 작업의 상태 이벤트 뒤에 세션당 정확히 한 번 발생합니다. |

## 디스패치 순서와 규칙

- 상태 배치의 고정 순서는 `VisibleRangeChanged` → `CrosshairChanged` → `OverlaysChanged` → `SelectionChanged` → `OverlayToolChanged` → `MarkersChanged` → `MarkerInteractionChanged` → `RealtimeStatusChanged` → `PanesChanged` → `HistoryChanged`입니다.
- `ViewportAction`, `CandleBarClicked`, `PaneDividerDragged`, `OverlayTextEditRequested`, `OverlayTextEditClosed`는 같은 작업의 상태 이벤트 뒤에 추가되는 동작 이벤트입니다(커밋의 경우 `HistoryChanged`와 `OverlaysChanged`, 그 다음 `OverlayTextEditClosed { committed: true }`). `CustomHotkey`는 `with_custom_binding` 단축키가 일치할 때 단독으로 발생합니다.
- 구분선 드래그 중에는 `PanesChanged`를 발생시키지 않습니다. 사용자의 놓음, 드래그를 끝내는 마우스 이탈, 포커스 상실 시 비율이 실제로 바뀐 경우 먼저 `PanesChanged`를 발생시키고 이어서 정확히 한 번의 `PaneDividerDragged`를 발생시킵니다. 이동 없는 놓음은 `PaneDividerDragged`만 발생시킵니다. 프로그램 방식 종료나 취소는 `PaneDividerDragged` 없이 드래그를 끝냅니다.
- 텍스트 편집이 호스트를 기다리는 동안 Escape/바깥쪽 클릭은 취소하고 `OverlayTextEditClosed { committed: false }`를 한 번 발생시킵니다. 포커스 상실은 호스트 모달이 커밋하거나 취소할 수 있도록 편집 상태를 유지하며, 다른 제스처는 차단됩니다. 객체 삭제, 숨김, 잠금은 해당 `OverlaysChanged`/`SelectionChanged`와 같은 배치에서 편집을 취소합니다. 성공한 워크스페이스 복원은 편집 기록을 지우고 해당하는 경우 `HistoryChanged`, `OverlaysChanged`/`SelectionChanged`를 발생시킨 뒤 대기 중인 편집이 있으면 `OverlayTextEditClosed { committed: false }`를 발생시킵니다. 실패한 복원은 아무것도 바꾸지 않고 아무것도 발생시키지 않습니다.
- 디스패치는 동기적이며 `CustomHotkey`를 포함해 `subscribe_chart_events` 구독과 `ChartEventListener` 핸들러 모두에 리스너 등록 순서대로 브로드캐스트합니다.
- 콜백은 빨리 반환해야 하며 현재 뷰를 동기적으로 수정하거나 같은 엔티티의 재진입 업데이트를 유발해서는 안 됩니다.
- 이벤트 스냅샷은 마커 리비전과 호버/활성 마커 id만 저장하므로 `replace_markers`를 한 번도 호출하지 않은 호스트는 마커 이벤트를 받지 않습니다.

## 마커, 키보드 탐색, 연결된 뷰

- 0.8.0은 같은 16개의 `ChartEvent` 변형을 유지합니다. `MarkersChanged`는 전체 `ChartMarker` 값을 담으므로 페이로드에 새 `pane` 필드와 `style` `{ color, shape }`가 포함됩니다. 새 마커 이벤트 종류는 없습니다.
- 키보드 마커 탐색(`HotkeyAction::PreviousMarker` / `NextMarker`, 기본 `[`/`]`)은 활성 마커를 선택하고 호버를 지우며 일반 상태 배치 경로를 통해 정확히 한 번 `MarkerInteractionChanged`를 발생시킵니다. `MarkersChanged`, `SelectionChanged`, `ViewportAction`, `HistoryChanged`는 결코 발생시키지 않습니다. 탐색 대상이 없으면 키는 소비되지 않고 아무것도 발생하지 않습니다. `MarkerDetail`이 없는 마커는 결코 탐색 대상이 아닙니다.
- `ChartLinkGroup`은 이벤트 변형을 추가하지 않습니다. 로컬 뷰포트 또는 십자선 변경 뒤 소스 뷰는 자체 상태 업데이트를 마치고 먼저 자신의 이벤트를 발생시킵니다. 그런 다음 그룹의 피어가 일반 내부 경로를 통해 연결된 상태를 적용하고 각자 로컬 변경과 똑같이 기존 `VisibleRangeChanged` / `CrosshairChanged` 이벤트를 발생시킵니다(한 연결 라운드의 뷰포트와 십자선 변경은 하나의 상태 배치로 병합되며 `VisibleRangeChanged`가 `CrosshairChanged`보다 먼저 옵니다). 연결 적용은 `ViewportAction`을 결코 발생시키지 않고 소스로 다시 브로드캐스트하지 않으며 피드백 루프를 일으키지 않습니다.
- 연결된 상태는 이벤트 페이로드에 담기지 않습니다. `ChartLinkGroup`은 호스트 측 핸들입니다(직렬화되지 않고, `workspace_store`에 없으며, `ChartEvent`의 일부가 아님). 피어의 이벤트는 소스 작업 중에 동기적으로 디스패치되므로 기존 규칙이 적용됩니다. 콜백은 뷰를 동기적으로 수정하거나 같은 엔티티의 재진입 업데이트를 유발해서는 안 됩니다.
- TUI에는 `HotkeyAction` 마커 탐색도 `ChartLinkGroup`도 없습니다. 어느 메커니즘도 터미널 렌더러의 이벤트 집합을 바꾸지 않습니다.

## 리스너와 구독

`ChartEventListener`는 복제 가능한 콜백 테이블입니다. 복제본은 같은 테이블을 공유하므로 복제본에서 핸들러를 추가하거나 제거하면 뷰에 설치된 복사본에도 영향을 줍니다. 예외는 `with_handler`입니다. 이는 해당 핸들러만 포함하는 새 리스너를 만들고 원래 리스너와 복제본을 수정하지 않습니다.

| 메서드 | 동작 |
|---|---|
| `ChartEventListener::new()` | 이벤트를 받지 않는 빈 리스너를 만듭니다. |
| `with_handler(handler)` | 이 핸들러만 포함하는 새 리스너를 반환합니다. 원래 리스너와 복제본은 수정되지 않습니다. |
| `add_handler(handler)` | `Fn(&ChartEvent) + Send + Sync` 콜백 하나를 추가하고 `ChartEventSubscriptionId`를 반환합니다. 같은 콜백을 두 번 등록하면 다른 id가 할당되고 두 번 호출됩니다. |
| `remove_handler(id)` | 콜백 하나를 제거합니다. 알 수 없거나 이미 제거된 id면 `false`를 반환합니다. |
| `clear_handlers()` | 모든 콜백을 제거하고 제거한 개수를 반환합니다. 구독 id는 단조 증가하며 재사용되지 않습니다. |
| `handler_count()` | 현재 등록된 콜백 수. |
| `has_handler()` | 콜백이 하나 이상 등록되어 있는지 여부. |
| `dispatch(&ChartEvent)` | 이벤트 하나를 콜백 스냅샷에 동기적으로 디스패치합니다. 빈 리스너에서는 아무 일도 하지 않습니다. |

뷰는 이 기본 요소들을 이벤트 기준선도 유지하는 구독 API로 감쌉니다:

| 뷰 메서드 | 동작 |
|---|---|
| `event_listener()` | 현재 리스너에 대한 참조를 반환합니다. |
| `set_event_listener(listener)` | 리스너를 설치, 교체 또는 지웁니다. 같은 공유 테이블이나 동등하게 빈 리스너가 이미 설치되어 있으면 `false`를 반환합니다. 새로 설치한 비어 있지 않은 리스너는 현재 상태를 기준선으로 시작합니다. |
| `subscribe_chart_events(handler)` | 뷰의 리스너에 콜백 하나를 추가하고 `ChartEventSubscriptionId`를 반환합니다. 첫 콜백이 그 시점의 기준선을 설치합니다. |
| `unsubscribe_chart_events(id)` | 구독 하나를 제거합니다. 알 수 없는 id면 `false`를 반환합니다. 마지막 콜백을 제거하면 기준선이 폐기됩니다. |
| `clear_chart_event_subscriptions()` | 뷰에서 모든 콜백을 제거하고 제거한 개수를 반환합니다. 기준선이 폐기됩니다. |
| `chart_event_subscription_count()` | 뷰에 현재 등록된 콜백 수. |

- 리스너를 설치하거나 첫 구독을 추가하면 현재 상태를 기준선으로 사용합니다. 과거 변경은 재생되지 않습니다.
- 마지막 콜백을 제거하면 기준선이 폐기됩니다. 다음 구독은 그 시점의 상태에서 시작하며 공백 기간에 일어난 변경을 내보내지 않습니다.
- 동적으로 추가/제거할 때는 `event_listener()`가 반환한 공유 리스너를 변경하는 대신 뷰 구독 API를 선호하세요. 후자는 기준선 재설정을 우회합니다.
- 구독 id는 리스너가 단조 증가로 할당하며 제거 후 재사용되지 않으며 id를 발급한 리스너에 대해서만 의미가 있습니다.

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

## 제한

- `ChartEvent`에는 16개 변형이 있으며 0.8.0에서 변경되지 않았습니다: 상태 배치 이벤트 10가지, 제스처/동작 이벤트 3가지(`ViewportAction`, `CandleBarClicked`, `PaneDividerDragged`), `CustomHotkey`, 그리고 호스트 모달 텍스트 편집 이벤트 2가지입니다. 더 세밀한 상호작용, 테마 변경, 지표 업데이트, 마커 탐색, 연결된 뷰 상태, 연결 그룹 멤버십을 위한 별도 도메인은 없습니다.
- 우선순위, 조건 필터, 디바운스, 비동기 큐는 지원되지 않습니다. 콜백은 발생 호출 안에서 동기적으로 실행됩니다.
- 와일드카드 구독은 없습니다. 콜백은 모든 이벤트를 받으며 관심 있는 배리언트를 직접 일치시켜야 합니다.
- 이벤트 페이로드는 공개 상태 값만 포함하며 뷰, 씬, 가변 핸들을 노출하지 않습니다.
- 콜백은 뷰를 수정하거나 재진입 업데이트를 동기적으로 유발해서는 안 됩니다. 그런 작업은 이후 프레임으로 예약하세요.

## 관련 링크

- [임베딩](embedding.md) — 뷰를 마운트하고 이벤트 리스너를 연결하며 호스트 상태를 배선합니다.
- [이벤트 마커](markers.md) — 마커 데이터, 패널, 모양, 키보드 탐색, 두 마커 이벤트 배리언트.
- [드로잉과 오버레이](overlays.md) — `OverlaysChanged`, `SelectionChanged`, `HistoryChanged`, `OverlayTextEditRequested`, `OverlayTextEditClosed`를 구동하는 Overlay 작업.
- [View API 빠른 참조](api-view.md) — 그룹별 뷰 참조의 이벤트 구독 메서드.
