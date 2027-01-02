---
title: 드로잉과 오버레이
description: 18개 내장 오버레이, 앵커 의미론, 편집과 스냅, 스타일 옵션, 도구 모음, 버전이 지정된 overlay_store 영속화, 선택·실행 취소·클립보드·텍스트 편집·워크스페이스 스냅샷을 설명합니다.
---

# 드로잉과 오버레이

KLineGP는 차트에 그리기 위한 18개의 내장 Overlay 도구를 제공합니다. 모든 Overlay는 화면 픽셀이 아니라 데이터 좌표 앵커(UTC 밀리초 시간과 원시 가격 단위 가격)로 저장되므로 스크롤, 확대, 크기 변경, 기록 앞쪽 삽입을 거쳐도 해당 바에 계속 붙어 있습니다. 그리기 도구 모음과 선택 Overlay 스타일 패널은 `ChartConfig`로 명시적으로 켜야 하며 기본값은 꺼짐입니다. 이벤트 마커는 별도의 읽기 전용 레이어이며 Overlay가 아니고 `overlay_store`에 쓰이지도 않습니다.

## 내장 도구

`OverlayKind::ALL`은 도구 모음 순서로 18개 도구를 나열합니다. 앵커 수는 `OverlayKind::anchor_count()`와 일치하며 `Brush`는 가변 길이(`is_freehand()`)이고 나머지는 고정입니다.

| Kind | 앵커 수 | 설명 |
|---|---|---|
| `TrendLine` | 2 | 두 앵커 사이의 추세선 세그먼트. |
| `Ray` | 2 | 첫 앵커에서 시작해 두 번째 앵커를 지나 연장되는 레이. |
| `HorizontalLine` | 1 | 앵커의 가격으로 메인 플롯을 가로지르는 수평선. |
| `VerticalLine` | 1 | 앵커의 시간으로 메인 플롯을 세로로 관통하는 수직선. |
| `Rect` | 2 | 축에 정렬된 사각형. `fill` 지원. |
| `Fibonacci` | 2 | 피보나치 확장 레벨(0, 0.618, 1, 1.272, 1.618, 2.618). `fill`과 백분율 레이블 지원. |
| `FibRetracement` | 2 | 피보나치 되돌림 레벨(0, 0.236, 0.382, 0.5, 0.618, 0.786, 1). `fill`과 백분율 레이블 지원. |
| `HorizontalRay` | 2 | 수평 레이: 첫 앵커가 시작점, 두 번째 앵커가 왼쪽/오른쪽을 결정. |
| `HorizontalSegment` | 2 | 수평 세그먼트: 가격은 첫 앵커, 수평 범위는 두 앵커의 시간에 걸침. |
| `VerticalRay` | 2 | 수직 레이: 첫 앵커가 시작점, 두 번째 앵커가 위/아래를 결정. |
| `VerticalSegment` | 2 | 수직 세그먼트: 시간은 첫 앵커, 수직 범위는 두 앵커의 가격에 걸침. |
| `StraightLine` | 2 | 양방향으로 무한히 연장되는 직선. 메인 플롯에 맞게 잘림. |
| `PriceLine` | 1 | 메인 플롯을 가로지르는 가격선. 가격 축에 서식화된 값 태그 표시. |
| `ParallelChannel` | 3 | 평행 채널: 처음 두 앵커가 기준선, 세 번째가 평행선을 결정. `fill` 지원. |
| `ParallelStraightLine` | 3 | 평행 직선: 처음 두 앵커가 첫 무한 직선, 세 번째가 평행선을 결정. |
| `Brush` | 1..=1024 | 자유 그리기 브러시: 시간/가격 앵커의 연속 시퀀스. 점별 핸들 없음. 스트로크 전체를 드래그, 잠금, 숨김, 삭제할 수 있음. |
| `SimpleAnnotation` | 1 | 텍스트 주석: 앵커 점, 지시선, 배경 없는 텍스트. 단일 줄, 최대 160자. |
| `SimpleTag` | 1 | 태그: 앵커 점, 지시선, 테마 색상 배경의 둥근 태그. 단일 줄, 최대 160자. |

`HorizontalRay`와 `VerticalRay`에서는 두 번째 앵커가 방향만 결정합니다(수평 레이는 오른쪽 또는 일치면 오른쪽, 수직 레이는 아래 또는 일치면 아래). `ParallelChannel`과 `ParallelStraightLine`은 세 앵커를 순서대로 받습니다: 처음 두 개가 방향을 정하고 세 번째가 평행선을 배치합니다.

## 만들기와 편집

### 도구 모음 스위치

도구 모음과 패널 UI는 모두 `ChartConfig`로 명시적으로 켭니다:

