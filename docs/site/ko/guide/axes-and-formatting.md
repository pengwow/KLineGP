---
title: 축과 서식
description: 패널별 다중 Y축, 가격 스케일 모드, 축 레이아웃 옵션, 표시 정밀도와 시간대, 눈금 및 툴팁 포매터를 설명합니다.
---

# 축과 서식

모든 패널은 정렬된 Y축 목록과 공유 하단 시간축 하나를 가집니다. 패널은 주축에 추가로 어느 쪽에든 외부 축이나 내부 축을 표시할 수 있으며, 각 축은 자체 가격 스케일 모드, 방향, 고정 범위를 가집니다. 서식은 그 위에 얹힙니다: `DisplayOptions`는 정밀도, 천 단위 구분, 후행 0을 제어하고 차트 수준 `ChartTimeZone`이 타임스탬프별로 시간축 레이블, 버블, 툴팁 시간을 제어하며 선택적 콜백이 축 눈금 레이블과 OHLC 툴팁 줄을 대체합니다.

## 다중 Y축

`YAxis` 값은 축 하나를 구성합니다. 패널은 그리기 순서대로 `y_axes`에 저장합니다.

| 필드 | 타입 | 의미 |
|---|---|---|
| `id` | `YAxisId` | 패널 내에서 안정적인 식별자. `YAxisId::PRIMARY`는 `YAxisId(0)`이며 기본값입니다. |
| `side` | `YAxisSide` | `Left` 또는 `Right`. 외부 축에서는 쪽을 선택하고, 내부 축에서는 레이블 밴드를 표시할 그리기 영역의 가장자리를 선택합니다. |
| `inside` | `bool` | 외부 너비를 확보하지 않고 그리기 영역 안의 레이블 밴드에 축을 그립니다. |
| `mode` | `PriceScaleMode` | 가격 매핑 모드: `Linear`, `Log`, `Percent`. |
| `reverse` | `bool` | `true`일 때 세로 가격 방향을 반전합니다(높은 가격이 아래에 표시됨). |
| `range` | `AxisRange` | `Auto` 또는 고정 원시 가격 범위. |

`YAxis::right_linear()`는 기본값이며 기본 레이아웃이 만드는 모든 패널의 템플릿입니다: ID `YAxisId::PRIMARY`, side `Right`, 외부(`inside = false`), `Linear`, `reverse = false`, `AxisRange::Auto`. `YAxis::new(id, side, mode)`는 주어진 ID, side, mode 외에는 같은 기본값으로 추가 축을 만듭니다. `with_inside`, `with_reverse`, `with_range`, `with_auto_range`를 체이닝해 조정합니다.

## 축 의미

- 하나의 패널 안에서 `y_axes`의 첫 항목이 주축입니다. `None`으로 바인딩된 지표나 존재하지 않는 ID에 바인딩된 지표는 그 주축으로 폴백합니다.
- `inside = true`인 축은 그리기 영역 안의 레이블 밴드만 차지하며 그리기 영역 너비를 줄이지 않습니다.
- 같은 쪽의 각 외부 축은 설정된 Y축 너비를 각자 차지합니다. 왼쪽과 오른쪽 외부 축은 각자의 쪽 너비를 소비합니다.
- 축 레이아웃은 축, 바인딩, 모드 또는 레이아웃 옵션이 바뀔 때마다 다시 해석됩니다. 지표 바인딩은 축 정의와 별도로 저장됩니다.

## 축 범위

- `AxisRange`에는 `Auto`(기본값)와 `Fixed { min, max }` 두 가지 형태가 있습니다. Auto는 가시 바인딩 데이터에서 스케일하고, Fixed는 주어진 원시 가격 도메인을 사용하며 자동 범위 계산을 비활성화합니다.
- 고정 범위는 두 경계가 모두 유한하고 `min < max`일 때만 적용됩니다. 다른 고정 범위는 `Auto`로 폴백합니다.
- 고정 범위와 `PriceScaleMode::Log`를 조합하려면 추가로 `min > 0`이 필요합니다.
- `Percent`는 양의 기준 가격을 얻기 위해 자동 스케일링을 실행한 다음 결과 스케일에 고정 하한과 상한을 적용합니다.

