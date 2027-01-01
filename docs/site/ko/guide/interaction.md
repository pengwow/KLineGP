---
title: 상호작용과 단축키
description: 포인터, 휠, 키보드 상호작용, 기본 단축키 바인딩, 오버레이 텍스트 편집 우선순위, 대화상자와 도구 모음의 키보드 탐색, 상호작용 우선순위를 설명합니다.
---

# 상호작용과 단축키

이 페이지는 차트가 포커스를 받은 뒤의 응답을 설명합니다: 마우스, 휠, 키보드 입력, 기본 단축키 바인딩, 대화상자, 메뉴, 이벤트 마커가 우선하는 방식, 그리고 호스트가 제공해야 할 것들입니다. 창, 포커스, 포인터 캡처는 호스트가 소유합니다. KLineGP는 전역 단축키를 등록하지 않으며 포커스된 차트의 경계 안에서만 입력을 처리합니다.

## 포인터와 휠

- 왼쪽 버튼은 선택, 배치, 드래그에 사용됩니다. 메인 패널에서는 포인터가 `DRAG_START_THRESHOLD_PX = 3.0` 논리 px 이상 움직인 뒤에야 팬이 시작되므로 클릭이 실수로 드래그가 되지 않습니다.
- 휠 확대는 `WHEEL_ZOOM_SENSITIVITY = 0.002`를 사용하며 확대 계수는 휠 델타에 대해 지수적입니다.
- 포인터 이동은 십자선을 갱신하며 바에 스냅하고 `CrosshairChanged`를 발생시킵니다.
- 범례 항목을 클릭하면 해당 지표 출력의 표시 여부가 전환됩니다. 범례의 매개변수 항목을 클릭하면 매개변수 대화상자가 열립니다.
- 패널 구분선은 누른 위치가 구분선 히트 허용 범위 안에 있을 때 드래그할 수 있습니다. `resizing_divider()`가 활성 구분선 드래그를 보고합니다.
- Overlay 배치, 선택, 객체 전체 드래그, 앵커 핸들 편집, 잠금/숨김 동작은 [드로잉과 오버레이](overlays.md)에서, 마커 호버와 클릭 고정은 [이벤트 마커](markers.md)에서 다룹니다.
- 플랫폼 기본 수정자(macOS에서는 Command, 그 외에는 Control)와 클릭을 조합하면 드래그 없이 Overlay 선택을 토글합니다. 빈 플롯에서 Shift+드래그하면 마퀴를 그리며 놓을 때 표시 중인 객체를 선택합니다. 선택된 잠금 해제 객체 중 하나를 드래그하면 그룹 전체가 함께 이동합니다.
- 텍스트 편집이 호스트 모달 쓰기 되돌림을 기다리는 동안 Escape는 취소하고, 바깥쪽 클릭은 취소하며 입력이 소비되고, 포커스 상실은 호스트 모달이 커밋하거나 취소할 수 있도록 편집 상태를 유지하며, 다른 포인터/휠/키 제스처는 차단됩니다. [드로잉과 오버레이](overlays.md)를 참고하세요.
- 펼쳐진 그룹화 도구 모음 메뉴 바깥을 클릭하면 접힙니다. 스타일 패널, 매개변수 대화상자, 펼쳐진 그룹화 메뉴는 차트 클릭보다 우선합니다.
- 메인 패널 캔들에 대한 왼쪽 클릭이 임계값과 히트 검사를 통과하면 `CandleBarClicked`를 발생시킵니다. 메인 가격 패널이 보여야 하고, 누름과 놓음이 같은 메인 캔들 슬롯과 패널에 닿아야 하며, 포인터 이동이 `DRAG_START_THRESHOLD_PX`(3 논리 px) 이하여야 합니다. 확대/축소 또는 스크롤이 비활성화되어도 클릭 알림은 억제되지 않습니다. 빈 영역, 축, 범례, 활성 Overlay 도구/세션, 마커 버블, Overlay 도구 모음, 매개변수 대화상자, 그룹화 메뉴/스타일 패널 팝업, 재시도 배너, 구분선, 활성 마커, 숨겨진 메인 패널에서는 발생하지 않습니다.
- 휠 확대/축소와 왼쪽 드래그 팬은 뷰포트가 실제로 바뀐 경우 상태 이벤트 뒤(`VisibleRangeChanged` 뒤)에 `ViewportAction`을 발생시킵니다. 휠 확대/축소는 포인터가 닿은 가시 패널의 `Zoom`, 왼쪽 드래그 팬은 버튼을 누른 패널의 `Scroll`(닿은 패널로 폴백)입니다. 키보드 `Plus`/`Minus`는 `Zoom`, 왼쪽/오른쪽 화살표 / `PageUp` / `PageDown` / `Home` / `End`는 유효 레이아웃의 첫 가시 패널에서 `Scroll`를 발생시킵니다. `ViewportActionKind`는 `{ Zoom, Scroll }`입니다. 비활성화된 스위치와 효과 없는 제스처는 `ViewportAction`을 발생시키지 않습니다.
- 패널 구분선을 드래그하는 동안에는 `PanesChanged`를 발생시키지 않습니다. 사용자의 놓음, 드래그를 끝내는 마우스 이탈, 포커스 상실 시 비율이 바뀐 경우에만 먼저 `PanesChanged`를 발생시키고, 이어서 정확히 한 번의 `PaneDividerDragged`를 발생시킵니다(`divider_index`는 `resizing_divider()`와 일치). 이동 없는 놓음은 `PaneDividerDragged`만 발생시킵니다.

