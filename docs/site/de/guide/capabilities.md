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
| Indikatoren | Aus 27 integrierten Indikatoren wählen oder benutzerdefinierte Rust-Indikatoren zur Kompilierzeit schreiben, Ausgaben über die Legende umschalten, Parameter im Dialog bearbeiten und jeden Indikator an eine Y-Achse binden. | [Indikatoren](indicators.md), [Eigene Indikatoren](custom-indicators.md) |
| Zeichnen und Overlays | Mit 18 integrierten Werkzeugen zeichnen, Anker mit Einrasten bearbeiten, Objekte sperren oder ausblenden, ein entsperrtes Overlay per ID mit `remove_overlay` löschen, die Auswahl über das Stilpanel umgestalten, die Werkzeugleiste in Gruppen falten und Overlays als `overlay_store`-v1-JSON speichern. | [Zeichnen & Overlays](overlays.md), [View-API-Referenz](api-view.md) |
| Achsen und Anzeige | Mehrere Y-Achsen in einem Bereich im Modus Linear, Log oder Percent platzieren, `AxisLayoutOptions` und `DisplayOptions` abstimmen und Beschriftungen mit `AxisTickFormatters` und `TooltipFormatter` formatieren. | [Achsen & Formatierung](axes-and-formatting.md) |
| Ereignisse und Marker | Über `ChartEventListener` 12 Arten von `ChartEvent` abonnieren und vom Host gehaltene, schreibgeschützte `ChartMarker`-Blasen mit Hover-Zusammenfassungen und fixierten Detailkarten anzeigen. | [Ereignisse](events.md), [Ereignismarkierungen](markers.md) |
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
- **Erweiterbarkeit:** Benutzerdefinierte Indikatoren gibt es nur zur Kompilierzeit. Es gibt keine Skripte/DSL/Python, keine dynamische Bibliothek, kein Hot Reload und keine benutzerdefinierten Grafiken, und eine Registrierung benutzerdefinierter Overlays/Grafiken ist nicht verfügbar; siehe [Eigene Indikatoren](custom-indicators.md).
- **Export:** `export_svg` liefert nur einen SVG-String auf Szenenebene; es gibt keinen PNG-/JPEG-/BMP-Bitmapexport; siehe [View-API-Referenz](api-view.md).
- **Ereignisse:** `ChartEventListener` deckt zwölf Arten von Zustandsereignissen ab, ohne zusätzliche Ereignisdomänen, Priorität, Filterung oder asynchrone Warteschlange; Listener verteilen synchron in Registrierungsreihenfolge; siehe [Ereignisse](events.md).
- **Ereignismarkierungen:** Die Marker-Ebene ist schreibgeschützt und zeichnet nur im Haupt-Preisbereich. Es gibt keine Tastaturnavigation pro Marker und keinen Tab-Fokus, dichte Marker können am Rand der Zeichenfläche übersprungen werden, und Marker gelangen nie in `overlay_store`; siehe [Ereignismarkierungen](markers.md).
- **Plattform:** Release-Artefakte werden auf macOS arm64 verifiziert; die CI führt Workspace-Builds sowie `klinegp-core`- und GPUI-Headless-Tests auf Linux x86_64 und Windows x86_64 aus; Leistungsbudget-Baselines werden nur auf macOS arm64 gemessen.

## Nächste Schritte

- [Erste Schritte](getting-started.md) — das Crate installieren und ein erstes Fenster öffnen.
- [Einbettung](embedding.md) — die Chart-Entity einbinden, Daten einspeisen und Ereignisse abonnieren.
- [View-API-Referenz](api-view.md) — Laufzeitmethoden für jede Funktion auf dieser Übersicht.
- [Leistung](performance.md) — Arbeitslasten, Messmethodik und Regressionsgates.