## 가격 스케일 모드

| 모드 | 매핑 및 레이블 의미 |
|---|---|
| `PriceScaleMode::Linear` | 원시 가격을 그리기 영역 높이에 선형으로 매핑합니다. 눈금과 툴팁에는 원시 가격이 표시됩니다. |
| `PriceScaleMode::Log` | 가격의 자연로그를 선형으로 매핑합니다. 0 이하의 가격은 매핑할 수 없으며 고정 범위에는 `min > 0`이 필요합니다. |
| `PriceScaleMode::Percent` | 위치 매핑은 `Linear`와 동일합니다. `reference_price`는 첫 가시 바의 종가이며 백분율 레이블과 변환에 사용됩니다. |

`ChartConfig.price_scale_mode`는 메인 패널 주축의 모드를 재정의하며, 다른 축은 계속 자체 `YAxis.mode`를 사용합니다. 비주축이나 다른 패널의 축을 변경하려면 `update_y_axis`를 사용하세요.

## 축 뷰 API

| 메서드 | 동작 |
|---|---|
| `y_axes(pane)` | 패널의 구성된 Y축을 그리기 순서대로 반환합니다. 첫 항목이 주축입니다. 알 수 없는 패널은 `None`. |
| `y_axis(pane, axis_id)` | 안정적인 ID로 구성된 축 하나를 조회합니다. |
| `y_axis_layouts(pane)` | 최신 레이아웃에서 패널의 모든 축에 대해 해석된 사각형. 첫 레이아웃 전이거나 알 수 없는 패널이면 `None`. |
| `axis_scales(pane)` | 가장 최근에 빌드된 씬의 축별 해석된 가격 스케일. 빌드된 것이 없거나 씬 캐시가 오래되었으면 `None`. |
| `price_scale(pane)` | 패널 주축의 해석된 `PriceScale`. |
| `add_y_axis(pane, axis, cx)` | 런타임에 축을 추가합니다. 중복 ID나 알 수 없는 패널은 `false`를 반환합니다. `y_axes`가 비어 있었다면 새 축이 주축이 됩니다. |
| `update_y_axis(pane, axis, cx)` | 같은 ID의 축을 교체합니다. 알 수 없는 ID나 같은 값은 `false`를 반환합니다. |
| `remove_y_axis(pane, axis_id, cx)` | 축 하나를 제거합니다. 제거된 축에 명시적으로 바인딩된 지표는 주축(`None`)으로 재설정됩니다. 주축이 제거되면 `None` 바인딩이 새 첫 축을 자동으로 따르며, 남는 축이 없으면 패널은 다시 암시적 `YAxisId::PRIMARY`를 사용합니다. |
| `set_indicator_axis(id, y_axis_id, cx)` | 지표를 해당 패널의 축 하나에 바인딩합니다. `None` 또는 알 수 없는 ID는 주축을 의미합니다. 바인딩이 바뀌지 않으면 `false`를 반환합니다. |
| `convert_to_pixel_on_axis(pane, axis_id, data_index, price)` | 연속 데이터 인덱스와 원시 가격을 지정한 축을 사용해 씬 로컬 논리 픽셀로 변환합니다. 알 수 없는 축 폴백은 없습니다. 알 수 없는 축, 그리지 않은 씬, 무효화된 캐시, 비유한 입력은 `None`을 반환합니다. |
| `convert_timestamp_to_pixel_on_axis(pane, axis_id, timestamp_ms, price)` | 지정한 축에서 UTC 밀리초 타임스탬프로 시작하는 같은 변환입니다. |
| `convert_from_pixel_on_axis(pane, axis_id, position)` | 지정한 축에서의 역변환입니다. |

`*_on_axis` 변환은 해당 축의 해석된 스케일을 사용하므로 `reverse`와 고정 범위가 반환되는 y 좌표에 반영됩니다. 일반 `convert_to_pixel`과 `convert_from_pixel`은 항상 패널의 주축을 사용합니다.

## 축 레이아웃 옵션

`AxisLayoutOptions`는 레이아웃 해석에 사용되는 세 공유 치수를 보관합니다. 기본값은 레이아웃 상수입니다:

