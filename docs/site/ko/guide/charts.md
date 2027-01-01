---
title: 차트와 패널
description: 차트 스타일, 다중 패널 레이아웃, 마지막 가격선, 십자선 툴팁, LOD 렌더링 임계값을 설명합니다.
---

# 차트와 패널

이 페이지는 메인 가격 패널이 무엇을 그리고 차트가 어떻게 패널로 분할되는지 설명합니다: 6가지 `ChartStyle` 모양, `ChartLayout`과 `Pane` 설정, 선택적 마지막 가격선, 십자선과 그 OHLC 툴팁, 그리고 대규모 시리즈의 응답성을 유지하는 세부 단계(LOD) 임계값입니다. 데이터, 지표, 축 스케일은 각각 별도 가이드가 있으며 페이지 끝의 관련 링크를 참조하세요.

## 차트 스타일

`ChartStyle`은 메인 시리즈를 그리는 방식을 선택합니다. 메인 캔들 시리즈에만 영향을 주며, 지표 출력, 축, 거래량 패널, 기저 데이터는 바뀌지 않습니다. `ChartStyle::CandleSolid`가 기본값이며 기존 렌더링과 일치합니다.

| 스타일 | 그리기 |
|---|---|
| `ChartStyle::CandleSolid` | 전체 높이 심지가 있는 실체 캔들. 기본값. |
| `ChartStyle::CandleStroke` | 모든 캔들이 중공 외곽선이고 위아래 심지를 몸통 주위에 분리해 그립니다. |
| `ChartStyle::CandleUpStroke` | 상승 캔들(`close > open`)은 중공, 나머지는 실체. |
| `ChartStyle::CandleDownStroke` | 하락 캔들(`close < open`)은 중공, 나머지는 실체. |
| `ChartStyle::Ohlc` | 고가-저가 세로 막대에 왼쪽 시가 틱과 오른쪽 종가 틱을 더한 형태이며 몸통 채우기가 없습니다. |
| `ChartStyle::Area` | 종가 폴리라인과 그리기 영역 하단까지의 반투명 채우기. 고립된 단일 점은 작은 점으로 그립니다. |

- 색상은 테마에서 가져옵니다: `close >= open`은 `Theme::up`(보합 바는 상승으로 처리), 그 밖에는 `Theme::down`을 사용하며, `Area`는 선에 `Theme::series_palette[0]`을 사용합니다. 별도의 테두리, 심지, 보합 바, 그라디언트 설정은 없습니다.
- `ChartStyle::ALL`은 6가지 스타일을 고정 순서로 나열합니다: 실체, 전체 중공, 상승 중공, 하락 중공, OHLC, 영역.
- `ChartStyle::as_str()`는 안정적인 snake_case 이름(`candle_solid`, `candle_stroke`, `candle_up_stroke`, `candle_down_stroke`, `ohlc`, `area`)을 반환하며 직렬화 형식과 동일해 호스트 표시나 영속화에 쓸 수 있습니다.
- 런타임에 `chart_style()`은 현재 스타일을 읽고 `set_chart_style(style, cx) -> bool`은 전환합니다. 실제 변경은 씬 캐시를 무효화하고 다시 그리기를 요청할 뿐이며 데이터나 뷰포트를 건드리지 않습니다. `ChartConfig.chart_style`은 초기 스타일을 설정합니다.

## 패널과 레이아웃

`ChartLayout { panes, x_axis_height, y_axis_width, gap }`은 위에서 아래로 쌓이는 패널과 공유 하단 시간축, 외부 가격축 너비, 패널 사이의 간격을 기술합니다. 레이아웃 해석은 순수 함수이며 panic하지 않고 퇴화한 공간은 0으로 클램프합니다.

| 상수 | 기본값 | 의미 |
|---|---|---|
| `DEFAULT_TIME_AXIS_HEIGHT` | 28.0 | 하단 공유 시간축 높이, 논리 px. |
| `DEFAULT_PRICE_AXIS_WIDTH` | 76.0 | 각 외부 가격축의 너비, 논리 px. |
| `DEFAULT_PANE_GAP` | 0.0 | 인접 패널 사이의 간격, 논리 px. |
| `MIN_PANE_HEIGHT` | 60.0 | 각 패널의 최소 높이, 논리 px. |
| `DIVIDER_HIT_TOLERANCE` | 4.0 | 구분선 히트 영역의 반높이, 논리 px. |