| 필드 | 기본값 | 효과 |
|---|---|---|
| `overlay_toolbar` | `false` | 차트 위에 줄 바꿈되는 Overlay 도구 모음을 그립니다(행당 30 논리 px). |
| `overlay_toolbar_groups` | `false` | `overlay_toolbar`와 함께 사용하면 18개 그리기 도구를 네 개의 드롭다운 그룹으로 접습니다. |
| `theme_toggle` | `false` | `overlay_toolbar`와 함께 사용하면 도구 모음 끝에 테마 전환 버튼을 추가합니다. |
| `overlay_style_editor` | `false` | Overlay가 선택된 동안 차트 영역 오른쪽 위에 스타일 편집기 패널을 표시합니다. |

### 프로그래밍 API

| 메서드 | 동작 |
|---|---|
| `create_overlay(kind, anchors, cx) -> Result<OverlayId, OverlayError>` | 데이터 앵커로 완성된 Overlay를 생성하고 새 id를 할당하며 기본 스타일(잠금 해제, 표시)을 사용하고 id를 반환합니다. 검증 실패 시 아무것도 변경하지 않습니다. |
| `overlays() -> &[Overlay]` | 그리기 순서로 모든 Overlay. |
| `overlay(id) -> Option<&Overlay>` | id로 Overlay 하나 조회. |
| `selected_overlay() -> Option<OverlayId>` | 현재 선택된 Overlay id. |
| `select_overlay(id, cx) -> bool` | 표시 중인 Overlay 선택. |
| `delete_selected_overlay(cx) -> bool` | 잠겨 있지 않으면 선택된 Overlay 삭제. |
| `remove_overlay(id, cx) -> bool` | 지정한 id의 잠금 해제된 Overlay를 삭제합니다. 알 수 없는 id나 잠긴 객체는 부작용 없이 `false`를 반환합니다. 선택된 Overlay를 삭제하면 선택이 해제됩니다. 활성 그리기 도구는 유지되고, 그리는 중인 초안은 버려지며, 포인터 임시 상태와 십자선이 초기화되고, 열린 그룹형 메뉴는 닫힙니다. 이후 정리는 `delete_selected_overlay`와 같습니다. |
| `set_overlay_locked(id, locked, cx) -> bool` | 잠금/해제. 잠긴 객체는 드래그, 스타일 변경, 삭제 불가. |
| `set_overlay_visible(id, visible, cx) -> bool` | 표시/숨김. 숨긴 객체는 그리지 않고 히트 테스트하지 않음. 선택된 객체를 숨기면 선택 해제. |
| `clear_overlays(cx) -> bool` | 모든 Overlay(잠긴 것 포함)를 강제로 제거하고 선택과 활성 도구를 초기화합니다. |
| `replace_overlays(overlays, cx) -> Result<(), OverlayError>` | 목록 전체를 원자적으로 교체(가져오기 경로). 검증 실패 시 현재 상태 유지. |
| `set_overlay_tool(Option<OverlayKind>, cx) -> bool` | 일회성 그리기 도구 활성화, `None`은 선택 모드로 복귀. |
| `active_overlay_tool() -> Option<OverlayKind>` | 활성 그리기 도구(있으면). |

### 상호작용

- 그리기 도구는 앵커를 하나씩 배치합니다: 도구를 선택하고 앵커를 차례로 놓으면 필요한 앵커 수에 도달했을 때 Overlay가 생성됩니다. 도구를 전환하거나 취소하면 미완성 초안이 버려집니다.
- 히트 테스트는 선택된 Overlay의 앵커 핸들을 먼저 검사하고, 다음으로 그리기 순서의 역순으로 객체 본체를 검사합니다. 객체 전체 드래그는 모든 앵커를 함께 이동하며 앵커 핸들로 개별 앵커를 편집할 수 있습니다(브러시에는 점별 핸들이 없고 스트로크 전체가 함께 이동).
- 잠긴 객체는 여전히 선택되거나 본체에서 히트될 수 있지만 드래그, 스타일 변경, 삭제는 불가.
- 숨긴 객체는 그리지 않고 히트 테스트에도 참여하지 않습니다.
- `overlay_hit_at(position)`과 `overlay_handle_rects()`는 자체 어포던스를 그리거나 자동 입력을 구동하는 호스트를 위해 히트 테스트와 핸들 기하 정보를 노출합니다.

### 스냅

앵커를 배치하거나 드래그할 때 뷰는 `SnapOptions`를 사용해 화면 위치를 데이터 좌표로 스냅합니다:

| 필드 | 기본값 | 의미 |
|---|---|---|
| `snap_ohlc` | `true` | `tolerance_px` 이내에서 세로로 가장 가까운 바의 open/high/low/close에 스냅. |
| `price_step` | `Some(1.0)` | 가격을 단계의 가장 가까운 배수에 스냅. `Some(1.0)`은 정수 가격, `None`은 비활성화. |
| `bar_center` | 도구 종류별 | 시간을 가장 가까운 바의 시작 `ts`에 스냅. 수평/수직선 계열은 기본 `true`, 다른 도구는 `false`(연속 시간 매핑). |
| `crosshair` | `None` | 선택적 십자선 대상. 허용 범위 안에서는 최우선이며 시간과 가격을 모두 채택. |
| `tolerance_px` | `8.0` | OHLC, 가격 단계, 십자선 스냅이 공유하는 화면 거리 허용 값(논리 px). |

