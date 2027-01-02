---
name: klinegp
description: "Use when writing, reviewing or debugging Rust code that embeds KLineGP (GPUI 0.3 K-line chart library: ChartHost, KLineChartView, Series/DataLoader, indicators, overlays, markers, events, theming, axes) or klinegp-agg trade-tick aggregation, or when facing KLineGP build errors or missing APIs."
---

# KLineGP Skill

## Iron Law

NO UNVERIFIED KLineGP SYMBOL — READ THE MATCHING references/<slug>.md BEFORE WRITING CODE

Violating the letter of this rule is violating the spirit of this rule.

Every KLineGP type, method, field, enum variant, default and error variant in code you write must be backed by a file in `references/`. If no focused reference exists, read `references/api-view.md`, `references/api-types.md` or `references/api-config.md` before continuing. Never reconstruct KLineGP APIs from memory or from other charting libraries.

## Version facts

- KLineGP version: `0.10.0`
- Toolchain: `Rust 1.101.0`, `edition 2024` (pinned in `rust-toolchain.toml`)
- GPUI: `gpui = "=0.3.0"` — exact pin, must match `klinegp-gpui`
- Crates: `klinegp` (facade), `klinegp-core` (no GPUI dependency), `klinegp-gpui` (GPUI adapter), `klinegp-tui` (terminal renderer), `klinegp-cli` (`klinegp` terminal binary), `klinegp-agg` (tick-to-OHLCV aggregation, no GPUI dependency)

## Task routing

Read the listed files before editing. Every path is `references/<slug>.md`.

| Task | Read first |
|---|---|
| Install the crate, match toolchain and GPUI versions, run examples | `references/getting-started.md`, `references/environment.md` |
| Mount the chart entity in a GPUI window | `references/embedding.md` |
| Feed bars and ticks, `DataLoader` paging, symbol/period switching | `references/data-integration.md`, `references/examples.md` |
| Check the supported feature surface and global boundaries | `references/capabilities.md` |
| Chart styles, panes and layouts | `references/charts.md` |
| Built-in indicators, legend toggles, parameter dialogs | `references/indicators.md` |
| Compile-time custom indicators | `references/custom-indicators.md` |
| Drawing tools, overlay styling, `overlay_store` persistence and workspace snapshots | `references/overlays.md`, `references/api-view.md` |
| Y axes, price scale modes, tick and tooltip formatting, chart time zones and IANA/DST | `references/axes-and-formatting.md` |
| Subscribe to `ChartEvent` state changes | `references/events.md` |
| Read-only event markers on any pane, shapes, statistics and `marker_store` | `references/markers.md` |
| Themes, overrides, locales and font settings | `references/theming.md` |
| Mouse, keyboard and hotkey interaction | `references/interaction.md` |
| Terminal TUI renderer, read-only pointer hover and host-driven updates | `references/terminal.md` |
| Aggregate trade ticks into multi-period OHLCV bars, seed history and handle issues | `references/aggregation.md` |
| Look up a `KLineChartView` method or setter | `references/api-view.md` |
| Look up a `ChartConfig` field or default value | `references/api-config.md` |
| Look up a data, overlay, marker, axis or event type | `references/api-types.md` |
| Diagnose a validation or build error type | `references/errors.md` |
| Performance budgets, LOD tiers and regression gates | `references/performance.md` |
| Browser demo and embedded mode | `references/web-demo.md` |
| Common pitfalls and troubleshooting | `references/faq.md` |
| Version differences and SemVer policy | `references/migration.md` |
| Build, test, benchmark and docs commands | `references/local-development.md` |

## Minimal verified patterns

### Cargo.toml — see `references/getting-started.md`

```toml
[dependencies]
klinegp = "0.10.0"
gpui = "=0.3.0"
```

### Host mount — see `references/embedding.md`

```rust
use gpui::{Context, Entity, Render, Window, div, prelude::*};
use klinegp::{ChartConfig, KLineChartView, Series, Theme};

struct ChartHost {
    chart: Entity<KLineChartView>,
}

impl ChartHost {
    fn new(series: Series, cx: &mut Context<Self>) -> Self {
        let chart = cx.new(|cx| {
            KLineChartView::new(
                series,
                ChartConfig::single_pane(),
                Theme::dark(),
                cx,
            )
        });
        Self { chart }
    }
}

impl Render for ChartHost {
    fn render(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div().size_full().child(self.chart.clone())
    }
}
```

`ChartConfig::default()` builds the four-pane analysis layout; `ChartConfig::single_pane()` keeps defaults but uses one main pane with no indicators. All 25 fields, including `time_zone`, are listed in `references/api-config.md`.

### Series, `set_data` and `push_tick` — see `references/data-integration.md`, `references/examples.md`

```rust
// Build from closed bars: atomic, any invalid bar fails the whole call.
let series = Series::from_closed("DEMO", Period::Min1, bars).expect("valid bars");

// Or start empty, swap in loaded data, then apply live ticks.
let series = Series::new("DEMO", Period::Min1);
view.set_data(loaded_series, cx);
let outcome = view.push_tick(tick)?; // marks the view dirty only
cx.notify(); // the host triggers the repaint
```

`push_tick` never calls `cx.notify()`; the host must notify after applying ticks.

### `DataLoader` — see `references/data-integration.md`