| 필드 | 타입 | 기본 상수 |
|---|---|---|
| `x_axis_height` | `f64` | `DEFAULT_TIME_AXIS_HEIGHT`(28 논리 px) |
| `y_axis_width` | `f64` | `DEFAULT_PRICE_AXIS_WIDTH`(76 논리 px) |
| `gap` | `f64` | `DEFAULT_PANE_GAP`(0 논리 px) |

- `AxisLayoutOptions::new(x_axis_height, y_axis_width, gap)`은 검증 없이 값을 만듭니다. `is_valid()`는 세 값 모두 유한하고 음수가 아니어야 합니다(0은 허용).
- `with_x_axis_height`, `with_y_axis_width`, `with_gap`을 체이닝해 개별 필드를 조정합니다.
- `axis_layout_options()`는 현재 옵션을 읽고 `set_axis_layout_options(options, cx)`는 이를 원자적으로 교체합니다. 잘못된 값이나 변하지 않은 값은 레이아웃, 캐시, 상태를 수정하지 않고 `false`를 반환합니다. 성공한 호출은 최근 사용 가능한 사각형으로 레이아웃을 다시 해석하고 다시 그리기를 요청합니다.
- `x_axis_height`는 하단 시간축이 공유하며, `y_axis_width`는 각 외부 가격축의 너비이고 `gap`은 인접 패널을 분리합니다.

## 표시 옵션

`DisplayOptions`는 숫자와 시간대 접미사 표시를 제어하며 `Copy`를 유지합니다. 기본값은 `price_precision = None`, `volume_precision = None`, `group_thousands = true`, `trim_trailing_zeros = true`, `show_timezone_suffix = false`입니다. 시간대 규칙은 `DisplayOptions`가 아니라 차트 수준 `ChartTimeZone`에 있습니다. 제거된 `timezone` 필드와 `format_tooltip_time` 메서드의 마이그레이션은 [버전과 호환성](migration.md)을 참고하세요.

| 필드 | 타입 | 기본값 | 의미 |
|---|---|---|---|
| `price_precision` | `Option<u8>` | `None` | `None`은 눈금 간격이나 툴팁 값에서 2..=12자리 소수를 적응적으로 사용합니다. `Some`은 해당 자릿수를 강제하고 `0..=MAX_PRICE_PRECISION`으로 클램프합니다. |
| `volume_precision` | `Option<u8>` | `None` | `None`은 기존의 소수점 두 자리 거래량 형식을 유지합니다. `Some`은 해당 소수 자릿수를 강제하며 `0..=MAX_PRICE_PRECISION`으로 클램프합니다. |
| `group_thousands` | `bool` | `true` | 정수 부분에만 `,` 천 단위 구분 기호를 삽입합니다. |
| `trim_trailing_zeros` | `bool` | `true` | 끝의 소수 0과 끝의 소수점을 접습니다. |
| `show_timezone_suffix` | `bool` | `false` | 툴팁 시간에 해석된 시간대 레이블(예: ` UTC+8`, DST 전환을 넘으면 ` UTC-5` / ` UTC-4`)을 추가합니다. |

두 정밀도 필드 모두 `0..=MAX_PRICE_PRECISION`(12)으로 클램프됩니다. 예를 들어 `Some(255)`는 소수점 12자리로 서식화합니다. `SymbolMeta`는 전역 `DisplayOptions`보다 우선하며, 심볼 정밀도가 설정되지 않으면 전역 값으로 폴백합니다. `DisplayOptions::with_symbol_meta(meta)`가 유일한 병합 진입점이며 `meta.price_precision.or(display.price_precision)`과 `meta.volume_precision.or(display.volume_precision)`을 적용합니다. 뷰는 현재 심볼 메타데이터를 유효 표시 옵션에 병합하므로 호스트는 보통 둘 중 하나를 설정하고 수동으로 결합하지 않습니다.

## 차트 시간대

시간대는 `DisplayOptions` 필드가 아니라 차트 수준 `ChartTimeZone`입니다. `DisplayOptions`는 `Copy`를 유지합니다. `ChartTimeZone`은 `Clone`이지만 `Copy`는 아니며 고정 오프셋(`ChartTimeZone::fixed(offset)`)과 호스트 리졸버(`ChartTimeZone::resolver(Arc<dyn TimeZoneResolver>)`) 두 형태가 있습니다. `ChartTimeZone::default()`는 `ChartTimeZone::fixed(TimeZoneOffset::UTC)`입니다.