## 런타임 확대/축소 및 스크롤 스위치

`ChartConfig.zoom_enabled`와 `ChartConfig.scroll_enabled`는 둘 다 기본값 `true`이며 사용자 제스처와 단축키 동작만 제어합니다:

- `zoom_enabled`: 마우스 휠과 `HotkeyAction::ZoomIn` / `ZoomOut` 동작(사용자 정의 바인딩 포함).
- `scroll_enabled`: 왼쪽 드래그 팬, 키보드 방향키 / `PageUp` / `PageDown` / `Home` / `End` 탐색, `HotkeyAction::Scroll*` 동작(`ScrollToRealTime` 포함).
- 스위치가 꺼져 있으면 해당 입력은 뷰포트나 자동 추적을 변경하지 않고, 활성 Overlay 세션이 없을 때 소비되지 않음으로 반환됩니다. 프로그래밍 방식 `zoom_at_*`, `scroll_*`, `set_viewport`는 항상 작동합니다. 확대/축소 또는 스크롤을 비활성화하면 해당 제스처 동작만 비활성화되며 `CandleBarClicked` 알림은 취소되지 않습니다.
- 매개변수 대화상자, 도구 모음, Overlay 그리기와 드래그, 마커, 구분선 드래그의 우선순위는 그대로입니다.
- 현재 값은 `zoom_enabled()` / `scroll_enabled()`로 읽고 `set_zoom_enabled(enabled)` / `set_scroll_enabled(enabled)`로 변경합니다. setter는 구성만 기록하며, 다시 그리거나 씬 캐시를 무효화하지 않고 십자선, 선택, 활성 도구를 지우지 않습니다. 같은 값이면 `false`를 반환합니다.

## 키보드 단축키

단축키는 정규화된 키와 고정된 동작 집합을 사용합니다. 키 열거형은 이름 있는 키와 인쇄 가능 문자를 분리해 물리 키 이름이 설정에 들어가지 않습니다.

### 단축키 키

| `HotkeyKey` 배리언트 | 정규화 키 |
|---|---|
| `Character(char)` | 인쇄 가능한 ASCII 문자 하나. 영문자는 소문자로 변환됩니다. |
| `ArrowLeft` | 왼쪽 화살표. |
| `ArrowRight` | 오른쪽 화살표. |
| `ArrowUp` | 위쪽 화살표. |
| `ArrowDown` | 아래쪽 화살표. |
| `Home` | Home. |
| `End` | End. |
| `PageUp` | PageUp. |
| `PageDown` | PageDown. |
| `Plus` | `+` 또는 `=`. |
| `Minus` | `-` 또는 `_`. |
| `Escape` | Escape. |
| `Delete` | Delete. |
| `Backspace` | Backspace. |
| `Enter` | Enter 또는 Return. |
| `Tab` | Tab. |
| `Space` | 스페이스 바. |

### 단축키 동작

