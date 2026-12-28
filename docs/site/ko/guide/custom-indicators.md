---
title: 사용자 정의 지표
description: KLineChartView에서 컴파일 타임 Rust 사용자 정의 지표를 구현, 등록, 생성 및 재구성하는 방법을 설명합니다.
---

# 사용자 정의 지표

사용자 정의 지표는 호스트 크레이트에 컴파일되는 일반 Rust 코드로 고정된 내장 지표 집합을 확장합니다. 정의는 `IndicatorDefinition`을 구현하고 숫자 매개변수 메타데이터를 제공하며 증분 `Indicator`를 빌드합니다. 호스트는 특정 `KLineChartView`에 정의를 등록하고, 그로부터 인스턴스를 생성하며, 나중에 뷰를 다시 빌드하지 않고 인스턴스의 매개변수를 교체할 수 있습니다.

이 페이지는 확장 계약을 설명하고 `HighLowChannelDef` 예제를 단계별로 살펴보며 뷰 API와 제한을 나열합니다. 내장 지표의 동작은 [지표](indicators.md)에서 다룹니다.

## 위치

- 사용자 정의 지표는 컴파일 타임에 호스트 자체 Rust 크레이트에 컴파일됩니다. 스크립트, 동적 라이브러리, 핫 리로드, 런타임 등록 프로토콜이 없습니다.
- 레지스트리는 전역 테이블이 아닌 단일 `KLineChartView` 인스턴스에 속합니다. 한 차트에 정의를 등록해도 다른 뷰에서는 보이지 않습니다.
- 첫 버전은 숫자 매개변수만 지원하며 기존 출력 기본 요소(선, 히스토그램, 원)와 기존 테마 색상 의미를 재사용합니다.
- 등록된 인스턴스는 내장 인스턴스처럼 동작합니다. 패널 범례에 참여하고 축 자동 범위 계산에 참여하며 공유 매개변수 대화상자를 열고 같은 뷰 메서드로 Y축에 바인딩됩니다.

## 인터페이스

### IndicatorDefinition

`IndicatorDefinition`은 하나의 사용자 정의 지표에 대한 컴파일 타임 설명입니다. `id`는 `IndicatorSpec`에 저장되는 안정적인 식별자이고, `name`은 자동 매개변수 접미사를 제외한 범례 및 매개변수 대화상자에 표시되는 기본 표시 이름입니다.

| 메서드 | 계약 |
|---|---|
| `id(&self) -> &str` | 안정적인 정의 ID. 최대 128바이트의 비어 있지 않은 ASCII 식별자여야 합니다. `.`, `_`, `-`, `:`를 사용할 수 있으며 예로 `example.high-low-channel`이 있습니다. |
| `name(&self) -> &str` | 비어 있지 않은 기본 표시 이름. 매개변수 값은 레지스트리가 추가하므로(`NAME(p1,p2)`) 이름에 포함하면 안 됩니다. |
| `parameters(&self) -> &'static [IndicatorParamSpec]` | 인스턴스 순서의 숫자 매개변수 메타데이터. 기본 구현은 빈 슬라이스를 반환합니다. |
| `build(&self, params: &IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError>` | 이미 검증된 매개변수로 계산 인스턴스 하나를 빌드합니다. 팩토리가 값을 거부하면 `IndicatorBuildError::Invalid`를 반환합니다. |

### Indicator

`Indicator`는 출력을 설명하고 이를 계산하는 증분 상태 머신을 만듭니다. 이 트레이트는 `Send + Sync`이며 내장 및 사용자 정의 지표 모두에서 공유됩니다.

| 메서드 | 계약 |
|---|---|
| `outputs(&self) -> &[OutputSpec]` | 출력이 하나 이상 있어야 합니다. `OutputId`는 0부터 시작해 연속이어야 하며 출력 이름은 비어 있지 않고 고유해야 합니다. |
| `warmup(&self) -> usize` | 처음 `warmup`개 바(`0..warmup`)는 모든 출력에서 누락값을 보고합니다. |
| `create_state(&self) -> Box<dyn IndicatorState>` | 빈 상태에서 시작해 한 번에 하나의 바를 진행하는 증분 상태를 만듭니다. |
| `recompute_all(&self, series: &Series) -> Vec<Vec<f64>>` | 출력 우선 순서의 전체 참조 결과입니다. 기본 구현은 새 상태에서 같은 증분 `step_with_turnover`와 형성 중 바용 `snapshot`을 재생합니다. 독립적인 수학적 참조와 교차 검증이 필요할 때만 재정의하세요. |

