---
title: Einbettung
description: KLineChartView in einen GPUI-Host einbetten, Bereiche und Designs konfigurieren, Daten einspeisen, Chart-Ereignisse abonnieren und Overlays dauerhaft speichern.
---

# Einbettung

KLineGP wird als GPUI-Entity in eine Anwendung eingebettet, die das Fenster besitzt. Der Host erstellt die `Entity<KLineChartView>`, hält sie in seinem eigenen Zustand und bindet sie in `Render` in sein Layout ein. KLineGP zeichnet den Chart in die ihm zugewiesenen Grenzen.

## Minimaler Host

Der Host erstellt das Fenster und die `Entity` und bindet dann die Chart-Entity in `Render` in sein Layout ein. Ein minimales Beispiel zum Einbinden:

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

Dieses Beispiel bindet nur die Entity ein. Eine echte Anwendung erstellt weiterhin ihr Plattformfenster und ihre Anwendung innerhalb von `gpui_platform::application()` und ordnet den Host in ihrem Layout an. Ein ausführbares Fenster, das dies tut, finden Sie im [`basic_candles`-Beispiel](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/basic_candles.rs).

## Konfiguration

`ChartConfig::default()` erzeugt das Analyse-Layout mit vier Bereichen: Hauptchart, Volumen, MACD und RSI. `ChartConfig::single_pane()` behält die übrigen Standardwerte bei, verwendet aber nur einen Hauptbereich ohne gebundene Indikatoren.

Dieselbe Konfiguration steuert den Chartstil, die anfänglichen Indikatoren, die optionale Overlay-Werkzeugleiste und das Stilpanel für das ausgewählte Overlay, die Anzeigeformatierung, die Sprache, Tick- und Tooltip-Formatierer, Design-Überschreibungen und Tastenkürzel. Viele Felder lassen sich auch über Laufzeitmethoden der Ansicht ändern.

## Daten

Der Host liefert alle Marktdaten. Um mit leeren Daten zu beginnen, erstellen Sie eine leere `Series`, übergeben Sie sie an `KLineChartView::new` und speisen die geladenen Balken mit `set_data` ein, sobald sie bereit sind.

`Series` unterstützt abgeschlossene Balken, einen sich bildenden Balken, eine optionale zusätzliche Umsatzspalte und selbstskalierende Zusammenfassungen. `Period` bietet die festen Perioden, wobei alle Zeitangaben in UTC-Millisekunden vorliegen.

Für inkrementelles Laden des Verlaufs bietet `DataLoader` asynchrones Laden mit Anfrage-Tickets und Generationen zum Verwerfen veralteter Antworten, automatische Anforderungen älterer Seiten in der Nähe des linken Randes, Lade-, Fehler- und Wiederholungszustände sowie den Wechsel von Symbol und Periode. `push_tick` führt einen vom Host gepushten Tick mit dem sich bildenden Balken zusammen oder überführt ihn in einen neuen Balken; der vorgelagerte Feed ist dafür zuständig, Ticks den Periodenintervallen zuzuordnen. KLineGP enthält keinen Marktdaten-Feed und keinen Abonnement-Lebenszyklus — der Host bindet seinen eigenen ein und ruft die Loader- und Tick-Push-APIs auf.

## Design und Sprache

Das Argument `Theme` wählt die Chart-Palette: `Theme::dark()` oder `Theme::light()`. `Locale` wählt die eigenen UI-Texte des Charts: `Locale::ZhCn` für vereinfachtes Chinesisch oder `Locale::EnUs` für Englisch. Beide gehören zum Chart und werden vom Host gesteuert — etwa durch Aufruf von `set_theme` oder `set_locale` zur Laufzeit. `ThemeOverrides` wendet partielle Token-Überschreibungen an und kann sie zurücksetzen; `DisplayOptions` deckt Anzeigegenauigkeit, Tausendertrennzeichen und Zeitzonenverschiebungen ab.

## Chart-Ereignisse

`ChartEvent` und `ChartEventListener` decken sieben Arten von Zustandsänderungen ab: sichtbarer Bereich (`VisibleRangeChanged`), Fadenkreuz (`CrosshairChanged`), Overlay-Liste (`OverlaysChanged`), aktuelle Auswahl (`SelectionChanged`), aktives Zeichenwerkzeug (`OverlayToolChanged`), Marker-Liste (`MarkersChanged`) und Marker-Interaktion (`MarkerInteractionChanged`). Die ursprünglichen fünf behalten ihre relative Reihenfolge; die beiden Marker-Ereignisse werden nach `OverlayToolChanged` angehängt, und die Ausgangsbasis eines neuen Listeners ist der aktuelle Zustand (die Historie wird nicht erneut abgespielt). Ein Listener unterstützt die gemeinsame synchrone Verteilung an mehrere Callbacks in Registrierungsreihenfolge, das Entfernen per Abonnement-ID und das Leeren; die Ansicht stellt dynamische Abonnement-APIs mit Basis-Semantik bereit.

Die Ansicht auf `main` akzeptiert für die nächste Version 0.2.0 (noch nicht veröffentlicht) außerdem eine schreibgeschützte Ebene für Ereignismarkierungen im Haupt-Preisbereich. Rufen Sie `KLineChartView::replace_markers` mit einer vollständigen Liste von `ChartMarker`-Werten auf (transaktionale Validierung über `ChartMarker::validate` / `validate_markers`; eine identische Liste ist ein No-op), ziehen Sie sie mit `clear_markers` zurück und lesen Sie sie mit `markers()` in Host-Reihenfolge zurück. Marker verwenden `MarkerAnchor::Bar` oder `MarkerAnchor::Point` mit `MarkerSide::Above` / `MarkerSide::Below`; ein optionales `MarkerDetail` ergänzt eine Zusammenfassung beim Überfahren mit der Maus und eine per Klick fixierte Detailkarte, und eine geöffnete Markerkarte unterdrückt den OHLC-Tooltip bis zu ihrem Schließen. Marker sind reine Anzeigedaten und von `Overlay`, der Zeichenwerkzeugleiste und `overlay_store` getrennt; die vollständigen Verhaltensweisen und Grenzen finden Sie unter [Funktionen](capabilities.md).

## Overlay-Persistenz

`klinegp::overlay_store` verwandelt eine Liste von Overlays in versioniertes JSON. `serialize_overlays` validiert und schreibt die aktuelle `OVERLAY_FORMAT_VERSION` (1); `deserialize_overlays` lehnt unbekannte Versionen, ungültige Overlays und doppelte IDs ab. Overlays behalten ihre Anker in Datenkoordinaten und ihren Stil im Dokument.

## Nächste Schritte

- [Funktionen](capabilities.md) — die vollständige Funktionsliste und die bekannten Grenzen.
- [Web-Demo](web-demo.md) — die Browser-Vorschau und ihr lokaler Build.
- [Leitfaden zur Web-Vorschau](https://github.com/pengwow/KLineGP/blob/main/demo/preview-web/README.md) und [Leitfaden zur Desktop-Vorschau](https://github.com/pengwow/KLineGP/blob/main/demo/preview-desktop/README.md) — die beiden Vorschauen im Repository und ihre Bedienelemente.
