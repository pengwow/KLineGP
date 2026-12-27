# Versions & Compatibility

KLineGP follows Semantic Versioning. The current release is `0.2.0` (2026-12-25); the first public release was `0.1.0` (2026-12-22). Because the version is still below 1.0, a minor release may include breaking API changes. This page lists what changed in `0.2.0`, which changes are source-breaking and how to upgrade a host.

## Version policy

- Releases follow `SemVer`. Before `1.0.0`, minor releases may include breaking API changes, and patch releases are reserved for fixes.
- The current version is `0.2.0` (released 2026-12-25); the first public version is `0.1.0` (released 2026-12-22).
- Version history and per-release notes live in the repository [CHANGELOG.md](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md).
- API signatures for the released version are published on [docs.rs/klinegp](https://docs.rs/klinegp) and [docs.rs/klinegp-core](https://docs.rs/klinegp-core).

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