### IndicatorState

`IndicatorState`는 증분 계산 단위입니다. 뷰는 바마다 한 번 진행하며 스냅샷을 사용해 커밋된 상태를 변경하지 않고 형성 중인 바를 다시 계산합니다.

| 메서드 | 계약 |
|---|---|
| `step(&mut self, bar: &Bar, out: &mut [f64])` | 바를 하나 진행합니다. `out.len()`은 출력 개수와 같으며 누락값에는 `f64::NAN`을 기록합니다. |
| `step_with_turnover(&mut self, bar: &Bar, turnover: Option<f64>, out: &mut [f64])` | 해당 바의 알려진 거래대금 사이드카 값(선택 사항)과 함께 바를 하나 진행합니다. 기본 구현은 `step`에 위임하므로 거래대금을 고려하지 않는 지표는 재정의할 필요가 없습니다. |
| `snapshot(&self) -> Box<dyn IndicatorState>` | 형성 중인 바를 다시 계산하는 데 쓰는 고정 크기 상태 복사본입니다. 과거 출력 배열을 복사하면 안 됩니다. |

### 출력과 색상

`OutputSpec`은 하나의 출력 선언입니다: `{ id: OutputId, name, draw: OutputDraw, color: OutputColor }`. `OutputId`는 `outputs()`에 대한 0 기반 인덱스입니다.

- `OutputDraw::Line`은 유한값을 지나는 꺾은선을 그립니다.
- `OutputDraw::Histogram`은 0 기준선에서 측정한 막대를 그립니다.
- `OutputDraw::Circle`은 각 유한값에 대해 바 위치에 점 하나를 그립니다.

`OutputColor`는 디스플레이 레이어가 활성 테마에 대해 해석합니다:

| 값 | 해석되는 색 의미 |
|---|---|
| `OutputColor::Palette(u8)` | `theme.series_palette[index % 8]`을 사용합니다. |
| `OutputColor::Volume` | 바가 시가 이상에서 마감하면 `theme.volume_up`, 그렇지 않으면 `theme.volume_down`을 사용합니다. |
| `OutputColor::Sign` | 값이 `>= 0`이면 `theme.up`, 그렇지 않으면 `theme.down`을 사용합니다. |
| `OutputColor::Midpoint` | 값이 바의 `(high + low) / 2` 미만이면 `theme.up`, 그렇지 않으면 `theme.down`을 사용합니다. 바가 누락되면 점을 건너뜁니다. |
| `OutputColor::Rising` | 값이 이전 바의 원시 출력보다 크면 `theme.up`, 그렇지 않으면 `theme.down`을 사용합니다(누락 또는 비유한 값은 음의 무한대로 간주). |

### 매개변수

`IndicatorParamSpec`은 숫자 매개변수 하나를 설명합니다. 필드 테이블은 매개변수 대화상자와 검증에서 공유됩니다:

| 필드 | 타입 | 의미 |
|---|---|---|
| `label` | `&'static str` | 매개변수 대화상자의 필드 레이블. 공백만으로 이루어지면 안 됩니다. |
| `default` | `f64` | 새 인스턴스와 정의 프로토타입 등록에 사용되는 값입니다. |
| `min` | `f64` | 경계를 포함한 하한. |
| `max` | `f64` | 경계를 포함한 상한. |
| `integer` | `bool` | 값과 메타데이터가 정수여야 하는지 여부. |

`IndicatorParamSpec::new(label, default, min, max, integer)`, `IndicatorParamSpec::integer(label, default, min, max)`, `IndicatorParamSpec::decimal(label, default, min, max)`로 명세를 만듭니다.

