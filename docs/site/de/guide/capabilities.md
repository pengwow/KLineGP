---
title: Funktionen
description: Datenladen, Chartstile, Indikatoren, Overlays, Achsen, Ereignisse, Persistenz und die bekannten Grenzen von KLineGP 0.1.0.
---

# Funktionen

Diese Seite beschreibt die öffentliche API-Oberfläche von KLineGP `0.1.0` sowie die schreibgeschützte Ebene für Ereignismarkierungen, die auf `main` für die nächste Version 0.2.0 vorgesehen ist (noch nicht auf crates.io veröffentlicht). Für die Installation und ein erstes Fenster beginnen Sie mit [Erste Schritte](getting-started.md); Details zur Anbindung finden Sie unter [Einbettung](embedding.md).

## Daten und Laden

- **`Series`** speichert abgeschlossene Balken, einen sich bildenden Balken, eine optionale zusätzliche Umsatzspalte und selbstskalierende Zusammenfassungen.
- **`Period`** bietet neun feste Perioden — `1m`, `5m`, `15m`, `30m`, `1h`, `4h`, `1d`, `1w` und `1M` — mit allen Zeitangaben in UTC-Millisekunden.
- **`DataLoader`** führt asynchrones Laden des Verlaufs mit Anfrage-Tickets und Generationen durch, um veraltete Antworten zu verwerfen. Nähert sich die Ansicht dem linken Rand, fordert er automatisch eine ältere Seite an, stellt Lade-, Fehler- und Wiederholungszustände bereit und unterstützt den Wechsel von Symbol und Periode.
- **`push_tick`** führt vom Host gepushte Ticks mit dem sich bildenden Balken zusammen oder überführt sie in einen neuen Balken. Der vorgelagerte Feed ist dafür zuständig, Ticks den Periodenintervallen zuzuordnen.
- Alle Marktdaten liefert der Host; die Bibliothek enthält keinen Marktdaten-Feed. Siehe „Bekannte Grenzen“ unten.

## Charts, Indikatoren und Zeichnen

- Sechs Stile für das Hauptchart: `CandleSolid`, `CandleStroke`, `CandleUpStroke`, `CandleDownStroke`, `Ohlc` und `Area`; `KLineChartView::set_chart_style` wechselt sie zur Laufzeit.
- `ChartConfig::default()` verwendet das Analyse-Layout mit vier Bereichen (Hauptchart, Volumen, MACD, RSI); `ChartConfig::single_pane()` wechselt zu einem Bereich. Bereiche unterstützen das Ziehen von Trennlinien, das Umschalten von Indikatorausgaben über die Legende und Dialoge für Indikatorparameter.
- `ChartConfig::show_last_price_line` (standardmäßig aus) zeichnet eine gestrichelte horizontale Linie am letzten Schlusskurs mit einem passenden Preis-Label auf der rechten Achse. Sie folgt den Aktualisierungen von `push_tick` und `set_data`, wird ausgeblendet, wenn der Preis den sichtbaren Bereich verlässt, und ist ein Darstellungselement, kein bearbeitbares Overlay.
- 27 integrierte Indikatoren: `Ma`, `Ema`, `Vol`, `Macd`, `Boll`, `Kdj`, `Rsi`, `Sma`, `Bbi`, `Bias`, `Brar`, `Cci`, `Dmi`, `Cr`, `Psy`, `Dma`, `Trix`, `Obv`, `Vr`, `Wr`, `Mtm`, `Sar`, `Ao`, `Roc`, `Pvt`, `Emv` und `Avp`. Ausgabegrundformen sind Linien, Histogramme und Kreise.
- 18 integrierte Overlays: `TrendLine`, `Ray`, `HorizontalLine`, `VerticalLine`, `Rect`, `Fibonacci`, `FibRetracement`, `HorizontalRay`, `HorizontalSegment`, `VerticalRay`, `VerticalSegment`, `StraightLine`, `PriceLine`, `ParallelChannel`, `ParallelStraightLine`, `Brush`, `SimpleAnnotation` und `SimpleTag`.
- Overlays verwenden Anker in Datenkoordinaten und unterstützen Erstellen, Treffererkennung, Auswahl, Verschieben des gesamten Objekts, Bearbeiten von Ankern, Einrasten, Sperren, Sichtbarkeit, Stiländerungen zur Laufzeit und eine konfigurierbare Werkzeugleiste. `ParallelChannel` und `ParallelStraightLine` nehmen drei Anker in dieser Reihenfolge auf; die ersten beiden legen die Richtung fest, der dritte platziert die parallele Linie. Bei `style.fill = true` wird der Kanal mit einem halbtransparenten Band gefüllt, das auf die Hauptzeichnungsfläche zugeschnitten ist. `Brush` speichert 1 bis 1024 Freihand-Anker als ein Objekt; `SimpleAnnotation` und `SimpleTag` sind Textwerkzeuge mit einem Anker und einzeiligem Text mit bis zu 160 Zeichen.
- Optional und standardmäßig aus: das Stilpanel für das ausgewählte Overlay (`ChartConfig::overlay_style_editor`) und die gruppierte Werkzeugleiste (`ChartConfig::overlay_toolbar_groups`), die die 18 Zeichenwerkzeuge in vier Dropdown-Gruppen zusammenfasst. Die flache, feste Werkzeugleiste bleibt die Standardeinstellung.
- `klinegp::overlay_store` speichert Overlays als versioniertes JSON und stellt sie wieder her: `serialize_overlays` / `deserialize_overlays` erzwingen `OVERLAY_FORMAT_VERSION` (1), validieren jedes Overlay und lehnen unbekannte Versionen sowie doppelte IDs ab.

