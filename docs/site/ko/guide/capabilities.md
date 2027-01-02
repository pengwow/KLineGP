---
title: 기능
description: KLineGP 기능 지도. 데이터, 차트, 지표, 드로잉과 오버레이, 워크스페이스 스냅샷, 축, 이벤트, 테마, 내보내기, 성능 및 전역 경계를 다룹니다.
---

# 기능

이 페이지는 KLineGP의 기능을 영역별로 정리하고 각 영역을 자세히 다루는 가이드를 연결합니다. 또한 호스트와 라이브러리의 책임, 그리고 모든 임베딩에 적용되는 전역 경계를 설명합니다.

## 기능 지도

| 영역 | 할 수 있는 일 | 가이드 |
| --- | --- | --- |
| 데이터 및 로드 | `Series`에 마감된 바와 형성 중인 바를 저장하고 고정·초/년·사용자 정의 `Period` 변형을 지원하며, `push_tick`과 `Tick`으로 실시간 업데이트를 병합하고 `push_bar`로 완전한 바를 적용하며 `DataLoader::subscribe`를 통해 실시간 `Tick`/`Bar` 업데이트를 자동으로 구독하고 `DataLoader`의 요청 세대와 재시도 상태로 기록을 비동기 페이지징합니다. | [데이터 연동](data-integration.md), [핵심 데이터 타입](api-types.md) |
| 틱 집계 | 별도 `klinegp-agg` 크레이트로 개별 `TradeTick` 거래를 여러 주기의 OHLCV `Bar` 값으로 집계합니다. 고정 명목 기간 버킷은 UTC epoch에 정렬되고, 달력 주기는 `ChartTimeZone`(기본 고정 오프셋, 선택적 `iana-timezone` feature로 IANA/DST)을 따르며, 잘못된 틱·비거래 시간·중복·순서 어긋난 틱은 부작용 없이 결정론적으로 보고됩니다. 내장 거래 달력, 휴일 표, 네트워크 피드, 영속성은 없습니다. | [틱 집계](aggregation.md) |
| 차트 및 패널 | 4패널 분석 레이아웃 또는 단일 패널을 사용하고 `ChartStyle`로 6가지 메인 차트 형태를 전환하며 런타임에 지표 패널을 생성/제거하고 패널 높이 비율을 설정하며 패널을 최대화/복원하고 최신 가격 점선을 표시하고 십자선 툴팁을 호버로 보여 주며 `zoom_enabled` / `scroll_enabled`로 사용자 확대/축소와 팬을 제어하고 `LOD`와 `64-bar` 블록 요약으로 부드러움을 유지합니다. | [설정과 레이아웃](api-config.md), [View API 빠른 참조](api-view.md), [성능](performance.md) |
| 터미널 TUI | 공개 `klinegp-tui` crate로 동일한 core 씬을 터미널에 렌더링하며 truecolor, 256색, 16색, 단색 팔레트와 점자 서브셀 기하, CJK 인식 텍스트를 지원합니다. 또는 `klinegp` CLI에서 CSV/합성 데이터를 사용할 수 있습니다. 키보드 십자선, 툴팁과 범례 값, 호스트가 제공하는 읽기 전용 Overlay와 Marker의 클릭 또는 키보드 선택, 재생/속도/테마/기간/재설정 컨트롤, 호스트 구동 `apply_tick`/`apply_bar` 업데이트는 [터미널 TUI](terminal.md)에서 다룹니다. `--play`, `--speed`, `--theme`은 CLI 플래그이며 `--once`/`--ansi` 스냅샷은 안정적으로 유지됩니다. 0.8.0부터 TUI는 모든 패널에 마커를 배치하며 Bubble/Dot/Flag 모양과 팔레트 또는 사용자 지정 RGBA 색상(터미널 색상 모드로 양자화)을 사용하고 호버를 위한 히트 테스트를 수행합니다. 고정 마커 상세 카드, 키보드 마커 탐색, `ChartLinkGroup` 연결은 GPUI 전용이며 `marker_store`는 CLI/TUI에 연결되지 않은 호스트 측 영속성 파사드입니다. TUI는 편집, 파라미터 대화상자, 실시간 피드 없이 읽기 전용 분석 렌더러로 남습니다. TUI는 차트 수준 시간대를 위한 `time_zone()` / `set_time_zone(zone)` 호스트 API를 제공하지만 상호작용형 시간대 선택 UI나 CLI 플래그는 없습니다. | [터미널 TUI](terminal.md), [시작하기](getting-started.md), [웹 데모](web-demo.md) |
| 지표 | 27종 내장 지표 또는 컴파일 타임 Rust 사용자 지정 지표(공유 읽기 전용 `IndicatorCatalog`로 View 간 공유 가능)를 사용하고 Step/Band 출력, 출력별 스타일 재정의, 스냅샷 캡처, 범례 토글, 파라미터 대화상자와 Y축 바인딩을 지원합니다. | [지표](indicators.md), [사용자 정의 지표](custom-indicators.md) |
| 드로잉과 오버레이 | 18개 내장 도구로 그리기, 스냅이 있는 앵커 편집, 플랫폼 수정자 클릭 다중 선택, Shift+드래그 마퀴 선택과 그룹 드래그, 일괄 잠금/표시 여부/스타일/삭제, 트랜잭션이 있는 실행 취소/다시 실행(`history_capacity`), `PasteOffset::{Auto, None, Data}`와 복제가 있는 버전 지정 클립보드 복사/잘라내기/붙여넣기, 호스트 모달 텍스트 편집(`begin_overlay_text_edit` / `commit_overlay_text_edit` / `cancel_overlay_text_edit`; 0.7.0에서 IME 게이트가 실패해 인라인 편집기는 제공되지 않음), 도구 모음을 그룹으로 접기, `overlay_store` v2 JSON 저장을 지원합니다. | [드로잉과 오버레이](overlays.md), [View API 빠른 참조](api-view.md) |
| 워크스페이스 스냅샷 | Overlay, 지표, 패널 레이아웃/Y축, 차트 스타일, 표시 옵션, 차트 시간대, 테마 재정의를 버전이 지정된 `workspace_store` v2 JSON(v1도 계속 읽음)으로 캡처하고 원자적으로 복원하며, `RestoreStrategy::Strict` 또는 `SkipUnknown`을 선택하면 검증 실패 시 뷰가 변경되지 않습니다. | [드로잉과 오버레이](overlays.md), [View API 빠른 참조](api-view.md) |
| 축과 표시 | 한 창에서 Linear, Log, Percent 모드의 여러 Y축을 배치하고 `AxisLayoutOptions`와 `DisplayOptions`를 조정하며 `AxisTickFormatters`와 `TooltipFormatter`로 레이블을 서식화하고 `format_big_number`(`BigNumberStyle`)로 큰 수를 서식화합니다. | [축과 서식](axes-and-formatting.md) |
| 시간대와 DST | 기본적으로 고정 UTC 오프셋을 사용하며, 차트 수준 `ChartTimeZone`을 고정 오프셋이나 호스트 `TimeZoneResolver`로 설정할 수 있습니다. 선택적 `iana-timezone` feature를 켜면 내장된 jiff tzdb로 IANA 시간대와 DST를 사용할 수 있습니다. 시간축 레이블, 십자선 버블, 툴팁 시간과 접미사가 타임스탬프별로 독립적으로 해석되므로 봄 forward와 가을 fall-back 전환이 bar마다 표시됩니다. GPUI는 `ChartConfig.time_zone` / `set_time_zone`을, TUI는 `TuiApp::time_zone()` / `set_time_zone`을 제공합니다. | [축과 서식](axes-and-formatting.md) |
| 이벤트와 마커 | `ChartEventListener`로 16개 `ChartEvent` 변형(상태 배치, `HistoryChanged`, 제스처/동작 이벤트, `CustomHotkey`, 호스트 모달 텍스트 편집 이벤트 2가지)을 구독하고, 호스트가 소유하는 읽기 전용 `ChartMarker` 주석을 모든 유효 패널에 Bubble/Dot/Flag 모양, 팔레트 또는 사용자 지정 RGBA 색상, 호버 요약과 고정 상세 카드(GPUI), `[`/`]` 키보드 탐색(GPUI), 프레임별 `MarkerLayoutStats`, 엄격한 `marker_store` v1 JSON과 함께 표시합니다. GPUI 뷰 그룹을 연결하면 메인 패널 시간 창과 십자선이 미러링됩니다. | [이벤트](events.md), [이벤트 마커](markers.md), [인터랙션과 단축키](interaction.md) |
| 뷰 연결(GPUI) | 여러 `KLineChartView` 엔티티를 하나의 `ChartLinkGroup`에 넣어 메인 패널 표시 시간 창과 십자선을 뷰와 기간 간에 시간 기준으로 미러링합니다. 연결은 수동적이며 피어는 일반 상태 경로를 통해 조용히 적용되고, 메인 패널/시간축만 연결되며 그룹은 약한 멤버만 보관합니다. | [인터랙션과 단축키](interaction.md), [View API 빠른 참조](api-view.md) |
| 테마와 로케일 | 다크/라이트 `Theme` 프리셋을 전환하고 `ThemeOverrides`로 개별 토큰을 재정의하며 `Locale`을 선택하고 `ChartStyle`에 글꼴 패밀리를 조합합니다. | [테마와 화면 표시](theming.md) |
| 내보내기 및 접근성 | `export_svg`로 해석된 씬을 내보내고 `accessibility_summary`를 읽으며 단축키로 키보드에서 차트를 조작합니다. | [View API 빠른 참조](api-view.md) |
| 성능과 규모 | 4단계 `LOD`, `64-bar` 블록 요약, 증분 지표 동기화, `P95` 예산을 가진 P7/P8/P10 회귀 게이트로 100k~1M 바를 처리합니다. | [성능](performance.md) |

