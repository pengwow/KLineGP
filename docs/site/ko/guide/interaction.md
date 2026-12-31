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

`ScrollToRealTime`과 `ToggleTheme`에는 기본 바인딩이 없으며 `with_binding`으로 키에 바인딩하세요. 기본 실행 취소/다시 실행 키 바인딩은 없으며 호스트가 뷰의 `undo`/`redo` API를 호출합니다. 플랫폼 편집 기본값은 별도의 암시적 기본 레이어로 해석됩니다: `default_action_for(key, modifiers)`가 이를 조회하며 명시적 `bindings()` 목록은 비어 있습니다. 해석 순서는 명시적 `with_binding` → 애플리케이션 `with_custom_binding` → 플랫폼 편집 기본값 → `builtin_enabled`가 true일 때 내장 탐색입니다. `set_builtin_enabled(false)`는 암시적 편집 기본값도 비활성화합니다.
- 키보드 팬은 단계마다 플롯 너비의 `KEYBOARD_PAN_FRACTION = 0.1`만큼 이동하고, 키보드 확대는 `KEYBOARD_ZOOM_FACTOR = 1.2`를 곱하거나 나눕니다. 둘 다 코어 상태 머신 상수입니다.

### 사용자 정의 바인딩과 런타임 교체

- 바인딩은 `HotkeyKey`, `Modifiers` 값, `HotkeyAction`을 묶은 것이며 `HotkeyBinding::new(key, modifiers, action)`으로 생성합니다. 매칭에는 다섯 수정자 플래그(`control`, `alt`, `shift`, `platform`, `function`)가 모두 정확히 일치해야 합니다.
`HotkeyBindings::new()`는 기본 구성을 만듭니다. `with_binding`(내장 동작 재정의 바인딩)은 `key + modifiers`를 내장 `HotkeyAction`에 매핑하고, `custom_bindings()`는 `with_custom_binding`으로 추가한 앱 사용자 지정 동작 바인딩을 반환하며, `custom_action_for(key, modifiers)`는 마지막으로 일치한 커스텀 `id`를 반환합니다(last-wins: 같은 `key + modifiers`는 나중에 추가한 것이 우선).
- `ChartConfig.hotkeys`는 초기 바인딩을 설정합니다. `hotkeys()`는 현재 값을 읽고 `set_hotkeys(hotkeys) -> bool`은 런타임에 교체하며 같은 값이면 `false`를 반환합니다.
차트에서 키 이벤트를 처리할 때 해석 순서는 차트 포커스 확인 → 모달 파라미터 대화상자 키보드 편집 / 스타일 편집기 hex 입력 / 그룹형 도구 모음 메뉴 키보드 탐색 / 마커 상세 Escape → 명시적 `with_binding` 재정의(`action_for` → `execute_hotkey_action`) → `with_custom_binding` 사용자 지정 동작 바인딩(last-wins) → `builtin_enabled` 내장 방향키·확대/축소·Escape 탐색 순입니다. `set_builtin_enabled(false)`는 내장 탐색을 끄고(`builtin_enabled`가 스위치를 읽음) 사용자 지정 바인딩은 비활성화하지 않습니다. 사용자 지정 바인딩은 그 스위치보다 먼저 검사됩니다.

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

## 터치와 좁은 화면

- 960 px 미만 또는 거친 포인터에서는 문서 홈페이지 터미널과 내장 미리보기가 터치 레이아웃으로 전환되고 호스트 컨트롤(재생/일시 정지, 테마, 기간, 속도, 재설정)이 내장 iframe을 구동합니다. 전체 Demo 자체에는 터치 레이아웃이 없습니다.
- iframe은 고정된 1280×596 논리 뷰포트를 유지하고 비례적으로 스케일하므로 터치가 프레임 안의 차트를 직접 조작하지 않습니다.
- 직접 차트 조작에는 전체 Demo가 필요합니다. [웹 데모](web-demo.md)를 참고하세요.

## 제한

- `with_binding`은 키를 미리 정의된 `HotkeyAction` 변형에만 매핑합니다. `with_custom_binding`은 차트 내 콜백을 실행하거나 차트 상태를 변경하지 않고 호스트 리스너에 `ChartEvent::CustomHotkey`를 발생시키며 호스트가 동작을 수행합니다. 임의의 키 시퀀스나 OS 전역 단축키 등록은 여전히 없습니다.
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
