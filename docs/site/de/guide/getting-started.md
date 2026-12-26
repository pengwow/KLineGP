---
title: Erste Schritte
description: KLineGP 0.1.0 installieren, die festgelegten Rust- und GPUI-Versionen abstimmen und die ersten Beispiele ausführen.
---

# Erste Schritte

KLineGP ist eine Rust-native K-Linien-Chart-Engine für Desktopanwendungen, die mit GPUI entwickelt werden. Sie ist eine Bibliothek, die Sie in Ihre eigene Anwendung einbetten: Der Host besitzt Fenster, Daten und Layout, während KLineGP die Chart-Ansicht, Indikatoren, Zeichenwerkzeuge und den Szenenaufbau liefert.

Der Workspace enthält drei Crates:

- `klinegp` — die einheitliche Fassade. Sie exportiert die Kern- und GPUI-Schichten erneut und bietet versionierte JSON-Persistenz für Overlays.
- `klinegp-core` — der reine Rechenkern: Daten, Koordinaten, Indikatoren, Zeichenwerkzeuge und Szenenaufbau. Er hat keine GPUI-Abhängigkeit und lässt sich eigenständig für Daten, Indikatoren und Szenenarbeit nutzen.
- `klinegp-gpui` — der Adapter für GPUI 0.3: Offscreen-Vorbereitung, Zeichnen (Painting), Text-Caching und Eingabeanpassung.

## Voraussetzungen

- **Rust 1.100.0** — Das Repository legt die Toolchain in [`rust-toolchain.toml`](https://github.com/pengwow/KLineGP/blob/main/rust-toolchain.toml) fest, verwendet edition 2024 und enthält rustfmt und clippy.
- **GPUI exakt 0.3.0** — Ein Host, der die Chart-Bibliothek direkt verwendet, muss dasselbe `gpui 0.3.0` wie `klinegp-gpui` verwenden; legen Sie es mit `gpui = "=0.3.0"` fest.
- **Eine Desktop-Sitzung** — Die Beispiele mit echtem Fenster setzen eine verfügbare Desktop-Sitzung voraus.

## Installation

KLineGP `0.1.0` ist unter Apache-2.0 auf [crates.io](https://crates.io/crates/klinegp) veröffentlicht. Fügen Sie die Fassade und die passende GPUI-Abhängigkeit zur `Cargo.toml` Ihres Hosts hinzu:

```toml
[dependencies]
klinegp = "0.1.0"
gpui = "=0.3.0"
```

Wenn Sie Daten, Indikatoren und Szenenaufbau ohne GPUI benötigen, hängen Sie ausschließlich von `klinegp-core` ab:

```toml
[dependencies]
klinegp-core = "0.1.0"
```

API-Referenz: [docs.rs/klinegp](https://docs.rs/klinegp) und [docs.rs/klinegp-core](https://docs.rs/klinegp-core). Versionshistorie: [CHANGELOG.md](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md).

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

- [`basic_candles`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs) — der Einstiegspunkt mit echtem Fenster; er bietet auch CLI-Modi wie `--crosshair-demo`, `--p6-demo --showcase`, `--zoom-check` und `--frame-bench`.
- [`loader_demo`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/loader_demo.rs) — Laden des Verlaufs und automatisches Nachladen älterer Seiten.
- [`realtime_feed`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/realtime_feed.rs) — Echtzeit-Ticks.
- [`p6_overlay_demo`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/p6_overlay_demo.rs) — Zeichnen und Bearbeiten von Overlays.
- [`custom_indicator`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs) — der kleinste ausführbare benutzerdefinierte Rust-Indikator, der zur Kompilierzeit eingebunden wird.

## Nächste Schritte

- [Einbettung](embedding.md) — `KLineChartView` in einen GPUI-Host einbinden, ein Layout wählen, Daten einspeisen sowie Ereignisse und Overlay-Persistenz anbinden.
- [Funktionen](capabilities.md) — Datenladen, Chartstile, Indikatoren, Overlays, Achsen, Ereignisse und die aktuellen Grenzen.
- [Web-Demo](web-demo.md) — die Browser-Vorschau und ihre lokale Ausführung.
- <a href="../../preview-web/" target="_blank" rel="noopener">Vollständige Web-Demo</a> — die vollständige Vorschau mit GPUI-Kopfzeile und eigenen Bedienelementen.
