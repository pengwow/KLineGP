# klinegp-tui-app

Platform-neutral terminal chart state shared by the native `klinegp` CLI and browser WASM demos.

- `TuiApp`: synthetic/CSV data, indicators, `ChartState` viewport transitions, and synthetic tick playback.
- `Input`: semantic keyboard actions independent of crossterm or DOM events.
- `terminal_layout` / `terminal_scene`: the two-pane terminal layout and title/footer adaptation.
- `data`: deterministic synthetic series, the tick feed matching the GPUI preview's synthetic semantics, and the native CSV loader.

`TuiApp` exposes play/pause, `PlaybackSpeed` (1×/4×/16×), `ThemeMode`, period rebuilds, and `reset_session`. Reset and period changes restart the data and feed while preserving play state, speed, and theme. Hosts call `advance_tick` on their own timer (using `PlaybackSpeed::interval_ms`) and render when it reports a change; the crate owns no timer. Native CLI playback controls and the browser host live in `klinegp-cli` and `demo/preview-tui-web` respectively.

## Verification

```sh
cargo test -p klinegp-tui-app
cargo check -p klinegp-tui-app --target wasm32-unknown-unknown
```
