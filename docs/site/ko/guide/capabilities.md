---
title: 기능
description: KLineGP 0.1.0의 데이터 로드, 차트 스타일, 지표, Overlay, 축, 이벤트, 영속성 및 알려진 한계.
---

# 기능

이 페이지에서는 KLineGP `0.1.0`의 공개 API와 다음 0.2.0 릴리스(crates.io에 아직 게시되지 않음)를 위해 `main`에 있는 읽기 전용 이벤트 마커 계층을 설명합니다. 설치와 첫 창은 [시작하기](getting-started.md)부터 보고, 연결 세부 사항은 [임베딩](embedding.md)을 참고하세요.

## 데이터 및 로드

- **`Series`**는 마감된 바, 형성 중인 바, 선택적 거래대금 보조 열, 자체 스케일링 요약을 보관합니다.
- **`Period`**는 9개 고정 주기 — `1m`, `5m`, `15m`, `30m`, `1h`, `4h`, `1d`, `1w`, `1M` — 를 제공하며 모든 시간은 UTC 밀리초입니다.
- **`DataLoader`**는 요청 티켓과 세대를 사용해 오래된 응답을 거부하는 비동기 기록 로드를 수행합니다. 뷰가 왼쪽 경계에 가까워지면 자동으로 이전 페이지를 요청하고 로드 중, 실패, 재시도 상태를 노출하며 심볼과 주기 전환을 지원합니다.
- **`push_tick`**은 호스트가 푸시한 틱을 형성 중인 바에 병합하거나 새 바를 시작합니다. 틱을 주기 버킷에 맞추는 책임은 업스트림 피드에 있습니다.
- 모든 시장 데이터는 호스트가 제공하며 라이브러리에는 시장 데이터 피드가 없습니다. 아래의 “알려진 한계”를 참고하세요.

## 차트, 지표 및 그리기

- 6가지 메인 차트 스타일: `CandleSolid`, `CandleStroke`, `CandleUpStroke`, `CandleDownStroke`, `Ohlc`, `Area`. `KLineChartView::set_chart_style`로 런타임에 전환합니다.
- `ChartConfig::default()`는 4패널 분석 레이아웃(메인 차트, 거래량, MACD, RSI)을 사용합니다. `ChartConfig::single_pane()`은 단일 패널로 전환합니다. 패널은 구분선 드래그, 범례에서 지표 출력 전환, 지표 매개변수 대화상자를 지원합니다.
- `ChartConfig::show_last_price_line`(기본값 꺼짐)은 최신 종가에 가로 점선을 그리고 오른쪽 축에 일치하는 가격 태그를 표시합니다. `push_tick`과 `set_data` 업데이트를 따르며 가격이 표시 범위를 벗어나면 숨겨집니다. 편집 가능한 Overlay가 아닌 표시용 기본 요소입니다.
- 27개 내장 지표: `Ma`, `Ema`, `Vol`, `Macd`, `Boll`, `Kdj`, `Rsi`, `Sma`, `Bbi`, `Bias`, `Brar`, `Cci`, `Dmi`, `Cr`, `Psy`, `Dma`, `Trix`, `Obv`, `Vr`, `Wr`, `Mtm`, `Sar`, `Ao`, `Roc`, `Pvt`, `Emv`, `Avp`. 출력 기본 요소는 선, 히스토그램, 원입니다.
- 18개 내장 Overlay: `TrendLine`, `Ray`, `HorizontalLine`, `VerticalLine`, `Rect`, `Fibonacci`, `FibRetracement`, `HorizontalRay`, `HorizontalSegment`, `VerticalRay`, `VerticalSegment`, `StraightLine`, `PriceLine`, `ParallelChannel`, `ParallelStraightLine`, `Brush`, `SimpleAnnotation`, `SimpleTag`.
- Overlay는 데이터 좌표 앵커를 사용하며 생성, 히트 테스트, 선택, 객체 전체 드래그, 앵커 편집, 스냅, 잠금, 표시 여부, 런타임 스타일 변경, 구성 가능한 도구 모음을 지원합니다. `ParallelChannel`과 `ParallelStraightLine`은 세 개의 앵커를 순서대로 받습니다. 처음 두 개가 방향을 정하고 세 번째가 평행선을 배치합니다. `style.fill = true`이면 채널이 메인 플롯에 맞게 잘린 반투명 밴드로 채워집니다. `Brush`는 1~1024개의 자유 그리기 앵커를 하나의 객체로 유지합니다. `SimpleAnnotation`과 `SimpleTag`는 최대 160자의 단일 줄 텍스트를 지원하는 단일 앵커 텍스트 도구입니다.
- 선택 사항이며 기본값은 꺼져 있습니다: 선택된 Overlay 스타일 패널(`ChartConfig::overlay_style_editor`)과 18개 그리기 도구를 4개 드롭다운 그룹으로 묶는 그룹형 도구 모음(`ChartConfig::overlay_toolbar_groups`). 기본값은 계속 플랫 고정 도구 모음입니다.
- `klinegp::overlay_store`는 Overlay를 버전이 지정된 JSON으로 저장하고 복원합니다. `serialize_overlays` / `deserialize_overlays`는 `OVERLAY_FORMAT_VERSION`(1)을 강제하고 각 Overlay를 검증하며 알 수 없는 버전과 중복 id를 거부합니다.

