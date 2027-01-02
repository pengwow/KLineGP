---
title: View API 빠른 참조
description: 데이터 로드와 뷰포트 제어부터 지표, 오버레이, 실행 취소, 워크스페이스 스냅샷, 마커, 이벤트, 내보내기까지 KLineChartView 메서드를 그룹별로 정리한 빠른 참조입니다.
---

# View API 빠른 참조

이 페이지는 현재 릴리스의 `KLineChartView` 공개 메서드를 그룹별로 정리한 빠른 참조입니다. 각 표는 메서드 이름과 한 줄 동작 설명을 나열합니다. 전체 매개변수 타입, 반환 타입, 문서 주석은 [docs.rs/klinegp](https://docs.rs/klinegp)에 있습니다. 메서드는 소스 순서가 아니라 기능 영역별로 그룹화되며, 여기에 나열된 모든 메서드는 호스트 코드에서 호출할 수 있습니다. 단계별 안내는 [데이터 연동](data-integration.md), [지표](indicators.md), [드로잉과 오버레이](overlays.md), [기능](capabilities.md)을 참고하세요.

일반적인 호스트 시퀀스는 여러 그룹을 연달아 거칩니다:

```rust
// Data, viewport, indicator and export calls are all plain methods on the view.
view.set_data(series, cx);
view.set_loader(loader);
view.load_latest(cx);
view.scroll_to_real_time(cx);
if let Some(id) = view.create_indicator(
    PaneId(1),
    IndicatorKey::default_for(IndicatorKind::Macd),
    cx,
) {
    view.open_param_dialog(id, cx);
}
let svg = view.export_svg(&SvgExportOptions::default());
```

`bool`을 반환하는 메서드는 상태가 실제로 바뀌었는지 보고합니다(같은 값, 알 수 없는 id, 실행할 수 없는 동작은 `false` 반환). 인스턴스를 할당하거나 목록 전체를 받는 메서드는 `Option`, `Result`, 또는 새 id를 반환합니다. 다시 그리기가 필요한 변경 메서드는 GPUI `cx` 컨텍스트를 받아 스스로 뷰에 알리지만, `push_tick`과 `push_bar`는 예외로 뷰를 더티로 표시할 뿐 다시 그리기 트리거는 호스트에 맡깁니다.

## 생성자와 상태 쿼리

| 메서드 | 동작 |
|---|---|
| `new(series, config, theme, cx)` | 초기 시리즈, `ChartConfig`, 기본 테마로 뷰 엔티티를 만듭니다. 창이나 루트는 만들지 않습니다. |
| `layout()` | 현재 패널 구성(구분선 드래그는 패널 높이 비율을 즉시 갱신). |
| `solved_layout()` | 마지막 프레임에서 해석된 레이아웃. 첫 페인트 전에는 `None`. |
| `maximized_pane()` | 현재 최대화된 패널. 전체 레이아웃 표시 중에는 `None`. |
| `axis_layout_options()` | 현재 시간축 높이, 외부 축 너비, 패널 간격(논리 px). |
| `set_axis_layout_options(options, cx)` | 해당 축 레이아웃 옵션을 원자적으로 교체합니다. 변경 여부를 반환합니다. |
| `state()` | 현재 코어 차트 상태: 뷰포트, 자동 추적, 십자선, 리비전. |
| `viewport()` | 논리 px 단위의 현재 뷰포트 스냅샷. |
| `interaction()` | 현재 코어 상호작용 상태(대기 중인 팬, 팬 중, 십자선, 그리기 중, ...). |
| `resizing_divider()` | 현재 드래그 중인 패널 구분선 인덱스. 0은 패널 0과 1 사이. |
| `frame_stats()` | 마지막으로 완료된 페인트의 통계(프레임 타이밍, 더티 플래그 소비, 실시간 업데이트). |
| `marker_layout_stats()` | 가장 최근에 빌드된 씬의 `MarkerLayoutStats`. 씬 캐시가 존재하기 전에는 기본값입니다. 마커/뷰포트 변경은 다음 성공한 prepaint 이후에 이를 갱신하며, 씬 캐시를 지우면 씬이 다시 빌드될 때까지 기본값을 반환합니다. |
| `text_cache_stats()` | 누적 텍스트 캐시 통계. |
| `accessibility_summary()` | 현지화된 접근성 요약: 심볼, 주기, 바 수, 오버레이 수, 선택, 활성 도구, 테마. |

## 패널

| 메서드 | 동작 |
|---|---|
| `create_indicator_pane(key, insert, cx)` | 새 지표 패널과 그 내장 인스턴스를 원자적으로 생성합니다. `insert: PaneInsert`는 `After(PaneId)` 또는 `End`. 잘못된 key, 알 수 없는 `After` 대상, 패널/지표 id 소진 시 `None`을 반환하며 레이아웃과 상태는 변하지 않습니다. |
| `create_registered_indicator_pane(key, insert, cx)` | 등록된 사용자 정의 정의로 같은 원자적 생성을 수행합니다. `Result<(PaneId, IndicatorId), IndicatorBuildError>`를 반환하며, 알 수 없는 대상이나 id 소진 시 `Invalid`. |
| `remove_pane(pane, cx)` | 메인이 아닌 패널과 그 지표를 제거합니다. 메인 패널 또는 알 수 없는 id는 `false`. 나머지 패널 id는 다시 번호가 매겨지지 않으며, 최대화된 패널을 제거하면 먼저 전체 레이아웃을 복원합니다. |
| `set_pane_height_ratio(pane, ratio, cx)` | 구성된 높이 가중치만 기록합니다. 유한하고 `> 0`인 ratio가 필요하며, 변경 여부를 반환하고, 성공 시 `PanesChanged`를 발생시키며, 지오메트리를 다시 풀거나 상호작용을 초기화하지 않습니다. |
| `set_pane_maximized(pane, cx)` | 한 패널을 최대화(`Some`)하거나 전체 레이아웃을 복원(`None`)합니다. 임시 단일 패널 레이아웃만 풀기 때문에 `layout()`은 전체 구성을 유지합니다. 변경이 없거나 알 수 없는 패널이면 `false`. |

`maximized_pane()`은 현재 최대화된 패널 또는 `None`을 반환합니다.

## 데이터와 로드

| 메서드 | 동작 |
|---|---|
| `set_data(series, cx)` | 시리즈를 교체합니다: 로더를 `Idle`로 재설정, 지표를 다시 작성, 캐시와 십자선을 지우고 알립니다. 자동 추적이 뷰포트를 오른쪽 끝으로 되돌릴지 결정합니다. |
| `set_turnover(turnover, cx)` | 현재 시리즈의 거래대금 열을 설정하거나 해제하고 지표를 다시 작성합니다. `Result<(), SeriesError>` 반환. |
| `push_tick(tick)` | 버킷에 정렬된 틱을 형성 중인 바에 적용합니다. 유효한 업데이트는 뷰를 더티로 표시할 뿐 알리지 않습니다. |
| `push_bar(bar, turnover)` | `Series::apply_bar`를 통해 완전한 실시간 바를 적용합니다. 유효한 업데이트는 뷰를 더티로 표시할 뿐 알리지 않습니다. `Result<BarOutcome, SeriesError>`를 반환합니다. |
| `realtime_status()` | 현재 `RealtimeStatus`: `Idle`, `Unsupported`, `Subscribing`, `Subscribed`, `Error`. |
| `restart_realtime(cx)` | 현재 세션을 해체하고 현재 심볼과 주기로 구독을 시작합니다. 로더가 요청을 수락했는지 반환합니다. 로더가 없거나 시리즈가 비어 있으면 `Idle`이 되고 `false`를 반환하며, 로더가 구독을 지원하지 않으면 `Unsupported`가 되고 `false`를 반환합니다. |
| `stop_realtime(cx)` | 현재 구독 세션을 중지하고 상태나 리소스가 실제로 해제되었는지 반환합니다. 상태는 `Idle`로 돌아갑니다. |
| `series()` | 현재 `Series` 참조. |
| `set_loader(loader)` | 로드 API가 사용하는 비동기 `DataLoader`를 설치합니다. |
| `load_latest(cx)` | 최신 페이지를 요청합니다. 로더가 없으면 `false`. |
| `load_older(cx)` | 이전 페이지 하나를 요청합니다. 로드되었고 더 이전 기록이 있으며 시리즈가 비어 있지 않고(첫 바가 있음) older 요청이 진행 중이 아닐 때만 `true`. |
| `retry_load(cx)` | 마지막 재시도 가능한 실패를 재시도합니다. 로더가 없거나 오류가 재시도 가능하지 않으면 `false`. |
| `switch_symbol(symbol, cx)` | 심볼을 전환합니다: 시리즈를 비우고, 지표를 다시 작성하고, 뷰포트를 재설정하고, Latest 요청을 시작합니다. 로더가 없으면 `false`. |
| `switch_period(period, cx)` | 같은 재설정 순서로 주기를 전환합니다. 로더가 없으면 `false`. |
| `apply_load_result(ticket, result, cx)` | 로더 결과를 `RequestTicket`에 대해 적용하고 `LoadApply` 결과(`Stale`, `Ignored`, `Replaced`, `Prepended`, `Failed`)를 반환합니다. |
| `load_status()` | 현재 `LoadStatus`(`Idle`, `Loading`, `Loaded`, `Error`). |
| `loader_generation()` | 현재 로드 세대. 새로고침, 전환, Latest 재시도에서 전진합니다. |
| `has_more_older()` | 페이징을 위해 더 이전 기록이 있는지 여부. |
| `is_loading_latest()` | Latest 요청이 진행 중인지 여부. |
| `is_loading_older()` | 이전 페이지 요청이 진행 중인지 여부. |
| `is_realtime_dirty()` | 실시간 틱 또는 바 업데이트가 다음 prepaint를 기다리는지 여부. |
| `load_retry_rect()` | 로드 배너의 재시도 히트 영역 캐시(배너가 현재 유효한 경우). |
| `load_banner_layout()` | 로드 배너 레이아웃 캐시. 아직 그리지 않았거나 오래되면 `None`. |

`push_bar`는 `push_tick`과 같은 규칙을 따릅니다. 유효한 업데이트는 뷰를 더티로 표시하고 대기 중인 업데이트를 셀 뿐이며, 다음 프레임은 호스트가 스케줄합니다. 로더가 `subscribe`를 구현하고 로드된 시리즈가 비어 있지 않으면 Latest 로드가 성공할 때 실시간 구독이 자동으로 시작됩니다. `set_loader`, `set_data`, `switch_symbol`, `switch_period`, `load_latest`, Latest의 `retry_load`, 뷰 삭제는 현재 세션을 먼저 해체합니다. `load_older`와 Older 재시도는 구독을 건드리지 않습니다. 구독 실패나 미지원은 `LoadStatus`나 시리즈를 변경하지 않습니다. 구독 상태 변화는 다른 이벤트 종류 뒤에 `RealtimeStatusChanged` 이벤트로 보고됩니다.

## 뷰포트와 좌표

| 메서드 | 동작 |
|---|---|
| `set_viewport(viewport, cx)` | 프로그래밍 방식 뷰포트 갱신. 플롯 너비를 알면 합법적 범위로 클램프됩니다. 자동 추적을 갱신하고 이전 페이지 자동 로드를 트리거할 수 있습니다. `VisibleRangeChanged`만 발생시키며 `ViewportAction`은 발생시키지 않습니다. |
| `scroll_by_distance(pane, distance_px, cx)` | 픽셀 거리로 수평 스크롤합니다. 양수는 새 데이터 방향, 음수는 이전 데이터 방향. |
| `scroll_to_data_index(pane, data_index, cx)` | 연속 데이터 인덱스(소수 허용)를 수평 중앙으로 스크롤하고 확대 수준을 유지합니다. |
| `scroll_to_timestamp(pane, timestamp_ms, cx)` | UTC 밀리초 타임스탬프(바 사이 허용)를 수평 중앙으로 스크롤합니다. |
| `scroll_to_real_time(cx)` | 최신 데이터로 돌아가고 자동 추적을 다시 켭니다. |
| `zoom_at_coordinate(pane, factor, anchor_x, cx)` | 씬 로컬 논리 px의 x 좌표를 중심으로 패널을 확대합니다. `factor > 1`은 확대. |
| `zoom_at_data_index(pane, factor, data_index, cx)` | 연속 데이터 인덱스를 중심으로 확대합니다. `factor > 1`은 확대. |
| `zoom_at_timestamp(pane, factor, timestamp_ms, cx)` | UTC 밀리초 타임스탬프를 중심으로 확대합니다. `factor > 1`은 확대. |
| `convert_to_pixel(pane, data_index, price)` | 마지막으로 작성된 씬을 사용해 연속 데이터 인덱스와 가격을 씬 로컬 논리 픽셀로 변환합니다. |
| `convert_timestamp_to_pixel(pane, timestamp_ms, price)` | UTC 밀리초 타임스탬프에서 시작하는 같은 변환. |
| `convert_from_pixel(pane, position)` | 씬 로컬 논리 픽셀에서 연속 데이터 인덱스와 가격으로의 역변환. |
| `convert_to_pixel_on_axis(pane, axis_id, data_index, price)` | 특정 Y축으로 변환합니다. 알 수 없는 축 id는 `None` 반환(주 축 폴백 없음). |
| `convert_timestamp_to_pixel_on_axis(pane, axis_id, timestamp_ms, price)` | 특정 Y축에서 타임스탬프로 하는 같은 변환. |
| `convert_from_pixel_on_axis(pane, axis_id, position)` | 특정 Y축에서의 역변환. |
| `visible_range(pane)` | 패널의 가시 데이터 인덱스 범위. 양쪽에 그려지는 한 바 오버스캔 포함. |
| `zoom_enabled()` | 사용자 제스처와 단축키로 확대/축소가 가능한지. 기본값 `true`. |
| `scroll_enabled()` | 사용자 제스처와 단축키로 팬이 가능한지. 기본값 `true`. |
| `set_zoom_enabled(enabled)` | 사용자 휠/키보드 확대/축소와 `ZoomIn`/`ZoomOut` 동작을 활성/비활성화합니다. 같은 값이면 `false`를 반환하고, 다시 그리지 않으며 십자선이나 선택을 지우지 않습니다. 프로그래밍 방식 `zoom_at_*`는 항상 사용 가능합니다. |
| `set_scroll_enabled(enabled)` | 사용자 드래그/키보드 팬과 `Scroll*` 동작을 활성/비활성화합니다. 같은 값이면 `false`를 반환하고, 다시 그리지 않으며 십자선이나 선택을 지우지 않습니다. 프로그래밍 방식 `scroll_*`와 `set_viewport`는 항상 사용 가능합니다. |

각 `scroll_*` / `zoom_at_*` 메서드는 `true`를 반환하고 뷰포트가 실제로 바뀐 경우 `VisibleRangeChanged` 뒤에 `ViewportAction` 하나를 발생시킵니다. `zoom_at_*`의 kind는 `Zoom`, `scroll_*`와 `scroll_to_real_time`은 `Scroll`입니다. 패널은 명시적으로 전달된 패널이며, `scroll_to_real_time`은 유효 레이아웃의 첫 번째 가시 패널입니다. `set_viewport`는 `VisibleRangeChanged`만 발생시키고 `ViewportAction`은 발생시키지 않습니다. 모든 이벤트와 고정 디스패치 순서는 [이벤트](events.md)를 참고하세요.

뷰가 `ChartLinkGroup`에 속해 있으면([뷰 연결](#view-linking-gpui) 참조), 메인 패널의 표시 시간 창이나 십자선에 대한 모든 로컬 변경(제스처, 이 뷰포트 메서드, 데이터/실시간 업데이트, 리사이즈, 최대화/복원, 컴팩트 가격축 전환, 자동 추적 재배치 포함)은 로컬 상태 업데이트와 로컬 이벤트 뒤에 브로드캐스트됩니다. 피어는 내부 경로를 통해 연결된 상태를 조용히 적용하고 기존의 `VisibleRangeChanged`/`CrosshairChanged` 이벤트를 각자 발생시킵니다. 연결 적용은 `ViewportAction`을 발생시키지 않으며 다시 브로드캐스트하지 않습니다.

## 지표

| 메서드 | 동작 |
|---|---|
| `indicators()` | 현재 `IndicatorSet`(항목, 매개변수 키, 출력, 출력별 표시 여부). |
| `create_indicator(pane, key, cx)` | 패널의 주 축에 내장 지표 인스턴스를 생성합니다. 잘못된 키나 알 수 없는 패널은 `None`. |
| `create_indicator_on_axis(pane, key, y_axis_id, cx)` | 특정 Y축에 바인딩된 내장 인스턴스를 생성합니다. 알 수 없는 축 id는 주 축으로 정규화. |
| `remove_indicator(id, cx)` | 인스턴스를 제거합니다. 지표가 남지 않은 메인 외 패널도 제거됩니다. |
| `toggle_indicator_output(id, output_index, cx)` | 출력 하나의 표시 여부를 반전(범례에서 클릭하는 것과 같은 효과). |
| `set_indicator_key(id, key, cx)` | 대화상자 밖에서 내장 인스턴스의 매개변수 키를 교체합니다. 출력 표시 여부를 유지하고 실패 시 이전 인스턴스를 건드리지 않습니다. |
| `open_param_dialog(id, cx)` | 인스턴스의 매개변수 대화상자를 엽니다. 알 수 없는 id나 매개변수 없는 지표는 `false`. |
| `confirm_param_dialog(cx)` | 대화상자 값을 검증하고 적용합니다. 잘못된 입력은 대화상자를 열어 두고 오류 표시. |
| `cancel_param_dialog(cx)` | 매개변수를 바꾸지 않고 대화상자를 닫습니다. |
| `param_dialog()` | 현재 매개변수 대화상자 상태 또는 `None`. |
| `register_indicator(definition)` | Rust `IndicatorDefinition`을 이 뷰의 레지스트리에 등록합니다. 중복 id와 잘못된 메타데이터를 거부. |
| `indicator_registry()` | 뷰의 사용자 정의 지표 레지스트리(내장은 나열되지 않음). |
| `create_registered_indicator(pane, key, cx)` | 등록된 정의로 패널의 주 축에 인스턴스를 생성합니다. |
| `create_registered_indicator_on_axis(pane, key, y_axis_id, cx)` | 특정 Y축에 바인딩된 등록 인스턴스를 생성합니다(알 수 없는 축 id는 주 축으로 폴백). |
| `set_registered_indicator_params(id, key, cx)` | 등록 인스턴스의 매개변수를 교체합니다(같은 정의만). 실패 시 이전 인스턴스 유지. |
| `set_indicator_catalog(Option<Arc<IndicatorCatalog>>) -> bool` / `indicator_catalog()` | 공유 읽기 전용 카탈로그 장착/해제(`Arc`가 바뀔 때만 `true`, 재구성·`notify` 없음) 또는 조회. |
| `set_indicator_output_style(id, output, style, cx) -> bool` / `clear_indicator_output_style(id, output, cx) -> bool` / `indicator_output_style(id, output)` | 출력별 `IndicatorOutputStyle` 설정/해제/조회. 잘못됐거나 같은 값이면 notify 없이 `false`, 변경 시 장면 캐시를 지우고 notify. |
| `indicator_snapshots() -> Vec<IndicatorSnapshot>` | 추가 순서대로 `IndicatorSnapshot { spec, pane, y_axis_id, outputs }`를 부작용 없이(`notify`/캐시 변경 없음) 읽기 전용 캡처(캡처만 가능). |

## Y축

| 메서드 | 동작 |
|---|---|
| `y_axes(pane)` | 패널에 구성된 Y축을 그리기 순서로 반환합니다. 첫 번째가 주 축. |
| `y_axis(pane, axis_id)` | 안정된 id로 구성된 Y축 하나 조회. |
| `y_axis_layouts(pane)` | 최신 레이아웃에서 패널 축의 해석된 사각형. |
| `axis_scales(pane)` | 마지막으로 작성된 씬의 축별 해석된 가격 스케일. |
| `price_scale(pane)` | 마지막으로 작성된 씬의 패널 주 축 해석된 스케일. |
| `add_y_axis(pane, axis, cx)` | 런타임에 Y축 인스턴스를 추가합니다. 중복 id와 알 수 없는 패널 거부. |
| `update_y_axis(pane, axis, cx)` | id로 기존 Y축 구성을 교체합니다. |
| `remove_y_axis(pane, axis_id, cx)` | Y축을 제거합니다. 여기에 명시적으로 바인딩된 지표는 주 축으로 되돌아갑니다. |
| `set_indicator_axis(id, y_axis_id, cx)` | 지표 인스턴스를 패널의 Y축에 바인딩합니다. `None` 또는 알 수 없는 id는 주 축. |

## Overlay와 도구 모음

| 메서드 | 동작 |
|---|---|
| `overlays()` | 그리기 순서로 모든 Overlay. |
| `overlay(id)` | id로 Overlay 하나 조회. |
| `selected_overlay()` | 기본 선택 Overlay id 또는 `None`. |
| `selected_overlays()` | 선택된 모든 id를 그리기 순서대로 반환합니다. 숨겨진 객체는 제외됩니다. |
| `select_overlay(id, cx)` | 표시 중인 Overlay를 선택합니다. |
| `select_overlays(ids, primary, cx)` | 선택을 중복 제거된 표시 중 id와 기본 id로 원자적으로 교체합니다(마지막으로 선택된 id 또는 `None`으로 폴백). |
| `toggle_overlay_selection(id, cx)` | 선택에서 표시 중인 객체 하나를 토글합니다. 추가하면 해당 객체가 기본 선택이 됩니다. |
| `clear_overlay_selection(cx)` | 모든 선택을 해제합니다. |
| `select_all_overlays(cx)` | 그리기 순서대로 표시 중인 모든 Overlay를 선택합니다. |
| `active_overlay_tool()` | 활성 일회성 그리기 도구, 선택 모드에서는 `None`. |
| `set_overlay_tool(tool, cx)` | 그리기 도구를 활성화하거나 선택 모드로 되돌립니다. 상호작용 임시 상태를 재설정하고 십자선을 지웁니다. |
| `delete_selected_overlay(cx)` | 잠겨 있지 않으면 기본 선택 Overlay를 삭제합니다(레거시 단일 대상 API). |
| `delete_selected_overlays(cx)` | 선택된 잠금 해제 Overlay를 모두 하나의 기록 항목으로 삭제합니다. 잠긴 선택은 남습니다. |
| `set_selected_overlays_locked(locked, cx)` / `set_selected_overlays_visible(visible, cx)` | 선택에 대해 잠금 또는 표시 여부를 일괄 편집합니다. 무언가 바뀌면 `true`를 반환합니다. |
| `apply_overlay_style_patch_to_selected(patch, cx)` | 선택된 잠금 해제 Overlay 모두에 `OverlayStylePatch`를 적용합니다. 제공된 필드만 바뀝니다. |
| `remove_overlay(id, cx)` | 지정한 id의 잠금 해제된 Overlay를 삭제합니다. 알 수 없는 id나 잠긴 객체는 부작용 없이 `false`를 반환합니다. 선택된 Overlay를 삭제하면 선택이 해제됩니다. 활성 그리기 도구는 유지되고 그리는 중인 초안은 버려지며 포인터 임시 상태와 십자선이 초기화됩니다. 이 메서드와 달리 `clear_overlays`는 잠긴 객체도 삭제하고 활성 도구를 초기화합니다. |
| `overlay_ids(&OverlayFilter) -> Vec<OverlayId>` / `remove_overlays(&[OverlayId], cx) -> OverlayRemoval` | id를 조회하거나 중복 제거한 id를 삭제하며 잠긴 객체(`skipped_locked`, 절대 강제 삭제 않음)와 알 수 없는 id(`skipped_unknown`)를 건너뜁니다. 삭제가 비어 있지 않을 때만 `OverlaysChanged` 1회와 최대 1회의 `SelectionChanged`를 발생시키며, 그 외에는 부작용이 없습니다. |
| `remove_overlays_matching(&OverlayFilter, cx) -> OverlayRemoval` | 조회 후 삭제합니다. 일치하는 잠긴 객체를 피하려면 `locked: Some(false)`를 전달하세요. `clear_overlays`와 달리 잠긴 객체를 절대 강제 삭제하지 않습니다. |
| `set_selected_overlay_hex_color(hex, cx) -> Result<bool, HexColorError>` | 선택된 잠금 해제 Overlay에 `#RRGGBB`/`#RRGGBBAA` 적용(형식 오류 `Err`, 미선택/잠금/미변경 `Ok(false)`). |
| `overlay_style_hex_input_rect()` / `overlay_style_hex_input_state()` | 읽기 전용 hex 입력 상자 `Option<Rect>`와 `Option<(&str, bool)>`(패널 숨김 시 `None`). |
| `set_overlay_locked(id, locked, cx)` | 잠금 상태를 설정합니다. |
| `set_overlay_visible(id, visible, cx)` | 표시 여부를 설정합니다. 선택된 객체를 숨기면 선택도 해제됩니다. |
| `clear_overlays(cx)` | 모든 Overlay(잠긴 것 포함)를 제거하고 선택과 활성 도구를 초기화합니다. |
| `replace_overlays(overlays, cx)` | 목록 전체를 원자적으로 교체합니다. 검증 실패 시 현재 상태 유지. |
| `create_overlay(kind, anchors, cx)` | 데이터 앵커로 완성된 Overlay를 생성하고 새 id를 반환합니다. |
| `set_overlay_style(id, style, cx)` | Overlay 스타일을 교체합니다. 잘못된 스타일, 알 수 없는 id, 잠긴 객체는 `false`. |
| `set_overlay_text(id, text, cx)` | 잠금 해제된 텍스트 Overlay의 텍스트를 업데이트합니다(비어 있지 않은 단일 줄, 최대 160 유니코드 스칼라 값). |
| `editing_overlay_text()` | 현재 호스트 모달 쓰기 되돌림을 기다리는 텍스트 Overlay의 id, 또는 `None`. |
| `begin_overlay_text_edit(id, cx)` | 기존의 표시 중이고 잠금 해제된 텍스트 Overlay에 대해 호스트 모달 편집 상태에 들어가고, 실행 취소/다시 실행과 제스처를 차단하며 `OverlayTextEditRequested`를 발생시킵니다. |
| `commit_overlay_text_edit(id, text, cx)` | 호스트 텍스트를 검증하고 `ChartState::set_overlay_text`를 통해 기록하며(하나의 기록 항목), 편집 상태를 지우고 `OverlaysChanged`를 `OverlayTextEditClosed { committed: true }`보다 먼저 발생시킵니다. 잘못됨/변경 없음/숨김/잠금 경우는 Overlay 가이드를 따릅니다. |
| `cancel_overlay_text_edit(cx)` | 쓰기 없이 편집 상태를 지우고 `OverlayTextEditClosed { committed: false }`를 발생시킵니다. |
| `copy_selected_overlays()` | 현재 선택(잠김/숨김 객체 포함)에 대해 `Option<OverlayClipboard>`를 반환합니다. 기록은 바뀌지 않습니다. |
| `cut_selected_overlays(cx)` | 선택된 모든 객체가 잠금 해제되어 있을 때만 선택을 복사하고 원자적으로 삭제합니다. 그렇지 않으면 부작용 없이 `None`. |
| `paste_overlays(clipboard, offset, cx)` | 배치를 검증하고 새 id를 할당하며 상대 기하, 스타일, 텍스트, 표시 여부를 유지하고 복사본의 잠금을 해제하고 선택하며 하나의 기록 항목을 남깁니다. 새 id 또는 `OverlayClipboardError`를 반환합니다. |
| `duplicate_selected_overlays(cx)` | 십자선과 무관하게 고정된 10바 상당 시간 오프셋으로 복사 후 붙여넣습니다. |
| `overlay_hit_at(position)` | 씬 로컬 논리 지점을 핸들과 Overlay 본체에 대해 히트 테스트합니다. |
| `overlay_handle_rects()` | 선택된 표시 Overlay의 핸들 사각형(씬 로컬 논리 px). |
| `overlay_toolbar_layout()` | 플랫 Overlay 도구 모음의 읽기 전용 레이아웃(창 로컬 논리 px). 비활성 상태이거나 아직 그리지 않았으면 `None`. |
| `overlay_toolbar_button_rect(action)` | 최신 레이아웃에서 도구 모음 버튼 하나의 사각형. |
| `expanded_overlay_tool_group()` | 그룹 모드가 켜져 있고 메뉴가 열려 있을 때 현재 펼쳐진 도구 모음 그룹. |
| `toggle_overlay_tool_group(group, cx)` | 그룹형 도구 모음 메뉴를 열거나 닫거나 전환합니다. |
| `close_overlay_tool_group(cx)` | 열린 그룹형 도구 모음 메뉴를 닫습니다. |
| `overlay_grouped_toolbar_layout()` | 그룹형 도구 모음과 열린 메뉴의 읽기 전용 레이아웃. |
| `overlay_style_editor_layout()` | 선택 Overlay 스타일 패널이 표시 중일 때의 읽기 전용 레이아웃. |
| `overlay_style_editor_control_rect(action)` | 스타일 패널 컨트롤 하나의 사각형. |
| `apply_overlay_style_editor_action(action, cx)` | `set_overlay_style`을 통해 스타일 패널 작업을 적용합니다. |
| `apply_overlay_toolbar_action(action, cx)` | 도구 모음 작업(선택, 도구, 삭제, 잠금 전환, 테마 전환)을 공개 Overlay API를 통해 적용합니다. |

## 기록과 트랜잭션

| 메서드 | 동작 |
|---|---|
| `history_depth()` | `(undo_depth, redo_depth)`를 반환합니다. |
| `can_undo()` / `can_redo()` | 실행 취소 또는 다시 실행 항목을 하나 사용할 수 있는지 여부. |
| `undo(cx)` / `redo(cx)` | 이전/다음 Overlay와 선택 스냅샷을 복원합니다. 파라미터 대화상자, 호스트 모달 텍스트 편집, 활성 포인터 세션, 제스처 트랜잭션, 구분선 드래그가 진행 중이면 `false`를 반환하고 아무것도 하지 않습니다. |
| `clear_edit_history(cx)` | 두 스택을 버립니다. 기록이 없으면 `false`를 반환합니다. |
| `begin_edit_transaction()` | 호스트 다단계 편집 트랜잭션을 엽니다. 이미 활성 상태이거나 기록이 비활성화되어 있으면 `false`를 반환합니다. |
| `commit_edit_transaction(cx)` | 트랜잭션 시작 이후의 모든 편집을 하나의 실행 취소 항목으로 커밋합니다. |
| `cancel_edit_transaction(cx)` | 기록을 남기지 않고 트랜잭션 전 스냅샷을 복원합니다. |

`ChartConfig::history_capacity`의 기본값은 `DEFAULT_HISTORY_CAPACITY`(100)이며 `0`은 기록을 비활성화합니다. 포인터 드래그, 그리기, 마퀴 제스처도 같은 트랜잭션 메커니즘을 사용합니다. 선택과 기록 변경은 문서화된 순서로 `SelectionChanged`/`OverlaysChanged`/`HistoryChanged`를 발생시킵니다.

## 워크스페이스 스냅샷

워크스페이스 영속화는 뷰의 메서드가 아니라 크레이트 루트(`klinegp::workspace_store`)에서 다시 내보내는 자유 함수로 제공됩니다:

| 함수 | 동작 |
|---|---|
| `capture_workspace(&view) -> Result<WorkspaceEnvelope, WorkspaceError>` | Overlay(중첩 형식 v2), 지표, 패널 레이아웃과 Y축, `chart_style`, `display`, `time_zone`, `theme_overrides`를 캡처합니다. 데이터, 뷰포트, 선택, 활성 도구, 마커 상호작용, 로케일, 단축키, 창 구조는 포함하지 않습니다. 고정 시간대는 `WorkspaceTimeZone::Fixed`로, IANA 식별자가 있는 리졸버는 `WorkspaceTimeZone::Iana`로 저장하며, 그 밖의 사용자 리졸버는 `WorkspaceError::UnsupportedTimeZone`을 반환합니다. |
| `serialize_workspace(&envelope)` / `deserialize_workspace(&str)` | `WorkspaceError`를 사용하는 엄격한 JSON 왕복; `WORKSPACE_FORMAT_VERSION = 2`. v2 문서는 `time_zone`을 `{"kind":"fixed","offset_minutes":480}` 또는 `{"kind":"iana","identifier":"Asia/Shanghai"}`로 저장하고 `display`에서 `timezone_minutes`를 제거합니다. v1 문서(`display.timezone_minutes`)는 계속 읽을 수 있고 고정 시간대로 매핑되며 `show_timezone_suffix`를 보존한 채 v2로 다시 기록됩니다. v2 IANA 시간대를 읽으려면 `iana-timezone` feature가 필요합니다. |
| `apply_workspace(view, cx, &envelope, &RestoreOptions { strategy })` | `RestoreReport`를 반환하는 원자적 복원. 모든 검증이 통과한 뒤에만 캡처된 차트 시간대와 표시 옵션을 설정합니다. `RestoreStrategy::Strict`는 모든 불일치를 거부하고, `SkipUnknown`은 등록되지 않은 사용자 지표만 건너뛰고 `skipped_indicators`에 보고합니다. `UnsupportedTimeZone`(사용자 리졸버, feature 비활성, 빈 식별자나 알 수 없는 IANA 식별자) 또는 `InvalidDisplay { field, reason }`(v1의 `timezone_minutes`, v2의 `time_zone.offset_minutes`) 같은 실패는 뷰를 변경하지 않습니다. |

성공한 복원은 선택, 활성 도구, 파라미터 대화상자, 스타일 입력, 마커 호버/고정, 십자선, 상호작용 임시 상태, 편집 기록을 지웁니다. 대기 중인 텍스트 편집을 `OverlayTextEditClosed { committed: false }`로 취소하고 시리즈 데이터, 뷰포트, 자동 추적, 기본 테마, 로케일, 단축키, 호스트 마커는 유지합니다.

## 이벤트 마커

| 메서드 | 동작 |
|---|---|
| `markers()` | 현재 이벤트 마커를 호스트 순서로 반환합니다. |
| `replace_markers(markers, cx)` | 마커 목록 전체를 트랜잭션 방식으로 검증하고 교체합니다. 동일한 목록은 아무것도 하지 않으며 실패 시 이전 목록과 상호작용 상태를 유지합니다. |
| `clear_markers(cx)` | 마커와 호버 및 고정 상세 상태를 지웁니다. |
| `marker_layout_stats()` | 마지막 성공한 씬 빌드의 프레임별 `MarkerLayoutStats`(씬이 없으면 기본값). 필드 의미와 불변식은 [이벤트 마커](markers.md)를 참조하세요. |
| `hovered_marker()` | 현재 호버 요약을 표시하는 마커의 id(있으면). |
| `active_marker()` | 상세 카드가 고정된 마커의 id(있으면). |
| `dismiss_marker_detail(cx)` | 고정된 상세 카드만 닫고 마커 목록은 유지합니다. |

마커는 표시 전용이며 Overlay와 작업 영역 스냅샷에서 분리되어 있습니다. 0.8.0부터 `ChartMarker.pane`은 유효 레이아웃의 모든 패널(기본값 `PaneId(0)`)을 대상으로 하며, 모양은 `Bubble`/`Dot`/`Flag`, 색상은 `OverlayColor`를 사용하고, 키보드 동작 `PreviousMarker`/`NextMarker`(기본 `[`/`]`)는 패널 전반에서 세부를 가진 배치 마커를 탐색합니다. 고정 카드와 키보드 탐색은 GPUI 전용입니다. 영속화는 `klinegp::marker_store`를 통한 호스트 측입니다. 의미와 제한은 [이벤트 마커](markers.md)를 참조하세요.

## 뷰 연결(GPUI)

| 메서드 | 동작 |
|---|---|
| `link_group()` | 현재 `Option<&ChartLinkGroup>`을 반환하며, 뷰가 그룹에 없으면 `None`입니다. |
| `set_link_group(group, cx) -> bool` | 그룹에 참여, 전환 또는 탈퇴합니다. `Some(group)`은 이전 그룹(있는 경우)에서 등록 해제하고 새 그룹에 뷰의 약한 엔티티를 등록하며 현재 시간 창을 기준선으로 저장합니다. `None`은 현재 그룹에서 탈퇴합니다. 뷰가 이미 같은 공유 그룹에 있거나 `None`을 전달했을 때 이미 그룹 밖이면 `false`를 반환합니다. 연결/전환/탈퇴는 뷰포트나 십자선을 즉시 동기화하지 않고, 알리지 않으며, `ChartState`, 씬 캐시 또는 이벤트를 변경하지 않습니다. |

`ChartLinkGroup::new()`는 빈 그룹을 만들고, 복제본은 하나의 멤버십 테이블을 공유합니다(메인 스레드에서만 사용 가능). `member_count()`는 살아 있는 멤버를 보고하고 해제된 뷰를 정리합니다. 멤버는 약한 엔티티 참조로 보관되므로 그룹이 뷰의 수명을 연장하지 않으며, 해제된 뷰는 그룹에서 지연 제거됩니다. 그룹은 호스트가 생성하고 호스트가 보관하며(전역 레지스트리 없음), 직렬화되지 않고 `workspace_store`에 들어가지 않으며 `ChartEvent` 페이로드의 일부가 아닙니다. 동기화 계약은 [인터랙션과 단축키](interaction.md)를 참조하세요.

## 테마, 로케일 및 표시

| 메서드 | 동작 |
|---|---|
| `theme()` | 현재 적용 중인 테마(기본 테마와 재정의 합성). |
| `base_theme()` | 재정의 없는 기본 테마. |
| `theme_overrides()` | 현재 부분 재정의 레이어. |
| `set_theme(theme, cx)` | 기본 테마를 교체합니다. 기존 재정의는 유지되어 위에 적용됩니다. |
| `toggle_theme(cx)` | 다크/라이트를 전환합니다(다크에서 라이트로, 다른 기본 테마는 다크로). |
| `is_light_theme()` | 기본 테마가 라이트 사전 설정인지 여부(재정의는 영향 없음). |
| `set_theme_overrides(overrides, cx)` | 부분 토큰 재정의를 교체합니다. 같은 값이면 `false`. |
| `clear_theme_overrides(cx)` | 모든 재정의를 지우고 기본 테마를 복원합니다. |
| `locale()` | 현재 UI 언어. |
| `set_locale(locale, cx)` | UI 언어를 전환하고 열린 매개변수 대화상자를 다시 번역하며 텍스트/씬 캐시를 지웁니다. |
| `display_options()` | 전역 표시 옵션: 가격 정밀도, 거래량 정밀도, 천 단위 구분, 후행 0 접기, 툴팁 접미사. 심볼별 덮어쓰기는 `symbol_meta()`로 노출됩니다. |
| `set_display_options(options, cx)` | 표시 옵션을 교체합니다. 같은 값이면 `false`. 0.9.0부터 시간대는 표시 옵션에 없으므로 `set_time_zone`을 사용하세요. |
| `time_zone()` | 현재 차트 수준 `ChartTimeZone`(기본값 `Fixed(TimeZoneOffset::UTC)`). |
| `set_time_zone(zone, cx)` | 차트 수준 시간대를 교체합니다. 같으면 `false`(고정 오프셋은 값으로, 리졸버는 `Arc::ptr_eq`로 비교). 실제로 바뀌면 Scene 캐시를 무효화하고 `ui_revision`을 증가시키며 알립니다. Entity를 다시 만들지 않으며 데이터, 지표, Overlay, 선택, 뷰포트, 숫자 서식도 바꾸지 않습니다. |
| `symbol_meta()` | 현재 심볼별 표시 메타데이터. 설정되지 않으면 `None`. |
| `set_symbol_meta(meta, cx)` | 심볼별 메타데이터를 교체하거나 지웁니다. 두 정밀도 필드는 `0..=MAX_PRICE_PRECISION`으로 클램프되며, 정규화된 값이 같으면 장면 캐시 무효화, `ui_revision` 증가, 알림 없이 `false`를 반환합니다. 값이 바뀌면 캐시를 무효화하고 `ui_revision`을 증가시키며 알림을 보내고 `true`를 반환합니다. 시리즈, 지표, 뷰포트, 오버레이는 변경하지 않습니다. |
| `chart_style()` | 현재 메인 차트 스타일. |
| `set_chart_style(style, cx)` | 메인 차트 스타일(캔들, OHLC, 영역, ...)을 전환합니다. 같은 값이면 `false`. |
| `tick_formatters()` | 현재 가격축/시간축 눈금 포매터. |
| `set_tick_formatters(formatters, cx)` | 축 눈금 포매터를 교체합니다. 설정하지 않은 축은 내장 레이블을 유지. |
| `tooltip_formatter()` | 현재 OHLC 툴팁 포매터. |
| `set_tooltip_formatter(formatter, cx)` | OHLC 툴팁 포매터를 교체합니다. 설정하지 않으면 내장 7행을 유지. |
| `hotkeys()` | 현재 핫키 바인딩. |
| `set_hotkeys(hotkeys)` | 핫키 바인딩을 교체합니다. 같은 바인딩이면 `false`. |

`set_data`와 성공한 `switch_symbol`은 `symbol_meta`를 지우고, `switch_period`는 유지하며, 로더가 없어 거부된 심볼 전환은 변경하지 않습니다. 장면은 `DisplayOptions::with_symbol_meta`로 심볼 정밀도와 전역 옵션을 병합합니다. `SymbolMeta::display_name`은 `accessibility_summary()`에만 사용되며 축 레이블과 툴팁은 계속 숫자 서식을 사용합니다.

## 이벤트 구독

| 메서드 | 동작 |
|---|---|
| `event_listener()` | 현재 호스트 이벤트 리스너. |
| `set_event_listener(listener)` | 리스너를 설정, 교체 또는 해제합니다. 새로 설치된 리스너는 현재 상태를 기준으로 시작합니다. |
| `subscribe_chart_events(handler)` | 콜백 하나를 추가하고 구독 id를 반환합니다. 콜백은 동기적으로 실행되며 뷰를 변경해서는 안 됩니다. |
| `unsubscribe_chart_events(id)` | 구독 하나를 제거합니다. 알 수 없는 id면 `false`. |
| `clear_chart_event_subscriptions()` | 모든 콜백을 제거하고 제거한 개수를 반환합니다. |
| `chart_event_subscription_count()` | 뷰에 현재 등록된 콜백 수. |

## 입력과 내보내기

| 메서드 | 동작 |
|---|---|
| `handle_input_event(event, cx)` | 코어 `InputEvent` 하나를 다중 패널 상호작용 상태 기계에 전달합니다. 이벤트가 소비되었는지 반환합니다. |
| `export_svg(options)` | 마지막으로 작성된 씬을 단독 SVG 문자열로 내보냅니다. 아직 씬을 그리지 않았으면 `NotRendered` 반환. |

## 제한

- 이 페이지는 `KLineChartView`만 다룹니다. `klinegp-core` 크레이트의 타입과 메서드(데이터, 지표, 오버레이, 레이아웃, 씬)는 [docs.rs/klinegp-core](https://docs.rs/klinegp-core)와 아래의 가이드에 문서화되어 있습니다.
- 테스트 전용 `*_for_tests` 헬퍼는 테스트 기능 뒤에 컴파일되며 여기서 의도적으로 생략합니다.
- 시그니처는 인라인으로 펼치지 않습니다. 매개변수 타입이 불분명하면 docs.rs에서 현재 릴리스의 정확한 시그니처를 확인하세요.
- 구성은 보통 생성 시 `ChartConfig`로 합니다. 런타임 setter(`set_theme_overrides`, `set_locale`, `set_display_options`, `set_chart_style`, `set_hotkeys`, ...)는 값이 실제로 바뀌지 않으면 `false`를 반환합니다.
- `push_tick`, `push_bar`, `set_hotkeys`는 스스로 다시 그리기를 요청하지 않습니다. 실시간 틱이나 완전한 바의 다음 프레임은 호스트가 스케줄하고 핫키의 키 매칭은 호스트가 구성합니다.
- `link_group()` / `set_link_group()`은 GPUI `KLineChartView`에만 있습니다. TUI에는 연결이 없습니다. `marker_store` 함수는 뷰 메서드가 아니라 자유 함수입니다.
- 작업 영역 영속화는 GPUI 전용입니다. TUI는 대칭적인 `time_zone()` / `set_time_zone(zone) -> bool` 호스트 API를 제공하며(다음 렌더 프레임에서 새 시간대로 장면을 재구성), 작업 영역 저장소도 상호작용형 시간대 선택 UI도 없습니다. 어느 렌더러도 시간대 선택 피커를 추가하지 않습니다.

## 관련 링크

- [데이터 연동](data-integration.md) — 데이터 메서드 뒤에 있는 로더, 틱, 전환 동작.
- [지표](indicators.md) — 내장 카탈로그, 범례, 매개변수 대화상자.
- [드로잉과 오버레이](overlays.md) — Overlay 도구, 스타일, `overlay_store` 영속화.
- [기능](capabilities.md) — 완전한 기능 인터페이스와 알려진 경계.
- [인터랙션과 단축키](interaction.md) — `ChartLinkGroup` 동기화 규칙과 기본 `[`/`]` 마커 바인딩.
- [이벤트 마커](markers.md) — 마커 패널, 모양, 통계, `marker_store`.
