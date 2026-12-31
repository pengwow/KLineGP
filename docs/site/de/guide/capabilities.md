---
title: Funktionen
description: Funktionsübersicht von KLineGP mit Daten, Charts, Indikatoren, Zeichnen, Achsen, Ereignissen, Design, Export, Leistung und den globalen Grenzen.
---

# Funktionen

Diese Seite ordnet die Funktionen von KLineGP nach Bereichen und verweist auf den Leitfaden, der jeden Bereich vertieft behandelt. Außerdem beschreibt sie, was der Host und was die Bibliothek verantwortet und welche globalen Grenzen für jede Einbettung gelten.

## Funktionsübersicht

| Bereich | Was Sie tun können | Leitfäden |
| --- | --- | --- |
| Daten und Laden | `Series` mit abgeschlossenen und sich bildenden Balken über die festen, Sekunden-/Jahres- und benutzerdefinierten `Period`-Varianten füllen, Live-Aktualisierungen mit `push_tick` und `Tick` zusammenführen, vollständige Balken mit `push_bar` anwenden oder über `DataLoader::subscribe` automatisch Live-`Tick`/`Bar`-Aktualisierungen abonnieren und den Verlauf mit `DataLoader`, Anfragegenerationen und Wiederholungszuständen asynchron seitenweise laden. | [Datenanbindung](data-integration.md), [Kern-Datentypen](api-types.md) |
| Charts und Bereiche | Das Analyse-Layout mit vier Bereichen oder einen einzelnen Bereich nutzen, über `ChartStyle` zwischen 6 Formen des Hauptcharts wechseln, Indikatorbereiche zur Laufzeit erstellen und entfernen, Bereichshöhenverhältnisse setzen und einen Bereich maximieren oder wiederherstellen, die Linie des letzten Preises einblenden, den Fadenkreuz-Tooltip anzeigen, Benutzer-Zoom und -Schwenken mit `zoom_enabled` / `scroll_enabled` steuern und mit `LOD` und `64-bar`-Blockzusammenfassungen flüssig bleiben. | [Konfiguration & Layout](api-config.md), [View-API-Referenz](api-view.md), [Leistung](performance.md) |
| Terminal-TUI | Dieselbe Core-Szene über das öffentliche `klinegp-tui`-Crate im Terminal rendern – mit Truecolor-, 256-Farben-, 16-Farben- oder Monochrom-Palette, Braille-Subzellgeometrie und CJK-fähigem Text – oder die `klinegp`-CLI mit CSV- oder synthetischen Daten ausführen. Tastatur-Fadenkreuz, Tooltip- und Legendenwerte, hostseitige schreibgeschützte Overlays und Marker, die per Klick oder Tastatur ausgewählt werden, Wiedergabe-/Geschwindigkeits-/Theme-/Perioden-/Zurücksetzen-Steuerung sowie hostgesteuerte `apply_tick`/`apply_bar`-Aktualisierungen werden in [Terminal-TUI](terminal.md) beschrieben; `--play`, `--speed` und `--theme` sind CLI-Flags, während `--once`/`--ansi`-Snapshots stabil bleiben. Die TUI ist ein schreibgeschützter Analyse-Renderer: Overlays und Marker gehören dem Host, ohne Bearbeitung, Parameterdialoge, feste Marker-Detailkarte oder Echtzeitdatenstrom. | [Terminal-TUI](terminal.md), [Erste Schritte](getting-started.md), [Web-Demo](web-demo.md) |
| Indikatoren | Auswahl aus 27 eingebauten Indikatoren oder eigene Rust-Indikatoren zur Kompilierzeit (optional über einen geteilten schreibgeschützten `IndicatorCatalog`), mit Step/Band-Ausgaben, Stil-Overrides je Ausgabe, Snapshot-Erfassung, Legenden-Umschaltern, Parameterdialog und Y-Achsenbindung. | [Indikatoren](indicators.md), [Eigene Indikatoren](custom-indicators.md) |
| Zeichnen und Overlays | Mit 18 eingebauten Werkzeugen zeichnen, Anker mit Einrasten bearbeiten, Mehrfachauswahl per Klick mit Plattform-Modifikator, Shift+Ziehen für die Rechteckauswahl und gruppiertes Ziehen, Mengen-Sperren/-Sichtbarkeit/-Stil/-Löschen, Rückgängig/Wiederholen mit Transaktionen (`history_capacity`), versioniertes Kopieren/Ausschneiden/Einfügen über die Zwischenablage mit `PasteOffset::{Auto, None, Data}` und Vervielfältigung, Textbearbeitung über ein Host-Modal (`begin_overlay_text_edit` / `commit_overlay_text_edit` / `cancel_overlay_text_edit`; das IME-Gate scheiterte in 0.7.0, daher wird kein Inline-Editor ausgeliefert), die Werkzeugleiste in Gruppen falten und als `overlay_store`-v2-JSON speichern. | [Zeichnen & Overlays](overlays.md), [View-API-Referenz](api-view.md) |
| Workspace-Snapshots | Overlays, Indikatoren, Bereichslayout/Y-Achsen, Chartstil, Anzeigeoptionen und Theme-Overrides mit versioniertem `workspace_store`-JSON erfassen und atomar wiederherstellen; `RestoreStrategy::Strict` oder `SkipUnknown` wählen, wobei Validierungsfehler die Ansicht unverändert lassen. | [Zeichnen & Overlays](overlays.md), [View-API-Referenz](api-view.md) |
| Achsen und Anzeige | Mehrere Y-Achsen in einem Bereich im Linear-, Log- oder Percent-Modus platzieren, `AxisLayoutOptions` und `DisplayOptions` abstimmen, Beschriftungen mit `AxisTickFormatters` und `TooltipFormatter` formatieren und Größenordnungen mit `format_big_number` (`BigNumberStyle`) formatieren. | [Achsen & Formatierung](axes-and-formatting.md) |
| Ereignisse und Marker | 16 `ChartEvent`-Varianten über `ChartEventListener` abonnieren (Zustands-Batch, `HistoryChanged`, Gesten-/Aktionsereignisse, `CustomHotkey` und die beiden Host-Modal-Textbearbeitungsereignisse) sowie hosteigene schreibgeschützte `ChartMarker`-Blasen mit Hover-Zusammenfassungen und angehefteten Detailkarten anzeigen. | [Ereignisse](events.md), [Ereignismarkierungen](markers.md) |
| Design und Sprache | Zwischen den dunklen und hellen `Theme`-Voreinstellungen wechseln, einzelne Tokens mit `ThemeOverrides` überschreiben, eine `Locale` wählen und `ChartStyle` mit einer Schriftfamilie kombinieren. | [Design & Darstellung](theming.md) |
| Export und Barrierefreiheit | Die aufgelöste Szene mit `export_svg` exportieren, `accessibility_summary` lesen und den Chart per Tastenkürzel von der Tastatur aus bedienen. | [View-API-Referenz](api-view.md) |
| Leistung und Skalierung | Von 100k bis 1M Balken mit vier `LOD`-Stufen, `64-bar`-Blockzusammenfassungen, inkrementeller Indikatorsynchronisierung und den Regressionsgates P7/P8/P10 mit ihren `P95`-Budgets arbeiten. | [Leistung](performance.md) |

