---
title: 지표
description: 27개 내장 지표의 기본 매개변수와 출력, 범례 전환, 매개변수 대화상자, Y축 바인딩을 설명합니다.
---

# 지표

KLineGP는 27개 내장 지표와 사용자 정의 지표를 위한 컴파일 타임 Rust 확장 경로를 제공합니다. 모든 지표는 특정 `PaneId`에 바인딩된 인스턴스로, 현재 차트 시리즈를 읽고 그 패널 안에 출력을 그리며 자체 범례 항목, 출력 표시 여부 플래그, 매개변수 대화상자를 가집니다. 이 페이지에서는 기본값과 출력이 포함된 내장 카탈로그를 보여준 뒤 인스턴스의 생성, 관리, 매개변수 설정, Y축 바인딩을 다룹니다.

## 위치

- `ChartConfig::default()`는 4패널 분석 레이아웃을 사용하고 다섯 개 지표 인스턴스를 바인딩합니다: 메인 가격 패널(`PaneId(0)`)에 MA(20)과 MA(60), 거래량 패널에 VOL, MACD 패널에 MACD(12, 26, 9), RSI 패널에 RSI(6, 12, 24).
- `ChartConfig::single_pane()`은 패널 하나, 지표 없이 시작합니다.
- 지표는 현재 차트 시리즈에서만 계산됩니다. 다른 심볼이나 주기에 걸쳐 계산하지 않습니다. 시리즈를 전환하면 모든 인스턴스가 새 데이터로 다시 작성됩니다.
- 지표 인스턴스는 차트 뷰별입니다. 내장 세트는 고정이며, 사용자 정의 지표는 `KLineChartView`별로 Rust에서 등록하고 같은 뷰 API로 생성합니다.

## 핵심 개념

| 타입 | 역할 |
|---|---|
| `IndicatorKind` | 27개 내장 종류의 열거. `IndicatorKind::ALL`은 표 순서로 모두 나열하고, `default_params()`는 기본 매개변수 배열을 반환하며, `name()`은 짧은 표시 이름(`MA`, `BOLL`, `MACD`, ...)을 반환하고, `param_count()`와 `param_labels_for(locale)`는 매개변수를 설명합니다. |
| `IndicatorParams` | 순서가 있는 `f64` 매개변수 배열. |
| `IndicatorKey` | `{ kind: IndicatorKind, params: IndicatorParams }`. `IndicatorKey::new(kind, params)`(검증 없음), `IndicatorKey::default_for(kind)`, 또는 `IndicatorKey::ma(20)`, `IndicatorKey::macd(12, 26, 9)`, `IndicatorKey::rsi(&[6, 12, 24])` 같은 단축 생성자로 만듭니다. `validate()`는 개수, 유한성, 정수 제약, 범위, 관계를 검사하고, `display_name()`은 `MACD(12,26,9)` 같은 레이블을 포맷합니다. |
| `IndicatorId` | 뷰/`IndicatorSet`이 할당하는 `u32` 식별자(`pub struct IndicatorId(pub u32)`). |
| `IndicatorBinding` | 초기 바인딩 항목: `{ id, pane, key, y_axis_id }`. 뷰 생성 시 소비됩니다. |
| `IndicatorSpec` | 인스턴스 정체성: `Builtin(IndicatorKey)` 또는 `Custom(CustomIndicatorKey)`. |
| `IndicatorSet` | 뷰가 보관하는 세트: 항목, 출력 표시 여부, 매개변수 키. `view.indicators()`로 읽습니다(`len`, `entries`, `entry(id)`, `spec(id)`, `builtin_key(id)`, `is_visible(id, output)`). |
| `Indicator` | 계산 정의: `outputs()`(`OutputSpec` 목록), `warmup()`, `create_state()`, 기본 `recompute_all()`. |
| `IndicatorState` | 증분 상태 기계: `step(&Bar, &mut [f64])`, 선택적 `step_with_turnover`, 상수 크기 `snapshot()`. |
| `OutputSpec` | 출력 하나: `id: OutputId`, `name`, `draw: OutputDraw`, `color: OutputColor`. |

`create_indicator(&IndicatorKey) -> Option<Box<dyn Indicator>>`는 유효한 키로 독립형 내장 지표를 만듭니다(잘못된 키는 `None`을 반환). 뷰 API도 내부에서 같은 검증을 사용하므로 잘못된 키가 인스턴스를 생성하거나 대체하는 일은 없습니다.

