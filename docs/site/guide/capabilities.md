---
title: Capabilities
description: Capability map of KLineGP covering data, charts, indicators, drawing, axes, events, theming, export, performance and the global boundaries.
---

# Capabilities

This page maps what KLineGP offers, area by area, and points to the guide that covers each area in depth. It also states what the host owns, what the library owns, and which boundaries apply to every embedding.

## Capability map

| Area | What you can do | Guides |
| --- | --- | --- |
| Data and loading | Feed `Series` with closed and forming bars across the fixed, second/year and custom `Period` variants, merge live updates with `push_tick` and `Tick`, apply complete bars with `push_bar`, or automatically subscribe to live `Tick`/`Bar` updates through `DataLoader::subscribe`, and page history asynchronously with `DataLoader`, request generations and retry states. | [Data Integration](data-integration.md), [Core Data Types](api-types.md) |
| Charts and panes | Use the four-pane analysis layout or a single pane, switch between 6 main-chart shapes through `ChartStyle`, create and remove indicator panes at runtime, set pane height ratios and maximize or restore a pane, show the last-price line, hover the crosshair tooltip, gate user zoom and scroll with `zoom_enabled` / `scroll_enabled`, and stay responsive with `LOD` and `64-bar` block summaries. | [Configuration & Layout](api-config.md), [View API Reference](api-view.md), [Performance](performance.md) |
| Terminal TUI | Render the same core scene in a terminal through the public `klinegp-tui` crate with truecolor, 256-color, 16-color or monochrome palettes, Braille sub-cell geometry and CJK-aware text, or run the `klinegp` CLI with CSV or synthetic data. Keyboard crosshair, tooltip and legend values, host-provided read-only Overlays and Markers selected by click or keyboard, playback/speed/theme/period/reset controls, and host-driven `apply_tick`/`apply_bar` updates are covered in [Terminal TUI](terminal.md); `--play`, `--speed` and `--theme` are CLI flags while `--once`/`--ansi` snapshots stay stable. The TUI is a read-only analysis renderer: Overlays and Markers are owned by the host, with no editing, parameter dialogs, fixed marker detail card or real-time feed. | [Terminal TUI](terminal.md), [Getting Started](getting-started.md), [Web Demo](web-demo.md) |
| Indicators | Pick from 27 built-in indicators or write compile-time Rust custom indicators (optionally via a shared read-only `IndicatorCatalog`), with Step/Band outputs, per-output style overrides, snapshot capture, legend toggles, parameter dialog and Y-axis binding. | [Indicators](indicators.md), [Custom Indicators](custom-indicators.md) |
| Drawing and overlays | Draw with 18 built-in tools, edit anchors with snapping, multi-select with platform-modifier clicks, Shift+drag marquee selection and grouped dragging, bulk lock/visibility/style/delete, undo/redo with transactions (`history_capacity`), versioned clipboard copy/cut/paste with `PasteOffset::{Auto, None, Data}` and duplication, host-modal text editing (`begin_overlay_text_edit` / `commit_overlay_text_edit` / `cancel_overlay_text_edit`; the IME gate failed in 0.7.0 so no inline editor ships), fold the toolbar into groups and save as `overlay_store` v2 JSON. | [Overlays & Drawing](overlays.md), [View API Reference](api-view.md) |
| Workspace snapshots | Capture and atomically restore Overlays, indicators, pane layout/Y axes, chart style, display options and theme overrides with versioned `workspace_store` JSON; choose `RestoreStrategy::Strict` or `SkipUnknown`, with validation failures leaving the view untouched. | [Overlays & Drawing](overlays.md), [View API Reference](api-view.md) |
| Axes and display | Place several Y axes in one pane in Linear, Log or Percent mode, tune `AxisLayoutOptions` and `DisplayOptions`, format labels with `AxisTickFormatters` and `TooltipFormatter`, and format magnitudes with `format_big_number` (`BigNumberStyle`). | [Axes & Formatting](axes-and-formatting.md) |
| Events and markers | Subscribe to 16 `ChartEvent` variants through `ChartEventListener` (state batch, `HistoryChanged`, gesture/action events, `CustomHotkey` and the two host-modal text-edit events), and show host-owned, read-only `ChartMarker` bubbles with hover summaries and pinned detail cards. | [Events](events.md), [Event Markers](markers.md) |
| Theming and locale | Switch between the dark and light `Theme` presets, override individual tokens with `ThemeOverrides`, choose a `Locale`, and pair `ChartStyle` with a font family. | [Theming](theming.md) |
| Export and accessibility | Export the solved scene with `export_svg`, read `accessibility_summary`, and operate the chart from the keyboard with hotkeys. | [View API Reference](api-view.md) |
| Performance and scale | Work from 100k to 1M bars with four `LOD` tiers, `64-bar` block summaries, incremental indicator synchronization, and the P7/P8/P10 regression gates with their `P95` budgets. | [Performance](performance.md) |

