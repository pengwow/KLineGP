---
title: FAQ 및 문제 해결
description: 설치, 데이터, 지표, Overlay, 이벤트 마커, 웹 데모, 성능에 관한 일반적인 문제 해결을 안내합니다.
---

# FAQ 및 문제 해결

설치, 데이터, 지표, Overlay, 마커, 웹 데모, 성능에 관한 일반적인 질문에 답합니다. 각 답변에는 관련 가이드 페이지가 있어 자세한 내용을 확인할 수 있습니다.

## 설치 및 버전

### GPUI 버전 불일치로 컴파일이 실패하는 이유는 무엇인가요?

차트 라이브러리에 의존하는 호스트는 `klinegp-gpui`와 같은 GPUI 버전을 사용해야 합니다. `gpui = "=0.3.0"`으로 정확히 고정하고 Rust 1.101과 edition 2024를 사용하세요. 저장소는 툴체인을 고정하고 있으며 다른 GPUI 릴리스에서는 타입과 트레이트 불일치가 발생합니다.

```toml
[dependencies]
klinegp = "0.10.0"
gpui = "=0.3.0"
```

**관련 링크:** [시작하기](getting-started.md), [버전과 호환성](migration.md).

### 어떤 버전을 사용해야 하나요?

crates.io에 게시된 최신 릴리스를 사용하세요. 위 설치 조각의 버전이 현재 릴리스이며 이 문서의 기준선입니다. 여기에는 0.8 이벤트 마커 모델(다중 패널 `ChartMarker`, `MarkerShape::{Bubble, Dot, Flag}`, `MarkerStyle { color, shape }`, `MarkerLayoutStats`, `[`/`]` 키보드 탐색, `marker_store` v1 JSON)과 GPUI `ChartLinkGroup` 뷰 연결, 0.7 워크스페이스 영속화와 창작 API, 공유 지표 카탈로그와 `Step`/`Band` 출력, 출력별 스타일 재정의, `IndicatorSnapshot` 캡처, 사용자 RGBA·점선 오버레이 스타일과 hex 입력, 오버레이 일괄 삭제, 사용자 지정 핫키, `format_big_number` 같은 0.4 기능, 그리고 `DataLoader::subscribe`와 `push_bar`를 통한 실시간 구독, 초·사용자 정의 주기와 `SymbolMeta`, 런타임 지표 패널, id로 Overlay 삭제 같은 이전 기능도 포함됩니다. 버전 변경은 [버전과 호환성](migration.md)과 저장소 CHANGELOG에 나열되어 있습니다.

**관련 링크:** [버전과 호환성](migration.md), [시작하기](getting-started.md).

## 데이터

### 차트가 비어 있거나 선 하나만 표시되는 이유는 무엇인가요?

`set_data` 또는 `load_latest` 이후 `Series`가 비어 있지 않은지, 모든 `Bar`가 검증을 통과하는지(유한한 값, `high >= max(open, close)`, `low <= min(open, close)`, `volume >= 0`), 타임스탬프가 엄격히 증가하는지 확인하세요. 또한 시리즈가 바뀐 뒤 호스트에서 `cx.notify()`로 다시 그리기를 트리거하세요. 시리즈에 바가 하나뿐이면 차트가 캔들 하나만 그리는 것이 정상입니다.

**관련 링크:** [데이터 연동](data-integration.md), [핵심 데이터 타입](api-types.md).

### 틱을 푸시해도 차트가 업데이트되지 않는 이유는 무엇인가요?

`Tick.ts`는 상류 피드가 주기 버킷에 맞춰 정렬해야 합니다. 유효한 `push_tick` 호출은 뷰를 더티로 표시할 뿐 `cx.notify()`를 호출하지 않으므로 호스트가 직접 다시 그리기를 예약해야 합니다. 오래되거나 중복된 틱은 상태를 변경하지 않고 `Dropped`를 반환하며 잘못된 틱은 오류를 반환합니다.

**관련 링크:** [데이터 연동](data-integration.md).

