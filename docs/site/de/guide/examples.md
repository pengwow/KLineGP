---
title: Beispiele & Rezepte
description: Index ausführbarer Beispiele und kopierbare Rezepte für Datenladen, Overlays, eigene Indikatoren, Ereignisse, Theming und SVG-Export.
---

# Beispiele & Rezepte

Diese Seite indexiert die ausführbaren Beispiele im Repository und sammelt kurze, kopierbare Rezepte für häufige Host-Aufgaben. Beispiele liegen unter `crates/klinegp-gpui/examples/` und werden meist mit `cargo run --release -p klinegp-gpui --example <name>` gestartet (für Entwicklung und Debugging `--release` weglassen). Sie laufen vollständig auf deterministischen synthetischen Daten; keines verbindet sich mit einem Marktfeed oder implementiert ein Handelsendgerät.

## Beispielindex

| Beispiel | Was es zeigt | Häufige Flags und Hinweise |
|---|---|---|
| `basic_candles` | Einstiegspunkt für das echte Fenster mit 100.000 synthetischen Ein-Minuten-Balken. | Unterstützt `--crosshair-demo`, `--p6-demo --showcase`, `--zoom-check`, `--frame-bench` (P8-Echtfenster-Frame-Gate) und weitere Modi. |
| `loader_demo` | Asynchrones Laden von Historie mit `DataLoader`, automatisches Paging und Wiederholung nach Fehlern. | `--delay-ms`, `--run-secs`, `--auto-retry`. |
| `realtime_feed` | Echtzeit-Tick-Pushes mit 100 tick/s synthetischer Daten. | `--duration-secs`, `--ticks-per-sec`. |
| `p6_overlay_demo` | Zeichnen und Bearbeiten von Overlays. | `basic_candles --p6-demo --showcase` ist die Showcase-Kombination. |
| `custom_indicator` | Kleinster eigener Indikator zur Compile-Zeit (`HighLowChannelDef` / `CHANNEL`, Standardfenster 20, Bereich 2–240). | `cargo run -p klinegp-gpui --example custom_indicator`. |
| `p0_spike` | Eigenständige frühe GPUI-Sonde für 100.000 synthetische Kerzen; ruft die öffentliche Bibliotheks-API nicht auf und ist kein Produktionscode. | `--autodrive`, `--probes`. |
| `p7_bench` | Offline-Benchmark für reine Kern-Szenenkonstruktion (P7). | `--json`, `--write-baseline`, `--baseline`. |
| `p8_scale_bench` | Headless-Szenen-Stressprobe mit 1M Balken (nicht in CI-Gates eingebunden). | `--json`, `--write-baseline`, optional `--baseline`. |
| `p10_fullview_bench` | Benchmark der Frame-Arbeit für 1M Balken in der Vollansicht (P10). | `--present-probe` erfordert das Feature `p17-present-probe`. |
| `p17b_workloads` | Ergänzende Echtfenster-Workloads: Zoom, Echtzeit und breit. | `--workload` mit `zoom`, `realtime` oder `wide`. |
| `realtime_subscription` | Echtfenster-Demo für `DataLoader::subscribe` nach `set_loader` + `load_latest`, `RealtimeUpdate::Bar`-Updates, `stop_realtime` sowie `RealtimeStatusChanged`-Übergänge über `subscribe_chart_events`. | `--run-secs`, `--interval-ms`; beendet sich nach wenigen Sekunden selbst. |
| `showcase_0_3` | Rundgang durch die 0.3-Host-Funktionen im Echtfenster: eigenes `Period` (`PeriodSpec`/`PeriodUnit`), Tick-Abo mit `restart_realtime`/`stop_realtime`, `SymbolMeta` über `set_symbol_meta`, `create_overlay`/`remove_overlay`, `create_indicator_pane` samt Höhe/Maximieren/Entfernen von Bereichen, Zoom-/Scroll-Schalter, `push_bar` und Ereigniszähler für `RealtimeStatusChanged`, `PanesChanged`, `ViewportAction`, `CandleBarClicked` und `PaneDividerDragged`. | Beendet sich nach etwa fünf Sekunden selbst und gibt `[showcase-0.3]`-Logs aus. Kein Netzwerkzugriff. |
| `custom_extensions_0_4` | Zwei `KLineChartView`s mit einem gemeinsamen `IndicatorCatalog`: Stile pro Ausgabe, `Step`/`Band`-Zeichnung, Indikator-Snapshots, eigene Tastenkürzel-Ereignisse, Overlay-Massenfilterung und Großzahlformatierung. | `cargo run -p klinegp-gpui --example custom_extensions_0_4`; nutzt eingebaute synthetische Daten; vor `b` / `Ctrl+C` erst ein Diagramm fokussieren. |

Der P8-Regressionsgate führt den Echtfenster-Workload `basic_candles --frame-bench` aus; `p8_scale_bench` ist eine separate Headless-Szenen-Stressprobe mit 1M Balken und nicht in die CI-Gates eingebunden.

## Rezepte

Die folgenden Snippets sind Skizzen für die Host-Seite: `view` ist eine mit einem `ChartConfig` in einer GPUI-Entität erstellte `KLineChartView`, `cx` ist ihr Kontext, und `loaded_series` / `tick` sind illustrative Variablen. Die Signaturen entsprechen dem Crate-Quellcode; die vollständige Datensemantik steht in [Datenanbindung](data-integration.md).

### 1. Start mit leerer Serie, Dateninjektion und Ticks

```rust
let series = Series::new("DEMO", Period::Min1);
// Create the view from an empty Series; replace it when data arrives.
view.set_data(loaded_series, cx);
// Realtime tick: a valid update only marks the view dirty and never calls cx.notify();
// the host triggers the redraw after applying the tick.
let outcome = view.push_tick(tick)?;
cx.notify();
```

