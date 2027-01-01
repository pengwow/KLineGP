# klinegp-tui

Terminal rasterizer for `klinegp-core` scenes, with an optional platform-neutral terminal application layer. The default build maps renderer-independent `Scene` primitives into a `ratatui_core::buffer::Buffer` and never creates a terminal, reads events, or touches files. Hosts can embed it in their own ratatui application.

## Installation

```sh
cargo add klinegp-tui
```

## Dependencies

- `klinegp-core` (scene semantics)
- `ratatui-core = 0.1.2` (buffer/layout/style only; no crossterm backend)
- `unicode-width`

The optional `app` feature adds `web-time` on WebAssembly targets only.

The crate does **not** depend on GPUI, crossterm, or the full `ratatui` crate.

## API

```rust
use klinegp_core::Scene;
use klinegp_tui::{ColorMode, RenderOptions, render_scene};

fn draw(scene: &Scene, area: ratatui_core::layout::Rect, buffer: &mut ratatui_core::buffer::Buffer) {
    let options = RenderOptions::new(
        8.0, 16.0, ColorMode::TrueColor, klinegp_core::Color { r: 0, g: 0, b: 0, a: 255 }, klinegp_core::Color { r: 255, g: 255, b: 255, a: 255 },
    );
    let stats = render_scene(scene, area, buffer, &options);
    let _ = stats;
}
```

`CellMetrics` are expressed as virtual logical pixels per cell (`RenderOptions::cell_width` / `cell_height`); they define the conversion ratio, not real font metrics. Scenes are produced by `klinegp_core::compose_chart_scene`, so GPUI and terminal hosts share axes, indicators, legends, clipping and LOD semantics.

Exports: `render_scene`, `fill_buffer`, `to_plain_text`, `to_ansi`, `composite`, `quantize_color`, `ColorMode` (`truecolor`, `256`, `16`, `mono`), `RenderOptions`, `RenderStats`. With the `app` feature also `app`, `data`, `TuiApp`, `Input`, `PointerInput`, `PlaybackSpeed`, `ThemeMode`, `terminal_layout`, `terminal_scene`, `CELL_WIDTH`, `CELL_HEIGHT`, `MIN_BAR_CELLS`, and `DEFAULT_BAR_CELLS`.

## Application state (`app` feature)

Enable `features = ["app"]` to share the native CLI's platform-neutral state with another host. It stays backend-free: no crossterm, no timer, no terminal setup.

- `TuiApp`: synthetic/CSV data, indicators, `ChartState` viewport transitions, synthetic tick playback, keyboard/pointer crosshair, read-only host overlays and markers, and host-driven data updates.
- `Input`: semantic keyboard actions independent of crossterm or DOM events; `#[non_exhaustive]` so new actions can be added without breaking matches.
- `PointerInput`: read-only terminal-cell pointer actions (`Move`, `Click`, `Leave`) for hover and overlay selection.
- `terminal_layout` / `terminal_scene`: the two-pane terminal layout and title/footer adaptation.
- `data`: deterministic synthetic series, the tick feed matching the GPUI preview's synthetic semantics, and the native CSV loader.
- `TuiApp` exposes play/pause, `PlaybackSpeed` (1×/4×/16×), `ThemeMode`, period rebuilds, and `reset_session`. Reset and period changes restart the data and feed while preserving play state, speed, and theme. Hosts call `advance_tick` on their own timer (using `PlaybackSpeed::interval_ms`) and render when it reports a change.

Read-only analysis controls:

- Keyboard cursor keys (`H`/`L`/`K`/`J`, `c` in the CLI) move or clear the crosshair; legend values and the tooltip come from the shared scene.
- `replace_overlays`, `replace_markers`, `set_selected_overlay`, and `hovered_marker` carry host-owned data; the TUI only renders it and exposes hover/selection state. Markers with `detail` update hover state on pointer move (and clear the crosshair); no visible hover summary or fixed detail card is drawn.
- `handle_pointer(PointerInput)` maps terminal cells to the rendered frame: hover shows the crosshair, or updates marker hover state when over a marker with `detail`, a click selects an overlay, and leaving clears transient focus.
- `apply_tick` and `apply_bar` forward host updates to `Series`; a real change pauses synthetic playback, resyncs indicators, and clears stale crosshair and marker hover. Invalid updates leave state unchanged.

Native CLI playback controls live in `klinegp-cli`; the browser host lives in `demo/preview-tui-web`. The default build remains a pure `ratatui-core` rasterizer.

## Fidelity and known limits

- `Quad` fills become cell backgrounds. Narrow fills (under 8 cells wide, covering candle bodies, volume bars, and dots) snap to whole cells centred on their midpoint column so neighbouring bars never share a column; wider fills such as pane backgrounds keep fractional floor/ceil coverage. In `Mono` mode, non-background fills use redundant glyphs (`█` for cool colours, `▒` for warm colours) so candle bodies stay visible and up/down remain distinguishable without colour; a line drawn over a mono fill keeps that glyph, so a wick cannot erase a one-cell candle body.
- `Line`/`Polyline` use Unicode Braille sub-cells (2×4 per cell); line width collapses to one dot, anti-aliasing and rounded corners are not reproduced.
- One cell has a single foreground colour. The first Braille primitive that claims a cell owns that colour; later overlapping lines only add their dots, so a grid line keeps its grey when the current-price line crosses it instead of the whole cell being recoloured. Later `Quad`/`Text` primitives still replace the cell and release that ownership.
- `Text` maps one logical row per terminal row. Wide (CJK) characters occupy their display width; labels truncate at the clip edge and are counted as skipped when they do not start inside the clip.
- `to_plain_text` / `to_ansi` skip continuation cells of wide glyphs.
- The TUI is a read-only analysis renderer. Overlays and markers are owned and supplied by the host: there is no overlay creation, dragging, anchor or text editing, no parameter dialog, no fixed marker detail card or visible hover summary, no per-marker keyboard navigation, no drag or wheel editing, and no built-in real-time feed or persisted settings. Only pointer hover and click selection are mapped.

## Compatibility

- `Input` gained new variants in 0.6.0 and is `#[non_exhaustive]`; downstream `match` expressions need a wildcard arm. This is a pre-1.0 source-level change.
- `PointerInput` is a new public type; unknown coordinates and frames that have not been rendered are ignored without leaving stale focus.
- `--once` / `--ansi` default output remains byte-identical to 0.5.0; the new state, timer, and mouse capture do not alter snapshot paths.

## Verification

```sh
cargo test -p klinegp-tui
cargo test -p klinegp-tui --features app
cargo clippy -p klinegp-tui --all-targets -- -D warnings
cargo clippy -p klinegp-tui --features app --all-targets -- -D warnings
cargo check -p klinegp-tui --features app --target wasm32-unknown-unknown
cargo fmt -p klinegp-tui -- --check
```

Unit tests cover quad/line/text rasterization, clipping and alpha, narrow-quad cell snapping without shared columns, dash rhythm and Braille cell colour ownership, colour quantization, invalid options, CJK width/truncation, mono redundant glyphs (including wick-over-body preservation), area offsets, and plain/ANSI output. With `--features app` they also cover synthetic/CSV data, keyboard input, playback, theme, period switching, layout, and small-terminal safety.