- 등록 시 메타데이터를 검증합니다: 레이블이 비어 있지 않고, 모든 경계와 기본값이 유한하며, `min <= max`이고, 기본값이 경계를 포함한 범위 안에 있으며, 정수 매개변수는 정수 메타데이터를 가져야 합니다.
- 인스턴스를 생성하거나 업데이트할 때 모든 값을 검증합니다: 유한해야 하고, 필요하면 정수여야 하며, 경계를 포함한 범위 안에 있어야 합니다.

### 식별자, 레지스트리 및 오류

| 타입 | 역할 |
|---|---|
| `CustomIndicatorKey` | 인스턴스 키 `{ definition: IndicatorDefId, params: IndicatorParams }`. `CustomIndicatorKey::new(def_id, params)`로 만듭니다. |
| `IndicatorSpec` | 인스턴스 식별자: `Builtin(IndicatorKey)` 또는 `Custom(CustomIndicatorKey)`. |
| `IndicatorDefId` | 검증된 정의 ID. `is_valid()`가 ASCII 식별자 규칙을 확인합니다. |
| `IndicatorRegistry` | 뷰별 정의 테이블로 `new`, `len`, `is_empty`, `definition`, `register`, `build`를 제공합니다. 내장 항목은 나열되지 않습니다. |
| `IndicatorDefinitionError` | 등록 실패: 잘못된 메타데이터(`Invalid`) 또는 정의 ID 중복(`Duplicate`). 등록에 실패하면 아무것도 저장되지 않습니다. |
| `IndicatorBuildError` | 인스턴스 생성 또는 재구성 실패: 알 수 없는 정의(`UnknownDefinition`) 또는 잘못된 매개변수(`Invalid`). |

## 정의 구현

[`crates/klinegp-gpui/examples/custom_indicator.rs`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs)의 컴파일 가능한 예제는 롤링 고가/저가 채널을 만듭니다. 그 형태는 모든 사용자 정의 지표의 권장 템플릿입니다:

- 정의 구조체 `HighLowChannelDef`는 ID `example.high-low-channel`과 표시 이름 `CHANNEL`을 반환합니다.
- 정수 매개변수 `Window` 하나를 선언하며 기본값은 `20`, 경계를 포함한 범위는 `2..=240`입니다.
- 저장소 예제는 현지화된 레이블 `"窗口"`을 사용합니다. 아래 코드 블록은 언어 간에 코드를 동일하게 유지하기 위해 `"Window"`를 사용합니다. 레이블은 컴파일 타임 `&'static str`이며 그대로 표시됩니다.
- 계산 `HighLowChannel`은 세 출력을 선언합니다: `UPPER`(`Line`, `Palette(0)`), `LOWER`(`Line`, `Palette(1)`), `MID`(`Circle`, `Palette(2)`).
- `warmup()`은 `period - 1`을 반환하므로 처음 `period - 1`개 바는 창이 채워지는 동안 누락값을 보고합니다.
- 상태는 창 길이로 제한된 `(high, low)` 쌍의 `VecDeque`를 유지하며 창이 가득 차면 `UPPER`, `LOWER`와 그 중간값을 기록합니다.
- `snapshot()`은 고정 크기 상태(창과 그 길이)를 복제하고 `recompute_all`은 기본 구현을 그대로 둡니다.

