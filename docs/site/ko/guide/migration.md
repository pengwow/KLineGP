---
title: 버전과 호환성
description: 버전 정책, 0.2.0의 ChartEvent 및 Layer 파괴적 변경, 새 이벤트 마커 API, 업그레이드 단계를 설명합니다.
---

# 버전과 호환성

KLineGP는 시맨틱 버저닝을 따릅니다. 현재 릴리스는 `0.2.0`(2026-12-25)이며 첫 공개 릴리스는 `0.1.0`(2026-12-22)이었습니다. 버전이 아직 1.0 미만이므로 마이너 릴리스에 파괴적 API 변경이 포함될 수 있습니다. 이 페이지에서는 `0.2.0`에서 바뀐 내용, 어떤 변경이 소스 수준에서 파괴적인지, 호스트를 업그레이드하는 방법을 설명합니다.

## 버전 정책

- 릴리스는 `SemVer`를 따릅니다. `1.0.0` 이전에는 마이너 릴리스에 파괴적 API 변경이 포함될 수 있으며 패치 릴리스는 수정용으로 예약됩니다.
- 현재 버전은 `0.2.0`(2026-12-25 릴리스), 첫 공개 버전은 `0.1.0`(2026-12-22 릴리스)입니다.
- 버전 기록과 릴리스별 노트는 저장소 [CHANGELOG.md](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md)에 있습니다.
- 릴리스된 버전의 API 시그니처는 [docs.rs/klinegp](https://docs.rs/klinegp)와 [docs.rs/klinegp-core](https://docs.rs/klinegp-core)에 게시되어 있습니다.

## 미출시 0.3 호환성

다음 마이너 릴리스(0.3, 미출시)에는 다음과 같은 소스 수준 변경이 포함됩니다. 현재 공개된 버전은 여전히 `0.2.0`입니다.

- `ChartEvent`, `Layer`, `HotkeyAction`, `OutputDraw`, `Period`가 이제 `#[non_exhaustive]`입니다. 다운스트림 코드의 완전한 match에는 와일드카드(`_`) 갈래를 추가해야 합니다.
- `Period`에 `Second1`, `Second5`, `Second15`, `Second30`, `Year1`, `Custom(PeriodSpec)`이 추가되고, 새 공개 타입 `PeriodSpec { unit: PeriodUnit, span: u32 }`와 `PeriodUnit { Second, Minute, Hour, Day, Week, Month, Year }`이 도입됩니다. `"Min1"` 같은 기존 주기 JSON 값은 계속 읽을 수 있으며 사용자 정의 주기는 외부 태그 형식 `{"Custom":{"unit":"Minute","span":2}}`를 사용합니다.`Custom(PeriodSpec)`이 데이터를 가지므로 `Period`는 더 이상 필드 없는 열거형이 아닙니다. `period as u8` 같은 정수 캐스트는 더 이상 컴파일되지 않습니다. 아래 `tag` 매핑과 같은 명시적 `match`, `label()`, 또는 serde로 바꾸세요.
- `DisplayOptions`의 `price_precision`과 `group_thousands` 사이에 `volume_precision: Option<u8>`이 추가됩니다. 완전한 구조체 리터럴은 필드를 추가하거나 `..Default::default()`를 사용해야 합니다.완전한 구조 분해 패턴도 마찬가지로 필드를 추가하거나 `..`를 사용해야 합니다.
- `SymbolMeta`는 core 크레이트와 파사드에서 내보내지며, 뷰에는 `set_symbol_meta(meta, cx)`와 `symbol_meta()`가 추가됩니다. `set_symbol_meta`는 두 정밀도 필드를 `0..=12`로 클램프하며, 정규화된 값이 같으면 장면 캐시 무효화, `ui_revision` 증가, 알림 없이 `false`를 반환합니다. 값이 바뀌면 캐시를 무효화하고 `ui_revision`을 증가시키며 알림을 보냅니다. `set_data`와 성공한 `switch_symbol`은 메타데이터를 지우고, `switch_period`는 유지하며, 로더가 없어 실패한 심볼 전환은 변경하지 않습니다. `SymbolMeta::display_name`은 접근성 요약에만 영향을 줍니다. `DisplayOptions::with_symbol_meta`가 유일한 병합 진입점이며 심볼 정밀도가 우선하고 전역 옵션이 폴백입니다.
- `ChartConfig` 끝에 두 개의 `bool` 필드 `zoom_enabled`와 `scroll_enabled`가 추가되며 둘 다 기본값은 `true`입니다. 완전한 구조체 리터럴은 두 필드를 추가하거나 `..Default::default()`(`ChartConfig::single_pane()` 같은 다른 기반값 포함)를 사용해야 합니다. 완전한 구조 분해 패턴도 마찬가지로 필드를 추가하거나 `..`를 사용해야 합니다. 둘 다 런타임에 뷰 getter/setter로 다시 그리지 않고 전환할 수 있습니다. `PaneInsert`와 새 패널, 오버레이, 뷰포트 메서드는 추가 API이며 `overlay_store` JSON 버전은 변하지 않습니다.
- `ChartEvent`(이미 `#[non_exhaustive]`)는 `RealtimeStatusChanged` 뒤에 네 가지 배리언트를 추가합니다: `PanesChanged { panes: Vec<Pane>, maximized: Option<PaneId> }`, `ViewportAction { pane: PaneId, kind: ViewportActionKind, viewport: Viewport }`, `CandleBarClicked { pane: PaneId, data_index: usize, bar: Bar }`, `PaneDividerDragged { divider_index: usize, left: PaneId, right: PaneId }`, 그리고 새 공개 타입 `ViewportActionKind { Zoom, Scroll }`입니다. 와일드카드 갈래가 있는 기존 match는 계속 컴파일되며, 기존 7가지 이벤트와 `RealtimeStatusChanged`의 의미와 상대 순서는 그대로입니다. `set_pane_height_ratio`는 이제 성공 시 `PanesChanged`를 발생시킵니다. 프로그램 방식 `zoom_at_*`와 `scroll_*`(`scroll_to_real_time` 포함)는 이제 뷰포트가 실제로 바뀔 때 `VisibleRangeChanged` 뒤에 `ViewportAction`을 발생시킵니다. `set_viewport`는 여전히 `VisibleRangeChanged`만 발생시킵니다. Cargo, 버전, `overlay_store` 변경은 없습니다.

마이그레이션 예:

```rust
match event {
    ChartEvent::VisibleRangeChanged { .. } => {}
    _ => {}
}

let display = DisplayOptions {
    volume_precision: None,
    ..Default::default()
};
let effective = display.with_symbol_meta(Some(&SymbolMeta {
    price_precision: Some(4),
    ..Default::default()
}));
let period = Period::Custom(PeriodSpec {
    unit: PeriodUnit::Minute,
    span: 2,
});
let label = period.label();
let tag = match period {
    Period::Min1 => 0,
    Period::Day1 => 6,
    _ => 255,
};
let config = ChartConfig {
    zoom_enabled: false,
    scroll_enabled: false,
    ..ChartConfig::single_pane()
};
```

## 0.2.0의 파괴적 변경

`0.2.0` 릴리스는 읽기 전용 이벤트 마커 레이어를 추가하며, 이를 완전히 일치시키는 하류 코드에 두 가지 소스 수준 파괴적 변경을 가져옵니다:

- `ChartEvent`에 새 배리언트 `MarkersChanged`와 `MarkerInteractionChanged`가 추가되었습니다. `ChartEvent`에 대한 하류의 완전한 `match`는 두 배리언트에 대한 분기 또는 와일드카드 암을 추가해야 합니다.
- `Layer`에 새 `Marker` 배리언트가 추가되었습니다. `Layer`에 대한 하류의 완전한 `match`는 `Layer::Marker` 분기를 추가해야 합니다. 마커 버블은 `Layer::Marker`에 그려지고 리더 선은 `Layer::Overlay`, 세부 카드는 `Layer::Tooltip`에 남습니다.
- 이벤트 디스패치 순서는 재정렬이 아니라 확장되었습니다: 원래 다섯 이벤트 종류는 상대 순서를 유지하고 두 마커 이벤트는 `OverlayToolChanged` 뒤에 추가되어 먼저 `MarkersChanged`, 다음 `MarkerInteractionChanged`가 옵니다. 이벤트 스냅샷은 마커 리비전과 마커 인터랙션 ID만 저장합니다.

## 0.2.0에 추가된 사항

- `klinegp-core`와 `klinegp` 파사드 양쪽에서 내보내는 읽기 전용 마커 타입과 도우미: `ChartMarker`, `MarkerId`, `MarkerAnchor`(`Bar`와 `Point`), `MarkerSide`(`Above`와 `Below`), `MarkerStyle`(테마 팔레트 인덱스 0..8), `MarkerDetail`, `MarkerError`, 그리고 `validate_markers`와 버블, 카드, 프레임 레이아웃 및 히트 테스트 도우미.
- 새 뷰 마커 API:

| 뷰 메서드 | 동작 |
|---|---|
| `markers` | 현재 마커를 호스트 순서로 반환합니다. 호스트가 목록을 제출하기 전에는 비어 있습니다. |
| `replace_markers` | 전체 마커 목록을 트랜잭션 방식으로 검증하고 교체합니다. 동일한 목록은 no-op입니다. |
| `clear_markers` | 마커와 호버 및 고정 세부 상태를 지웁니다. |
| `hovered_marker` | 현재 호버 요약을 표시하는 마커 ID(있는 경우). |
| `active_marker` | 세부 카드가 고정된 마커 ID(있는 경우). |
| `dismiss_marker_detail` | 마커 목록을 변경하지 않고 고정된 세부 카드만 닫습니다. |

- `preview-web` 단일 차트 워크벤치는 "Example markers · not strategy signals" / "示例标记，非策略信号"로 레이블이 붙은 합성 호스트 소유 예제 마커를 표시합니다. 매트릭스 뷰와 데스크톱 미리보기는 변경되지 않습니다.
- `0.2.0`은 좁은 뷰포트 가격축 공개 항목도 추가합니다. `COMPACT_PRICE_AXIS_BREAKPOINT`, `COMPACT_PRICE_AXIS_WIDTH`, `PriceAxisStyle`, `_with_style` 접미사가 있는 씬 빌더 도우미 등입니다. 전체 목록은 CHANGELOG와 docs.rs에 있습니다.

## 업그레이드 단계

1. 의존성 버전을 업데이트합니다. `klinegp = "0.2.0"`을 사용하고 `gpui = "=0.3.0"`을 고정하세요. 계산 커널만 필요한 호스트는 `klinegp-core = "0.2.0"`에만 의존해도 됩니다.
2. `ChartEvent`의 완전한 매치에 두 마커 배리언트(또는 와일드카드 암)를 추가해 수정하고, `Layer`의 완전한 매치가 있으면 `Layer::Marker` 분기를 추가합니다.
3. 이벤트 마커를 사용하지 않으면 다른 변경은 필요 없습니다. 새 이벤트나 씬 기본 요소는 전달되지 않으며 기존 `SimpleAnnotation` / `SimpleTag`, 그리기 도구, 스타일 편집기, 그룹 도구 모음, `overlay_store` v1 JSON, `TooltipFormatter` 동작은 변하지 않습니다.
4. 마커를 도입하려면 [이벤트 마커](markers.md)와 [이벤트](events.md)를 읽고 `replace_markers`로 데이터를 제출하세요. 마커는 읽기 전용 표시 데이터이며 `overlay_store`에 기록되지 않는다는 점을 기억하세요.
5. 추가 사항의 전체 목록은 CHANGELOG와 docs.rs를 확인하세요. `overlay_store` v1 JSON에는 마이그레이션이 필요 없습니다.

`ChartEvent`의 완전한 매치 수정은 다음과 같습니다:

```rust
match event {
    ChartEvent::MarkersChanged { .. } => {}
    ChartEvent::MarkerInteractionChanged { .. } => {}
    _ => {}
}
```

## 호환성과 플랫폼

- 툴체인: Rust 1.100.0(edition 2024). GPUI는 `gpui = "=0.3.0"`으로 고정됩니다.
- 릴리스 환경 검증: macOS arm64만 해당. 다른 플랫폼은 검증되지 않았습니다.
- 라이선스: Apache-2.0.
- 영속화: `overlay_store` v1 JSON은 변경되지 않으며 마이그레이션이 필요 없습니다.

## 0.1.0 이전

이전 공개 API가 없었으므로 `0.1.0` 이전 버전에 대한 마이그레이션 약속은 없습니다.

## 관련 링크

- [시작하기](getting-started.md) — `0.2.0`을 설치하고 고정된 툴체인을 맞춥니다.
- [기능](capabilities.md) — 전체 기능 표면과 알려진 경계.
- [이벤트 마커](markers.md) — 마커 데이터 모델, 검증, 인터랙션, 제한.
- [이벤트](events.md) — `ChartEvent` 페이로드, 디스패치 순서, 구독.