`SnapOptions::for_kind(kind)`는 도구별 기본값을 만듭니다: 고정 앵커 도구는 OHLC 스냅과 정수 가격 단계(수평 및 수직선 계열은 `bar_center = true`)를 쓰고, `Brush`는 OHLC 스냅과 가격 단계 스냅을 모두 꺼서 드래그된 스트로크가 원래 경로를 유지합니다. 스냅 우선순위는 허용 범위 안의 십자선 → 가장 가까운 OHLC 값 → 가장 가까운 가격 단계 → 원시 가격입니다.

### 구조화된 데이터

`Overlay`는 차트 상태에 저장되는 직렬화 가능한 모델입니다:

| 필드 | 타입 | 의미 |
|---|---|---|
| `id` | `OverlayId` | 안정된 식별자. 새 Overlay는 1부터 증가하는 id를 받습니다. |
| `kind` | `OverlayKind` | 도구 종류. 앵커 수와 기하를 결정. |
| `anchors` | `SmallVec<[DataPoint; 2]>` | 데이터 좌표 앵커(`DataPoint { time_ms: f64, price: f64 }`, 둘 다 유한). 고정 도구는 정확히 `anchor_count()`개의 앵커 필요, `Brush`는 1~1024개 허용. |
| `text` | `Option<String>` | `SimpleAnnotation`과 `SimpleTag`에서 필수(비어 있지 않은 단일 줄, 최대 160자). 다른 도구에서는 없어야 합니다. |
| `style` | `OverlayStyle` | 모양(아래 참조). |
| `locked` | `bool` | 잠금 상태. |
| `visible` | `bool` | 표시 여부. |

### 생성 예시

```rust
let id = view
    .create_overlay(
        OverlayKind::TrendLine,
        [
            DataPoint { time_ms: 1_704_067_200_000.0, price: 100.0 },
            DataPoint { time_ms: 1_704_153_600_000.0, price: 112.5 },
        ],
        cx,
    )
    .expect("valid anchors");
```

`create_overlay`는 삽입 전에 앵커 수, 앵커 유한성, 스타일을 검증합니다. 실패하면 상태, 선택, 활성 도구는 그대로입니다. 텍스트 도구(`SimpleAnnotation`, `SimpleTag`)는 자리 표시자 텍스트 `"Text"`로 시작하며 이후 `set_overlay_text`로 업데이트합니다.

## 스타일

`OverlayStyle`은 모든 Overlay의 모양을 제어합니다:

| 필드 | 타입 | 규칙 및 기본값 |
|---|---|---|
| `color` | `OverlayColor` | `Palette(u8)`(8색 `series_palette` 인덱스 `0..8`, 기본값 `Palette(0)`) 또는 `Custom(Color)`(임의의 sRGB RGBA). JSON: `{"palette":0}` 또는 `{"custom":{"r":1,"g":2,"b":3,"a":128}}`. |
| `line_width` | `f64` | 논리 px 단위 선 두께, `0.5..=8.0`. 기본값 `1.5`. |
| `line_style` | `OverlayLineStyle` | `#[non_exhaustive]` `{ Solid, Dashed, Dotted }`(`Solid` 기본값, JSON은 `"solid"` / `"dashed"` / `"dotted"`, 역직렬화 시 `"Solid"` / `"Dashed"` / `"Dotted"`도 허용). `Dotted`는 `Dash { on: 1.5, off: 3.0 }`(SVG `stroke-dasharray="1.5 3"`). 크레이트 밖에서 이 `#[non_exhaustive]` 열거형을 `match`하려면 `_` 암이 필요합니다. |
| `fill` | `bool` | 기본값 `true`. `Rect`, `Fibonacci`, `FibRetracement`, `ParallelChannel`만 사용. |
| `show_labels` | `bool` | 기본값 `true`. `Fibonacci`와 `FibRetracement`만 사용. |

`set_overlay_style(id, style, cx) -> bool`은 새 스타일을 검증하고 적용합니다. 잘못된 스타일, 알 수 없는 id, 잠긴 객체는 상태를 변경하지 않고 `false`를 반환합니다. `set_overlay_text(id, text, cx) -> bool`은 잠금 해제된 텍스트 Overlay의 텍스트를 업데이트합니다. 텍스트는 비어 있지 않은 단일 줄이고 최대 160자여야 합니다.

`OverlayColor::resolve(theme)`는 `Palette(index)`를 `theme.series_palette[index % 8]`로 매핑하고 `Custom(color)`은 그대로 반환합니다. `OverlayColor::validate()`는 `index >= 8`인 `Palette(index)`를 `OverlayError::InvalidColorIndex`로 거부합니다. `Custom` RGBA는 제한이 없으며 채우기는 기존 고정 알파 규칙을 유지합니다. 이전 `color_index: 0`은 `OverlayColor::Palette(0)`과 같습니다. `parse_hex_color(&str) -> Result<Color, HexColorError>`는 trim 후 ASCII `#RRGGBB`(알파 255) 또는 `#RRGGBBAA`만 허용하며, 그 외에는 `HexColorError::InvalidFormat`을 반환합니다(UTF-8 안전). `format_hex_color(Color) -> String`은 알파를 무시한 대문자 `#RRGGBB`를 반환합니다.