## Achsen, Anzeige und Host-Integration

- Ein einzelner Bereich kann mehrere unabhängige Y-Achsen definieren: Platzierung links/rechts, Invertierung, feste Wertebereiche, Indikatorbindung pro Achse, unabhängige Autoskalierung und Koordinatenumrechnung pro Achse.
- Lokalisierte chinesische/englische UI-Texte (`Locale`), helle und dunkle Designs, partielle Token-Überschreibungen und Zurücksetzen über `ThemeOverrides` sowie Optionen für Anzeigegenauigkeit, Tausendertrennzeichen und Zeitzonenverschiebungen.
- Injizierbare `AxisTickFormatters` für Ticks der Preis- und Zeitachse sowie ein `TooltipFormatter` für OHLC-Tooltip-Inhalte, ergänzt um Laufzeitoptionen für Achsengrößen und Bereichsabstände in `AxisLayoutOptions`.
- **Ereignismarkierungen (nicht veröffentlicht, Ziel 0.2.0):** Eine optionale schreibgeschützte Marker-Ebene zeichnet vom Host gehaltene `ChartMarker`-Daten im Haupt-Preisbereich. `MarkerAnchor::Bar` verankert eine Textblase am Hoch/Tief eines Balkens auf der Seite `MarkerSide::Above` oder `MarkerSide::Below`; `MarkerAnchor::Point` verankert sie an einem exakten Zeit-/Preispunkt. Textblasen auf derselben Seite werden deterministisch in Host-Reihenfolge angeordnet und übersprungen, wenn für diesen Frame kein Platz mehr bleibt.
- Der Host übergibt die vollständige Liste mit `KLineChartView::replace_markers` (transaktionale Validierung über `ChartMarker::validate` / `validate_markers`; eine identische Liste ist ein No-op), zieht sie mit `clear_markers` zurück und liest sie mit `markers()` in Host-Reihenfolge aus. Beim Überfahren eines Markers mit `MarkerDetail` erscheint eine Zusammenfassungskarte; ein Linksklick fixiert die vollständige Detailkarte, und ein Klick außerhalb oder Escape schließt sie. Solange eine Markerkarte sichtbar ist, wird der OHLC-Tooltip unterdrückt; nach dem Schließen der Karte greift wieder der ursprüngliche `TooltipFormatter`. Marker sind reine Anzeigedaten, vollständig getrennt von `Overlay`, der Zeichenwerkzeugleiste und `overlay_store`, und haben keine Kauf-/Verkaufs-, Order- oder Strategiesemantik. Die neuen Typen und Hilfsfunktionen werden aus `klinegp::core` exportiert und an der Wurzel der `klinegp`-Fassade erneut exportiert.
- `ChartEvent` und `ChartEventListener` decken sieben Arten von Zustandsänderungen ab: sichtbarer Bereich (`VisibleRangeChanged`), Fadenkreuz (`CrosshairChanged`), Overlay-Liste (`OverlaysChanged`), aktuelle Auswahl (`SelectionChanged`), aktives Zeichenwerkzeug (`OverlayToolChanged`), Marker-Liste (`MarkersChanged`) und Marker-Interaktion (`MarkerInteractionChanged`). Die ursprünglichen fünf behalten ihre relative Reihenfolge; die beiden Marker-Ereignisse werden in dieser Reihenfolge nach `OverlayToolChanged` angehängt, und die Basis eines neuen Listeners ist der aktuelle Zustand (die Historie wird nicht erneut abgespielt).
- `HotkeyKey`, `HotkeyAction`, `HotkeyBinding` und `HotkeyBindings` unterstützen das Überschreiben von Tasten innerhalb eines fokussierten Charts, das Deaktivieren integrierter Tasten und das Ausführen vordefinierter Chart-Aktionen. `ChartConfig.hotkeys` liefert die Standardwerte; `hotkeys()` und `set_hotkeys()` ersetzen die Bindungen zur Laufzeit.
- `KLineChartView::export_svg` exportiert eine aufgelöste Szene als SVG-String, ohne auf einen Fenster-Screenshot angewiesen zu sein.
- Grundlegende Barrierefreiheit: Tab-Fokusnavigation, Tastaturbedienung und der Text von `accessibility_summary()`.

