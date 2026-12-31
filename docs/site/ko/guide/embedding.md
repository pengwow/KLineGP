---
title: 임베딩
description: GPUI 호스트에서 KLineChartView를 마운트하고 패널과 테마를 구성하고 데이터를 주입하며 이벤트를 구독하고 Overlay를 영속화하는 방법과 각 토픽 가이드 링크.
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

같은 구성으로 차트 스타일, 초기 지표, 선택적 Overlay 도구 모음과 스타일 패널, 표시 형식, 로케일, 포매터, 테마 재정의, 단축키를 제어합니다. 모든 필드와 기본값은 [설정과 레이아웃](api-config.md)에, 런타임 메서드는 [View API 빠른 참조](api-view.md)에 있습니다.

## 데이터

호스트가 모든 시장 데이터를 제공합니다. 빈 데이터로 시작하려면 빈 `Series`를 생성해 `KLineChartView::new`에 전달하고, 바 로드가 끝나면 `set_data`로 로드한 바를 주입합니다.

증분 기록 로드를 위해 `DataLoader`는 요청 티켓과 세대를 갖춘 비동기 로드, 왼쪽 경계 근처에서 이전 페이지를 자동으로 요청하는 기능, 로드 중/실패/재시도 상태를 제공합니다. `push_tick`은 호스트가 푸시한 틱을 형성 중인 바에 병합하거나 새 바를 시작합니다. KLineGP에는 시장 데이터 피드나 네트워크 클라이언트가 내장되어 있지 않습니다. 호스트가 자체 피드를 통합하고 로더, 틱 푸시, 완전한 바 푸시 API를 호출합니다. `DataLoader::subscribe`를 구현하면 뷰가 실시간 구독 세션을 자동으로 관리합니다. 로더, 틱, 바 푸시, 페이지징 API는 [데이터 연동](data-integration.md)에서 다룹니다.

## 테마와 로케일

`Theme` 인자는 차트 팔레트를 선택합니다: `Theme::dark()` 또는 `Theme::light()`. `Locale`은 차트 자체의 UI 문자열을 선택합니다: 간체 중국어는 `Locale::ZhCn`, 영어는 `Locale::EnUs`입니다. 둘 다 차트에 속하며 호스트가 제어합니다. 예를 들어 런타임에 `set_theme` 또는 `set_locale`을 호출할 수 있습니다.

`ThemeOverrides`, `DisplayOptions`, `ChartStyle`과 각종 포매터는 [테마와 화면 표시](theming.md) 및 [축과 서식](axes-and-formatting.md)에 설명되어 있습니다.

## 지표와 오버레이

지표에는 전용 가이드가 있습니다: [지표](indicators.md)는 27개 내장 지표, 범례 출력 전환, 매개변수 대화상자, Y축 바인딩을 다루고, [사용자 정의 지표](custom-indicators.md)는 컴파일 타임 Rust 지표를 다룹니다. 오버레이, 그리기 도구 모음, 스타일 패널, `overlay_store`는 [드로잉과 오버레이](overlays.md)에서 다룹니다.

## 차트 이벤트와 마커

`ChartEvent`에는 16개의 변형이 있습니다. `ChartEventListener`는 열 가지 상태 배치 이벤트(`HistoryChanged` 포함)와 제스처/액션 이벤트, 별도의 `CustomHotkey`, 두 호스트 모달 텍스트 편집 이벤트를 전달하며, 등록 순서대로 동기 브로드캐스트, 구독 ID별 제거, 새 리스너의 기준 상태를 현재 상태로 설정하는 동작을 지원합니다. 변형 목록, 페이로드, 디스패치 순서는 [이벤트](events.md)에 있습니다.

0.2.0부터 뷰는 읽기 전용 이벤트 마커 계층도 받으며, 0.8.0부터 `ChartMarker.pane`은 `Bubble`/`Dot`/`Flag` 모양과 `OverlayColor` 색상으로 유효 레이아웃의 모든 패널(기본값 `PaneId(0)`, 메인 가격 패널)을 대상으로 합니다. `KLineChartView::replace_markers`로 `ChartMarker` 값의 전체 목록을 전달하고, `clear_markers`로 지우며, `markers()`로 다시 읽습니다. `marker_layout_stats()`는 프레임별 건너뛰기 수를 보고합니다. 마커는 표시 전용이며 `Overlay`, 그리기 도구 모음, `overlay_store`와 분리되어 있습니다. 데이터 모델, 레이아웃, `marker_store` 영속성, 상호작용 규칙은 [이벤트 마커](markers.md)에 있습니다.

## Overlay 영속성

`klinegp::overlay_store`는 Overlay 목록을 버전이 지정된 JSON으로 변환합니다. `serialize_overlays`는 현재 `OVERLAY_FORMAT_VERSION`(`2`)을 검증하고 기록하며, `deserialize_overlays`는 버전 `1`과 `2`(`1..=2`)를 허용하고 그 외 버전, 유효하지 않은 Overlay, 중복 id를 거부합니다. JSON 형식은 [드로잉과 오버레이](overlays.md)에 설명되어 있습니다.

## 다음 단계

- [기능](capabilities.md) — 기능 지도와 전역 경계.
- [웹 데모](web-demo.md) — 브라우저 미리보기와 로컬 빌드.
- [웹 미리보기 가이드](https://github.com/pengwow/KLineGP/blob/main/demo/preview-web/README.md) 및 [데스크톱 미리보기 가이드](https://github.com/pengwow/KLineGP/blob/main/demo/preview-desktop/README.md) — 리포지토리 내 두 미리보기와 그 컨트롤.