## 축, 표시 및 호스트 통합

- 단일 패널에서 여러 개의 독립 Y축을 정의할 수 있습니다: 왼쪽/오른쪽 배치, 반전, 고정 범위, 축별 지표 바인딩, 독립 자동 스케일링, 축별 좌표 변환.
- 중국어/영어로 현지화된 UI 텍스트(`Locale`), 다크 및 라이트 테마, `ThemeOverrides`를 통한 부분 토큰 재정의와 초기화, 표시 정밀도, 천 단위 구분, 시간대 오프셋 옵션.
- 가격축과 시간축 눈금용으로 주입할 수 있는 `AxisTickFormatters`와 OHLC 툴팁 내용용 `TooltipFormatter`, 그리고 `AxisLayoutOptions`의 런타임 축 크기 및 패널 간격 옵션.
- **이벤트 마커(미출시, 0.2.0 대상):** 선택적 읽기 전용 마커 계층이 호스트가 소유한 `ChartMarker` 데이터를 메인 가격 패널에 그립니다. `MarkerAnchor::Bar`는 텍스트 버블을 바의 고가/저가에 `MarkerSide::Above` 또는 `MarkerSide::Below` 쪽으로 앵커링하고, `MarkerAnchor::Point`는 정확한 시간/가격 지점에 앵커링합니다. 같은 쪽 버블은 호스트 순서대로 결정적으로 배치되며 공간이 남지 않으면 해당 프레임에서 건너뜁니다.
- 호스트는 `KLineChartView::replace_markers`로 전체 목록을 제출하고(`ChartMarker::validate` / `validate_markers`를 통한 트랜잭션 방식 검증, 동일한 목록이면 아무것도 변경하지 않음), `clear_markers`로 철회하며, `markers()`로 호스트 순서대로 다시 읽습니다. `MarkerDetail`이 있는 마커에 호버하면 요약 카드가 표시되고, 왼쪽 클릭하면 전체 상세 카드가 고정되며, 바깥쪽 클릭이나 Escape로 닫힙니다. 마커 카드가 표시되는 동안 OHLC 툴팁이 억제되고 카드가 닫히면 원래 `TooltipFormatter`가 돌아옵니다. 마커는 순수 표시 데이터이며 `Overlay`, 그리기 도구 모음, `overlay_store`와 분리되어 있고 매수/매도, 주문, 전략적 의미가 없습니다. 새 타입과 헬퍼는 `klinegp::core`에서 내보내고 `klinegp` 파사드 루트에서 다시 내보냅니다.
- `ChartEvent`와 `ChartEventListener`는 일곱 가지 상태 변경을 다룹니다: 표시 범위(`VisibleRangeChanged`), 십자선(`CrosshairChanged`), Overlay 목록(`OverlaysChanged`), 현재 선택(`SelectionChanged`), 활성 그리기 도구(`OverlayToolChanged`), 마커 목록(`MarkersChanged`), 마커 상호작용(`MarkerInteractionChanged`). 기존 다섯 가지는 상대 순서를 유지하고, 두 마커 이벤트는 그 순서대로 `OverlayToolChanged` 뒤에 추가됩니다. 새 리스너의 기준 상태는 현재 상태입니다(과거 이력은 재생되지 않음).
- `HotkeyKey`, `HotkeyAction`, `HotkeyBinding`, `HotkeyBindings`는 포커스된 차트 내에서 키 재정의, 기본 키 비활성화, 미리 정의된 차트 동작 실행을 지원합니다. `ChartConfig.hotkeys`가 기본값을 제공하며 `hotkeys()`와 `set_hotkeys()`가 런타임에 바인딩을 교체합니다.
- `KLineChartView::export_svg`는 창 스크린샷에 의존하지 않고 해석된 씬을 SVG 문자열로 내보냅니다.
- 기본 접근성: Tab 포커스 이동, 키보드 조작, `accessibility_summary()` 텍스트.