| `HotkeyAction` 배리언트 | 동작 |
|---|---|
| `ScrollLeft` | 한 단계 왼쪽으로 팬(기본 Left). |
| `ScrollRight` | 한 단계 오른쪽으로 팬(기본 Right). |
| `ScrollPageUp` | 한 페이지 왼쪽으로 팬(기본 PageUp). |
| `ScrollPageDown` | 한 페이지 오른쪽으로 팬(기본 PageDown). |
| `ScrollToStart` | 허용된 가장 왼쪽 위치로 이동(기본 Home). |
| `ScrollToEnd` | 자동 추종 가능한 가장 오른쪽 위치로 이동(기본 End). |
| `ScrollToRealTime` | 최신 위치로 돌아가 자동 추종을 다시 활성화합니다. |
| `ZoomIn` | 플롯 중앙을 중심으로 확대(기본 `+`/`=`). |
| `ZoomOut` | 플롯 중앙을 중심으로 축소(기본 `-`/`_`). |
| `Cancel` | 현재 상호작용을 취소하거나 십자선을 지웁니다(기본 Escape). |
| `DeleteSelectedOverlay` | 레거시 동작: 잠겨 있지 않은 기본 선택 Overlay를 삭제합니다. 기존 호스트 코드를 위해 유지되며 0.7.0에서는 기본 바인딩이 없습니다. |
| `CopySelectedOverlays` | 선택된 모든 Overlay를 뷰 내부 클립보드로 복사합니다(기본 플랫폼 기본 수정자+C). |
| `CutSelectedOverlays` | 선택된 잠금 해제 Overlay를 모두 복사하고 원자적으로 삭제합니다. 잠긴 객체가 섞인 선택은 거부됩니다(기본 플랫폼 기본 수정자+X). |
| `PasteOverlays` | `PasteOffset::Auto` 규칙으로 뷰 내부 클립보드를 붙여넣습니다(기본 플랫폼 기본 수정자+V). |
| `DuplicateSelectedOverlays` | 고정된 시간 오프셋으로 선택을 복제합니다(기본 플랫폼 기본 수정자+D). |
| `SelectAllOverlays` | 표시 중인 모든 Overlay를 선택합니다(기본 플랫폼 기본 수정자+A). |
| `DeleteSelectedOverlays` | 선택된 잠금 해제 Overlay를 모두 하나의 기록 항목으로 삭제합니다(기본 Delete 및 Backspace). |
| `ToggleTheme` | 오버라이드를 유지한 채 다크와 라이트 기본 테마를 전환합니다. |
| `PreviousMarker` | 이전 탐색 가능한 이벤트 마커를 선택합니다(앵커 시간 순, 순환); 기본 `[`. 대상이 있을 때만 키를 소비합니다. |
| `NextMarker` | 다음 탐색 가능한 이벤트 마커를 선택합니다(앵커 시간 순, 순환); 기본 `]`. 대상이 있을 때만 키를 소비합니다. |
| `Suppress` | 동작을 실행하지 않고 키를 삼킵니다. |

### 기본 바인딩

내장 키가 활성화되고 사용자 정의 바인딩이 없으면 차트는 키를 다음과 같이 매핑합니다:

| 키 | 기본 동작 |
|---|---|
| `ArrowLeft` | `ScrollLeft` |
| `ArrowRight` | `ScrollRight` |
| `PageUp` | `ScrollPageUp` |
| `PageDown` | `ScrollPageDown` |
| `Home` | `ScrollToStart` |
| `End` | `ScrollToEnd` |
| `Plus`(`+`/`=`) | `ZoomIn` |
| `Minus`(`-`/`_`) | `ZoomOut` |
| `Escape` | `Cancel`: 상호작용을 취소하고 메뉴와 대화상자를 닫으며 십자선을 지웁니다. |
| 플랫폼 기본 수정자+C / X / V / D / A | `CopySelectedOverlays` / `CutSelectedOverlays` / `PasteOverlays` / `DuplicateSelectedOverlays` / `SelectAllOverlays`. 플랫폼 기본 수정자는 macOS에서는 Command, 그 외에는 Control입니다. |
| `Delete` / `Backspace` | `DeleteSelectedOverlays`: 선택된 잠금 해제 Overlay를 모두 하나의 기록 항목으로 제거하며, 잠긴 선택은 유지합니다. |
| `[` | `PreviousMarker`: 상세 카드가 있는 이전 배치 마커를 선택합니다. |
| `]` | `NextMarker`: 상세 카드가 있는 다음 배치 마커를 선택합니다. |

`ScrollToRealTime`과 `ToggleTheme`에는 기본 바인딩이 없으며 `with_binding`으로 키에 바인딩하세요. 기본 실행 취소/다시 실행 키 바인딩은 없으며 호스트가 뷰의 `undo`/`redo` API를 호출합니다. 플랫폼 편집 기본값과 `[`/`]` 마커 기본값은 `HotkeyBindings::default_bindings()`가 노출하는 별도의 암시적 기본 레이어로 해석됩니다: `default_action_for(key, modifiers)`가 이를 조회하고(`builtin_enabled`가 거짓이면 `None` 반환) 명시적 `bindings()` 목록은 비어 있습니다. 해석 순서는 명시적 `with_binding` → 애플리케이션 `with_custom_binding` → `builtin_enabled`가 true인 동안의 기본 레이어(플랫폼 편집 키와 `[`/`]` 마커 탐색) → `builtin_enabled`가 true일 때 내장 코어 탐색입니다. `HotkeyBindings::with_builtin_enabled(false)`는 암시적 기본값도 비활성화하지만(반환된 바인딩을 `set_hotkeys`로 적용하거나 `ChartConfig.hotkeys`로 전달하세요), `[` 또는 `]`에 대한 명시적 `with_binding`은 먼저 검사되므로 여전히 동작합니다.
- 키보드 팬은 단계마다 플롯 너비의 `KEYBOARD_PAN_FRACTION = 0.1`만큼 이동하고, 키보드 확대는 `KEYBOARD_ZOOM_FACTOR = 1.2`를 곱하거나 나눕니다. 둘 다 코어 상태 머신 상수입니다.

