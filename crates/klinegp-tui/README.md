# klinegp-tui

Terminal rasterizer for `klinegp-core` scenes. It maps renderer-independent `Scene` primitives into a `ratatui_core::buffer::Buffer` and never creates a terminal, reads events, or touches files. Hosts can embed it in their own ratatui application.

## Dependencies

- `klinegp-core` (scene semantics)
- `ratatui-core = 0.1.2` (buffer/layout/style only; no crossterm backend)
- `unicode-width`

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

Exports: `render_scene`, `fill_buffer`, `to_plain_text`, `to_ansi`, `composite`, `quantize_color`, `ColorMode` (`truecolor`, `256`, `16`, `mono`), `RenderOptions`, `RenderStats`.

## Fidelity and known limits

- `Quad` fills become cell backgrounds. Narrow fills (under 8 cells wide, covering candle bodies, volume bars, and dots) snap to whole cells centred on their midpoint column so neighbouring bars never share a column; wider fills such as pane backgrounds keep fractional floor/ceil coverage. In `Mono` mode, non-background fills use redundant glyphs (`█` for cool colours, `▒` for warm colours) so candle bodies stay visible and up/down remain distinguishable without colour; a line drawn over a mono fill keeps that glyph, so a wick cannot erase a one-cell candle body.
- `Line`/`Polyline` use Unicode Braille sub-cells (2×4 per cell); line width collapses to one dot, anti-aliasing and rounded corners are not reproduced.
- One cell has a single foreground colour. The first Braille primitive that claims a cell owns that colour; later overlapping lines only add their dots, so a grid line keeps its grey when the current-price line crosses it instead of the whole cell being recoloured. Later `Quad`/`Text` primitives still replace the cell and release that ownership.
- `Text` maps one logical row per terminal row. Wide (CJK) characters occupy their display width; labels truncate at the clip edge and are counted as skipped when they do not start inside the clip.
- `to_plain_text` / `to_ansi` skip continuation cells of wide glyphs.
- The library does not implement mouse input, overlays, markers, dialogs, or real-time data; those are future stages.

## Verification

```sh
cargo test -p klinegp-tui
cargo clippy -p klinegp-tui --all-targets -- -D warnings
cargo fmt -p klinegp-tui -- --check
```

Unit tests cover quad/line/text rasterization, clipping and alpha, narrow-quad cell snapping without shared columns, dash rhythm and Braille cell colour ownership, colour quantization, invalid options, CJK width/truncation, mono redundant glyphs (including wick-over-body preservation), area offsets, and plain/ANSI output.