`Series::new("DEMO", Period::Min1)` erstellt eine leere Serie, `set_data` tauscht die geladene Serie ein, und `tick` ist ein `Tick`-Wert. `push_tick` liefert `Result<TickOutcome, SeriesError>`; gültige Aktualisierungen markieren die Ansicht nur als schmutzig (dirty), sodass der Host nach dem Anwenden des Ticks `cx.notify()` aufruft.

### 2. Overlays speichern und wiederherstellen

```rust
let json = serialize_overlays(view.overlays()).expect("valid overlays");
let restored = deserialize_overlays(&json).expect("v2 envelope");
view.replace_overlays(restored, cx).expect("valid overlays");
```

`serialize_overlays` und `deserialize_overlays` stammen aus der `overlay_store`-Fassade (vom `klinegp`-Crate reexportiert) und verpacken die Liste in ein versioniertes Dokument mit `OVERLAY_FORMAT_VERSION = 2`. `serialize_overlays` schreibt v2; `deserialize_overlays` akzeptiert die Versionen `1` und `2` (`1..=2`) und hebt v1-Daten beim nächsten Speichern auf v2. `replace_overlays` validiert die gesamte Liste vor dem Ersetzen, sodass ein ungültiger Envelope oder ein ungültiges Overlay den aktuellen Chartzustand unverändert lässt.

### 3. Eigenen Indikator registrieren und erstellen

```rust
view.register_indicator(Arc::new(HighLowChannelDef))
    .expect("valid custom indicator definition");
let id = view
    .create_registered_indicator(
        PaneId(0),
        CustomIndicatorKey::new("example.high-low-channel", [20.0]),
        cx,
    )
    .expect("registered indicator");
```

`register_indicator` speichert die Definition in der Registry dieser Ansicht und lehnt doppelte IDs oder ungültige Metadaten ab; `create_registered_indicator` baut eine Instanz im angegebenen Bereich und liefert ihre `IndicatorId`. Die Implementierung von `HighLowChannelDef` zeigen [Eigene Indikatoren](custom-indicators.md) und `examples/custom_indicator.rs`.

### 4. Chart-Ereignisse abonnieren

```rust
let subscription = view.subscribe_chart_events(|event| {
    if let ChartEvent::VisibleRangeChanged { bar_count, .. } = event {
        println!("bars: {bar_count}");
    }
});
view.unsubscribe_chart_events(subscription);
```

`subscribe_chart_events` hängt einen Callback an und liefert eine `ChartEventSubscriptionId`, die `unsubscribe_chart_events` wieder annimmt. Callbacks laufen synchron und dürfen die Ansicht nicht verändern; alle Ereignisvarianten und die Reihenfolge stehen in [Ereignisse](events.md).

### 5. Theme-Überschreibungen und Formatierer

```rust
let overrides = ThemeOverrides {
    up: Some(Color { r: 0xF8, g: 0x51, b: 0x49, a: 0xFF }),
    ..ThemeOverrides::new()
};
view.set_theme_overrides(overrides, cx);
```

`ThemeOverrides` trägt nur die Tokens, die Sie ändern möchten; `..ThemeOverrides::new()` lässt jedes andere Token beim Basis-Theme. `set_theme_overrides` liefert `false`, wenn der Wert gleich ist. `set_tick_formatters` und `set_tooltip_formatter` nehmen `AxisTickFormatters` und `TooltipFormatter` entgegen; siehe [Achsen & Formatierung](axes-and-formatting.md) und [Design & Darstellung](theming.md).

### 6. SVG exportieren, Stil und Theme umschalten

```rust
let svg = view
    .export_svg(&SvgExportOptions::default())
    .expect("rendered scene");
std::fs::write("chart.svg", svg).expect("write svg");
view.set_chart_style(ChartStyle::CandleStroke, cx);
view.toggle_theme(cx);
```

`export_svg` verwandelt die zuletzt gezeichnete Szene in einen eigenständigen SVG-String und liefert vor dem ersten Zeichnen `SvgExportError::NotRendered`. `set_chart_style` schaltet die Form des Hauptcharts um und `toggle_theme` wechselt zwischen dunklem und hellem Basis-Theme; keines davon baut die Entität neu oder verwirft Daten.

## Grenzen

- Beispiele verwenden nur deterministische synthetische Daten; sie sind kein Echtzeit-Marktfeed und kein Handelsendgerät.
- Die Benchmark-Beispiele dienen repositorylokalen Regressions-Gates, nicht bibliotheksübergreifenden Vergleichen.
- Nur Echtfenster-Beispiele und die P8/P10-Gates erfordern eine verfügbare Desktop-Sitzung (und Festmaschinen-Baselines); `p7_bench` und `p8_scale_bench` sind headless und brauchen keine Desktop-Sitzung.

## Verwandte Themen

- [Erste Schritte](getting-started.md) — Crate installieren und ein erstes Fenster öffnen.
- [Datenanbindung](data-integration.md) — vollständige Semantik von `Series`, `DataLoader` und `Tick`.
- [Eigene Indikatoren](custom-indicators.md) — die vollständige Definition von `HighLowChannelDef`.
- [Zeichnen & Overlays](overlays.md) — Erstellen, Bearbeiten und Persistieren von Overlays.
- [Design & Darstellung](theming.md) — Theme-Tokens und Überschreibungen.
- [Ereignisse](events.md) — Ereignisabonnement und Varianten.
- [View-API-Referenz](api-view.md) — Methodenliste und Rückgabetypen.
