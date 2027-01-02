# Terminal TUI

`klinegp-tui` is the second renderer: it maps the same `klinegp-core` scene into a `ratatui_core::Buffer`. Enable the `app` feature for `TuiApp`, `Input`, `PointerInput`, playback state and deterministic data helpers; the in-repository `klinegp-cli` crate wraps that state in a crossterm terminal loop installed as the `klinegp` binary. No chart semantics are reimplemented in the terminal: the viewport, axis scales, legends, crosshair, overlays, markers and hit tests come from `ChartState`, `compose_chart_scene` and the core hit functions.

## Read-only support matrix

| Area | Supported | Boundary |
| --- | --- | --- |
| Scene rendering | Same core scene: two panes (main + volume), MA(20)/MA(60)/VOL, candles, axes, legends, LOD, truecolor/256/16/mono palettes and CJK-aware text | Read-only renderer; no terminal-specific chart semantics |
| Crosshair and tooltip | Keyboard `H`/`L`/`K`/`J` and `c`, pointer hover; legend values and tooltip come from the shared scene | Read-only; no pinned tooltip |
| Time zones | Chart-level `TuiApp::time_zone()` / `set_time_zone(zone)` (default `ChartTimeZone::fixed(TimeZoneOffset::UTC)`); axis labels, bubbles and tooltip times resolve per timestamp using a fixed offset, a host `TimeZoneResolver` or the feature-gated IANA resolver | No interactive time zone selector, no CLI flag and no workspace persistence; the next rendered frame rebuilds its scene with the new zone |
| Overlays | Host-provided list through `replace_overlays`; select one with a click or `set_selected_overlay` | No creation, dragging, anchor or text editing, or persistence in the terminal |
| Event markers | Host-provided list through `replace_markers`; 0.8.0 lays out and hit-tests markers on every effective pane via `layout_marker_frame_panes`, renders `Bubble`/`Dot`/`Flag` shapes and palette or custom RGBA colours through the shared core scene, and updates hover state for markers with `detail` (no visible hover summary or card) | No fixed detail card, pinning, editing or keyboard marker navigation |
| Marker keyboard navigation and view linking | Not supported | `PreviousMarker`/`NextMarker` and `ChartLinkGroup` are GPUI-only; the TUI has no `HotkeyAction` marker navigation and no group linking |
| Marker persistence | Host-side only: `klinegp::marker_store` v1 JSON is available to the host | Not wired into the CLI/TUI; the host validates, stores and re-submits markers with `replace_markers` |
| Mouse | Move hovers the crosshair or a marker shape (a Dot also hits when its 8px rectangle overlaps the cell); left click selects an overlay | No drag editing, wheel zoom or full mouse interaction |
| Controls | Play/pause, speed 1×/4×/16×, dark/light theme, nine-period cycle, reset, pan, zoom, follow | Synthetic playback only in the CLI; the host owns real data |
| Host updates | `apply_tick` and `apply_bar` forward to `Series` and refresh indicators | The host aligns ticks to bar buckets and owns the feed |
| Snapshots | `--once` and `--ansi` keep the 0.5.0 byte output for default flags | `--play`/`--speed` are rejected with `--csv` |

## Install and run

`klinegp-tui` is published on crates.io. `klinegp-cli` is `publish = false`; run it from a repository checkout (the binary is named `klinegp`).

```sh
cargo add klinegp-tui
cargo run -p klinegp-cli --release -- --rows 30 --cols 100 --play
cargo run -p klinegp-cli --release -- --once --cols 80 --rows 24
cargo run -p klinegp-cli --release -- --csv crates/klinegp-cli/examples/sample.csv --once
```

`--theme <dark|light>` selects the chart theme; `--color` independently selects the terminal palette. `--play` and `--speed <1x|4x|16x>` apply to synthetic data only and are rejected together with `--csv`; `--once` and `--ansi` still print only the initial frame. An interactive session starts only when stdin and stdout are both terminals.

