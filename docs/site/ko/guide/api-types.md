---
title: 핵심 데이터 타입
description: klinegp-core가 내보내는 핵심 데이터, 지표, 오버레이, 클립보드, 마커, 레이아웃, 워크스페이스, 테마, 이벤트 타입의 필드 수준 참조.
---

# 핵심 데이터 타입

이 페이지는 `klinegp-core`가 내보내고 `klinegp` 파사드를 통해 다시 내보내는 주요 타입의 필드 수준 빠른 참조입니다. 데이터, 지표, 오버레이, 마커, 레이아웃, 스케일, 테마, 표시, 이벤트 타입을 필드와 핵심 의미와 함께 표로 정리합니다. 전체 시그니처와 모든 메서드는 [docs.rs/klinegp-core](https://docs.rs/klinegp-core)와 [docs.rs/klinegp](https://docs.rs/klinegp)에 있습니다.

## 파사드와 모듈 구성

- `klinegp::core`는 `klinegp-core` 크레이트를 다시 내보내며 그 모듈과 최상위 타입을 포함합니다.
- `klinegp::gpui_adapter`는 GPUI 0.3 어댑터 레이어(`KLineChartView`, 차트 요소, 페인터, 텍스트 캐시)를 노출합니다.
- 일반적인 핵심 타입과 GPUI 타입은 `klinegp` 크레이트 루트에서 직접 다시 내보내므로 호스트 코드는 보통 `klinegp`에만 의존합니다.
- `overlay_store` 파사드는 버전이 지정된 Overlay JSON 영속화를 제공합니다: `serialize_overlays`, `deserialize_overlays`, `OVERLAY_FORMAT_VERSION`, `OverlayEnvelope`.
- `marker_store` 파사드(0.8.0 신규)는 버전이 지정된 이벤트 마커 JSON 영속화를 제공합니다: `serialize_markers`, `deserialize_markers`, `MARKER_FORMAT_VERSION`(1), `MarkerEnvelope`. 순수 코덱이며 파일을 쓰거나 뷰를 건드리지 않습니다. `ChartLinkGroup`은 GPUI 어댑터에 정의되고 `klinegp`에서 재내보내기됩니다. 시간대 계약인 `ChartTimeZone`, `TimeZoneResolver`, `TimeZoneOffset`과 `iana-timezone` feature 활성화 시의 `IanaTimeZone`/`IanaTimeZoneError`는 `klinegp-core`와 `klinegp` crate 루트에서 내보냅니다. `WorkspaceTimeZone`은 `workspace_store`에 정의되고 `klinegp`에서 재내보내기됩니다.

```rust
use klinegp::core::{Bar, ChartMarker, DataLoader, IndicatorKey, Overlay, Period, Series};
use klinegp::{ChartConfig, KLineChartView, Theme, overlay_store};
```

## 데이터 및 로딩 타입

| 타입 | 필드와 의미 |
|---|---|
| `Bar` | `{ ts: i64, open, high, low, close, volume: f64 }`. `ts`는 UTC 밀리초입니다. 검증은 유한한 값, `volume >= 0`, `high >= max(open, close)`, `low <= min(open, close)`를 요구합니다. 메모리 레이아웃은 48바이트입니다. |
| `Tick` | `{ ts: i64, price: f64, volume_delta: f64 }`. `ts`는 상류 피드가 정렬한 버킷 시작 타임스탬프이며 `volume_delta`는 유한하고 음수가 아니어야 합니다. |
| `Period` | `#[non_exhaustive]` 열거형: `{ Min1, Min5, Min15, Min30, Hour1, Hour4, Day1, Week1, Month1, Second1, Second5, Second15, Second30, Year1, Custom(PeriodSpec) }`. `PeriodSpec`은 `{ unit: PeriodUnit, span: u32 }`, `PeriodUnit`은 `{ Second, Minute, Hour, Day, Week, Month, Year }`입니다. `nominal_ms()`는 고정 길이 주기(`Second*`, `Min*`, `Hour*`, `Day1` 및 고정 단위 사용자 정의 범위)에 `Some(ms)`를 반환하고, `Week1` / `Month1` / `Year1`, 달력 기반 사용자 정의 단위, span 0, 오버플로에는 `None`을 반환합니다. `is_intraday()`는 초·분·시간 주기와 해당 단위이면서 `span >= 1`인 사용자 정의 범위에 대해 true입니다. `label()`은 `1m`, `15s`, `1Y`, `2m` 같은 짧은 레이블을 반환합니다. 사용자 정의 주기 JSON은 기본 외부 태그 형식 `{"Custom":{"unit":"Minute","span":2}}`를 사용하며 `"Min1"` 같은 기존 JSON 값도 읽을 수 있습니다. |
| `SymbolId` | `Series`가 보관하는 종목 식별자. |
| `SymbolMeta` | `{ price_precision: Option<u8>, volume_precision: Option<u8>, display_name: Option<SmolStr> }`. 심볼별 가격 정밀도, 거래량 정밀도, 접근성 이름을 덮어쓰는 표시 메타데이터입니다. 설정하지 않은 정밀도는 `DisplayOptions`로 폴백하며 `display_name`은 접근성 요약에만 영향을 줍니다. `Series`의 일부로 직렬화되지 않으며 로더에서 사용하지 않습니다. |
| `Series` | 시간 오름차순 바, 최대 하나의 선택적 형성 중 바, 선택적 거래대금 사이드카. `new`, `from_closed`, `from_closed_with_turnover`로 구성하고 `len`, `get`, `last`, `closed`, `forming`, `turnover_at`으로 읽습니다. |
| `TickOutcome` | 틱 푸시 결과: `UpdatedForming`, `RolledForming`, `StartedForming`, `Dropped(DropReason)`. |
| `DropReason` | 틱이 버려진 이유: `StaleLowerTs` 또는 `AlreadyClosed`(둘 다 비교한 타임스탬프를 가짐). |
| `DataLoader` | 호스트가 구현하는 트레이트: `load(&self, LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>>`. |
| `LoadRequest` | `{ symbol: SymbolId, period: Period, before_ts: Option<i64>, limit: usize }`. `before_ts`는 최신 페이지에서 `None`입니다. |
| `LoadResponse` | `{ bars: Vec<Bar>, turnover: Option<Vec<f64>>, has_more_older: bool }`. `turnover`가 있으면 `bars`와 길이가 같고 유한한 음이 아닌 값을 포함해야 합니다. |
| `LoadError` | `{ message: String, retryable: bool }`. |
| `LoadKind` | `{ Latest, Older }`: 최신 페이지 교체 또는 이전 기록 앞에 추가. |
| `LoadStatus` | `{ Idle, Loading, Loaded, Error { message, retryable } }`. |
| `RequestTicket` | `{ generation: u64, kind: LoadKind, request: LoadRequest }`. 비동기 결과를 컨트롤러로 반환하는 데 사용합니다. |
| `LoadApply` | `Stale`과 `Ignored`는 필드가 없습니다. `Replaced { has_more_older: bool }`, `Prepended { count: usize, has_more_older: bool }`, `Failed { retryable: bool }`는 결과 세부를 가집니다. |
| `DEFAULT_LOAD_LIMIT` | `500`: 페이지당 요청하는 기본 바 수. |

## 지표 타입

| 타입 | 필드와 의미 |
|---|---|
| `IndicatorKind` | 27개 내장 지표의 열거형. `IndicatorKind::ALL`은 표 순서대로 나열합니다. |
| `IndicatorId` | `pub struct IndicatorId(pub u32)`. 뷰 또는 `IndicatorSet`이 할당합니다. |
| `IndicatorKey` | `{ kind: IndicatorKind, params: IndicatorParams }`. `default_for`는 기본 매개변수를 만들고, 약식 생성자는 일반 키를 만들며, `validate()`는 개수, 유한성, 정수, 범위, 관계를 검사합니다. |
| `IndicatorBinding` | `{ id: IndicatorId, pane: PaneId, key: IndicatorKey, y_axis_id: Option<YAxisId> }`. 뷰 생성 시 소비됩니다. |
| `IndicatorSpec` | 인스턴스 식별자: `Builtin(IndicatorKey)` 또는 `Custom(CustomIndicatorKey)`. |
| `CustomIndicatorKey` | `{ definition: IndicatorDefId, params: IndicatorParams }`. `CustomIndicatorKey::new(def_id, params)`로 만듭니다. |
| `IndicatorDefinition` | 컴파일 타임 사용자 정의 지표용 트레이트: `id`, `name`, `parameters`, `build`. |
| `Indicator` | 계산 정의용 트레이트: `outputs`, `warmup`, `create_state`, 기본 `recompute_all`. |
| `IndicatorState` | 증분 상태 트레이트: `step`, 선택적 `step_with_turnover`, 고정 크기 `snapshot`. |
| `IndicatorParamSpec` | `{ label: &'static str, default: f64, min: f64, max: f64, integer: bool }`. `new`, `integer`, `decimal`로 만듭니다. |
| `OutputSpec` | `{ id: OutputId, name, draw: OutputDraw, color: OutputColor }`. |
| `OutputDraw` | `#[non_exhaustive]` `{ Line, Step, Histogram, Circle, Band { other: OutputId } }` — `Step`은 계단선, `Band`는 자신과 `other`의 `Line`/`Step` 경계 사이를 채웁니다. |
| `OutputColor` | `{ Palette(u8), Volume, Sign, Midpoint, Rising }` 테마 색상 의미. |
| `IndicatorCatalog` / `IndicatorCatalogBuilder` | View 간 공유 읽기 전용 정의 디렉터리(`&mut self`에서 `register(Arc<dyn IndicatorDefinition>) -> Result<(), IndicatorDefinitionError>`, `build()`, `get`, `len`, `is_empty`, `ids`, `catalog.build(&CustomIndicatorKey)`). `set_indicator_catalog`로 View에 장착. |
| `IndicatorOutputStyle` | 출력별 스타일 재정의 `{ color: Option<Color>, line_width: Option<f64> }`(`Default` 전부 `None`, `validate()`는 `line_width`를 `0.5..=8.0`으로 제한). `set_indicator_output_style`, `clear_indicator_output_style`, `indicator_output_style`로 관리. |
| `IndicatorSnapshot` / `IndicatorSnapshotSpec` / `IndicatorOutputSnapshot` | 캡처 전용 스냅샷 `{ spec, pane, y_axis_id, outputs }`(`view.indicator_snapshots()` / `IndicatorSet::snapshots()`). `spec` 태그 `"type"` = `"builtin"`(`kind`, `params`) 또는 `"custom"`(`definition`, `params`), 출력 `{ visible: bool (default true), style: Option<IndicatorOutputStyle> }`(기본 스타일은 생략). 헬퍼 `to_indicator_spec()`, `builtin_key()`. |
| `OutputId` | `pub struct OutputId(pub usize)`. 0 기반 출력 인덱스. |

## 오버레이 및 마커 타입

| 타입 | 필드와 의미 |
|---|---|
| `Overlay` | `{ id: OverlayId, kind: OverlayKind, anchors: SmallVec<[DataPoint; 2]>, text: Option<String>, style: OverlayStyle, locked: bool, visible: bool }`. |
| `OverlayId` | `pub struct OverlayId(pub u32)`. 새 ID는 1부터 할당됩니다. |
| `OverlayKind` | 18개 내장 도구: `TrendLine`, `Ray`, `HorizontalLine`, `VerticalLine`, `Rect`, `Fibonacci`, `FibRetracement`, `HorizontalRay`, `HorizontalSegment`, `VerticalRay`, `VerticalSegment`, `StraightLine`, `PriceLine`, `ParallelChannel`, `ParallelStraightLine`, `Brush`, `SimpleAnnotation`, `SimpleTag`. |
| `OverlayStyle` | `{ color: OverlayColor, line_width: f64, line_style: OverlayLineStyle, fill: bool, show_labels: bool }`(`color_index` 필드는 제거됐고 `OverlayColor::Palette(i)` 사용). |
| `OverlayLineStyle` | `#[non_exhaustive]` `{ Solid, Dashed, Dotted }`; JSON은 snake_case `"solid"`/`"dashed"`/`"dotted"`(`"Solid"`/`"Dashed"`/`"Dotted"` 별칭도 읽음). `Dotted`는 `Dash { on: 1.5, off: 3.0 }`. |
| `OverlayColor` | `Palette(u8)`(`0..8` 팔레트 인덱스, `index >= 8`이면 `validate()`가 `OverlayError::InvalidColorIndex`) 또는 `Custom(Color)`(임의 RGBA). serde는 `{"palette":3}` 또는 `{"custom":{"r":1,"g":2,"b":3,"a":128}}`; `resolve(theme)`. |
| `parse_hex_color` / `format_hex_color` | `parse_hex_color(&str) -> Result<Color, HexColorError>`는 trim한 `#RRGGBB`/`#RRGGBBAA`를 파싱하고 아니면 `HexColorError::InvalidFormat`. `format_hex_color(Color) -> String`은 알파 없이 대문자 `#RRGGBB` 반환. |
| `OverlayFilter` / `OverlayRemoval` | 필터 `{ kind: Option<OverlayKind>, locked: Option<bool>, visible: Option<bool> }`(`Default` 전부 `None`, `matches(&Overlay)`); `remove_overlays` / `remove_overlays_matching` 결과 `{ removed, skipped_locked, skipped_unknown }`(id는 `overlay_ids`로 조회). |
| `DataPoint` | `{ time_ms: f64, price: f64 }`: 연속 UTC 밀리초 시간과 원시 가격. |
| `SnapOptions` | `{ snap_ohlc, price_step, bar_center, crosshair, tolerance_px }`. 기본 허용 오차는 8 논리 px입니다. |
| `OverlayEnvelope` | `{ version: u32, overlays: Vec<Overlay> }`; 기록 버전 `OVERLAY_FORMAT_VERSION`은 `2`이고 `deserialize_overlays`는 `1..=2`(`1`과 `2`)를 허용합니다. |
| `OverlayClipboard` | `{ version: u32, overlays: Vec<Overlay> }`; `OVERLAY_CLIPBOARD_FORMAT_VERSION = 1`; `OverlayClipboard::new(overlays)`는 비어 있지 않음, 각 Overlay, 고유 id를 검증하며 페이로드의 원래 id를 보존합니다. |
| `OverlayClipboardError` | GPUI 붙여넣기/복제 실패: `InvalidClipboard`, `InvalidOffset`, `InsufficientBarSpacing`, `Overlay(OverlayError)`, `IdExhausted`; 모든 실패 경로는 부작용이 없습니다. |
| `ClipboardEnvelopeError` | 파사드 JSON 오류: `Json`, `UnsupportedVersion { found, expected }`, `Empty`, `InvalidOverlay { index, source }`, `DuplicateId { index, id }`; `serialize_overlay_clipboard` / `deserialize_overlay_clipboard`가 v1 봉투를 노출합니다. |
| `PasteOffset` | `paste_overlays`용 `{ Auto, None, Data { time_ms, price } }`. `Auto`는 클립보드 경계 상자 중심을 십자선에 매핑하거나 10바 상당 시간 이동으로 폴백하고, `None`은 앵커를 유지하며, `Data`는 균일한 유한 델타를 더합니다. |
| `validate_overlay_text` | `validate_overlay_text(kind, text) -> Result<(), OverlayError>`; `Overlay::validate`와 호스트 모달 커밋이 공유하는 텍스트 규칙(비어 있지 않고, 제어 문자/줄바꿈 없음, 최대 `OVERLAY_TEXT_MAX_CHARS = 160` 유니코드 스칼라 값; 텍스트가 아닌 종류는 `UnexpectedText` 반환). |
| `ChartMarker` | `{ id: MarkerId, pane: PaneId, anchor: MarkerAnchor, label: String, style: MarkerStyle, detail: Option<MarkerDetail> }`. 호스트가 소유하는 읽기 전용 마커 데이터. `ChartMarker::new`는 `pane`을 `PaneId(0)`(메인 가격 패널)으로 기본 설정하며 `with_pane`, `with_style`, `with_detail` 빌더가 있습니다. `pane`은 `validate_markers`로 검증되지 않으며 레이아웃은 유효 레이아웃에서 없는 패널을 건너뜁니다. |
| `MarkerId` | `pub struct MarkerId(pub u64)`. 호스트가 할당하며 마커 목록 내에서 고유합니다. |
| `MarkerAnchor` | `Bar { time_ms: f64, side: MarkerSide }` 또는 `Point { time_ms: f64, price: f64, side: MarkerSide }`. |
| `MarkerSide` | `{ Above, Below }`. |
| `MarkerStyle` | `{ color: OverlayColor, shape: MarkerShape }`. `Default`는 `OverlayColor::Palette(0)` + `MarkerShape::Bubble`. `validate()`는 팔레트 인덱스 `0..8`과 모든 `Custom` RGBA를 허용하며 범위를 벗어난 팔레트 인덱스를 `MarkerError::InvalidColorIndex { color_index }`로 매핑합니다. 기존 `color_index: u8` 필드는 제거되었습니다(0.8.0). |
| `MarkerShape` | `{ Bubble, Dot, Flag }`(`Clone, Copy, Debug, Default, PartialEq, Eq, Hash`; JSON snake_case `bubble`/`dot`/`flag`). `Bubble`은 기본 캡슐 레이블, `Dot`은 텍스트/리더/회피 없는 8×8 앵커 점, `Flag`는 회피에 참여하는 간결한 패딩 레이블입니다. |
| `MarkerDetail` | `{ title: Option<String>, summary: Option<String>, lines: Vec<String> }`. 텍스트 항목이 하나 이상 있어야 합니다. |
| `MarkerError` | 검증 실패: `DuplicateId`, `InvalidLabel`, `InvalidDetail`, `TextTooLong`, `InvalidColorIndex`, `NonFiniteAnchor`. |
| `MarkerBubbleLayout` | `{ id: MarkerId, pane: PaneId, shape: MarkerShape, anchor: Point, bubble_rect: Rect, leader_end: Point, color: OverlayColor }`. 최종 레이아웃에 배치된 모양 하나. `bubble_rect`는 히트 직사각형이기도 합니다(Dot은 점의 경계 상자). `leader_end`는 Dot에서 앵커와 같습니다. |
| `MarkerCardLayout` | `{ marker_id: MarkerId, kind: MarkerCardKind, rect: Rect, lines: Vec<String>, color: OverlayColor }`; `MarkerCardKind`는 `{ Hover, Active }`. |
| `MarkerFrameLayout` | `{ bubbles: Vec<MarkerBubbleLayout>, card: Option<MarkerCardLayout>, stats: MarkerLayoutStats }`; `bubbles`는 유효 패널 순서, 다음 호스트 목록 순서로 정렬된 모든 배치 모양을 담습니다. |
| `MarkerLayoutStats` | 프레임별 레이아웃 통계: `total`, `placed`, `skipped`, `bubbles`, `dots`, `flags`, `skipped_unknown_pane`, `skipped_missing_bar`, `skipped_non_finite_anchor`, `skipped_outside_plot`, `skipped_too_wide`, `skipped_no_slot`, `max_stack_depth`(하나의 `(pane, side)`에 배치된 레이블 모양 최대 수, 없으면 0). 불변식: `total == placed + skipped`, `skipped == sum(skipped_*)`, `placed == bubbles + dots + flags`. |
| `layout_marker_frame_panes` | 다중 패널 레이아웃 진입점: `layout_marker_frame_panes(series, viewport, solved, axis_scales, markers, hovered, active) -> MarkerFrameLayout`. `layout_marker_frame` / `layout_marker_bubbles`는 `PaneId(0)`용 단일 패널 래퍼로 남아 있고 `layout_marker_card`는 시그니처를 유지합니다. |
| `MarkerEnvelope` / `MarkerEnvelopeError` | `MarkerEnvelope { version: u32, markers: Vec<ChartMarker> }`와 `new`, `validate`; `MARKER_FORMAT_VERSION = 1`. 오류 배리언트: `Json(serde_json::Error)`, `UnsupportedVersion { found, expected }`, `InvalidMarker { index, source }`, `DuplicateId { index, id }`(0 기반 인덱스). 파사드 함수 `serialize_markers(&[ChartMarker]) -> Result<String, MarkerEnvelopeError>`와 `deserialize_markers(&str) -> Result<Vec<ChartMarker>, MarkerEnvelopeError>`. 엄격한 JSON: 버전 1만(`0`/`2+`는 미지원), 모든 곳에서 알 수 없는 필드 거부, 단일 검증 통과(버전 먼저, 다음 인덱스별 마커 검증 후 이전 항목과 중복 id 확인), 부분 출력 없음. |

## 레이아웃 및 스케일 타입

| 타입 | 필드와 의미 |
|---|---|
| `Viewport` | `{ right: f64, bar_width: f64, right_padding_ratio: f64 }`. `right`는 그리기 영역 오른쪽 가장자리의 연속 인덱스입니다. |
| `PaneId` | `pub struct PaneId(pub u32)`. 0 기반입니다. 초기 레이아웃은 순서대로 id를 할당하고, 런타임에 생성된 패널은 현재 최대 id의 checked +1을 취하며, 패널을 삭제해도 나머지 id는 다시 번호가 매겨지지 않습니다. |
| `PaneInsert` | `{ After(PaneId), End }`. 런타임에 새 지표 패널을 삽입할 위치: 지정한 패널 뒤에 삽입하거나 전체 레이아웃 끝에 추가합니다. |
| `PaneKind` | `{ Main, Volume, Indicator(IndicatorId) }`. |
| `ChartLayout` | `{ panes: Vec<Pane>, x_axis_height: f64, y_axis_width: f64, gap: f64 }`. `analysis_default()`와 `single_main()`이 표준 레이아웃을 만듭니다. |
| `Pane` | `{ id: PaneId, kind: PaneKind, height_ratio: f64, y_axes: Vec<YAxis>, indicators: Vec<IndicatorId> }`. |
| `YAxis` | `{ id: YAxisId, side: YAxisSide, inside: bool, mode: PriceScaleMode, reverse: bool, range: AxisRange }`. |
| `YAxisId` | `pub struct YAxisId(pub u32)`. `YAxisId::PRIMARY`는 `YAxisId(0)`입니다. |
| `YAxisSide` | `{ Left, Right }`. |
| `AxisRange` | `{ Auto, Fixed { min: f64, max: f64 } }`. |
| `AxisLayoutOptions` | `{ x_axis_height: f64, y_axis_width: f64, gap: f64 }`(논리 px). |
| `PriceScaleMode` | `{ Linear, Log, Percent }`. |
| `PriceScale` | `{ mode: PriceScaleMode, min: f64, max: f64, top_pad_ratio: f64, bottom_pad_ratio: f64, reference_price: Option<f64>, reverse: bool }`. |
| `ChartSceneInput` | 공개 장면 구성 입력; `time_zone: &ChartTimeZone`(0.9.0부터 필수), `selected_overlays: &[OverlayId]`(그리기 순서 다중 선택), `marquee: Option<Rect>`(활성 마퀴 사각형)을 포함합니다. 외부 구조체 리터럴을 갱신해야 하며 이 필드들은 빌림 참조입니다. |

## 테마, 표시 및 서식 타입

| 타입 | 필드와 의미 |
|---|---|
| `Theme` | 12개 토큰: `bg`, `grid`, `axis_line`, `axis_text`, `up`, `down`, `volume_up`, `volume_down`, `crosshair`, `tooltip_bg`, `tooltip_text`, `series_palette: [Color; 8]`. |
| `ThemeOverrides` | 같은 12개 토큰을 `Option` 필드로 가짐. 설정하지 않은 토큰은 기본 테마를 따릅니다. |
| `Color` | `{ r: u8, g: u8, b: u8, a: u8 }`(sRGB, 사전 곱셈 없는 스트레이트 알파). |
| `DisplayOptions` | `{ price_precision: Option<u8>, volume_precision: Option<u8>, group_thousands: bool, trim_trailing_zeros: bool, show_timezone_suffix: bool }`(`Clone, Copy, Debug, PartialEq`; 0.9.0에서 `timezone` 필드와 `format_tooltip_time` 메서드가 제거됨). `volume_precision`의 기본값은 `None`이며 기존의 소수점 두 자리 거래량 형식을 유지합니다. `with_symbol_meta(Option<&SymbolMeta>)`가 유일한 병합 진입점이며 심볼 값이 전역 값보다 우선합니다. |
| `TimeZoneOffset` | 분 단위의 고정 UTC 오프셋(`-840..=840`, 동쪽 양수)이며 `UTC`, `Option<Self>`를 반환하는 `new(minutes)`, `UTC` / `UTC+8` / `UTC+5:30` 형식 레이블을 만드는 `label()`을 가집니다. 고정 `ChartTimeZone`에서 사용됩니다. |
| `ChartTimeZone` | 차트 수준 시간대: `Fixed(TimeZoneOffset)` 또는 `Resolver(Arc<dyn TimeZoneResolver>)`. `Clone`이지만 `Copy`는 아니며 `Default`는 `Fixed(TimeZoneOffset::UTC)`입니다. `fixed(offset)`, `resolver(Arc<dyn TimeZoneResolver>)`, `offset_at(utc_ms) -> TimeZoneOffset`, `label_at(utc_ms) -> String`, `format_tooltip_time(ts_ms, show_suffix) -> String`, `fixed_offset() -> Option<TimeZoneOffset>`, `identifier() -> Option<&str>`를 제공하며 동등성은 고정 오프셋을 값으로, 리졸버를 `Arc::ptr_eq`로 비교합니다. feature로 활성화되는 `iana(identifier) -> Result<Self, IanaTimeZoneError>`는 `iana-timezone`이 필요합니다. |
| `TimeZoneResolver` | 호스트 trait(`Send + Sync + 'static`): `offset_at(&self, utc_ms: i64) -> TimeZoneOffset`는 필수, `label_at(&self, utc_ms: i64) -> String`(오프셋 레이블)과 `identifier(&self) -> Option<&str>`(`None`)는 기본 구현입니다. 표시 타임스탬프마다 한 번 호출되며 결정적이어야 하고 시스템 시간대나 현재 시간을 읽어서는 안 됩니다. |
| `IanaTimeZone` / `IanaTimeZoneError` | `iana-timezone` feature 전용: `IanaTimeZone::new(identifier) -> Result<Self, IanaTimeZoneError>`는 `jiff 0.2.46`에 내장된 tzdb에서 IANA 규칙을 해석합니다. `UnknownIdentifier(String)`은 빈 이름과 알 수 없는 이름을 처리하고, `identifier()`는 저장된 이름을 반환하며, 레이블은 `UTC-5` 같은 숫자 오프셋입니다. jiff 범위를 벗어난 타임스탬프는 UTC로 폴백합니다. |
| `Locale` | `{ ZhCn, EnUs }`. `Locale::ALL`은 둘 다 나열하며 기본값은 `ZhCn`입니다. |
| `AxisTickFormatters` | 선택적 가격 및 시간 눈금 레이블 콜백. `new`, `with_price`, `with_time`으로 만듭니다. |
| `PriceLabelContext` | `{ pane: PaneId, axis_id: YAxisId, mode: PriceScaleMode, value: f64 }`. `value`는 항상 원시 가격입니다. |
| `TimeLabelContext` | `{ period: Period, index: usize, timestamp_ms: i64, timezone: TimeZoneOffset }`; `timezone`은 해당 눈금의 `timestamp_ms`에서 차트 시간대 기준으로 해석된 로컬 오프셋입니다. |
| `TooltipFormatter` | 선택적 OHLC 툴팁 줄 콜백. `new`와 `with_lines`로 만듭니다. |
| `TooltipContext` | `{ pane: PaneId, index: usize, period: Period, bar: Bar, previous_close: Option<f64>, change_percent: Option<f64> }`. |
| `MAX_TOOLTIP_LINES` | `32`: 사용자 정의 툴팁 줄 최대 개수. |
| `BigNumberStyle` | `{ International, Chinese }`(`Clone, Copy, Debug, PartialEq, Eq`). `format_big_number(value: f64, decimals: u8, style: BigNumberStyle) -> String`에서 `K`/`M`/`B`/`T` 또는 `万`/`亿`/`万亿` 접미사를 붙이고 반올림된 표시 값으로 승격하며 `decimals`는 `MAX_PRICE_PRECISION`(12)까지. |

## 이벤트 타입

| 타입 | 필드와 의미 |
|---|---|
| `ChartEvent` | 16개 변형: `VisibleRangeChanged`, `CrosshairChanged`, `OverlaysChanged`, `SelectionChanged { selected_overlay, selected_overlays }`, `OverlayToolChanged`, `MarkersChanged`, `MarkerInteractionChanged`, `RealtimeStatusChanged`, `PanesChanged`, `HistoryChanged { can_undo, can_redo, undo_depth, redo_depth }`, `ViewportAction`, `CandleBarClicked`, `PaneDividerDragged`, `CustomHotkey`, `OverlayTextEditRequested { overlay, current_text }`, `OverlayTextEditClosed { overlay, committed }`. |
| `ChartLinkGroup` | GPUI 뷰 연결 핸들(`klinegp_gpui::ChartLinkGroup`, `klinegp`에서 재내보내기됨): `#[derive(Clone)]`, 공유 `Rc<RefCell<...>>` 멤버십 테이블(`Send`/`Sync` 아님; GPUI 메인 스레드 전용), `new()`와 `member_count()`(살아 있는 약한 멤버; 해제된 뷰를 지연 정리). 멤버는 `WeakEntity<KLineChartView>`뿐입니다. 뷰는 `link_group()` / `set_link_group(Option<ChartLinkGroup>, cx) -> bool`로 참여합니다. 같은 그룹은 `false`를 반환하고, 연결은 즉시 동기화하지 않으며, 전환은 이전 그룹을 등록 해제하고 `None`은 탈퇴합니다. 메인 패널의 표시 시간 창과 십자선만 연결하며 `ChartEvent`에 없고 직렬화되지 않으며 `workspace_store`에 없습니다. TUI는 지원하지 않습니다. |
| `HotkeyAction`(마커 동작) | 0.8.0은 `#[non_exhaustive]` 열거형에 `PreviousMarker`와 `NextMarker`를 추가합니다. 기본 수정자 없는 바인딩은 `[`(이전)와 `]`(다음)이며 `HotkeyBindings::default_bindings()`의 일부이고 `builtin_enabled`가 켜져 있는 동안 `default_action_for`로 조회됩니다. 탐색은 세부를 가진 배치 마커를 패널 전반에서 앵커 시간, 다음 호스트 순서로 정렬해 순환합니다. |
| `RestoreOptions` / `RestoreStrategy` | `RestoreOptions { strategy }`; `RestoreStrategy`는 `{ Strict, SkipUnknown }`(기본 `Strict`). `SkipUnknown`은 등록되지 않은 사용자 정의 지표 정의만 건너뛰고 `RestoreReport`에 `SkippedIndicator { index, id, definition, reason }`를 기록합니다. |
| `WorkspaceEnvelope` | `{ version: u32, overlays: WorkspaceOverlays, indicators: Vec<WorkspaceIndicator>, panes: Vec<WorkspacePane>, chart_style: ChartStyle, display: DisplayOptions, time_zone: WorkspaceTimeZone, theme_overrides: ThemeOverrides }`; `WORKSPACE_FORMAT_VERSION = 2`, 중첩 Overlay 버전 `WORKSPACE_OVERLAY_FORMAT_VERSION = 2`. `WorkspacePane`은 `{ pane, kind, height_ratio, y_axes }`를 가집니다. |
| `WorkspaceTimeZone` | `{ Fixed(TimeZoneOffset), Iana(String) }`. v2 wire는 `{"kind":"fixed","offset_minutes":480}` 또는 `{"kind":"iana","identifier":"Asia/Shanghai"}`입니다. v1 문서(`display.timezone_minutes`)는 읽을 때 `Fixed`로 매핑되고 항상 v2로 기록됩니다. 사용자 리졸버는 직렬화할 수 없습니다. |
| `WorkspaceError` | `Json`, `UnsupportedVersion`, `UnsupportedOverlayVersion`, `UnsupportedTimeZone { reason }`(사용자 리졸버 캡처, feature 비활성 시 IANA 읽기, 빈 식별자나 알 수 없는 식별자), `InvalidDisplay { field, reason }`(예: v1의 `timezone_minutes`, v2의 `time_zone.offset_minutes`), `InvalidOverlay`, `DuplicateOverlayId`, `DuplicateIndicatorId`, `DuplicatePaneId`, `UnknownPane`, `UnknownIndicatorInPane`, `UnknownIndicator`, 매개변수/범위 오류를 포함한 엄격한 코덱/복원 실패 변형. 모든 실패는 뷰를 변경하지 않습니다. |
| `CustomHotkeyBinding` / `HotkeyBindingError` | `{ pub id: SmolStr, pub key: HotkeyKey, pub modifiers: Modifiers }`; `new`는 공백 id(`EmptyId`)나 `> 128`바이트(`IdTooLong`)를 거부. `HotkeyBindings::with_custom_binding`(내장 `with_binding`과 구분)으로 바인딩하고 `ChartEvent::CustomHotkey { id: SmolStr }` 발생. |
| `ViewportActionKind` | `{ Zoom, Scroll }`: `ViewportAction`의 동작 종류. |
| `ChartEventListener` | 복제 가능한 콜백 테이블이며 `new`, `with_handler`, `add_handler`, `remove_handler`, `clear_handlers`, `handler_count`, `has_handler`, `dispatch`를 가집니다. |
| `ChartEventSubscriptionId` | `ChartEventListener`가 할당하는 단조 구독 ID. 제거 후 재사용되지 않습니다. |

## 제한

- 이 페이지는 필드와 의미의 빠른 참조이며 완전한 API 참조가 아닙니다. 자세한 시그니처, 트레이트 바운드, 모든 메서드 체인은 docs.rs에 있습니다.
- 일부 타입은 여기서 의도적으로 생략한 추가 도우미 메서드를 노출합니다. 동작은 가이드를, 시그니처는 docs.rs를 참조하세요.
- 크레이트 간 재내보내기는 `klinegp/src/lib.rs`에서 정의됩니다. 파사드는 핵심 모듈과 모호하지 않은 GPUI 타입을 크레이트 루트로 승격하며 GPUI 모듈은 `gpui_adapter` 아래에 남습니다.
- 여기에 문서화된 필드는 현재 릴리스를 기준으로 합니다. 이후 버전의 추가 사항은 CHANGELOG를 확인하세요.

## 관련 링크

- [View API 빠른 참조](api-view.md) — `KLineChartView`의 그룹별 메서드.
- [설정과 레이아웃](api-config.md) — `ChartConfig` 필드와 기본 레이아웃.
- [데이터 연동](data-integration.md) — `Series`, `DataLoader`, `Tick`의 실제 사용.
- [지표](indicators.md) — 내장 지표 카탈로그와 매개변수 규칙.
- [드로잉과 오버레이](overlays.md) — Overlay 도구, 스타일링, `overlay_store` 영속화.
- [이벤트 마커](markers.md) — 마커 검증, 레이아웃, 상호작용.
- [이벤트](events.md) — `ChartEvent` 페이로드와 디스패치 순서.
- [시작하기](getting-started.md) — 크레이트를 설치하고 예제를 실행합니다.
