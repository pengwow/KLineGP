---
title: Web Demo
description: Explore the KLineGP Web Demo and the homepage terminal controls for the embedded preview.
---

# Web Demo

The full Demo is at `/KLineGP/preview-web/`: a static, browser-based preview built from the same Rust/GPUI chart code as the library. Open the <a href="../preview-web/" target="_blank" rel="noopener">full Web Demo</a> in a new tab, or start it from the homepage terminal for a guided, embedded session.

## What you can explore

- **A four-pane Rust/GPUI chart** — interact with the main chart and its indicator panes, pan, zoom, and use the chart drawing tools.
- **Nine periods and multiple synthetic symbols** — switch among `1m`, `5m`, `15m`, `30m`, `1h`, `4h`, `1d`, `1w`, and `1M`, and among the synthetic `KLINE-DEMO`, `ALPHA`, and `BETA` symbols.
- **Indicators, including the compile-time Rust CHANNEL indicator** — choose MA, EMA, BOLL, VOL, MACD, RSI, KDJ, WR, and `CHANNEL`; the CHANNEL indicator is defined in Rust and compiled into the preview.
- **Tick playback and the latest-price line** — play synthetic ticks at 1×, 4×, or 16× and watch the latest-price line follow the latest close.
- **Synthetic order book and recent trades** — follow the simulated order book and recent trades beside the chart.
- **Synthetic example event markers** — the single-chart workbench displays host-owned example markers labelled "Example markers · not strategy signals". Hover a bubble for a summary card or click it to pin the detail card; they are synthetic illustrations, not strategy signals.
- **0.4 extension and style demos** — mount the shared indicator catalog (`CHANNEL` plus the STEPBAND step/band channel), restyle STEPBAND outputs, try the style panel v2 with custom hex colours, save and reload overlays (including the v1 upgrade path), use custom hotkeys (`b` / `Ctrl+L`) to cycle styles or clear unlocked drawings, and preview host-side big-number formatting and indicator snapshot export.
- **Controls and views** — switch the theme, export the current canvas as PNG, enter fullscreen, change the language, and open the separate Matrix view for browser-side performance observation.

## Requirements and data

The Demo is designed for desktop browsers and requires WebGPU or WebGL2. All market data is deterministic synthetic data generated for the preview: it is not a real market-data feed and not a real matching engine. The page needs no backend and no API key.

## Homepage terminal controls

On the homepage, the terminal drives an embedded copy of the Demo. The control deck uses these captions; the Chinese UI names are shown after the slash.

| Control | What it does |
| --- | --- |
| POWER / 电源 | Loads the embedded preview, cancels a pending start, or turns the terminal off; switching it back on opens a fresh session. |
| PLAY/PAUSE / 播放/暂停 | Sets the playback target for the embedded app. |
| THEME / 主题 | Switches only the preview between dark and light; it does not change the documentation theme. |
| TIME / 周期 | Cycles through 1m, 5m, 15m, 30m, 1h, 4h, 1d, 1w, and 1M. Changing the period preserves the current play state. |
| SPEED / 速度 | Cycles through 1×, 4×, and 16× and preserves the current play state. |
| RESET / 重置 | Restarts the data while preserving the current play state and retaining the current period, speed, and theme. |
| FULL DEMO / 完整 Demo | Opens the complete, unembedded Demo in a new tab. |

Readouts come from the real embedded app, not from optimistic local guesses, and each command waits for confirmation before the live controls settle. If startup or a command times out, the terminal shows the localized "Preview unavailable" error with **Retry** and **Open full demo** actions (Chinese: "预览不可用", **重试**, **打开完整 Demo**).

## Narrow screens and fallbacks

At widths below 960 px, or with a coarse pointer, the homepage uses a touch layout. It keeps the poster until Launch live preview is pressed, then loads the embedded preview on demand; large host controls below the screen handle play/pause, theme, period, speed and reset. The iframe keeps its fixed 1280 × 596 logical size and scales to fit, so touch input does not operate the chart inside the frame. Open the full Demo for direct chart interaction.

Desktop devices at 960 px and wider with a fine pointer keep the desktop control deck and direct iframe interaction. It still works without JavaScript: the page shows the poster and a direct link to the full Demo, and it never creates an iframe. Widths from 960 to 1180 px stay in one column; wider desktops use two columns.

## Embedded URL

The homepage embeds the preview at `/preview-web/?embed=1&lang=en|zh` (`en` for the English site, `zh` for Chinese), while the full Demo stays at `/preview-web/`. The embedded URL hides the preview header and forces Chart view. For build steps, embed behavior, and protocol details, see the [Web preview guide](https://github.com/pengwow/KLineGP/blob/main/demo/preview-web/README.md) for maintainers.
