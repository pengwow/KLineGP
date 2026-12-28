# Versions & Compatibility

KLineGP follows Semantic Versioning. The current release is `0.2.0` (2026-12-25); the first public release was `0.1.0` (2026-12-22). Because the version is still below 1.0, a minor release may include breaking API changes. This page lists what changed in `0.2.0`, which changes are source-breaking and how to upgrade a host.

## Version policy

- Releases follow `SemVer`. Before `1.0.0`, minor releases may include breaking API changes, and patch releases are reserved for fixes.
- The current version is `0.2.0` (released 2026-12-25); the first public version is `0.1.0` (released 2026-12-22).
- Version history and per-release notes live in the repository [CHANGELOG.md](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md).
- API signatures for the released version are published on [docs.rs/klinegp](https://docs.rs/klinegp) and [docs.rs/klinegp-core](https://docs.rs/klinegp-core).

## Unreleased 0.3 compatibility

The next minor release (0.3, unreleased) introduces the following source-level changes. The current published version remains `0.2.0`.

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

1. Update the dependency versions. Use `klinegp = "0.2.0"` and pin `gpui = "=0.3.0"`; a host that only needs the computation kernel can depend on `klinegp-core = "0.2.0"` alone.
2. Fix exhaustive matches on `ChartEvent` by adding the two marker variants (or a wildcard arm), and add a `Layer::Marker` branch to any exhaustive match on `Layer`.
3. If you do not use event markers, no other changes are required: you receive no new events or scene primitives, and existing `SimpleAnnotation` / `SimpleTag`, drawing tools, the style editor, the grouped toolbar, `overlay_store` v1 JSON and `TooltipFormatter` behaviour are unchanged.
4. If you want to adopt markers, read [Event Markers](https://pengwow.github.io/KLineGP/guide/markers.html) and [Events](https://pengwow.github.io/KLineGP/guide/events.html), submit data with `replace_markers`, and remember that markers are read-only display data that is not written to `overlay_store`.
5. Check the CHANGELOG and docs.rs for the full list of additions. `overlay_store` v1 JSON requires no migration.

The exhaustive-match fix for `ChartEvent` looks like this:

```rust
match event {
    ChartEvent::MarkersChanged { .. } => {}
    ChartEvent::MarkerInteractionChanged { .. } => {}
    _ => {}
}
```

## Compatibility and platform

- Toolchain: Rust 1.100.0 with edition 2024. GPUI is pinned to `gpui = "=0.3.0"`.
- Release environment verification: macOS arm64 only; other platforms have not been verified.
- License: Apache-2.0.
- Persistence: `overlay_store` v1 JSON is unchanged and needs no migration.

## Before 0.1.0

There was no earlier public API, so no migration commitment exists for versions before `0.1.0`.

## Related

- [Getting Started](https://pengwow.github.io/KLineGP/guide/getting-started.html) — install `0.2.0` and match the pinned toolchain.
- [Capabilities](https://pengwow.github.io/KLineGP/guide/capabilities.html) — the complete feature surface and known boundaries.
- [Event Markers](https://pengwow.github.io/KLineGP/guide/markers.html) — marker data model, validation, interaction and limits.
- [Events](https://pengwow.github.io/KLineGP/guide/events.html) — `ChartEvent` payloads, dispatch order and subscriptions.

---

Source: https://pengwow.github.io/KLineGP/guide/migration.html
