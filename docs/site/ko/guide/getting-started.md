---
title: 시작하기
description: KLineGP를 설치하고, 고정된 Rust와 GPUI 버전을 맞춘 뒤 첫 창 또는 터미널 차트를 띄우고 예제를 살펴봅니다.
---

# 시작하기

KLineGP는 GPUI와 터미널 TUI 렌더링을 지원하는 고성능 Rust 네이티브 금융 차트 엔진입니다. 여러분의 앱에 임베드하는 라이브러리로, 창 또는 터미널과 데이터, 레이아웃은 호스트가 소유하고 KLineGP는 차트 뷰, 지표, 그리기 도구, 씬 구성을 제공합니다.

워크스페이스에는 여섯 개의 크레이트가 있습니다.

- `klinegp` — 통합 파사드입니다. 코어와 GPUI 계층을 다시 내보내고 버전이 지정된 Overlay JSON 영속성을 제공합니다.
- `klinegp-core` — 순수 연산 커널입니다. 데이터, 좌표, 지표, 그리기 도구, 씬 구성을 담당하며 GPUI 의존성이 없어 데이터, 지표, 씬 작업에 단독으로 사용할 수 있습니다.
- `klinegp-agg` — 독립적인 틱-TO-OHLCV 집계 크레이트입니다. `TradeTick` 입력, 다중 주기 `Period` 버킷, 선택적 시간대/DST 달력 경계, 시드된 기록을 제공합니다. `klinegp-core`에만 의존하며 GPUI, TUI, 네트워크 의존성이 없습니다. [틱 집계](aggregation.md)를 참고하세요.
- `klinegp-gpui` — GPUI 0.3 어댑터입니다. 오프스크린 준비, 페인팅, 텍스트 캐싱, 입력 적응을 담당합니다.
- `klinegp-tui` — 공유 core 씬을 터미널로 래스터화하는 ratatui 렌더러입니다. truecolor/256/16/mono 팔레트와 점자 서브셀 기하를 지원하며, 선택적 `app` feature가 플랫폼 독립적인 터미널 상태, 키보드 동작, 합성 Tick 재생을 네이티브 CLI와 브라우저 데모에 공유합니다.
- `klinegp-cli` — `klinegp` 바이너리로 설치되는 네이티브 터미널 루프입니다. CSV/합성 데이터와 `--once` / `--ansi` 스냅샷을 지원합니다.

## 요구 사항

