# FAQ & Troubleshooting

Answers to common setup, data, indicator, overlay, marker, Web demo and performance questions. Each answer lists the relevant guide pages so you can follow up with full details.

## Installation and versions

### Why does compilation fail with a GPUI version mismatch?

A host that depends on the chart library must use the same GPUI version as `klinegp-gpui`. Pin it exactly as `gpui = "=0.3.0"` and use Rust 1.101 with edition 2024. The repository pins the toolchain, and a different GPUI release produces type and trait mismatches.

```toml
[dependencies]
klinegp = "0.10.0"
gpui = "=0.3.0"
```

**Related:** [Getting Started](https://pengwow.github.io/KLineGP/guide/getting-started.html), [Versions & Compatibility](https://pengwow.github.io/KLineGP/guide/migration.html).

### Which version should I use?

Use the latest release published on crates.io; the version in the install snippet above is the current release and the baseline for this documentation. It includes the 0.8 event-marker model (multi-pane `ChartMarker`, `MarkerShape::{Bubble, Dot, Flag}`, `MarkerStyle { color, shape }`, `MarkerLayoutStats`, `[`/`]` keyboard navigation and `marker_store` v1 JSON) and GPUI `ChartLinkGroup` view linking, the 0.7 workspace persistence and creative APIs, the 0.4 capabilities such as shared indicator catalogs with `Step`/`Band` outputs, per-output style overrides, `IndicatorSnapshot` capture, custom RGBA and dotted overlay styles with hex input, batch overlay removal, custom hotkeys and `format_big_number`, plus earlier capabilities such as real-time subscriptions (`DataLoader::subscribe` and `push_bar`), second and custom periods with `SymbolMeta`, runtime indicator panes, and removing an Overlay by id. Version changes are listed in [Versions & Compatibility](https://pengwow.github.io/KLineGP/guide/migration.html) and in the repository CHANGELOG.

**Related:** [Versions & Compatibility](https://pengwow.github.io/KLineGP/guide/migration.html), [Getting Started](https://pengwow.github.io/KLineGP/guide/getting-started.html).

## Data

### Why is the chart blank or showing only a single line?

Check that the `Series` is not empty after `set_data` or `load_latest`, that every `Bar` passes validation (finite values, `high >= max(open, close)`, `low <= min(open, close)`, `volume >= 0`) and that timestamps are strictly increasing. Also trigger a repaint from the host with `cx.notify()` after the series changes. If the series has one bar, the chart legitimately draws a single candle.

**Related:** [Data Integration](https://pengwow.github.io/KLineGP/guide/data-integration.html), [Core Data Types](https://pengwow.github.io/KLineGP/guide/api-types.html).

### Why does a pushed tick not update the chart?

`Tick.ts` must be aligned to the period bucket by the upstream feed. A valid `push_tick` call only marks the view dirty and does not call `cx.notify()`, so the host must schedule the redraw itself. A stale or duplicate tick returns `Dropped` without changing state, and an invalid tick returns an error.

**Related:** [Data Integration](https://pengwow.github.io/KLineGP/guide/data-integration.html).

### Why does history loading or paging not trigger?

Call `set_loader` before `load_latest`. `load_older` only starts when the view is already loaded, `has_more_older` is true and no older request is in flight. Without a loader, `switch_symbol` and `switch_period` return `false`. Responses that arrive after the generation changed are discarded by their `RequestTicket`.

**Related:** [Data Integration](https://pengwow.github.io/KLineGP/guide/data-integration.html), [View API Reference](https://pengwow.github.io/KLineGP/guide/api-view.html).

### Why is the time zone wrong?

The time zone is chart-level since 0.9.0: `DisplayOptions` no longer has a `timezone` field or `format_tooltip_time`; enable `show_timezone_suffix` in `DisplayOptions` when tooltip times should include the label. Set `ChartConfig.time_zone` (or call `view.set_time_zone(zone, cx)` in GPUI / `app.set_time_zone(zone)` in the TUI) to `ChartTimeZone::fixed(TimeZoneOffset::new(minutes)?)`; the offset accepts `-840..=840` minutes. For IANA zones and daylight saving time enable the `iana-timezone` feature and use `ChartTimeZone::iana("America/New_York")`, or supply a `TimeZoneResolver`. Labels and tooltips resolve at each bar's timestamp, so a range spanning a DST transition shows different offsets on each side, and the repeated fall-back hour can display the same local time for two distinct bars. Data timestamps are always UTC milliseconds.

**Related:** [Axes & Formatting](https://pengwow.github.io/KLineGP/guide/axes-and-formatting.html).

## Indicators

### Why does my custom indicator not show?

Confirm that the definition was registered with `register_indicator`, that `create_registered_indicator` targets a pane that exists in the layout, and that the indicator declares at least one output with unique names. Outputs are `NaN` during the `warmup` bars, which is normal. An unknown definition or invalid parameters return `IndicatorBuildError`.

**Related:** [Custom Indicators](https://pengwow.github.io/KLineGP/guide/custom-indicators.html), [Indicators](https://pengwow.github.io/KLineGP/guide/indicators.html).

### Why does changing parameters fail or the dialog not open?

For custom indicators, update parameters with `set_registered_indicator_params`; only the same definition is accepted, and invalid parameters return an error while keeping the old instance. A built-in indicator without parameters, such as VOL, returns `false` from `open_param_dialog`.

**Related:** [Custom Indicators](https://pengwow.github.io/KLineGP/guide/custom-indicators.html), [Indicators](https://pengwow.github.io/KLineGP/guide/indicators.html).

## Overlays and drawing

### Why do the drawing toolbar or style panel not appear?

`overlay_toolbar`, `overlay_toolbar_groups` and `overlay_style_editor` all default to `false` and must be enabled in `ChartConfig`. The style panel is also hidden when the available chart area is smaller than 332×148 logical px or when a parameter dialog is open, and it requires a selected Overlay.

**Related:** [Overlays & Drawing](https://pengwow.github.io/KLineGP/guide/overlays.html), [Configuration & Layout](https://pengwow.github.io/KLineGP/guide/api-config.html).

### Why does restoring `overlay_store` JSON fail?

Deserialization accepts format versions `1` and `2` (`1..=2`, current format is v2) and rejects versions outside that range (`0` or greater than `2`), invalid Overlay data, duplicate ids and malformed JSON. Version 1 `color_index` and `"Solid"` / `"Dashed"` values are still read; saving with `serialize_overlays` writes v2. Validate the document version and each Overlay before restoring, and keep ids unique in the list.

**Related:** [Overlays & Drawing](https://pengwow.github.io/KLineGP/guide/overlays.html), [Core Data Types](https://pengwow.github.io/KLineGP/guide/api-types.html).

## Events and markers

### Why are markers missing or cards not interactive?

Call `replace_markers` first. A `Bar` anchor timestamp must exactly match a bar in the current series; a marker whose `pane` is not in the effective layout (including a pane hidden by maximizing another pane), a `Point` outside the plot, a label wider than the plot, or a dense cluster with no available slot is skipped for the current frame only. `MarkerLayoutStats` from `marker_layout_stats()` breaks skips down by reason. Markers can target any effective pane (default `PaneId(0)`), shapes are `Bubble`/`Dot`/`Flag` with palette or custom RGBA colours, and only markers with a `MarkerDetail` are interactive. Hover and click yield while a drawing tool, Overlay, drag session, dialog or expanded menu is active, and markers are not written to `overlay_store` or `workspace_store`.

**Related:** [Event Markers](https://pengwow.github.io/KLineGP/guide/markers.html), [Events](https://pengwow.github.io/KLineGP/guide/events.html).

### Why does `[`/`]` marker navigation do nothing?

Navigation only has targets when the most recent scene has placed markers that carry a `MarkerDetail`; markers skipped by layout, without detail, or hidden panes are excluded. It is GPUI-only and enabled only through the default hotkey layer: `with_builtin_enabled(false)` turns the default `[`/`]` bindings off (an explicit `with_binding` still works), and higher-priority dialogs or menus run first. With no target the key is not consumed and no event is sent. See [Interaction & Hotkeys](https://pengwow.github.io/KLineGP/guide/interaction.html).

**Related:** [Event Markers](https://pengwow.github.io/KLineGP/guide/markers.html), [Interaction & Hotkeys](https://pengwow.github.io/KLineGP/guide/interaction.html).

### Why does marker_store JSON fail to load or save?

`klinegp::marker_store` accepts only format version `1` (other versions return `UnsupportedVersion`), rejects unknown fields at every level (including inside anchor payloads), unknown enum labels and missing fields, validates each marker by index before checking duplicate ids, and returns no partial list on any failure. `serialize_markers` validates first. The codec does no file I/O and never calls `replace_markers`; `overlay_store` and `workspace_store` are separate formats and never contain markers.

**Related:** [Event Markers](https://pengwow.github.io/KLineGP/guide/markers.html), [Core Data Types](https://pengwow.github.io/KLineGP/guide/api-types.html).

### Why does a linked chart not follow mine?

Views must share one `ChartLinkGroup` handle through `set_link_group`; joining is passive, so the first sync happens on the next local change of the main pane's visible time window or crosshair, not at attach time. Only the main pane (`PaneId(0)`) time window and crosshair are linked — other panes, Overlays, markers, selection, tools, themes and indicators never sync. A member is skipped for a round when it has no effective main pane plot, an empty `Series`, or a target `bar_width` outside `[MIN_BAR_WIDTH, MAX_BAR_WIDTH]`; a crosshair before the target's first bar or outside its visible plot is cleared instead of being left stale. `ChartLinkGroup` is GPUI-only and has no TUI support.

**Related:** [Interaction & Hotkeys](https://pengwow.github.io/KLineGP/guide/interaction.html), [View API Reference](https://pengwow.github.io/KLineGP/guide/api-view.html).

### Why does my event callback receive nothing?

Confirm that a listener or subscription is installed, and remember that the first installation uses the current state as its baseline without replaying history. A host that never calls `replace_markers` receives no marker events, and callbacks must not modify the view synchronously. A single operation may also produce several events in a fixed order.

**Related:** [Events](https://pengwow.github.io/KLineGP/guide/events.html), [View API Reference](https://pengwow.github.io/KLineGP/guide/api-view.html).

## Web demo

### What does the Web demo require and how do I embed it?

The Web demo needs a desktop browser with WebGPU or WebGL2. WASM is not loaded on first paint; it is downloaded on demand after the user clicks start, and all data is synthetic. Viewports below 960px or with a coarse pointer use a touch layout. An iframe keeps a fixed logical size and does not drive the inner chart directly, while `embed=1` hides the preview top bar. The full demo lives at `/preview-web/`.

**Related:** [Web Demo](https://pengwow.github.io/KLineGP/guide/web-demo.html), [Embedding](https://pengwow.github.io/KLineGP/guide/embedding.html).

## Performance

### What do the performance gates actually guarantee?

P7, P8 and P10 are regression gates for fixed workloads using a 15% P95 threshold. They are not an FPS promise, a cross-library comparison or a mobile SLA. Baselines come from a fixed macOS arm64 machine, so results on a hosted runner are not directly comparable. They also require the `p95` measurement to stay close to the recorded baseline rather than matching absolute timings.

**Related:** [Performance](https://pengwow.github.io/KLineGP/guide/performance.html), [Benchmark notes](https://github.com/pengwow/KLineGP/blob/main/docs/benchmark.md).

## Extension boundaries

### What is not supported?

Custom Overlay registration, script, DSL or Python indicators, PNG or JPEG export and custom market-data sources are not supported. `export_svg` only returns a scene-level SVG string of the most recently built scene, not a rendered bitmap. Custom indicators are compile-time Rust only.

**Related:** [Capabilities](https://pengwow.github.io/KLineGP/guide/capabilities.html), [View API Reference](https://pengwow.github.io/KLineGP/guide/api-view.html).

## Related

- [Getting Started](https://pengwow.github.io/KLineGP/guide/getting-started.html) — install the crates and run the first examples.
- [Capabilities](https://pengwow.github.io/KLineGP/guide/capabilities.html) — the complete feature surface and known boundaries.
- [Versions & Compatibility](https://pengwow.github.io/KLineGP/guide/migration.html) — release policy and upgrade steps.
- [Web Demo](https://pengwow.github.io/KLineGP/guide/web-demo.html) — browser preview and embedding behaviour.

---

Source: https://pengwow.github.io/KLineGP/guide/faq.html