### 기록 로드나 페이지네이션이 시작되지 않는 이유는 무엇인가요?

`load_latest` 전에 `set_loader`를 호출하세요. `load_older`는 뷰가 이미 로드되었고, `has_more_older`가 true이며, 진행 중인 older 요청이 없을 때만 시작합니다. 로더가 없으면 `switch_symbol`과 `switch_period`는 `false`를 반환합니다. generation이 바뀐 뒤 도착한 응답은 `RequestTicket`에 의해 버려집니다.

**관련 링크:** [데이터 연동](data-integration.md), [View API 빠른 참조](api-view.md).

### 시간대가 잘못된 이유는 무엇인가요?

0.9.0부터 시간대는 차트 수준입니다: `DisplayOptions`에는 더 이상 `timezone` 필드나 `format_tooltip_time`이 없습니다. 툴팁 시간에 레이블을 붙이려면 `DisplayOptions`의 `show_timezone_suffix`를 켜세요. `ChartConfig.time_zone`(GPUI에서는 `view.set_time_zone(zone, cx)`, TUI에서는 `app.set_time_zone(zone)`)을 `ChartTimeZone::fixed(TimeZoneOffset::new(minutes)?)`로 설정합니다. 오프셋은 `-840..=840`분을 허용합니다. IANA 시간대와 일광 절약 시간에는 `iana-timezone` feature를 켜고 `ChartTimeZone::iana("America/New_York")`를 사용하거나 `TimeZoneResolver`를 제공하세요. 레이블과 툴팁은 각 bar의 타임스탬프에서 해석되므로 DST 전환을 가로지르는 범위는 양쪽 오프셋이 다르고, 가을 fall-back의 반복 시간에는 서로 다른 두 bar가 같은 로컬 시간을 표시할 수 있습니다. 데이터 타임스탬프는 항상 UTC 밀리초입니다.

**관련 링크:** [축과 서식](axes-and-formatting.md).

## 지표

### 사용자 정의 지표가 표시되지 않는 이유는 무엇인가요?

`register_indicator`로 정의를 등록했는지, `create_registered_indicator`의 대상 패널이 레이아웃에 존재하는지, 지표가 고유한 이름의 출력을 하나 이상 선언했는지 확인하세요. `warmup` 바 동안 출력이 `NaN`인 것은 정상입니다. 알 수 없는 정의나 잘못된 매개변수는 `IndicatorBuildError`를 반환합니다.

**관련 링크:** [사용자 정의 지표](custom-indicators.md), [지표](indicators.md).

### 매개변수 변경이 실패하거나 대화상자가 열리지 않는 이유는 무엇인가요?

사용자 정의 지표에서는 `set_registered_indicator_params`로 매개변수를 업데이트합니다. 같은 정의만 허용하며 잘못된 매개변수는 이전 인스턴스를 유지한 채 오류를 반환합니다. VOL처럼 매개변수가 없는 내장 지표는 `open_param_dialog`에서 `false`를 반환합니다.

**관련 링크:** [사용자 정의 지표](custom-indicators.md), [지표](indicators.md).

## 오버레이와 그리기

### 그리기 도구 모음이나 스타일 패널이 나타나지 않는 이유는 무엇인가요?

`overlay_toolbar`, `overlay_toolbar_groups`, `overlay_style_editor`는 기본적으로 `false`이며 `ChartConfig`에서 활성화해야 합니다. 스타일 패널은 사용 가능한 차트 영역이 332×148 논리 px보다 작거나 매개변수 대화상자가 열려 있을 때도 숨겨지며, 선택된 Overlay가 필요합니다.

**관련 링크:** [드로잉과 오버레이](overlays.md), [설정과 레이아웃](api-config.md).

### `overlay_store` JSON 복원이 실패하는 이유는 무엇인가요?

