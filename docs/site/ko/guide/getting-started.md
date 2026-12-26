---
title: 시작하기
description: KLineGP 0.1.0을 설치하고, 고정된 Rust와 GPUI 버전을 맞춘 뒤 첫 예제를 실행합니다.
---

# 시작하기

KLineGP는 GPUI로 만든 데스크톱 애플리케이션을 위한 Rust 네이티브 K라인 차트 엔진입니다. 여러분의 앱에 임베드하는 라이브러리로, 창과 데이터, 레이아웃은 호스트가 소유하고 KLineGP는 차트 뷰, 지표, 그리기 도구, 씬 구성을 제공합니다.

워크스페이스에는 세 개의 크레이트가 있습니다.

- `klinegp` — 통합 파사드입니다. 코어와 GPUI 계층을 다시 내보내고 버전이 지정된 Overlay JSON 영속성을 제공합니다.
- `klinegp-core` — 순수 연산 커널입니다. 데이터, 좌표, 지표, 그리기 도구, 씬 구성을 담당하며 GPUI 의존성이 없어 데이터, 지표, 씬 작업에 단독으로 사용할 수 있습니다.
- `klinegp-gpui` — GPUI 0.3 어댑터입니다. 오프스크린 준비, 페인팅, 텍스트 캐싱, 입력 적응을 담당합니다.

## 요구 사항

- **Rust 1.100.0** — 리포지토리는 [`rust-toolchain.toml`](https://github.com/pengwow/KLineGP/blob/main/rust-toolchain.toml)에서 툴체인을 고정하고 edition 2024를 사용하며 rustfmt와 clippy를 포함합니다.
- **GPUI 0.3.0, 정확히 이 버전** — 차트 라이브러리에 직접 의존하는 호스트는 `klinegp-gpui`와 동일한 `gpui 0.3.0`을 사용해야 하며 `gpui = "=0.3.0"`으로 고정합니다.
- **데스크톱 세션** — 실제 창 예제를 실행하려면 사용 가능한 데스크톱 세션이 필요합니다.

## 설치

KLineGP `0.1.0`은 Apache-2.0 라이선스로 [crates.io](https://crates.io/crates/klinegp)에 게시되어 있습니다. 호스트의 `Cargo.toml`에 파사드와 일치하는 GPUI 의존성을 추가합니다.

```toml
[dependencies]
klinegp = "0.1.0"
gpui = "=0.3.0"
```

GPUI 없이 데이터, 지표, 씬 구성만 사용한다면 `klinegp-core`에만 의존합니다.

```toml
[dependencies]
klinegp-core = "0.1.0"
```

API 참조: [docs.rs/klinegp](https://docs.rs/klinegp) 및 [docs.rs/klinegp-core](https://docs.rs/klinegp-core). 버전 기록: [CHANGELOG.md](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md).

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

- [`basic_candles`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs) — 실제 창 진입점이며 `--crosshair-demo`, `--p6-demo --showcase`, `--zoom-check`, `--frame-bench` 같은 CLI 모드도 제공합니다.
- [`loader_demo`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/loader_demo.rs) — 기록 데이터 로드와 자동 페이지 넘김.
- [`realtime_feed`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/realtime_feed.rs) — 실시간 틱.
- [`p6_overlay_demo`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p6_overlay_demo.rs) — Overlay 그리기와 편집.
- [`custom_indicator`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs) — 실행 가능한 가장 작은 컴파일 타임 Rust 사용자 정의 지표.

## 다음 단계

- [임베딩](embedding.md) — GPUI 호스트에서 `KLineChartView`를 마운트하고, 레이아웃을 선택하고, 데이터를 주입하고, 이벤트와 Overlay 영속성을 연결합니다.
- [기능](capabilities.md) — 데이터 로드, 차트 스타일, 지표, Overlay, 축, 이벤트와 현재 한계.
- [웹 데모](web-demo.md) — 브라우저 미리보기와 로컬 실행 방법.
- <a href="../../preview-web/" target="_blank" rel="noopener">전체 웹 데모</a> — GPUI 헤더와 자체 컨트롤을 갖춘 전체 미리보기.