## 내장 지표

이 표는 `IndicatorKind::ALL` 순서로 27개 종류를 모두 나열합니다. 기본 매개변수는 `IndicatorKind::default_params()` 순서로, 해당 위치의 `param_labels_for` 레이블과 함께 표시합니다. 출력은 출력 인덱스 순서입니다.

| Kind | 이름 | 기본 매개변수 | 출력(기본 요소) |
|---|---|---|---|
| `Ma` | MA | `[20]`(주기) | `MA`(선) |
| `Ema` | EMA | `[20]`(주기) | `EMA`(선) |
| `Vol` | VOL | `[]` | `VOL`(히스토그램, Volume 색상) |
| `Macd` | MACD | `[12, 26, 9]`(빠른, 느린, 신호) | `DIF`(선), `DEA`(선), `MACD`(히스토그램, Sign 색상) |
| `Boll` | BOLL | `[20, 2]`(주기, 배수) | `MID`, `UPPER`, `LOWER`(선) |
| `Kdj` | KDJ | `[9, 3, 3]`(주기, K 평활, D 평활) | `K`, `D`, `J`(선) |
| `Rsi` | RSI | `[6, 12, 24]`(주기 1, 주기 2, 주기 3) | `RSI6`, `RSI12`, `RSI24`(선, 이름은 매개변수에 따라 달라짐) |
| `Sma` | SMA | `[12, 2]`(주기, 가중치) | `SMA`(선) |
| `Bbi` | BBI | `[3, 6, 12, 24]`(주기 1, 주기 2, 주기 3, 주기 4) | `BBI`(선) |
| `Bias` | BIAS | `[6, 12, 24]`(주기 1, 주기 2, 주기 3) | `BIAS6`, `BIAS12`, `BIAS24`(선, 이름은 매개변수에 따라 달라짐) |
| `Brar` | BRAR | `[26]`(주기) | `BR`, `AR`(선) |
| `Cci` | CCI | `[20]`(주기) | `CCI`(선) |
| `Dmi` | DMI | `[14, 6]`(주기, ADX 주기) | `PDI`, `MDI`, `ADX`, `ADXR`(선) |
| `Cr` | CR | `[26, 10, 20, 40, 60]`(주기, MA1 주기, MA2 주기, MA3 주기, MA4 주기) | `CR`, `MA1`, `MA2`, `MA3`, `MA4`(선) |
| `Psy` | PSY | `[12, 6]`(주기, MA 주기) | `PSY`, `MAPSY`(선) |
| `Dma` | DMA | `[10, 50, 10]`(주기 1, 주기 2, MA 주기) | `DMA`, `AMA`(선) |
| `Trix` | TRIX | `[12, 9]`(주기, MA 주기) | `TRIX`, `MATRIX`(선) |
| `Obv` | OBV | `[30]`(MA 주기) | `OBV`, `MAOBV`(선) |
| `Vr` | VR | `[26, 6]`(주기, MA 주기) | `VR`, `MAVR`(선) |
| `Wr` | WR | `[6, 10, 14]`(주기 1, 주기 2, 주기 3) | `WR1`, `WR2`, `WR3`(선) |
| `Mtm` | MTM | `[12, 6]`(주기, MA 주기) | `MTM`, `MAMTM`(선) |
| `Sar` | SAR | `[2, 2, 20]`(시작 계수, 가속 단계, 최대 계수) | `SAR`(원, Midpoint 색상) |
| `Ao` | AO | `[5, 34]`(단기 주기, 장기 주기) | `AO`(히스토그램, Rising 색상) |
| `Roc` | ROC | `[12, 6]`(주기, MA 주기) | `ROC`, `MAROC`(선) |
| `Pvt` | PVT | `[]` | `PVT`(선) |
| `Emv` | EMV | `[14, 9]`(주기, MA 주기) | `EMV`, `MAEMV`(선) |
| `Avp` | AVP | `[]` | `AVP`(선) |

`IndicatorKey::validate`가 강제하는 매개변수 규칙:

- `Ma`, `Ema`: 주기는 `1..=1000`의 정수입니다. `Vol`: 매개변수 없음. `Pvt`, `Avp`: 매개변수 없음.
- `Macd`: 세 매개변수 모두 `1..=1000`의 정수이고 `fast < slow`입니다.
- `Boll`: 주기는 `2..=1000`의 정수, 배수는 `0.1..=10.0`의 유한 소수입니다.
- `Kdj`, `Rsi`: 정수 세 개로 각각 `1..=1000`입니다.
- `Sma`: 주기와 가중치는 `1..=1000`의 정수이며 가중치는 주기를 초과할 수 없습니다.
- `Ao`: 단기와 장기 주기는 `1..=1000`의 정수이며 단기는 장기보다 작아야 합니다.
- `Sar`: `0.01..=100.0`의 유한 소수 세 개이며 시작 계수는 최대 계수를 초과할 수 없습니다.
- 나머지 주기형 매개변수(`Bbi`, `Bias`, `Brar`, `Cci`, `Dmi`, `Cr`, `Psy`, `Dma`, `Trix`, `Obv`, `Vr`, `Wr`, `Mtm`, `Roc`, `Emv`)는 `1..=1000`의 정수입니다.

출력 그리기 기본 요소는 `OutputDraw::Line`(꺾은선), `OutputDraw::Histogram`(0 기준선에서 시작하는 막대), `OutputDraw::Circle`(바 위치에 유한 값마다 점 하나)입니다. 색상은 표시 레이어가 현재 테마에 대해 해석합니다:

- `OutputColor::Palette(i)`는 `theme.series_palette[i % 8]`을 사용합니다.
- `OutputColor::Volume`은 바의 종가가 시가 이상이면 `theme.volume_up`, 그렇지 않으면 `theme.volume_down`을 사용합니다.
- `OutputColor::Sign`은 값이 `>= 0`이면 `theme.up`, 그렇지 않으면 `theme.down`을 사용합니다.
- `OutputColor::Midpoint`는 값이 바의 `(high + low) / 2`보다 작으면 `theme.up`, 그렇지 않으면 `theme.down`을 사용합니다. 바가 없으면 점을 건너뜁니다.
- `OutputColor::Rising`은 값이 이전 바의 원시 출력보다 크면 `theme.up`, 그렇지 않으면 `theme.down`을 사용합니다(이전 값이 없거나 유한하지 않으면 음의 무한대로 간주). 따라서 첫 바는 상승으로 색칠됩니다.

## 뷰에서 인스턴스 추가 및 관리

| 메서드 | 동작 |
|---|---|
| `create_indicator(pane, key, cx) -> Option<IndicatorId>` | 패널의 주 축에 인스턴스를 생성합니다. 잘못된 키나 알 수 없는 패널에서는 상태를 변경하지 않고 실패합니다(`None` 반환). |
| `create_indicator_on_axis(pane, key, y_axis_id: Option<YAxisId>, cx) -> Option<IndicatorId>` | 같지만 특정 Y축에 바인딩합니다. 알 수 없는 축 id는 주 축으로 정규화됩니다. |
| `remove_indicator(id, cx) -> bool` | 인스턴스와 범례/자동 범위 바인딩을 제거합니다. 메인 패널이 아닌 패널에 남은 지표가 없으면 해당 패널도 제거됩니다(메인 패널은 항상 유지). |
| `create_indicator_pane(key, insert: PaneInsert, cx) -> Option<(PaneId, IndicatorId)>` | `create_indicator`처럼 내장 키를 검증한 뒤 새 지표 패널과 그 인스턴스를 원자적으로 생성합니다. `PaneInsert::After(pane)`는 기존 패널 뒤에 삽입하고(알 수 없는 대상이면 실패), `PaneInsert::End`는 레이아웃 끝에 추가합니다. 새 패널은 기본 높이 비율 0.16과 오른쪽 선형 축 하나를 가지며, 지표는 즉시 현재 시리즈와 동기화되어 새 패널에 속합니다. 실패 시 아무것도 바뀌지 않습니다. |
| `remove_pane(pane, cx) -> bool` | 메인이 아닌 패널을 그 지표와 함께 제거합니다. 메인 패널 또는 알 수 없는 id는 `false`. 나머지 패널 id는 다시 번호가 매겨지지 않으며, `remove_indicator`의 자동 제거 규칙(비메인 패널에 지표가 남지 않으면 해당 패널도 제거)은 유지됩니다. |
| `indicators() -> &IndicatorSet` | 현재 항목, 매개변수 키, 출력, 출력별 표시 여부를 읽습니다. |
| `toggle_indicator_output(id, output_index, cx) -> bool` | 출력 하나의 표시 여부를 반전합니다. 범례에서 해당 출력을 클릭하는 것과 같습니다. |

