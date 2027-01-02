---
title: 테마와 화면 표시
description: Theme 토큰, 다크 및 라이트 프리셋, ThemeOverrides, 로케일 선택, 테마 색상과 차트 스타일의 역할 분담을 설명합니다.
---

# 테마와 화면 표시

KLineGP의 테마는 전역 상태가 아니라 데이터입니다: 호스트는 뷰를 만들 때 `Theme` 값을 주입하고, 나중에 교체하거나 두 프리셋 사이를 전환하거나 부분 `ThemeOverrides`를 위에 겹칠 수 있습니다. 테마는 축, 그리드 선, 캔들, 툴팁, Overlay를 색칠합니다. 어떤 문서 사이트 테마와도 무관합니다.

## 위치

- `Theme`은 호스트가 주입하며 전역 싱글턴이 아닙니다. 두 뷰가 동시에 다른 테마를 사용할 수 있습니다.
- `Theme::dark()`와 `Theme::light()`는 두 내장 프리셋입니다. 둘 다 상승/보합에 빨강, 하락에 초록을 사용합니다.
- 테마는 색상 데이터일 뿐입니다. 차트 모양, 레이아웃, 데이터, 로케일을 제어하지 않습니다.

## 테마 토큰

`Theme`은 정확히 12개 토큰을 포함합니다. 각 색상은 `Color { r, g, b, a }`이며 채널은 `0..=255`, 알파는 스트레이트(사전 곱셈 없는) 방식입니다.

| 토큰 | 타입 | 의미 |
|---|---|---|
| `bg` | `Color` | 그리기 영역 배경색. |
| `grid` | `Color` | 그리드 선 색상. |
| `axis_line` | `Color` | 축 선 색상. |
| `axis_text` | `Color` | 축 레이블 텍스트 색상. |
| `up` | `Color` | 상승 및 보합 캔들 색상(프리셋에서는 빨강). |
| `down` | `Color` | 하락 캔들 색상(프리셋에서는 초록). |
| `volume_up` | `Color` | 상승 거래량 막대 색상. |
| `volume_down` | `Color` | 하락 거래량 막대 색상. |
| `crosshair` | `Color` | 십자선 색상. |
| `tooltip_bg` | `Color` | 툴팁 배경색. |
| `tooltip_text` | `Color` | 툴팁 텍스트 색상. |
| `series_palette` | `[Color; 8]` | 지표, Overlay, 마커가 사용하는 8색 팔레트. |

`Color`는 테마, Overlay 스타일, 마커 스타일이 공유하는 핵심 색상 타입입니다. `Theme::with_overrides(&ThemeOverrides) -> Theme`은 오버라이드 레이어를 적용한 새 테마를 반환하며 기본 테마를 수정하지 않습니다.

## 전환과 오버라이드

| 뷰 메서드 | 동작 |
|---|---|
| `theme()` | 현재 유효한 테마(오버라이드 레이어가 적용된 기본 테마)를 반환합니다. |
| `base_theme()` | 오버라이드가 없는 기본 테마를 반환합니다. |
| `theme_overrides()` | 현재 부분 오버라이드 레이어를 반환합니다. |
| `set_theme(theme, cx)` | 기본 테마를 교체하고 기존 오버라이드를 그 위에 적용한 상태로 유지합니다. 텍스트 캐시를 지우고 씬 캐시를 무효화하며 엔티티를 다시 빌드하지 않고 다시 그리기를 요청합니다. |
| `set_theme_overrides(overrides, cx)` | 부분 오버라이드 레이어를 교체합니다. 값이 같으면 `false`를 반환하고, 그렇지 않으면 유효 테마를 다시 빌드하고 캐시를 지우고 다시 그립니다. |
| `clear_theme_overrides(cx)` | 모든 오버라이드를 지우고 기본 테마를 복원합니다. 오버라이드가 없으면 `false`를 반환합니다. |
| `toggle_theme(cx)` | 프리셋 사이를 전환합니다: 다크는 라이트로, 기타 기본 테마는 다크로. 테마가 바뀌었는지 반환합니다. |
| `is_light_theme()` | 기본 테마가 `Theme::light()`와 같은지 여부. 오버라이드는 이 검사에 영향을 주지 않습니다. |

`ThemeOverrides`는 12개 테마 토큰을 `Option` 필드로 반영하며 `series_palette: Option<[Color; 8]>`을 포함합니다. `ThemeOverrides::new()`는 빈 레이어를 만들고, `is_empty()`는 모든 필드가 `None`인지 보고하며, `apply_to(&Theme)`는 설정되지 않은 토큰이 기본값을 유지하는 새 테마를 만듭니다. 체이닝 `with_*` 빌더는 개별 필드를 설정합니다. `series_palette`는 인덱스별로 패치되지 않고 8색 배열 전체로 교체됩니다.

```rust
use klinegp_core::{Color, ThemeOverrides};

let overrides = ThemeOverrides::new()
    .with_bg(Color { r: 0x0B, g: 0x0F, b: 0x14, a: 0xFF })
    .with_grid(Color { r: 0x21, g: 0x26, b: 0x2D, a: 0xFF })
    .with_up(Color { r: 0xF8, g: 0x51, b: 0x49, a: 0xFF })
    .with_down(Color { r: 0x3F, g: 0xB9, b: 0x50, a: 0xFF });

view.set_theme_overrides(overrides, cx);
```

