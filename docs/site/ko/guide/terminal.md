---
title: 터미널 TUI
description: "klinegp-tui와 klinegp CLI로 읽기 전용 터미널 분석: 설치, 조작, 호스트 제공 Overlay와 Marker, tick/bar 업데이트, 호환성과 한계."
---

# 터미널 TUI

`klinegp-tui`는 두 번째 렌더러로, 동일한 `klinegp-core` 씬을 `ratatui_core::Buffer`에 매핑합니다. `app` feature를 활성화하면 `TuiApp`, `Input`, `PointerInput`, 재생 상태, 결정적 데이터 도우미를 사용할 수 있습니다. 저장소의 `klinegp-cli`는 이 상태를 crossterm 터미널 루프로 감싸 `klinegp` 바이너리로 설치합니다. 터미널에서 차트 의미를 다시 구현하지 않습니다. 뷰포트, 축 스케일, 범례, 십자 커서, Overlay, Marker, 히트 테스트는 모두 `ChartState`, `compose_chart_scene`, core 히트 함수에서 나옵니다.

## 읽기 전용 지원 매트릭스

| 영역 | 지원 | 경계 |
| --- | --- | --- |
| 씬 렌더링 | 동일한 core 씬: 메인 + 거래량 2개 페인, MA(20)/MA(60)/VOL, 캔들, 축, 범례, LOD, truecolor/256/16/mono 팔레트, CJK 인식 텍스트 | 읽기 전용 렌더러; 터미널 전용 차트 의미 없음 |
| 십자 커서와 툴팁 | 키보드 `H`/`L`/`K`/`J`와 `c`, 포인터 호버; 범례 값과 툴팁은 공유 씬에서 | 읽기 전용; 고정 툴팁 없음 |
| 시간대 | 차트 수준 `TuiApp::time_zone()` / `set_time_zone(zone)`(기본값 `ChartTimeZone::fixed(TimeZoneOffset::UTC)`); 축 레이블, 버블, 툴팁 시간이 고정 오프셋, 호스트 `TimeZoneResolver` 또는 feature로 활성화되는 IANA 리졸버를 사용해 타임스탬프별로 해석됩니다 | 상호작용형 시간대 선택기, CLI 시간대 플래그, 작업 영역 영속화가 없습니다. 다음 렌더 프레임에서 새 시간대로 장면을 재구성합니다 |
| Overlay | `replace_overlays`로 호스트 제공 목록 설정; 클릭 또는 `set_selected_overlay`로 하나 선택 | 터미널 내 생성, 드래그, 앵커/텍스트 편집, 영속화 없음 |
| 이벤트 Marker | `replace_markers`로 호스트 제공 목록 설정; 0.8.0은 `layout_marker_frame_panes`로 모든 유효 패널에 Marker를 배치하고 히트 테스트하며, 공유 core 씬을 통해 `Bubble`/`Dot`/`Flag` 모양과 팔레트 또는 사용자 지정 RGBA 색상을 렌더링하고 `detail`이 있는 Marker의 호버 상태를 갱신(보이는 호버 요약이나 카드 없음) | 고정 상세 카드, 고정하기, 편집, Marker 단위 키보드 탐색 없음 |
| Marker 키보드 탐색과 뷰 연결 | 지원 안 함 | `PreviousMarker`/`NextMarker`와 `ChartLinkGroup`은 GPUI 전용; TUI에는 `HotkeyAction` Marker 탐색도 그룹 연결도 없음 |
| Marker 영속화 | 호스트 측 전용: `klinegp::marker_store` v1 JSON을 호스트가 사용 가능 | CLI/TUI에 연결되지 않음; 호스트가 검증, 저장, `replace_markers`로 재제출 |
| 마우스 | 이동으로 십자 커서 또는 Marker 모양 호버(Dot은 8px 사각형이 셀과 겹쳐도 히트); 왼쪽 클릭으로 Overlay 선택 | 드래그 편집, 휠 확대/축소, 전체 마우스 상호작용 없음 |
| 제어 | 재생/일시정지, 1×/4×/16× 속도, 어두운/밝은 테마, 9개 기간 순환, 재설정, 팬, 확대/축소, 따라가기 | CLI에서 합성 데이터 재생만; 실제 데이터는 호스트 소유 |
| 호스트 업데이트 | `apply_tick`과 `apply_bar`는 `Series`로 전달되고 지표를 다시 동기화 | 호스트가 tick을 bar 버킷에 정렬하고 데이터 소스를 소유 |
| 스냅샷 | 기본 플래그에서 `--once`와 `--ansi`는 0.5.0 바이트 출력 유지 | `--play`/`--speed`는 `--csv`와 함께 사용할 수 없음 |

## 설치 및 실행

`klinegp-tui`는 crates.io에 게시되어 있습니다. `klinegp-cli`는 `publish = false`이므로 저장소 체크아웃에서 실행합니다(바이너리 이름 `klinegp`).

```sh
cargo add klinegp-tui
cargo run -p klinegp-cli --release -- --rows 30 --cols 100 --play
cargo run -p klinegp-cli --release -- --once --cols 80 --rows 24
cargo run -p klinegp-cli --release -- --csv crates/klinegp-cli/examples/sample.csv --once
```