- `Pane { id: PaneId, kind: PaneKind, height_ratio, y_axes, indicators }`는 패널 ID, 의미 종류, 정규화 전 높이 가중치, 가격축, 표시하는 지표 인스턴스 ID(범례 순)를 보관합니다.
- `PaneKind`에는 세 배리언트가 있습니다: `Main`(캔들과 메인 차트 지표), `Volume`(거래량 하위 패널), `Indicator(IndicatorId)`(해당 인스턴스에 묶인 지표 하위 패널). `PaneId`는 0 기반의 불투명 식별자입니다. 초기 레이아웃은 순서대로 할당하고, 런타임에 생성된 패널은 현재 최대 id의 checked +1을 취하며, 패널을 삭제해도 나머지는 다시 번호가 매겨지지 않습니다.
- `ChartLayout::analysis_default()`는 높이 비율 `[0.52, 0.16, 0.16, 0.16]`의 4패널 분석 레이아웃을 만듭니다: `PaneId(0)`은 MA20/MA60에 바인딩된 `Main`, `PaneId(1)`은 VOL에 바인딩된 `Volume`, `PaneId(2)`는 MACD 패널, `PaneId(3)`은 RSI 패널입니다. 모든 패널은 단일 `YAxis::right_linear()` 축을 사용합니다.
- `ChartLayout::single_main()`은 비율 1.0이고 지표가 없는 단일 `Main` 패널을 만듭니다. `ChartConfig::single_pane()`은 빈 지표 목록과 함께 이를 사용합니다.
- 구분선 드래그: 두 패널 경계에서 `DIVIDER_HIT_TOLERANCE`(4.0 논리 px) 이내로 누르면 드래그가 시작되며 인접한 두 패널의 높이 비율만 조정합니다. 각 패널은 최소 `MIN_PANE_HEIGHT`(60 논리 px)를 유지하고, 두 패널의 합산 높이가 너무 작으면 균등 분할합니다.
- 뷰는 `layout()`, `solved_layout()`(가장 최근 프레임에서 해석된 레이아웃, 첫 페인트 전에는 `None`), `resizing_divider()`(현재 드래그 중인 구분선 인덱스)를 노출합니다.
- 런타임 패널: `create_indicator_pane(key, PaneInsert, cx)`와 `create_registered_indicator_pane(key, PaneInsert, cx)`는 지표 패널과 그 인스턴스를 원자적으로 추가합니다. `PaneInsert::After(PaneId)`는 기존 패널 뒤에 삽입하고 대상이 알 수 없으면 아무것도 변경하지 않고 실패합니다. `PaneInsert::End`는 전체 레이아웃 끝에 추가합니다. 새 패널은 기본 높이 비율 0.16과 단일 오른쪽 선형 축을 가지며 기존 비율은 그대로 유지되고, 검증 실패 시 빈 패널도 지표 집합·레이아웃·캐시 변경도 남지 않습니다.
- 패널 id는 안정적입니다. 초기 레이아웃은 순서대로 할당하고 런타임 생성 패널은 현재 최대 id의 checked +1을 취하며, 패널 삭제는 나머지를 다시 번호 매기지 않습니다. `remove_pane(pane, cx)`는 메인이 아닌 패널과 그 지표를 제거합니다(메인 패널은 거부). `remove_indicator`는 비메인 패널의 마지막 지표가 사라지면 여전히 그 패널을 자동 제거합니다. 최대화된 패널을 삭제하는 경우(이 자동 제거 포함) 먼저 전체 레이아웃을 복원합니다.
- `set_pane_height_ratio(pane, ratio, cx)`는 구성된 높이 가중치만 변경합니다(유한, `> 0`). 지오메트리를 다시 풀거나 상호작용을 초기화하지 않습니다. `set_pane_maximized(pane, cx)` / `maximized_pane()`는 한 패널을 최대화하거나 `None`으로 전체 레이아웃을 복원합니다. 임시 단일 패널 레이아웃만 풀기 때문에 `layout()`은 전체 구성을 유지합니다. 숨겨진 패널의 `visible_range`, 픽셀 변환, `y_axis_layouts`, `axis_scales`, `price_scale`은 `None`을 반환하고 `x_axis`는 최대화된 패널의 하단을 따릅니다.
- 다른 패널을 최대화해 메인 패널이 숨겨지면 메인 패널의 Overlay, 메인 패널의 이벤트 마커, 마커 상세 카드, 마지막 가격선/버블은 그리지 않고 히트 테스트도 하지 않습니다(`overlay_hit_at`와 `overlay_handle_rects`는 빈 값을 반환하고, 활성 Overlay 도구도 지표 패널에서 그리기를 시작할 수 없습니다). `pane`이 최대화된 패널인 마커는 그 패널의 그리기 영역에 레이아웃되고 히트 테스트되며, 메인 패널을 복원하거나 최대화를 취소하면 해당 레이어가 재구성됩니다.
- `PanesChanged`는 구성된 레이아웃이 실제로 바뀌었을 때 발생합니다: 패널 개수 또는 순서, 임의 패널의 `id`, `kind`, `height_ratio`, 또는 최대화된 패널. 페이로드는 최대화 중에도 전체 구성 레이아웃을 전달하고 `maximized`를 별도로 보고하며, `y_axes` 또는 `indicators`만의 변화는 무시됩니다. `set_pane_height_ratio`는 성공 시 발생시키고, 패널 생성/제거, `set_pane_maximized`, `remove_indicator`가 패널을 제거할 때, 구분선 드래그 종료 시 비율이 바뀐 경우에도 발생시킵니다.
- 구분선 드래그 중에는 `PanesChanged`를 발생시키지 않습니다. 사용자의 놓음, 드래그를 끝내는 마우스 이탈, 포커스 상실 시 비율이 실제로 바뀐 경우에만 먼저 `PanesChanged`를 발생시키고 이어서 정확히 한 번의 `PaneDividerDragged`를 발생시킵니다(`divider_index`는 `resizing_divider()`와 일치하고 좌우는 드래그 시작 시 인접한 패널 id). 이동 없는 놓음은 `PaneDividerDragged`만 발생시킵니다. 프로그램적 종료나 취소는 `PaneDividerDragged`를 발생시키지 않습니다(드래그 중 비율 변경은 이후 또는 즉시 `PanesChanged`에 나타날 수 있습니다).