GPUI 어댑터는 핵심 색상을 한 곳에서 GPUI 색상으로 변환합니다: `rgba(color: Color)`는 GPUI `Rgba`(사전 곱셈 없는 0.0..=1.0 채널)를 반환하고, `hsla(color: Color)`는 GPUI `Hsla`를 반환하며 구워진 텍스트 런 색상에 사용됩니다.

## 로케일과 글꼴

- `Locale::{ZhCn, EnUs}`는 지원되는 두 UI 언어를 나열합니다. `Locale::ALL`은 둘 다 안정적인 순서로 반환하며 기본값은 `ZhCn`입니다.
- `locale()`은 현재 언어를 반환하고 `set_locale(locale, cx)`는 전환합니다. 실제 변경이 있으면 열려 있는 매개변수 대화상자를 다시 번역하고 텍스트 캐시를 지우고 씬을 무효화하며 다시 그리기를 요청합니다. 같은 값이면 `false`를 반환합니다. `ChartConfig.locale`은 초기 언어를 설정합니다.
- 로케일은 표시 텍스트에만 영향을 줍니다. 숫자 형식은 `DisplayOptions`, 시간 형식은 차트 수준 `ChartTimeZone`이 제어하며(툴팁 접미사는 `DisplayOptions.show_timezone_suffix`), 로케일의 영향을 받지 않습니다.
- `font_family: Option<SharedString>`은 `ChartConfig`에서 글꼴 패밀리를 설정합니다. `None`은 GPUI 기본 `.SystemUIFont`를 사용합니다. `font_family`에는 런타임 setter가 없습니다.

## 테마 색상과 차트 스타일

`ChartStyle`은 메인 시리즈를 그리는 방식을 선택하며 테마 색상과 분리되어 있습니다. `ChartConfig.chart_style`은 초기 모양을 설정하고, `chart_style()`은 이를 읽으며, `set_chart_style(style, cx)`는 런타임에 전환합니다. 실제 변경은 씬 캐시를 무효화하고 다시 그리기를 요청할 뿐입니다.

| 스타일 | 그리기 |
|---|---|
| `ChartStyle::CandleSolid` | 전체 높이 심지가 있는 실체 캔들. 기본값이며 기존 렌더링입니다. |
| `ChartStyle::CandleStroke` | 모든 캔들이 중공 외곽선이고 심지는 몸통 주위에 그려집니다. |
| `ChartStyle::CandleUpStroke` | 상승 캔들(`close > open`)은 중공이고 나머지는 실체입니다. |
| `ChartStyle::CandleDownStroke` | 하락 캔들(`close < open`)은 중공이고 나머지는 실체입니다. |
| `ChartStyle::Ohlc` | 왼쪽 시가와 오른쪽 종가 틱이 있는 고가-저가 세로 막대이며 몸통 채우기가 없습니다. |
| `ChartStyle::Area` | 종가 선과 그리기 영역 하단까지의 반투명 채우기. 고립된 단일 점은 작은 점으로 그려집니다. |

색상은 테마가 공급합니다: `up`과 `down`이 캔들을 색칠하며(`close >= open`은 보합 바를 포함해 상승으로 처리), `Area`는 선에 `series_palette[0]`을 사용합니다. 차트 스타일은 메인 시리즈에만 영향을 주며 지표 출력, 축, 거래량 패널, 데이터에는 영향을 주지 않습니다.

## 제한

- 12개 `Theme` / `ThemeOverrides` 토큰만 존재하며 임의의 추가 테마 토큰은 없습니다.
- 테마는 전역이 아니며 각 뷰가 소유하고 호스트가 주입합니다.
- `OverlayStyle.color`와 `MarkerStyle.color` 모두 `OverlayColor`를 사용합니다: 8색 `series_palette`(`0..8`)에는 `Palette(index)`, 임의 RGBA에는 `Custom(Color)`입니다. `MarkerStyle`은 `shape: MarkerShape`도 가집니다.
- `set_theme`과 `toggle_theme`은 현재 오버라이드 레이어를 유지합니다. 프리셋으로 완전히 돌아가려면 `clear_theme_overrides`로 별도로 오버라이드를 지우세요.
- `is_light_theme()`는 기본 테마를 `Theme::light()`와 비교합니다. 사용자 정의 기본 테마는 `toggle_theme`에서 다크로 간주됩니다.

## 관련 링크

- [설정과 레이아웃](api-config.md) — `chart_style`, `locale`, `theme_overrides`, `font_family`를 포함한 `ChartConfig` 필드.
- [드로잉과 오버레이](overlays.md) — 테마 팔레트 또는 사용자 지정 RGBA 색을 사용하는 Overlay 스타일.
- [이벤트 마커](markers.md) — 테마 팔레트를 인덱스하는 마커 스타일.
- [축과 서식](axes-and-formatting.md) — 테마 색상과 별개인 표시 서식.
