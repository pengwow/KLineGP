---
title: 드로잉과 오버레이
description: 18개 내장 오버레이, 앵커 의미론, 편집과 스냅, 스타일 옵션, 도구 모음, 버전이 지정된 overlay_store JSON 영속화를 설명합니다.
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
| `color_index` | `u8` | 테마의 8색 `series_palette` 인덱스, `0..8`. 기본값 `0`. |
| `line_width` | `f64` | 논리 px 단위 선 두께, `0.5..=8.0`. 기본값 `1.5`. |
| `line_style` | `OverlayLineStyle` | `Solid`(기본) 또는 `Dashed`. |
| `fill` | `bool` | 기본값 `true`. `Rect`, `Fibonacci`, `FibRetracement`, `ParallelChannel`만 사용. |
| `show_labels` | `bool` | 기본값 `true`. `Fibonacci`와 `FibRetracement`만 사용. |

`set_overlay_style(id, style, cx) -> bool`은 새 스타일을 검증하고 적용합니다. 잘못된 스타일, 알 수 없는 id, 잠긴 객체는 상태를 변경하지 않고 `false`를 반환합니다. `set_overlay_text(id, text, cx) -> bool`은 잠금 해제된 텍스트 Overlay의 텍스트를 업데이트합니다. 텍스트는 비어 있지 않은 단일 줄이고 최대 160자여야 합니다.

`ChartConfig::overlay_style_editor`를 켜면 Overlay를 선택했을 때 차트 영역 오른쪽 위 모서리에 스타일 패널이 표시됩니다. 패널은 8가지 테마 색상, 실선/점선, 사전 설정 두께 1.5 / 3 / 6 px, 채우기 전환, 백분율 레이블 전환, 초기화를 제공합니다. 선택한 도구에 해당하지 않는 컨트롤(그리고 잠긴 객체의 모든 컨트롤)은 비활성화됩니다. 지표 매개변수 대화상자가 열려 있거나 사용 가능한 차트 영역이 너무 작으면 패널이 숨겨집니다. 패널 헤더의 × 버튼은 객체를 삭제하지 않고 선택만 해제하여 패널을 숨깁니다.

## 도구 모음

- `overlay_toolbar = true`이고 `overlay_toolbar_groups = false`(기본)이면 도구 모음은 21개 버튼(`theme_toggle`이 켜지면 22개)이 평평하게 놓인 행입니다: 선택, 18개 도구, 삭제, 잠금, 그리고 선택적 테마 전환. 버튼은 사용 가능한 너비에 맞춰 줄 바꿈됩니다.
- `overlay_toolbar_groups = true`이면 18개 도구가 네 개의 드롭다운 그룹(선, 레벨, 도형, 텍스트)으로 접히고 최상위에는 선택, 네 그룹, 삭제, 잠금, 선택적 테마 버튼만 남습니다.
- 펼쳐진 그룹 메뉴에서는 ArrowDown / Tab이 앞으로, ArrowUp / Shift+Tab이 뒤로 이동하고 Home / End가 양 끝으로 이동하며 Enter 또는 Space가 강조된 도구를 확정하고 Escape가 메뉴를 닫습니다.
- 플랫 도구 모음과 그룹형 도구 모음은 모두 선택 사항입니다. 자체 UI를 그리는 호스트는 `apply_overlay_toolbar_action`을 통해 같은 작업을 프로그래밍 방식으로 실행할 수 있습니다.

## overlay_store로 영속화

`klinegp::overlay_store`는 Overlay를 버전이 지정된 JSON으로 저장하고 복원합니다. JSON에는 데이터 좌표와 스타일만 포함되며 화면 픽셀이나 바 인덱스는 포함되지 않습니다.

- `OVERLAY_FORMAT_VERSION`은 `1`입니다. 버전 필드는 엔벨로프에 속하며 개별 Overlay에는 속하지 않습니다.
- `serialize_overlays(&[Overlay]) -> Result<String, OverlayEnvelopeError>`는 먼저 모든 Overlay를 검증하고 JSON 엔벨로프를 생성합니다. 실패 시 부분 출력을 생성하지 않습니다.
- `deserialize_overlays(&str) -> Result<Vec<Overlay>, OverlayEnvelopeError>`는 엔벨로프를 파싱하고 버전, 모든 Overlay, id 유일성을 검증합니다.
- 오류는 `OverlayEnvelopeError::Json`, `UnsupportedVersion { found, expected }`, `InvalidOverlay { index, source }`, `DuplicateId { index, id }`입니다. 따라서 알 수 없는 버전, 잘못된 Overlay, 중복 id는 조용히 복구되지 않고 거부됩니다.

v1 JSON은 serde의 기본 필드 이름을 사용합니다: `OverlayId`는 숫자로 직렬화되고, 열거형 변형은 변형 이름 문자열로 직렬화되며, `text`는 텍스트 도구에만 나타납니다.

```json
{
  "version": 1,
  "overlays": [
    {
      "id": 1,
      "kind": "TrendLine",
      "anchors": [
        { "time_ms": 1704067200000.0, "price": 100.0 },
        { "time_ms": 1704153600000.0, "price": 110.0 }
      ],
      "style": {
        "color_index": 0,
        "line_width": 1.5,
        "line_style": "Solid",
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
let restored = deserialize_overlays(&json).expect("v1 envelope");
view.replace_overlays(restored, cx).expect("valid overlays");
```

JSON 텍스트를 영속화하는 일(파일, 데이터베이스 열, 호스트 설정)은 호스트의 책임입니다. `overlay_store`는 I/O를 하지 않습니다.

## 제한

- 사용자 정의 Overlay 등록은 없습니다. 18개 내장 도구는 고정이며 이벤트 마커는 별도 레이어로 `overlay_store`에 저장되지 않습니다.
- 텍스트 도구에는 캔버스 내 편집기, IME 조합 지원, 글꼴이나 크기 제어가 없습니다. 텍스트는 단일 줄 일반 텍스트이고 12 px 고정이며 최대 160자입니다.
- `Brush`는 최대 1024개의 앵커를 보관하며 점별 핸들, 필압, 지우개가 없습니다.
- 다중 선택, 스타일 복사, 실행 취소 스택, 임의의 RGB나 불투명도, 검증된 `0.5..=8.0` 범위를 벗어나는 임의의 선 두께는 없습니다(스타일 패널은 1.5 / 3 / 6 px 사전 설정을 제공).
- 그룹형 도구 모음은 사용자 정의 그룹, 재정렬, 검색을 추가하지 않습니다.
- 스타일 편집, 텍스트 편집, 잠금 변경은 자동으로 영속화되지 않습니다. 저장하려면 호스트가 `serialize_overlays`를 호출해야 합니다.

## 관련 링크

- [기능](capabilities.md) — 별도의 이벤트 마커 레이어를 포함한 전체 공개 인터페이스.
- [지표](indicators.md) — 패널과 스타일 패널을 공유하는 지표 인스턴스.
- [View API 빠른 참조](api-view.md) — Overlay와 도구 모음 API의 그룹별 메서드 표.
- [웹 데모](web-demo.md) — 그리기 도구를 상호작용으로 체험하는 브라우저 미리보기.
