---
title: 임베딩
description: GPUI 호스트에서 KLineChartView를 마운트하고, 패널과 테마를 구성하고, 데이터를 주입하고, 차트 이벤트를 수신하고, Overlay를 영속화합니다.
---

# 임베딩

KLineGP는 창을 소유한 애플리케이션 안에 GPUI 엔티티로 임베드됩니다. 호스트는 `Entity<KLineChartView>`를 생성해 자체 상태에 보관하고 `Render`에서 레이아웃에 마운트합니다. KLineGP는 할당받은 경계 안에 차트를 그립니다.

## 최소 호스트

호스트는 창과 `Entity`를 생성한 다음 `Render`에서 차트 엔티티를 레이아웃에 마운트합니다. 최소 마운트 예제는 다음과 같습니다.

```rust
use gpui::{Context, Entity, Render, Window, div, prelude::*};
use klinegp::{ChartConfig, KLineChartView, Series, Theme};

struct ChartHost {
    chart: Entity<KLineChartView>,
}

impl ChartHost {
    fn new(series: Series, cx: &mut Context<Self>) -> Self {
        let chart = cx.new(|cx| {
            KLineChartView::new(
                series,
                ChartConfig::single_pane(),
                Theme::dark(),
                cx,
            )
        });
        Self { chart }
    }
}

impl Render for ChartHost {
    fn render(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div().size_full().child(self.chart.clone())
    }
}
```

이 예제는 엔티티를 마운트할 뿐입니다. 실제 애플리케이션은 여전히 `gpui_platform::application()` 안에서 플랫폼 창과 애플리케이션을 생성하고, 호스트를 레이아웃에 배치해야 합니다. 이 작업을 수행하는 실행 가능한 창은 [`basic_candles` 예제](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs)를 참고하세요.

## 구성

`ChartConfig::default()`는 4패널 분석 레이아웃(메인 차트, 거래량, MACD, RSI)을 구성합니다. `ChartConfig::single_pane()`은 나머지 기본값은 유지하면서 지표가 바인딩되지 않은 단일 메인 패널을 사용합니다.

같은 구성으로 차트 스타일, 초기 지표, 선택적 Overlay 도구 모음과 선택된 Overlay 스타일 패널, 표시 형식, 로케일, 눈금과 툴팁 포매터, 테마 재정의, 단축키를 제어합니다. 대부분의 필드는 뷰의 런타임 메서드로도 변경할 수 있습니다.

## 데이터

호스트가 모든 시장 데이터를 제공합니다. 빈 데이터로 시작하려면 빈 `Series`를 생성해 `KLineChartView::new`에 전달하고, 바 로드가 끝나면 `set_data`로 로드한 바를 주입합니다.

`Series`는 마감된 바, 형성 중인 바, 선택적 거래대금 보조 열, 자체 스케일링 요약을 지원합니다. `Period`는 고정 주기를 제공하며 모든 시간은 UTC 밀리초입니다.

증분 기록 로드를 위해 `DataLoader`는 비동기 로드, 오래된 응답을 거부하는 요청 티켓과 세대, 왼쪽 경계 근처에서 이전 페이지를 자동으로 요청하는 기능, 로드 중/실패/재시도 상태, 심볼과 주기 전환을 제공합니다. `push_tick`은 호스트가 푸시한 틱을 형성 중인 바에 병합하거나 새 바를 시작합니다. 틱을 주기 버킷에 맞추는 책임은 업스트림 피드에 있습니다. KLineGP에는 시장 데이터 피드나 실시간 구독 수명 주기가 내장되어 있지 않으며, 호스트가 자체 피드를 통합하고 로더와 틱 푸시 API를 호출합니다.

## 테마와 로케일

`Theme` 인자는 차트 팔레트를 선택합니다: `Theme::dark()` 또는 `Theme::light()`. `Locale`은 차트 자체의 UI 문자열을 선택합니다: 간체 중국어는 `Locale::ZhCn`, 영어는 `Locale::EnUs`입니다. 둘 다 차트에 속하며 호스트가 제어합니다. 예를 들어 런타임에 `set_theme` 또는 `set_locale`을 호출할 수 있습니다. `ThemeOverrides`는 부분 토큰 재정의를 적용하고 초기화할 수 있으며, `DisplayOptions`는 표시 정밀도, 천 단위 구분, 시간대 오프셋을 다룹니다.

## 차트 이벤트

`ChartEvent`와 `ChartEventListener`는 일곱 가지 상태 변경을 다룹니다: 표시 범위(`VisibleRangeChanged`), 십자선(`CrosshairChanged`), Overlay 목록(`OverlaysChanged`), 현재 선택(`SelectionChanged`), 활성 그리기 도구(`OverlayToolChanged`), 마커 목록(`MarkersChanged`), 마커 상호작용(`MarkerInteractionChanged`). 기존 다섯 가지는 상대 순서를 유지하고, 두 마커 이벤트는 `OverlayToolChanged` 뒤에 추가되며, 새 리스너의 기준 상태는 현재 상태입니다(과거 이력은 재생되지 않음). 리스너는 등록 순서대로 다중 콜백을 공유하는 동기 브로드캐스트, 구독 ID별 제거, 전체 지우기를 지원합니다. 뷰는 기준 상태 시맨틱을 갖춘 동적 구독 API를 노출합니다.

`main`의 다음 0.2.0 릴리스(미출시)에서는 뷰가 메인 가격 패널에 읽기 전용 이벤트 마커 계층도 받습니다. `ChartMarker` 값의 전체 목록으로 `KLineChartView::replace_markers`를 호출하고(`ChartMarker::validate` / `validate_markers`를 통한 트랜잭션 방식 검증, 동일한 목록이면 아무것도 변경하지 않음), `clear_markers`로 철회하고, `markers()`로 호스트 순서대로 다시 읽습니다. 마커는 `MarkerAnchor::Bar` 또는 `MarkerAnchor::Point`와 `MarkerSide::Above` / `MarkerSide::Below`를 사용합니다. 선택적 `MarkerDetail`은 호버 요약과 클릭으로 고정되는 상세 카드를 추가하며, 열린 마커 카드는 닫힐 때까지 OHLC 툴팁을 억제합니다. 마커는 표시 전용이며 `Overlay`, 그리기 도구 모음, `overlay_store`와 분리되어 있습니다. 전체 동작과 제한은 [기능](capabilities.md)을 참고하세요.

## Overlay 영속성

`klinegp::overlay_store`는 Overlay 목록을 버전이 지정된 JSON으로 변환합니다. `serialize_overlays`는 현재 `OVERLAY_FORMAT_VERSION`(1)을 검증하고 기록하며, `deserialize_overlays`는 알 수 없는 버전, 유효하지 않은 Overlay, 중복 id를 거부합니다. Overlay는 문서 안에 데이터 좌표 앵커와 스타일을 유지합니다.

## 다음 단계

- [기능](capabilities.md) — 전체 기능 목록과 알려진 한계.
- [웹 데모](web-demo.md) — 브라우저 미리보기와 로컬 빌드.
- [웹 미리보기 가이드](https://github.com/pengwow/KLineGP/blob/main/demo/preview-web/README.md) 및 [데스크톱 미리보기 가이드](https://github.com/pengwow/KLineGP/blob/main/demo/preview-desktop/README.md) — 리포지토리 내 두 미리보기와 그 컨트롤.
