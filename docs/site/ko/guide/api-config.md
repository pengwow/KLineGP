---
title: 설정과 레이아웃
description: 모든 ChartConfig 필드와 기본값, 기본 분석 레이아웃, 패널 종류, 지표 바인딩을 설명합니다.
---

# 설정과 레이아웃

`ChartConfig`는 `KLineChartView`의 생성 시점 설정입니다. 초기 메인 차트 스타일, 메인 패널 주축의 가격 모드 재정의, 뷰포트 매개변수, 패널 레이아웃, 지표 바인딩, 표시 옵션, 차트 시간대, 반응형 가격축 옵션, 테마 오버라이드, 포매터, 단축키를 담습니다. 이 페이지는 모든 필드와 기본값을 나열한 다음 기본 분석 레이아웃과 생성 시점과 런타임 setter 사이의 설정 분담을 설명합니다.

## ChartConfig 필드

| 필드 | 타입 | 기본값 | 용도 |
|---|---|---|---|
| `chart_style` | `ChartStyle` | `ChartStyle::CandleSolid` | 메인 시리즈 그리기 모양. |
| `price_scale_mode` | `PriceScaleMode` | `PriceScaleMode::Linear` | 메인 패널 주축의 가격 스케일 모드를 재정의합니다. 다른 축은 자체 `YAxis.mode`를 유지합니다. |
| `bar_width` | `f64` | `DEFAULT_BAR_WIDTH`(8.0) | 바당 논리 px 단위의 초기 바 간격. |
| `right_padding_ratio` | `f64` | `DEFAULT_RIGHT_PADDING_RATIO`(0.08) | 그리기 영역 너비에 대한 오른쪽 패딩 비율. |
| `font_family` | `Option<SharedString>` | `None` | 글꼴 패밀리. `None`은 GPUI 기본 `.SystemUIFont`를 사용합니다. |
| `diagnostics` | `bool` | `false` | 첫 프레임과 60프레임마다 렌더링 진단을 출력합니다. 렌더링 의미는 바꾸지 않습니다. |
| `layout` | `ChartLayout` | `ChartLayout::analysis_default()` | 각 패널이 참조하는 지표 ID를 포함한 초기 패널 레이아웃. |
| `indicators` | `Vec<IndicatorBinding>` | `default_analysis_indicators()` | 생성 시 소비되는 초기 지표 바인딩. |
| `load_page_size` | `usize` | `DEFAULT_LOAD_LIMIT`(500) | `load_latest`와 이전 페이지 요청이 요청하는 바 수. |
| `overlay_toolbar` | `bool` | `false` | `true`이면 차트 위에 줄바꿈되는 Overlay 도구 모음을 렌더링합니다. |
| `display` | `DisplayOptions` | `DisplayOptions::default()` | 전역 가격 및 거래량 정밀도, 천 단위 구분, 후행 0, 툴팁 접미사. 심볼별 정밀도는 런타임 덮어쓰기이며 `ChartConfig` 필드가 아닙니다. |
| `time_zone` | `ChartTimeZone` | `ChartTimeZone::default()` (`Fixed(TimeZoneOffset::UTC)`) | 차트 수준 시간대: 시간축 레이블, 십자선 버블, 툴팁 시간과 접미사에 사용됩니다. `ChartTimeZone::fixed(offset)`, `ChartTimeZone::resolver(Arc<dyn TimeZoneResolver>)`, 또는 `iana-timezone` feature 활성 시 `ChartTimeZone::iana(identifier)`로 설정합니다. |
| `theme_toggle` | `bool` | `false` | `overlay_toolbar`도 `true`이면 테마 버튼을 추가합니다. |
| `overlay_toolbar_groups` | `bool` | `false` | 도구 모음이 표시될 때 18개 그리기 도구를 네 개의 그룹 메뉴로 접습니다. |
| `overlay_style_editor` | `bool` | `false` | 차트 오른쪽 위에 `316 × 166` 크기의 선택 Overlay 스타일 패널을 표시합니다(8색 견본, Solid / Dashed / Dotted, 선 두께 프리셋, hex 사용자 색상 입력, 채우기, 레이블, 초기화, 닫기). |
| `show_last_price_line` | `bool` | `false` | 마지막 종가에 대시 수평선을 그리고 오른쪽 축에 대응하는 가격 태그를 표시합니다. |
| `responsive_price_axis` | `bool` | `false` | 창 뷰포트 너비에 따른 반응형 가격축 전환을 활성화합니다. 뷰포트 너비가 `COMPACT_PRICE_AXIS_BREAKPOINT`(1280 논리 px) 미만이면 가격축은 컴팩트 스타일을 사용합니다: `COMPACT_PRICE_AXIS_WIDTH`(56 논리 px), 11px 가격 눈금 및 버블 텍스트, 6px 레이블 여백, 18px 버블 높이. 그렇지 않으면 `layout.y_axis_width`와 표준 스타일(12px/8px/20px)을 유지합니다. 가격 눈금, 마지막 가격 태그, 십자선 가격 버블만 변경되며 시간축, OHLC 툴팁, 그리드 선, 기타 기본 요소는 변하지 않습니다. `layout.y_axis_width`는 와이드 스크린 기준값으로 남고 `axis_layout_options()`는 컴팩트 너비가 아닌 설정값을 반환합니다. |
| `locale` | `Locale` | `Locale::ZhCn` | UI 언어. |
| `tick_formatters` | `AxisTickFormatters` | 비어 있음 | 선택적 가격 및 시간 축 눈금 레이블 콜백. |
| `tooltip_formatter` | `TooltipFormatter` | 비어 있음 | 선택적 OHLC 툴팁 줄 콜백. |
| `theme_overrides` | `ThemeOverrides` | 비어 있음 | 기본 테마 위에 적용되는 부분 토큰 오버라이드. |
| `hotkeys` | `HotkeyBindings` | default | 내장 탐색 키가 켜져 있고 `with_binding` 재정의나 `with_custom_binding` 앱 사용자 지정 단축키가 없습니다. 암시적 기본 레이어에는 수정자 없는 `[`(PreviousMarker)와 `]`(NextMarker) 마커 탐색 키가 포함됩니다. `with_builtin_enabled(false)`는 다른 내장 기본값과 함께 이 키들도 비활성화하지만, 해당 키에 대한 명시적 `with_binding`은 여전히 우선합니다. |
| `zoom_enabled` | `bool` | `true` | 사용자 제스처와 단축키로 확대/축소(휠, 키보드 확대/축소, `ZoomIn`/`ZoomOut`)를 허용합니다. 프로그래밍 방식 `zoom_at_*`는 항상 사용 가능합니다. |
| `scroll_enabled` | `bool` | `true` | 사용자 제스처와 단축키로 팬(왼쪽 드래그, 키보드 탐색, `Scroll*`)을 허용합니다. 프로그래밍 방식 `scroll_*`와 `set_viewport`는 항상 사용 가능합니다. |
| `history_capacity` | `usize` | `DEFAULT_HISTORY_CAPACITY`(100) | Overlay 편집 기록 용량입니다. `0`이면 기록을 비활성화합니다. [드로잉과 오버레이](overlays.md)를 참조하세요. |