```rust
use klinegp_core::{OverlayColor, OverlayLineStyle, OverlayStyle, format_hex_color, parse_hex_color};

let custom = parse_hex_color("#3366cc80")?;
assert_eq!(format_hex_color(custom), "#3366CC"); // ignores alpha
let style = OverlayStyle {
    color: OverlayColor::Custom(custom), // or OverlayColor::Palette(3)
    line_style: OverlayLineStyle::Dotted,
    ..OverlayStyle::default()
};
assert!(style.validate().is_ok());
```

`ChartConfig::overlay_style_editor`를 켜면 선택된 Overlay의 스타일 패널이 오른쪽 위에 표시됩니다. 패널은 `316 × 166` 논리 px(`OVERLAY_STYLE_EDITOR_WIDTH` / `OVERLAY_STYLE_EDITOR_HEIGHT`, 높이가 `132`에서 `166`)이고 여백은 `8`이며, 사용 가능한 차트 영역이 `332 × 182`보다 작거나 파라미터 대화상자가 열려 있으면 숨겨집니다.

- 패널에는 18개의 작업 컨트롤(`controls.len() == 18`, 마지막은 `Close`)이 있습니다: 8개 색상 견본, 3개의 동일 너비 선 스타일 버튼(`Solid` / `Dashed` / `Dotted`), 3개의 선 두께 프리셋(`1.5`, `3.0`, `6.0`), 채우기, 백분율 레이블, 초기화. `OverlayStyleEditorAction::SetCustomColor(Color)`는 사용자 지정 색을 설정하고, `SetLineWidth(width)`는 `0.5..=8.0` 범위의 유한한 값이면 무엇이든 받아들이며 NaN이나 범위 밖 값에는 `false`를 반환합니다. 적용할 수 없는 컨트롤과 잠긴 객체의 컨트롤은 비활성화됩니다.
- 하단의 hex 입력 상자(`OverlayStyleEditorLayout::hex_input_rect`)는 클릭하면 차트에 포커스하고 빈 버퍼에서 시작합니다. `#RRGGBB` 또는 `#RRGGBBAA`를 입력할 수 있으며(Enter 시 `#`가 없으면 앞에 붙임) 유효한 Enter는 커밋하고 입력 모드를 종료합니다. 잘못된 입력은 테두리를 빨간색으로 바꾸고 Overlay를 변경하지 않은 채 입력 모드를 유지합니다. Backspace는 삭제하고 오류를 지우며 Escape는 취소합니다. 입력 중에는 Delete와 방향키를 소비합니다. 다른 버튼 클릭, 패널 닫기, 선택 변경, 파라미터 대화상자 열기, 창 축소로 패널이 숨겨지면 입력 모드가 종료됩니다. 잠긴 객체에서는 hex 상자가 반투명하고 클릭할 수 없습니다.
- `set_selected_overlay_hex_color(hex, cx) -> Result<bool, HexColorError>`는 형식이 잘못되면 `Err`(상태 변경 없음), 선택이 없거나 잠겼거나 색이 그대로면 `Ok(false)`, 새 색을 적용하면 `Ok(true)`를 반환합니다. 읽기 전용 `overlay_style_hex_input_rect()`와 `overlay_style_hex_input_state() -> Option<(&str, bool)>`(`(buffer, has_error)`)는 패널이 숨겨지면 `None`을 반환합니다(오래된 버퍼 없음).

## 일괄 조회와 삭제

- `OverlayFilter { kind: Option<OverlayKind>, locked: Option<bool>, visible: Option<bool> }`의 기본값은 모두 `None`이며 `matches(&Overlay)`는 모든 `Some` 필드를 AND로 결합합니다. `view.overlay_ids(&filter) -> Vec<OverlayId>`는 일치하는 id를 그리기 순서대로 읽기 전용으로 반환합니다.
- `view.remove_overlays(ids: &[OverlayId], cx) -> OverlayRemoval`은 입력의 첫 등장 순서대로 중복을 제거하고 `OverlayRemoval { removed, skipped_locked, skipped_unknown }`을 반환하며 각 목록도 첫 입력 순서이고 중복이 없습니다. 잠긴 id는 `skipped_locked`(절대 강제 삭제하지 않음)로, 알 수 없는 id는 `skipped_unknown`으로 갑니다. `removed`가 비어 있지 않을 때만 정리 작업이 한 번 실행되어 `OverlaysChanged` 한 번과 최대 한 번의 `SelectionChanged`(선택된 Overlay가 삭제된 경우에만 선택 해제)를 `OverlaysChanged` → `SelectionChanged` 순서로 발생시킵니다. 빈 호출이나 모두 건너뛴 호출은 부작용이 전혀 없습니다(revision 변경, `notify`, 이벤트, 십자선/초안 초기화 없음).
- `view.remove_overlays_matching(&filter, cx) -> OverlayRemoval`은 `overlay_ids(&filter)`를 구한 뒤 `remove_overlays`를 호출합니다. `locked: None`이면 일치하는 잠긴 객체가 `skipped_locked`에 나타나므로 잠금 해제된 객체만 삭제하려면 `OverlayFilter { locked: Some(false), ..Default::default() }`를 전달하세요. 이 메서드들과 달리 `clear_overlays`는 잠긴 객체를 포함한 모든 Overlay를 강제로 제거합니다.

