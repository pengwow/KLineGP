---
title: Funktionen
description: Funktionsübersicht von KLineGP mit Daten, Charts, Indikatoren, Zeichnen, Achsen, Ereignissen, Design, Export, Leistung und den globalen Grenzen.
---

# Funktionen

Diese Seite ordnet die Funktionen von KLineGP nach Bereichen und verweist auf den Leitfaden, der jeden Bereich vertieft behandelt. Außerdem beschreibt sie, was der Host und was die Bibliothek verantwortet und welche globalen Grenzen für jede Einbettung gelten.

## Funktionsübersicht

| Bereich | Was Sie tun können | Leitfäden |
| --- | --- | --- |
| Daten und Laden | `Series` mit abgeschlossenen und sich bildenden Balken über feste, Sekunden-/Jahres- und benutzerdefinierte `Period`-Varianten füllen, Live-Aktualisierungen mit `push_tick` und `Tick` zusammenführen, vollständige Balken mit `push_bar` anwenden oder über `DataLoader::subscribe` automatisch Live-`Tick`/`Bar`-Aktualisierungen abonnieren und den Verlauf asynchron mit `DataLoader`, Anfragegenerationen und Wiederholungszuständen seitenweise laden. | [Datenanbindung](data-integration.md), [Kern-Datentypen](api-types.md) |
| Charts und Bereiche | Das Analyse-Layout mit vier Bereichen oder einen einzelnen Bereich nutzen, über `ChartStyle` zwischen 6 Stilen des Hauptcharts wechseln, Indikatorbereiche zur Laufzeit erstellen und entfernen, Bereichshöhenverhältnisse setzen und einen Bereich maximieren oder wiederherstellen, die Linie des letzten Preises einblenden, den Fadenkreuz-Tooltip anzeigen, Benutzer-Zoom und -Schwenken mit `zoom_enabled` / `scroll_enabled` steuern und mit `LOD` und `64-bar`-Blockzusammenfassungen flüssig bleiben. | [Konfiguration & Layout](api-config.md), [View-API-Referenz](api-view.md), [Leistung](performance.md) |
| Terminal-TUI | Dieselbe core-Szene über das öffentliche `klinegp-tui`-Crate im Terminal rendern — mit truecolor-, 256-Farben-, 16-Farben- oder Monochrom-Palette, Braille-Subzellgeometrie und CJK-fähigem Text — oder die `klinegp`-CLI mit CSV-/synthetischen Daten per Tastatur schwenken, zoomen, dem letzten Balken folgen und zurücksetzen. Tastatur-Fadenkreuz, Tooltip und Legendenwerte, hostseitige schreibgeschützte Overlays und Marker (Hover/Klick oder Tastaturauswahl), Wiedergabe/Geschwindigkeit/Theme/Periode/Zurücksetzen sowie hostgesteuerte `apply_tick`/`apply_bar`-Updates stehen in [Terminal-TUI](terminal.md); die CLI bietet `--play`, `--speed` und `--theme`, und `--once`/`--ansi`-Snapshots bleiben stabil. Die TUI ist ein schreibgeschützter Analyse-Renderer: Overlays und Marker gehören dem Host, ohne Bearbeitung, Parameterdialoge, feste Marker-Detailkarte oder Echtzeitdatenstrom. | [Terminal-TUI](terminal.md), [Erste Schritte](getting-started.md), [Web-Demo](web-demo.md) |
| Indikatoren | Auswahl aus 27 eingebauten Indikatoren oder eigene Rust-Indikatoren zur Kompilierzeit (auch über geteilten Nur-Lese-`IndicatorCatalog` zwischen Views), mit Step/Band-Ausgaben, Stil-Overrides je Ausgabe, Snapshot-Erfassung, Legenden-Umschaltern, Parameterdialog und Y-Achsenbindung. | [Indikatoren](indicators.md), [Eigene Indikatoren](custom-indicators.md) |
| Zeichnen & Overlays | 18 Werkzeuge, magnetische Anker, Sperren/Ausblenden, Löschen einzelner entsperrter Overlays mit `remove_overlay` oder mengenweise mit `remove_overlays` (überspringt Gesperrte), Stil über Palette oder eigene RGBA, Punkte-Linien und Hex-Eingabe, gruppierte Toolbar und `overlay_store` v2 JSON (liest auch v1). | [Zeichnen & Overlays](overlays.md), [View-API-Referenz](api-view.md) |
| Achsen & Anzeige | Mehrere Y-Achsen pro Pane in Linear, Log oder Percent, Anpassung von `AxisLayoutOptions` und `DisplayOptions`, Formatierung mit `AxisTickFormatters` und `TooltipFormatter` sowie Großzahlformatierung mit `format_big_number` (`BigNumberStyle`). | [Achsen & Formatierung](axes-and-formatting.md) |
| Ereignisse & Marker | 13 `ChartEvent`-Varianten über `ChartEventListener` abonnieren (inklusive `CustomHotkey` für eigene Hotkeys) sowie hostseitige Nur-Lese-`ChartMarker`-Blasen mit Hover-Zusammenfassung und fixierten Detailkarten anzeigen. | [Ereignisse](events.md), [Ereignismarkierungen](markers.md) |
| Design und Sprache | Zwischen den dunklen und hellen `Theme`-Voreinstellungen wechseln, einzelne Tokens mit `ThemeOverrides` überschreiben, eine `Locale` wählen und `ChartStyle` mit einer Schriftfamilie kombinieren. | [Design & Darstellung](theming.md) |
| Export und Barrierefreiheit | Die aufgelöste Szene mit `export_svg` exportieren, `accessibility_summary` lesen und den Chart per Tastenkürzel von der Tastatur aus bedienen. | [View-API-Referenz](api-view.md) |
| Leistung und Skalierung | Mit vier `LOD`-Stufen, `64-bar`-Blockzusammenfassungen, inkrementeller Indikatorsynchronisierung und den Regressionsgates P7/P8/P10 mit ihren `P95`-Budgets von 100k bis 1M Balken arbeiten. | [Leistung](performance.md) |