## Keys and mouse

- `Space` toggles synthetic playback; `s` cycles speed 1× → 4× → 16×; `t` toggles the dark/light theme; `p` cycles the nine display periods; `r` resets data and viewport.
- `h`/`l`, `a`/`d` or the arrow keys pan; `+`/`=` and `-`/`_` zoom in one-cell steps; `f` follows the latest bar; `q`, `Esc` or `Ctrl-C` quits.
- `H`/`L`/`K`/`J` move the crosshair one visible bar left/right or one cell up/down; `c` clears it. Panning, zooming, resetting, changing period and host data updates clear stale focus.
- Mouse move maps the cell centre to the main plot: a marker shape with `detail` wins over the crosshair, otherwise the crosshair snaps to the nearest bar. Dot markers are only 8px wide, so when the cell-centre hit finds no marker the TUI also matches any Dot whose 8px hit rectangle strictly overlaps the hovered cell — every visibly drawn dot has a hoverable cell, while Bubble/Flag hit areas stay cell-centre only. Left click selects the topmost overlay under the pointer, and clicking empty plot space clears the selection. Leaving the area or losing terminal focus clears pointer state.

## Host-provided overlays and markers

The host owns both lists; the terminal app only validates, stores and renders them. `replace_overlays` delegates to `ChartState`, and `replace_markers` validates with `validate_markers`; rejected input leaves the previous list and hover state untouched. Replacing a marker list drops a hovered id that no longer exists or has no detail. Markers may target any pane in the effective layout (default `PaneId(0)`); the TUI lays them out with the multi-pane core entry and hit-tests the final layout, so a pane hidden by maximizing another pane has no marker hover in that frame. All three shapes and custom RGBA colours render through the same core scene; low-colour terminals quantize custom RGB according to the existing colour-mode rules. The TUI tracks marker hover state (`hovered_marker()`) but draws no visible hover summary; pinned detail cards, keyboard marker navigation and view linking are not implemented in the TUI.

```rust
use klinegp_core::{
    ChartMarker, DataPoint, MarkerAnchor, MarkerDetail, MarkerId, MarkerShape, MarkerSide,
    MarkerStyle, Overlay, OverlayColor, OverlayId, OverlayKind, PaneId, Period,
};
use klinegp_tui::{ColorMode, Input, PointerInput, TuiApp};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor)?;
    let bar = app.series().last().expect("synthetic bars");
    let overlay = Overlay::new(
        OverlayId(1),
        OverlayKind::HorizontalLine,
        [DataPoint { time_ms: bar.ts as f64, price: bar.close }],
    )?;
    app.replace_overlays(vec![overlay])?;
    app.set_selected_overlay(Some(OverlayId(1)));
    app.replace_markers(vec![ChartMarker {
        id: MarkerId(7),
        pane: PaneId(0),
        anchor: MarkerAnchor::Bar { time_ms: bar.ts as f64, side: MarkerSide::Above },
        label: "CPI".to_owned(),
        style: MarkerStyle { color: OverlayColor::Palette(0), shape: MarkerShape::Flag },
        detail: Some(MarkerDetail { title: None, summary: None, lines: vec!["Consumer Price Index".to_owned()] }),
    }])?;
    app.handle_input(Input::CursorLeft);
    app.handle_pointer(PointerInput::Move { column: 40, row: 12 });
    Ok(())
}
```

## Host-driven updates

The host drives live data without a built-in feed. `apply_tick` accepts a `Tick` already aligned to a bar bucket, and `apply_bar` replaces or rolls the forming bar with a full OHLCV `Bar`; both return the core `Series` outcome unchanged. Only a real change pauses synthetic playback, re-syncs indicators and clears the crosshair and marker hover, while keeping host overlays, markers and the selected overlay. Errors and `Dropped` outcomes leave the series revision, indicators, focus and play state untouched. The CLI does not add stdin, FIFO or network ingestion, and `playback.ticks`/`rolled_bars` count synthetic ticks only.

