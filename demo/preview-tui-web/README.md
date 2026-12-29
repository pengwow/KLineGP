# KLineGP Browser TUI Demo

This demo runs the existing terminal chart application in a browser through WebAssembly. It reuses `klinegp-tui` with its `app` feature (the platform-neutral `TuiApp` state, `Input` semantics, and data extracted from the native CLI) plus its rasterizer (Scene → ratatui Buffer → ANSI). The browser page owns the canvas and keyboard adapter; no native terminal, crossterm, or backend is involved.

The page renders the ANSI frame into a fixed character grid on a Canvas. Braille cells are drawn as 2×4 dots instead of relying on browser font fallback. The WASM bundle is about 577 KB (release, `data-wasm-opt="0"`); the native CLI binary and GPUI Web preview are untouched.

## Run standalone

```sh
cd demo/preview-tui-web
trunk serve --release --offline
# open http://127.0.0.1:8081/
```

Controls: `Space` play/pause; `s` cycles 1× → 4× → 16×; `p` cycles 1m/5m/15m/30m/1h/4h/1d/1w/1M; `t` toggles dark/light; `h`/`l` or `a`/`d` or left/right arrows pan; `+`/`=` and `-`/`_` zoom by one cell; `f` follows the latest bar; `r` resets data and viewport while keeping the current play/pause, speed, theme, and period; `q` or `Esc` ends the session (in the homepage TV, `q` powers it off). Click the terminal once to give it keyboard focus.

The standalone page starts paused. The homepage TV sends `setPlaying` after `ready` and starts the session playing, matching the GPUI preview. Ticks use the same deterministic 16-ticks-per-bar feed as the GPUI preview and advance at 500/125/31 ms for 1×/4×/16×; a reset restarts that feed while preserving the playback settings.

## Build for the merged docs site

```sh
cd demo/preview-tui-web
CARGO_NET_OFFLINE=true trunk build --release --offline --public-url /KLineGP/preview-tui/
```

The output is `dist/`. The docs homepage TV shows the GPUI/TUI mode switch by default; the Pages workflow builds both previews and merges them into the same site. In the demo, choose **TUI** and press **Launch TUI demo** (or open the homepage with `?mode=tui` to start in TUI mode before powering on).

Local merged preview (build both previews, then assemble into `_site`):

```sh
npm --prefix docs/site run docs:build
(cd demo/preview-web && trunk build --release --public-url /KLineGP/preview-web/)
(cd demo/preview-tui-web && trunk build --release --public-url /KLineGP/preview-tui/)
npm --prefix docs/site run assemble
PORT=4174 SITE_ROOT="$PWD/_site" node docs/site/tests/serve-merged.mjs
# open http://127.0.0.1:4174/KLineGP/?mode=tui
```

The `--public-url` values must match the merged paths (`/KLineGP/preview-web/` and `/KLineGP/preview-tui/`); `dist` is ignored and not checked in.

## Host protocol

The embedded page speaks `klinegp-tui` v1. It posts a strict `ready` or `state` envelope with `{ playing, theme, period, speed }`, plus `quit` and `error` messages. The host sends request-id commands `setPlaying`, `setTheme`, `setPeriod`, `setSpeed`, and `reset`; the page replies with its authoritative post-command snapshot. The host bridge validates every field before updating its controls.

## Scope and known limits

- The browser session uses the same `TuiApp`/`render` code as the native CLI, but not crossterm or a real TTY.
- It uses the synthetic `KLINE-DEMO` series by default (1h, truecolor) with the CLI's MA(20)/MA(60)/VOL panes; all nine periods are available.
- Playback is synthetic tick simulation, not a real-market feed. Runtime symbol changes, mouse input, overlays, and dialogs remain out of scope.
- Touch layouts expose the same playback, theme, period, and reset controls; panning, zooming, and follow still require a physical keyboard.
- The docs homepage TV shows the GPUI/TUI mode switch by default after hydration; the Pages workflow builds and deploys both previews. Without JavaScript the server-rendered page keeps only the static poster and launch link.

## Debug hook

`window.__klinegpTui` exposes `ready`, `frame`, `dimensions`, `state`, and `key(key, ctrl)` for the browser acceptance checks. It is not UI.
