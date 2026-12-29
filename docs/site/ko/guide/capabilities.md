---
title: 기능
description: KLineGP 기능 지도. 데이터, 차트, 지표, 그리기, 축, 이벤트, 테마, 내보내기, 성능 및 전역 경계를 다룹니다.
---

# 기능

이 페이지는 KLineGP의 기능을 영역별로 정리하고 각 영역을 자세히 다루는 가이드를 연결합니다. 또한 호스트와 라이브러리의 책임, 그리고 모든 임베딩에 적용되는 전역 경계를 설명합니다.

## 기능 지도

| 영역 | 할 수 있는 일 | 가이드 |
| --- | --- | --- |
| 데이터 및 로드 | `Series`에 마감된 바와 형성 중인 바를 저장하고 고정·초/년·사용자 정의 `Period` 변형을 지원하며, `push_tick`과 `Tick`으로 실시간 업데이트를 병합하고 `push_bar`로 완전한 바를 적용하며 `DataLoader::subscribe`를 통해 실시간 `Tick`/`Bar` 업데이트를 자동으로 구독하고 `DataLoader`의 요청 세대와 재시도 상태로 기록을 비동기 페이지징합니다. | [데이터 연동](data-integration.md), [핵심 데이터 타입](api-types.md) |
| 차트 및 패널 | 4패널 분석 레이아웃 또는 단일 패널을 사용하고 `ChartStyle`로 6가지 메인 차트 형태를 전환하며 런타임에 지표 패널을 생성/제거하고 패널 높이 비율을 설정하며 패널을 최대화/복원하고 최신 가격 점선을 표시하고 십자선 툴팁을 호버로 보여 주며 `zoom_enabled` / `scroll_enabled`로 사용자 확대/축소와 팬을 제어하고 `LOD`와 `64-bar` 블록 요약으로 부드러움을 유지합니다. | [설정과 레이아웃](api-config.md), [View API 빠른 참조](api-view.md), [성능](performance.md) |
| 지표 | 27개 내장 지표를 사용하거나 컴파일 타임 Rust 사용자 정의 지표를 작성하고, 범례에서 출력을 전환하며 대화상자에서 매개변수를 편집하고 지표를 Y축에 바인딩합니다. | [지표](indicators.md), [사용자 정의 지표](custom-indicators.md) |
| 드로잉과 오버레이 | 18개 내장 도구로 그리고 앵커 편집과 스냅, 잠금과 표시 여부, `remove_overlay`로 잠금 해제된 Overlay를 id로 삭제, 스타일 패널에서 선택 객체 스타일 변경, 도구 모음 그룹화, `overlay_store` v1 JSON 저장을 지원합니다. | [드로잉과 오버레이](overlays.md), [View API 빠른 참조](api-view.md) |
| 축과 표시 | 한 패널에 여러 Y축을 Linear, Log, Percent 모드로 배치하고 `AxisLayoutOptions`와 `DisplayOptions`를 조정하며 `AxisTickFormatters`와 `TooltipFormatter`로 레이블을 서식화합니다. | [축과 서식](axes-and-formatting.md) |
| 이벤트와 마커 | `ChartEventListener`로 12가지 `ChartEvent`를 구독하고 호스트가 소유한 읽기 전용 `ChartMarker` 버블을 호버 요약과 고정 상세 카드와 함께 표시합니다. | [이벤트](events.md), [이벤트 마커](markers.md) |
| 테마와 로케일 | 다크/라이트 `Theme` 프리셋을 전환하고 `ThemeOverrides`로 개별 토큰을 재정의하며 `Locale`을 선택하고 `ChartStyle`에 글꼴 패밀리를 조합합니다. | [테마와 화면 표시](theming.md) |
| 내보내기 및 접근성 | `export_svg`로 해석된 씬을 내보내고 `accessibility_summary`를 읽으며 단축키로 키보드에서 차트를 조작합니다. | [View API 빠른 참조](api-view.md) |
| 성능과 규모 | 4단계 `LOD`, `64-bar` 블록 요약, 증분 지표 동기화, `P95` 예산을 가진 P7/P8/P10 회귀 게이트로 100k~1M 바를 처리합니다. | [성능](performance.md) |