```rust
use klinegp_core::{Bar, Period, Tick};
use klinegp_tui::{ColorMode, TuiApp};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = TuiApp::synthetic(0, Period::Hour1, ColorMode::TrueColor)?;
    let bar = app.series().last().expect("synthetic bars");
    let outcome = app.apply_tick(Tick { ts: bar.ts + 3_600_000, price: bar.close + 0.5, volume_delta: 1.0 })?;
    let _ = outcome;
    let outcome = app.apply_bar(
        Bar { ts: bar.ts + 7_200_000, open: 100.0, high: 101.0, low: 99.0, close: 100.5, volume: 12.0 },
        None,
    )?;
    let _ = outcome;
    Ok(())
}
```

## Sizing, palettes and compatibility

- The minimum terminal size is `30x12`; smaller areas show `terminal too small (need at least 30x12)` instead of drawing. Wide CJK labels truncate at the clip edge, and continuation cells of wide glyphs are skipped in plain and ANSI snapshots.
- Marker colours: `OverlayColor::Custom` renders directly with truecolor; in 256-colour, 16-colour and monochrome modes it is quantized by the existing terminal palette rules. Marker shapes, pane selection and per-pane avoidance come from the shared core layout.
- `TuiApp` never creates a terminal, reads events or touches files, and never depends on GPUI or crossterm. Only `klinegp-cli` owns the terminal lifecycle, mouse capture and the crossterm event loop.
- Compatibility: `Input` is now `#[non_exhaustive]` and gained `CursorLeft`, `CursorRight`, `CursorUp`, `CursorDown`, `ClearCursor`, `TogglePlayback`, `CycleSpeed`, `ToggleTheme` and `CyclePeriod`; `PointerInput` is a new public enum. Downstream `match` on `Input` needs a wildcard arm. Since 0.8.0 `ChartMarker` literals need `pane` and `MarkerStyle` uses `{ color: OverlayColor, shape: MarkerShape }`; see [Versions & Compatibility](https://pengwow.github.io/KLineGP/guide/migration.html). `--once`/`--ansi` default output bytes remain identical to 0.5.0. Since 0.9.0 `TuiApp` gains `time_zone()` and `set_time_zone(zone) -> bool`; `ChartConfig` and GPUI views expose the same chart-level setting. There is no time zone selector UI or CLI flag, and the default fixed-UTC output is unchanged.

## Not supported (non-goals)

- No overlay creation, dragging, handles, anchor editing, text editing or persistence in the terminal; overlays remain host-owned and are persisted by the host.
- No parameter dialog, no pinned marker detail card, no keyboard marker navigation (`[`/`]` are GPUI-only), no `ChartLinkGroup` view linking, no full mouse drag or wheel interaction and no pixel-level GPUI parity. `marker_store` is not wired into the CLI/TUI; hosts may use it directly before calling `replace_markers`. The TUI has no time zone selector or CLI time zone flag (hosts set a fixed offset or custom resolver programmatically; see [Axes & Formatting](https://pengwow.github.io/KLineGP/guide/axes-and-formatting.html)).
- No built-in market data, no real-time feed or trading protocol and no runtime symbol switching in the CLI. The browser TUI demo exposes the same read-only application state through its own host bridge.

Related: [Capabilities](https://pengwow.github.io/KLineGP/guide/capabilities.html), [Getting Started](https://pengwow.github.io/KLineGP/guide/getting-started.html), [Overlays & Drawing](https://pengwow.github.io/KLineGP/guide/overlays.html), [Event Markers](https://pengwow.github.io/KLineGP/guide/markers.html), [Interaction & Hotkeys](https://pengwow.github.io/KLineGP/guide/interaction.html), [Versions & Compatibility](https://pengwow.github.io/KLineGP/guide/migration.html), [Web Demo](https://pengwow.github.io/KLineGP/guide/web-demo.html).

---

Source: https://pengwow.github.io/KLineGP/guide/terminal.html
