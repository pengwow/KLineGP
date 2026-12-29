---
title: 예제와 레시피
description: 실행 가능한 예제 색인과 데이터 로딩, Overlay, 사용자 정의 지표, 이벤트, 테마, SVG 내보내기를 위한 복사 가능한 레시피를 설명합니다.
---

# 예제와 레시피

이 페이지는 저장소의 실행 가능한 예제를 색인화하고 일반적인 호스트 작업을 위한 짧고 복사 가능한 레시피를 모읍니다. 예제는 `crates/klinegp-gpui/examples/`에 있으며 보통 `cargo run --release -p klinegp-gpui --example <name>`으로 실행합니다(개발 디버깅 시 `--release`를 뺍니다). 모두 결정론적 합성 데이터로만 실행되며 시장 피드에 연결하거나 거래 터미널을 구현하는 예제는 없습니다.

## 예제 색인

| 예제 | 보여 주는 내용 | 주요 플래그와 메모 |
|---|---|---|
| `basic_candles` | 100,000개의 합성 1분 바를 가진 실제 창 진입점. | `--crosshair-demo`, `--p6-demo --showcase`, `--zoom-check`, `--frame-bench`(P8 실제 창 프레임 게이트) 등 모드 지원. |
| `loader_demo` | 비동기 `DataLoader` 기록 로딩, 자동 페이징, 실패 후 재시도. | `--delay-ms`, `--run-secs`, `--auto-retry`. |
| `realtime_feed` | 합성 데이터의 100 tick/s 실시간 틱 푸시. | `--duration-secs`, `--ticks-per-sec`. |
| `p6_overlay_demo` | Overlay 그리기와 편집. | `basic_candles --p6-demo --showcase`가 쇼케이스 조합. |
| `custom_indicator` | 가장 작은 컴파일 시점 사용자 정의 지표(`HighLowChannelDef` / `CHANNEL`, 기본 창 20, 범위 2–240). | `cargo run -p klinegp-gpui --example custom_indicator`. |
| `p0_spike` | 100,000개 합성 캔들을 위한 자기 완결형 초기 GPUI 프로브. 공개 라이브러리 API를 호출하지 않으며 생산 코드가 아닙니다. | `--autodrive`, `--probes`. |
| `p7_bench` | 오프라인 순수 코어 씬 구성 벤치마크(P7). | `--json`, `--write-baseline`, `--baseline`. |
| `p8_scale_bench` | 1M bar 헤드리스 씬 스트레스 프로브(CI 게이트에 연결되지 않음). | `--json`, `--write-baseline`, 선택적 `--baseline`. |
| `p10_fullview_bench` | 1M 전체 보기 프레임 작업 벤치마크(P10). | `--present-probe`는 `p17-present-probe` feature가 필요합니다. |
| `p17b_workloads` | 보조 실제 창 작업 부하: 확대, 실시간, 와이드. | `--workload`에 `zoom`, `realtime`, `wide` 지정. |
| `realtime_subscription` | 실제 창에서 `set_loader` + `load_latest` 후 `DataLoader::subscribe` 자동 구독, `RealtimeUpdate::Bar` 푸시, `stop_realtime` 호출, `subscribe_chart_events`로 `RealtimeStatusChanged` 전환 출력을 보여 줍니다. | `--run-secs`, `--interval-ms`. 몇 초 후 자동 종료됩니다. |
| `showcase_0_3` | 0.3 호스트 기능을 실제 창에서 둘러봅니다: 사용자 정의 `Period`(`PeriodSpec`/`PeriodUnit`), tick 구독과 `restart_realtime`/`stop_realtime`, `SymbolMeta`와 `set_symbol_meta`, `create_overlay`/`remove_overlay`, `create_indicator_pane` 및 패널 높이/최대화/제거, zoom/scroll 스위치, `push_bar`, 그리고 `RealtimeStatusChanged`, `PanesChanged`, `ViewportAction`, `CandleBarClicked`, `PaneDividerDragged` 이벤트 집계. | 약 5초 후 자동 종료되며 `[showcase-0.3]` 로그를 출력합니다. 네트워크에 연결하지 않습니다. |
| `custom_extensions_0_4` | 하나의 `IndicatorCatalog`를 공유하는 두 `KLineChartView`: 출력별 스타일, `Step`/`Band` 그리기, 지표 스냅샷, 사용자 지정 단축키 이벤트, 오버레이 일괄 필터링, 큰 숫자 형식화. | `cargo run -p klinegp-gpui --example custom_extensions_0_4`; 내장 합성 데이터 사용; `b` / `Ctrl+C`를 누르기 전에 차트를 클릭해 포커스를 맞춥니다. |

P8 회귀 게이트는 실제 창 `basic_candles --frame-bench` 작업 부하를 실행합니다. `p8_scale_bench`는 별도의 1M bar 헤드리스 씬 스트레스 프로브이며 CI 게이트에 연결되지 않았습니다.

## 레시피

아래 스니펫은 호스트 측 스케치입니다: `view`는 GPUI 엔티티 안에서 `ChartConfig`로 만든 `KLineChartView`, `cx`는 그 컨텍스트, `loaded_series`와 `tick`은 예시 변수입니다. 시그니처는 크레이트 소스와 일치하며 전체 데이터 의미론은 [데이터 연동](data-integration.md)에 있습니다.

### 1. 빈 시리즈 시작, 데이터 주입, 틱

```rust
let series = Series::new("DEMO", Period::Min1);
// Create the view from an empty Series; replace it when data arrives.
view.set_data(loaded_series, cx);
// Realtime tick: a valid update only marks the view dirty and never calls cx.notify();
// the host triggers the redraw after applying the tick.
let outcome = view.push_tick(tick)?;
cx.notify();
```

