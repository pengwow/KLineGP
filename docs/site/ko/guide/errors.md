---
title: 오류와 검증
description: 공개 오류 열거형, 검증 진입점, 재시도 플래그, 콜백이나 호스트 데이터가 유효하지 않을 때의 폴백 규칙을 설명합니다.
---

# 오류와 검증

이 페이지는 공개 오류 타입과 검증 진입점의 빠른 참조입니다. KLineGP는 실패를 `Result`, `bool`, `Option` 반환값으로 표현하며 라이브러리 수준의 전역 오류 콜백이나 로깅 시스템은 없습니다. 호스트는 오류를 기록하거나 표시하고 재시도 가능으로 표시된 경우 재시도합니다. 완전한 타입 정의와 문서는 [docs.rs/klinegp](https://docs.rs/klinegp)와 [docs.rs/klinegp-core](https://docs.rs/klinegp-core)를 참조하세요.

## 검증 진입점

| 진입점 | 오류 타입 |
|---|---|
| `Bar::validate()`와 `Tick::validate()` | `BarError`, `TickError` |
| `Series::{from_closed, from_closed_with_turnover, append_closed, prepend_closed, apply_tick}` | `SeriesError` |
| `IndicatorKey::validate()` | `IndicatorParamError` |
| `Overlay::validate()`와 `validate_overlays(&[Overlay])` | `OverlayError` |
| `ChartMarker::validate()`와 `validate_markers(&[ChartMarker])` | `MarkerError` |
| `OverlayEnvelope::validate()`, `serialize_overlays`, `deserialize_overlays` | `OverlayEnvelopeError` |
| `PriceScale::validate()` | `ScaleError` |
| `IndicatorRegistry::register`, `IndicatorCatalogBuilder::register`, `IndicatorRegistry::build` 및 View 사용자 지정 지표 생성·갱신(`create_registered_indicator`, `set_registered_indicator_params`) | `IndicatorDefinitionError`; `IndicatorBuildError` |
| `KLineChartView::export_svg` | `SvgExportError` |
| `parse_hex_color(&str)`, `KLineChartView::set_selected_overlay_hex_color(hex, cx)` | `HexColorError` |
| `CustomHotkeyBinding::new(id, key, modifiers)` | `HotkeyBindingError` |

## 도메인별 오류 타입

### 바, 틱, 시리즈

| 오류 타입 | 배리언트 |
|---|---|
| `BarError` | `NonFinite { field }`, `InvalidOhlc { open, high, low, close }`, `NegativeVolume { volume }` |
| `TickError` | `NonFinitePrice`, `NonFiniteVolume`, `NegativeVolumeDelta` |
| `SeriesError` | `Bar`, `NonIncreasingTimestamp { previous, got }`, `PrependNotOlder { existing_ts, got_ts }`, `InvalidTick`, `TurnoverLength { expected, got }`, `InvalidTurnover { index }` |

`BarError::NonFinite { field }`는 문제 필드 이름(`open`, `high`, `low`, `close`, `volume`)을 알려 줍니다. `InvalidOhlc`는 `high < max(open, close)` 또는 `low > min(open, close)`일 때 네 가격을 보고합니다. `SeriesError`는 `Bar`와 `InvalidTick`을 투명하게 감싸고 타임스탬프와 거래대금 불일치를 문제 값과 함께 보고합니다.

### 지표

| 오류 타입 | 배리언트 |
|---|---|
| `IndicatorParamError` | `WrongCount { expected, got }`, `NonFinite`, `NotInteger { index }`, `OutOfRange { index }`, `InvalidRelation(&'static str)` |
| `IndicatorDefinitionError` | `Invalid(String)`, `Duplicate(IndicatorDefId)` |
| `IndicatorBuildError` | `UnknownDefinition(IndicatorDefId)`, `Invalid(String)` |

`InvalidRelation`이 담는 관계 제약에는 MACD의 `fast < slow`, SMA의 `weight <= period`, AO의 `short < long`, SAR의 start factor가 max factor를 넘지 않는다는 것이 있습니다. 매개변수 대화상자에 표시할 수 있는 지역화된 메시지를 얻으려면 `IndicatorParamError::localized_message(locale)`을 호출하세요.

Band 검증은 등록 시(`IndicatorRegistry` / `IndicatorCatalogBuilder`)와 런타임 빌드 시 모두 수행됩니다. `other`가 범위를 벗어나거나 자기 참조(Band 자신의 `OutputId`와 같은 `other`)이거나 대상 출력의 `draw`가 `Line` 또는 `Step`이 아니면 등록 시 `IndicatorDefinitionError::Invalid`, 빌드 시 `IndicatorBuildError::Invalid`로 실패합니다. `IndicatorOutputStyle::validate()`는 `bool`을 반환하며 `line_width`가 `None` 또는 `0.5..=8.0` 범위의 유한 값인지 검사합니다.

### 오버레이와 영속화

- `OverlayError::{WrongAnchorCount { kind, expected, got }, NonFiniteAnchor { index, field }, InvalidColorIndex { color_index }, InvalidLineWidth { line_width }, DuplicateId { index, id }, TooManyAnchors { kind, maximum, got }, InvalidText { kind }, TextTooLong { kind, maximum, length }, UnexpectedText { kind }, IdExhausted}`. `InvalidLineWidth`는 `0.5..=8.0` 밖의 값을 거부합니다. `InvalidColorIndex`는 `OverlayColor::validate()`가 `OverlayColor::Palette` 인덱스가 8 이상일 때 반환합니다(오류 필드명은 여전히 `color_index`). `OverlayColor::Custom`은 색상 검증에 실패하지 않습니다.
- `OverlayEnvelopeError::{Json(serde_json::Error), UnsupportedVersion { found, expected }, InvalidOverlay { index, source }, DuplicateId { index, id }}`이며 `OVERLAY_FORMAT_VERSION = 2`입니다. 읽기는 버전 `1..=2`(`1`과 `2`)를 허용하고 `0` 또는 `> 2`는 `UnsupportedVersion { found, expected: 2 }`를 반환합니다. 의미상 잘못된 Overlay(앵커 오류, 팔레트 인덱스 >= 8, 선 두께가 `0.5..=8.0` 밖)는 JSON 파싱 오류가 아니라 `source`에 코어 `OverlayError`를 담은 `InvalidOverlay { index, source }`를 반환합니다.
- `HexColorError`는 `thiserror`로 구현된 오류 열거형으로 현재 `HexColorError::InvalidFormat` 하나만 있습니다. `parse_hex_color`는 trim 후 `#RRGGBB` 또는 `#RRGGBBAA` ASCII hex가 아닌 입력에 이 오류를 반환합니다. `set_selected_overlay_hex_color`는 상태를 바꾸지 않고 `Err`로 전달합니다.
- `HotkeyBindingError`는 `thiserror`로 `std::error::Error`를 구현합니다. `CustomHotkeyBinding::new`는 `id.trim()`이 비면 `HotkeyBindingError::EmptyId`, `id.len() > 128` 바이트면 `HotkeyBindingError::IdTooLong`을 반환합니다(정확히 128바이트는 유효). `with_custom_binding`은 이미 생성된 `CustomHotkeyBinding`을 받습니다.

### 마커

- `MarkerError::{DuplicateId { id }, InvalidLabel, InvalidDetail, TextTooLong { field, max_chars }, InvalidColorIndex { color_index }, NonFiniteAnchor { field }}`; `validate_markers`는 목록 전체에 걸친 id 유일성도 확인합니다.
- 마커 텍스트 제한: `label` 최대 32자, 상세 `title` 최대 64, `summary` 최대 120, 상세 줄 최대 8줄이며 각 줄 최대 160자, `MarkerStyle.color`의 팔레트 인덱스는 8 미만(사용자 지정 RGBA 색상은 제한 없음). 텍스트는 트림되지 않으며 공백만 있는 텍스트와 제어 문자는 거부됩니다. `ChartMarker.pane`은 `MarkerError`로 검증되지 않습니다.
- `MarkerEnvelopeError::{Json(serde_json::Error), UnsupportedVersion { found, expected }, InvalidMarker { index, source }, DuplicateId { index, id }}`이며 `MARKER_FORMAT_VERSION = 1`입니다. 버전 1만 허용됩니다. 알 수 없는 필드는 모든 수준(봉투, 마커, 스타일, 세부, `MarkerAnchor` 페이로드 내부)에서 거부되고, 알 수 없는 enum 레이블과 누락된 필드도 거부됩니다. 검증은 버전 확인 후 한 번의 통과로 이루어집니다. 각 마커를 자신의 인덱스에서 검증한 다음 이미 앞에서 본 id인지 확인하며, 실패하면 부분 목록이나 JSON을 반환하지 않습니다.

### 로딩, 스케일, SVG

- `LoadError { message, retryable }`; 같은 쌍이 `LoadStatus::Error { message, retryable }`에 나타납니다. `retry_load`는 `retryable`이 true일 때만 재시도하며 로더가 없으면 재시도가 거부됩니다.
- `ScaleError::{NonFinite, InvalidRange, InvalidPadding, NonPositiveLogRange, InvalidPercentReference}`; `ScaleWarning::{NonPositiveForLog { observed_min }, PercentReferenceFallback}`. 경고는 오류가 아니라 저하된 스케일과 함께 반환됩니다.
- `SvgExportError::{InvalidWidth, InvalidHeight, InvalidScale, NotRendered}`; `NotRendered`는 페인트된 씬 캐시가 아직 없을 때 뷰 진입점만 생성합니다.

## 저하와 폴백 규칙

- **포매터:** 빈 텍스트, 공백만 있는 텍스트, 제어 문자를 반환하는 축 레이블 콜백은 내장 레이블로 폴백합니다. 빈 목록을 반환하는 `TooltipFormatter`는 툴팁을 숨깁니다. 유지된 줄에 공백만 있거나 제어 문자가 포함되면 결과 전체가 내장 7줄로 폴백합니다. 최대 앞 `MAX_TOOLTIP_LINES = 32`줄까지 유지됩니다.
- **마커:** 유효 레이아웃에 없거나 기본 가격 스케일이 없는 패널(`skipped_unknown_pane`), 정확히 히트하지 않은 Bar 앵커(`skipped_missing_bar`), 유한하지 않은 투영(`skipped_non_finite_anchor`), 플롯 밖의 Point 앵커(`skipped_outside_plot`), 플롯보다 넓은 레이블 모양(`skipped_too_wide`), 피할 공간이 없는 쪽(`skipped_no_slot`)은 해당 마커를 현재 프레임에서만 건너뛰게 합니다. 호스트 목록은 바뀌지 않으며 `MarkerLayoutStats`가 모든 범주를 집계합니다. 오래된 호버나 고정 id는 자동으로 정리됩니다.
- **로딩:** generation 불일치는 응답 전체를 `LoadApply::Stale`로 버립니다. 일치하는 진행 중 요청이 없는 중복 또는 위조 응답은 부작용 없이 `LoadApply::Ignored`가 됩니다. `Failed { retryable }`이 `retry_load`로 재시도할 수 있는지 결정합니다.
- **축:** 잘못된 `AxisRange::Fixed`는 `Auto`로 폴백합니다. 양수가 아닌 Log 하한이나 양수 기준이 없는 Percent 스케일은 `ScaleWarning`과 함께 Linear로 저하됩니다. `add_y_axis`는 중복 id나 알 수 없는 패널에 `false`를 반환합니다. `create_indicator_on_axis`는 알 수 없는 축 id를 기본 축으로 정규화합니다. `convert_*_on_axis`는 알 수 없는 축에 폴백 없이 `None`을 반환합니다.
- **영속성:** `overlay_store`는 `1..=2` 버전을 허용하고 `1..=2` 밖의 버전, 잘못된 Overlay, 중복 id, 망가진 JSON을 거부합니다. `marker_store`는 버전 `1`만 허용하고 알 수 없는 필드, 잘못된 마커, 중복 id, 망가진 JSON을 거부합니다. `replace_overlays`와 `replace_markers`는 전체 목록을 먼저 검증하므로 실패하면 기존 상태가 유지됩니다.
- **`Result`가 아닌 진입점:** `set_overlay_style`, `set_overlay_text` 등의 setter는 `bool`을 반환하고 실패 시 상태를 바꾸지 않습니다. `create_indicator`는 잘못된 키나 알 수 없는 패널에 `None`을 반환합니다.

## 호스트 처리 지침

- 재시도를 제안하기 전에 `retryable`을 확인하세요. 재시도 불가능한 `LoadError`는 영구 오류로 표시합니다.
- 지표 매개변수 대화상자에서 매개변수 오류를 표시하려면 `IndicatorParamError::localized_message(locale)`를 사용합니다.
- `UnsupportedVersion`에서는 사용자의 오래된 파일을 조용히 덮어쓰지 말고 발견된 버전과 기대 버전을 보고합니다.
- 문제 항목을 식별할 수 있도록 오류 컨텍스트(`index`, `id`, `field`, `kind`)를 기록합니다.
- 호스트 데이터 오류는 입력 검증 실패로 취급해 커밋하기 전에 배치를 거부합니다. 라이브러리 로깅이나 panic 훅에 의존하지 마세요.

## 제한

- 이 페이지는 공개 오류 타입과 검증·폴백 규약만 나열하며 docs.rs의 API 문서를 대체하지 않습니다.
- 일부 런타임 API는 타입이 있는 오류 대신 `bool`이나 `Option`을 반환합니다.
- `LoadError`는 `message`와 `retryable`만 담습니다.
- 라이브러리는 오류 코드 열거형이나 중앙 로깅 시스템을 제공하지 않습니다.

## 관련 링크

- [핵심 데이터 타입](api-types.md) — `Bar`, `Tick`, `Series`, `Overlay`, `ChartMarker`와 봉투 타입.
- [View API 빠른 참조](api-view.md) — 런타임 메서드의 반환 타입.
- [데이터 연동](data-integration.md) — 로딩, generation 티켓, `LoadApply` 결과.
- [이벤트 마커](markers.md) — 마커 텍스트 제한과 검증.
- [드로잉과 오버레이](overlays.md) — Overlay 검증과 `overlay_store` 영속화.
