---
title: 이벤트 마커
description: 호스트가 소유하는 읽기 전용 이벤트 마커. ChartMarker 데이터 모델, 검증, 레이아웃, 인터랙션, 제한을 설명합니다.
---

# 이벤트 마커

이벤트 마커 레이어는 호스트가 소유하고 제공하는 선택적 읽기 전용 주석을 그립니다. 마커는 메인 가격 패널에 그려지는 표시 데이터입니다. `Overlay`, 그리기 도구 모음, `overlay_store`와 완전히 분리되어 있으며 매수, 매도, 주문, 전략 의미를 기본으로 갖지 않습니다.

## 위치

- 호스트는 마커 데이터를 소유하고 전체 목록을 뷰에 전달합니다. 호스트가 `replace_markers`를 호출하기 전에는 아무것도 표시되지 않습니다.
- 마커는 순수한 표시 데이터이며 `Overlay` 목록, 그리기 도구 또는 `overlay_store`에 절대 들어가지 않습니다.
- 마커는 메인 가격 패널에만 그려집니다. 지표 패널, 거래량 패널, 기타 패널은 마커를 렌더링하지 않습니다.
- 뷰는 마커 ID를 할당하거나 목록을 다시 쓰거나 정렬하거나 저장하지 않습니다. 호스트가 ID를 할당하고 자체 순서를 유지합니다.

## 데이터 모델

`ChartMarker`는 데이터의 단위입니다. 필드는 다음과 같습니다:

| 필드 | 타입 | 의미 |
|---|---|---|
| `id` | `MarkerId` | 호스트가 할당하는 안정적 식별자(`MarkerId(pub u64)`). 목록 내에서 고유해야 합니다. |
| `anchor` | `MarkerAnchor` | 버블이 붙는 위치. 바의 고가/저가 지점 또는 정확한 시간과 가격 지점. |
| `label` | `String` | 버블 안에 표시되는 짧은 텍스트. |
| `style` | `MarkerStyle` | 테마 팔레트에서의 색상 선택. |
| `detail` | `Option<MarkerDetail>` | 호버 요약과 고정 세부용 선택적 구조화 텍스트. 세부가 없는 마커는 인터랙티브하지 않습니다. |

`MarkerAnchor`는 두 가지 부착 모드 중 하나를 선택합니다:

| 배리언트 | 필드 | 의미 |
|---|---|---|
| `MarkerAnchor::Bar` | `{ time_ms: f64, side: MarkerSide }` | 타임스탬프가 `time_ms`와 정확히 같은 바의 고가 또는 저가에 붙습니다. 현재 `Series`에 그 정확한 타임스탬프의 바가 없으면 마커는 해당 프레임에서만 건너뛰어집니다. |
| `MarkerAnchor::Point` | `{ time_ms: f64, price: f64, side: MarkerSide }` | 메인 가격 스케일을 사용해 정확한 연속 시간과 가격 지점에 붙습니다. |

지원 타입:

- `MarkerSide::{Above, Below}`는 앵커 위 또는 아래에 버블을 배치합니다. `Bar` 앵커는 `Above`에 바의 고가, `Below`에 저가를 사용합니다.
- `MarkerStyle { color_index: u8 }`은 테마의 8색 `series_palette`를 인덱스하며 `0..8`에 있어야 합니다. 기본값은 0입니다.
- `MarkerDetail { title: Option<String>, summary: Option<String>, lines: Vec<String> }`은 카드 텍스트를 보관합니다. `title`이 없으면 마커 `label`로 폴백하고, `summary`가 없으면 `lines`의 첫 항목을 사용합니다. 텍스트 항목이 하나 이상 있어야 합니다.

`ChartMarker::new(id, anchor, label)`은 기본 스타일과 세부 없이 마커를 생성하고 검증합니다. `with_style`과 `with_detail`은 스타일과 세부를 붙이고, `validate()`는 모든 필드를 확인합니다.

## 검증 제한

| 규칙 | 제한 |
|---|---|
| 마커 ID | 목록 내 고유. 중복 ID는 `MarkerError::DuplicateId`로 실패합니다. |
| 버블 레이블 | 제어 문자 없는 비어 있지 않은 단일 줄 텍스트, 최대 32자. |
| 세부 제목 | 최대 64자. |
| 세부 요약 | 최대 120자. |
| 세부 줄 | 최대 8개 항목, 각 항목 최대 160자. |
| 색 인덱스 | `color_index < 8`. 그렇지 않으면 `MarkerError::InvalidColorIndex`. |
| 앵커 숫자 | `time_ms`와 `price`는 유한해야 하며 그렇지 않으면 `MarkerError::NonFiniteAnchor`. |

