# Capabilities

This page maps what KLineGP offers, area by area, and points to the guide that covers each area in depth. It also states what the host owns, what the library owns, and which boundaries apply to every embedding.

## Capability map

| Area | What you can do | Guides |
| --- | --- | --- |
| Data and loading | Feed `Series` with closed and forming bars across the fixed, second/year and custom `Period` variants, merge live updates with `push_tick` and `Tick`, apply complete bars with `push_bar`, or automatically subscribe to live `Tick`/`Bar` updates through `DataLoader::subscribe`, and page history asynchronously with `DataLoader`, request generations and retry states. | [Data Integration](https://pengwow.github.io/KLineGP/guide/data-integration.html), [Core Data Types](https://pengwow.github.io/KLineGP/guide/api-types.html) |
| Charts and panes | Use the four-pane analysis layout or a single pane, switch between 6 main-chart shapes through `ChartStyle`, create and remove indicator panes at runtime, set pane height ratios and maximize or restore a pane, show the last-price line, hover the crosshair tooltip, gate user zoom and scroll with `zoom_enabled` / `scroll_enabled`, and stay responsive with `LOD` and `64-bar` block summaries. | [Configuration & Layout](https://pengwow.github.io/KLineGP/guide/api-config.html), [View API Reference](https://pengwow.github.io/KLineGP/guide/api-view.html), [Performance](https://pengwow.github.io/KLineGP/guide/performance.html) |
| Terminal TUI | Render the same core scene in a terminal through the public `klinegp-tui` crate with truecolor, 256-color, 16-color or monochrome palettes, Braille sub-cell geometry and CJK-aware text, or run the `klinegp` CLI with CSV or synthetic data. Keyboard crosshair, tooltip and legend values, host-provided read-only Overlays and Markers selected by click or keyboard, playback/speed/theme/period/reset controls, and host-driven `apply_tick`/`apply_bar` updates are covered in [Terminal TUI](https://pengwow.github.io/KLineGP/guide/terminal.html); `--play`, `--speed` and `--theme` are CLI flags while `--once`/`--ansi` snapshots stay stable. The TUI is a read-only analysis renderer: Overlays and Markers are owned by the host, with no editing, parameter dialogs, fixed marker detail card or real-time feed. | [Terminal TUI](https://pengwow.github.io/KLineGP/guide/terminal.html), [Getting Started](https://pengwow.github.io/KLineGP/guide/getting-started.html), [Web Demo](https://pengwow.github.io/KLineGP/guide/web-demo.html) |
| Indicators | Pick from 27 built-in indicators or write compile-time Rust custom indicators (optionally via a shared read-only `IndicatorCatalog`), with Step/Band outputs, per-output style overrides, snapshot capture, legend toggles, parameter dialog and Y-axis binding. | [Indicators](https://pengwow.github.io/KLineGP/guide/indicators.html), [Custom Indicators](https://pengwow.github.io/KLineGP/guide/custom-indicators.html) |
| Drawing and overlays | Draw with 18 built-in tools, edit anchors with snapping, lock or hide objects, delete an unlocked Overlay by id with `remove_overlay` or in batch with `remove_overlays` (skipping locked ones), restyle with palette or custom RGBA colors, dotted lines and hex input, fold the toolbar into groups and save as `overlay_store` v2 JSON. | [Overlays & Drawing](https://pengwow.github.io/KLineGP/guide/overlays.html), [View API Reference](https://pengwow.github.io/KLineGP/guide/api-view.html) |
| Axes and display | Place several Y axes in one pane in Linear, Log or Percent mode, tune `AxisLayoutOptions` and `DisplayOptions`, format labels with `AxisTickFormatters` and `TooltipFormatter`, and format magnitudes with `format_big_number` (`BigNumberStyle`). | [Axes & Formatting](https://pengwow.github.io/KLineGP/guide/axes-and-formatting.html) |
| Events and markers | Subscribe to 13 `ChartEvent` variants through `ChartEventListener` (including `CustomHotkey` for app hotkey bindings), and show host-owned, read-only `ChartMarker` bubbles with hover summaries and pinned detail cards. | [Events](https://pengwow.github.io/KLineGP/guide/events.html), [Event Markers](https://pengwow.github.io/KLineGP/guide/markers.html) |
| Theming and locale | Switch between the dark and light `Theme` presets, override individual tokens with `ThemeOverrides`, choose a `Locale`, and pair `ChartStyle` with a font family. | [Theming](https://pengwow.github.io/KLineGP/guide/theming.html) |
| Export and accessibility | Export the solved scene with `export_svg`, read `accessibility_summary`, and operate the chart from the keyboard with hotkeys. | [View API Reference](https://pengwow.github.io/KLineGP/guide/api-view.html) |
| Performance and scale | Work from 100k to 1M bars with four `LOD` tiers, `64-bar` block summaries, incremental indicator synchronization, and the P7/P8/P10 regression gates with their `P95` budgets. | [Performance](https://pengwow.github.io/KLineGP/guide/performance.html) |

## Host responsibilities

- The host owns the window, the GPUI entity, the layout and all market data. It creates the `Entity<KLineChartView>`, keeps it in its own state and decides where the chart sits.
- KLineGP supplies the chart view, scene building, input handling and painting inside the bounds it receives; it does not open windows or arrange the host layout.
- No market-data feed or network client is built in. The host injects data through `Series`, `DataLoader` and `Tick`; it calls `push_tick` or `push_bar` for live updates, and may optionally implement `DataLoader::subscribe` so the view can drive the real-time subscription session automatically.
- The Web and desktop previews in this repository run on synthetic data only.

## Global boundaries

- **Time zones:** time labels support fixed UTC offsets only, not IANA zones or daylight saving time; see [Axes & Formatting](https://pengwow.github.io/KLineGP/guide/axes-and-formatting.html).
- **Data:** there is no real market-data source or network client; the host integrates the feed and implements `DataLoader::subscribe` for real-time updates. The view can then drive the subscription lifecycle automatically; see [Data Integration](https://pengwow.github.io/KLineGP/guide/data-integration.html).
- **Extensibility:** custom indicators are compile-time only. There is no script/DSL/Python, dynamic library, hot reload or custom graphics, and Custom Overlay/graphic registration is unavailable. `indicator_snapshots()` captures indicator state only (no batch restore API yet), so persisted storage and restoration remain host code; see [Custom Indicators](https://pengwow.github.io/KLineGP/guide/custom-indicators.html).
- **Export:** `export_svg` returns a scene-level SVG string only; there is no PNG/JPEG/BMP bitmap export; see [View API Reference](https://pengwow.github.io/KLineGP/guide/api-view.html).
- **Events:** `ChartEvent` has 13 variants: `ChartEventListener` covers twelve kinds of state events (the fixed-order state batch) plus the standalone `CustomHotkey` action event, with no extra event domains, priority, filtering or asynchronous queue, and listeners broadcast synchronously in registration order; see [Events](https://pengwow.github.io/KLineGP/guide/events.html).
- **Event markers:** the marker layer is read-only and draws on the main price pane only. It offers no per-marker keyboard navigation or Tab focus, dense markers may be skipped at the plot edge, and markers never enter `overlay_store`; see [Event Markers](https://pengwow.github.io/KLineGP/guide/markers.html).
- **Platform:** release checks and publication run on Linux x86_64 (`ubuntu-latest`); CI runs workspace builds along with `klinegp-core` and GPUI headless tests on Linux x86_64 and Windows x86_64; real-window verification and performance budget baselines remain macOS arm64 only.

## Next steps

- [Getting Started](https://pengwow.github.io/KLineGP/guide/getting-started.html) — install the crate and open a first window.
- [Embedding](https://pengwow.github.io/KLineGP/guide/embedding.html) — mount the chart entity, inject data and subscribe to events.
- [View API Reference](https://pengwow.github.io/KLineGP/guide/api-view.html) — runtime methods for every capability on this map.
- [Performance](https://pengwow.github.io/KLineGP/guide/performance.html) — workloads, measurement method and regression gates.

---

Source: https://pengwow.github.io/KLineGP/guide/capabilities.html