| 메서드 | 동작 |
|---|---|
| `fixed(offset)` | `TimeZoneOffset`을 감싸고 모든 타임스탬프가 같은 오프셋으로 해석됩니다. |
| `resolver(Arc<dyn TimeZoneResolver>)` | 호스트 리졸버로 타임스탬프마다 해석합니다. |
| `iana(identifier)` | feature로 활성화되는 생성자로 `Result<ChartTimeZone, IanaTimeZoneError>`를 반환합니다. `iana-timezone` feature가 필요합니다. |
| `offset_at(utc_ms)` | 해당 UTC 타임스탬프에서 해석된 `TimeZoneOffset`. |
| `label_at(utc_ms)` | 해당 타임스탬프의 표시 레이블. 고정 시간대는 오프셋 레이블, 리졸버는 그 `label_at` 결과. |
| `format_tooltip_time(ts_ms, show_suffix)` | 해당 시간대로 `YYYY-MM-DD HH:mm`을 포맷하고 `show_suffix`가 참이면 공백과 `label_at(ts_ms)`를 덧붙입니다. |
| `fixed_offset()` | 고정 시간대는 `Some(TimeZoneOffset)`, 리졸버는 `None`을 반환합니다. |
| `identifier()` | 리졸버에 IANA 식별자가 있으면 반환하고, 고정 시간대와 식별자가 없는 사용자 리졸버는 `None`입니다. |

`TimeZoneResolver`는 호스트가 구현하는 trait(`Send + Sync + 'static`)입니다. `offset_at(&self, utc_ms: i64) -> TimeZoneOffset`는 필수이고, `label_at(&self, utc_ms: i64) -> String`은 기본으로 오프셋 레이블을 반환하며, `identifier(&self) -> Option<&str>`의 기본값은 `None`입니다. 리졸버는 서식 중 표시되는 타임스탬프마다 한 번 조회하므로 결정적이고 저렴해야 합니다. 라이브러리는 시스템 시간대나 현재 시간을 읽지 않습니다. `TimeZoneOffset`은 반환 오프셋이 `-840..=840` 안에 있음을 보장합니다.

시간축 눈금 레이블, 십자선 시간축 버블, OHLC 툴팁 시간, `show_timezone_suffix` 레이블, `TimeLabelContext.timezone`은 모두 표시하는 bar/눈금의 타임스탬프에서 해석됩니다. 따라서 가시 범위가 DST 전환을 가로지르면 양쪽이 각자 오프셋으로 포맷됩니다. `America/New_York`의 경우 2024-03-10 07:00Z에 `UTC-5`에서 `UTC-4`로 바뀌고(로컬 레이블이 01:xx 다음 03:xx이며 02:xx는 건너뜀), 2024-11-03 06:00Z에 `UTC-4`에서 `UTC-5`로 되돌아갑니다(로컬 01:xx 시간대가 연속된 두 UTC 시간 동안 반복되며, bar는 각자 타임스탬프를 유지하고 중복 제거나 재정렬을 하지 않습니다). `Period::Day1` 이상의 레이블은 각 bar 자체 타임스탬프의 로컬 날짜를 사용합니다.

### IANA 시간대와 DST

선택적 `iana-timezone` feature는 `klinegp-core`, `klinegp-gpui`, `klinegp-tui`, `klinegp`에서 기본으로 꺼져 있습니다. 활성화하면 `jiff 0.2.46`에 내장된 시간대 데이터베이스를 사용해 `IanaTimeZone`, `IanaTimeZoneError`, `ChartTimeZone::iana(identifier)`를 추가합니다. 시스템 zoneinfo나 네트워크를 사용하지 않으며 기본 빌드는 `jiff`를 컴파일하거나 의존하지 않습니다.

```toml
[dependencies]
klinegp = { version = "0.8.0", features = ["iana-timezone"] }
# 계산 커널만 필요하면:
# klinegp-core = { version = "0.8.0", features = ["iana-timezone"] }
```

