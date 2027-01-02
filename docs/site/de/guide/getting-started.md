---
title: Erste Schritte
description: KLineGP installieren, die festgelegten Rust- und GPUI-Versionen abstimmen, das erste Fenster oder Terminal-Chart erstellen und die Beispiele ansehen.
---

# Erste Schritte

KLineGP ist eine hochleistungsfähige Rust-native Finanz-Chart-Engine mit GPUI- und Terminal-TUI-Renderern. Sie ist eine Bibliothek, die Sie in Ihre eigene Anwendung einbetten: Der Host besitzt Fenster oder Terminal, Daten und Layout, während KLineGP die Chart-Ansicht, Indikatoren, Zeichenwerkzeuge und den Szenenaufbau liefert.

Der Workspace enthält sechs Crates:

- `klinegp` — die einheitliche Fassade. Sie exportiert die Kern- und GPUI-Schichten erneut und bietet versionierte JSON-Persistenz für Overlays.
- `klinegp-core` — der reine Rechenkern: Daten, Koordinaten, Indikatoren, Zeichenwerkzeuge und Szenenaufbau. Er hat keine GPUI-Abhängigkeit und lässt sich eigenständig für Daten, Indikatoren und Szenenarbeit nutzen.
- `klinegp-agg` — das eigenständige Crate für die Tick-zu-OHLCV-Aggregation: `TradeTick`-Eingabe, mehrperiodige `Period`-Buckets, optionale Kalendergrenzen mit Zeitzonen/DST und geseedeter Verlauf. Es hängt nur von `klinegp-core` ab und hat keine GPUI-, TUI- oder Netzwerkabhängigkeit; siehe [Tick-Aggregation](aggregation.md).
- `klinegp-gpui` — der Adapter für GPUI 0.3: Offscreen-Vorbereitung, Zeichnen (Painting), Text-Caching und Eingabeanpassung.
- `klinegp-tui` — der ratatui-Rasterizer für gemeinsame Core-Szenen, mit truecolor/256/16/mono-Paletten und Braille-Subzell-Geometrie; das optionale `app`-Feature liefert plattformneutralen Terminalzustand, Tastaturaktionen und synthetische Tick-Wiedergabe für natives CLI und Browser-Demo.
- `klinegp-cli` — die native Terminal-Schleife, installiert als `klinegp`-Binary, mit CSV-/Synthetic-Eingabe und `--once` / `--ansi`-Snapshots.

## Voraussetzungen