## 도구 모음

- `overlay_toolbar = true`이고 `overlay_toolbar_groups = false`(기본)이면 도구 모음은 21개 버튼(`theme_toggle`이 켜지면 22개)의 평평한 행입니다: 선택, 18개 도구, 삭제, 잠금, 그리고 선택적 테마 전환. 버튼은 사용 가능한 너비에 맞춰 줄 바꿈됩니다.
- `overlay_toolbar_groups = true`이면 18개 도구가 네 개의 드롭다운 그룹(선, 레벨, 도형, 텍스트)으로 접히고 최상위에는 선택, 네 그룹, 삭제, 잠금, 선택적 테마 버튼만 남습니다.
- 펼쳐진 그룹 메뉴에서는 ArrowDown / Tab이 앞으로, ArrowUp / Shift+Tab이 뒤로 이동하고 Home / End가 양 끝으로 이동하며 Enter 또는 Space가 강조된 도구를 확정하고 Escape가 메뉴를 닫습니다.
- 플랫 도구 모음과 그룹형 도구 모음은 모두 선택 사항입니다. 자체 UI를 그리는 호스트는 `apply_overlay_toolbar_action`을 통해 같은 작업을 프로그래밍 방식으로 실행할 수 있습니다.

## overlay_store로 영속화

`klinegp::overlay_store`는 Overlay를 데이터 좌표와 스타일만 포함하는 버전이 지정된 JSON으로 저장하고 복원합니다. 화면 픽셀이나 바 인덱스는 포함되지 않습니다.

- `OVERLAY_FORMAT_VERSION`은 `2`입니다. `serialize_overlays`는 `"version": 2`, `"color": {"palette": ...}`(v2 출력에는 `color_index` 없음), snake_case `"solid"` / `"dashed"` / `"dotted"` 선 스타일을 씁니다. 버전 필드는 개별 Overlay가 아니라 봉투에 속합니다.
- `serialize_overlays(&[Overlay]) -> Result<String, OverlayEnvelopeError>`는 먼저 모든 Overlay를 검증하고 JSON 엔벨로프를 생성합니다. 실패 시 부분 출력을 생성하지 않습니다.
- `deserialize_overlays(&str) -> Result<Vec<Overlay>, OverlayEnvelopeError>`는 버전 `1..=2`(`1`과 `2`)를 허용합니다. 버전 `0` 또는 `> 2`는 `UnsupportedVersion { found, expected: 2 }`를 반환합니다. v1을 읽을 때 `color_index`를 `OverlayColor::Palette(...)`로 매핑하고 `"Solid"` / `"Dashed"`도 읽습니다. `color`와 `color_index`가 모두 있으면 `color`가 우선합니다. 다음 `serialize_overlays` 저장 시 업그레이드된 v2 형식으로 저장됩니다.
- 오류는 `OverlayEnvelopeError::Json`, `UnsupportedVersion { found, expected }`, `InvalidOverlay { index, source }`, `DuplicateId { index, id }`입니다. 따라서 알 수 없는 버전, 잘못된 Overlay, 중복 id는 조용히 복구되지 않고 거부됩니다.

v2 JSON에서 `OverlayId`는 숫자, `kind`는 `"TrendLine"` 같은 변형 이름 문자열이며 `line_style`은 snake_case, `color`는 객체입니다. `text`는 텍스트 도구에만 나타납니다:

```json
{
  "version": 2,
  "overlays": [
    {
      "id": 1,
      "kind": "TrendLine",
      "anchors": [
        { "time_ms": 1704067200000.0, "price": 100.0 },
        { "time_ms": 1704153600000.0, "price": 110.0 }
      ],
      "style": {
        "color": { "palette": 0 },
        "line_width": 1.5,
        "line_style": "solid",
        "fill": true,
        "show_labels": true
      },
      "locked": false,
      "visible": true
    }
  ]
}
```

저장/복원 왕복은 세 번의 호출로 이루어집니다:

```rust
let json = serialize_overlays(view.overlays()).expect("valid overlays");
let restored = deserialize_overlays(&json).expect("v2 envelope");
view.replace_overlays(restored, cx).expect("valid overlays");
```

JSON 텍스트를 영속화하는 일(파일, 데이터베이스 열, 호스트 설정)은 호스트의 책임입니다. `overlay_store`는 I/O를 하지 않습니다.