```rust
use klinegp::{ChartConfig, ChartTimeZone, DisplayOptions};

let zone = ChartTimeZone::iana("America/New_York")?;
let options = DisplayOptions {
    show_timezone_suffix: true,
    ..DisplayOptions::default()
};
// 06:45Z = 로컬 01:45(UTC-5), 07:00Z = 로컬 03:00(UTC-4).
assert_eq!(zone.format_tooltip_time(1_710_053_100_000, options.show_timezone_suffix), "2024-03-10 01:45 UTC-5");
assert_eq!(zone.format_tooltip_time(1_710_054_000_000, options.show_timezone_suffix), "2024-03-10 03:00 UTC-4");
let config = ChartConfig {
    time_zone: zone.clone(),
    display: options,
    ..ChartConfig::single_pane()
};
// 런타임 변경. 시간대가 같으면 false를 반환합니다.
view.set_time_zone(zone, cx);
```

- `IanaTimeZone::new(identifier)`와 `ChartTimeZone::iana(identifier)`는 이름을 검증하며 빈 식별자나 알 수 없는 식별자에 `IanaTimeZoneError::UnknownIdentifier`를 반환합니다. `IanaTimeZone::identifier()`와 `ChartTimeZone::identifier()`는 IANA 이름을 반환합니다.
- 기본 레이블은 `UTC-5`, `UTC+5:30` 같은 숫자 오프셋이며 EST/EDT처럼 모호한 약어를 쓰지 않습니다. 약어가 필요하면 사용자 리졸버에서 `TimeZoneResolver::label_at`을 재정의하세요.
- `IanaTimeZone`은 역사적인 초 단위 오프셋을 0 방향으로 절단하고(19세기 지방 평균시에만 해당) 표현 범위를 벗어난 타임스탬프는 UTC로 폴백합니다. panic하지 않습니다.
- 이 feature는 IANA 규칙만 제공합니다. 사용자 달력, 거래 세션, 로컬 시간 버킷 정렬, 온라인 tzdb 갱신은 범위 밖입니다. `Bar.ts`는 UTC 밀리초로 유지됩니다.

GPUI에서는 생성 시 `ChartConfig.time_zone`을 설정하거나 런타임에 `view.set_time_zone(zone, cx)`를 호출합니다. TUI는 `TuiApp::time_zone()`과 `set_time_zone(zone)`을 제공합니다. 두 렌더러 모두 타임스탬프별로 시간대를 해석하며 상호작용형 시간대 선택 UI는 추가하지 않습니다.

## 눈금 및 툴팁 포매터

`AxisTickFormatters`는 최대 두 개의 선택적 콜백을 가지며 기본적으로 비어 있습니다. 설정하지 않은 콜백은 내장 레이블을 유지합니다. 콜백은 표시 텍스트만 대체하며 눈금 위치, 범위, 그리드 선, 십자선, 데이터 값은 변경하지 않습니다.

- `AxisTickFormatters::with_price(F)`는 읽기 전용 컨텍스트와 내장 레이블 텍스트를 받는 `Fn(PriceLabelContext, &str) -> String` 콜백을 설치합니다.
- `AxisTickFormatters::with_time(F)`는 `Fn(TimeLabelContext, &str) -> String` 콜백을 설치합니다.
- 비어 있거나 공백만 있거나 제어 문자를 포함하는 콜백 결과는 내장 레이블로 폴백합니다.

`PriceLabelContext`는 가격 눈금 하나를 설명합니다:

| 필드 | 타입 | 의미 |
|---|---|---|
| `pane` | `PaneId` | 눈금을 소유한 패널. |
| `axis_id` | `YAxisId` | 눈금을 소유한 축. 암시적 주축은 `YAxisId::PRIMARY`입니다. |
| `mode` | `PriceScaleMode` | 해당 축이 사용하는 최종 스케일 모드. |
| `value` | `f64` | 원시 가격 값. `Percent` 모드에서도 백분율이 아닌 원시 가격이 전달됩니다. |

`TimeLabelContext`는 시간 눈금 하나를 설명합니다:

| 필드 | 타입 | 의미 |
|---|---|---|
| `period` | `Period` | 현재 시리즈 주기. |
| `index` | `usize` | 눈금의 0 기반 전역 바 인덱스. |
| `timestamp_ms` | `i64` | 해당 바의 UTC 밀리초 타임스탬프. |
| `timezone` | `TimeZoneOffset` | 이 눈금의 타임스탬프에서 차트 시간대 기준으로 해석된 로컬 오프셋. |

`TooltipFormatter`는 OHLC 툴팁 콘텐츠 콜백을 감쌉니다. `TooltipFormatter::new()`는 비어 있게 시작해 내장 7줄을 유지하며, `with_lines(F)`는 컨텍스트와 현재 내장 줄을 받는 `Fn(TooltipContext, &[String]) -> Vec<String>` 콜백을 설치합니다.

| 필드 | 타입 | 의미 |
|---|---|---|
| `pane` | `PaneId` | 히트한 패널. 단일 패널 빌더는 `PaneId(0)`을 사용합니다. |
| `index` | `usize` | 스냅된 바의 0 기반 인덱스. |
| `period` | `Period` | 현재 시리즈 주기. |
| `bar` | `Bar` | 원시 OHLCV 값을 가진 스냅된 바. |
| `previous_close` | `Option<f64>` | 이전 바가 존재하고 유한할 때 그 종가. |
| `change_percent` | `Option<f64>` | 계산 가능하고 유한할 때 이전 종가에 대한 변화율. |

- 반환된 `Vec`이 비어 있으면 툴팁을 숨깁니다. 비어 있지 않은 결과는 최대 `MAX_TOOLTIP_LINES`(32)줄을 유지합니다.
- 유지된 줄 중 하나라도 공백이거나 제어 문자를 포함하면 결과 전체가 내장 7줄로 폴백합니다.
- 포매터는 십자선, 축 버블, 히트 패널, 데이터, 뷰포트를 변경하지 않습니다.

| 뷰 메서드 | 동작 |
|---|---|
| `tick_formatters()` | 현재 축 눈금 포매터. |
| `set_tick_formatters(formatters, cx)` | 눈금 포매터를 교체합니다. 같은 값이나 같은 공유 콜백이면 `false`를 반환합니다. |
| `tooltip_formatter()` | 현재 OHLC 툴팁 포매터. |
| `set_tooltip_formatter(formatter, cx)` | 툴팁 포매터를 교체합니다. 같은 값이나 같은 공유 콜백이면 `false`를 반환합니다. |
| `display_options()` | 현재 표시 옵션. |
| `set_display_options(options, cx)` | 표시 옵션을 교체합니다. 변경된 것이 없으면 `false`를 반환합니다. |

```rust
use klinegp_core::{
    AxisTickFormatters, PriceLabelContext, PriceScaleMode, TooltipContext, TooltipFormatter,
};

let tick_formatters = AxisTickFormatters::new()
    .with_price(|context: PriceLabelContext, text| match context.mode {
        PriceScaleMode::Percent => text.to_owned(),
        PriceScaleMode::Linear | PriceScaleMode::Log => format!("{text} CNY"),
    })
    .with_time(|_context, text| text.to_owned());

view.set_tick_formatters(tick_formatters, cx);

let tooltip_formatter = TooltipFormatter::new().with_lines(|context: TooltipContext, lines| {
    let mut next = lines.to_vec();
    next.push(format!("Range: {:.2}-{:.2}", context.bar.low, context.bar.high));
    next
});

view.set_tooltip_formatter(tooltip_formatter, cx);
```

## 큰 수 서식

`format_big_number(value: f64, decimals: u8, style: BigNumberStyle) -> String`는 `BigNumberStyle::{International, Chinese}`(`Clone`, `Copy`, `Debug`, `PartialEq`, `Eq`)로 큰 값을 접미사가 붙은 짧은 문자열로 만듭니다. `format_decimal`은 기존처럼 쉼표·끝자리 0 제거를 지원하는 고정소수 서식 함수입니다.