## 대용량 데이터와 성능

- 4단계 LOD, Series 64-bar 블록 요약, 증분 지표 동기화, 정확한 열 집계가 10만~100만 바의 상호작용과 전체 보기 렌더링을 지원합니다.
- 측정 방법론, 워크로드, 한계는 [성능](performance.md)에 있으며 이 페이지에서는 벤치마크 표를 반복하지 않습니다.

## 컴파일 타임 Rust 사용자 정의 지표

호스트 자체 Rust 크레이트에서 사용자 정의 지표를 구현하고 컴파일합니다. `IndicatorDefinition`은 안정적인 id, 표시 이름, 매개변수 메타데이터, 매개변수화된 `build` 팩토리를 제공합니다. `Indicator` / `IndicatorState`는 출력 메타데이터, 워밍업 길이, 증분 `step`, 상수 크기 `snapshot`을 제공합니다. `Indicator::recompute_all`에는 빈 상태에서 같은 상태 기계를 재생하는 기본 구현이 있습니다. 독립적인 수학 참조가 필요할 때만 재정의하세요.

`IndicatorDefinition` / `IndicatorRegistry`는 `KLineChartView`별로 정의를 등록합니다. `register_indicator` 후 `create_registered_indicator` 또는 `create_registered_indicator_on_axis`로 인스턴스를 생성하며, 범례 출력 전환, 매개변수 대화상자, Y축 바인딩을 재사용합니다.

```rust
let id = chart.update(cx, |view, cx| {
    view.register_indicator(Arc::new(HighLowChannelDef))
        .expect("valid custom definition");
    view.create_registered_indicator(
        PaneId(0),
        CustomIndicatorKey::new("example.high-low-channel", [20.0]),
        cx,
    )
    .expect("registered key")
});
```

`IndicatorParamSpec::integer` / `decimal`은 숫자 매개변수를 설명합니다: 컴파일 타임 `&'static str` 레이블, 기본값, 양 끝을 포함한 범위, 정수 제약. 등록 시 먼저 기본값으로 빌드하고 출력 메타데이터를 검증하며, 이후 생성이나 업데이트 시 실제 매개변수를 검증합니다. `set_registered_indicator_params`는 대화상자를 거치지 않는 업데이트 진입점입니다. 성공하면 패널, 축 바인딩, 기존 출력 표시 여부를 보존하고 실패하면 이전 인스턴스를 그대로 둡니다. 등록은 현재 `KLineChartView`에만 영향을 줍니다. 전체 예제는 [`crates/klinegp-gpui/examples/custom_indicator.rs`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs)입니다.