## 선택, 마퀴와 그룹 드래그

- 선택은 그리기 순서대로 정렬됩니다. `selected_overlays()`는 선택된 모든 id를 반환하고, `selected_overlay()`는 기본 id(마지막으로 선택된 객체 또는 핸들을 표시하는 객체)를 반환합니다. 숨겨진 객체는 선택되지 않으며, 후보 id는 중복 제거되고 표시 중인 객체로 필터링됩니다.
- `select_overlays(ids, primary, cx)`는 선택을 원자적으로 교체합니다. `toggle_overlay_selection(id, cx)`는 표시 중인 객체 하나의 선택을 토글합니다. `clear_overlay_selection(cx)`와 `select_all_overlays(cx)`는 일괄 선택을 제공합니다. 각 메서드는 상태가 바뀌었는지 반환합니다.
- 플랫폼 기본 수정자(macOS에서는 Command, 그 외에는 Control)를 누른 채 Overlay를 클릭하면 드래그를 시작하지 않고 선택을 토글합니다. 빈 플롯에서 Shift+드래그하면 마퀴(marquee)를 그리며, 놓을 때 사각형과 교차하는 표시 중인 Overlay를 선택합니다. 빈 마퀴는 선택을 해제합니다. 빈 플롯을 일반 클릭해도 선택이 해제됩니다.
- 선택된 잠금 해제 객체 중 하나를 드래그하면 선택된 그룹 전체가 같은 스냅된 시간/가격 델타만큼 이동합니다. 잠긴 구성원은 고정됩니다. 앵커 핸들은 단일 객체 편집에 계속 사용할 수 있습니다.
- 일괄 편집: `set_selected_overlays_locked`, `set_selected_overlays_visible`, `apply_overlay_style_patch_to_selected`, `delete_selected_overlays`. 스타일 패치는 제공된 필드만 바꾸며, 해당되는 경우 잠긴 객체는 건너뜁니다. 선택된 객체를 잠그거나 숨기거나 삭제하면 기본 선택이 갱신됩니다(마지막으로 선택된 id 또는 `None`으로 폴백).

## 실행 취소, 다시 실행과 트랜잭션

- 상태를 바꾸는 모든 Overlay 변경은 트랜잭션 밖에서 기록을 남깁니다: 생성, 삭제, 앵커 드래그, 그리기, 스타일, 텍스트, 잠금, 표시 여부, 해당 작업으로 인한 선택 변경, 일괄 편집, 잘라내기/붙여넣기/복제, 워크스페이스 복원(기록을 지움).
- `history_depth()`는 `(undo, redo)`를 반환합니다. `can_undo()` / `can_redo()`는 사용 가능 여부를 조회합니다. `undo(cx)` / `redo(cx)`는 Overlay와 선택을 복원합니다. `clear_edit_history(cx)`는 두 스택을 버립니다. `ChartConfig::history_capacity`의 기본값은 `DEFAULT_HISTORY_CAPACITY`(100)이며, `0`은 기록을 비활성화하되 직접 편집은 계속 허용합니다.
- 호스트의 다단계 편집은 `begin_edit_transaction()`을 호출한 뒤 `commit_edit_transaction(cx)`로 모든 변경을 하나의 실행 취소 항목으로 합치거나, `cancel_edit_transaction(cx)`로 트랜잭션 전 스냅샷을 복원합니다. 포인터 드래그, 그리기, 마퀴 제스처도 같은 트랜잭션 메커니즘을 사용합니다.
- `undo`와 `redo`는 파라미터 대화상자가 열려 있거나, 텍스트 편집이 호스트를 기다리는 중이거나, 활성 포인터 세션 또는 제스처 트랜잭션이 있거나, 패널 구분선을 드래그 중이면 false를 반환하고 아무것도 바꾸지 않습니다. 새 편집은 다시 실행 스택을 지웁니다. 실제 변경은 `OverlaysChanged` 및/또는 `SelectionChanged`를 발생시키며, 스택 깊이가 바뀌면 `HistoryChanged`도 발생시킵니다.

## 클립보드, 오프셋과 복제