`--theme <dark|light>`는 차트 테마를, `--color`는 터미널 팔레트를 독립적으로 선택합니다. `--play`와 `--speed <1x|4x|16x>`는 합성 데이터 전용이며 `--csv`와 함께 쓰면 거부됩니다. `--once`와 `--ansi`는 초기 프레임만 출력합니다. stdin과 stdout이 모두 터미널일 때만 대화형 세션이 시작됩니다.

## 키와 마우스

- `Space`는 합성 재생을 전환하고, `s`는 속도 1× → 4× → 16×를 순환하며, `t`는 어두운/밝은 테마, `p`는 9개 표시 기간을 순환하고, `r`은 데이터와 뷰포트를 재설정합니다.
- `h`/`l`, `a`/`d` 또는 화살표 키로 팬합니다. `+`/`=`와 `-`/`_`는 1셀 단위로 확대/축소합니다. `f`는 최신 bar를 따라가고 `q`, `Esc`, `Ctrl-C`는 종료합니다.
- `H`/`L`/`K`/`J`는 십자 커서를 보이는 bar 기준 왼쪽/오른쪽 1개 또는 위/아래 1셀 이동하며 `c`는 지웁니다. 팬, 확대/축소, 재설정, 기간 변경, 호스트 데이터 업데이트는 오래된 포커스를 지웁니다.
- 마우스 이동은 셀 중심을 메인 플롯에 매핑합니다. `detail`이 있는 Marker 모양이 십자 커서보다 우선하며, 그렇지 않으면 십자 커서가 가장 가까운 bar에 스냅됩니다. Dot 마커는 폭이 8px에 불과하므로 셀 중심 히트에서 마커를 찾지 못하면 TUI는 8px 히트 사각형이 호버한 셀과 엄격히 겹치는 Dot도 매칭합니다. 즉 눈에 보이게 그려진 모든 점에는 호버 가능한 셀이 있으며 Bubble/Flag 히트 영역은 계속 셀 중심만 사용합니다. 왼쪽 클릭은 포인터 아래 최상위 Overlay를 선택하고 빈 플롯을 클릭하면 선택을 해제합니다. 영역을 벗어나거나 터미널 포커스를 잃으면 포인터 상태를 지웁니다.

## 호스트 제공 Overlay와 Marker

두 목록 모두 호스트가 소유합니다. 터미널 앱은 검증, 저장, 렌더링만 합니다. `replace_overlays`는 `ChartState`로 위임하고 `replace_markers`는 `validate_markers`로 검증합니다. 거부된 입력은 이전 목록과 호버 상태를 변경하지 않습니다. Marker 목록을 교체할 때 더 이상 존재하지 않거나 `detail`이 없는 id의 호버는 해제됩니다. Marker는 유효 레이아웃의 모든 패널(기본값 `PaneId(0)`)을 대상으로 할 수 있으며, TUI는 다중 패널 core 진입점으로 배치하고 최종 레이아웃을 히트 테스트하므로 다른 패널을 최대화하여 숨겨진 패널은 해당 프레임에서 Marker 호버가 없습니다. 세 가지 모양과 사용자 지정 RGBA 색상은 모두 같은 core 씬을 통해 렌더링되며, 저색상 터미널은 기존 색상 모드 규칙에 따라 사용자 지정 RGB를 양자화합니다. TUI는 마커 호버 상태(`hovered_marker()`)를 추적하지만 보이는 호버 요약을 그리지 않으며, 고정 상세 카드, 키보드 Marker 탐색, 뷰 연결은 TUI에 구현되어 있지 않습니다.

```rust
use klinegp_core::{
    ChartMarker, DataPoint, MarkerAnchor, MarkerDetail, MarkerId, MarkerShape, MarkerSide,
    MarkerStyle, Overlay, OverlayColor, OverlayId, OverlayKind, PaneId, Period,
};
use klinegp_tui::{ColorMode, Input, PointerInput, TuiApp};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor)?;
    let bar = app.series().last().expect("synthetic bars");
    let overlay = Overlay::new(
        OverlayId(1),
        OverlayKind::HorizontalLine,
        [DataPoint { time_ms: bar.ts as f64, price: bar.close }],
    )?;
    app.replace_overlays(vec![overlay])?;
    app.set_selected_overlay(Some(OverlayId(1)));
    app.replace_markers(vec![ChartMarker {
        id: MarkerId(7),
        pane: PaneId(0),
        anchor: MarkerAnchor::Bar { time_ms: bar.ts as f64, side: MarkerSide::Above },
        label: "CPI".to_owned(),
        style: MarkerStyle { color: OverlayColor::Palette(0), shape: MarkerShape::Flag },
        detail: Some(MarkerDetail { title: None, summary: None, lines: vec!["Consumer Price Index".to_owned()] }),
    }])?;
    app.handle_input(Input::CursorLeft);
    app.handle_pointer(PointerInput::Move { column: 40, row: 12 });
    Ok(())
}
```

## 호스트 주도 업데이트