- `decimals`는 `MAX_PRICE_PRECISION`(`12`)으로 제한됩니다. `NaN`, `inf`, `-inf`는 `format_decimal`과 같고(`"NaN"`, `"inf"`, `"-inf"`), 0, `-0.0`, 0으로 반올림되는 작은 음수는 부호 없이 고정 소수점 값(예 `"0.00"`)을 출력합니다. 천 단위 쉼표는 붙이지 않습니다.
- 절댓값이 임계값 이상일 때만 접미사가 붙습니다: `International`은 `K`(1e3) / `M`(1e6) / `B`(1e9) / `T`(1e12), `Chinese`는 `万`(1e4) / `亿`(1e8) / `万亿`(1e12). 최소 단계보다 작으면 고정 소수 값 그대로입니다(예 `format_big_number(999.0, 2, BigNumberStyle::International) == "999.00"`).
- 승격은 **반올림된 표시 값**으로 판단하며(`International` 인접 비율 1000, `Chinese` 10000, 여러 단계를 한 번에 걸어넘을 수 있음) 최고 단계는 더 올라가지 않습니다: `99_999_996.0`(소수 2자리, `Chinese`)은 `"1.00亿"`, `1.5e16`(`Chinese`)은 `"15000.00万亿"`가 됩니다. 음수는 `-`를 유지하고 절댓값 기준으로 올립니다(`-1234.5` -> `"-1.23K"`).

```rust
use klinegp_core::{BigNumberStyle, format_big_number};

assert_eq!(format_big_number(999_999.6, 2, BigNumberStyle::International), "1.00M");
assert_eq!(format_big_number(99_999_996.0, 2, BigNumberStyle::Chinese), "1.00亿");
assert_eq!(format_big_number(1.5e15, 2, BigNumberStyle::International), "1500.00T");
assert_eq!(format_big_number(-1234.5, 2, BigNumberStyle::International), "-1.23K");
```

## 제한

- 시간대는 데이터를 바꾸지 않습니다. `Bar.ts`는 항상 UTC 밀리초이며 시간대는 표시 텍스트, 십자선 버블, 툴팁, `TimeLabelContext.timezone`에만 영향을 줍니다. 버킷 정렬, 정렬 순서, `Period` 의미는 UTC로 유지되며 로케일별 날짜 패턴은 지원되지 않습니다.
- IANA/DST 표시에는 `iana-timezone` feature 또는 호스트 `TimeZoneResolver`가 필요합니다. 기본 빌드는 고정 오프셋만 지원합니다. 과거 DST 규칙은 내장 tzdb에서 오며 시스템 zoneinfo, 온라인 시간대 데이터베이스, 거래 세션, 로컬 시간 버킷 정렬은 사용하지 않습니다. DST 해제 시에는 로컬 벽시계 1시간이 반복되므로 서로 다른 UTC bar 두 개가 같은 로컬 레이블을 표시할 수 있습니다. 십자선 위치와 데이터 인덱스는 여전히 UTC 타임스탬프와 시리즈 인덱스를 사용합니다.
- 포매터는 표시 텍스트만 대체합니다. 눈금 위치, 스케일, 범위, 그리드 선, 십자선, 히트 테스트, 데이터, 뷰포트는 변경할 수 없습니다.
- 마커 세부 카드가 표시되는 동안 OHLC 툴팁이 억제되며, 카드가 닫히면 원래 `TooltipFormatter`가 복귀합니다.
- `MAX_TOOLTIP_LINES`는 사용자 정의 툴팁 줄 수를 제한하며, 공백이나 제어 문자 줄이 하나라도 있으면 사용자 정의 결과 전체가 버려지고 내장 줄이 사용됩니다.
- `DisplayOptions.price_precision`은 `MAX_PRICE_PRECISION`으로 제한됩니다. 강제 정밀도는 소수 12자리를 넘을 수 없고 `Log` 축은 0 이하 가격을 매핑할 수 없습니다.

## 관련 링크

- [View API 빠른 참조](api-view.md) — 축, 표시, 포매터 setter의 그룹별 메서드 표.
- [설정과 레이아웃](api-config.md) — `ChartConfig` 필드와 기본 패널 레이아웃.
- [핵심 데이터 타입](api-types.md) — `YAxis`, `DisplayOptions`, `ChartTimeZone`, `TimeZoneResolver`, `TimeZoneOffset`, 포매터 컨텍스트의 필드 수준 참조.
- [테마와 화면 표시](theming.md) — 축, 그리드 선, 툴팁, 십자선을 색칠하는 테마 토큰.
