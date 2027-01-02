---
title: 환경과 플랫폼
description: 도구 체인과 GPUI 버전 요구 사항, 검증된 플랫폼, feature 플래그, 웹 미리보기의 브라우저 요구 사항, 빌드 도구를 설명합니다.
---

# 환경과 플랫폼

이 페이지는 KLineGP를 사용하고 빌드하기 위한 환경 요구 사항을 모읍니다: 고정된 Rust와 GPUI 버전, 실제로 검증된 플랫폼, 선택적 feature 플래그, 웹 미리보기의 브라우저 요구 사항, 문서 사이트와 미리보기가 사용하는 빌드 도구입니다.

## 도구 체인과 의존성 버전

- Rust `1.101.0`은 `rust-toolchain.toml`로 고정되며 edition 2024와 rustfmt, clippy 컴포넌트가 포함됩니다.
- GPUI는 정확히 고정됩니다: `gpui = "=0.3.0"`. 차트 라이브러리에 직접 의존하는 호스트는 같은 GPUI 버전을 사용해야 합니다.
- 네이티브 창 호스트는 저장소 예제와 같은 feature 세트로 `gpui_platform`을 `=0.3.0`에 고정해야 합니다: `default-features = false`와 features `["font-kit", "wayland", "runtime_shaders", "x11", "multithreaded"]`.
- CI 의존성 가드는 `klinegp-core` 의존성 트리에 gpui가 없고, `gpui 0.3.0`이 단일이며, 중복된 gpui 버전이 없도록 강제합니다.

## 의존성

파사드에 의존해 네이티브 창을 여는 호스트의 의존성 블록은 다음과 같습니다:

```toml
[dependencies]
klinegp = "0.10.0"
gpui = "=0.3.0"
gpui_platform = { version = "=0.3.0", default-features = false, features = ["font-kit", "wayland", "runtime_shaders", "x11", "multithreaded"] }
```

데이터, 지표, 씬 구성만 필요한 호스트는 GPUI와 네이티브 창 호스트 없이 `klinegp-core`에 의존할 수 있습니다.

## 플랫폼과 데스크톱 세션

- 릴리스 검사와 crates.io 게시는 Linux x86_64(`ubuntu-latest`)에서 실행되며 기본 CI 게이트와 동일한 포맷, clippy, 워크스페이스 테스트, GPUI 헤드리스 테스트, 의존성 가드, 문서 검사를 수행합니다. 실제 창 검증과 성능 기준선은 계속 `macOS arm64`만 대상으로 합니다.
- 기본 CI 게이트(`fmt-clippy-tests-deps`)는 Linux x86_64(`ubuntu-latest`)에서 실행됩니다: `cargo fmt --all -- --check`, workspace 및 `gpui-test-support`를 활성화한 `klinegp-gpui` clippy, `cargo test --workspace --all-targets`, GPUI `gpui-test-support` headless 테스트 대상, 의존성 가드, 릴리스 스크립트 단위 테스트입니다.
- CI에는 Linux x86_64(`ubuntu-latest`)와 Windows x86_64(`windows-latest`)의 크로스 플랫폼 매트릭스도 포함됩니다: `cargo check --workspace --all-targets`, `cargo test -p klinegp-core --all-targets`, 그리고 `cargo test -p klinegp-gpui --features gpui-test-support` headless 테스트(기본 게이트와 동일한 GPUI headless 테스트 대상 집합)입니다.
- Linux 러너는 GPUI 빌드 의존성 `build-essential`, `pkg-config`, `libfontconfig-dev`, `libwayland-dev`, `libxkbcommon-dev`, `libxcb1-dev`, `libxkbcommon-x11-dev`, `libx11-xcb-dev`, `libxcb-randr0-dev`, `libxcb-xfixes0-dev`, `libvulkan1`, `mesa-vulkan-drivers`를 설치하고, Windows 러너는 사전 설치된 MSVC C++ 도구와 Windows SDK를 사용합니다.
- 실제 창과 성능 게이트는 Linux/Windows에서 실행되지 않습니다.
- 실제 창 예제와 P8/P10 성능 게이트는 로그인되어 잠금 해제된 데스크톱 세션이 필요합니다.
- 호스티드 CI 러너에서 측정한 수치는 고정 머신 베이스라인과 직접 비교할 수 없습니다.

