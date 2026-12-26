---
title: 성능
description: P7, P8, P10 성능 게이트가 측정하는 항목, 15% P95 회귀 규칙의 동작 방식, 그리고 그 뒤의 고정 워크로드.
---

# 성능

KLineGP의 성능 게이트는 차트 자체의 회귀 검사입니다. 고정된 합성 워크로드를 실행하고 현재 P95를 같은 장비에서 캡처한 기준선과 비교합니다. 라이브러리 간 비교나 FPS 약속, 모바일 또는 다중 플랫폼 SLA가 아닙니다.

## 게이트가 측정하는 항목

- **P7 — 오프라인 순수 코어 씬 구축 P95.** 헤드리스 `scene_build_us` 지표는 순수 코어 씬 빌드만 다룹니다: 레이아웃, 지표 동기화 및 계산, 자동 스케일링, 눈금, 패널, 캔들, 지표, 축, 범례, Overlay, `SceneBuilder::finish()`. GPUI 창 없이 실행되며 GPUI 페인트와 인코딩, present, vsync, 창 프레임 간격은 제외합니다. 고정 워크로드는 1280×720 논리 뷰포트에 100,000개의 1분 합성 바, 4개 패널, 5개 지표 바인딩, 7개 Overlay, 30개 워밍업 프레임, 600개 샘플링 프레임입니다.
- **P8 — 100k 워크로드의 실제 창 프레임 작업 P95.** `frame_work_us`는 씬 빌드와 GPUI 페인트 인코딩을 다루지만 present, vsync, GPU 프레임 간격은 포함하지 않습니다. 고정 워크로드는 1280×720 실제 창에 100,000개의 1분 합성 바, 기본 4개 패널, 5개 지표 바인딩, 7개 Overlay이며, 실제 창 예제 `basic_candles --frame-bench`가 구동하는 420프레임 팬 스윕입니다.
- **P10 — 1M 전체 보기 워크로드의 실제 창 프레임 작업 P95.** 이 게이트는 1,000,000개의 1분 합성 바를 `bar_width = 0.001`(완전히 축소되어 모든 바가 표시됨), 4개 패널, 5개 지표, 7개 Overlay로 실행하며, `p10_fullview_bench`가 구동하는 420프레임 스윕과 동일한 `frame_work_us` 지표를 사용합니다. 고정 전체 보기 워크로드는 Column LOD 경로를 실행합니다. 전체 설명은 이 워크로드와 후속 LOD, 블록 요약, 캐싱 프로브를 기술합니다.

P9, P11, 이후 조사는 물론 다른 프로브(1M 헤드리스, 확대, 실시간, 대체 창 워크로드 포함)도 이 페이지에서 새로운 결과로 다시 서술하지 않습니다. [전체 벤치마크 노트](https://github.com/pengwow/KLineGP/blob/main/docs/benchmark.md)에서 확인하세요.

## 기준선과 15% 규칙

기준선은 장비에 따라 달라지며 고정 macOS arm64 기준 장비(Apple M4)에서 생성합니다. CPU, OS, 툴체인 또는 주요 의존성을 변경하면 해당 장비에서 기준선을 새로 생성해야 합니다. P8과 P10은 추가로 실제로 로그인되어 있고 잠금 해제된 GUI 세션이 필요합니다. 호스팅된 러너의 수치는 로컬 기준선 실행과 직접 비교할 수 없습니다.

현재 P95가 기준선 P95에 `(1 + 0.15)`를 곱한 값보다 높으면(기준선보다 15% 초과) 게이트가 차단합니다. 게이트는 임계값을 자동으로 완화하지 않습니다. 스크립트는 결과를 조용히 강제 변환하지 않고 장비 불일치나 유효하지 않은 기준선을 별도로 보고합니다.

`frame_work_us`는 GPU present와 vsync를 제외하므로 종단 간 프레임 속도를 증명하지 않습니다. 결과는 캡처 당시의 고정 환경과 고정 워크로드에만 해당하며, 다른 하드웨어나 다른 워크로드, 모바일 및 다중 플랫폼 대상에는 적용되지 않습니다.

## 게이트 실행

기준선 JSON 파일은 로컬 전용이며 `docs/benchmarks/` 아래에 있고 git에서 제외됩니다. 대상 장비에서 먼저 생성하고 장비나 OS가 바뀌면 갱신한 다음 게이트를 실행합니다.

```sh
# Regenerate on the fixed baseline machine
# after an OS or hardware change
bash scripts/bench_gate.sh --update
bash scripts/frame_gate.sh --update
bash scripts/fullview_gate.sh --update

# Run the 15% P95 regression gates
bash scripts/bench_gate.sh
bash scripts/frame_gate.sh
bash scripts/fullview_gate.sh
```

게이트 스크립트는 [bench_gate.sh](https://github.com/pengwow/KLineGP/blob/main/scripts/bench_gate.sh), [frame_gate.sh](https://github.com/pengwow/KLineGP/blob/main/scripts/frame_gate.sh), [fullview_gate.sh](https://github.com/pengwow/KLineGP/blob/main/scripts/fullview_gate.sh)입니다. P7, P8, P10은 각각 [p7_bench.rs](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p7_bench.rs), [basic_candles.rs](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs), [p10_fullview_bench.rs](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p10_fullview_bench.rs)입니다. 전체 워크로드 정의, 측정 세부 사항, 후속 프로브는 [벤치마크 노트](https://github.com/pengwow/KLineGP/blob/main/docs/benchmark.md)에 있습니다.