호스트는 내장 피드 없이 실시간 데이터를 구동합니다. `apply_tick`은 bar 버킷에 정렬된 `Tick`을 받고, `apply_bar`는 전체 OHLCV `Bar`로 forming bar를 교체하거나 롤합니다. 둘 다 core의 `Series` 결과를 그대로 반환합니다. 실제 변경일 때만 합성 재생을 일시정지하고 지표를 다시 동기화하며 십자 커서와 Marker 호버를 지우고, 호스트 Overlay, Marker, 선택된 Overlay는 유지합니다. 오류와 `Dropped` 결과는 series revision, 지표, 포커스, 재생 상태를 변경하지 않습니다. CLI는 stdin, FIFO, 네트워크 수집을 추가하지 않으며 `playback.ticks`/`rolled_bars`는 합성 tick만 셉니다.

```rust
use klinegp_core::{Bar, Period, Tick};
use klinegp_tui::{ColorMode, TuiApp};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor)?;
    let bar = app.series().last().expect("synthetic bars");
    let outcome = app.apply_tick(Tick { ts: bar.ts + 3_600_000, price: bar.close + 0.5, volume_delta: 1.0 })?;
    let _ = outcome;
    let outcome = app.apply_bar(
        Bar { ts: bar.ts + 7_200_000, open: 100.0, high: 101.0, low: 99.0, close: 100.5, volume: 12.0 },
        None,
    )?;
    let _ = outcome;
    Ok(())
}
```

## 크기, 팔레트, 호환성

- 최소 터미널 크기는 `30x12`이며 더 작은 영역은 차트를 그리지 않고 `terminal too small (need at least 30x12)`를 표시합니다. CJK 전각 레이블은 클립 경계에서 잘리고, 전각 글리프의 연속 셀은 일반/ANSI 스냅샷에서 생략됩니다.
- Marker 색상: `OverlayColor::Custom`은 truecolor에서 직접 렌더링됩니다. 256색, 16색, 단색 모드에서는 기존 터미널 팔레트 규칙으로 양자화됩니다. Marker 모양, 패널 선택, 패널별 회피는 공유 core 레이아웃에서 옵니다.
- `TuiApp`은 터미널을 생성하거나 이벤트를 읽거나 파일을 건드리지 않으며 GPUI나 crossterm에 의존하지 않습니다. 터미널 수명 주기, 마우스 캡처, crossterm 이벤트 루프는 `klinegp-cli`만 담당합니다.
- 호환성: `Input`은 이제 `#[non_exhaustive]`이며 `CursorLeft`, `CursorRight`, `CursorUp`, `CursorDown`, `ClearCursor`, `TogglePlayback`, `CycleSpeed`, `ToggleTheme`, `CyclePeriod`가 추가되었습니다. `PointerInput`은 새로운 공개 enum입니다. 하위 코드의 `Input` `match`에는 와일드카드 분기가 필요합니다. 0.8.0부터 `ChartMarker` 리터럴에는 `pane`이 필요하고 `MarkerStyle`은 `{ color: OverlayColor, shape: MarkerShape }`를 사용합니다. [버전과 호환성](migration.md)을 참조하세요. `--once`/`--ansi` 기본 출력 바이트는 0.5.0과 동일합니다. 0.9.0부터 `TuiApp`에 `time_zone()`과 `set_time_zone(zone) -> bool`이 추가되었습니다. `ChartConfig`와 GPUI 뷰도 같은 차트 수준 설정을 노출합니다. 시간대 선택 UI나 CLI 플래그는 없으며 기본 고정 UTC 출력은 그대로입니다.

## 지원하지 않음(비목표)

- 터미널 내 Overlay 생성, 드래그, 핸들, 앵커 편집, 텍스트 편집, 영속화는 없습니다. Overlay는 호스트가 소유하고 호스트가 영속화합니다.
- 파라미터 대화상자, 고정 Marker 상세 카드, 키보드 Marker 탐색(`[`/`]`은 GPUI 전용), `ChartLinkGroup` 뷰 연결, 전체 마우스 드래그/휠 상호작용, GPUI와 픽셀 단위 동등성은 대상이 아닙니다. `marker_store`는 CLI/TUI에 연결되지 않았으며 호스트가 `replace_markers`를 호출하기 전에 직접 사용할 수 있습니다. TUI에는 시간대 선택기나 CLI 시간대 플래그가 없습니다(호스트가 고정 오프셋이나 사용자 리졸버를 프로그래밍 방식으로 설정합니다. [축과 서식](axes-and-formatting.md) 참고).
- 내장 시세 데이터, 실시간 피드, 거래 프로토콜은 없으며 CLI는 실행 중 심볼 전환을 제공하지 않습니다. 브라우저 TUI 데모는 자체 호스트 브리지를 통해 동일한 읽기 전용 앱 상태를 노출합니다.

관련: [역량](capabilities.md), [시작하기](getting-started.md), [드로잉과 오버레이](overlays.md), [이벤트 마커](markers.md), [상호작용과 단축키](interaction.md), [버전과 호환성](migration.md), [웹 데모](web-demo.md).