```rust
let id = view
    .create_indicator(
        PaneId(1),
        IndicatorKey::default_for(IndicatorKind::Macd),
        cx,
    )
    .expect("valid key and existing pane");

// Toggle the visibility of output index 1 (DEA), then change the parameters.
view.toggle_indicator_output(id, 1, cx);
view.set_indicator_key(id, IndicatorKey::macd(8, 21, 5), cx);

// Removing the last indicator of a non-main pane also removes that pane.
view.remove_indicator(id, cx);
```

새 인스턴스는 현재 시리즈에 즉시 동기화되고 모든 출력은 처음부터 표시됩니다. `create_indicator` / `create_indicator_on_axis`는 선택, 활성 그리기 도구, 뷰포트를 변경하지 않습니다.

## 범례, 출력 및 매개변수

- **범례:** 각 패널은 지표의 짧은 이름(`MA(20)`, `MACD(12,26,9)`, `VOL`, ...)을 출력과 함께 표시합니다. 출력 항목을 클릭하면 해당 출력이 전환되며 `toggle_indicator_output` 호출과 동일합니다. 숨겨진 출력은 그리기와 패널 축 자동 스케일링에서 건너뜁니다. 십자 커서를 차트 위에 두면 표시된 각 출력에 커서가 있는 바의 값이 추가됩니다(예: `MA(20): 1203.45`, `DIF: 0.153`). 값은 바를 따라 갱신되며 포인터가 차트를 벗어나면 레이블만 표시됩니다. 워밍업 중이거나 값이 없거나 범위를 벗어난 바에서는 값을 표시하지 않습니다.
- **매개변수 대화상자:** `open_param_dialog(id, cx)`는 내장 또는 등록된 사용자 정의 인스턴스의 대화상자를 엽니다(알 수 없는 id나 `Vol`처럼 매개변수가 없는 지표는 `false` 반환). `confirm_param_dialog(cx)`는 편집한 값을 검증하고 적용합니다(잘못된 값은 대화상자를 열린 채로 두고 오류를 표시). `cancel_param_dialog(cx)`는 변경 없이 닫습니다. `param_dialog()`는 현재 대화상자 상태 또는 `None`을 반환합니다.
- **대화상자 밖 매개변수 업데이트:** `set_indicator_key(id, key, cx)`는 대화상자 밖에서 매개변수 키를 교체합니다. 새 키를 검증하고, 런타임을 다시 작성하고, 현재 시리즈에 동기화하며, 기존 출력 표시 여부를 유지하고(새 출력은 기본적으로 표시), 해당 인스턴스의 대화상자가 열려 있으면 닫습니다. 잘못된 키나 알 수 없는 id는 `false`를 반환하고 이전 인스턴스를 건드리지 않습니다.

## Y축 바인딩

`set_indicator_axis(id, y_axis_id: Option<YAxisId>, cx)`는 인스턴스를 해당 패널의 Y축에 바인딩합니다. `None`은 패널의 주 축(처음 구성된 축, 기본값은 오른쪽 선형)을 뜻하며 알 수 없는 축 id는 `None`으로 정규화됩니다. 이 바인딩은 씬 캐시를 무효화하고 다시 그리기를 요청할 뿐 지표 데이터를 다시 계산하지 않습니다. 다중 축 레이아웃과 사용자 정의 축 구성은 [View API 빠른 참조](api-view.md)의 축 API에서 다룹니다.

## 사용자 정의 지표

사용자 정의 지표는 호스트 크레이트에 컴파일되는 일반 Rust 코드이며 뷰별로 등록됩니다. 스크립트, 동적 라이브러리, 핫 리로드는 관여하지 않습니다.