## Verantwortung des Hosts

- Der Host besitzt das Fenster, die GPUI-Entity, das Layout und alle Marktdaten. Er erstellt die `Entity<KLineChartView>`, hält sie in seinem eigenen Zustand und entscheidet, wo der Chart sitzt.
- KLineGP liefert Chartansicht, Szenenaufbau, Eingabeverarbeitung und Zeichnen innerhalb der zugewiesenen Grenzen; es öffnet keine Fenster und ordnet das Host-Layout nicht an.
- Es ist kein Marktdaten-Feed und kein Netzwerk-Client eingebaut. Der Host speist Daten über `Series`, `DataLoader` und `Tick` ein; für Live-Aktualisierungen ruft er `push_tick` oder `push_bar` auf und kann optional `DataLoader::subscribe` implementieren, damit die Ansicht die Echtzeit-Abonnement-Sitzung automatisch steuert.
- Die Web- und Desktop-Vorschauen in diesem Repository verwenden ausschließlich synthetische Daten.

## Globale Grenzen

- **Zeitzonen:** Zeitbeschriftungen unterstützen nur feste UTC-Offsets, keine IANA-Zeitzonen und keine Sommerzeit; siehe [Achsen & Formatierung](axes-and-formatting.md).
- **Daten:** Es gibt keine echte Marktdatenquelle und keinen Netzwerk-Client; der Host integriert den Feed und implementiert für Echtzeit-Aktualisierungen `DataLoader::subscribe`. Die Ansicht kann dann den Abonnement-Lebenszyklus automatisch steuern; siehe [Datenanbindung](data-integration.md).
- **Erweiterbarkeit:** Benutzerdefinierte Indikatoren gibt es nur zur Kompilierzeit. Es gibt keine Skripte/DSL/Python, keine dynamische Bibliothek, kein Hot Reload und keine benutzerdefinierten Grafiken, und eine Registrierung benutzerdefinierter Overlays/Grafiken ist nicht verfügbar. `indicator_snapshots()` erfasst nur (keine Batch-Wiederherstellungs-API); Speicherung und Wiederherstellen liegen im Host-Code. Siehe [Eigene Indikatoren](custom-indicators.md).
- **Export:** `export_svg` liefert nur einen SVG-String auf Szenenebene; es gibt keinen PNG-/JPEG-/BMP-Bitmapexport; siehe [View-API-Referenz](api-view.md).
- **Ereignisse:** `ChartEvent` hat 13 Varianten: `ChartEventListener` deckt zwölf Arten von Zustandsereignissen (fester Zustands-Batch) plus das separat gesendete `CustomHotkey`-Aktionsereignis ab, ohne zusätzliche Ereignisdomänen, Priorität, Filterung oder asynchrone Warteschlange; Listener verteilen synchron in Registrierungsreihenfolge; siehe [Ereignisse](events.md).
- **Ereignismarkierungen:** Die Marker-Ebene ist schreibgeschützt und zeichnet nur im Haupt-Preisbereich. Es gibt keine Tastaturnavigation pro Marker und keinen Tab-Fokus, dichte Marker können am Rand der Zeichenfläche übersprungen werden, und Marker gelangen nie in `overlay_store`; siehe [Ereignismarkierungen](markers.md).
- **Plattform:** Release-Prüfungen und Veröffentlichung laufen auf Linux x86_64 (`ubuntu-latest`); die CI führt Workspace-Builds sowie `klinegp-core`- und GPUI-Headless-Tests auf Linux x86_64 und Windows x86_64 aus; Echtfenster-Verifizierung und Leistungsbudget-Baselines bleiben auf `macOS arm64` beschränkt.

## Nächste Schritte

- [Erste Schritte](getting-started.md) — das Crate installieren und ein erstes Fenster öffnen.
- [Einbettung](embedding.md) — die Chart-Entity einbinden, Daten einspeisen und Ereignisse abonnieren.
- [View-API-Referenz](api-view.md) — Laufzeitmethoden für jede Funktion auf dieser Übersicht.
- [Leistung](performance.md) — Arbeitslasten, Messmethodik und Regressionsgates.