`ChartConfig.responsive_price_axis`(기본값 `false`)는 뷰포트 너비가 1280 논리 px 미만일 때 가격축을 컴팩트 스타일로 전환합니다. 56 px 축 너비와 더 작은 눈금 및 버블 텍스트를 포함합니다. 설정된 `layout.y_axis_width`는 와이드 스크린 기준값으로 남습니다. 정확한 임계값과 크기는 [설정과 레이아웃](api-config.md)을 참조하세요.

## 마지막 가격선

`ChartConfig.show_last_price_line`의 기본값은 `false`입니다. 활성화하면 메인 패널이 최신 종가에 가로 대시 선을 그리고 오른쪽 가격축에 같은 색의 레이블을 표시합니다.

- 선은 마지막 바의 종가를 따라가며 `push_tick`과 `set_data`로 갱신됩니다. 가격이 표시 범위를 벗어나면 가장자리로 클램프되지 않고 선과 레이블이 모두 숨겨집니다.
- 이는 그리기 영역 위에 그려지는 표시용 기본 요소이며 편집 가능한 Overlay가 아닙니다. Overlay 목록에 없고 선택, 드래그, 스타일 변경, 삭제가 불가능합니다.
- 레이블 버블의 오른쪽 끝은 가격축 오른쪽 끝에 맞춰지고 너비는 축 너비보다 작아지지 않습니다. 축이 너무 좁으면 버블이 왼쪽으로 메인 플롯 안까지 확장됩니다. 너비는 후행 0을 접기 전 예약 텍스트로 추정하므로 같은 값 범위 안에서 틱마다 흔들리지 않습니다.
- 버블과 세로로 교차하는 가격축 눈금 레이블은 그리지 않으므로 버블에 일부만 있거나 중복된 값이 나타나지 않습니다.

## 십자선과 툴팁

포인터를 움직이면 십자선이 갱신되고 가장 가까운 바에 스냅하며 `CrosshairChanged`를 발생시킵니다. 바에 호버하면 OHLC 툴팁이 표시되며 기본값은 7줄입니다.

- `TooltipFormatter`는 툴팁 줄 텍스트와 줄 수만 대체하며 십자선, 축 버블, 히트한 패널, 데이터, 뷰포트는 바꾸지 않습니다.
- 포매터는 최대 `MAX_TOOLTIP_LINES = 32`줄을 반환할 수 있으며 초과분은 앞 32줄로 잘립니다. 빈 목록을 반환하면 툴팁이 숨겨집니다. 유지된 줄 중 하나라도 공백만 있거나 제어 문자(줄바꿈이나 탭 포함)를 포함하면 전체 결과가 내장 7줄로 폴백합니다.
- 이벤트 마커의 고정 상세 카드가 표시되는 동안 OHLC 툴팁은 억제되며, 카드를 닫으면 원래 `TooltipFormatter` 동작이 복원됩니다.