## Große Datenmengen und Leistung

- Vier LOD-Stufen, 64-bar-Blockzusammenfassungen in `Series`, inkrementelle Indikatorsynchronisierung und exakte Spaltenaggregation ermöglichen Interaktion und Vollansichtsdarstellung von 100k bis 1M Balken.
- Messmethodik, Arbeitslasten und Grenzen finden Sie unter [Leistung](performance.md); diese Seite wiederholt keine Benchmark-Tabellen.

## Benutzerdefinierte Rust-Indikatoren zur Kompilierzeit

Implementieren und kompilieren Sie einen benutzerdefinierten Indikator im eigenen Rust-Crate des Hosts. `IndicatorDefinition` liefert eine stabile ID, einen Anzeigenamen, Parameter-Metadaten und die parametrisierte `build`-Fabrik; `Indicator` / `IndicatorState` liefern Ausgabemetadaten, Warm-up-Länge, inkrementellen `step` und einen `snapshot` fester Größe. `Indicator::recompute_all` hat eine Standardimplementierung, die dieselbe Zustandsmaschine aus einem leeren Zustand erneut abspielt; überschreiben Sie sie nur, wenn eine unabhängige mathematische Referenz benötigt wird.

`IndicatorDefinition` / `IndicatorRegistry` registrieren Definitionen pro `KLineChartView`. Nach `register_indicator` erstellen Sie Instanzen mit `create_registered_indicator` oder `create_registered_indicator_on_axis`; sie greifen auf die Ausgabeschalter der Legende, die Parameterdialoge und die Y-Achsenbindung zurück.

```rust
let id = chart.update(cx, |view, cx| {
    view.register_indicator(Arc::new(HighLowChannelDef))
        .expect("valid custom definition");
    view.create_registered_indicator(
        PaneId(0),
        CustomIndicatorKey::new("example.high-low-channel", [20.0]),
        cx,
    )
    .expect("registered key")
});
```

`IndicatorParamSpec::integer` / `decimal` beschreiben numerische Parameter: ein zur Kompilierzeit festgelegtes `&'static str`-Label, einen Standardwert, einen inklusiven Bereich und eine Ganzzahlbeschränkung. Bei der Registrierung wird zuerst mit den Standardwerten gebaut und die Ausgabemetadaten validiert; bei der Erstellung oder Aktualisierung werden dann die tatsächlichen Parameter validiert. `set_registered_indicator_params` ist der Einstiegspunkt für Aktualisierungen ohne Dialog: Bei Erfolg bleiben Bereich, Achsenbindung und bestehende Ausgabesichtbarkeit erhalten; bei einem Fehler bleibt die alte Instanz unverändert. Die Registrierung beeinflusst nur den aktuellen `KLineChartView`. Das vollständige Beispiel ist [`crates/klinegp-gpui/examples/custom_indicator.rs`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs).

Grenzen der ersten Version: nur numerische Parameter, die vorhandene Zeichen- und Farbsemantik von `OutputSpec` mit Line/Histogram/Circle und nur die aktuelle Chart-Serie (nicht symbol- oder periodenübergreifend). Skripte/DSL/Python, dynamische Bibliotheken, Hot Reload, beliebige neue Grundformen sowie Persistenz- oder Serialisierungsprotokolle Dritter werden nicht unterstützt.