역직렬화는 형식 버전 `1`과 `2`(`1..=2`, 현재 형식은 v2)를 허용하고 그 범위 밖의 버전(`0` 또는 `2`보다 큰 값), 잘못된 Overlay 데이터, 중복 ID, 망가진 JSON을 거부합니다. v1의 `color_index`와 `"Solid"` / `"Dashed"`도 읽을 수 있으며 `serialize_overlays`로 저장하면 v2가 됩니다. 복원 전에 문서 버전과 각 Overlay를 검증하고 목록 내 ID를 고유하게 유지하세요.

**관련 링크:** [드로잉과 오버레이](overlays.md), [핵심 데이터 타입](api-types.md).

## 이벤트와 마커

### 마커가 없거나 카드가 인터랙티브하지 않은 이유는 무엇인가요?

먼저 `replace_markers`를 호출하세요. `Bar` 앵커 타임스탬프는 현재 시리즈의 바와 정확히 일치해야 합니다. `pane`이 유효 레이아웃에 없는 마커(다른 패널을 최대화해 숨겨진 패널 포함), 그리기 영역 밖의 `Point`, 그리기 영역보다 넓은 레이블, 사용 가능한 슬롯이 없는 밀집 클러스터는 해당 프레임에서만 건너뛰어집니다. `marker_layout_stats()`의 `MarkerLayoutStats`가 건너뛰기를 사유별로 세분화합니다. 마커는 모든 유효 패널(기본값 `PaneId(0)`)을 대상으로 할 수 있고, 모양은 `Bubble`/`Dot`/`Flag`이며 팔레트 또는 사용자 지정 RGBA 색상을 사용하고, `MarkerDetail`이 있는 마커만 인터랙티브합니다. 그리기 도구, Overlay, 드래그 세션, 대화상자, 펼쳐진 메뉴가 활성인 동안 호버와 클릭이 양보하며 마커는 `overlay_store`나 `workspace_store`에 기록되지 않습니다.

**관련 링크:** [이벤트 마커](markers.md), [이벤트](events.md).

### `[`/`]` 마커 탐색이 아무 일도 하지 않는 이유는 무엇인가요?

탐색은 가장 최근 씬에 `MarkerDetail`을 가진 배치 마커가 있을 때만 대상이 있습니다. 레이아웃에서 건너뛰어진 마커, 세부가 없는 마커, 숨겨진 패널의 마커는 제외됩니다. GPUI 전용이며 기본 단축키 레이어를 통해서만 활성화됩니다: `with_builtin_enabled(false)`는 기본 `[`/`]` 바인딩을 끄고(명시적 `with_binding`은 여전히 동작함), 우선순위가 더 높은 대화상자나 메뉴가 먼저 실행됩니다. 대상이 없으면 키는 소비되지 않고 이벤트도 전송되지 않습니다. [인터랙션과 단축키](interaction.md)를 참조하세요.

**관련 링크:** [이벤트 마커](markers.md), [인터랙션과 단축키](interaction.md).

### marker_store JSON을 로드하거나 저장하지 못하는 이유는 무엇인가요?

`klinegp::marker_store`는 형식 버전 `1`만 허용하고(다른 버전은 `UnsupportedVersion`을 반환) 모든 수준에서 알 수 없는 필드(앵커 페이로드 내부 포함), 알 수 없는 enum 레이블, 누락된 필드를 거부하며, 중복 id를 확인하기 전에 각 마커를 인덱스별로 검증하고 실패하면 부분 목록을 반환하지 않습니다. `serialize_markers`는 먼저 검증합니다. 코덱은 파일 I/O를 하지 않고 `replace_markers`를 결코 호출하지 않습니다. `overlay_store`와 `workspace_store`는 별도 형식이며 마커를 절대 담지 않습니다.

**관련 링크:** [이벤트 마커](markers.md), [핵심 데이터 타입](api-types.md).

### 연결된 차트가 내 차트를 따라오지 않는 이유는 무엇인가요?

