---
title: 로컬 개발과 기여
description: 저장소 레이아웃, 로컬 검사 명령, 미리보기 빌드, 성능 게이트, 문서 사이트 워크플로, 커밋 규칙을 설명합니다.
---

# 로컬 개발과 기여

이 페이지는 저장소에서 작업하는 방법을 설명합니다: 크레이트와 데모 레이아웃, CI를 따르는 로컬 검사 명령, 문서 사이트 워크플로, 미리보기 빌드 방법, 성능 게이트 실행 방법, 변경에 사용하는 커밋 규칙입니다.

## 저장소 레이아웃

| 경로 | 역할 |
|---|---|
| `crates/klinegp-core` | 순수 계산 커널. GPUI에 의존하면 안 됩니다. |
| `crates/klinegp-gpui` | GPUI 0.3 어댑터: `KLineChartView`, 사용자 정의 요소, 페인터, 텍스트 캐시, 입력. |
| `crates/klinegp` | 통합 파사드와 `overlay_store`. |
| `demo/preview-web` | 자체 Cargo workspace의 정적 GPUI Web 미리보기. |
| `demo/preview-tui-web` | 자체 Cargo workspace의 브라우저 TUI 미리보기. `klinegp-tui`(`app` feature 활성화)를 WebAssembly로 빌드합니다. |
| `demo/preview-desktop` | 자체 Cargo workspace의 데스크톱 미리보기. |
| `demo/preview-data` | 두 미리보기가 공유하는 결정론적 합성 시장 데이터와 `CHANNEL` 지표. |
| `docs/site` | VitePress 문서 센터. 독립 npm 하위 프로젝트이며 저장소 루트에 npm 파일이 없습니다. |
| `scripts` | `bench_gate.sh`, `frame_gate.sh`, `fullview_gate.sh`, `bump_version.py`, `publish_crates.sh`, `p17b_workloads.sh`. |
| `.github/workflows` | CI, Pages, 릴리스 워크플로. |

## 로컬 검사