`validate_markers(&[ChartMarker]) -> Result<(), MarkerError>`는 모든 마커를 검증하고 중복 ID를 거부하며 첫 오류를 반환합니다. 오류는 `MarkerTextField::{Label, Title, Summary, DetailLine}`과 `MarkerAnchorField::{TimeMs, Price}`를 통해 필드를 식별할 수 있습니다.

| `MarkerError` 배리언트 | 의미 |
|---|---|
| `DuplicateId { id }` | 같은 `MarkerId`가 목록에 두 번 이상 나타납니다. |
| `InvalidLabel` | 레이블이 비어 있거나 공백만 있거나 여러 줄이거나 제어 문자를 포함합니다. |
| `InvalidDetail` | 세부에 텍스트가 없거나, 공백 또는 제어 문자 줄이 있거나, 줄이 너무 많습니다. |
| `TextTooLong { field, max_chars }` | 텍스트 필드가 문자 제한을 초과합니다. |
| `InvalidColorIndex { color_index }` | 팔레트 인덱스가 8 이상입니다. |
| `NonFiniteAnchor { field }` | 앵커 좌표가 유한하지 않습니다. |

## 제출과 검증

| 뷰 메서드 | 동작 |
|---|---|
| `replace_markers(markers, cx)` | 먼저 `validate_markers`로 전체 목록을 검증하고 `Result<(), MarkerError>`를 반환합니다. 실패하면 이전 마커, 인터랙션 상태, 캐시, 이벤트가 변경되지 않습니다. 동일한 목록은 no-op입니다. 성공하면 마커 리비전이 증가하고, 호버 또는 고정된 ID는 해당 ID가 여전히 존재하고 `MarkerDetail`을 가질 때만 유지되며, 고정된 마커가 있으면 호버 중인 마커가 지워집니다. |
| `clear_markers(cx)` | 모든 마커와 호버 및 고정 상태를 지웁니다. 목록이 이미 비어 있으면 `false`를 반환합니다. |
| `markers()` | 현재 마커를 호스트 순서로 반환합니다. `replace_markers`를 호출하기 전에는 비어 있습니다. |
| `hovered_marker()` | 현재 호버 요약을 표시하는 마커 ID 또는 `None`. |
| `active_marker()` | 세부 카드가 고정된 마커 ID 또는 `None`. |
| `dismiss_marker_detail(cx)` | 고정된 세부 카드만 닫습니다. 고정된 마커가 없으면 `false`를 반환합니다. 마커 목록을 수정하지 않으며 호버 마커도 설정하지 않습니다. |

- 검증은 트랜잭션 방식입니다. 뷰는 상태를 건드리기 전에 전체 목록을 계산하고 검증하므로 마커 하나가 잘못되면 제출 전체가 거부됩니다.
- 뷰는 호스트 순서를 유지하며 ID를 재할당하거나 재정렬하지 않습니다.
- 성공한 제출은 씬 캐시를 무효화하고 다시 그리기를 요청하며 적절한 마커 이벤트를 발생시킵니다.

```rust
use klinegp::{ChartMarker, MarkerAnchor, MarkerDetail, MarkerId, MarkerSide, MarkerStyle};

let marker = ChartMarker::new(
    MarkerId(1),
    MarkerAnchor::Bar {
        time_ms: 1_704_067_200_000.0,
        side: MarkerSide::Above,
    },
    "Earnings",
)
.expect("valid marker")
.with_style(MarkerStyle { color_index: 3 })
.with_detail(MarkerDetail {
    title: Some("Q4 earnings".to_owned()),
    summary: Some("Revenue beat guidance".to_owned()),
    lines: vec![
        "Revenue +12% year over year".to_owned(),
        "Guidance raised".to_owned(),
    ],
});

view.replace_markers(vec![marker], cx).expect("valid markers");
```

## 레이아웃과 충돌 회피

- 버블 치수는 고정입니다: 12px 글꼴, 높이 22px, 좌우 패딩 8px, 모서리 반경 11px, 앵커까지 간격 8px, 같은 쪽 스택 간격 4px, 그리기 영역 가장자리에서 안쪽 여백 4px, 리더 선 너비 1px.
- 같은 쪽 버블은 호스트 순서대로 결정적으로 배치됩니다. 충돌하면 목록에서 뒤에 있는 버블일수록 바깥쪽으로 이동합니다.
- 유효한 위치가 없거나, 정확한 바가 없거나, 앵커가 그리기 영역 밖에 있거나, 버블이 그리기 영역보다 넓으면 마커는 현재 프레임에서 건너뛰어집니다. 건너뛰기는 호스트 목록을 변경하지 않습니다.
- 버블은 다른 버블만 회피합니다. 캔들, 지표 선, 축 눈금, 범례와 겹칠 수 있습니다.
- 세부 카드는 추정 텍스트 너비로 줄바꿈과 잘림을 처리하며 스크롤하지 않습니다. 최대 너비는 `MARKER_CARD_MAX_WIDTH`(320 논리 px)이며 그리기 영역 너비로 추가 제한됩니다.