## 호스트 책임

- 호스트는 창, GPUI 엔티티, 레이아웃, 모든 시장 데이터를 소유합니다. `Entity<KLineChartView>`를 생성해 자체 상태에 보관하고 차트가 놓일 위치를 정합니다.
- KLineGP는 차트 뷰, 씬 구축, 입력 처리, 그리기를 제공하며 받은 경계 안에만 그립니다. 창을 열거나 호스트 레이아웃을 배치하지 않습니다.
- 시장 데이터 피드나 네트워크 클라이언트가 내장되어 있지 않습니다. 호스트는 `Series`, `DataLoader`, `Tick`으로 데이터를 주입하고 실시간 업데이트에는 `push_tick` 또는 `push_bar`를 호출하며, 선택적으로 `DataLoader::subscribe`를 구현해 뷰가 실시간 구독 세션을 자동으로 관리하게 할 수 있습니다.
- 이 리포지토리의 웹 및 데스크톱 미리보기는 합성 데이터만 사용합니다.

## 전역 경계

- **시간대:** 시간 레이블은 타임스탬프별로 해석되는 차트 수준 `ChartTimeZone`을 사용합니다. 고정 오프셋은 기본으로 동작하고, IANA/DST 규칙에는 기본 비활성 `iana-timezone` feature 또는 호스트 `TimeZoneResolver`가 필요합니다. 상호작용형 시간대 선택 UI, 온라인 tzdb 갱신, 거래 세션 또는 로컬 시간 버킷 정렬은 없습니다. `Bar.ts`는 UTC 밀리초로 유지되며 DST 해제 시 로컬 레이블이 반복될 수 있습니다. [축과 서식](axes-and-formatting.md)을 참고하세요.
- **데이터:** 실제 시장 데이터 소스나 네트워크 클라이언트가 없습니다. 호스트가 피드를 통합하고 실시간 업데이트를 위해 `DataLoader::subscribe`를 구현하면 뷰가 구독 수명 주기를 자동으로 관리할 수 있습니다. [데이터 연동](data-integration.md)을 참고하세요.
- **확장성:** 사용자 지정 지표는 컴파일 타임 전용입니다. 스크립트/DSL/Python, 동적 라이브러리, 핫 리로드, 사용자 정의 그래픽을 지원하지 않으며 사용자 정의 Overlay/그래픽 등록도 사용할 수 없습니다. `indicator_snapshots()`는 지표 상태를 캡처하고 `workspace_store`는 지표, Overlay, 패널을 포함한 워크스페이스 일괄 복원을 처리합니다. 파일 I/O와 저장소는 호스트 코드가 담당합니다. [사용자 정의 지표](custom-indicators.md)와 [드로잉과 오버레이](overlays.md)를 참고하세요.
- **내보내기:** `export_svg`는 씬 수준 SVG 문자열만 반환하며 PNG/JPEG/BMP 비트맵 내보내기는 없습니다. [View API 빠른 참조](api-view.md)를 참고하세요.
- **이벤트:** `ChartEvent`에는 16개 변형이 있습니다: 상태 배치 이벤트 10개, 제스처/동작 이벤트 3개(`ViewportAction`, `CandleBarClicked`, `PaneDividerDragged`), 단독 `CustomHotkey`, 호스트 모달 텍스트 편집 이벤트 2개(`OverlayTextEditRequested`/`OverlayTextEditClosed`)입니다. 우선순위, 필터링, 비동기 큐는 없으며 리스너는 등록 순서대로 동기적으로 브로드캐스트합니다. [이벤트](events.md)를 참고하세요.
- **이벤트 마커:** 마커 계층은 읽기 전용이며 유효 레이아웃에 존재하는 모든 패널(기본값 `PaneId(0)`)을 대상으로 합니다. 모양은 `Bubble`(기본값), `Dot`, `Flag`이고 색상은 `OverlayColor::Palette` 또는 `Custom` RGBA이며 밀집된 마커는 플롯 가장자리에서 건너뛸 수 있습니다. `[`/`]` 키보드 탐색과 고정 상세 카드는 GPUI 전용입니다(Tab 포커스나 마커별 접근성 의미 없음). TUI는 고정 카드나 키보드 마커 탐색 없이 다중 패널 마커를 렌더링하고 히트 테스트하며, `marker_store` v1은 호스트 측 영속성입니다. 마커는 `overlay_store`나 워크스페이스 스냅샷에 절대 들어가지 않습니다. [이벤트 마커](markers.md)를 참고하세요.
- **뷰 연결:** `ChartLinkGroup`은 GPUI 어댑터에만 존재하며(`klinegp`에서 재내보내기됨) TUI에서는 지원되지 않고 메인 패널의 표시 시간 창과 십자선만 동기화합니다. 패널, Overlay, 마커, 선택, 활성 도구, 테마, 지표, 히스토리, 뷰포트 동작, 호스트 이벤트는 연결되지 않습니다. 창 간 또는 프로세스 간 동기화, 전역 레지스트리는 없으며 그룹은 직렬화되지 않고 `ChartEvent` 페이로드의 일부도 아닙니다. [인터랙션과 단축키](interaction.md)를 참고하세요.
- **텍스트 편집:** 0.7.0은 IME 게이트를 통과하지 못해 호스트 모달 쓰기 되돌림 경로만 제공합니다. 인라인 편집기, IME 조합, 여러 줄, 서식 있는 텍스트는 없습니다. 텍스트는 160 유니코드 스칼라 값으로 제한됩니다. [드로잉과 오버레이](overlays.md)를 참고하세요.
- **플랫폼:** 릴리스 검사와 게시는 Linux x86_64(`ubuntu-latest`)에서 실행됩니다. CI는 Linux x86_64와 Windows x86_64에서 워크스페이스 빌드와 `klinegp-core` 및 GPUI 헤드리스 테스트를 실행합니다. 실제 창 검증과 성능 예산 기준선은 계속 macOS arm64만 대상으로 합니다.

## 다음 단계

- [시작하기](getting-started.md) — crate를 설치하고 첫 창을 엽니다.
- [임베딩](embedding.md) — 차트 엔티티를 마운트하고 데이터를 주입하며 이벤트를 구독합니다.
- [View API 빠른 참조](api-view.md) — 이 지도의 모든 기능에 대한 런타임 메서드.
- [성능](performance.md) — 워크로드, 측정 방법론, 회귀 게이트.