### 사용자 정의 바인딩과 런타임 교체

- 바인딩은 `HotkeyKey`, `Modifiers` 값, `HotkeyAction`을 묶은 것이며 `HotkeyBinding::new(key, modifiers, action)`으로 생성합니다. 매칭에는 다섯 수정자 플래그(`control`, `alt`, `shift`, `platform`, `function`)가 모두 정확히 일치해야 합니다.
`HotkeyBindings::new()`는 기본 구성을 만듭니다. `with_binding`(내장 동작 재정의 바인딩)은 `key + modifiers`를 내장 `HotkeyAction`에 매핑하고, `custom_bindings()`는 `with_custom_binding`으로 추가한 앱 사용자 지정 동작 바인딩을 반환하며, `custom_action_for(key, modifiers)`는 마지막으로 일치한 커스텀 `id`를 반환합니다(last-wins: 같은 `key + modifiers`는 나중에 추가한 것이 우선).
- `ChartConfig.hotkeys`는 초기 바인딩을 설정합니다. `hotkeys()`는 현재 값을 읽고 `set_hotkeys(hotkeys) -> bool`은 런타임에 교체하며 같은 값이면 `false`를 반환합니다.
차트에서 키 이벤트를 처리할 때 해석 순서는 차트 포커스 확인 → 모달 파라미터 대화상자 키보드 편집 / 스타일 편집기 hex 입력 / 그룹형 도구 모음 메뉴 키보드 탐색 / 마커 상세 Escape(마커가 활성일 때) → 명시적 `with_binding` 재정의(`action_for` → `execute_hotkey_action`) → `with_custom_binding` 사용자 지정 동작 바인딩(last-wins) → `default_action_for`로 조회한 기본 바인딩(플랫폼 편집 키, `[`/`]` 마커 탐색; `builtin_enabled`가 true일 때만) → `builtin_enabled` 내장 방향키·확대/축소·Escape 탐색 순입니다. `HotkeyBindings::with_builtin_enabled(false)`는 기본 레이어와 내장 코어 탐색을 끄며(`builtin_enabled`가 스위치를 읽음) 명시적 재정의나 사용자 지정 바인딩은 비활성화하지 않습니다. 이들은 그 스위치보다 먼저 검사됩니다. 바인딩은 `set_hotkeys` 또는 `ChartConfig.hotkeys`를 통해 적용하세요.

```rust
use klinegp_core::Modifiers;
use klinegp_gpui::{HotkeyAction, ChartConfig, HotkeyBindings, HotkeyKey};

// All five Modifiers flags must match exactly; this binding presses only Shift.
let shift = Modifiers {
    shift: true,
    ..Modifiers::default()
};

let hotkeys = HotkeyBindings::new()
    .with_binding(HotkeyKey::Character('l'), shift, HotkeyAction::ScrollLeft)
    .with_binding(HotkeyKey::Character('t'), Modifiers::default(), HotkeyAction::ToggleTheme)
    .with_builtin_enabled(true);

let config = ChartConfig {
    hotkeys: hotkeys.clone(),
    ..ChartConfig::default()
};

// Replace at runtime: returns false when the value is equal.
let changed = view.set_hotkeys(config.hotkeys.clone());
```

### 애플리케이션 사용자 지정 단축키

- `CustomHotkeyBinding { pub id: SmolStr, pub key: HotkeyKey, pub modifiers: Modifiers }`(`Clone, Debug, PartialEq, Eq` 파생). `CustomHotkeyBinding::new(id: impl Into<SmolStr>, key: HotkeyKey, modifiers: Modifiers) -> Result<CustomHotkeyBinding, HotkeyBindingError>`는 공백이 아니고 최대 128바이트인 UTF-8 id를 요구합니다(`id`는 최대 128 UTF-8 바이트의 애플리케이션 동작 id 문자열을 저장). 검증은 `HotkeyBindingError`(`thiserror` 오류 열거형: 빈 id 또는 공백뿐인 id에는 `EmptyId`, 128바이트 초과에는 `IdTooLong`)를 반환합니다.
- `HotkeyBindings::with_custom_binding(binding) -> Self`는 바인딩을 추가하고(빌더 스타일), `custom_bindings() -> &[CustomHotkeyBinding]`은 삽입 순서대로 나열하며, `custom_action_for(key, modifiers) -> Option<&SmolStr>`는 일치하는 id를 반환합니다. 추가 대신 교체하려면 새 `HotkeyBindings`를 만들거나 `custom_bindings()`에서 다시 구성하세요. `with_binding(key, modifiers, action)`(내장 `HotkeyAction` 재정의)과 `with_custom_binding(binding)`(이벤트로 내보내는 애플리케이션 동작 id 바인딩)을 혼동하지 마세요.
- 사용자 지정 바인딩은 `with_builtin_enabled(false)`로 내장 탐색을 비활성화해도 계속 작동합니다. 내장 스위치보다 먼저 실행되기 때문입니다. 일치한 사용자 지정 바인딩은 호스트가 이벤트 리스너를 등록하지 않았더라도 항상 키를 소비(`stop_propagation`)하며, 절대 패닉하지 않고 뷰포트를 이동하지 않습니다. 일치 시 단독 `ChartEvent::CustomHotkey { id: SmolStr }` 변형을 `subscribe_chart_events` 콜백과 `ChartEventListener` 구현체에 디스패치하며, 차트 상태 스냅샷을 바꾸거나 상태 비교 배치에 참여하지 않습니다. `klinegp`와 `klinegp-gpui` 모두 `SmolStr`, `CustomHotkeyBinding`, `HotkeyBindingError`를 다시 내보냅니다.