`display`는 `price_precision`과 `volume_precision`을 포함한 전역 폴백입니다. `SymbolMeta`는 `ChartConfig`의 일부가 아니므로 런타임에 `set_symbol_meta(meta, cx)`로 설정합니다. 심볼 정밀도는 해당 전역 정밀도를 덮어쓰고, 설정하지 않은 심볼 필드는 `display`로 폴백합니다.

## 생성자

| 생성자 | 결과 |
|---|---|
| `ChartConfig::default()` | 다섯 기본 지표 바인딩을 가진 4패널 분석 레이아웃이며 다른 모든 필드는 기본값. |
| `ChartConfig::single_pane()` | 지표가 없는 단일 메인 패널. 다른 모든 필드는 `ChartConfig::default()`와 동일. |

## 기본 분석 레이아웃

`ChartLayout`은 `panes: Vec<Pane>`과 공유 `x_axis_height`, `y_axis_width`, `gap`을 보관합니다. 기본값은 `DEFAULT_TIME_AXIS_HEIGHT`(28 논리 px), `DEFAULT_PRICE_AXIS_WIDTH`(76 논리 px), `DEFAULT_PANE_GAP`(0 논리 px)입니다. `MIN_PANE_HEIGHT`는 60 논리 px입니다. `AxisLayoutOptions`도 같은 세 기본값을 사용합니다.