- `IndicatorDefinition`은 안정적인 `id()`(128바이트까지의 비어 있지 않은 ASCII. `.`, `_`, `-`, `:` 허용), 표시용 `name()`, `parameters() -> &'static [IndicatorParamSpec]`, `build(&IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError>`를 제공합니다.
- `IndicatorParamSpec::integer(label, default, min, max)`와 `IndicatorParamSpec::decimal(label, default, min, max)`는 숫자 매개변수를 설명합니다(경계 포함 범위, 유한 메타데이터, 범위 안의 기본값).
- `Indicator`는 `outputs()`(`OutputSpec`의 `draw`는 `OutputDraw::Line` / `Step` / `Histogram` / `Circle` / `Band`와 `OutputColor` 의미), `warmup()`, `create_state()`(`IndicatorState`는 `next(&IndicatorInput)` 증분 갱신과 선택적 `compute_batch` 병렬 지원)를 제공합니다.
- `IndicatorRegistry`는 `KLineChartView`에 등록된 정의를 보관합니다. `register_indicator(Arc<dyn IndicatorDefinition>)`는 메타데이터를 검증하고, 기본 매개변수로 프로토타입을 만들고, 출력을 검증한 뒤 저장합니다. 중복이나 잘못된 정의는 거부됩니다.
- 등록 후 `create_registered_indicator(pane, CustomIndicatorKey::new(id, params), cx)` 또는 `create_registered_indicator_on_axis(pane, key, y_axis_id, cx)`로 인스턴스를 만듭니다. 둘 다 `Result<IndicatorId, IndicatorBuildError>`를 반환하며 실패 시 부분 인스턴스를 남기지 않습니다. 등록된 인스턴스는 내장과 똑같이 범례 출력 전환, 매개변수 대화상자, Y축 바인딩을 재사용합니다. `set_registered_indicator_params(id, key, cx)`는 기존 사용자 정의 인스턴스의 매개변수를 업데이트합니다(같은 정의만. 다른 정의, 잘못된 매개변수, 알 수 없는 id는 오류를 반환하고 이전 인스턴스를 유지).
- `indicator_registry()`는 현재 뷰의 레지스트리를 반환합니다. 등록은 해당 뷰에만 영향을 주며 기존 지표, 레이아웃, 씬을 변경하지 않습니다.
- View별 `IndicatorRegistry` 외에 `IndicatorCatalogBuilder`로 만든 읽기 전용 `IndicatorCatalog`를 `view.set_indicator_catalog(Some(Arc<IndicatorCatalog>))`로 View 간 공유할 수 있습니다(로컬 레지스트리 우선). `Step`은 계단선을, `Band { other }`는 두 경계 사이 띠 채우기를 추가하고, `set_indicator_output_style`은 출력별 색상/선 두께를 재정의하며, `view.indicator_snapshots()`는 직렬화 가능한 명세·축 바인딩·가시성·스타일을 캡처합니다(현재 캡처만 가능하고 복원 API는 없음). 자세한 내용은 [사용자 지정 지표](custom-indicators.md)를 참조하세요.

```rust
let id = chart.update(cx, |view, cx| {
    view.register_indicator(Arc::new(HighLowChannelDef))
        .expect("valid custom definition");
    view.create_registered_indicator(
        PaneId(0),
        CustomIndicatorKey::new("example.high-low-channel", [20.0]),
        cx,
    )
    .expect("registered key")
});
```

완전한 컴파일 가능한 예시(정의, 상태, 등록, 창 설정)는 [`crates/klinegp-gpui/examples/custom_indicator.rs`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs)에 있습니다.

## 제한

- 숫자 매개변수만 있으며 문자열, 불리언, 열거형 매개변수는 없습니다.
- 출력 그리기는 `OutputSpec` 프리미티브(Line, Step, Histogram, Circle, Band)를 쓰며 `Band`는 두 `Line`/`Step` 경계 사이를 채웁니다. 임의의 그리기 콜백은 없습니다.
- 지표는 현재 차트 시리즈만 읽습니다. 심볼이나 주기를 넘나드는 계산은 없고 선택적 거래대금 사이드카 외의 데이터 소스도 없습니다.
- 사용자 정의 지표는 컴파일 타임 Rust뿐입니다. 스크립트, DSL, Python, 동적 라이브러리, 핫 리로드, 사용자 정의 기본 요소, 서드파티 직렬화 프로토콜은 없습니다.
- 내장 세트는 27개 종류로 고정됩니다. 사용자 정의 종류는 `CustomIndicatorKey`로 다루며 `IndicatorKind`에 추가되지 않습니다.
- 지표와 출력의 가시성 상태는 메모리에 있습니다. `view.indicator_snapshots()`로 호스트가 저장할 수 있게 캡처할 수 있으며(현재 버전은 캡처만 가능하고 작업 공간 영속화는 이후 버전), 복원은 호스트 책임입니다.

## 관련 링크

- [시작하기](getting-started.md) — 크레이트를 설치하고 첫 창을 엽니다.
- [기능](capabilities.md) — 전체 공개 인터페이스와 알려진 경계.
- [드로잉과 오버레이](overlays.md) — 패널과 스타일 모델을 공유하는 그리기 레이어.
- [View API 빠른 참조](api-view.md) — 지표 관리와 Y축의 그룹별 메서드 표.