## Verantwortung des Hosts

- Der Host besitzt das Fenster, die GPUI-Entity, das Layout und alle Marktdaten. Er erstellt die `Entity<KLineChartView>`, hält sie in seinem eigenen Zustand und entscheidet, wo der Chart sitzt.
- KLineGP liefert Chartansicht, Szenenaufbau, Eingabeverarbeitung und Zeichnen innerhalb der zugewiesenen Grenzen; es öffnet keine Fenster und ordnet das Host-Layout nicht an.
- Es ist kein Marktdaten-Feed und kein Netzwerk-Client eingebaut. Der Host speist Daten über `Series`, `DataLoader` und `Tick` ein; für Live-Aktualisierungen ruft er `push_tick` oder `push_bar` auf und kann optional `DataLoader::subscribe` implementieren, damit die Ansicht die Echtzeit-Abonnement-Sitzung automatisch steuert.
- Die Web- und Desktop-Vorschauen in diesem Repository verwenden ausschließlich synthetische Daten.

## Globale Grenzen

- **Zeitzonen:** Zeitbeschriftungen unterstützen nur feste UTC-Offsets, keine IANA-Zeitzonen und keine Sommerzeit; siehe [Achsen & Formatierung](axes-and-formatting.md).
- **Daten:** Es gibt keine echte Marktdatenquelle und keinen Netzwerk-Client; der Host integriert den Feed und implementiert für Echtzeit-Aktualisierungen `DataLoader::subscribe`. Die Ansicht kann dann den Abonnement-Lebenszyklus automatisch steuern; siehe [Datenanbindung](data-integration.md).
- **Erweiterbarkeit:** Benutzerdefinierte Indikatoren gibt es nur zur Kompilierzeit. Es gibt keine Skripte/DSL/Python, keine dynamische Bibliothek, kein Hot Reload und keine benutzerdefinierten Grafiken, und eine Registrierung benutzerdefinierter Overlays/Grafiken ist nicht verfügbar. `indicator_snapshots()` erfasst Indikatorzustand, während `workspace_store` die Batch-Wiederherstellung des Workspace übernimmt (einschließlich Indikatoren, Overlays und Bereiche); Datei-I/O und Speicherung bleiben Host-Code; siehe [Eigene Indikatoren](custom-indicators.md) und [Zeichnen & Overlays](overlays.md).
- **Export:** `export_svg` liefert nur einen SVG-String auf Szenenebene; es gibt keinen PNG-/JPEG-/BMP-Bitmapexport; siehe [View-API-Referenz](api-view.md).
- **Ereignisse:** `ChartEvent` hat 16 Varianten: zehn Zustands-Batch-Ereignisse, drei Gesten-/Aktionsereignisse (`ViewportAction`, `CandleBarClicked`, `PaneDividerDragged`), das eigenständige `CustomHotkey` und die beiden Host-Modal-Textbearbeitungsereignisse (`OverlayTextEditRequested`/`OverlayTextEditClosed`); es gibt keine Priorität, Filterung oder asynchrone Warteschlange, und Listener senden synchron in Registrierungsreihenfolge; siehe [Ereignisse](events.md).
- **Ereignismarkierungen:** Die Marker-Ebene ist schreibgeschützt und zeichnet nur im Haupt-Preisbereich. Es gibt keine Tastaturnavigation pro Marker und keinen Tab-Fokus, dichte Marker können am Rand der Zeichenfläche übersprungen werden, und Marker gelangen nie in `overlay_store` oder Workspace-Snapshots; siehe [Ereignismarkierungen](markers.md).
- **Textbearbeitung:** 0.7.0 liefert nur den Host-Modal-Rückmeldepfad, weil das IME-Gate nicht bestanden wurde; es gibt keinen Inline-Editor, keine IME-Komposition, keinen mehrzeiligen und keinen formatierten Text. Text ist auf 160 Unicode-Skalare begrenzt; siehe [Zeichnen & Overlays](overlays.md).
- **Plattform:** Release-Prüfungen und Veröffentlichung laufen auf Linux x86_64 (`ubuntu-latest`); die CI führt Workspace-Builds sowie `klinegp-core`- und GPUI-Headless-Tests auf Linux x86_64 und Windows x86_64 aus; Echtfenster-Verifizierung und Leistungsbudget-Baselines bleiben auf macOS arm64 beschränkt.

## Nächste Schritte

- [Erste Schritte](getting-started.md) — das Crate installieren und ein erstes Fenster öffnen.
- [Einbettung](embedding.md) — die Chart-Entity einbinden, Daten einspeisen und Ereignisse abonnieren.
- [View-API-Referenz](api-view.md) — Laufzeitmethoden für jede Funktion auf dieser Übersicht.
- [Leistung](performance.md) — Arbeitslasten, Messmethodik und Regressionsgates.