- `copy_selected_overlays()`는 현재 선택(잠기거나 숨겨진 객체 포함)에 대해 `Option<OverlayClipboard>`를 반환하며 기록을 바꾸지 않습니다. 선택이 없으면 `None`을 반환합니다. 뷰 내부 복사본은 붙여넣기 단축키의 소스이기도 합니다.
- `cut_selected_overlays(cx)`는 선택된 모든 객체가 잠금 해제되어 있고 선택이 비어 있지 않을 때만 선택을 복사하고 원자적으로 삭제합니다. 잠긴 객체가 섞인 선택은 부작용 없이 `None`을 반환합니다. `paste_overlays(&clipboard, offset, cx)`는 페이로드 전체를 먼저 검증하고 현재 최댓값 다음의 새 id를 할당하며, 상대 앵커, 스타일, 텍스트, 표시 여부를 유지하고 복사본의 잠금을 해제한 뒤 선택하고(기본은 마지막 새 id) 하나의 기록 항목을 남깁니다. `duplicate_selected_overlays(cx)`는 십자선과 무관하게 고정된 시간 오프셋으로 복사 후 붙여넣습니다.
- `PasteOffset` 선택지: `None`은 앵커를 그대로 둡니다. `Data { time_ms, price }`는 모든 앵커를 같은 유한 델타만큼 이동합니다(유한하지 않거나 오버플로되는 결과는 거부). `Auto`는 메인 십자선이 있으면 이를 사용해 클립보드 앵커 경계 상자의 중심을 십자선 시간과 가격에 매핑하고, 십자선이 없으면 인접한 마감 바 간격의 중앙값 × 10만큼 이동하며, 바가 두 개 미만이면 `Period::nominal_ms() × 10`으로 폴백하고 주/월/년 주기에 명목 길이가 없으면 `OverlayClipboardError::InsufficientBarSpacing`을 반환합니다. 모든 실패는 상태, 선택, 기록을 변경하지 않습니다.
- `OverlayClipboard { version, overlays }`는 `OVERLAY_CLIPBOARD_FORMAT_VERSION = 1`을 사용합니다. `OverlayClipboard::new`는 빈 목록, 잘못된 Overlay, 중복 id를 거부하면서 페이로드의 원래 id를 보존합니다. 파사드를 통해 `serialize_overlay_clipboard` / `deserialize_overlay_clipboard`가 JSON 봉투를 생성하고 파싱하며, JSON, 버전, 빈 목록, 잘못된 Overlay 또는 중복 id 오류에 대해 `ClipboardEnvelopeError`를 반환합니다. `color_index` 같은 이전 v1 Overlay 필드는 계속 읽을 수 있습니다.
- 클립보드 JSON은 호스트가 관리합니다. 호스트는 시스템 클립보드나 저장소를 통해 왕복시키고 이 뷰 또는 다른 뷰에 붙여넣을 수 있습니다. 최대 id가 다른 뷰에 붙여넣어도 새 id가 할당됩니다. 내부 복사 슬롯은 영속화되지 않으며 워크스페이스 스냅샷의 일부가 아닙니다.

## 텍스트 편집과 IME 게이트

0.7.0 IME 스파이크는 지원 플랫폼에서 실제 CJK IME 검증을 완료하지 못했으므로 IME 게이트가 실패했고, 릴리스는 ASCII 전용 인라인 편집기가 아니라 호스트 모달 폴백을 제공합니다.

- `begin_overlay_text_edit(id, cx)`는 기존의 표시 중이고 잠금 해제된 `SimpleAnnotation` 또는 `SimpleTag`만 받아들이며, 그렇지 않으면 부작용 없이 false를 반환합니다. 성공하면 호스트 대기 편집 상태를 설정하고 실행 취소/다시 실행과 캔버스 제스처를 차단하며 `OverlayTextEditRequested { overlay, current_text }`를 발생시킵니다. 텍스트 Overlay를 더블클릭해도 같은 진입점을 사용합니다.
- 호스트는 자체 IME 처리를 포함한 어떤 모달 입력 컨트롤로든 편집한 뒤 `commit_overlay_text_edit(id, text, cx)` 또는 `cancel_overlay_text_edit(cx)`를 호출합니다. 커밋은 `validate_overlay_text`와 `Overlay::validate`로 검증하고(비어 있지 않고, 제어 문자 없는 단일 줄, 최대 160 유니코드 스칼라 값, 줄바꿈 거부) `ChartState::set_overlay_text`를 통해 기록하며 하나의 기록 항목을 남깁니다. 성공하면 편집 상태를 지우고 `OverlaysChanged`를 `OverlayTextEditClosed { overlay, committed: true }`보다 먼저 발생시킵니다. 잘못된 텍스트, 숨겨지거나 잠긴 객체, id 불일치는 false를 반환하고 편집 상태를 유지합니다. 현재 텍스트를 커밋하면 기록 없이 `committed: false`로 닫힙니다. 취소는 절대 쓰지 않고 `OverlayTextEditClosed { overlay, committed: false }`를 발생시킵니다.
- Escape, 바깥쪽 클릭(캔버스 마우스 다운 모두), 객체 삭제/숨김/잠금, 성공한 워크스페이스 복원은 편집을 자동으로 취소하고 정확히 한 번의 `OverlayTextEditClosed { committed: false }`를 발생시킵니다. 포커스 상실은 편집을 취소하지 않습니다. 호스트 모달은 보통 별도 창으로 열려 포커스를 가져가므로, 호스트가 커밋 또는 취소로 세션을 종료합니다. 실패한 워크스페이스 복원은 편집 상태를 유지합니다. 대기 중에는 다른 키보드, 휠, 포인터 제스처가 차단되며 `editing_overlay_text()`가 대상 id를 반환합니다.
- 텍스트는 12 px 고정의 단일 줄 일반 텍스트로 유지됩니다. 서식 있는 텍스트, 여러 줄, 글꼴/크기 제어는 없습니다. `Overlay::validate` 규칙은 그대로입니다.