```rust
use klinegp::{ChartEvent, CustomHotkeyBinding, HotkeyKey, SmolStr};
use klinegp_core::Modifiers;

let binding = CustomHotkeyBinding::new(
    "order.cancel_all",
    HotkeyKey::Character('k'),
    Modifiers { control: true, ..Modifiers::default() },
).expect("1..=128 byte non-blank id");
let action_id: &SmolStr = &binding.id;

let hotkeys = view.hotkeys().clone()
    .with_custom_binding(binding)
    .with_builtin_enabled(false); // custom bindings still fire
view.set_hotkeys(hotkeys); // returns false if equal to current

let subscription = view.subscribe_chart_events(|event| {
    if let ChartEvent::CustomHotkey { id } = event {
        println!("custom hotkey action: {id}");
    }
});
// Later: view.unsubscribe_chart_events(subscription);
let _ = action_id;
```

### 마커 키보드 탐색

- `HotkeyAction::PreviousMarker`(기본 `[`)와 `HotkeyAction::NextMarker`(기본 `]`)는 가장 최근 씬 레이아웃에 배치되었**고** `MarkerDetail`을 가진 마커를 순회합니다. 모든 배치 모양(`Bubble`, `Dot`, `Flag`)과 모든 패널이 참여하며, 배치되지 않았거나 건너뛰어졌거나 화면 밖이거나 세부가 없는 마커는 후보가 아닙니다.
- 후보는 앵커 시간(`time_ms`) 오름차순으로 정렬되며 동률은 호스트 목록 순서를 유지합니다. 패널 순서, 모양, 레이아웃 순서는 탐색 순서에 영향을 주지 않습니다. 탐색은 양 끝에서 순환하며 후보가 하나뿐이면 두 방향 모두 그 후보를 선택합니다.
- `active_marker`가 후보 집합에 속해 있으면 Next는 다음 항목을, Previous는 이전 항목을 선택합니다. 활성 마커가 없거나 활성 id가 오래되었거나 집합에 없으면 Next는 첫 항목, Previous는 마지막 항목을 선택합니다.
- 선택은 `active_marker = Some(id)`를 설정하고 `hovered_marker`를 지우며 UI 리비전을 증가시키고(씬 캐시 키가 바뀌므로 다음 prepaint가 재빌드됨) 다시 그리기를 요청한 뒤 기존 마커 이벤트 경로를 통해 정확히 한 번 `MarkerInteractionChanged`를 발생시킵니다. Overlay 기록을 쓰거나 뷰포트, Overlay, 활성 도구, 테마, 마커 목록을 변경하지 않습니다.
- 씬이 없거나 배치된 후보가 없거나 세부를 가진 마커가 없으면 동작은 `false`를 반환하고 키는 소비되지 않으므로 일반 처리가 계속됩니다. 매개변수 대화상자와 스타일 패널의 hex 입력은 단축키보다 먼저 키보드 입력을 소비하므로 활성인 동안에는 `[`/`]`이 탐색하지 않습니다. 그룹형 도구 모음 메뉴가 펼쳐진 경우에도 `[`/`]`은 계속 탐색(마커 선택)하지만 고정 카드는 숨겨진 채로 유지됩니다(매개변수 대화상자, 그룹 메뉴 또는 스타일 패널이 열려 있는 동안 `marker_cards_allowed`는 거짓). 고정 카드는 기존 `marker_cards_allowed`와 입력 양보 규칙을 따르며, 카드가 숨겨져 있어도 활성 마커는 선택된 상태로 남습니다.
- 기본 `[`/`]` 바인딩은 암시적 기본 바인딩 레이어에 있습니다: `default_action_for`는 `builtin_enabled`가 true일 때 이를 반환하고, `HotkeyBindings::with_builtin_enabled(false)`는 이를 끄며(`set_hotkeys` 또는 `ChartConfig.hotkeys`로 적용), 같은 키에 대한 명시적 `with_binding`(예: `]`을 `PreviousMarker`로 재매핑)은 기본값을 덮어쓰고 내장 기본값이 비활성일 때도 동작합니다. 프로그래밍 방식의 마커 열기/선택 API는 없으며 `HotkeyBindings::with_binding`으로 키를 구성하거나 GPUI 키 이벤트를 보내야 합니다. TUI 호스트는 이 탐색을 구현하지 않습니다([터미널 TUI](terminal.md) 참조).

