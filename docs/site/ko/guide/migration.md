---
title: 버전과 호환성
description: 버전 정책과 호스트 업그레이드 가이드. 0.9.0, 0.8.0, 0.7.0, 0.4.0, 0.3.0 및 0.2.0 변경 사항, 호환성 참고 사항, 마이그레이션 단계를 설명합니다.
---

# 버전과 호환성

KLineGP는 시맨틱 버저닝을 따릅니다. 현재 릴리스는 `0.9.0`이며 첫 공개 릴리스는 `0.1.0`(2026-12-22)이었습니다. 버전이 아직 1.0 미만이므로 마이너 릴리스에 파괴적 API 변경이 포함될 수 있습니다. 이 페이지에서는 버전 정책과 최근 마이너 릴리스에서 도입된 소스 수준 변경을 설명합니다.

현재 릴리스의 설치 pin은 [시작하기](getting-started.md)에 있으며 워크스페이스 Cargo 매니페스트와 일치합니다. 아래 각 절은 영구적인 릴리스 노트로 유지되어 호스트가 이전 마이너 릴리스나 더 오래된 버전에서 업그레이드할 수 있게 합니다.

## 버전 정책

- 릴리스는 `SemVer`를 따릅니다. `1.0.0` 이전에는 마이너 릴리스에 파괴적 API 변경이 포함될 수 있으며 패치 릴리스는 수정용으로 예약됩니다.
- 현재 버전은 `0.9.0`이며 첫 공개 버전은 `0.1.0`(2026-12-22 릴리스)입니다.
- `0.2.0`(2026-12-25 릴리스)은 읽기 전용 이벤트 마커 레이어를 추가했습니다. 더 이전 버전에서 업그레이드하는 호스트를 위해 해당 변경 내용을 아래에 보관합니다.
- 버전 기록과 릴리스별 노트는 저장소 [CHANGELOG.md](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md)에 있습니다.
- 릴리스된 버전의 API 시그니처는 [docs.rs/klinegp](https://docs.rs/klinegp)와 [docs.rs/klinegp-core](https://docs.rs/klinegp-core)에 게시되어 있습니다.
- 크레이트 버전은 `overlay_store` JSON 형식 버전과 독립적으로 SemVer를 따릅니다. 형식 버전이 바뀌지 않으면 저장된 오버레이는 마이그레이션이 필요 없습니다.
- GPUI는 정확히 고정됩니다. KLineGP를 업그레이드할 때는 서로 다른 GPUI 릴리스를 섞지 말고 시작하기 문서의 대응 GPUI pin을 사용하세요.

아래 각 릴리스 절은 변경을 도입한 버전별로 분류한 영구적인 기록입니다. 새 버전이 출시되어도 이미 공개된 업그레이드 노트는 다시 쓰지 않습니다.

업그레이드할 때 하나 이상의 마이너 릴리스를 건너뛰면 의존성, enum, 구조체 마이그레이션 단계를 놓치지 않도록 사이의 모든 절을 순서대로 읽으세요.

## 0.10.0에 추가된 사항

0.10.0은 거래 틱을 여러 주기의 OHLCV 바로 집계하는 선택적 `klinegp-agg` 크레이트를 추가합니다. 기존 크레이트와 함께 게시되는 독립 크레이트이며 기존 크레이트는 공개 API와 동작을 유지하므로 `0.9.0`에서 업그레이드해도 소스 변경이 필요 없습니다. 틱을 집계하려면 `klinegp-agg = "0.9.0"`을 추가하고 [틱 집계](aggregation.md)를 읽으세요. 현재 릴리스의 설치 pin은 [시작하기](getting-started.md)에 있습니다. 워크스페이스 버전은 수동 편집이 아니라 릴리스 흐름을 통해 `0.9.0`에서 `0.10.0`으로 이동합니다.

## 0.9.0의 호환성 변경과 추가

0.9.0은 시장 시간 릴리스입니다. 시간대는 `DisplayOptions`에서 차트 수준 `ChartTimeZone`으로 이동해 타임스탬프별로 해석되며 선택적으로 IANA/DST를 지원합니다. 1.0 이전 마이너 릴리스로서 소스 수준 및 wire 형식 변경이 있으므로 `0.8.0`에서 업그레이드하려면 다음 갱신이 필요합니다:

1. **`DisplayOptions`에 더 이상 시간대가 없습니다:** `timezone: TimeZoneOffset` 필드와 `format_tooltip_time(ts_ms)` 메서드가 제거되었습니다. `DisplayOptions`는 `Copy`로 유지되고 `show_timezone_suffix`는 남습니다. 완전한 구조체 리터럴을 갱신하고 대신 차트 시간대를 설정하세요(`ChartConfig.time_zone`, `view.set_time_zone`, `TuiApp::set_time_zone` 또는 `ChartSceneInput.time_zone`). 툴팁 시간은 `ChartTimeZone::format_tooltip_time(ts_ms, options.show_timezone_suffix)`로 포맷하세요.
2. **새 시간대 계약:** `ChartTimeZone`(`Fixed(TimeZoneOffset)` 또는 `Resolver(Arc<dyn TimeZoneResolver>)`; `Clone`이지만 `Copy` 아님; 기본 `Fixed(UTC)`; `fixed`, `resolver`, `offset_at`, `label_at`, `format_tooltip_time`, `fixed_offset`, `identifier`; feature 게이트 `iana`)과 `TimeZoneResolver`(`offset_at`, 기본 `label_at`, 기본 `identifier`)가 `klinegp-core`와 `klinegp` 파사드에서 내보내집니다. `TimeZoneOffset`, `format_time_label_in_zone`, `format_tooltip_time_in_zone`, `time_ticks`는 시그니처와 고정 오프셋 출력을 유지합니다. 축 눈금, 십자선 버블, 툴팁 시간, 접미사, `TimeLabelContext.timezone`는 모두 타임스탬프별로 해석됩니다. `TimeLabelContext.timezone`은 이제 해당 눈금에서 해석된 오프셋을 뜻합니다.
3. **`time_ticks_with_options` 제거:** `time_ticks_with_zone(series, viewport, plot, min_spacing_px, &options, &time_zone)`을 사용하세요. `options` 매개변수는 호출부 호환성을 위해 남습니다. 시간대는 `ChartTimeZone`에서만 가져옵니다.
4. **씬 입력과 빌더:** `ChartSceneInput`에 필수 빌림 필드 `time_zone: &ChartTimeZone`이 추가됩니다. `build_pane_crosshair_with_options_and_tooltip_formatter_and_style`와 `build_crosshair_with_options_and_tooltip_formatter`는 `options` 바로 뒤에 `time_zone: &ChartTimeZone` 매개변수를 추가합니다. 단순 변형들은 시그니처를 유지하고 고정 UTC로 포맷합니다. 외부 구조체 리터럴과 호출자를 갱신하세요.
5. **GPUI와 TUI 호스트 API:** `ChartConfig`에 `time_zone: ChartTimeZone`(기본 `Fixed(UTC)`, `ChartConfig`는 `Clone` 유지)이 추가됩니다. `KLineChartView::time_zone()`과 `set_time_zone(zone, cx) -> bool`; 값이 바뀌면 씬 캐시를 무효화하고 `ui_revision`을 증가시키며 통지하고, 같은 값이면 `false`를 반환합니다(고정 오프셋은 값 비교, 리졸버는 `Arc::ptr_eq`). `set_display_options`는 더 이상 시간대를 건드리지 않습니다. `TuiApp::time_zone()` / `set_time_zone(zone) -> bool`도 대칭이며 다음 프레임에서 씬을 다시 빌드합니다. 두 렌더러 모두 대화형 시간대 선택기를 추가하지 않습니다.
6. **선택적 `iana-timezone` feature:** `klinegp-core`, `klinegp-gpui`, `klinegp-tui`, `klinegp`에서 기본 꺼짐입니다. `IanaTimeZone`, `IanaTimeZoneError`, `ChartTimeZone::iana(&str) -> Result<_, IanaTimeZoneError>`를 추가하고 다른 크레이트로 feature를 전달하며, 내장 tzdb를 가진 `jiff 0.2.46`이 지원합니다. 기본 빌드의 의존성 집합은 그대로입니다. `klinegp`는 워크스페이스 IANA 읽기/쓰기를 위해 core와 gpui에 feature를 전달합니다.
7. **워크스페이스 형식 v2:** `WORKSPACE_FORMAT_VERSION`은 `2`입니다. `WorkspaceEnvelope`에 `time_zone: WorkspaceTimeZone`이 추가되고 `display`에서 `timezone_minutes`가 제거됩니다(`show_timezone_suffix` 유지). `capture_workspace(&view)`는 이제 `Result<WorkspaceEnvelope, WorkspaceError>`를 반환합니다. 사용자 정의 리졸버는 `WorkspaceError::UnsupportedTimeZone`을 반환합니다. v2 wire는 `"time_zone":{"kind":"fixed","offset_minutes":480}` 또는 `{"kind":"iana","identifier":"Asia/Shanghai"}`를 사용합니다. v1 문서는 계속 읽을 수 있으며(`display.timezone_minutes`는 고정 시간대로 매핑, `show_timezone_suffix` 유지), 다시 쓸 때는 v2가 됩니다. IANA 워크스페이스를 읽거나 적용하려면 `iana-timezone` feature가 필요합니다. 빈/알 수 없는 식별자, 잘못된 오프셋, 알 수 없는 kind는 명시적으로 실패하고 `apply_workspace` 실패 시 뷰를 변경하지 않습니다. `WorkspaceError`에 `UnsupportedTimeZone { reason }`이 추가됩니다. 잘못된 오프셋은 `InvalidDisplay`를 사용하며 필드는 `timezone_minutes`(v1) 또는 `time_zone.offset_minutes`(v2)입니다.
8. **변경 없음:** `ChartEvent`는 16개 변형 그대로, `overlay_store`와 `marker_store` 형식 불변, `TimeZoneOffset`과 고정 오프셋 포맷 출력 불변, 시간대 UI나 CLI 플래그도 추가되지 않습니다. `Bar.ts`는 UTC 밀리초 그대로이며 시간대는 표시 텍스트와 `TimeLabelContext.timezone`만 바꿉니다.

마이그레이션 예:

```rust
use klinegp_core::{ChartTimeZone, DisplayOptions, TimeZoneOffset, time_ticks_with_zone};

// 0.8: the fixed offset lived in DisplayOptions.
let old_display = DisplayOptions {
    timezone: TimeZoneOffset::new(480).unwrap_or(TimeZoneOffset::UTC),
    show_timezone_suffix: true,
    ..DisplayOptions::default()
};
let old_tooltip = old_display.format_tooltip_time(bar.ts);

// 0.9: the zone is chart-level; DisplayOptions stays Copy without a zone.
let zone = ChartTimeZone::fixed(TimeZoneOffset::new(480).unwrap_or(TimeZoneOffset::UTC));
let display = DisplayOptions {
    show_timezone_suffix: true,
    ..DisplayOptions::default()
};
let ticks = time_ticks_with_zone(&series, &viewport, plot, 80.0, &display, &zone);
let tooltip = zone.format_tooltip_time(bar.ts, display.show_timezone_suffix);

// GPUI: set ChartConfig.time_zone at construction or call view.set_time_zone(zone, cx).
// TUI: app.set_time_zone(zone); workspace: capture_workspace(&view)? now returns a Result.
```

## 0.8.0의 호환성 변경과 추가

0.8.0은 다중 패널 이벤트 마커 및 차트 연결 릴리스입니다. 1.0 이전 마이너 릴리스이므로 소스 수준 변경이 있으며 `0.7.1`에서 업그레이드하려면 다음 업데이트가 필요합니다:

1. **`ChartMarker`에 패널 필드 추가:** `ChartMarker`는 이제 `id` 뒤에 `pub pane: PaneId`를 가집니다. `ChartMarker::new`는 `PaneId(0)`(메인 가격 패널)으로 설정하며 `with_pane(pane)`으로 변경합니다. 전체 구조체 리터럴에 `pane: PaneId(0)`을 추가하거나(또는 `ChartMarker::new(...).with_pane(...)`으로 생성) 완전한 구조 분해에 필드를 포함하거나 `..`를 사용하세요. `pane`은 `MarkerError`로 검증되지 않으며 레이아웃은 유효 레이아웃에 없는 패널을 건너뜁니다.
2. **`MarkerStyle` 필드 변경:** `{ color: OverlayColor, shape: MarkerShape }`가 `{ color_index: u8 }`을 대체합니다. `MarkerStyle::default()`는 `OverlayColor::Palette(0)`에 `MarkerShape::Bubble`을 더한 것이므로 기존 `MarkerStyle { color_index: n }`은 `MarkerStyle { color: OverlayColor::Palette(n), shape: MarkerShape::Bubble }`이 됩니다(팔레트 0과 Bubble을 의도한 곳에서는 `MarkerStyle::default()`). 범위를 벗어난 팔레트 인덱스는 여전히 `MarkerError::InvalidColorIndex { color_index }`를 반환하고 `OverlayColor::Custom(Color)`도 이제 허용됩니다. `MarkerShape::{Bubble, Dot, Flag}`는 snake_case `bubble`/`dot`/`flag`로 직렬화됩니다.
3. **레이아웃 구조체 변경:** `MarkerBubbleLayout`은 `color_index`를 `color: OverlayColor`로 대체하고 `pane: PaneId`와 `shape: MarkerShape`를 추가합니다. `MarkerCardLayout.color_index`는 `color: OverlayColor`가 되고, `MarkerFrameLayout`은 `stats: MarkerLayoutStats`(`klinegp-core`와 `klinegp`에서 내보내는 새 공개 타입)를 추가합니다. 외부 구조체 리터럴과 구조 분해(레이아웃 목 포함)를 업데이트하세요. 새 다중 패널 진입점 `layout_marker_frame_panes(series, viewport, solved, axis_scales, markers, hovered, active)`; `layout_marker_frame`/`layout_marker_bubbles`는 `PaneId(0)`용 단일 패널 래퍼로 남아 있고, `layout_marker_card`는 시그니처를 유지합니다.
4. **`HotkeyAction`에 마커 동작 추가:** `PreviousMarker`와 `NextMarker`가 새 변형입니다. 열거형은 `#[non_exhaustive]`이므로 외부 match에는 새 암이나 와일드카드 암이 필요합니다. 기본 수정자 없는 `[`/`]` 바인딩은 `HotkeyBindings::default_bindings()`와 `default_action_for`의 일부이며 다른 기본값처럼 `builtin_enabled`로 제어됩니다. 명시적 `with_binding`이 이를 덮어씁니다. 탐색은 기존 `MarkerInteractionChanged`만 발생시키며 대상이 없으면 키를 소비하지 않습니다.
5. **새 `marker_store` 파사드:** `klinegp::marker_store`(함수와 타입은 크레이트 루트에서 재내보내기됨)가 `MARKER_FORMAT_VERSION = 1`, `MarkerEnvelope`, `MarkerEnvelopeError`, `serialize_markers`, `deserialize_markers`를 추가합니다. 형식 v1은 새로 생겼으며 읽을 이전 버전이 없습니다. `overlay_store` v1/v2와 `workspace_store` v1은 변경되지 않았고 마커는 작업 영역 스냅샷에 추가되지 않습니다.
6. **새 `ChartLinkGroup` GPUI API:** `ChartLinkGroup`(`klinegp-gpui`에 정의되고 `klinegp`에서 재내보내기됨), `KLineChartView::link_group()`, `set_link_group(Option<ChartLinkGroup>, cx) -> bool`. 뷰별 선택 사항이며 호스트가 생성하고 복제된 핸들로 보관하며 약한 멤버만 저장하고 메인 패널 시간 창과 십자선만 동기화합니다. TUI는 지원하지 않습니다.
7. **이벤트와 형식 안정성:** `ChartEvent`는 16개 변형을 유지하며 마커 탐색이나 연결을 위한 변형이 추가되지 않습니다. `MarkersChanged`는 새 `ChartMarker` 필드를 담고 `ChartConfig`는 변경되지 않았으며 새 런타임 의존성은 추가되지 않습니다.

마이그레이션 예: `let style = MarkerStyle { color: OverlayColor::Palette(3), shape: MarkerShape::Bubble };`가 `let style = MarkerStyle { color_index: 3 };`을 대체합니다. 마커 리터럴은 `ChartMarker { id, pane: PaneId(0), anchor, label, style, detail }`이 되거나 바람직하게는 `ChartMarker::new(id, anchor, label)?.with_pane(PaneId(0)).with_style(style)`이 됩니다. `view.replace_markers(markers, cx)`는 변경되지 않습니다. `bubble.color_index` 접근은 `bubble.color`가 되며 `bubble.shape` / `bubble.pane`을 새로 조회할 수 있습니다.

## 0.7.0의 호환성 변경과 추가

0.7.0은 창작 워크스페이스 릴리스입니다. `0.6.0`에서 업그레이드하면 다음과 같은 소스 수준 변경과 추가가 도입됩니다:

1. **`ChartEvent` 페이로드와 변형:** `SelectionChanged`는 이제 `{ selected_overlay: Option<OverlayId>, selected_overlays: Vec<OverlayId> }`(전체 그리기 순서 선택)를 담습니다. 세 변형이 추가되었습니다: `HistoryChanged { can_undo, can_redo, undo_depth, redo_depth }`, `OverlayTextEditRequested { overlay, current_text }`, `OverlayTextEditClosed { overlay, committed }`(총 16개 변형). `SelectionChanged`의 완전한 구조 분해를 업데이트하고 `#[non_exhaustive]` 열거형에 `_` 폴백 암을 유지하세요.
2. **`ChartSceneInput` 필드:** 대여 참조 `selected_overlays: &[OverlayId]`와 `marquee: Option<Rect>`를 추가합니다. 외부 구조체 리터럴을 업데이트하세요.
3. **`ChartConfig` 필드:** `history_capacity: usize`를 추가합니다(기본값 `DEFAULT_HISTORY_CAPACITY = 100`; `0`은 기록 비활성화). 전체 구조체 리터럴을 업데이트하거나 `..Default::default()` / `..ChartConfig::single_pane()`을 사용하세요.
4. **`HotkeyAction`과 기본값:** `CopySelectedOverlays`, `CutSelectedOverlays`, `PasteOverlays`, `DuplicateSelectedOverlays`, `SelectAllOverlays`, `DeleteSelectedOverlays`를 추가합니다. 외부의 완전한 match에는 새 암이 필요합니다. 기본 Delete/Backspace는 이제 레거시 `DeleteSelectedOverlay`(기본 선택만)가 아니라 `DeleteSelectedOverlays`(선택된 모든 잠금 해제 Overlay, 하나의 기록 항목)를 트리거합니다. 레거시 변형은 호스트 바인딩에서 계속 사용할 수 있지만 기본 바인딩은 없습니다. 플랫폼 기본 수정자+C/X/V/D/A 편집 기본값은 암시적 레이어로 해석되며(`bindings()`에 반환되지 않음), 명시적 `with_binding`과 사용자 지정 바인딩 뒤, 내장 탐색 앞에 적용됩니다. `default_action_for`가 이를 조회하고 `HotkeyBindings::with_builtin_enabled(false)`가 이를 비활성화합니다(`set_hotkeys` 또는 `ChartConfig.hotkeys`를 통해 바인딩을 적용).
5. **워크스페이스 영속화:** 새 `klinegp::workspace_store`(`WORKSPACE_FORMAT_VERSION = 1`, 중첩 Overlay 문서 v2)가 `WorkspaceEnvelope`, `WorkspaceOverlays`, `WorkspacePane`, `WorkspaceIndicator`, `RestoreOptions`, `RestoreStrategy::{Strict, SkipUnknown}`, `RestoreReport`, `SkippedIndicator`, `WorkspaceError`, `capture_workspace`, `serialize_workspace`, `deserialize_workspace`, `apply_workspace`를 추가합니다. Overlay, 지표, 패널/Y축, 차트 스타일, 표시 옵션, 테마 재정의를 캡처하며 데이터, 뷰포트, 선택, 로케일, 단축키, 창 구조는 영속화하지 않습니다. `overlay_store`는 형식 버전 2로 유지되므로 기존 Overlay JSON에 마이그레이션이 필요 없습니다.
6. **Overlay 클립보드와 복제:** `OverlayClipboard`(`OVERLAY_CLIPBOARD_FORMAT_VERSION = 1`), `OverlayClipboardError`, `PasteOffset::{Auto, None, Data}`, `ClipboardEnvelopeError`가 있는 파사드 `serialize_overlay_clipboard` / `deserialize_overlay_clipboard`, View 메서드 `copy_selected_overlays`, `cut_selected_overlays`, `paste_overlays`, `duplicate_selected_overlays`를 추가합니다.
7. **텍스트 편집(호스트 모달 폴백):** 0.7.0 IME 스파이크는 실제 CJK IME 검증을 완료하지 못해 IME 게이트가 실패했고, 캔버스 내 인라인 편집기나 ASCII 전용 편집기는 제공되지 않습니다. `validate_overlay_text`, `editing_overlay_text`, `begin_overlay_text_edit`, `commit_overlay_text_edit`, `cancel_overlay_text_edit`, 그리고 `OverlayTextEditRequested`/`OverlayTextEditClosed` 이벤트를 추가합니다. 호스트는 자체 모달 입력 컨트롤(IME 포함)로 텍스트를 편집하고 commit/cancel을 호출합니다. 텍스트 규칙은 그대로입니다(비어 있지 않고, 단일 줄, 제어 문자 없음, 최대 160 유니코드 스칼라 값).
8. **추가 선택 및 기록 API:** `selected_overlays`, `select_overlays`, `toggle_overlay_selection`, `clear_overlay_selection`, `select_all_overlays`, `set_selected_overlays_locked`, `set_selected_overlays_visible`, `apply_overlay_style_patch_to_selected`, `delete_selected_overlays`, `history_depth`, `can_undo`, `can_redo`, `undo`, `redo`, `clear_edit_history`, `begin_edit_transaction`, `commit_edit_transaction`, `cancel_edit_transaction`. 플랫폼 기본 수정자 클릭은 선택을 토글하고, 빈 플롯에서 Shift+드래그는 마퀴 선택을 시작하며, 선택된 잠금 해제 객체를 드래그하면 그룹 전체가 이동합니다.

## 0.4.0의 호환성 변경과 추가

0.4.0은 2026-12-29에 릴리스되었습니다. `0.3.0`에서 `0.4.0`으로 업그레이드하면 다음 소스 및 직렬화 변경이 있습니다:

1. **`OverlayStyle` 색상 필드:** `color_index: u8`이 `color: OverlayColor`로 대체합니다(팔레트 인덱스 `0..8`은 `OverlayColor::Palette(i)`, 임의 RGBA는 `OverlayColor::Custom(color)`. 이전 `color_index: 0`은 `OverlayColor::Palette(0)`과 같음). 이전 JSON의 `color_index`도 역직렬화할 수 있고 `Palette`로 매핑됩니다.
2. **`OverlayLineStyle`:** `#[non_exhaustive]`와 `Dotted` 변형이 추가되어 크레이트 밖 `match`에 `_` 암이 필요합니다. JSON 출력이 `"Solid"`/`"Dashed"`에서 snake_case `"solid"`/`"dashed"`(및 `"dotted"`)로 바뀌고, 읽기는 별칭으로 두 표기를 모두 허용합니다.
3. **`overlay_store` 버전:** `OVERLAY_FORMAT_VERSION`과 기록되는 `"version"`이 `2`가 됩니다(스타일은 `"color"`와 snake_case `line_style`을 기록). `deserialize_overlays`는 여전히 버전 `1`과 `2`(`1..=2`)를 읽고, v1 데이터는 다음 `serialize_overlays` 저장 시 v2로 업그레이드됩니다.
4. **`OutputDraw` 변형:** 원래 `#[non_exhaustive]`이던 열거형에 `Step`과 `Band { other: OutputId }`가 추가되며 기존 `_` 폴백 암은 그대로 유지하면 됩니다.
5. **`ChartEvent::CustomHotkey`:** 원래 `#[non_exhaustive]`였던 `ChartEvent` 끝(`PaneDividerDragged` 뒤)에 추가되어 총 13개 변형이 됩니다. 외부 `_` 암을 유지하세요. [이벤트](events.md) 설명대로 `CustomHotkey`는 단독으로 디스패치되며 12개 이벤트의 상태 스냅샷 배치에 들어가지 않습니다.
6. **스타일 패널 레이아웃:** `OverlayStyleEditorLayout`에 `hex_input_rect`가 추가됩니다(전체 리터럴/구조 분해 업데이트). 고정 높이는 `132`→`166`(최소 영역 `332×148`→`332×182`)입니다. `controls`는 17→18개로 늘고 스타일 `8..11`, 선 두께 `11..14`, 채우기/레이블/재설정/닫기 `14..18`입니다. 인덱스보다 `layout.control(...)`을 권장합니다.
7. **스타일 패널 액션:** `OverlayStyleEditorAction`은 `#[non_exhaustive]`가 아니며 `SetCustomColor(Color)`가 추가됩니다. 외부의 완전한 `match`에는 새 암 또는 `_`가 필요합니다. `SetLineWidth`는 이제 프리셋 `1.5`/`3.0`/`6.0`뿐 아니라 임의의 유한한 `0.5..=8.0`을 허용합니다.

```rust
use klinegp_core::{Color, OverlayColor, OverlayLineStyle, OverlayStyle};

let style = OverlayStyle {
    color: OverlayColor::Palette(3), // or OverlayColor::Custom(Color { r: 51, g: 102, b: 204, a: 255 })
    line_style: OverlayLineStyle::Dotted,
    ..OverlayStyle::default()
};
let name = match style.line_style {
    OverlayLineStyle::Solid => "solid",
    OverlayLineStyle::Dashed => "dashed",
    OverlayLineStyle::Dotted => "dotted",
    _ => "other", // required outside crate: OverlayLineStyle is now #[non_exhaustive]
};
let _ = name;
```

`0.4.0`의 새 기능([사용자 정의 지표](custom-indicators.md), [드로잉과 오버레이](overlays.md), [상호작용](interaction.md), [축과 서식](axes-and-formatting.md) 참조):
- 사용자 지정 지표: 공유 읽기 전용 `IndicatorCatalog`, `Step`/`Band` 출력, 출력별 `IndicatorOutputStyle` 재정의, `view.indicator_snapshots()`를 통한 `IndicatorSnapshot` 캡처(캡처만 가능; 일괄 복원과 `workspace_store` 영속화는 0.5로 연기).
- 오버레이와 단축키: `OverlayColor::Custom` RGBA, `Dotted` 점선, hex 입력(`parse_hex_color`, `set_selected_overlay_hex_color`), 일괄 조회/삭제(`OverlayFilter`, `overlay_ids`, `remove_overlays`, `remove_overlays_matching`), 사용자 지정 단축키(`CustomHotkeyBinding`, `with_custom_binding`으로 `ChartEvent::CustomHotkey` 발생), `BigNumberStyle`을 쓰는 `format_big_number`.

## 0.3.0의 파괴적 변경과 추가

0.3.0은 2026-12-28에 릴리스되었으며, 0.2.0에서 업그레이드하면 다음과 같은 소스 수준 변경이 생깁니다.

- `ChartEvent`, `Layer`, `HotkeyAction`, `OutputDraw`, `Period`가 이제 `#[non_exhaustive]`입니다. 다운스트림 코드의 완전한 match에는 와일드카드(`_`) 갈래를 추가해야 합니다.
- `Period`에 `Second1`, `Second5`, `Second15`, `Second30`, `Year1`, `Custom(PeriodSpec)`이 추가되고, 새 공개 타입 `PeriodSpec { unit: PeriodUnit, span: u32 }`와 `PeriodUnit { Second, Minute, Hour, Day, Week, Month, Year }`이 도입됩니다. `"Min1"` 같은 기존 주기 JSON 값은 계속 읽을 수 있으며 사용자 정의 주기는 외부 태그 형식 `{"Custom":{"unit":"Minute","span":2}}`를 사용합니다. `Custom(PeriodSpec)`이 데이터를 가지므로 `Period`는 더 이상 필드 없는 열거형이 아닙니다. `period as u8` 같은 정수 캐스트는 더 이상 컴파일되지 않습니다. 아래 `tag` 매핑과 같은 명시적 `match`, `label()`, 또는 serde로 바꾸세요.
- `DisplayOptions`의 `price_precision`과 `group_thousands` 사이에 `volume_precision: Option<u8>`이 추가됩니다. 완전한 구조체 리터럴은 필드를 추가하거나 `..Default::default()`를 사용해야 합니다. 완전한 구조 분해 패턴도 마찬가지로 필드를 추가하거나 `..`를 사용해야 합니다.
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
- 이벤트 디스패치 순서는 재정렬이 아니라 확장되었습니다: 원래 다섯 이벤트 종류는 상대 순서를 유지하고 두 마커 이벤트는 `OverlayToolChanged` 뒤에 추가되어 먼저 `MarkersChanged`, 다음 `MarkerInteractionChanged`가 옵니다. 이벤트 스냅샷은 마커 리비전과 마커 상호작용 id만 저장합니다.

## 0.2.0에 추가된 사항

- `klinegp-core`와 `klinegp` 파사드 양쪽에서 내보내는 읽기 전용 마커 타입과 도우미: `ChartMarker`, `MarkerId`, `MarkerAnchor`(`Bar`와 `Point`), `MarkerSide`(`Above`와 `Below`), `MarkerStyle`(테마 팔레트 인덱스 0..8), `MarkerDetail`, `MarkerError`, 그리고 `validate_markers`와 버블, 카드, 프레임 레이아웃 및 히트 테스트 도우미.
- 새 뷰 마커 API:

| 뷰 메서드 | 동작 |
|---|---|
| `markers` | 현재 마커를 호스트 순서로 반환합니다. 호스트가 목록을 제출하기 전에는 비어 있습니다. |
| `replace_markers` | 전체 마커 목록을 트랜잭션 방식으로 검증하고 교체합니다. 동일한 목록은 no-op입니다. |
| `clear_markers` | 마커와 호버 및 고정 세부 상태를 지웁니다. |
| `hovered_marker` | 현재 호버 요약을 표시하는 마커 id(있는 경우). |
| `active_marker` | 세부 카드가 고정된 마커 id(있는 경우). |
| `dismiss_marker_detail` | 마커 목록을 변경하지 않고 고정된 세부 카드만 닫습니다. |

- `preview-web` 단일 차트 워크벤치는 "Example markers · not strategy signals" / "示例标记，非策略信号"로 레이블이 붙은 합성 호스트 소유 예제 마커를 표시합니다. 매트릭스 뷰와 데스크톱 미리보기는 변경되지 않습니다.
- `0.2.0`은 좁은 뷰포트 가격축 공개 항목도 추가합니다. `COMPACT_PRICE_AXIS_BREAKPOINT`, `COMPACT_PRICE_AXIS_WIDTH`, `PriceAxisStyle`, `_with_style` 접미사가 있는 씬 빌더 도우미 등입니다. 전체 목록은 CHANGELOG와 docs.rs에 있습니다.

## 업그레이드 단계

1. 의존성 버전을 업데이트합니다. `klinegp = "0.9.0"`을 사용하고 `gpui = "=0.3.0"`을 고정하세요. 계산 커널만 필요한 호스트는 `klinegp-core = "0.9.0"`에만 의존해도 됩니다.
2. 0.9.0 업그레이드에서는 `DisplayOptions` 리터럴에서 `timezone`을 제거하고 `DisplayOptions::format_tooltip_time` 호출을 `ChartTimeZone::format_tooltip_time`으로 바꾸며, `ChartSceneInput`과 두 전체 십자선 빌더에 `time_zone`을 추가하고, `time_ticks_with_options`를 `time_ticks_with_zone`으로 바꾸고, `capture_workspace`의 `Result`를 처리하며, 시간대를 `ChartConfig.time_zone` / `set_time_zone`으로 옮깁니다. 워크스페이스 v1 JSON은 계속 읽을 수 있고 v2로 다시 기록됩니다. IANA 시간대가 필요할 때만 `iana-timezone`을 활성화하세요.
3. 0.8.0 업그레이드의 경우 `ChartMarker` 구조체 리터럴에 `pane`을 추가하고, `MarkerStyle` 값을 `{ color, shape }`로 고치고(예제 코드에서 `MarkerStyle { color_index: n }`은 `MarkerStyle { color: OverlayColor::Palette(n), shape: MarkerShape::Bubble }`이 됨), `MarkerBubbleLayout`/`MarkerCardLayout`/`MarkerFrameLayout` 리터럴과 구조 분해를 업데이트하며, 완전한 `HotkeyAction` match에서 `PreviousMarker`/`NextMarker`를 처리하세요(열거형은 `#[non_exhaustive]`). `marker_store`와 `ChartLinkGroup`은 선택적으로 도입할 수 있습니다.
4. `#[non_exhaustive]`가 된 enum(`ChartEvent`, `Layer`, `HotkeyAction`, `OutputDraw`, `Period`)에 대한 하류 코드의 완전한 match에 와일드카드 암(`_`)을 추가합니다.
5. `period as u8` 같은 `Period`의 정수 캐스트를 명시적 `match`, `label()` 또는 serde로 바꿉니다. 사용자 정의 주기는 `PeriodSpec`(`unit: PeriodUnit, span`)과 외부 태그 형식 JSON `{"Custom": ...}`을 사용하며 `"Min1"` 같은 기존 값은 계속 읽을 수 있습니다.
6. 완전한 구조체 리터럴과 완전한 구조 분해를 업데이트합니다: `DisplayOptions`에는 `volume_precision`, `ChartConfig`에는 `zoom_enabled`, `scroll_enabled`, `history_capacity`, `ChartSceneInput`에는 `selected_overlays`/`marquee`를 추가하거나, 해당되는 곳에서 `..Default::default()`(또는 `ChartConfig::single_pane()` 같은 기반값)와 패턴의 `..`를 사용하세요. 0.7.0 업그레이드에서는 `SelectionChanged` 구조 분해와 완전한 `HotkeyAction`/`ChartEvent` match도 업데이트하세요. 새 `SymbolMeta`와 뷰 메서드는 선택적으로 도입할 수 있습니다.
7. Delete/Backspace의 0.7.0 동작 변경을 확인하세요: 기본 일괄 삭제가 기본 선택만 삭제하던 동작을 대체합니다. 호스트가 이전 단일 대상 동작을 원하면 `HotkeyAction::DeleteSelectedOverlay`를 명시적으로 바인딩하거나 `delete_selected_overlay`를 호출하세요. 레거시 동작에는 기본 바인딩이 없습니다.
8. `0.2.0` 이전 버전(예: `0.1.0`)에서 업그레이드하는 경우 위의 `0.2.0` 절도 함께 적용하세요: 명시적 `Layer` match에서 `Layer::Marker`를 처리하고 `ChartEvent`의 `MarkersChanged`와 `MarkerInteractionChanged`를 처리합니다(명시적 분기 또는 와일드카드 암). `replace_markers`와 읽기 전용 마커 모델은 [이벤트 마커](markers.md)를 참고하세요.
9. 새 API를 호출하지 않는 호스트는 동작을 바꿀 필요가 없습니다. `overlay_store` v1 JSON은 계속 읽을 수 있으며 다음 저장 시 v2로 업그레이드됩니다. 새 `ChartEvent` 배리언트와 패널, 오버레이, 뷰포트 API를 포함한 전체 추가 목록은 CHANGELOG와 docs.rs를 확인하세요.

0.2.0의 마커 이벤트를 명시적으로 처리하면서 추가 `ChartEvent` 배리언트도 허용하려면 다음과 같이 와일드카드 암을 유지하세요:

```rust
match event {
    ChartEvent::MarkersChanged { .. } => {}
    ChartEvent::MarkerInteractionChanged { .. } => {}
    _ => {}
}
```

## 호환성과 플랫폼

- 툴체인: Rust 1.101.0(edition 2024). GPUI는 `gpui = "=0.3.0"`으로 고정됩니다.
- 릴리스 환경 검증: 릴리스 검사와 게시는 Linux x86_64(`ubuntu-latest`)에서 실행됩니다. CI는 Linux x86_64와 Windows x86_64에서 워크스페이스 빌드와 `klinegp-core` 및 GPUI 헤드리스 테스트를 실행합니다. 실제 창 검증과 성능 예산 기준선은 계속 macOS arm64만 대상으로 합니다.
- 라이선스: Apache-2.0.
- 영속화: `overlay_store` v1 JSON은 계속 읽을 수 있으며 다음 저장 시 v2로 업그레이드됩니다. 0.4는 형식 버전 `2`를 씁니다. `workspace_store`는 형식 버전 `2`를 쓰며 v1도 계속 읽습니다(`display.timezone_minutes`는 고정 시간대로 매핑). `marker_store`는 이벤트 마커용 새 독립 v1 형식이며 작업 영역 스냅샷에 포함되지 않습니다.

## 0.1.0 이전

이전 공개 API가 없었으므로 `0.1.0` 이전 버전에 대한 마이그레이션 약속은 없습니다.

## 관련 링크

- [시작하기](getting-started.md) — 현재 릴리스를 설치하고 고정된 툴체인을 맞춥니다.
- [기능](capabilities.md) — 전체 기능 표면과 알려진 경계.
- [이벤트 마커](markers.md) — 마커 데이터 모델, 검증, 상호작용, 제한.
- [이벤트](events.md) — `ChartEvent` 페이로드, 디스패치 순서, 구독.