```rust
use std::collections::VecDeque;

use klinegp_core::{
    Bar, Indicator, IndicatorBuildError, IndicatorDefinition, IndicatorParamSpec,
    IndicatorParams, IndicatorState, OutputColor, OutputDraw, OutputId,
    OutputSpec,
};

const DEF_ID: &str = "example.high-low-channel";
const PARAMS: [IndicatorParamSpec; 1] =
    [IndicatorParamSpec::integer("Window", 20.0, 2.0, 240.0)];

struct HighLowChannel {
    period: usize,
    outputs: Vec<OutputSpec>,
}

impl HighLowChannel {
    fn new(period: usize) -> Self {
        let outputs = vec![
            OutputSpec {
                id: OutputId(0),
                name: "UPPER".into(),
                draw: OutputDraw::Line,
                color: OutputColor::Palette(0),
            },
            OutputSpec {
                id: OutputId(1),
                name: "LOWER".into(),
                draw: OutputDraw::Line,
                color: OutputColor::Palette(1),
            },
            OutputSpec {
                id: OutputId(2),
                name: "MID".into(),
                draw: OutputDraw::Circle,
                color: OutputColor::Palette(2),
            },
        ];
        Self { period, outputs }
    }
}

struct HighLowState {
    period: usize,
    window: VecDeque<(f64, f64)>,
}

impl Indicator for HighLowChannel {
    fn outputs(&self) -> &[OutputSpec] {
        &self.outputs
    }

    fn warmup(&self) -> usize {
        self.period - 1
    }

    fn create_state(&self) -> Box<dyn IndicatorState> {
        Box::new(HighLowState {
            period: self.period,
            window: VecDeque::with_capacity(self.period),
        })
    }
}

impl IndicatorState for HighLowState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        self.window.push_back((bar.high, bar.low));
        if self.window.len() > self.period {
            self.window.pop_front();
        }
        if self.window.len() < self.period {
            out.fill(f64::NAN);
            return;
        }
        let upper = self
            .window
            .iter()
            .map(|(high, _)| *high)
            .fold(f64::NEG_INFINITY, f64::max);
        let lower = self
            .window
            .iter()
            .map(|(_, low)| *low)
            .fold(f64::INFINITY, f64::min);
        out[0] = upper;
        out[1] = lower;
        out[2] = (upper + lower) / 2.0;
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(Self {
            period: self.period,
            window: self.window.clone(),
        })
    }
}

struct HighLowChannelDef;

impl IndicatorDefinition for HighLowChannelDef {
    fn id(&self) -> &str {
        DEF_ID
    }

    fn name(&self) -> &str {
        "CHANNEL"
    }

    fn parameters(&self) -> &'static [IndicatorParamSpec] {
        &PARAMS
    }

    fn build(&self, params: &IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError> {
        let period = match params.as_slice() {
            [period] => *period,
            _ => return Err(IndicatorBuildError::invalid("expected one period")),
        };
        if !period.is_finite() || period.fract() != 0.0 || !(2.0..=240.0).contains(&period) {
            return Err(IndicatorBuildError::invalid(
                "period must be an integer between 2 and 240",
            ));
        }
        Ok(Box::new(HighLowChannel::new(period as usize)))
    }
}
```

## 등록, 생성 및 업데이트

| 뷰 메서드 | 동작 |
|---|---|
| `register_indicator(Arc<dyn IndicatorDefinition>)` | 이 뷰의 레지스트리에 정의를 등록합니다. 중복 ID, 잘못된 메타데이터, 거부된 기본 매개변수, 기본 빌드 실패는 `IndicatorDefinitionError`를 반환하고 아무것도 기록하지 않습니다. 등록은 나중에 생성을 가능하게 할 뿐 기존 지표, 레이아웃, 씬을 건드리지 않습니다. |
| `create_registered_indicator(pane, key, cx)` | 패널의 주축에 인스턴스를 생성하고 `Result<IndicatorId, IndicatorBuildError>`를 반환합니다. 알 수 없는 정의, 잘못된 매개변수, 알 수 없는 패널, 소진된 ID는 부분 인스턴스를 남기지 않고 오류를 반환합니다. |
| `create_registered_indicator_on_axis(pane, key, y_axis_id: Option<YAxisId>, cx)` | 위와 같지만 특정 Y축에 바인딩합니다(`Some` ID는 해당 축에 바인딩하고, `None` 또는 알 수 없는 축 ID는 내장 지표 생성과 동일하게 주축으로 정규화됩니다). |
| `create_registered_indicator_pane(key, insert: PaneInsert, cx)` | 새 지표 패널과 등록된 인스턴스를 원자적으로 생성하고 `Result<(PaneId, IndicatorId), IndicatorBuildError>`를 반환합니다. 알 수 없는 정의나 잘못된 매개변수는 원래의 `IndicatorBuildError`(`UnknownDefinition` 또는 `Invalid`)를 유지하고, 알 수 없는 `PaneInsert::After` 대상이나 패널/지표 id 소진은 `Invalid`를 반환합니다. 실패 시 부분 패널이나 인스턴스를 남기지 않으며, 성공 시 지표는 현재 시리즈와 즉시 동기화됩니다. |
| `set_registered_indicator_params(id, key, cx)` | 기존 사용자 정의 인스턴스의 매개변수를 교체하고 `Result<bool, IndicatorBuildError>`를 반환합니다. 같은 정의만 허용하며 동일한 매개변수는 `Ok(false)`를 반환합니다. |
| `indicator_registry()` | 뷰의 `IndicatorRegistry`에 대한 참조를 반환해 호스트가 `len`, `is_empty`, 등록된 정의를 확인할 수 있게 합니다. |

