---
title: Versionen & Kompatibilität
description: Versionspolitik und Host-Upgrade-Leitfaden zu den Änderungen in 0.3.0 und 0.2.0, Kompatibilitätshinweisen und Migrationsschritten.
---

# Versionen & Kompatibilität

KLineGP folgt der semantischen Versionierung. Das aktuelle Release ist `0.3.0`; das erste öffentliche Release war `0.1.0` (2026-12-22). Da die Version noch unter 1.0 liegt, kann ein Minor-Release brechende API-Änderungen enthalten. Diese Seite erklärt die Versionspolitik und die Quellcode-Änderungen, die in den letzten Minor-Releases eingeführt wurden.

Installations-Pins für das aktuelle Release stehen unter [Erste Schritte](getting-started.md) und stimmen mit dem Cargo-Manifest des Workspaces überein. Die folgenden Abschnitte bleiben als dauerhafte Release-Notes erhalten, damit Hosts vom vorherigen Minor-Release oder älteren Versionen aktualisieren können.

## Versionspolitik

- Releases folgen `SemVer`. Vor `1.0.0` können Minor-Releases brechende API-Änderungen enthalten, und Patch-Releases sind für Fehlerbehebungen reserviert.
- Die aktuelle Version ist `0.3.0`; die erste öffentliche Version ist `0.1.0` (veröffentlicht am 2026-12-22).
- Release `0.2.0` (2026-12-25) fügte die schreibgeschützte Ebene der Ereignismarkierungen hinzu; seine Änderungen sind unten für Hosts dokumentiert, die von älteren Versionen aktualisieren.
- Versionshistorie und Hinweise pro Release stehen im Repository unter [CHANGELOG.md](https://github.com/pengwow/KLineGP/blob/main/CHANGELOG.md).
- API-Signaturen der veröffentlichten Version sind auf [docs.rs/klinegp](https://docs.rs/klinegp) und [docs.rs/klinegp-core](https://docs.rs/klinegp-core) veröffentlicht.
- Crate-Versionen folgen SemVer unabhängig von der JSON-Formatversion von `overlay_store`; eine unveränderte Formatversion bedeutet, dass gespeicherte Overlays keine Migration benötigen.
- GPUI ist exakt fixiert; verwenden Sie beim Upgrade von KLineGP den passenden GPUI-Pin aus Erste Schritte statt verschiedene GPUI-Releases zu mischen.

Jeder Release-Abschnitt unten ist ein dauerhafter Eintrag, gruppiert nach der Version, die eine Änderung eingeführt hat. Veröffentlichte Upgrade-Hinweise werden bei neuen Versionen nicht umgeschrieben.

Wenn Sie beim Upgrade ein oder mehrere Minor-Releases überspringen, lesen Sie alle dazwischenliegenden Abschnitte in Reihenfolge, damit kein Abhängigkeits-, Enum- oder Struct-Migrationsschritt fehlt.

## Brechende Änderungen und Ergänzungen in 0.3.0

0.3.0 wurde am 2026-12-28 veröffentlicht; das Upgrade von 0.2.0 bringt die folgenden Änderungen auf Quellcodeebene mit sich.

- `ChartEvent`, `Layer`, `HotkeyAction`, `OutputDraw` und `Period` sind jetzt `#[non_exhaustive]`. Vollständige Matches in nachgelagertem Code müssen einen Wildcard-Zweig (`_`) erhalten.
- `Period` ergänzt `Second1`, `Second5`, `Second15`, `Second30`, `Year1` und `Custom(PeriodSpec)` sowie die neuen öffentlichen Typen `PeriodSpec { unit: PeriodUnit, span: u32 }` und `PeriodUnit { Second, Minute, Hour, Day, Week, Month, Year }`. Bestehende Perioden-JSON-Werte wie `"Min1"` bleiben lesbar; benutzerdefinierte Perioden verwenden die extern getaggte Form `{"Custom":{"unit":"Minute","span":2}}`. Da `Custom(PeriodSpec)` Daten trägt, ist `Period` kein feldloses Enum mehr: Ganzzahl-Casts wie `period as u8` kompilieren nicht mehr. Ersetzen Sie sie durch ein explizites `match` (wie die `tag`-Zuordnung unten), `label()` oder serde.
- `DisplayOptions` erhält `volume_precision: Option<u8>` zwischen `price_precision` und `group_thousands`. Jedes vollständige Struktur-Literal muss das Feld ergänzen oder `..Default::default()` verwenden. Dasselbe gilt für vollständige Destrukturierungsmuster: Feld ergänzen oder `..` verwenden.
- `SymbolMeta` wird aus dem Core-Crate und der Fassade exportiert; die Ansicht ergänzt `set_symbol_meta(meta, cx)` und `symbol_meta()`. `set_symbol_meta` begrenzt beide Genauigkeitsfelder auf `0..=12`; ein gleicher normalisierter Wert liefert `false`, ohne den Szenen-Cache zu invalidieren, `ui_revision` zu erhöhen oder zu benachrichtigen. Eine Änderung invalidiert den Cache, erhöht `ui_revision` und benachrichtigt. `set_data` und ein erfolgreicher `switch_symbol` löschen die Metadaten, `switch_period` behält sie bei, und ein wegen fehlendem Loader fehlgeschlagener Symbolwechsel lässt sie unverändert. `SymbolMeta::display_name` beeinflusst nur die Barrierefreiheits-Zusammenfassung. `DisplayOptions::with_symbol_meta` ist der einzige Zusammenführungspunkt; Symbolgenauigkeit hat Vorrang, globale Optionen dienen als Rückfall.
- `ChartConfig` erhält am Ende zwei `bool`-Felder: `zoom_enabled` und `scroll_enabled`, beide standardmäßig `true`. Vollständige Struktur-Literale müssen beide Felder ergänzen oder `..Default::default()` (oder eine andere Basis wie `ChartConfig::single_pane()`) verwenden; vollständige Destrukturierungsmuster müssen sie ergänzen oder `..` verwenden. Beide lassen sich zur Laufzeit über die Getter und Setter der Ansicht ohne Neuzeichnen umschalten. `PaneInsert` und die neuen Methoden für Bereiche, Overlays und Viewport sind ergänzende APIs; die JSON-Version von `overlay_store` bleibt unverändert.
- `ChartEvent` (bereits `#[non_exhaustive]`) hängt nach `RealtimeStatusChanged` vier Varianten an: `PanesChanged { panes: Vec<Pane>, maximized: Option<PaneId> }`, `ViewportAction { pane: PaneId, kind: ViewportActionKind, viewport: Viewport }`, `CandleBarClicked { pane: PaneId, data_index: usize, bar: Bar }` und `PaneDividerDragged { divider_index: usize, left: PaneId, right: PaneId }`, samt dem neuen öffentlichen Typ `ViewportActionKind { Zoom, Scroll }`. Bestehende Matches mit Wildcard-Zweig kompilieren weiter, und die bestehenden sieben Ereignisarten sowie `RealtimeStatusChanged` behalten Semantik und relative Reihenfolge. `set_pane_height_ratio` löst jetzt bei Erfolg `PanesChanged` aus. Programmgesteuertes `zoom_at_*` und `scroll_*` (einschließlich `scroll_to_real_time`) löst jetzt `ViewportAction` nach `VisibleRangeChanged` aus, wenn sich der Viewport tatsächlich ändert; `set_viewport` löst weiterhin nur `VisibleRangeChanged` aus. Keine Änderung an Cargo, Version oder `overlay_store`.

Migrationsbeispiel:

```rust
match event {
    ChartEvent::VisibleRangeChanged { .. } => {}
    _ => {}
}

let display = DisplayOptions {
    volume_precision: None,
    ..Default::default()
};
let effective = display.with_symbol_meta(Some(&SymbolMeta {
    price_precision: Some(4),
    ..Default::default()
}));
let period = Period::Custom(PeriodSpec {
    unit: PeriodUnit::Minute,
    span: 2,
});
let label = period.label();
let tag = match period {
    Period::Min1 => 0,
    Period::Day1 => 6,
    _ => 255,
};
let config = ChartConfig {
    zoom_enabled: false,
    scroll_enabled: false,
    ..ChartConfig::single_pane()
};
```

## Brechende Änderungen in 0.2.0

Das Release `0.2.0` ergänzt die schreibgeschützte Ebene der Ereignismarkierungen, was zwei brechende Änderungen auf Quellcodeebene für Downstream-Code mit erschöpfendem Matching mit sich bringt:

- `ChartEvent` erhält zwei neue Varianten, `MarkersChanged` und `MarkerInteractionChanged`. Ein erschöpfendes `match` im Downstream auf `ChartEvent` muss Zweige für beide Varianten oder einen Wildcard-Zweig ergänzen.
- `Layer` erhält eine neue Variante `Marker`. Ein erschöpfendes `match` im Downstream auf `Layer` muss einen `Layer::Marker`-Zweig ergänzen. Markerblasen werden auf `Layer::Marker` gezeichnet, während Hinweislinien auf `Layer::Overlay` und Detailkarten auf `Layer::Tooltip` bleiben.
- Die Ereignis-Dispatch-Reihenfolge wird erweitert und nicht umsortiert: Die ursprünglichen fünf Ereignisarten behalten ihre relative Reihenfolge, und die beiden Marker-Ereignisse werden nach `OverlayToolChanged` angehängt, zuerst `MarkersChanged`, dann `MarkerInteractionChanged`. Der Ereignis-Snapshot speichert nur die Marker-Revision und die Marker-Interaktions-IDs.

## In 0.2.0 hinzugefügt

- Schreibgeschützte Marker-Typen und Hilfsfunktionen, exportiert aus `klinegp-core` und der `klinegp`-Fassade: `ChartMarker`, `MarkerId`, `MarkerAnchor` (`Bar` und `Point`), `MarkerSide` (`Above` und `Below`), `MarkerStyle` (Theme-Palettenindex 0..8), `MarkerDetail` und `MarkerError`, dazu `validate_markers` sowie die Layout- und Trefferprüfungshelfer für Blasen, Karten und Frames.
- Neue Marker-APIs der Ansicht:

| Ansichtsmethode | Verhalten |
|---|---|
| `markers` | Liefert die aktuellen Marker in Host-Reihenfolge; leer, bis der Host eine Liste übergibt. |
| `replace_markers` | Validiert und ersetzt die vollständige Markerliste transaktional; eine identische Liste ist wirkungslos. |
| `clear_markers` | Löscht Marker sowie Hover- und angehefteten Detailzustand. |
| `hovered_marker` | Marker-ID, die aktuell eine Hover-Zusammenfassung zeigt, falls vorhanden. |
| `active_marker` | Marker-ID, deren Detailkarte angeheftet ist, falls vorhanden. |
| `dismiss_marker_detail` | Schließt nur die angeheftete Detailkarte, ohne die Markerliste zu ändern. |

- Die Einzelchart-Werkbank in `preview-web` zeigt synthetische, vom Host verwaltete Beispielmarker mit der Beschriftung "Example markers · not strategy signals" / "示例标记，非策略信号". Die Matrixansicht und die Desktop-Vorschau bleiben unverändert.
- `0.2.0` ergänzt außerdem öffentliche Elemente für die Preisachse bei schmalen Viewports, darunter `COMPACT_PRICE_AXIS_BREAKPOINT`, `COMPACT_PRICE_AXIS_WIDTH`, `PriceAxisStyle` und Szenen-Builder-Helfer mit dem Suffix `_with_style`. Die vollständige Liste steht im CHANGELOG und auf docs.rs.

## Upgrade-Schritte

1. Aktualisieren Sie die Abhängigkeitsversionen. Verwenden Sie `klinegp = "0.3.0"` und fixieren Sie `gpui = "=0.3.0"`; ein Host, der nur den Berechnungskern benötigt, kann allein von `klinegp-core = "0.3.0"` abhängen.
2. Ergänzen Sie Wildcard-Zweige (`_`) in erschöpfenden Matches auf den `#[non_exhaustive]`-Enums: `ChartEvent`, `Layer`, `HotkeyAction`, `OutputDraw` und `Period`.
3. Ersetzen Sie Ganzzahl-Casts auf `Period` wie `period as u8` durch ein explizites `match`, `label()` oder serde. Benutzerdefinierte Perioden verwenden `PeriodSpec` (`unit: PeriodUnit, span`) und die extern getaggte JSON-Form `{"Custom": ...}`, während bestehende Werte wie `"Min1"` weiter lesbar bleiben.
4. Passen Sie vollständige Struktur-Literale und erschöpfende Destrukturierung an: ergänzen Sie `volume_precision` auf `DisplayOptions` sowie `zoom_enabled` und `scroll_enabled` auf `ChartConfig`, oder verwenden Sie `..Default::default()` (oder eine Basis wie `ChartConfig::single_pane()`) und `..` in Mustern. Das neue `SymbolMeta` und die neuen Methoden der Ansicht sind optional.
5. Wenn Sie von einer Version vor `0.2.0` (wie `0.1.0`) aktualisieren, wenden Sie zusätzlich den Abschnitt `0.2.0` oben an: Behandeln Sie `Layer::Marker` in expliziten `Layer`-Matches und decken Sie `MarkersChanged` und `MarkerInteractionChanged` auf `ChartEvent` ab (explizite Zweige oder Wildcard-Zweig). Siehe [Ereignismarkierungen](markers.md) für `replace_markers` und das schreibgeschützte Markermodell.
6. Hosts, die die neuen APIs nicht aufrufen, benötigen keine Verhaltensänderungen, und `overlay_store`-v1-JSON erfordert keine Migration. Die vollständige Liste der Ergänzungen einschließlich der neuen `ChartEvent`-Varianten und Bereichs-, Overlay- und Viewport-APIs steht im CHANGELOG und auf docs.rs.

Um die 0.2.0-Markerereignisse explizit zu behandeln und gleichzeitig zusätzliche `ChartEvent`-Varianten zu tolerieren, behalten Sie einen Wildcard-Zweig bei:

```rust
match event {
    ChartEvent::MarkersChanged { .. } => {}
    ChartEvent::MarkerInteractionChanged { .. } => {}
    _ => {}
}
```

## Kompatibilität und Plattform

- Toolchain: Rust 1.100.0 mit edition 2024. GPUI ist auf `gpui = "=0.3.0"` fixiert.
- Verifikation der Release-Umgebung: Release-Artefakte werden auf macOS arm64 verifiziert; die CI führt Workspace-Builds sowie `klinegp-core`- und GPUI-Headless-Tests auf Linux x86_64 und Windows x86_64 aus; Leistungsbudget-Baselines werden nur auf macOS arm64 gemessen.
- Lizenz: Apache-2.0.
- Persistenz: `overlay_store`-v1-JSON ist unverändert und erfordert keine Migration.

## Vor 0.1.0

Es gab keine frühere öffentliche API, daher besteht keine Migrationszusage für Versionen vor `0.1.0`.

## Verwandte Themen

- [Erste Schritte](getting-started.md) — das aktuelle Release installieren und die fixierte Toolchain abgleichen.
- [Funktionen](capabilities.md) — die vollständige Funktionsfläche und bekannte Grenzen.
- [Ereignismarkierungen](markers.md) — Markerdatenmodell, Validierung, Interaktion und Grenzen.
- [Ereignisse](events.md) — `ChartEvent`-Nutzlasten, Dispatch-Reihenfolge und Abonnements.
