---
title: 이벤트 마커
description: 호스트가 소유하는 읽기 전용 이벤트 마커 — ChartMarker 패널, Bubble/Dot/Flag 모양, marker_store JSON, 레이아웃 통계, 검증과 키보드 탐색.
---

# 이벤트 마커

이벤트 마커 레이어는 호스트가 소유하고 제공하는 선택적 읽기 전용 주석을 그립니다. 마커는 표시 데이터입니다. 각 `ChartMarker`는 `pane`(기본값 `PaneId(0)`, 메인 가격 패널)을 통해 자신이 속한 패널을 지정하므로, 마커는 메인 패널이나 유효 레이아웃의 모든 지표/거래량 패널에 붙을 수 있습니다. 마커는 `Overlay`, 그리기 도구 모음, `overlay_store`와 완전히 분리되어 있으며 매수, 매도, 주문, 전략 의미를 기본으로 갖지 않습니다.

## 위치

- 호스트는 마커 데이터를 소유하고 전체 목록을 뷰에 전달합니다. 호스트가 `replace_markers`를 호출하기 전에는 아무것도 표시되지 않습니다.
- 마커는 순수한 표시 데이터이며 `Overlay` 목록, 그리기 도구, `overlay_store` 또는 `workspace_store`에 절대 들어가지 않습니다.
- 마커는 자신의 `pane`이 유효 레이아웃에 존재하고, 유효한 그리기 영역이 있으며, 기본 `PriceScale`을 가질 때만 그려집니다. 알 수 없는 패널, 다른 패널을 최대화하여 숨겨진 패널, 기본 가격 스케일이 없는 패널은 해당 프레임에서 건너뛰어집니다([레이아웃 통계](#layout-statistics) 참조).
- 뷰는 마커 ID를 할당하거나 목록을 다시 쓰거나 정렬하거나 저장하지 않습니다. 호스트가 ID를 할당하고 자체 순서를 유지합니다.

## 데이터 모델

`ChartMarker`는 데이터의 단위입니다. 필드는 다음과 같습니다:

| 필드 | 타입 | 의미 |
|---|---|---|
| `id` | `MarkerId` | 호스트가 할당하는 안정적 식별자(`MarkerId(pub u64)`). 목록 내에서 고유해야 합니다. |
| `pane` | `PaneId` | 마커가 속한 패널. `PaneId(0)`은 메인 가격 패널입니다. `ChartMarker::new`는 `PaneId(0)`으로 설정하고 `with_pane(pane)`으로 변경합니다. |
| `anchor` | `MarkerAnchor` | 마커가 붙는 위치. 바의 고가/저가 지점 또는 정확한 시간과 가격 지점. |
| `label` | `String` | Bubble/Flag 모양 안에 표시되는 짧은 텍스트. Dot에서는 그려지지 않지만 세부 카드 제목 폴백으로 남습니다. |
| `style` | `MarkerStyle` | 색상(`OverlayColor`)과 모양(`MarkerShape`). |
| `detail` | `Option<MarkerDetail>` | 호버 요약과 고정 세부용 선택적 구조화 텍스트. 세부가 없는 마커는 인터랙티브하지 않습니다. |

`MarkerAnchor`는 두 가지 부착 모드 중 하나를 선택합니다:

| 배리언트 | 필드 | 의미 |
|---|---|---|
| `MarkerAnchor::Bar` | `{ time_ms: f64, side: MarkerSide }` | 타임스탬프가 `time_ms`와 정확히 같은 바의 고가 또는 저가에 붙습니다. 현재 `Series`에 그 정확한 타임스탬프의 바가 없으면 마커는 해당 프레임에서만 건너뛰어집니다. |
| `MarkerAnchor::Point` | `{ time_ms: f64, price: f64, side: MarkerSide }` | 패널의 기본 가격 스케일을 사용해 정확한 연속 시간과 가격 지점에 붙습니다. |

지원 타입:

- `MarkerSide::{Above, Below}`는 앵커 위 또는 아래에 마커를 배치합니다. `Bar` 앵커는 `Above`에 바의 고가, `Below`에 저가를 사용합니다.
- `MarkerStyle { color: OverlayColor, shape: MarkerShape }`는 색상과 모양을 선택합니다. `MarkerStyle::default()`는 `OverlayColor::Palette(0)`과 `MarkerShape::Bubble`입니다. `MarkerStyle::validate()`는 `index < 8`인 `OverlayColor::Palette(index)`와 모든 `OverlayColor::Custom(Color)` RGBA를 허용하며, 범위를 벗어난 팔레트 인덱스는 `MarkerError::InvalidColorIndex { color_index }`로 매핑됩니다. 레거시 `color_index: u8` 필드는 0.8.0에서 제거되었습니다. 대신 `color: OverlayColor::Palette(n)`을 사용하세요.
- `MarkerShape::{Bubble, Dot, Flag}`: `Bubble`(기본값)은 둥근 캡슐 레이블, `Dot`은 앵커에 고정된 8×8 점, `Flag`는 간결한 패딩 직사각형 레이블입니다. 기하와 회피 규칙은 [레이아웃과 충돌 회피](#layout-and-collision-avoidance)를 참조하세요.
- `MarkerDetail { title: Option<String>, summary: Option<String>, lines: Vec<String> }`은 카드 텍스트를 보관합니다. `title`이 없으면 마커 `label`로 폴백하고, `summary`가 없으면 `lines`의 첫 항목을 사용합니다. 텍스트 항목이 하나 이상 있어야 합니다.

`ChartMarker::new(id, anchor, label)`은 `pane: PaneId(0)`, 기본 스타일, 세부 없음으로 마커를 생성하고 검증합니다. `with_pane`, `with_style`, `with_detail`이 해당 값을 붙이며 `validate()`는 모든 필드를 확인합니다.

## 검증 제한

| 규칙 | 제한 |
|---|---|
| 마커 ID | 목록 내 고유. 중복 ID는 `MarkerError::DuplicateId`로 실패합니다. |
| 버블 레이블 | 제어 문자 없는 비어 있지 않은 단일 줄 텍스트, 최대 32자. |
| 세부 제목 | 최대 64자. |
| 세부 요약 | 최대 120자. |
| 세부 줄 | 최대 8개 항목, 각 항목 최대 160자. |
| 색상 | `MarkerStyle::color`는 `OverlayColor::validate()`를 통과해야 합니다. `Palette(index)`는 `index < 8`이 필요하며 그렇지 않으면 `MarkerError::InvalidColorIndex { color_index }`; `Custom` RGBA는 항상 허용됩니다. |
| 앵커 숫자 | `time_ms`와 `price`는 유한해야 하며 그렇지 않으면 `MarkerError::NonFiniteAnchor`. |

`validate_markers(&[ChartMarker]) -> Result<(), MarkerError>`는 모든 마커를 검증하고 중복 ID를 거부하며 첫 오류를 반환합니다. 오류는 `MarkerTextField::{Label, Title, Summary, DetailLine}`과 `MarkerAnchorField::{TimeMs, Price}`를 통해 필드를 식별할 수 있습니다. `pane` 필드는 `validate_markers`로 검증되지 않습니다. `MarkerError`에 pane 배리언트가 추가되지 않으며, 레이아웃은 유효 레이아웃에서 사용할 수 없는 패널을 건너뜁니다.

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
| `marker_layout_stats()` | 가장 최근에 빌드된 씬의 `MarkerLayoutStats`를 반환합니다. 씬이 아직 빌드되지 않았으면 기본값입니다(GPUI `KLineChartView`). |
| `hovered_marker()` | 현재 호버 요약을 표시하는 마커 ID 또는 `None`. |
| `active_marker()` | 세부 카드가 고정된 마커 ID 또는 `None`. |
| `dismiss_marker_detail(cx)` | 고정된 세부 카드만 닫습니다. 고정된 마커가 없으면 `false`를 반환합니다. 마커 목록을 수정하지 않으며 호버 마커도 설정하지 않습니다. |

- 검증은 트랜잭션 방식입니다. 뷰는 상태를 건드리기 전에 전체 목록을 계산하고 검증하므로 마커 하나가 잘못되면 제출 전체가 거부됩니다.
- 뷰는 호스트 순서를 유지하며 ID를 재할당하거나 재정렬하지 않습니다.
- 성공한 제출은 씬 캐시를 무효화하고 다시 그리기를 요청하며 적절한 마커 이벤트를 발생시킵니다.

```rust
use klinegp::{ChartMarker, MarkerAnchor, MarkerDetail, MarkerId, MarkerShape, MarkerSide, MarkerStyle, OverlayColor, PaneId};

let marker = ChartMarker::new(
    MarkerId(1),
    MarkerAnchor::Bar {
        time_ms: 1_704_067_200_000.0,
        side: MarkerSide::Above,
    },
    "Earnings",
)
.expect("valid marker")
.with_pane(PaneId(1))
.with_style(MarkerStyle {
    color: OverlayColor::Palette(3),
    shape: MarkerShape::Flag,
})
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

`layout_marker_frame_panes(series, viewport, solved, axis_scales, markers, hovered, active)`는 유효한 모든 패널을 레이아웃합니다. `layout_marker_frame`과 `layout_marker_bubbles`는 `PaneId(0)`용 단일 패널 래퍼로 남아 있습니다. 모든 좌표는 씬 로컬 논리 픽셀입니다.

- **Bubble**(기본값): 12px 텍스트, 높이 22px, 좌우 패딩 8px, 모서리 반경 11px, 앵커까지 간격 8px, 리더 선 1px. 레이블은 앵커 x에 가운데 정렬되고 가로로 그리기 영역 안쪽 4px에 클램프됩니다. Above 상단은 `anchor.y - 8 - 22`, Below 상단은 `anchor.y + 8`입니다. Bubble은 레이블 모양이며 회피에 참여합니다.
- **Dot**: 앵커 투영 지점에 중심을 둔 고정 `8 × 8` 점(반지름 4)입니다. 텍스트도 리더도 그리지 않고 다른 모양을 회피하거나 밀어내지 않으며, 히트 직사각형은 점의 경계 상자입니다. `label`은 여전히 필요하며 세부 카드 제목 폴백으로 사용됩니다.
- **Flag**: 간결한 직사각형 레이블로 높이 18px, 좌우 패딩 6px, 모서리 반경 2px이며 앵커 x에 가운데 정렬되고 가로로 그리기 영역 안쪽 4px에 클램프됩니다. 같은 8px 간격과 Bubble과 동일한 1px 앵커-레이블 리더 선을 사용합니다. Flag는 레이블 모양이며 회피에 참여합니다.
- `klinegp-core`가 내보내는 기하 상수: `MARKER_DOT_DIAMETER` (8.0), `MARKER_FLAG_HEIGHT` (18.0), `MARKER_FLAG_PAD_X` (6.0), `MARKER_FLAG_RADIUS` (2.0), `MARKER_BUBBLE_HEIGHT` (22.0), `MARKER_BUBBLE_PAD_X` (8.0), `MARKER_BUBBLE_RADIUS` (11.0), `MARKER_ANCHOR_GAP` (8.0), `MARKER_STACK_GAP` (4.0), `MARKER_EDGE_MARGIN` (4.0), `MARKER_LEADER_WIDTH` (1.0).
- 회피는 `(pane, side)`별로 그룹화됩니다. 서로 다른 패널의 마커는 충돌하지 않으며 각 패널은 `Above`와 `Below` 그룹으로 나뉩니다. 레이블 모양(Bubble과 Flag)은 **호스트 목록 순서**대로 하나씩 배치됩니다. 직사각형이 이미 배치된 것과 교차하면, 그리기 영역의 4px 안쪽 여백을 넘거나 벗어날 때까지 앵커에서 멀리 밀려납니다. 같은 높이일 때 각 단계는 모양 자체의 높이에 `MARKER_STACK_GAP`을 더한 값입니다(Bubble 26px, Flag 22px). 높이가 섞인 경우 블로커의 바깥쪽 가장자리가 기준입니다. Above 상단 = `blocker.top - MARKER_STACK_GAP - own height`, Below 상단 = `blocker.bottom + MARKER_STACK_GAP`이며 이웃 사이에 최소 4px를 유지합니다. 공간이 없는 마커는 해당 프레임에서 건너뛰어지고(`no_slot`), 결코 반대쪽으로 뒤집히지 않으며 이미 배치된 모양을 이동시키지 않습니다. Dot은 다른 모양을 회피하지도 막지도 않으므로 점과 레이블이 겹칠 수 있습니다.
- `plot.width - 2 × 4px`보다 넓은 레이블은 건너뛰어지고 `too_wide`로 집계됩니다.
- `MarkerFrameLayout.bubbles`는 이름을 유지하며 배치된 모든 마커 모양을 담습니다. 유효 패널 순서, 각 패널 안에서는 호스트 목록 순서로 정렬됩니다(모양은 마커 순서를 바꾸지 않습니다). `hit_marker_bubble`은 이 목록을 역순으로 검색하므로 시각적으로 가장 위에 있는 모양이 선택됩니다. 히트 테스트는 최종 레이아웃을 사용하므로 그리기와 히트 직사각형이 어긋나지 않습니다.
- 프레임당 최대 하나의 세부 카드가 레이아웃됩니다. 활성 마커가 호버 마커보다 우선합니다. 카드는 소유 패널의 그리기 영역 안에 기존 규칙으로 배치되며(모양 오른쪽 14px, 공간이 없으면 왼쪽, 그다음 6px 여백으로 클램프), 강조/테두리 색상은 마커의 해석된 `OverlayColor`를 사용합니다. 텍스트 크기 산정과 잘림은 변경되지 않았습니다.
- 건너뛰기 사유는 프레임별이며 호스트 목록을 변경하지 않습니다. 마커별 우선순위: `unknown_pane`(패널이 유효 레이아웃에 없거나 기본 `PriceScale`이 없음) → `missing_bar`(Bar 앵커에 정확한 타임스탬프가 없음 / 데이터 누락) → `non_finite_anchor`(투영이 유한하지 않음) → `outside_plot`(앵커가 패널 그리기 영역 밖) → 레이블 모양에만: `too_wide` → `no_slot`.

## 레이아웃 통계

`MarkerLayoutStats`는 매 프레임 생성되어 `MarkerFrameLayout.stats`로 노출됩니다. `KLineChartView::marker_layout_stats()`는 가장 최근에 빌드된 씬의 통계를 반환합니다(씬이 없으면 기본값).

| 필드 | 의미 |
|---|---|
| `total` | 호스트 목록의 마커 수. |
| `placed` | 이번 프레임에 배치된 모양 수. |
| `skipped` | 이번 프레임에 건너뛴 마커 수. |
| `bubbles` / `dots` / `flags` | 모양별로 배치된 수. |
| `skipped_unknown_pane` | 유효 레이아웃에 없거나 기본 스케일이 없는 패널. |
| `skipped_missing_bar` | 정확한 타임스탬프가 없거나 데이터가 누락된 Bar 앵커. |
| `skipped_non_finite_anchor` | 투영/변환이 유한하지 않음(유한하지 않은 뷰포트 포함). |
| `skipped_outside_plot` | 앵커가 패널 그리기 영역 밖. 유한하고 0 이하인 `bar_width`도 여기로 분류됩니다. |
| `skipped_too_wide` | 레이블 모양이 그리기 영역 안쪽 여백이 허용하는 폭보다 넓음. |
| `skipped_no_slot` | 그리기 영역 안에 회피 위치가 없음. |
| `max_stack_depth` | 하나의 `(pane, side)`에 성공적으로 배치된 레이블 모양의 최대 수(첫 항목 포함). 레이블 모양이 없으면 0. 배치 수이며 충돌 체인 깊이에 대한 주장이 아닙니다. |

- 모든 프레임의 불변식: `total == placed + skipped`, `skipped == sum of skipped_* fields`, `placed == bubbles + dots + flags`.
- 생명주기: `layout_marker_frame*`은 통계를 `MarkerFrameLayout.stats`에 붙이고, `BuiltScene.marker_layout`이 씬과 함께 캐시합니다. `replace_markers`/`clear_markers`와 뷰포트 변경은 통계를 초기화하지 않으며 다음 성공한 prepaint 이후 갱신됩니다. 씬 캐시를 지우는 레이아웃 변경은 씬이 다시 빌드될 때까지 기본값을 반환합니다.

## 인터랙션

- `MarkerDetail`이 있는 마커만 인터랙티브합니다. 세부가 없는 마커는 그리지만 호버와 클릭을 무시합니다.
- 인터랙티브한 배치 마커를 호버하면 요약 카드가 표시됩니다. 히트 직사각형은 최종 모양 직사각형입니다(Dot은 점의 경계 상자). 왼쪽 클릭으로 마커를 고정하고 제목, 요약, 모든 세부 줄을 포함한 전체 카드를 엽니다.
- 다른 인터랙티브한 마커를 클릭하면 고정 대상이 전환됩니다. 현재 고정된 마커를 클릭하면 고정이 해제되고 호버로 돌아갑니다.
- 카드 안의 클릭은 소비되어 카드를 열어 둡니다. 바깥 클릭 또는 `Escape`는 고정 카드를 닫습니다.
- 마커 카드가 표시되는 동안 OHLC 툴팁이 억제되며, 카드가 닫히면 원래 `TooltipFormatter`가 복귀합니다.
- 포인터 이탈 또는 포커스 상실은 호버만 지우고 고정된 마커는 유지합니다.
- 마커가 제거되거나 세부를 잃거나 그릴 수 없게 되면(건너뜀, 화면 밖, 슬롯 없음) 호스트 목록을 다시 쓰지 않고 잘못된 호버/고정 상태를 지웁니다.
- **키보드 탐색**(GPUI): `HotkeyAction::PreviousMarker`와 `HotkeyAction::NextMarker`는 수정자 없는 키 중 기본적으로 `[`와 `]`에 바인딩됩니다. 탐색 가능한 집합은 현재 레이아웃에 배치된(모든 모양, 모든 패널) 마커 중 `MarkerDetail`을 가진 마커입니다. 앵커 시간 오름차순으로 정렬하고 동률은 호스트 목록 순서를 따르며 양 끝에서 순환합니다. 활성 마커가 집합 안에 있으면 Previous/Next가 이웃으로 이동하고, 없으면(또는 활성 마커가 오래되었거나 집합에 없으면) Next는 첫 항목, Previous는 마지막 항목을 선택합니다. 선택은 `active_marker`를 설정하고 `hovered_marker`를 지우며 기존 `MarkerInteractionChanged` 이벤트를 한 번 발생시킵니다. 히스토리를 쓰거나 뷰포트, Overlay를 변경하지 않습니다. 대상이 없으면 키는 소비되지 않습니다. 고정 카드는 기존 카드/입력 양보 규칙(`marker_cards_allowed`)을 따릅니다. [인터랙션과 단축키](interaction.md)를 참조하세요.

## 저장소: `marker_store`

`klinegp::marker_store`(`klinegp` 크레이트 루트에서도 재내보내기됨)는 전체 마커 목록을 버전이 있는 JSON으로 변환하고 되돌립니다. 순수 코덱입니다: 파일 I/O를 하지 않고 자동으로 로드하지 않으며 뷰의 `replace_markers`를 호출하지 않습니다.

- `MARKER_FORMAT_VERSION = 1`; 문서는 `{"version":1,"markers":[...]}`이며 각 `ChartMarker`마다 `id`, `pane`, `anchor`, `label`, `style`, `detail` 필드를 가진 객체 하나입니다. JSON 형태: 앵커 `{"bar":{"time_ms":...,"side":"above"}}` 또는 `{"point":{"time_ms":...,"price":...,"side":"below"}}`; 스타일 `{"color":{"palette":2},"shape":"bubble"}` 또는 `{"color":{"custom":{"r":...,"g":...,"b":...,"a":...}},"shape":"dot"}`; side와 shape는 snake_case(`above`/`below`, `bubble`/`dot`/`flag`)를 사용합니다.
- 공개 API: `MarkerEnvelope { version: u32, markers: Vec<ChartMarker> }`와 `new`, `validate`, `serialize_markers(&[ChartMarker]) -> Result<String, MarkerEnvelopeError>`, `deserialize_markers(&str) -> Result<Vec<ChartMarker>, MarkerEnvelopeError>`.
- `MarkerEnvelopeError::{Json(serde_json::Error), UnsupportedVersion { found, expected }, InvalidMarker { index, source }, DuplicateId { index, id }}`; `index`는 `markers`의 0 기반 위치입니다.
- 엄격성: `version == 1`만 허용됩니다(`0`과 `2+`는 `UnsupportedVersion` 반환). 알 수 없는 필드는 모든 수준(봉투, 마커, 스타일, 세부, `MarkerAnchor` 페이로드 내부)에서 거부되고, 알 수 없는 enum 레이블과 누락된 필드도 거부됩니다. 검증은 `overlay_store`와 같은 방식입니다: 버전을 먼저 확인한 뒤 `markers`를 한 번 통과하며 0 기반 인덱스의 마커를 검증하고 그 ID를 이전 항목과 비교합니다. 첫 실패가 이깁니다(`InvalidMarker { index, source }` 또는 뒤 항목의 `DuplicateId { index, id }`). `serialize_markers`는 먼저 검증하며, 실패하면 `Err`를 반환하고 부분 목록이나 JSON을 남기지 않습니다.
- `marker_store` v1은 이전 버전에서 이전할 것이 없는 새 형식입니다. `overlay_store` v1/v2는 변경되지 않았고, `workspace_store`는 v2를 쓰며 v1도 계속 읽습니다. 마커는 작업 영역 스냅샷에 포함되지 않습니다.

## 양보 규칙

마커 인터랙션은 우선순위가 더 높은 인터랙션에 양보합니다:

- 활성 그리기 도구, Overlay 객체 또는 핸들, 활성 그리기 또는 드래그 세션.
- 패널 사이 구분선 드래그, 열린 매개변수 대화상자, Overlay 스타일 패널.
- 펼쳐진 그룹 도구 모음 메뉴.

이 중 하나라도 활성이면 호버가 지워지고 클릭은 일반 히트 테스트 경로로 전달됩니다. 매개변수 대화상자와 스타일 패널의 hex 입력은 단축키보다 먼저 키보드 입력을 소비하므로 활성인 동안에는 `[`/`]`이 탐색하지 않습니다. 그룹 도구 모음 메뉴가 펼쳐진 경우에도 대상이 있으면 마커 탐색이 활성 마커를 선택하지만, `marker_cards_allowed`가 거짓인 동안(매개변수 대화상자, 그룹 메뉴, 스타일 패널이 열림) 고정 카드는 숨겨진 채로 유지되며 이는 기존 카드 양보 규칙과 일치합니다.

## 이벤트

마커 변경은 두 `ChartEvent` 배리언트로 보고됩니다:

- `MarkersChanged { markers: Vec<ChartMarker> }`는 `replace_markers` 또는 `clear_markers`가 실제로 목록을 변경할 때 발생합니다. 페이로드는 새 필드(`pane`, `style.color`, `style.shape`)를 담습니다.
- `MarkerInteractionChanged { hovered_marker: Option<MarkerId>, active_marker: Option<MarkerId> }`는 호버 또는 고정 상태가 바뀔 때 발생하며 키보드 탐색도 포함합니다.

페이로드, 디스패치 순서, 구독 API는 [이벤트](events.md)를 참조하세요. `replace_markers`를 한 번도 호출하지 않은 호스트는 마커 이벤트를 받지 않습니다. 연결 그룹은 마커, 활성 마커, 카드를 교환하지 않습니다.

## 제한

- 마커는 읽기 전용입니다. 차트에서 마커를 생성, 편집, 드래그, 삭제할 수 없습니다.
- 마커는 유효 레이아웃의 모든 패널을 대상으로 할 수 있지만 앵커는 해당 패널의 기본 가격 축만 사용합니다. 보조 Y 축은 마커 앵커로 사용되지 않습니다. 다른 패널을 최대화하여 숨겨진 패널은 해당 프레임에서 건너뛰어집니다.
- 내장 모양 세 가지(`Bubble`, `Dot`, `Flag`)만 사용할 수 있습니다. 사용자 정의 모양, 아이콘, 이미지, 리치 텍스트, 애니메이션은 없으며 Dot은 의도적으로 레이블 텍스트를 그리지 않습니다.
- 색상은 8색 `series_palette`용 `OverlayColor::Palette(index)` 또는 `OverlayColor::Custom(Color)` RGBA입니다.
- 키보드 탐색(`[`/`]`), 호버 요약 카드, 고정 세부 카드는 GPUI 전용입니다. TUI는 호버 요약 카드를 그리지 않고 마커 호버 상태를 추적하며, 고정 세부 카드, 키보드 마커 탐색, `ChartLinkGroup` 연결이 없습니다([터미널 TUI](terminal.md) 참조). Tab 포커스, 마커별 접근성 의미, 프로그래밍 방식 열기/선택 API는 없습니다.
- 마커는 `overlay_store` 또는 `workspace_store`에 기록되지 않습니다. `Series`가 바뀌면 호스트가 시간 의미에 따라 마커를 다시 제출해야 하며 오래된 앵커는 해당 프레임에서 건너뛰어집니다. 영속화가 필요하면 `marker_store`(호스트 측)를 사용하세요.
- 카드 텍스트는 추정 너비와 잘림을 사용하며 스크롤하지 않습니다. 밀도가 높은 마커는 그리기 영역 가장자리에서 건너뛰어질 수 있습니다.

## 관련 링크

- [이벤트](events.md) — 16가지 차트 이벤트와 마커 이벤트 디스패치 방법.
- [드로잉과 오버레이](overlays.md) — 읽기 전용 마커와 별개인 사용자 그리기 객체.
- [기능](capabilities.md) — 전체 기능 표면과 전역 경계.
- [View API 빠른 참조](api-view.md) — `KLineChartView`의 그룹별 마커 메서드와 `marker_layout_stats()`.
- [인터랙션과 단축키](interaction.md) — 기본 `[`/`]` 바인딩과 `ChartLinkGroup` 연결.