변경을 제출하기 전에 저장소 루트에서 다음을 실행합니다:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p klinegp-gpui --features gpui-test-support --all-targets -- -D warnings
cargo test --workspace --all-targets
cargo test -p klinegp-gpui --features gpui-test-support --tests
cargo run --release -p klinegp-gpui --example basic_candles
```

처음 네 명령은 CI 작업을 따릅니다. feature가 활성화된 테스트 실행은 `gpui-test-support`가 필요한 GPUI 테스트를 다루며, 마지막 명령은 실제 창 `basic_candles` 예제를 엽니다.

## 테스트와 제약

- `klinegp-core`는 GPUI와 분리된 상태를 유지해야 하며 CI 의존성 가드로 강제됩니다. 단일 `gpui 0.3.0`만 허용하고 중복 버전은 거부됩니다. `gpui-test-support`는 테스트 전용입니다.
- 문서 사이트 검사는 단위 테스트(`docs-content.test.mjs`의 i18n과 콘텐츠 가드 포함), 사이트 검사(`check:site`), 브라우저 테스트(`test:browser`, Playwright, 로컬 Chrome 필요)로 구성된 병렬 npm 스크립트입니다.
- 브라우저 테스트는 병합된 `_site` 출력을 사용합니다. `assemble`은 문서 빌드와 `demo/preview-web/dist`, `demo/preview-tui-web/dist`를 병합합니다.
- 두 `cargo clippy` 명령은 `-D warnings`를 사용합니다. `cargo fmt --all -- --check`는 서식 검사이고 `cargo test`는 경고를 거부하지 않습니다. 같은 단계가 릴리스 워크플로에서도 다시 실행됩니다.

## 문서 사이트

`docs/site`의 문서 사이트는 `Node 22`와 `VitePress 1.6.4`로 빌드되는 독립 npm 하위 프로젝트입니다. 먼저 잠긴 의존성을 설치하고(`docs/site` 안에서 `npm ci`), 다음으로 저장소 루트에서 이 명령을 사용합니다:

```sh
npm --prefix docs/site ci
npm --prefix docs/site run docs:dev
npm --prefix docs/site run docs:build
npm --prefix docs/site run test:unit
npm --prefix docs/site run test:browser
npm --prefix docs/site run assemble
npm --prefix docs/site run check:site
```

문서 사이트에 페이지를 추가하려면:

1. `docs/site/docs-map.mjs`의 `SECTIONS`에 슬러그를 추가하면서 `allSlugs()`를 단일 고유 순서로 유지합니다.
2. 8개 언어 디렉터리에 동형 Markdown을 추가합니다: 제목과 H1은 i18n 제목과 일치하고, `description`은 비어 있지 않으며, 펜스 수와 코드 블록이 일치하고, 상대 링크는 기존 슬러그만 가리킵니다.
3. `.vitepress/theme/i18n/*.mjs`의 `site.guideTopics`에 `allSlugs()` 순서로 제목을 추가합니다.
4. `tests/unit/docs-content.test.mjs`에 페이지 토큰을 추가합니다.
5. `test:unit`, `docs:build`, `test:browser`를 실행합니다. 홈페이지 항목과 테마 레이블은 `UI`에서 파생되므로 엔드투엔드 상수를 변경할 필요가 없습니다.

## 미리보기 빌드

- 데스크톱 미리보기: `cargo run --manifest-path demo/preview-desktop/Cargo.toml`.
- 웹 및 TUI 미리보기 단독 개발: `cd demo/preview-web && trunk serve` 또는 `cd demo/preview-tui-web && trunk serve`. Trunk `0.22.2`, `wasm-bindgen-cli 0.2.130`, `wasm32-unknown-unknown` 대상, Rust `1.100.0`이 필요합니다. 릴리스 빌드는 `trunk build --release --public-url /KLineGP/preview-web/`와 `trunk build --release --public-url /KLineGP/preview-tui/`이며 출력은 각 demo의 `dist/`에 놓입니다(커밋되지 않음).
- 문서 홈페이지와 동일 출처 iframe을 검증하려면 통합 `_site` 병합 흐름을 사용하세요. VitePress와 Trunk 개발 서버를 동시에 실행하지 마세요.

## 성능 게이트

고정 작업 부하 베이스라인은 스크립트가 생성하며 `docs/benchmarks/` 아래에서 Git에 무시됩니다. 머신, OS, 하드웨어 변경 후 고정 베이스라인 머신에서만 업데이트할 수 있습니다.

```sh
# Update baselines (only on the fixed machine after an OS or hardware change)
bash scripts/bench_gate.sh --update
bash scripts/frame_gate.sh --update
bash scripts/fullview_gate.sh --update

# 15% P95 regression gates
bash scripts/bench_gate.sh
bash scripts/frame_gate.sh
bash scripts/fullview_gate.sh
```

P7/P8/P10 규칙은 `15%` P95 회귀 임계값입니다. 전체 정의는 [성능](performance.md)와 `docs/benchmark.md`를 참조하세요. P8과 P10은 잠금 해제된 GUI 세션이 필요합니다.

## 커밋과 협업

- Conventional Commit 접두사(`feat`, `fix`, `docs`, `refactor`, `test`, `chore`)를 사용하고 변경을 2–4개의 논리적 커밋으로 나눕니다.
- 로컬 전용 엔지니어링 기록(계획 메모, 아키텍처 결정 기록, 조사 노트, 머신별 베이스라인 파일)은 커밋하지 않으며 `docs/site/**` 같은 공개 파일은 Git에 넣습니다.
- 릴리스 워크플로와 버전 증가는 `docs/releasing.md`와 `CHANGELOG.md`에 설명되어 있습니다. 별도 기여자 협약은 없으므로 README와 CI가 기준입니다.

## 제한

- 로컬 테스트와 게이트는 고정 `macOS arm64` 환경에 의존합니다.
- 브라우저 테스트에는 로컬 Chrome과 병합 출력이 필요합니다.
- 문서 사이트 Node 의존성은 빌드 시에만 사용됩니다.

## 관련 링크

- [시작하기](getting-started.md) — 크레이트를 설치하고 첫 창을 엽니다.
- [환경과 플랫폼](environment.md) — 도구 체인, feature 플래그, 빌드 도구 요구 사항.
- [성능](performance.md) — 게이트 작업 부하와 15% P95 규칙.
- [예제와 레시피](examples.md) — 실행 가능한 예제와 호스트 레시피.
- [기능](capabilities.md) — 기능 범위와 전역 경계.
- [`CHANGELOG.md`](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md) — 버전 기록.
- [`docs/benchmark.md`](https://github.com/pengwow/KLineGP/blob/main/docs/benchmark.md) — 전체 벤치마크 노트.
- [`docs/releasing.md`](https://github.com/pengwow/KLineGP/blob/main/docs/releasing.md) — 릴리스 워크플로.
- [`demo/preview-web/README.md`](https://github.com/pengwow/KLineGP/blob/main/demo/preview-web/README.md) — Web 미리보기 가이드.
 - [`demo/preview-tui-web/README.md`](https://github.com/pengwow/KLineGP/blob/main/demo/preview-tui-web/README.md) — 브라우저 TUI 미리보기 가이드.
- [`demo/preview-desktop/README.md`](https://github.com/pengwow/KLineGP/blob/main/demo/preview-desktop/README.md) — 데스크톱 미리보기 가이드.