```rust
use std::sync::Arc;
use klinegp_core::Bar;
use klinegp_core::loader::{BoxFuture, DataLoader, LoadError, LoadRequest, LoadResponse};

struct StaticLoader {
    bars: Vec<Bar>,
}

impl DataLoader for StaticLoader {
    fn load(&self, req: LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>> {
        // Clone owned data before Box::pin: the future is 'static and cannot borrow &self.
        let mut bars = self.bars.clone();
        let limit = req.limit;
        let has_more_older = req.before_ts.is_some();
        Box::pin(async move {
            bars.truncate(limit);
            Ok(LoadResponse::new(bars, has_more_older))
        })
    }
}

view.set_loader(Arc::new(StaticLoader { bars }));
view.load_latest(cx);
```

Do not call `DataLoader::load` yourself and push bars into `Series`; let the view drive requests and apply responses through `apply_load_result`.

### Tick aggregation (`klinegp-agg`) — see `references/aggregation.md`

```rust
use klinegp_agg::{AggregationConfig, TickAggregator, TradeTick};
use klinegp_core::{Bar, Period};

let mut agg = TickAggregator::new(AggregationConfig::new([Period::Min1, Period::Min5]))
    .expect("valid periods");
agg.seed(
    Period::Min5,
    &[Bar {
        ts: 1_704_188_100_000, // 2024-01-02T09:35:00Z, aligned to a Min5 bucket
        open: 100.5,
        high: 102.0,
        low: 100.0,
        close: 101.5,
        volume: 120.0,
    }],
)
.expect("aligned seed bars");
let batch = agg.push(TradeTick {
    ts_ms: 1_704_188_400_000, // 2024-01-02T09:40:00Z, opens a new Min5 bucket
    price: 102.0,
    volume: 10.0,
    turnover: None, // falls back to price * volume
});
assert_eq!(batch.updates.len(), 2);
```

`seed` is allowed only before the first `push` and once per period; an ignored tick still starts the aggregator. `push` checks fields, session, duplicate, then out-of-order/closed bucket, and any ignored tick leaves state untouched. `AggregationConfig::new(periods)` defaults to UTC with no session; `with_timezone` and `with_session` configure calendar buckets and tick filtering.

## Excuses to reject

| Thought | Reality |
|---|---|
| "I remember how another charting library names this method." | Different API surface. Open `references/api-view.md` and copy the verified signature. |
| "This snippet will probably compile." | Compare it line by line with `references/embedding.md`; do not guess imports or lifetimes. |
| "I'll fill the missing `ChartConfig` field from memory." | `references/api-config.md` lists all 25 fields and defaults. Read it. |
| "Quick fix now, read the references later." | Quick fixes with unverified symbols turn into build errors and wrong data. Read first. |
| "The compiler error is obvious, I'll add a method to silence it." | Look the error up in `references/errors.md`; never invent APIs to make the build pass. |
| "The user is in a hurry, so skip the reference." | Urgency does not make unverified symbols compile. Read the matching reference. |

## Verification before completion

Before claiming a KLineGP task is done:

1. Run `cargo check`.
2. Run relevant tests:
   - `cargo test --workspace --all-targets`
   - `cargo test -p klinegp-gpui --features gpui-test-support --tests`
3. Confirm the host manifest pins `gpui = "=0.3.0"` and the toolchain matches `1.101.0` (`rust-toolchain.toml`).
4. Map any remaining validation or build errors to `references/errors.md`.

## Boundaries

- Documentation and references describe version `0.10.0`; signatures follow docs.rs and the references. For version differences see `references/migration.md`.
- KLineGP ships no market-data feed, network client or matching engine. The host supplies market data, calls the loader, tick-push and bar-push APIs, and may implement `DataLoader::subscribe`; the view can then manage the real-time subscription session automatically. Demo data is deterministic synthetic data.
- Indicators are compile-time Rust only; there is no script/DSL engine or hot reload.
- Custom overlay registration is unavailable; `export_svg` produces scene-level SVG only.
- Time labels, crosshair bubbles, tooltip times and suffixes use a chart-level `ChartTimeZone` resolved at each timestamp: set `ChartConfig.time_zone`, call `view.set_time_zone(zone, cx)` in GPUI or `TuiApp::set_time_zone(zone)` in the TUI. Fixed UTC offsets work by default; IANA zones and daylight saving time require the opt-in `iana-timezone` feature (or a host `TimeZoneResolver`), and a DST fall-back can repeat a local label. Neither renderer adds an interactive time zone selector or CLI flag, and `Bar.ts` stays UTC milliseconds. See `references/axes-and-formatting.md` and `references/api-view.md`.
- Workspace snapshots use versioned `workspace_store` v2 JSON (v1 still reads and is written back as v2); `capture_workspace(&view)` returns `Result<WorkspaceEnvelope, WorkspaceError>`, and custom resolvers fail with `WorkspaceError::UnsupportedTimeZone`.
- Tick aggregation lives in the separate headless `klinegp-agg` crate: no built-in trading calendar or holidays, no network feed, no persistence and no `Series` writes. `TradingSession` only filters tick timestamps, `Day1` is a fixed 24-hour UTC bucket, and IANA/DST calendar buckets need the optional `iana-timezone` feature; turnover is non-negative and non-NaN but extreme finite inputs can overflow to `+inf`. See `references/aggregation.md`.
