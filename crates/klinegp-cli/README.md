# klinegp-cli

Command-line terminal chart for KLineGP, installed as the `klinegp` binary. It composes scenes with `klinegp-core::compose_chart_scene`, renders them through `klinegp-tui`, and owns the native terminal lifecycle, argument parsing, and crossterm keyboard loop. The platform-neutral state, input semantics, and data live in `klinegp-tui`'s optional `app` feature, which is also used by the browser WASM demo.

## Run

From the repository root:

```sh
cargo run -p klinegp-cli --release -- --help

# interactive (stdin and stdout must both be TTYs)
cargo run -p klinegp-cli --release --

# single frame
cargo run -p klinegp-cli --release -- --once --stats --cols 110 --rows 34
cargo run -p klinegp-cli --release -- --ansi --cols 110 --rows 34

# deterministic synthetic data
cargo run -p klinegp-cli --release -- --symbol ALPHA --period 4H --once

# CSV: ts,open,high,low,close[,volume] (ts in Unix milliseconds)
cargo run -p klinegp-cli --release -- --csv crates/klinegp-cli/examples/sample.csv --once
```

Binary path after building: `target/release/klinegp`.

## Options

| Option | Description |
| --- | --- |
| `--symbol <INDEX\|CODE>` | Synthetic symbol: `0`/`KLINE-DEMO`, `1`/`ALPHA`, `2`/`BETA` (default `0`) |
| `--period <1m\|5m\|15m\|30m\|1h\|4h\|d\|w\|M>` | Synthetic period (default `1h`); CSV defaults to `d` unless stated |
| `--csv <PATH>` | Read `ts,open,high,low,close[,volume]` rows instead of synthetic data |
| `--title <TEXT>` | Override the header title |
| `--color <truecolor\|256\|16\|mono>` | Output palette (default `truecolor`) |
| `--theme <dark\|light>` | Chart theme, independent of `--color` (default `dark`) |
| `--play` | Start synthetic playback in interactive mode; `--once`/`--ansi` still print only the initial frame |
| `--speed <1x\|4x\|16x>` | Synthetic playback speed (default `1x`) |
| `--once` / `--plain` | Render one plain-text frame and exit |
| `--ansi` | Render one ANSI-coloured frame and exit |
| `--cols <N>` / `--rows <N>` | Snapshot size (default `100x32`) |
| `--stats` | Print scene/render timings and rasterizer stats to stderr |
| `-h` / `--help` | Show help |

Without `--once` / `--ansi`, the app is interactive only when stdin and stdout are both terminals; otherwise it automatically renders a single plain-text frame.

## Input

`h`/`l` or `a`/`d` or left/right arrows pan; `+`/`=` zoom in and `-`/`_` zoom out in one-cell steps (bar pitch 2–8 cells); `f` follows the latest bar; `r` resets the viewport to the 2-cell default pitch (the shared app also restarts synthetic data); `q`, `Esc`, or `Ctrl-C` quits. `H`/`L`/`K`/`J` move the keyboard crosshair and `c` clears it. `Space` toggles playback, `s` cycles 1×/4×/16×, `p` cycles the period, and `t` toggles the dark/light theme.

Read-only mouse support is enabled in the interactive loop: moving shows the crosshair or a marker tooltip, a left click selects an overlay, and focus loss clears transient hover. There is no drag, wheel zoom, marker editing, or fixed detail card. `--play` and `--speed` apply only to synthetic data and are rejected with `--csv`.

All viewport changes go through `klinegp_core::ChartState::apply(Action::...)`. The app builds a two-pane layout (main chart + volume) with MA(20), MA(60), and VOL, using `SceneMetrics` adapted to terminal cells. It strips the GPUI-only clickable `Params` legend text before rendering.

Terminal charts stay on the character grid: the bar pitch is always a whole number of cells, default `2` and never below `2`, so every candle body and volume bar keeps at least a one-cell gap from its neighbour (at the 2-cell pitch the body is 1 cell wide). Zoom steps by one cell up to `8`. Before each frame the viewport is snapped so bar centres fall on cell centres whenever the clamp range permits; a wick is drawn inside its own body column rather than over a neighbour.

## Errors and limits

- Invalid arguments, unknown symbols/periods, unreadable or empty CSV files, and malformed rows print `error: ...` to stderr and exit with code `2`.
- Terminal initialization goes through `ratatui::try_init()`; the run loop restores the terminal on normal return and via ratatui's panic hook.
- Area smaller than 30×12 shows `terminal too small (need at least 30x12)` instead of drawing a chart.
- Current scope: the CLI maps pan/zoom/follow/reset, playback/speed/theme/period, keyboard crosshair, and read-only pointer hover/selection. The shared `TuiApp` also accepts host-driven `apply_tick`/`apply_bar`. Not supported: overlay or marker editing, parameter dialogs, fixed marker detail cards, per-marker keyboard navigation, drag/wheel editing, built-in real-time feeds, runtime symbol switching, and persisted settings.
- The crate is `publish = false` while the first-stage terminal API stabilizes.

## Verification

```sh
cargo test -p klinegp-cli
cargo clippy -p klinegp-cli --all-targets -- -D warnings
cargo fmt -p klinegp-cli -- --check
cargo tree -p klinegp-cli -i gpui   # must report no matching package
```

Unit tests cover CLI parsing and rejection, key mapping, CSV parsing and bad rows, deterministic synthetic bars, `ChartState` pan/zoom/follow/reset behaviour (whole-cell zoom steps, 2-cell default/minimum and reset), cell-centre bar alignment, candle-column separation (no merged neighbouring bodies), absence of cross-colour wick glyphs on candle bodies, small-area safety, determinism, and ANSI/plain output.