- 성공하면 `set_registered_indicator_params`는 현재 시리즈에서 런타임을 다시 빌드하고 증분 상태를 초기화하며 패널, 축 바인딩, 출력 표시 여부를 보존하고 해당 인스턴스의 매개변수 대화상자를 닫고 다시 그리기를 요청합니다. 잘못된 매개변수, 다른 정의 ID, 알 수 없는 지표는 오류를 반환하고 이전 인스턴스를 그대로 둡니다.
- 등록된 인스턴스는 내장 범례, 출력 토글, 매개변수 대화상자 진입점, Y축 바인딩을 재사용합니다. 대화상자 확인 시 편집된 값은 레지스트리로 전달되어 `IndicatorParamSpec` 메타데이터(유한성, 정수 제약, 범위)에 대해 검증됩니다. 실패하면 대화상자가 열린 채로 오류를 표시하고 이전 인스턴스는 변경되지 않습니다.
- 레지스트리는 현재 뷰에만 영향을 줍니다. 다른 뷰는 자체 정의와 인스턴스를 유지합니다.

```rust
use std::sync::Arc;

use klinegp_core::{CustomIndicatorKey, PaneId};

let indicator_id = chart.update(cx, |view, cx| {
    // The registry belongs to this view; registering the same id twice is an error.
    view.register_indicator(Arc::new(HighLowChannelDef))
        .expect("valid custom indicator definition");

    let id = view
        .create_registered_indicator(
            PaneId(0),
            CustomIndicatorKey::new("example.high-low-channel", [20.0]),
            cx,
        )
        .expect("registered definition and valid parameters");

    // Update the parameters outside the dialog; only the same definition is accepted.
    let changed = view
        .set_registered_indicator_params(
            id,
            CustomIndicatorKey::new("example.high-low-channel", [40.0]),
            cx,
        )
        .expect("same definition with valid parameters");
    assert!(changed);

    assert_eq!(view.indicator_registry().len(), 1);
    id
});
```

## 제한

- 숫자 매개변수만 지원하며 문자열, 불리언, 열거형 매개변수 타입은 없습니다.
- 출력은 `OutputDraw::Line`, `OutputDraw::Histogram`, `OutputDraw::Circle`과 기존 `OutputColor` 의미로 제한됩니다. 사용자 정의 그리기 기본 요소는 지원되지 않습니다.
- 지표는 현재 차트 시리즈만 읽습니다. 종목이나 주기를 넘나드는 계산은 불가능하며 선택적 거래대금 사이드카가 유일한 추가 입력입니다.
- 사용자 정의 지표는 컴파일 타임 Rust만 지원합니다: 스크립팅 언어, DSL, Python, 동적 라이브러리, 핫 리로드, 사용자 정의 그래픽 기본 요소, 서드파티 직렬화 프로토콜은 없습니다.
- 레지스트리는 `KLineChartView`별로 격리됩니다. 공유 전역 레지스트리는 없고 뷰끼리 동기화되지 않습니다.
- 사용자 정의 지표는 저장되지 않습니다. 지표 레이아웃, 매개변수, 표시 여부는 메모리에 남으며 저장은 호스트의 책임입니다.

## 관련 링크

- [지표](indicators.md) — 27개 내장 지표, 범례, 출력 토글, 매개변수 대화상자.
- [View API 빠른 참조](api-view.md) — 지표 관리와 Y축 바인딩의 그룹별 메서드 표.
- [시작하기](getting-started.md) — 크레이트를 설치하고 `custom_indicator` 예제를 실행합니다.