뷰들은 `set_link_group`을 통해 하나의 `ChartLinkGroup` 핸들을 공유해야 합니다. 연결은 수동적이므로 첫 동기화는 연결 시점이 아니라 메인 패널의 표시 시간 창이나 십자선의 다음 로컬 변경에서 일어납니다. 메인 패널(`PaneId(0)`)의 시간 창과 십자선만 연결됩니다. 다른 패널, Overlay, 마커, 선택, 도구, 테마, 지표는 결코 동기화되지 않습니다. 멤버는 유효한 메인 패널 그리기 영역이 없거나, `Series`가 비어 있거나, 대상 `bar_width`가 `[MIN_BAR_WIDTH, MAX_BAR_WIDTH]` 밖이면 해당 라운드에서 건너뛰어집니다. 대상의 첫 바보다 앞에 있거나 표시 그리기 영역 밖에 있는 십자선은 오래된 상태로 남지 않고 지워집니다. `ChartLinkGroup`은 GPUI 전용이며 TUI는 지원하지 않습니다.

**관련 링크:** [인터랙션과 단축키](interaction.md), [View API 빠른 참조](api-view.md).

### 이벤트 콜백이 아무것도 받지 못하는 이유는 무엇인가요?

리스너 또는 구독이 설치되었는지 확인하고, 첫 설치가 기록을 재생하지 않고 현재 상태를 기준선으로 사용한다는 점을 기억하세요. `replace_markers`를 한 번도 호출하지 않은 호스트는 마커 이벤트를 받지 않으며 콜백은 뷰를 동기적으로 수정해서는 안 됩니다. 한 번의 작업이 고정 순서로 여러 이벤트를 생성할 수도 있습니다.

**관련 링크:** [이벤트](events.md), [View API 빠른 참조](api-view.md).

## 웹 데모

### 웹 데모에는 무엇이 필요하고 어떻게 임베드하나요?

웹 데모는 WebGPU 또는 WebGL2를 지원하는 데스크톱 브라우저가 필요합니다. WASM은 첫 페인트에서 로드되지 않고 사용자가 시작을 클릭한 뒤 주문형으로 다운로드되며 모든 데이터는 합성 데이터입니다. 960px 미만 뷰포트나 거친 포인터에서는 터치 레이아웃을 사용합니다. iframe은 고정 논리 크기를 유지하며 내부 차트를 직접 조작하지 않고, `embed=1`은 미리보기 상단 바를 숨깁니다. 전체 데모는 `/preview-web/`에 있습니다.

**관련 링크:** [웹 데모](web-demo.md), [임베딩](embedding.md).

## 성능

### 성능 게이트는 실제로 무엇을 보장하나요?

P7, P8, P10은 15% P95 임계값을 사용하는 고정 워크로드의 회귀 게이트입니다. FPS 약속, 라이브러리 간 비교, 모바일 SLA가 아닙니다. 기준선은 고정 macOS arm64 머신에서 나오므로 호스팅 러너의 결과는 직접 비교할 수 없습니다. 또한 `p95` 측정값이 기록된 기준선에 가까워야 하며 절대 시간이 일치할 것은 요구하지 않습니다.

**관련 링크:** [성능](performance.md), [벤치마크 노트](https://github.com/pengwow/KLineGP/blob/main/docs/benchmark.md).

## 확장 경계

### 지원되지 않는 것은 무엇인가요?

사용자 정의 Overlay 등록, 스크립트/DSL/Python 지표, PNG 또는 JPEG 내보내기, 사용자 정의 시장 데이터 소스는 지원되지 않습니다. `export_svg`는 가장 최근에 빌드된 씬의 씬 수준 SVG 문자열만 반환하며 렌더링된 비트맵은 반환하지 않습니다. 사용자 정의 지표는 컴파일 타임 Rust만 지원합니다.

**관련 링크:** [기능](capabilities.md), [View API 빠른 참조](api-view.md).

## 관련 링크

- [시작하기](getting-started.md) — 크레이트를 설치하고 첫 예제를 실행합니다.
- [기능](capabilities.md) — 전체 기능 표면과 알려진 경계.
- [버전과 호환성](migration.md) — 릴리스 정책과 업그레이드 단계.
- [웹 데모](web-demo.md) — 브라우저 미리보기와 임베드 동작.