첫 버전의 한계: 숫자 매개변수만 지원, 기존 `OutputSpec`의 Line/Histogram/Circle 그리기 및 색상 의미론, 현재 차트 시리즈만 지원(심볼이나 주기 교차 없음). 스크립트/DSL/Python, 동적 라이브러리, 핫 리로드, 임의의 새 기본 요소, 영속성 또는 서드파티 직렬화 프로토콜은 지원하지 않습니다.

## 알려진 한계

- **시간대:** 고정 UTC 오프셋만 지원하며 IANA 시간대와 일광 절약 시간은 지원하지 않습니다.
- **데이터:** 실제 시장 데이터 소스와 실시간 구독 수명 주기가 없습니다. 호스트가 이를 직접 통합하고 로더와 틱 푸시 API를 호출해야 합니다.
- **확장성:** 사용자 정의 지표는 컴파일 타임 전용입니다. 스크립트/DSL/Python, 동적 라이브러리, 핫 리로드, 사용자 정의 그래픽, 심볼/주기 교차, 서드파티 직렬화 프로토콜이 없습니다. 사용자 정의 Overlay/그래픽 등록은 사용할 수 없습니다. 단축키는 미리 정의된 동작만 매핑하며 임의 콜백 등록이나 전역 단축키는 없습니다. 선택적 그룹형 도구 모음은 사용자 정의 그룹, 재정렬, 검색을 추가하지 않습니다.
- **내보내기:** 라이브러리는 `export_svg`를 통한 씬 수준 SVG 문자열만 내보냅니다. PNG/JPEG/BMP 비트맵 내보내기, 클립보드 복사, 장치 배율 제어가 없습니다. 웹 미리보기의 PNG 버튼은 호스트 캔버스를 스냅샷합니다. 이는 미리보기 호스트 동작이며 라이브러리 API가 아닙니다.
- **이벤트:** `ChartEventListener`는 일곱 가지 상태 이벤트(기존 다섯 가지에 `MarkersChanged`와 `MarkerInteractionChanged` 추가)를 다룹니다. 더 세밀한 상호작용, 테마, 지표 이벤트 도메인이 없으며 우선순위, 조건 필터, 비동기 큐도 없습니다. 리스너는 등록 순서대로 동기 브로드캐스트합니다.
- **이벤트 마커(미출시, 0.2.0 대상):** 첫 버전은 읽기 전용이며 메인 가격 패널에만 그립니다. 마커 생성, 편집, 드래그, 삭제, 아이콘 또는 이미지, 사용자 정의 모양, 임의 RGB, 리치 텍스트, 지표 패널의 마커, 마커별 키보드 탐색, Tab 포커스, 접근성 의미, 애니메이션, 프로그래밍 방식 열기 또는 선택, `overlay_store` 영속성을 지원하지 않습니다. 버블은 다른 버블만 피하므로(캔들, 지표선, 축, 범례와 겹칠 수 있음) 밀집된 마커는 플롯 가장자리에서 건너뛸 수 있습니다. 카드 텍스트는 추정 너비로 줄바꿈/잘림 처리하며 스크롤이 없습니다. `Series`가 변경된 후 호스트는 시간 의미론에 따라 마커를 다시 공급해야 합니다. 오래된 앵커는 해당 프레임에서 건너뛰고 오래된 호버/활성 상태는 호스트 목록을 변경하지 않고 지워집니다.
- **Overlay 편집 한계:** 스타일 패널은 테마 색상, 실선/점선, 사전 설정 너비, 채우기, 백분율 레이블, 초기화를 제공하며 임의 RGB/불투명도, 임의 선 너비, 다중 선택, 스타일 복사, 실행 취소 스택은 없습니다. 텍스트 도구는 고정 12px 크기의 단일 줄 일반 텍스트(최대 160자)를 사용하며 캔버스 내 편집기, IME 조합, 글꼴 또는 크기 제어, 리치 텍스트, 회전이 없습니다. `Brush`는 최대 1024개의 앵커를 유지하며 지점별 핸들, 필압, 지우개, 실행 취소 스택이 없습니다.