`Series::new("DEMO", Period::Min1)`은 빈 시리즈를 만들고, `set_data`는 로드된 시리즈를 교체하며, `tick`은 `Tick` 값입니다. `push_tick`은 `Result<TickOutcome, SeriesError>`를 반환하며, 유효한 업데이트는 뷰를 더티로 표시만 하므로 호스트가 틱을 적용한 뒤 `cx.notify()`를 호출합니다.

### 2. Overlay 저장과 복원

```rust
let json = serialize_overlays(view.overlays()).expect("valid overlays");
let restored = deserialize_overlays(&json).expect("v2 envelope");
view.replace_overlays(restored, cx).expect("valid overlays");
```

`serialize_overlays`와 `deserialize_overlays`는 `overlay_store` 파사드(`klinegp` 크레이트가 재수출)에서 오며, 목록을 `OVERLAY_FORMAT_VERSION = 2`를 가진 버전 지정 문서로 감쌉니다. `serialize_overlays`는 v2를 기록하고, `deserialize_overlays`는 버전 `1`과 `2`(`1..=2`)를 허용하며 v1 데이터는 다음 저장 시 v2로 자동 승격됩니다. `replace_overlays`는 교체 전에 목록 전체를 검증하므로 유효하지 않은 봉투나 Overlay는 현재 차트 상태를 변경하지 않습니다.

### 3. 사용자 정의 지표 등록과 생성

```rust
view.register_indicator(Arc::new(HighLowChannelDef))
    .expect("valid custom indicator definition");
let id = view
    .create_registered_indicator(
        PaneId(0),
        CustomIndicatorKey::new("example.high-low-channel", [20.0]),
        cx,
    )
    .expect("registered indicator");
```

`register_indicator`는 정의를 이 뷰의 레지스트리에 저장하고 중복 id나 잘못된 메타데이터를 거부합니다. `create_registered_indicator`는 주어진 패널에 인스턴스를 만들고 `IndicatorId`를 반환합니다. `HighLowChannelDef` 구현은 [사용자 정의 지표](custom-indicators.md)와 `examples/custom_indicator.rs`에 있습니다.

### 4. 차트 이벤트 구독

```rust
let subscription = view.subscribe_chart_events(|event| {
    if let ChartEvent::VisibleRangeChanged { bar_count, .. } = event {
        println!("bars: {bar_count}");
    }
});
view.unsubscribe_chart_events(subscription);
```

`subscribe_chart_events`는 콜백을 추가하고 `unsubscribe_chart_events`가 다시 받을 수 있는 `ChartEventSubscriptionId`를 반환합니다. 콜백은 동기적으로 실행되며 뷰를 변경하면 안 됩니다. 모든 이벤트 배리언트와 순서는 [이벤트](events.md)를 참조하세요.

### 5. 테마 오버라이드와 포매터

```rust
let overrides = ThemeOverrides {
    up: Some(Color { r: 0xF8, g: 0x51, b: 0x49, a: 0xFF }),
    ..ThemeOverrides::new()
};
view.set_theme_overrides(overrides, cx);
```

`ThemeOverrides`는 변경하려는 토큰만 담습니다. `..ThemeOverrides::new()`는 다른 모든 토큰을 기본 테마로 남깁니다. `set_theme_overrides`는 값이 같으면 `false`를 반환합니다. `set_tick_formatters`와 `set_tooltip_formatter`는 `AxisTickFormatters`와 `TooltipFormatter`를 받습니다. [축과 서식](axes-and-formatting.md)과 [테마와 화면 표시](theming.md)를 참조하세요.

### 6. SVG 내보내기, 스타일과 테마 전환

```rust
let svg = view
    .export_svg(&SvgExportOptions::default())
    .expect("rendered scene");
std::fs::write("chart.svg", svg).expect("write svg");
view.set_chart_style(ChartStyle::CandleStroke, cx);
view.toggle_theme(cx);
```

`export_svg`는 가장 최근에 그린 씬을 단독 SVG 문자열로 변환하고 첫 페인트 전에는 `SvgExportError::NotRendered`를 반환합니다. `set_chart_style`은 메인 차트의 모양을 전환하고 `toggle_theme`은 다크와 라이트 기본 테마 사이를 뒤집습니다. 둘 다 엔티티를 다시 빌드하거나 데이터를 버리지 않습니다.

## 제한

- 예제는 결정론적 합성 데이터만 사용하며 실시간 시장 피드나 거래 터미널이 아닙니다.
- 벤치마크 예제는 저장소 로컬 회귀 게이트용이며 라이브러리 간 비교가 아닙니다.
- 실제 창 예제와 P8/P10 게이트만 사용 가능한 데스크톱 세션(과 고정 머신 베이스라인)을 필요로 합니다. `p7_bench`와 `p8_scale_bench`는 헤드리스이며 데스크톱 세션이 필요하지 않습니다.

## 관련 링크

- [시작하기](getting-started.md) — 크레이트를 설치하고 첫 창을 엽니다.
- [데이터 연동](data-integration.md) — `Series`, `DataLoader`, `Tick`의 전체 의미론.
- [사용자 정의 지표](custom-indicators.md) — `HighLowChannelDef`의 전체 정의.
- [드로잉과 오버레이](overlays.md) — Overlay 생성, 편집, 영속화.
- [테마와 화면 표시](theming.md) — 테마 토큰과 오버라이드.
- [이벤트](events.md) — 이벤트 구독과 배리언트.
- [View API 빠른 참조](api-view.md) — 메서드 목록과 반환 타입.