## Feature 플래그

| Feature | 효과 | 기본값 |
|---|---|---|
| `gpui-test-support` | 테스트 전용: `gpui/test-support`를 통해 GPUI `TestAppContext` 지원을 활성화합니다. | 꺼짐; 프로덕션 의존성 트리에 절대 포함되지 않습니다. |
| `p17-present-probe` | 선택적 P17A present/vsync 프레임 간격 진단 프로브; `gpui/profiler`를 활성화합니다. | 꺼짐; P7/P8/P10 게이트에서 활성화되지 않으며 프로덕션 또는 게이트 출력을 바꾸지 않습니다. |

## 웹 미리보기 환경

- 웹 미리보기는 `wasm32-unknown-unknown`용 정적 GPUI Web 빌드입니다.
- `WebGPU` 또는 `WebGL2`를 지원하는 데스크톱 브라우저를 대상으로 합니다.
- 모든 시장 데이터는 결정론적 합성 데이터이며 미리보기에 백엔드나 API 키가 필요 없습니다.
- 첫 화면에는 포스터만 표시되고, 실행을 클릭하면 미리보기 스크립트와 WASM이 요청 시 로드됩니다.
- 임베드 모드 `?embed=1&lang=en|zh`는 원래 상단 바를 숨기고 `1280×596` 논리 뷰포트를 고정합니다.
- 960 px 미만 또는 거친 포인터에서는 문서 홈페이지 터미널과 내장 미리보기가 터치 레이아웃으로 전환됩니다. 전체 Demo 자체에는 터치 레이아웃이 없으며 `/preview-web/`에 있습니다.

## 빌드 도구

- 문서 사이트는 빌드 시에만 `Node 22`와 `VitePress 1.6.4`를 사용합니다. 저장소 루트에는 `package.json`이나 `node_modules`가 없으며 Node는 런타임이나 Cargo 의존성 그래프에 들어가지 않습니다.
- 웹 미리보기 빌드에는 `wasm32-unknown-unknown` 대상, `Trunk 0.22.2`, `wasm-bindgen-cli 0.2.130`이 필요하며 `Cargo.lock`과 맞춰야 합니다.
- 데스크톱 미리보기는 독립 Cargo workspace이며 `cargo run --manifest-path demo/preview-desktop/Cargo.toml`로 시작합니다.

## 성능 베이스라인 환경

회귀 게이트는 고정 `macOS arm64` 베이스라인 머신(`Apple M4`)과 `15%` P95 규칙을 사용합니다. 현재 P95가 베이스라인 P95에 1.15를 곱한 값을 넘으면 게이트가 차단합니다. 전체 측정 정의는 [성능](performance.md)과 저장소의 `docs/benchmark.md`에 있습니다.

## 제한

- 릴리스 검사는 Linux x86_64(`ubuntu-latest`)에서 실행됩니다. 실제 창과 성능 검증은 계속 `macOS arm64`만 대상으로 하며, Linux/Windows CI는 실제 창이나 성능 검증을 의미하지 않습니다.
- 웹 미리보기는 데스크톱 브라우저를 대상으로 하고 모바일이나 터치 SLA를 약속하지 않습니다.
- 첫 WASM 로드는 비교적 커서 느린 네트워크에서는 눈에 띄게 시간이 걸릴 수 있습니다.

## 관련 링크

- [시작하기](getting-started.md) — 크레이트를 설치하고 첫 창을 빌드합니다.
- [성능](performance.md) — 작업 부하, 15% P95 규칙, 게이트 명령.
- [웹 데모](web-demo.md) — 브라우저 미리보기와 임베드 모드.
- [로컬 개발과 기여](local-development.md) — 로컬 검사, 미리보기 빌드, 문서 사이트 명령.
- [버전과 호환성](migration.md) — 버전 기록과 호환성 참고.