## Host responsibilities

- The host owns the window, the GPUI entity, the layout and all market data. It creates the `Entity<KLineChartView>`, keeps it in its own state and decides where the chart sits.
- KLineGP supplies the chart view, scene building, input handling and painting inside the bounds it receives; it does not open windows or arrange the host layout.
- No market-data feed or network client is built in. The host injects data through `Series`, `DataLoader` and `Tick`; it calls `push_tick` or `push_bar` for live updates, and may optionally implement `DataLoader::subscribe` so the view can drive the real-time subscription session automatically.
- The Web and desktop previews in this repository run on synthetic data only.

## Global boundaries

- **Time zones:** time labels support fixed UTC offsets only, not IANA zones or daylight saving time; see [Axes & Formatting](axes-and-formatting.md).
- **Data:** there is no real market-data source or network client; the host integrates the feed and implements `DataLoader::subscribe` for real-time updates. The view can then drive the subscription lifecycle automatically; see [Data Integration](data-integration.md).
- **Extensibility:** custom indicators are compile-time only. There is no script/DSL/Python, dynamic library, hot reload or custom graphics, and Custom Overlay/graphic registration is unavailable. `indicator_snapshots()` captures indicator state, while `workspace_store` handles batch workspace restore (including indicators, Overlays and panes); file I/O and storage remain host code; see [Custom Indicators](custom-indicators.md) and [Overlays & Drawing](overlays.md).
- **Export:** `export_svg` returns a scene-level SVG string only; there is no PNG/JPEG/BMP bitmap export; see [View API Reference](api-view.md).
- **Events:** `ChartEvent` has 16 variants: ten state-batch events, three gesture/action events (`ViewportAction`, `CandleBarClicked`, `PaneDividerDragged`), standalone `CustomHotkey` and the two host-modal text-edit events (`OverlayTextEditRequested`/`OverlayTextEditClosed`); there is no priority, filtering or asynchronous queue, and listeners broadcast synchronously in registration order; see [Events](events.md).
- **Event markers:** the marker layer is read-only and draws on the main price pane only. It offers no per-marker keyboard navigation or Tab focus, dense markers may be skipped at the plot edge, and markers never enter `overlay_store` or workspace snapshots; see [Event Markers](markers.md).
- **Text editing:** 0.7.0 ships the host-modal writeback path only because the IME gate did not pass; there is no inline editor, IME composition, multiline or rich text. Text is capped at 160 Unicode scalars; see [Overlays & Drawing](overlays.md).
- **Platform:** release checks and publication run on Linux x86_64 (`ubuntu-latest`); CI runs workspace builds along with `klinegp-core` and GPUI headless tests on Linux x86_64 and Windows x86_64; real-window verification and performance budget baselines remain macOS arm64 only.

## Next steps

- [Getting Started](getting-started.md) — install the crate and open a first window.
- [Embedding](embedding.md) — mount the chart entity, inject data and subscribe to events.
- [View API Reference](api-view.md) — runtime methods for every capability on this map.
- [Performance](performance.md) — workloads, measurement method and regression gates.