## 워크스페이스 스냅샷

`klinegp::workspace_store`는 편집 가능한 워크스페이스를 버전이 지정된 JSON으로 캡처하고 복원합니다(`WORKSPACE_FORMAT_VERSION = 2`, 중첩 Overlay 문서 버전 `WORKSPACE_OVERLAY_FORMAT_VERSION = 2`). v2는 차트 시간대를 `WorkspaceTimeZone`(`fixed` 또는 `iana`)으로 저장합니다. v1 문서는 계속 읽을 수 있으며(`display.timezone_minutes`는 고정 시간대로 매핑), 다시 v2로 기록됩니다. IANA 시간대를 읽거나 적용하려면 `iana-timezone` feature가 필요합니다.

- `capture_workspace(&view) -> Result<WorkspaceEnvelope, WorkspaceError>`는 Overlay, 지표 인스턴스와 구성, 패널 레이아웃(높이 비율과 Y축), `chart_style`, `display` 옵션, `time_zone`, `theme_overrides`를 포함합니다. 사용자 정의 리졸버는 `WorkspaceError::UnsupportedTimeZone`을 반환합니다. 시장 데이터, 뷰포트, 자동 추적, 선택, 활성 도구, 마커 호버/고정, 로케일, 단축키, `SymbolMeta`, 창 구조는 제외합니다.
- `serialize_workspace(&envelope) -> Result<String, WorkspaceError>`와 `deserialize_workspace(&str) -> Result<WorkspaceEnvelope, WorkspaceError>`는 봉투 전체를 엄격히 검증합니다. 알 수 없는 필드, 지원하지 않는 버전, 잘못된 Overlay, 중복 id, 잘못된 값은 부분 결과 없이 거부됩니다.
- `apply_workspace(view, cx, &envelope, &RestoreOptions { strategy }) -> Result<RestoreReport, WorkspaceError>`는 원자적으로 복원합니다. `RestoreStrategy::Strict`(기본)는 모든 불일치를 거부합니다. `RestoreStrategy::SkipUnknown`은 등록되지 않은 사용자 정의 지표 정의만 건너뛰고 `RestoreReport.skipped_indicators`에 보고합니다. 패널이나 레이아웃이 여전히 참조하는 건너뛴 지표는 오류입니다. 검증/구성 실패는 뷰를 건드리지 않습니다. 성공하면 워크스페이스 필드를 교체하고 선택, 활성 도구, 파라미터 대화상자, 스타일 입력, 마커 호버/고정, 십자선, 상호작용 임시 상태, 편집 기록을 지우며 대기 중인 텍스트 편집을 취소하고, 시리즈 데이터, 뷰포트, 자동 추적, 기본 테마, 로케일, 단축키, 호스트 마커는 유지합니다.

## 제한

- 사용자 정의 Overlay 등록은 없습니다. 18개 내장 도구는 고정이며 이벤트 마커는 별도 레이어로 `overlay_store`에 저장되지 않습니다.
- 0.7.0의 텍스트 편집은 IME 게이트가 통과하지 못해 호스트 모달 폴백입니다. 캔버스 내 인라인 편집기나 IME 조합은 없습니다. 텍스트는 단일 줄 일반 텍스트이고 12 px 고정이며 최대 160자이고 글꼴/크기 제어가 없습니다.
- `Brush`는 최대 1024개의 앵커를 보관하며 점별 핸들, 필압, 지우개가 없습니다.
- 선 두께는 `0.5..=8.0` 범위의 유한한 값이어야 합니다(패널 프리셋 1.5 / 3 / 6 또는 `SetLineWidth`·코드로 범위 내 임의 값). `OverlayColor::Custom`은 사용자 지정 RGBA를 설정하며 채우기 불투명도는 고정이고 별도의 전체 불투명도 제어는 없습니다.
- 실행 취소 기록은 메모리에만 있습니다(기본 용량 100, 워크스페이스 스냅샷에 영속화되지 않음). 기본 실행 취소/다시 실행 키 바인딩이 없으므로 호스트가 `undo`/`redo`를 직접 호출합니다.
- 그룹형 도구 모음은 사용자 정의 그룹, 재정렬, 검색을 추가하지 않습니다.
- 스타일 편집, 텍스트 편집, 잠금 변경은 자동으로 영속화되지 않습니다. 호스트가 저장하려면 `serialize_overlays` 또는 `capture_workspace`를 호출하세요.

## 관련 링크

- [기능](capabilities.md) — 별도의 이벤트 마커 레이어를 포함한 전체 공개 인터페이스.
- [지표](indicators.md) — 패널과 스타일 패널을 공유하는 지표 인스턴스.
- [View API 빠른 참조](api-view.md) — Overlay와 도구 모음 API의 그룹별 메서드 표.
- [웹 데모](web-demo.md) — 그리기 도구를 상호작용으로 체험하는 브라우저 미리보기.