## 대화상자, 메뉴와 그룹형 도구 모음 키보드

- 파라미터 대화상자 편집은 단축키보다 우선합니다. 대화상자가 열려 있으면 입력을 받아들이며, 사용자 지정 지표의 빈 필드에서 앞의 빼기 기호도 포함하고, 확인, 취소, 오류 표시를 지원합니다.
- 그룹형 도구 모음 메뉴가 펼쳐져 있고 차트 래퍼에 포커스가 있으면 수정자 없는 방향키, `Home`/`End`, `Tab`/`Shift+Tab`이 포커스를 차트 래퍼 밖으로 옮기지 않고 메뉴 안의 대기 중 강조를 순환합니다. `Enter`/`Space`는 강조된 도구를 확정하고, `Escape`는 메뉴를 접으며, 강조가 없을 때 `Enter`/`Space`는 아무것도 확정하지 않습니다.
- 그룹 버튼이나 메뉴 항목을 마우스로 클릭하면 포커스가 차트 래퍼로 돌아가 키보드 조작을 즉시 계속할 수 있습니다.
- 메뉴가 펼쳐진 동안 다른 그룹 버튼을 호버하면 메뉴가 전환됩니다. 호버로 전환한 뒤 첫 클릭은 일반적인 펼침으로 고정하고 두 번째 클릭은 접습니다. 메뉴가 닫혀 있을 때는 호버해도 펼쳐지지 않습니다.

## 상호작용 우선순위, 포커스와 접근성

- 이벤트 마커 상호작용은 활성 그리기 도구, Overlay 객체 또는 핸들, 활성 그리기/드래그 세션, 구분선 드래그, 파라미터 대화상자, 스타일 패널, 펼쳐진 그룹형 메뉴에 양보합니다.
- 포커스 상실(`FocusLost`)은 구분선 드래그를 끝내고 대화상자/메뉴 상태와 진행 중인 포인터 세션을 지웁니다.
- 포인터 이탈은 십자선과 호버 상태를 지우고 진행 중인 상호작용 임시 상태를 초기화합니다. 고정된 마커 상세는 열려 있으며 왼쪽 버튼을 누른 드래그는 `Leave`를 보내지 않습니다.
- `Tab`으로 차트에 포커스할 수 있습니다. `accessibility_summary() -> SharedString`은 심볼, 주기, 바 수, 오버레이 수, 선택, 활성 도구, 테마의 현지화된 요약을 반환합니다. 키보드 동작 매핑은 차트에 포커스가 있을 때만 적용됩니다.

## 뷰 연결(`ChartLinkGroup`)

`ChartLinkGroup`은 GPUI 전용이며 호스트가 생성하는 공유 핸들로, 멤버 `KLineChartView` 엔티티 간에 **메인 패널**(`PaneId(0)`)의 표시 시간 창과 십자선을 미러링합니다. 의존성이나 전역 상태를 추가하지 않습니다.