## Bekannte Grenzen

- **Zeitzonen:** Nur feste UTC-Offsets werden unterstützt — keine IANA-Zeitzonen und keine Sommerzeit.
- **Daten:** Es gibt keine echte Marktdatenquelle und keinen Echtzeit-Abonnement-Lebenszyklus; Hosts müssen diese selbst integrieren und die Loader- und Tick-Push-APIs aufrufen.
- **Erweiterbarkeit:** Benutzerdefinierte Indikatoren gibt es nur zur Kompilierzeit. Es gibt keine Skripte/DSL/Python, keine dynamische Bibliothek, kein Hot Reload, keine benutzerdefinierten Grafiken, keine symbol- oder periodenübergreifende Unterstützung und kein Serialisierungsprotokoll Dritter. Eine Registrierung benutzerdefinierter Overlays/Grafiken ist nicht verfügbar. Tastenkürzel bilden nur vordefinierte Aktionen ab — keine Registrierung beliebiger Callbacks und keine globalen Tastenkürzel. Die optionale gruppierte Werkzeugleiste bietet keine eigene Gruppierung, Umordnung oder Suche.
- **Export:** Die Bibliothek exportiert nur über `export_svg` einen SVG-String auf Szenenebene. Es gibt keinen PNG-/JPEG-/BMP-Bitmapexport, kein Kopieren in die Zwischenablage und keine Steuerung des Geräteskalierungsfaktors. Die PNG-Schaltfläche der Web-Vorschau erstellt eine Momentaufnahme des Host-Canvas; das ist Verhalten des Vorschau-Hosts, keine Bibliotheks-API.
- **Ereignisse:** `ChartEventListener` deckt sieben Arten von Zustandsereignissen ab (die ursprünglichen fünf plus `MarkersChanged` und `MarkerInteractionChanged`). Es gibt keine feineren Interaktions-, Design- oder Indikatorereignisdomänen und keine Prioritäten, bedingungsgefilterten oder asynchronen Warteschlangen. Listener verteilen synchron in Registrierungsreihenfolge.
- **Ereignismarkierungen (nicht veröffentlicht, Ziel 0.2.0):** Die erste Version ist schreibgeschützt und zeichnet nur im Haupt-Preisbereich. Sie unterstützt nicht das Erstellen, Bearbeiten, Ziehen oder Löschen von Markern; keine Symbole oder Bilder; keine benutzerdefinierten Formen; kein beliebiges RGB; keinen Rich-Text; keine Marker in Indikatorbereichen; keine Tastaturnavigation pro Marker, keinen Tab-Fokus und keine Barrierefreiheitssemantik; keine Animationen; kein programmatisches Öffnen oder Auswählen; und keine Speicherung in `overlay_store`. Textblasen weichen nur anderen Textblasen aus (sie können Kerzen, Indikatorlinien, Achsen oder die Legende überdecken); dichte Marker können am Rand der Zeichenfläche übersprungen werden. Kartentext verwendet geschätzte Breiten mit Umbruch/Kürzung und kein Scrollen. Nach Änderungen an `Series` müssen Hosts Marker nach Zeitsemantik erneut übergeben; veraltete Anker werden für diesen Frame übersprungen und veraltete Hover-/Aktivzustände werden bereinigt, ohne die Host-Liste zu verändern.
- **Grenzen der Overlay-Bearbeitung:** Das Stilpanel bietet Designfarben, durchgezogene/gestrichelte Linien, voreingestellte Breiten, Füllung, Prozentbeschriftungen und Zurücksetzen; freie RGB-Farben oder Deckkraft, beliebige Linienbreiten, Mehrfachauswahl, Stilübernahme und einen Rückgängig-Verlauf gibt es nicht. Textwerkzeuge verwenden einzeiligen Klartext mit fester Größe von 12px (bis zu 160 Zeichen) und bieten keinen Editor auf der Zeichenfläche, keine IME-Komposition, keine Schriftart- oder Größensteuerung, keinen Rich-Text und keine Drehung. `Brush` speichert höchstens 1024 Anker und bietet keine Griffe pro Punkt, keinen Stiftdruck, keinen Radierer und keinen Rückgängig-Verlauf.
