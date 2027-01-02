# Versions & Compatibility

KLineGP follows Semantic Versioning. The current release is `0.9.0`; the first public release was `0.1.0` (2026-12-22). Because the version is still below 1.0, a minor release may include breaking API changes. This page explains the version policy and the source-level changes introduced by recent minor releases.

Install pins for the current release live in [Getting Started](https://pengwow.github.io/KLineGP/guide/getting-started.html) and stay aligned with the workspace Cargo manifest. The sections below are kept as permanent release notes so hosts can upgrade from the previous minor release or from older versions.

## Version policy

- Releases follow `SemVer`. Before `1.0.0`, minor releases may include breaking API changes, and patch releases are reserved for fixes.
- The current version is `0.9.0`; the first public version is `0.1.0` (released 2026-12-22).
- Release `0.2.0` (2026-12-25) added the read-only event-marker layer; its changes are documented below for hosts upgrading from earlier versions.
- Version history and per-release notes live in the repository [CHANGELOG.md](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md).
- API signatures for the released version are published on [docs.rs/klinegp](https://docs.rs/klinegp) and [docs.rs/klinegp-core](https://docs.rs/klinegp-core).
- Crate versions follow SemVer independently of the `overlay_store` JSON format version; an unchanged format version means stored overlays need no migration.
- GPUI is pinned exactly; when upgrading KLineGP, use the matching GPUI pin listed in Getting Started rather than mixing GPUI releases.

Each release section below is a permanent record grouped by the version that introduced a change. Published upgrade notes are not rewritten when newer versions ship.

When skipping one or more minor releases during an upgrade, read every intervening section in order so no dependency, enum or struct migration step is missed.

## Additions in 0.10.0

0.10.0 adds the optional `klinegp-agg` crate for trade-tick to multi-period OHLCV bar aggregation. It is an independent crate published alongside the existing ones; the existing crates keep their public APIs and behavior, so upgrading from `0.9.0` requires no source changes. To aggregate ticks, add `klinegp-agg = "0.9.0"` and read [Tick Aggregation](https://pengwow.github.io/KLineGP/guide/aggregation.html); install pins for the current release live in [Getting Started](https://pengwow.github.io/KLineGP/guide/getting-started.html). The workspace version moves from `0.9.0` to `0.10.0` through the release flow rather than hand edits.

## Breaking changes and additions in 0.9.0

0.9.0 is the market-time release: time zones move from `DisplayOptions` to a chart-level `ChartTimeZone` resolved at each timestamp, with optional IANA/DST support. As a pre-1.0 minor release it contains source-level and wire-format changes; upgrading from `0.8.0` requires these updates:

1. **`DisplayOptions` no longer carries a time zone:** the `timezone: TimeZoneOffset` field and the `format_tooltip_time(ts_ms)` method are removed. `DisplayOptions` remains `Copy`; `show_timezone_suffix` stays. Update full struct literals and set the chart time zone instead (`ChartConfig.time_zone`, `view.set_time_zone`, `TuiApp::set_time_zone` or `ChartSceneInput.time_zone`). Format tooltip times with `ChartTimeZone::format_tooltip_time(ts_ms, options.show_timezone_suffix)`.
2. **New time zone contract:** `ChartTimeZone` (`Fixed(TimeZoneOffset)` or `Resolver(Arc<dyn TimeZoneResolver>)`; `Clone` but not `Copy`; default `Fixed(UTC)`; `fixed`, `resolver`, `offset_at`, `label_at`, `format_tooltip_time`, `fixed_offset`, `identifier`; feature-gated `iana`) and `TimeZoneResolver` (`offset_at`, default `label_at`, default `identifier`) are exported from `klinegp-core` and the `klinegp` facade. `TimeZoneOffset`, `format_time_label_in_zone`, `format_tooltip_time_in_zone` and `time_ticks` keep their signatures and fixed-offset output. Axis ticks, crosshair bubbles, tooltip times, suffixes and `TimeLabelContext.timezone` all resolve per timestamp; `TimeLabelContext.timezone` now means the offset resolved at that tick.
3. **`time_ticks_with_options` is removed:** use `time_ticks_with_zone(series, viewport, plot, min_spacing_px, &options, &time_zone)`. The `options` parameter remains for call-site compatibility; the time zone comes only from `ChartTimeZone`.
4. **Scene inputs and builders:** `ChartSceneInput` gains the required borrowed field `time_zone: &ChartTimeZone`. `build_pane_crosshair_with_options_and_tooltip_formatter_and_style` and `build_crosshair_with_options_and_tooltip_formatter` gain a `time_zone: &ChartTimeZone` parameter right after `options`. The simpler variants keep their signatures and format with fixed UTC. Update external struct literals and callers.
5. **GPUI and TUI host APIs:** `ChartConfig` gains `time_zone: ChartTimeZone` (default `Fixed(UTC)`; `ChartConfig` remains `Clone`). `KLineChartView::time_zone()` and `set_time_zone(zone, cx) -> bool`; a change invalidates the scene cache, increments `ui_revision` and notifies, while equal values return `false` (fixed offsets compare by value, resolvers by `Arc::ptr_eq`). `set_display_options` no longer touches time zones. `TuiApp::time_zone()` / `set_time_zone(zone) -> bool` mirror this and rebuild the scene on the next frame. Neither renderer adds an interactive time zone selector.
6. **Optional `iana-timezone` feature:** off by default on `klinegp-core`, `klinegp-gpui`, `klinegp-tui` and `klinegp`; it adds `IanaTimeZone`, `IanaTimeZoneError`, `ChartTimeZone::iana(&str) -> Result<_, IanaTimeZoneError>` and the transitively forwarded feature on the other crates, backed by `jiff 0.2.46` with bundled tzdb. Default builds keep their dependency set. `klinegp` forwards the feature to core and gpui so workspace IANA read/write works.
7. **Workspace format v2:** `WORKSPACE_FORMAT_VERSION` is `2`; `WorkspaceEnvelope` gains `time_zone: WorkspaceTimeZone` and `display` drops `timezone_minutes` (keeping `show_timezone_suffix`). `capture_workspace(&view)` now returns `Result<WorkspaceEnvelope, WorkspaceError>`; custom resolvers return `WorkspaceError::UnsupportedTimeZone`. The v2 wire uses `"time_zone":{"kind":"fixed","offset_minutes":480}` or `{"kind":"iana","identifier":"Asia/Shanghai"}`. v1 documents still read (`display.timezone_minutes` maps to a fixed zone, `show_timezone_suffix` preserved) and are written back as v2. Reading or applying an IANA workspace needs the `iana-timezone` feature; unknown or empty identifiers, invalid offsets and unknown kinds fail explicitly, and `apply_workspace` leaves the view unchanged on failure. `WorkspaceError` adds `UnsupportedTimeZone { reason }`; invalid offsets use `InvalidDisplay` with field `timezone_minutes` (v1) or `time_zone.offset_minutes` (v2).
8. **Unchanged:** `ChartEvent` still has 16 variants, `overlay_store` and `marker_store` formats are unchanged, `TimeZoneOffset` and fixed-offset formatting output are unchanged, and no time zone UI or CLI flag is added. `Bar.ts` remains UTC milliseconds; time zones only change display text and `TimeLabelContext.timezone`.

Migration examples:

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

## Breaking changes and additions in 0.8.0

0.8.0 is the multi-pane event-marker and chart-linking release. As a pre-1.0 minor release it contains source-level changes; upgrading from `0.7.1` requires these updates:

1. **`ChartMarker` gains a pane:** `ChartMarker` now has `pub pane: PaneId` after `id`. `ChartMarker::new` sets `PaneId(0)` (the main price pane) and `with_pane(pane)` changes it. Add `pane: PaneId(0)` to full struct literals (or build with `ChartMarker::new(...).with_pane(...)`), and include the field in exhaustive destructuring or use `..`. `pane` is not validated by `MarkerError`; layout skips panes that are not in the effective layout.
2. **`MarkerStyle` changes its fields:** `{ color: OverlayColor, shape: MarkerShape }` replaces `{ color_index: u8 }`. `MarkerStyle::default()` is `OverlayColor::Palette(0)` plus `MarkerShape::Bubble`, so the old `MarkerStyle { color_index: n }` becomes `MarkerStyle { color: OverlayColor::Palette(n), shape: MarkerShape::Bubble }` (or `MarkerStyle::default()` where palette 0 and Bubble are intended). Out-of-range palette indices still return `MarkerError::InvalidColorIndex { color_index }`, and `OverlayColor::Custom(Color)` is now accepted. `MarkerShape::{Bubble, Dot, Flag}` serializes as snake_case `bubble`/`dot`/`flag`.
3. **Layout structs change:** `MarkerBubbleLayout` replaces `color_index` with `color: OverlayColor` and adds `pane: PaneId` and `shape: MarkerShape`; `MarkerCardLayout.color_index` becomes `color: OverlayColor`; `MarkerFrameLayout` adds `stats: MarkerLayoutStats` (a new public type exported from `klinegp-core` and `klinegp`). Update external struct literals and destructuring (including layout mocks). New multi-pane entry `layout_marker_frame_panes(series, viewport, solved, axis_scales, markers, hovered, active)`; `layout_marker_frame`/`layout_marker_bubbles` remain single-pane wrappers for `PaneId(0)`, and `layout_marker_card` keeps its signature.
4. **`HotkeyAction` appends marker actions:** `PreviousMarker` and `NextMarker` are new variants. The enum is `#[non_exhaustive]`, so external matches need new arms or the wildcard arm. Default unmodified `[`/`]` bindings are part of `HotkeyBindings::default_bindings()` and `default_action_for`, gated by `builtin_enabled` like the other defaults; explicit `with_binding` overrides them. Navigation emits only the existing `MarkerInteractionChanged` and does not consume the key when no target exists.
5. **New `marker_store` facade:** `klinegp::marker_store` (functions and types re-exported at the crate root) adds `MARKER_FORMAT_VERSION = 1`, `MarkerEnvelope`, `MarkerEnvelopeError`, `serialize_markers` and `deserialize_markers`. Format v1 is new and has no earlier version to read; `overlay_store` v1/v2 and `workspace_store` v1 are unchanged and markers are not added to workspace snapshots.
6. **New `ChartLinkGroup` GPUI API:** `ChartLinkGroup` (defined in `klinegp-gpui`, re-exported by `klinegp`), `KLineChartView::link_group()` and `set_link_group(Option<ChartLinkGroup>, cx) -> bool`. It is opt-in per view, host-created and held through cloned handles, stores weak members only, and syncs only the main pane time window and crosshair. The TUI does not support it.
7. **Event and format stability:** `ChartEvent` remains at 16 variants — no variant is added for marker navigation or linking. `MarkersChanged` carries the new `ChartMarker` fields; `ChartConfig` is unchanged; no new runtime dependencies are added.

Migration examples: `let style = MarkerStyle { color: OverlayColor::Palette(3), shape: MarkerShape::Bubble };` replaces `let style = MarkerStyle { color_index: 3 };`; a marker literal becomes `ChartMarker { id, pane: PaneId(0), anchor, label, style, detail }` or, preferably, `ChartMarker::new(id, anchor, label)?.with_pane(PaneId(0)).with_style(style)`; `view.replace_markers(markers, cx)` is unchanged. Accessing `bubble.color_index` becomes `bubble.color`, and `bubble.shape` / `bubble.pane` are newly available for inspection.

## Breaking changes and additions in 0.7.0

0.7.0 is the creative-workspace release. Upgrading from `0.6.0` introduces these source-level changes and additions:

1. **`ChartEvent` payload and variants:** `SelectionChanged` now carries `{ selected_overlay: Option<OverlayId>, selected_overlays: Vec<OverlayId> }` (the full draw-order selection). Three variants were appended: `HistoryChanged { can_undo, can_redo, undo_depth, redo_depth }`, `OverlayTextEditRequested { overlay, current_text }` and `OverlayTextEditClosed { overlay, committed }` (16 variants total). Update exhaustive destructuring of `SelectionChanged` and keep `_` fallback arms for the `#[non_exhaustive]` enum.
2. **`ChartSceneInput` fields:** adds borrowed `selected_overlays: &[OverlayId]` and `marquee: Option<Rect>`; update external struct literals.
3. **`ChartConfig` field:** adds `history_capacity: usize` (default `DEFAULT_HISTORY_CAPACITY = 100`; `0` disables history recording). Update full struct literals or use `..Default::default()` / `..ChartConfig::single_pane()`.
4. **`HotkeyAction` and defaults:** adds `CopySelectedOverlays`, `CutSelectedOverlays`, `PasteOverlays`, `DuplicateSelectedOverlays`, `SelectAllOverlays` and `DeleteSelectedOverlays`; external exhaustive matches need new arms. Default Delete/Backspace now trigger `DeleteSelectedOverlays` (all selected unlocked Overlays, one history entry) rather than the legacy `DeleteSelectedOverlay` (primary only). The legacy variant remains available for host bindings but has no default binding. Platform-primary+C/X/V/D/A edit defaults are resolved as an implicit layer (not returned by `bindings()`), after explicit `with_binding` and custom bindings and before built-in navigation; `default_action_for` queries them, and `HotkeyBindings::with_builtin_enabled(false)` disables them (apply the bindings through `set_hotkeys` or `ChartConfig.hotkeys`).
5. **Workspace persistence:** new `klinegp::workspace_store` (`WORKSPACE_FORMAT_VERSION = 1`, nested overlay document v2) adds `WorkspaceEnvelope`, `WorkspaceOverlays`, `WorkspacePane`, `WorkspaceIndicator`, `RestoreOptions`, `RestoreStrategy::{Strict, SkipUnknown}`, `RestoreReport`, `SkippedIndicator`, `WorkspaceError`, `capture_workspace`, `serialize_workspace`, `deserialize_workspace` and `apply_workspace`. It captures Overlays, indicators, panes/Y axes, chart style, display options and theme overrides; it does not persist data, viewport, selection, locale, hotkeys or window structure. `overlay_store` remains format version 2, so existing Overlay JSON needs no migration.
6. **Overlay clipboard and duplication:** adds `OverlayClipboard` (`OVERLAY_CLIPBOARD_FORMAT_VERSION = 1`), `OverlayClipboardError`, `PasteOffset::{Auto, None, Data}`, the facade `serialize_overlay_clipboard` / `deserialize_overlay_clipboard` with `ClipboardEnvelopeError`, and View methods `copy_selected_overlays`, `cut_selected_overlays`, `paste_overlays`, `duplicate_selected_overlays`.
7. **Text editing (host-modal fallback):** the 0.7.0 IME spike did not complete real CJK IME verification, so the IME gate failed and no in-canvas inline editor or ASCII-only editor ships. Adds `validate_overlay_text`, `editing_overlay_text`, `begin_overlay_text_edit`, `commit_overlay_text_edit`, `cancel_overlay_text_edit`, and the `OverlayTextEditRequested`/`OverlayTextEditClosed` events. Hosts edit text in their own modal input control (including IME) and call commit/cancel; text rules are unchanged (non-empty, single line, no control characters, at most 160 Unicode scalars).
8. **Additive selection and history APIs:** `selected_overlays`, `select_overlays`, `toggle_overlay_selection`, `clear_overlay_selection`, `select_all_overlays`, `set_selected_overlays_locked`, `set_selected_overlays_visible`, `apply_overlay_style_patch_to_selected`, `delete_selected_overlays`, `history_depth`, `can_undo`, `can_redo`, `undo`, `redo`, `clear_edit_history`, `begin_edit_transaction`, `commit_edit_transaction` and `cancel_edit_transaction`. Platform-primary click toggles selection; Shift+drag on empty plot starts marquee selection; dragging a selected unlocked object moves the whole group.

## Breaking changes and additions in 0.4.0

0.4.0 was released on 2026-12-29; upgrading from `0.3.0` to `0.4.0` introduces these source-level and serialization changes:

1. **`OverlayStyle` colour field:** `color_index: u8` is replaced by `color: OverlayColor` (`OverlayColor::Palette(i)` for palette indices `0..8` or `OverlayColor::Custom(color)` for arbitrary RGBA; old `color_index: 0` becomes `OverlayColor::Palette(0)`). Legacy JSON `color_index` still deserializes, mapping to `Palette`.
2. **`OverlayLineStyle`:** now `#[non_exhaustive]` and adds `Dotted`, so external `match` expressions need a `_` arm. JSON output changes from `"Solid"`/`"Dashed"` to snake_case `"solid"`/`"dashed"` (plus `"dotted"`); reading accepts both spellings via aliases.
3. **`overlay_store` version:** `OVERLAY_FORMAT_VERSION` and written `"version"` are now `2` (styles write `"color"` and snake_case `line_style`). `deserialize_overlays` still reads `1` and `2` (`1..=2`), upgrading v1 on the next `serialize_overlays` save.
4. **`OutputDraw` variants:** the already-`#[non_exhaustive]` enum gains `Step` and `Band { other: OutputId }`; existing `_` fallback arms keep working unchanged.
5. **`ChartEvent::CustomHotkey`:** appended after `PaneDividerDragged` on the already-`#[non_exhaustive]` `ChartEvent` (13 variants total); keep external `_` arms. As in [Events](https://pengwow.github.io/KLineGP/guide/events.html), `CustomHotkey` dispatches standalone, outside the 12-event state batch.
6. **Style panel layout:** `OverlayStyleEditorLayout` adds `hex_input_rect` (update full literals/destructures) and fixed height `132`→`166` (min region `332×148`→`332×182`). `controls` grows 17→18: styles `8..11`, widths `11..14`, fill/labels/reset/close `14..18`. Prefer `layout.control(...)` over indices.
7. **Style panel actions:** `OverlayStyleEditorAction` is not `#[non_exhaustive]` and adds `SetCustomColor(Color)`; external exhaustive `match` arms need a new arm or `_`. `SetLineWidth` now accepts any finite `0.5..=8.0` (not only presets `1.5`/`3.0`/`6.0`).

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

New capabilities in `0.4.0` (see [Custom Indicators](https://pengwow.github.io/KLineGP/guide/custom-indicators.html), [Overlays & Drawing](https://pengwow.github.io/KLineGP/guide/overlays.html), [Interaction](https://pengwow.github.io/KLineGP/guide/interaction.html) and [Axes & Formatting](https://pengwow.github.io/KLineGP/guide/axes-and-formatting.html)):
- Custom indicators: shared read-only `IndicatorCatalog`, `Step`/`Band` outputs, per-output `IndicatorOutputStyle` overrides, and `IndicatorSnapshot` capture via `view.indicator_snapshots()` (capture only; batch restore and `workspace_store` persistence are deferred to 0.5).
- Overlays and hotkeys: `OverlayColor::Custom` RGBA, `Dotted` lines, hex input (`parse_hex_color`, `set_selected_overlay_hex_color`), batch query/removal (`OverlayFilter`, `overlay_ids`, `remove_overlays`, `remove_overlays_matching`), custom hotkeys (`CustomHotkeyBinding`, `with_custom_binding` emitting `ChartEvent::CustomHotkey`), and `format_big_number` with `BigNumberStyle`.

## Breaking changes and additions in 0.3.0

0.3.0 was released on 2026-12-28; upgrading from 0.2.0 introduces the following source-level changes.

- `ChartEvent`, `Layer`, `HotkeyAction`, `OutputDraw` and `Period` are now `#[non_exhaustive]`. Downstream exhaustive matches must add a wildcard arm (`_`).
- `Period` adds `Second1`, `Second5`, `Second15`, `Second30`, `Year1` and `Custom(PeriodSpec)`, with the new public types `PeriodSpec { unit: PeriodUnit, span: u32 }` and `PeriodUnit { Second, Minute, Hour, Day, Week, Month, Year }`. Existing period JSON values such as `"Min1"` remain readable; custom periods use the externally tagged shape `{"Custom":{"unit":"Minute","span":2}}`. Because `Custom(PeriodSpec)` carries data, `Period` is no longer a fieldless enum: integer casts such as `period as u8` no longer compile. Replace them with an explicit `match` (for example the `tag` mapping below), `label()` or serde.
- `DisplayOptions` gains `volume_precision: Option<u8>` between `price_precision` and `group_thousands`. Any full struct literal must add the field or use `..Default::default()`. The same applies to exhaustive destructuring: add the field or use `..`.
- `SymbolMeta` is exported from the core crate and facade, and the view adds `set_symbol_meta(meta, cx)` and `symbol_meta()`. `set_symbol_meta` clamps both precision fields to `0..=12`; an equal normalized value returns `false` without invalidating the scene cache, incrementing `ui_revision` or notifying. A change invalidates the cache, increments `ui_revision` and notifies. `set_data` and a successful `switch_symbol` clear the metadata, `switch_period` preserves it, and a failed symbol switch caused by a missing loader leaves it unchanged. `SymbolMeta::display_name` affects only the accessibility summary. `DisplayOptions::with_symbol_meta` is the single merge entry point, with symbol precision taking priority and global options as fallback.
- `ChartConfig` gains two `bool` fields at the end: `zoom_enabled` and `scroll_enabled`, both defaulting to `true`. Full struct literals must add both fields or use `..Default::default()` (or another base such as `ChartConfig::single_pane()`); exhaustive destructuring patterns must add them or `..`. Both can be toggled at runtime through the view getters and setters without a repaint. `PaneInsert` and the new pane, overlay and viewport methods are additive APIs; the `overlay_store` JSON version is unchanged.
- `ChartEvent` (already `#[non_exhaustive]`) appends four variants after `RealtimeStatusChanged`: `PanesChanged { panes: Vec<Pane>, maximized: Option<PaneId> }`, `ViewportAction { pane: PaneId, kind: ViewportActionKind, viewport: Viewport }`, `CandleBarClicked { pane: PaneId, data_index: usize, bar: Bar }` and `PaneDividerDragged { divider_index: usize, left: PaneId, right: PaneId }`, with the new public type `ViewportActionKind { Zoom, Scroll }`. Existing matches with a wildcard arm keep compiling, and the existing seven event kinds plus `RealtimeStatusChanged` keep their semantics and relative order. `set_pane_height_ratio` now emits `PanesChanged` on success. Programmatic `zoom_at_*` and `scroll_*` (including `scroll_to_real_time`) now emit `ViewportAction` after `VisibleRangeChanged` when the viewport actually changes; `set_viewport` still emits only `VisibleRangeChanged`. No Cargo, version or `overlay_store` change.

Migration example:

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

## Breaking changes in 0.2.0

The `0.2.0` release adds the read-only event-marker layer, which introduces two source-level breaking changes for downstream code that matches exhaustively:

- `ChartEvent` gains two new variants, `MarkersChanged` and `MarkerInteractionChanged`. A downstream exhaustive `match` on `ChartEvent` must add branches for both variants or add a wildcard arm.
- `Layer` gains a new `Marker` variant. A downstream exhaustive `match` on `Layer` must add a `Layer::Marker` branch. Marker bubbles are drawn on `Layer::Marker`, while leader lines stay on `Layer::Overlay` and detail cards on `Layer::Tooltip`.
- Event dispatch order is extended, not reordered: the original five event kinds keep their relative order, and the two marker events are appended after `OverlayToolChanged`, first `MarkersChanged` and then `MarkerInteractionChanged`. The event snapshot stores only the marker revision and the marker interaction ids.

## Added in 0.2.0

- Read-only marker types and helpers exported from both `klinegp-core` and the `klinegp` facade: `ChartMarker`, `MarkerId`, `MarkerAnchor` (`Bar` and `Point`), `MarkerSide` (`Above` and `Below`), `MarkerStyle` (theme palette index 0..8), `MarkerDetail` and `MarkerError`, plus `validate_markers` and the bubble, card and frame layout and hit-test helpers.
- New view marker APIs:

| View method | Behaviour |
|---|---|
| `markers` | Returns the current markers in host order; empty until the host submits a list. |
| `replace_markers` | Transactionally validates and replaces the full marker list; an identical list is a no-op. |
| `clear_markers` | Clears markers plus hover and pinned-detail state. |
| `hovered_marker` | Marker id currently showing a hover summary, if any. |
| `active_marker` | Marker id whose detail card is pinned, if any. |
| `dismiss_marker_detail` | Closes only the pinned detail card without changing the marker list. |

- The `preview-web` single-chart workbench shows synthetic host-owned example markers labelled "Example markers · not strategy signals" / "示例标记，非策略信号". The matrix view and the desktop preview are unchanged.
- `0.2.0` also adds narrow-viewport price axis public items, including `COMPACT_PRICE_AXIS_BREAKPOINT`, `COMPACT_PRICE_AXIS_WIDTH`, `PriceAxisStyle` and scene builder helpers with a `_with_style` suffix. The complete list is in the CHANGELOG and on docs.rs.

## Upgrade steps

1. Update the dependency versions. Use `klinegp = "0.9.0"` and pin `gpui = "=0.3.0"`; a host that only needs the computation kernel can depend on `klinegp-core = "0.9.0"` alone.
2. For the 0.9.0 upgrade, remove `timezone` from `DisplayOptions` literals and replace `DisplayOptions::format_tooltip_time` calls with `ChartTimeZone::format_tooltip_time`, add `time_zone` to `ChartSceneInput` and the two full crosshair builders, replace `time_ticks_with_options` with `time_ticks_with_zone`, handle the `Result` from `capture_workspace`, and move the time zone into `ChartConfig.time_zone` / `set_time_zone`. Workspace v1 JSON still reads and is written back as v2; enable `iana-timezone` only if IANA zones are needed.
3. For the 0.8.0 upgrade, add `pane` to `ChartMarker` struct literals, rewrite `MarkerStyle` values to `{ color, shape }` (in example code `MarkerStyle { color_index: n }` becomes `MarkerStyle { color: OverlayColor::Palette(n), shape: MarkerShape::Bubble }`), update `MarkerBubbleLayout`/`MarkerCardLayout`/`MarkerFrameLayout` literals and destructuring, and cover `PreviousMarker`/`NextMarker` in exhaustive `HotkeyAction` matches (the enum is `#[non_exhaustive]`). `marker_store` and `ChartLinkGroup` are optional to adopt.
4. Add wildcard arms (`_`) to downstream exhaustive matches on the `#[non_exhaustive]` enums: `ChartEvent`, `Layer`, `HotkeyAction`, `OutputDraw` and `Period`.
5. Replace integer casts on `Period` such as `period as u8` with an explicit `match`, `label()` or serde. Custom periods use `PeriodSpec` (`unit: PeriodUnit, span`) and the externally tagged JSON form `{"Custom": ...}`, while existing values such as `"Min1"` stay readable.
6. Update full struct literals and exhaustive destructuring: add `volume_precision` on `DisplayOptions`, `zoom_enabled`, `scroll_enabled`, `history_capacity` on `ChartConfig` and `selected_overlays`/`marquee` on `ChartSceneInput`, or use `..Default::default()` (or a base such as `ChartConfig::single_pane()`) and `..` in patterns where applicable. For the 0.7.0 upgrade, also update `SelectionChanged` destructuring and exhaustive `HotkeyAction`/`ChartEvent` matches. New `SymbolMeta` and view methods are optional to adopt.
7. Check the 0.7.0 behavior change for Delete/Backspace: default bulk deletion replaces primary-only deletion. If a host needs the old single-target behavior, bind `HotkeyAction::DeleteSelectedOverlay` explicitly or call `delete_selected_overlay`; the legacy action has no default binding.
8. If upgrading from before `0.2.0` (such as `0.1.0`), also apply the `0.2.0` section above: handle `Layer::Marker` in explicit `Layer` matches and cover `MarkersChanged` and `MarkerInteractionChanged` on `ChartEvent` (explicit branches or the wildcard arm). See [Event Markers](https://pengwow.github.io/KLineGP/guide/markers.html) for `replace_markers` and the read-only marker model.
9. Hosts that do not call the new APIs need no behavior changes, and `overlay_store` v1 JSON still reads and upgrades to v2 on the next save. Check the CHANGELOG and docs.rs for the full list of additions, including the new `ChartEvent` variants and pane, overlay and viewport APIs.

To handle the 0.2.0 marker events explicitly while tolerating additional `ChartEvent` variants, keep a wildcard arm like this:

```rust
match event {
    ChartEvent::MarkersChanged { .. } => {}
    ChartEvent::MarkerInteractionChanged { .. } => {}
    _ => {}
}
```

## Compatibility and platform

- Toolchain: Rust 1.101.0 with edition 2024. GPUI is pinned to `gpui = "=0.3.0"`.
- Release environment verification: release checks and publication run on Linux x86_64 (`ubuntu-latest`); CI runs workspace builds along with `klinegp-core` and GPUI headless tests on Linux x86_64 and Windows x86_64; real-window verification and performance budget baselines remain macOS arm64 only.
- License: Apache-2.0.
- Persistence: `overlay_store` v1 JSON still reads and upgrades to v2 on the next save; 0.4 writes format version `2`. `workspace_store` writes format version `2` and still reads v1 (`display.timezone_minutes` maps to a fixed zone); `marker_store` is a separate v1 format for event markers and is not part of workspace snapshots.

## Before 0.1.0

There was no earlier public API, so no migration commitment exists for versions before `0.1.0`.

## Related

- [Getting Started](https://pengwow.github.io/KLineGP/guide/getting-started.html) — install the current release and match the pinned toolchain.
- [Capabilities](https://pengwow.github.io/KLineGP/guide/capabilities.html) — the complete feature surface and known boundaries.
- [Event Markers](https://pengwow.github.io/KLineGP/guide/markers.html) — marker data model, validation, interaction and limits.
- [Events](https://pengwow.github.io/KLineGP/guide/events.html) — `ChartEvent` payloads, dispatch order and subscriptions.

---

Source: https://pengwow.github.io/KLineGP/guide/migration.html