`ChartLayout::analysis_default()`는 높이 비율 `[0.52, 0.16, 0.16, 0.16]`로 네 패널을 만듭니다:

| 패널 | 종류 | 높이 비율 | 지표 | Y축 |
|---|---|---|---|---|
| `PaneId(0)` | `PaneKind::Main` | 0.52 | `IndicatorId(0)`, `IndicatorId(1)` | `vec![YAxis::right_linear()]` |
| `PaneId(1)` | `PaneKind::Volume` | 0.16 | `IndicatorId(2)` | `vec![YAxis::right_linear()]` |
| `PaneId(2)` | `PaneKind::Indicator(IndicatorId(3))` | 0.16 | `IndicatorId(3)` | `vec![YAxis::right_linear()]` |
| `PaneId(3)` | `PaneKind::Indicator(IndicatorId(4))` | 0.16 | `IndicatorId(4)` | `vec![YAxis::right_linear()]` |

`ChartLayout::single_main()`은 비율 1.0이고 지표가 없는 `PaneId(0)` 메인 패널 하나를 만듭니다. `PaneKind`에는 세 배리언트가 있습니다: 캔들 패널용 `Main`, 거래량 패널용 `Volume`, 선두 지표 ID를 가진 지표 하위 패널용 `Indicator(IndicatorId)`.

각 `Pane`은 다음 필드를 가집니다:

| 필드 | 타입 | 의미 |
|---|---|---|
| `id` | `PaneId` | 0 기반 패널 식별자. |
| `kind` | `PaneKind` | 패널의 의미 종류. |
| `height_ratio` | `f64` | 레이아웃 해석 시 정규화되는 높이 가중치. |
| `y_axes` | `Vec<YAxis>` | 패널 가격축. 첫 항목이 주축입니다. |
| `indicators` | `Vec<IndicatorId>` | 패널이 참조하는 지표 인스턴스 ID를 범례 순서대로 나열한 것. |

`default_analysis_indicators()`는 기본 레이아웃이 사용하는 다섯 `IndicatorBinding` 항목을 반환합니다. 각 바인딩은 `{ id, pane, key, y_axis_id }`이며 기본 바인딩은 모두 `y_axis_id = None`입니다.

| 바인딩 ID | 지표 키 | 패널 | Y축 |
|---|---|---|---|
| `IndicatorId(0)` | MA(20) | `PaneId(0)` | `None` |
| `IndicatorId(1)` | MA(60) | `PaneId(0)` | `None` |
| `IndicatorId(2)` | VOL() | `PaneId(1)` | `None` |
| `IndicatorId(3)` | MACD(12,26,9) | `PaneId(2)` | `None` |
| `IndicatorId(4)` | RSI([6,12,24]) | `PaneId(3)` | `None` |

## 생성 시점과 런타임

일부 필드는 생성 시에만 적용되거나 전용 메서드로 변경해야 합니다:

- `font_family`에는 런타임 setter가 없으며 뷰의 수명 동안 고정됩니다.
- `bar_width`와 뷰포트는 다시 `ChartConfig`를 통하지 않고 `set_viewport`와 확대/축소 API로 업데이트합니다.
- `price_scale_mode`는 메인 패널 주축의 모드를 재정의합니다. 다른 축은 자체 `YAxis.mode`를 사용합니다. 다른 축은 `update_y_axis`로 개별 변경합니다.
- `responsive_price_axis`는 런타임 setter가 없는 생성 시점 옵션이므로 뷰를 만들 때 선택합니다.
- `load_page_size`는 생성 시 로드 컨트롤러가 소비합니다.
- `layout`은 런타임에 `add_y_axis`, `update_y_axis`, `remove_y_axis`와 지표 생성/제거 메서드로 조정할 수 있습니다.
- `chart_style`, `display`, `time_zone`, `locale`, `tick_formatters`, `tooltip_formatter`, `theme_overrides`, `hotkeys`에는 런타임 setter가 있습니다. [View API 빠른 참조](api-view.md)의 그룹별 메서드 표를 참조하세요. `set_time_zone(zone, cx)`는 시간대가 실제로 바뀔 때만 장면을 무효화하고 알립니다.
- `zoom_enabled`와 `scroll_enabled`는 런타임에 View getter/setter(`zoom_enabled()`, `set_zoom_enabled(enabled)`, `scroll_enabled()`, `set_scroll_enabled(enabled)`)로 전환할 수 있습니다. 변경은 다시 그리지 않으며 사용자 제스처와 단축키만 제어하고 프로그래밍 API, 십자선, 선택 및 씬 캐시는 그대로 둡니다.

## 마커와 뷰 연결

`ChartConfig`에는 마커 목록이나 연결 그룹이 없습니다. 둘 다 뷰 간에 공유되는 런타임, 호스트 소유 상태입니다:

- 마커는 `view.replace_markers(list, cx)`로 제공하고 `clear_markers(cx)`로 지웁니다. `ChartMarker::pane`은 기본적으로 `PaneId(0)`이므로 단일 패널 호스트는 추가 필드 없이 0.7 동작을 유지합니다. 마커 목록은 `workspace_store`나 `ChartConfig`의 일부가 아닙니다. 호스트 영속화가 필요하면 `klinegp::marker_store`를 사용하세요.
- `ChartLinkGroup`은 호스트가 생성하고(`ChartLinkGroup::new()`) `view.set_link_group(Some(group), cx)`를 통해 각 뷰에 핸들을 복제하여 공유합니다. `ChartConfig` 필드가 아니며 직렬화되지 않고 작업 영역 스냅샷에 들어가지 않습니다. GPUI 뷰만 지원합니다.
- 마커 키보드 탐색은 위의 `hotkeys` 설정을 사용합니다. 기본 `[`/`]` 바인딩은 `with_binding`으로 대체하거나 `with_builtin_enabled(false)`로 비활성화하거나 `set_hotkeys`로 런타임에 변경할 수 있습니다.

## 제한

- 필드 타입과 기본값은 소스 코드를 따릅니다. 이 페이지는 `KLineChartView` 메서드 시그니처를 나열하지 않습니다.
- `diagnostics`는 진단 출력만 제어하며 렌더링 의미를 바꾸지 않습니다.
- `load_page_size`는 뷰 자체의 로드 컨트롤러에 영향을 줍니다. 결과를 수동으로 적용하는 호스트는 자체 페이지 크기를 결정합니다.
- `single_pane()`은 `layout`과 `indicators`만 변경하며 다른 모든 필드는 `ChartConfig::default()`와 동일합니다.
- `theme_overrides`는 `KLineChartView::new`에 전달된 테마 위에 겹쳐지며 `set_theme`을 넘어서도 적용 상태를 유지합니다.
- 마커 목록, 마커 인터랙션 상태, 연결 그룹 멤버십은 설정이 아니며 `workspace_store`로 복원되지 않습니다. [이벤트 마커](markers.md)와 [인터랙션과 단축키](interaction.md)를 참조하세요.

## 관련 링크

- [View API 빠른 참조](api-view.md) — 런타임 setter와 전체 메서드 표.
- [핵심 데이터 타입](api-types.md) — `ChartLayout`, `Pane`, `YAxis`, 지표 바인딩의 필드 수준 참조.
- [축과 서식](axes-and-formatting.md) — 축 모드, 레이아웃 옵션, 표시 옵션.
- [테마와 화면 표시](theming.md) — 테마 토큰, 오버라이드, 차트 스타일.
