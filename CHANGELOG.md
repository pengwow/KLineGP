# Changelog

Notable changes for the KLineGP crates are listed here. Versions follow Semantic Versioning; before 1.0.0, minor releases may include breaking API changes.

## [Unreleased] — 0.2.0 (next release target)

This is the next release target; version 0.2.0 has not been published and no release tag has been created. Keep the heading as `[Unreleased]` so `scripts/bump_version.py` can insert the dated 0.2.0 section when releasing; at that time, remove this pre-release block manually (the script inserts a new section, it does not replace this one).

### Added

- Read-only, host-owned event marker layer: `ChartMarker`, `MarkerId`, `MarkerAnchor` (`Bar` and `Point`), `MarkerSide` (`Above` / `Below`), `MarkerStyle` (theme palette index 0..8), `MarkerDetail` and `MarkerError`, plus `validate_markers`, bubble/card/frame layout and hit-test helpers exported from `klinegp-core` and the `klinegp` facade.
- `KLineChartView` marker APIs: `markers`, `replace_markers` (transactional validation; identical list is a no-op), `clear_markers`, `hovered_marker`, `active_marker` and `dismiss_marker_detail`. Deterministic same-side bubble collision avoidance in host order; hover summary card, click-to-pin full detail card, Escape/outside-click dismissal; interactive markers yield to drawing tools, Overlay objects/handles, drag/draw sessions, divider drags, parameter dialogs, style panels and grouped menus. While a marker card is visible the OHLC tooltip is suppressed and the original `TooltipFormatter` returns after it closes.
- `Layer::Marker` scene layer for marker bubbles (leader lines stay on `Layer::Overlay`, detail cards on `Layer::Tooltip`); visible markers and the current card are included in SVG export.
- `ChartEvent::MarkersChanged` and `ChartEvent::MarkerInteractionChanged`, dispatched after the existing five events in the fixed order `MarkersChanged` then `MarkerInteractionChanged`; snapshots keep only the marker revision and interaction ids. Hosts that never call `replace_markers` emit no new events.
- preview-web single-chart workbench now shows host-owned synthetic example markers labelled "Example markers · not strategy signals" / "示例标记，非策略信号" (Bar and Point anchors, Above/Below, same-side collision, hover summary and pinned detail); the matrix view and preview-desktop are unchanged.

### Compatibility

- Source-level breaking change for downstream exhaustive matches on `ChartEvent` (two new variants) and `Layer` (new `Marker` variant); the next release target is 0.2.0, not a 0.1.x patch.
- Hosts that do not call `replace_markers` get no new scene primitives, hits or events; `SimpleAnnotation` / `SimpleTag`, drawing tools, the style editor, grouped toolbar, `overlay_store` v1 JSON and existing `TooltipFormatter` behavior are unchanged.
- Event markers are display-only and not persisted: they are not part of `Overlay` or `overlay_store`, carry no buy/sell/order/strategy semantics, and are limited to the main price pane in this release.

## [0.1.0] - 2026-12-22

First public release of `klinegp-core`, `klinegp-gpui`, and `klinegp`.

### Added

- `klinegp-core`: financial data model (`Series`, `Period`, `Tick`), asynchronous `DataLoader`, indicators, overlay models, scaling, pane layout, scene construction, themes, localization and SVG scene export.
- `klinegp-gpui`: `KLineChartView` GPUI entity, `KLineChartElement` painter and text cache, pointer/keyboard input, crosshair, hotkeys, chart events and multiple Y-axis support.
- Indicators: 27 built-in indicators and compile-time Rust custom indicators (`IndicatorDefinition` / `IndicatorState`) with a shared legend, output visibility, parameter dialogs, Y-axis binding and incremental state.
- Overlays: 18 built-in drawing tools, editing and anchoring, style editing and grouped toolbars, plus versioned Overlay JSON persistence via `klinegp::overlay_store`.
- Host integration: axis tick and tooltip formatters, theme overrides, locale switching, chart event subscriptions and configurable hotkeys.
- Previews: a GPUI Web single-chart workbench and performance matrix, and a native desktop workbench and performance matrix, both using deterministic synthetic data.
- A shared compile-time custom `CHANNEL` indicator is enabled in the Web and desktop single-chart workbenches (default window 20; `UPPER`, `LOWER`, `MID` outputs).

### Compatibility

- Rust 1.100.0 (edition 2024) and GPUI `=0.3.0`.
- Verified in the release environment on macOS arm64; other platforms have not been verified.
- KLineGP is a chart component, not a market-data source or trading backend. Custom indicators are compile-time Rust implementations; scripts, hot reload and dynamic libraries are not supported.

[0.1.0]: https://github.com/pengwow/KLineGP/releases/tag/v0.1.0