## LOD와 대규모 데이터

`LodLevel`은 `bar_width`(바당 논리 px)로 그리기 전략을 선택합니다. `decide_lod(bar_width)`는 값을 레벨로 매핑하며 NaN, 음수, 0은 `Column`이 됩니다.

| 레벨 | `bar_width`(논리 px/bar) | 그리기 |
|---|---|---|
| `LodLevel::Full` | `>= 3.0` | 바당 실체 Quad와 심지 Line. |
| `LodLevel::Thin` | `[1.5, 3.0)` | 1px 실체와 심지. |
| `LodLevel::Line` | `[0.6, 1.5)` | 고가-저가 세로선만. |
| `LodLevel::Column` | `< 0.6`(NaN, 음수 또는 0 포함) | 픽셀 열별로 집계하고 열당 세로선 하나. |

- `ChartStyle` 폴백: `Area`를 제외한 모든 스타일은 `Thin`에서 얇은 실체로 폴백하고, 모든 스타일이 `Line`과 `Column`에서 고가-저가 세로선 또는 픽셀 열 집계로 폴백합니다.
- `Area`는 `Full`과 `Thin`에서 종가 폴리라인과 채우기를 그리고, `Line`과 `Column`에서는 같은 고밀도 폴백을 사용해 고밀도에서 바마다 외곽선이나 채우기 비용을 치르지 않습니다.
- `Series`는 확정 바에 대해 `64-bar` 블록 요약(전체 극값과 블록별 최소/최대/시가/종가)을 유지하며, 지표 증분 동기화와 정확한 열 집계와 함께 대규모 시리즈를 빠르게 유지합니다. 고정 작업 부하와 게이트는 [성능](performance.md)을 참조하세요.

## 예제: 초기 스타일, 런타임 전환과 조회

`ChartConfig`에서 초기 모양을 설정한 다음 뷰가 생긴 뒤 런타임에 전환합니다:

```rust
let config = ChartConfig {
    chart_style: ChartStyle::CandleStroke,
    show_last_price_line: true,
    ..ChartConfig::default()
};
// Switch styles at runtime: only the scene cache is invalidated and a repaint requested.
view.set_chart_style(ChartStyle::Ohlc, cx);
```

`chart_style()`은 현재 값을 반환하고 `set_chart_style`은 스타일이 바뀌지 않으면 `false`를 반환합니다. 두 호출 모두 데이터, 지표, Overlay, 뷰포트를 변경하지 않습니다. 패널 기하는 `layout()`과 `solved_layout()`으로, 구분선 드래그는 `resizing_divider()`로 조회할 수 있습니다.

## 제한

- 캔들 색상은 `Theme::up`과 `Theme::down`, `Area`는 `Theme::series_palette[0]`으로 고정됩니다. 별도의 테두리, 심지, 보합 바, 그라디언트 설정은 없습니다.
- 마지막 가격선은 표시 전용입니다. Overlay가 아니고 편집할 수 없으며 최신 가격이 표시 축 범위를 벗어나면 사라집니다.
- 패널 최소 높이는 60 논리 px입니다. 사용 가능한 높이가 너무 작으면 panic 대신 균등 분할로 퇴화합니다.
- 마커 상세 카드가 고정되어 있는 동안 OHLC 툴팁이 억제됩니다.

## 관련 링크

- [설정과 레이아웃](api-config.md) — `chart_style`, `show_last_price_line`, `layout`, `single_pane`을 포함한 `ChartConfig` 필드.
- [축과 서식](axes-and-formatting.md) — `YAxis`, 가격 스케일 모드, 레이블 포매터.
- [테마와 화면 표시](theming.md) — 캔들, 영역 채우기, 마지막 가격선을 색칠하는 테마 토큰.
- [성능](performance.md) — LOD 단계, 64-bar 블록 요약, 회귀 게이트.
- [드로잉과 오버레이](overlays.md) — 마지막 가격선과 편집 가능한 Overlay의 차이.
- [View API 빠른 참조](api-view.md) — 레이아웃, 스타일, 내보내기 조회의 전체 메서드 목록.