- **API:** `ChartLinkGroup::new()`는 빈 그룹을 만들고, `member_count()`는 살아 있는 멤버를 보고하며(해제된 뷰를 지연 정리), `Default`는 빈 그룹을 제공합니다. 핸들은 `Clone`이며 모든 복제본이 하나의 멤버십 테이블을 공유합니다. `!Send`/`!Sync`(`Rc<RefCell<...>>`)이므로 GPUI 메인 스레드에서만 사용해야 합니다. 뷰는 `link_group() -> Option<&ChartLinkGroup>`과 `set_link_group(Option<ChartLinkGroup>, cx) -> bool`을 노출합니다. `klinegp-gpui`가 타입을 정의하고 `klinegp`가 재내보내기합니다.
- **멤버십:** 그룹은 `WeakEntity<KLineChartView>` 멤버만 저장하므로 뷰의 수명을 연장하지 않으며 해제된 멤버는 다음 멤버십 작업이나 동기화에서 지연 제거됩니다. 전역 레지스트리는 없으며 호스트가 그룹을 만들고 복제본을 나눠 줍니다. 같은 공유 그룹을 전달하면 `false`를 반환하고, 다른 그룹을 전달하면 이전 그룹에서 뷰를 등록 해제하고 새 그룹에 등록하며, `None`은 현재 그룹에서 탈퇴합니다. 참여/전환/탈퇴는 수동적입니다. 뷰포트나 십자선 상태를 즉시 복사하지 않고(현재 창이 기준선이 됨), 알리지 않으며 `ChartState`나 씬 캐시를 변경하지 않습니다. 그룹은 어떤 `ChartEvent` 페이로드의 일부도 아니고, 직렬화되지 않으며 작업 영역 스냅샷에 저장되지 않습니다.
- **범위:** 메인 패널의 표시 시간 창과 십자선만 연결됩니다. 다른 패널, Overlay 객체, 마커 목록/호버/활성/상세 카드, 선택, 활성 도구, 히스토리, 테마, 지표, 로케일은 연결되지 않습니다. KLineGP는 TUI용 `ChartLinkGroup`을 구현하지 않습니다.
- **트리거:** 메인 패널의 표시 시간 창이나 십자선에 대한 모든 **로컬** 변경은 로컬 뷰가 상태를 갱신하고 자체 이벤트를 디스패치한 뒤 다른 멤버에게 브로드캐스트됩니다. 여기에는 포인터/휠 제스처, `set_viewport`, 스크롤/확대·축소 API, 데이터 및 실시간 업데이트, 메인 패널 그리기 영역 너비를 바꾸는 창/레이아웃 크기 변경, 패널 최대화/복원, 컴팩트 가격축 전환, 자동 추적 재배치가 포함됩니다. 실제 스냅샷 변경만 브로드캐스트하며, 바뀌지 않은 창/십자선은 그렇지 않습니다. 그룹 밖의 뷰는 영향받지 않습니다.
- **시간 창 매핑:** 소스 메인 패널 그리기 영역의 왼쪽/오른쪽 가장자리를 `x_to_index`로 연속 인덱스에 매핑하고 소스 `Series::float_index_to_time`으로 `[t_left, t_right]`에 매핑합니다(유한하고 `t_right > t_left`, 아니면 라운드를 건너뜀). 대상은 자체 `Series::time_to_float_index`로 이 시간을 `j_left`/`j_right`에 매핑합니다(유한하고 `j_right > j_left`). 그다음 `bar_width = target_plot.width / (j_right - j_left)`와 `right = j_right`를 계산하며 대상 자체의 `right_padding_ratio`를 유지합니다. 변환된 `bar_width`가 유한하지 않거나 `[MIN_BAR_WIDTH, MAX_BAR_WIDTH]` 밖이면 해당 멤버는 완전히 건너뛰어집니다. 값을 억지로 클램프해 왜곡된 뷰를 만들지 않습니다. 그렇지 않으면 대상은 내부 연결 적용 경로(공개 `set_viewport` 브로드캐스트 경로가 아님)를 통해 일반 뷰포트 변경과 같은 `clamp_viewport`/`is_auto_follow` 계산을 적용합니다. 소스의 자동 추적 플래그를 복사하지 않으며, 대상 데이터가 소스 창보다 짧으면 자체 클램프 결과를 그대로 받아들입니다.
- **십자선 매핑:** 소스 십자선의 바 타임스탬프 `ts`는 대상에서 **포함 바**로 찾습니다: `ts_i <= t`를 만족하는 가장 큰 인덱스 `i`(따라서 `t`는 `[ts_i, ts_{i+1})`에 있거나 마지막 바 위치 또는 그 이후). `t`가 대상의 첫 바보다 앞이거나 대상이 비어 있으면 대상 십자선이 지워집니다. 대상 바의 중심은 적용된 뷰포트 아래 대상 메인 그리기 영역 안에 있어야 하며, 그렇지 않으면 오래된 십자선이 남지 않도록 대상 십자선이 지워집니다. y 좌표는 `target_plot.top() + clamp((source_y - source_plot.top()) / source_plot.height, 0, 1) × target_plot.height`이며 유한하지 않은 결과는 대상 십자선을 지웁니다. 소스 십자선이 `None`이면(포인터 이탈, 포커스 상실, Escape, 수동 지우기) 모든 멤버의 십자선이 지워집니다. 변경된 대상 상태만 적용됩니다.
- **적용과 이벤트:** 피어는 내부 연결 진입점을 통해 변경된 상태만 적용하고 일반 `cx.notify()` + `ChartState` 경로를 따르며, 변경된 종류마다 자신의 기존 `VisibleRangeChanged`/`CrosshairChanged` 이벤트를 한 번씩 발생시킵니다(둘 다 변경하는 라운드는 하나의 상태 배치로 병합되며 `VisibleRangeChanged`가 `CrosshairChanged`보다 먼저 옵니다). 연결 적용은 `ViewportAction`을 결코 발생시키지 않고 소스로 다시 브로드캐스트하지 않으며, 소스의 자체 이벤트는 피어가 갱신되기 전에 한 번 디스패치됩니다. `ChartEvent` 변형은 변경되지 않았습니다(여전히 16개). 리스너 콜백은 동기 브로드캐스트로 남아 있으므로 피어 이벤트가 소스 작업 중에 디스패치될 수 있으며 콜백은 같은 뷰를 동기적으로 수정해서는 안 됩니다(기존 규칙).
- **피드백 루프 없음:** 그룹은 라운드 동안 유지되는 `syncing` 가드(RAII, unwind에서도 재설정)를 가집니다. 활성인 동안 동기화 중인 멤버의 브로드캐스트 요청은 무시됩니다. 피어를 갱신하기 전에 그룹은 약한 멤버를 스냅샷하고 내부 대여를 해제하므로 멤버십을 조회하는 피어 경로가 `RefCell`에 재진입할 수 없습니다. 각 멤버는 라운드당 최대 한 번 적용됩니다.
- **실패와 연결:** 잘못된 대상, 라운드 중 해제된 뷰, 유효 메인 패널 그리기 영역 부재, 빈 대상 `Series`, 시간/인덱스 변환 실패는 오류 없이 해당 멤버를 건너뛰며 다른 멤버를 중단시키지 않습니다. 뷰포트 변환이 실패하면 멤버는 그 라운드 전체에서 건너뛰어지며, 그 라운드에서 오래된 십자선을 지우지 않는 것도 포함합니다. 유효한 메인 패널 그리기 영역이 없는 소스는 브로드캐스트하지 않습니다. 그룹 연결은 수동적이므로 참여가 기존 뷰포트나 십자선을 복사하지 않습니다.