- **Rust 1.101.0** — 리포지토리는 [`rust-toolchain.toml`](https://github.com/pengwow/KLineGP/blob/main/rust-toolchain.toml)에서 툴체인을 고정하고 edition 2024를 사용하며 rustfmt와 clippy를 포함합니다.
- **GPUI 0.3.0, 정확히 이 버전** — 차트 라이브러리에 직접 의존하는 호스트는 `klinegp-gpui`와 동일한 `gpui 0.3.0`을 사용해야 하며 `gpui = "=0.3.0"`으로 고정합니다.
- **데스크톱 세션** — 실제 창 예제를 실행하려면 사용 가능한 데스크톱 세션이 필요합니다.

## 설치

KLineGP는 Apache-2.0 라이선스로 [crates.io](https://crates.io/crates/klinegp)에 게시되어 있습니다. 호스트의 `Cargo.toml`에 파사드와 일치하는 GPUI 의존성을 추가합니다.

```toml
[dependencies]
klinegp = "0.10.0"
gpui = "=0.3.0"
```

GPUI 없이 데이터, 지표, 씬 구성만 사용한다면 `klinegp-core`에만 의존합니다.

```toml
[dependencies]
klinegp-core = "0.10.0"
```

렌더러와 독립적으로 틱을 OHLCV로 집계하려면 `klinegp-agg = "0.10.0"`에 의존하세요. 달력 버킷이 IANA 시간대와 DST 규칙을 따라야 할 때는 `iana-timezone` feature를 활성화하세요. [틱 집계](aggregation.md)를 참고하세요.

API 참조: [docs.rs/klinegp](https://docs.rs/klinegp), [docs.rs/klinegp-core](https://docs.rs/klinegp-core) 및 [docs.rs/klinegp-agg](https://docs.rs/klinegp-agg). 버전 기록: [CHANGELOG.md](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md).

## 첫 번째 창

최소 호스트는 몇 개의 유효한 `Bar`로 `Series`를 만들고, `gpui_platform::application()` 안에서 차트를 생성해 `Render`를 구현한 호스트 엔티티에 마운트합니다. `Bar`의 타임스탬프는 UTC 밀리초이며 엄격히 증가해야 하고, 각 bar는 `high >= max(open, close)`, `low <= min(open, close)`, `volume >= 0`을 만족해야 합니다.

```rust
use gpui::{
    Bounds, Context, Entity, Render, Window, WindowBounds, WindowOptions, div, prelude::*, px, size,
};
use klinegp_core::{Bar, Period, Series, Theme};
use klinegp_gpui::{ChartConfig, KLineChartView};

struct ChartHost {
    chart: Entity<KLineChartView>,
}

impl Render for ChartHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.chart.clone())
    }
}

fn main() {
    // ts in UTC milliseconds, strictly increasing; high >= max(open, close), low <= min(open, close), volume >= 0.
    let bars = [
        Bar { ts: 1_704_067_200_000, open: 100.0, high: 101.2, low: 99.4, close: 100.8, volume: 1_200.0 },
        Bar { ts: 1_704_067_260_000, open: 100.8, high: 102.0, low: 100.1, close: 101.5, volume: 980.0 },
        Bar { ts: 1_704_067_320_000, open: 101.5, high: 101.9, low: 100.6, close: 101.0, volume: 1_450.0 },
    ];
    let series = Series::from_closed("DEMO", Period::Min1, bars).expect("valid bars");

    gpui_platform::application().run(move |cx| {
        let bounds = Bounds::centered(None, size(px(960.0), px(600.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |_window, cx| {
                // Hand the series and single-pane config to the view and mount it in the Render host.
                let chart = cx.new(|cx| {
                    KLineChartView::new(series, ChartConfig::single_pane(), Theme::dark(), cx)
                });
                cx.new(|_cx| ChartHost { chart })
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
```

실제 네이티브 창에는 같은 버전과 예제와 동일한 features의 `gpui_platform`도 필요합니다: `gpui_platform = { version = "=0.3.0", default-features = false, features = ["font-kit", "wayland", "runtime_shaders", "x11", "multithreaded"] }`. `klinegp-gpui` 예제는 `klinegp_core`와 `klinegp_gpui`에서 가져오며, `klinegp` 파사드에 의존하는 호스트는 같은 타입을 `klinegp`에서 가져옵니다. 타이틀바, 합성 데이터, CLI 모드를 포함한 전체 실제 창 진입점은 [`basic_candles`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs)를 참고하고 `cargo run --release -p klinegp-gpui --example basic_candles`로 실행합니다.

## 빌드 및 테스트

리포지토리 루트에서 실행합니다.

```sh
# Compile checks and full tests
cargo check --workspace
cargo test --workspace --all-targets

# Full test suite with GPUI test support
cargo test -p klinegp-gpui --features gpui-test-support --tests

# Run a real-window example
cargo run --release -p klinegp-gpui --example basic_candles
```

## 예제

실행 가능한 예제는 `crates/klinegp-gpui/examples/` 아래에 있습니다. `cargo run --release -p klinegp-gpui --example <name>`으로 실행하며, 앞 절에서 실행한 예제는 `basic_candles`입니다.

| 예제 | 용도 | 실행 명령 |
| --- | --- | --- |
| [`basic_candles`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs) | 실제 창 진입점이며 `--crosshair-demo`, `--p6-demo --showcase`, `--zoom-check`, `--frame-bench` 같은 모드도 제공합니다. | `cargo run --release -p klinegp-gpui --example basic_candles` |
| [`loader_demo`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/loader_demo.rs) | 비동기 기록 데이터 로드, 자동 페이지 넘김, 실패 후 재시도. | `cargo run --release -p klinegp-gpui --example loader_demo` |
| [`realtime_feed`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/realtime_feed.rs) | 실시간 tick 푸시. | `cargo run --release -p klinegp-gpui --example realtime_feed` |
| [`p6_overlay_demo`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p6_overlay_demo.rs) | Overlay 그리기와 편집. | `cargo run --release -p klinegp-gpui --example p6_overlay_demo` |
| [`custom_indicator`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs) | 가장 작은 컴파일 타임 Rust 사용자 정의 지표. | `cargo run --release -p klinegp-gpui --example custom_indicator` |
| [`p0_spike`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p0_spike.rs) | 초기 프로토타입과 검증. | `cargo run --release -p klinegp-gpui --example p0_spike` |
| [`p7_bench`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p7_bench.rs) | 오프라인 순수 core 씬 구성 벤치마크. | `cargo run --release -p klinegp-gpui --example p7_bench` |
| [`p8_scale_bench`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p8_scale_bench.rs) | 100k 규모 워크로드 예제. | `cargo run --release -p klinegp-gpui --example p8_scale_bench` |
| [`p10_fullview_bench`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p10_fullview_bench.rs) | 1M 전체 보기 벤치마크. | `cargo run --release -p klinegp-gpui --example p10_fullview_bench` |
| [`p17b_workloads`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p17b_workloads.rs) | 보충 워크로드 스크립트에 대응하는 예제. | `cargo run --release -p klinegp-gpui --example p17b_workloads` |

## 다음 단계

- [임베딩](embedding.md) — GPUI 호스트에서 `KLineChartView`를 마운트하고, 레이아웃을 선택하고, 데이터를 주입하고, 이벤트와 Overlay 영속성을 연결합니다.
- [데이터 연동](data-integration.md) — `Series`, `DataLoader`, `Tick`으로 차트에 데이터를 공급하고, tick을 푸시하고, 종목이나 주기를 전환합니다.
- [사용자 정의 지표](custom-indicators.md) — 컴파일 타임 Rust 사용자 정의 지표를 구현, 등록, 설정합니다.
- [기능](capabilities.md) — 데이터 로드, 차트 스타일, 지표, Overlay, 축, 이벤트와 현재 한계.
- [웹 데모](web-demo.md) — 브라우저 미리보기와 로컬 실행 방법.
- <a href="../../preview-web/" target="_blank" rel="noopener">전체 웹 데모</a> — GPUI 헤더와 자체 컨트롤을 갖춘 전체 미리보기.