- **Rust 1.101.0** — Das Repository legt die Toolchain in [`rust-toolchain.toml`](https://github.com/pengwow/KLineGP/blob/main/rust-toolchain.toml) fest, verwendet edition 2024 und enthält rustfmt und clippy.
- **GPUI exakt 0.3.0** — Ein Host, der die Chart-Bibliothek direkt verwendet, muss dasselbe `gpui 0.3.0` wie `klinegp-gpui` verwenden; legen Sie es mit `gpui = "=0.3.0"` fest.
- **Eine Desktop-Sitzung** — Die Beispiele mit echtem Fenster setzen eine verfügbare Desktop-Sitzung voraus.

## Installation

KLineGP ist unter Apache-2.0 auf [crates.io](https://crates.io/crates/klinegp) veröffentlicht. Fügen Sie die Fassade und die passende GPUI-Abhängigkeit zur `Cargo.toml` Ihres Hosts hinzu:

```toml
[dependencies]
klinegp = "0.10.0"
gpui = "=0.3.0"
```

Wenn Sie Daten, Indikatoren und Szenenaufbau ohne GPUI benötigen, hängen Sie ausschließlich von `klinegp-core` ab:

```toml
[dependencies]
klinegp-core = "0.10.0"
```

Für die Tick-zu-OHLCV-Aggregation unabhängig von den Renderern hängen Sie von `klinegp-agg = "0.10.0"` ab; aktivieren Sie dessen Feature `iana-timezone`, wenn Kalender-Buckets IANA-Zonen und DST-Regeln folgen sollen. Siehe [Tick-Aggregation](aggregation.md).

API-Referenz: [docs.rs/klinegp](https://docs.rs/klinegp), [docs.rs/klinegp-core](https://docs.rs/klinegp-core) und [docs.rs/klinegp-agg](https://docs.rs/klinegp-agg). Versionshistorie: [CHANGELOG.md](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md).

## Das erste Fenster

Ein minimaler Host baut eine `Series` aus wenigen gültigen `Bar`-Werten, erstellt den Chart innerhalb von `gpui_platform::application()` und hängt ihn in eine Host-Entity ein, die `Render` implementiert. Die Zeitstempel der Bars sind UTC-Millisekunden und steigen streng an; jeder Bar muss `high >= max(open, close)`, `low <= min(open, close)` und `volume >= 0` erfüllen:

```rust
use gpui::{
    Bounds, Context, Entity, Render, Window, WindowBounds, WindowOptions, div, prelude::*, px, size,
};
use klinegp_core::{Bar, Period, Series, Theme};
use klinegp_gpui::{ChartConfig, KLineChartView};

struct ChartHost {
    chart: Entity<KLineChartView>,
}

impl Render for ChartHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.chart.clone())
    }
}

fn main() {
    // ts in UTC milliseconds, strictly increasing; high >= max(open, close), low <= min(open, close), volume >= 0.
    let bars = [
        Bar { ts: 1_704_067_200_000, open: 100.0, high: 101.2, low: 99.4, close: 100.8, volume: 1_200.0 },
        Bar { ts: 1_704_067_260_000, open: 100.8, high: 102.0, low: 100.1, close: 101.5, volume: 980.0 },
        Bar { ts: 1_704_067_320_000, open: 101.5, high: 101.9, low: 100.6, close: 101.0, volume: 1_450.0 },
    ];
    let series = Series::from_closed("DEMO", Period::Min1, bars).expect("valid bars");

    gpui_platform::application().run(move |cx| {
        let bounds = Bounds::centered(None, size(px(960.0), px(600.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |_window, cx| {
                // Hand the series and single-pane config to the view and mount it in the Render host.
                let chart = cx.new(|cx| {
                    KLineChartView::new(series, ChartConfig::single_pane(), Theme::dark(), cx)
                });
                cx.new(|_cx| ChartHost { chart })
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
```

Ein echtes natives Fenster benötigt außerdem `gpui_platform` in derselben Version mit den Features der Beispiele: `gpui_platform = { version = "=0.3.0", default-features = false, features = ["font-kit", "wayland", "runtime_shaders", "x11", "multithreaded"] }`. Die Beispiele in `klinegp-gpui` importieren aus `klinegp_core` und `klinegp_gpui`; ein Host, der von der Fassade `klinegp` abhängt, importiert dieselben Typen aus `klinegp`. Den vollständigen Einstiegspunkt mit echtem Fenster (Titelleiste, synthetische Daten und CLI-Modi) finden Sie in [`basic_candles`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs); starten Sie ihn mit `cargo run --release -p klinegp-gpui --example basic_candles`.

## Bauen und testen

Führen Sie im Wurzelverzeichnis des Repositorys aus:

```sh
# Compile checks and full tests
cargo check --workspace
cargo test --workspace --all-targets

# Full test suite with GPUI test support
cargo test -p klinegp-gpui --features gpui-test-support --tests

# Run a real-window example
cargo run --release -p klinegp-gpui --example basic_candles
```

## Beispiele

Ausführbare Beispiele liegen unter `crates/klinegp-gpui/examples/`. Starten Sie jedes davon mit `cargo run --release -p klinegp-gpui --example <name>`; im vorherigen Abschnitt wird `basic_candles` ausgeführt.

| Beispiel | Zweck | Befehl |
| --- | --- | --- |
| [`basic_candles`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs) | Einstiegspunkt mit echtem Fenster; bietet außerdem Modi wie `--crosshair-demo`, `--p6-demo --showcase`, `--zoom-check` und `--frame-bench`. | `cargo run --release -p klinegp-gpui --example basic_candles` |
| [`loader_demo`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/loader_demo.rs) | Asynchrones Laden des Verlaufs, automatisches Nachladen älterer Seiten und Wiederholung nach Fehlern. | `cargo run --release -p klinegp-gpui --example loader_demo` |
| [`realtime_feed`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/realtime_feed.rs) | Echtzeit-Tick-Push. | `cargo run --release -p klinegp-gpui --example realtime_feed` |
| [`p6_overlay_demo`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p6_overlay_demo.rs) | Zeichnen und Bearbeiten von Overlays. | `cargo run --release -p klinegp-gpui --example p6_overlay_demo` |
| [`custom_indicator`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs) | Kleinster benutzerdefinierter Rust-Indikator zur Kompilierzeit. | `cargo run --release -p klinegp-gpui --example custom_indicator` |
| [`p0_spike`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p0_spike.rs) | Ursprünglicher Prototyp und Validierung. | `cargo run --release -p klinegp-gpui --example p0_spike` |
| [`p7_bench`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p7_bench.rs) | Offline-Benchmark für den Szenenaufbau im reinen Kern. | `cargo run --release -p klinegp-gpui --example p7_bench` |
| [`p8_scale_bench`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p8_scale_bench.rs) | Workload-Beispiel im 100k-Maßstab. | `cargo run --release -p klinegp-gpui --example p8_scale_bench` |
| [`p10_fullview_bench`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p10_fullview_bench.rs) | Benchmark für die 1M-Vollansicht. | `cargo run --release -p klinegp-gpui --example p10_fullview_bench` |
| [`p17b_workloads`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p17b_workloads.rs) | Beispiel zu den ergänzenden Workload-Skripten. | `cargo run --release -p klinegp-gpui --example p17b_workloads` |

## Nächste Schritte

- [Einbettung](embedding.md) — `KLineChartView` in einen GPUI-Host einbinden, ein Layout wählen, Daten einspeisen sowie Ereignisse und Overlay-Persistenz anbinden.
- [Datenanbindung](data-integration.md) — den Chart mit `Series`, `DataLoader` und `Tick` speisen, Ticks pushen und Symbol oder Zeitraum wechseln.
- [Eigene Indikatoren](custom-indicators.md) — benutzerdefinierte Rust-Indikatoren zur Kompilierzeit implementieren, registrieren und konfigurieren.
- [Funktionen](capabilities.md) — Datenladen, Chartstile, Indikatoren, Overlays, Achsen, Ereignisse und die aktuellen Grenzen.
- [Web-Demo](web-demo.md) — die Browser-Vorschau und ihre lokale Ausführung.
- <a href="../../preview-web/" target="_blank" rel="noopener">Vollständige Web-Demo</a> — die vollständige Vorschau mit GPUI-Kopfzeile und eigenen Bedienelementen.