## 인터랙션

- `MarkerDetail`이 있는 마커만 인터랙티브합니다. 세부가 없는 마커는 버블을 그리지만 호버와 클릭을 무시합니다.
- 인터랙티브한 버블을 호버하면 요약 카드가 표시됩니다. 왼쪽 클릭으로 마커를 고정하고 제목, 요약, 모든 세부 줄을 포함한 전체 카드를 엽니다.
- 다른 인터랙티브한 버블을 클릭하면 고정 대상이 전환됩니다. 현재 고정된 버블을 클릭하면 고정이 해제되고 호버로 돌아갑니다.
- 카드 안의 클릭은 소비되어 카드를 열어 둡니다. 바깥 클릭 또는 `Escape`는 고정 카드를 닫습니다.
- 마커 카드가 표시되는 동안 OHLC 툴팁이 억제되며, 카드가 닫히면 원래 `TooltipFormatter`가 복귀합니다.
- 포인터 이탈 또는 포커스 상실은 호버만 지우고 고정된 마커는 유지합니다.
- 마커가 제거되거나 세부를 잃거나 그릴 수 없게 되면 호스트 목록을 다시 쓰지 않고 잘못된 호버/고정 상태를 지웁니다.

## 양보 규칙

마커 인터랙션은 우선순위가 더 높은 인터랙션에 양보합니다:

- 활성 그리기 도구, Overlay 객체 또는 핸들, 활성 그리기 또는 드래그 세션.
- 패널 사이 구분선 드래그, 열린 매개변수 대화상자, Overlay 스타일 패널.
- 펼쳐진 그룹 도구 모음 메뉴.

이 중 하나라도 활성이면 호버가 지워지고 클릭은 일반 히트 테스트 경로로 전달됩니다.

## 이벤트

마커 변경은 두 `ChartEvent` 배리언트로 보고됩니다:

- `MarkersChanged { markers: Vec<ChartMarker> }`는 `replace_markers` 또는 `clear_markers`가 실제로 목록을 변경할 때 발생합니다.
- `MarkerInteractionChanged { hovered_marker: Option<MarkerId>, active_marker: Option<MarkerId> }`는 호버 또는 고정 상태가 바뀔 때 발생합니다.

페이로드, 디스패치 순서, 구독 API는 [이벤트](events.md)를 참조하세요. `replace_markers`를 한 번도 호출하지 않은 호스트는 마커 이벤트를 받지 않습니다.

## 제한

- 마커는 읽기 전용입니다. 차트에서 마커를 생성, 편집, 드래그, 삭제할 수 없습니다.
- 마커는 메인 가격 패널에만 그려집니다. 지표 패널과 기타 패널은 지원되지 않습니다.
- 아이콘이나 이미지 그래픽, 사용자 정의 모양, 임의 RGB 색상, 리치 텍스트, 애니메이션은 지원되지 않으며 8색 팔레트 인덱스만 사용할 수 있습니다.
- 마커별 키보드 탐색, Tab 포커스, 접근성 의미는 제공되지 않으며 마커를 프로그래밍 방식으로 열거나 선택할 수 없습니다.
- 마커는 `overlay_store`에 기록되지 않습니다. `Series`가 바뀌면 호스트가 시간 의미에 따라 마커를 다시 제출해야 하며 오래된 앵커는 해당 프레임에서 건너뛰어집니다.
- 카드 텍스트는 추정 너비와 잘림을 사용하며 스크롤하지 않습니다. 밀도가 높은 마커는 그리기 영역 가장자리에서 건너뛰어질 수 있습니다.

## 관련 링크

- [이벤트](events.md) — 12가지 차트 이벤트와 마커 이벤트 디스패치 방법.
- [드로잉과 오버레이](overlays.md) — 읽기 전용 마커와 별개인 사용자 그리기 객체.
- [기능](capabilities.md) — 전체 기능 표면과 전역 경계.
- [View API 빠른 참조](api-view.md) — `KLineChartView`의 그룹별 마커 메서드.
