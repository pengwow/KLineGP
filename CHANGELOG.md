# Changelog

Notable changes for the KLineGP crates are listed here. Versions follow Semantic Versioning; before 1.0.0, minor releases may include breaking API changes.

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