## 터치와 좁은 화면

- 960 px 미만 또는 거친 포인터에서는 문서 홈페이지 터미널과 내장 미리보기가 터치 레이아웃으로 전환되고 호스트 컨트롤(재생/일시 정지, 테마, 기간, 속도, 재설정)이 내장 iframe을 구동합니다. 전체 Demo 자체에는 터치 레이아웃이 없습니다.
- iframe은 고정된 1280×596 논리 뷰포트를 유지하고 비례적으로 스케일하므로 터치가 프레임 안의 차트를 직접 조작하지 않습니다.
- 직접 차트 조작에는 전체 Demo가 필요합니다. [웹 데모](web-demo.md)를 참고하세요.

## 제한

- `with_binding`은 키를 미리 정의된 `HotkeyAction` 변형에만 매핑합니다. `with_custom_binding`은 차트 내 콜백을 실행하거나 차트 상태를 변경하지 않고 호스트 리스너에 `ChartEvent::CustomHotkey`를 발생시키며 호스트가 동작을 수행합니다. 임의의 키 시퀀스나 OS 전역 단축키 등록은 여전히 없습니다.
- 마커 키보드 탐색은 배치되었고 세부를 가진 마커 중에서만 활성 마커를 선택합니다. 프로그래밍 방식 열기 API, Tab 포커스, 마커별 접근성 의미는 없습니다.
- `ChartLinkGroup`은 한 프로세스 내 GPUI 뷰의 메인 패널 시간 창과 십자선만 연결합니다. 다른 패널, Overlay, 마커, 선택, 도구, 테마, 지표, 히스토리는 동기화하지 않으며 창 간/프로세스 간 지원, 전역 레지스트리는 없고 TUI는 구현하지 않습니다. 연결은 수동적이며 변환 실패는 왜곡된 상태로 클램프하지 않고 멤버를 건너뜁니다.
- 수정자는 정확히 일치해야 하며 부분 일치나 접두사 일치는 없습니다.
- 그룹화 도구 모음에는 사용자 정의 그룹, 재정렬, 검색이 없습니다.
- 각 컨트롤을 하나씩 순회하는 프로그래밍 방식의 키보드 포커스 트랩은 없습니다.
- 터치와 좁은 화면 상호작용은 미리보기 호스트만 제공하며 차트 뷰 자체는 제공하지 않습니다.
- 기본 편집 바인딩은 `bindings()`에 반환되지 않으며 명시적 바인딩이나 사용자 지정 바인딩을 재정의하지 않습니다. 이전 `DeleteSelectedOverlay` 동작에는 0.7.0에서 기본 키가 없습니다.
- 내장 인라인 텍스트 편집기나 IME 입력 경로는 없습니다. 텍스트 편집은 호스트 모달 요청/쓰기 되돌림 API(`begin_overlay_text_edit` / `commit_overlay_text_edit` / `cancel_overlay_text_edit`)를 통해 제공됩니다.

## 관련 링크

- [설정과 레이아웃](api-config.md) — `ChartConfig.hotkeys`와 다른 뷰 설정 필드.
- [드로잉과 오버레이](overlays.md) — 그리기, 선택, 드래그, 도구 모음 컨트롤.
- [이벤트 마커](markers.md) — 마커 호버, 고정, Escape로 해제.
- [웹 데모](web-demo.md) — 내장 미리보기의 터치 레이아웃과 호스트 컨트롤.
- [이벤트](events.md) — `CrosshairChanged`와 기타 차트 이벤트.