## 호스트 책임

- 호스트는 창, GPUI 엔티티, 레이아웃, 모든 시장 데이터를 소유합니다. `Entity<KLineChartView>`를 생성해 자체 상태에 보관하고 차트가 놓일 위치를 정합니다.
- KLineGP는 차트 뷰, 씬 구축, 입력 처리, 그리기를 제공하며 받은 경계 안에만 그립니다. 창을 열거나 호스트 레이아웃을 배치하지 않습니다.
- 시장 데이터 피드나 네트워크 클라이언트가 내장되어 있지 않습니다. 호스트는 `Series`, `DataLoader`, `Tick`으로 데이터를 주입하고 실시간 업데이트에는 `push_tick` 또는 `push_bar`를 호출하며, 선택적으로 `DataLoader::subscribe`를 구현해 뷰가 실시간 구독 세션을 자동으로 관리하게 할 수 있습니다.
- 이 리포지토리의 웹 및 데스크톱 미리보기는 합성 데이터만 사용합니다.

## 전역 경계

- **시간대:** 시간 레이블은 고정 UTC 오프셋만 지원하며 IANA 시간대와 일광 절약 시간은 지원하지 않습니다. [축과 서식](axes-and-formatting.md)을 참고하세요.
- **데이터:** 실제 시장 데이터 소스나 네트워크 클라이언트가 없습니다. 호스트가 피드를 통합하고 실시간 업데이트를 위해 `DataLoader::subscribe`를 구현하면 뷰가 구독 수명 주기를 자동으로 관리할 수 있습니다. [데이터 연동](data-integration.md)을 참고하세요.
- **확장성:** 사용자 정의 지표는 컴파일 타임 전용입니다. 스크립트/DSL/Python, 동적 라이브러리, 핫 리로드, 사용자 정의 그래픽을 지원하지 않으며 사용자 정의 Overlay/그래픽 등록도 사용할 수 없습니다. [사용자 정의 지표](custom-indicators.md)를 참고하세요.
- **내보내기:** `export_svg`는 씬 수준 SVG 문자열만 반환하며 PNG/JPEG/BMP 비트맵 내보내기는 없습니다. [View API 빠른 참조](api-view.md)를 참고하세요.
- **이벤트:** `ChartEventListener`는 열두 가지 상태 이벤트를 다루며 더 세밀한 이벤트 도메인, 우선순위, 조건 필터, 비동기 큐가 없습니다. 모든 리스너는 등록 순서대로 동기 브로드캐스트합니다. [이벤트](events.md)를 참고하세요.
- **이벤트 마커:** 마커 계층은 읽기 전용이며 메인 가격 패널에만 그립니다. 마커별 키보드 탐색이나 Tab 포커스가 없고, 밀집된 마커는 플롯 가장자리에서 건너뛸 수 있으며, 마커는 `overlay_store`에 기록되지 않습니다. [이벤트 마커](markers.md)를 참고하세요.
- **플랫폼:** 릴리스 산출물은 macOS arm64에서 검증됩니다. CI는 Linux x86_64와 Windows x86_64에서 워크스페이스 빌드와 `klinegp-core` 및 GPUI 헤드리스 테스트를 실행하며, 성능 예산 기준선은 macOS arm64에서만 측정합니다.

## 다음 단계

- [시작하기](getting-started.md) — crate를 설치하고 첫 창을 엽니다.
- [임베딩](embedding.md) — 차트 엔티티를 마운트하고 데이터를 주입하며 이벤트를 구독합니다.
- [View API 빠른 참조](api-view.md) — 이 지도의 모든 기능에 대한 런타임 메서드.
- [성능](performance.md) — 워크로드, 측정 방법론, 회귀 게이트.
