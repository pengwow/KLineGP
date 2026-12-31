---
title: Einbettung
description: KLineChartView in einen GPUI-Host einbetten, Bereiche und Design konfigurieren, Daten einspeisen, Ereignisse abonnieren und Overlays speichern, mit Links zu den Themenleitfäden.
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

Dieselbe Konfiguration steuert den Chartstil, die anfänglichen Indikatoren, die optionale Overlay-Werkzeugleiste und das Stilpanel, die Anzeigeformatierung, die Sprache, Formatierer, Design-Überschreibungen und Tastenkürzel. Alle Felder und Standardwerte stehen unter [Konfiguration & Layout](api-config.md); die Laufzeitmethoden unter [View-API-Referenz](api-view.md).

## Daten

Der Host liefert alle Marktdaten. Um mit leeren Daten zu beginnen, erstellen Sie eine leere `Series`, übergeben Sie sie an `KLineChartView::new` und speisen die geladenen Balken mit `set_data` ein, sobald sie bereit sind.

Für inkrementelles Laden des Verlaufs bietet `DataLoader` asynchrones Laden mit Anfrage-Tickets und Generationen, automatische Anforderungen älterer Seiten in der Nähe des linken Randes sowie Lade-, Fehler- und Wiederholungszustände. `push_tick` führt einen vom Host gepushten Tick mit dem sich bildenden Balken zusammen oder überführt ihn in einen neuen Balken. KLineGP enthält keinen Marktdaten-Feed und keinen Netzwerk-Client. Der Host bindet seinen eigenen Feed ein und ruft die Loader-, Tick-Push- und Balken-Push-APIs auf; er kann außerdem `DataLoader::subscribe` implementieren, danach verwaltet die Ansicht die Echtzeit-Abonnement-Sitzung automatisch. Loader-, Tick-, Balken-Push- und Paging-APIs finden Sie unter [Datenanbindung](data-integration.md).

## Design und Sprache

Das Argument `Theme` wählt die Chart-Palette: `Theme::dark()` oder `Theme::light()`. `Locale` wählt die eigenen UI-Texte des Charts: `Locale::ZhCn` für vereinfachtes Chinesisch oder `Locale::EnUs` für Englisch. Beide gehören zum Chart und werden vom Host gesteuert — etwa durch Aufruf von `set_theme` oder `set_locale` zur Laufzeit.

`ThemeOverrides`, `DisplayOptions`, `ChartStyle` und die Formatierer werden unter [Design & Darstellung](theming.md) und [Achsen & Formatierung](axes-and-formatting.md) beschrieben.

## Indikatoren und Overlays

Indikatoren haben eigene Leitfäden: [Indikatoren](indicators.md) behandelt die 27 integrierten Indikatoren, Ausgabeschalter in der Legende, Parameterdialoge und die Y-Achsenbindung; [Eigene Indikatoren](custom-indicators.md) behandelt Indikatoren zur Kompilierzeit in Rust. Overlays, Zeichenwerkzeugleiste, Stilpanel und `overlay_store` werden unter [Zeichnen & Overlays](overlays.md) beschrieben.

## Chart-Ereignisse und Marker

`ChartEvent` hat 16 Varianten: `ChartEventListener` liefert die zehn Zustands-Batch-Ereignisse (einschließlich `HistoryChanged`) und die Gesten-/Aktionsereignisse sowie das eigenständige `CustomHotkey` und die beiden Host-Modal-Textbearbeitungsereignisse, mit synchroner Verteilung in Registrierungsreihenfolge, Entfernen per Abonnement-ID und einer Basis für neue Listener, die dem aktuellen Zustand entspricht. Variantenliste, Nutzdaten und Verteilungsreihenfolge stehen unter [Ereignisse](events.md).

Seit 0.2.0 akzeptiert die Ansicht außerdem eine schreibgeschützte Ebene für Ereignismarkierungen, und seit 0.8.0 richtet sich `ChartMarker.pane` auf jeden Bereich im wirksamen Layout (Standard `PaneId(0)`, der Hauptpreisbereich) mit den Formen `Bubble`/`Dot`/`Flag` und `OverlayColor`-Farben. Rufen Sie `KLineChartView::replace_markers` mit einer vollständigen Liste von `ChartMarker`-Werten auf, ziehen Sie sie mit `clear_markers` zurück und lesen Sie sie mit `markers()` wieder aus; `marker_layout_stats()` meldet die Überspringanzahl pro Frame. Marker sind reine Anzeigedaten und von `Overlay`, der Zeichenwerkzeugleiste und `overlay_store` getrennt; Datenmodell, Layout, `marker_store`-Persistenz und Interaktionsregeln stehen unter [Ereignismarkierungen](markers.md).

## Overlay-Persistenz

`klinegp::overlay_store` verwandelt eine Liste von Overlays in versioniertes JSON. `serialize_overlays` validiert und schreibt die aktuelle `OVERLAY_FORMAT_VERSION` (`2`); `deserialize_overlays` akzeptiert die Versionen `1` und `2` (`1..=2`) und lehnt andere Versionen, ungültige Overlays und doppelte IDs ab. Das JSON-Format wird unter [Zeichnen & Overlays](overlays.md) beschrieben.

## Nächste Schritte

- [Funktionen](capabilities.md) — die Funktionsübersicht und die globalen Grenzen.
- [Web-Demo](web-demo.md) — die Browser-Vorschau und ihr lokaler Build.
- [Leitfaden zur Web-Vorschau](https://github.com/pengwow/KLineGP/blob/main/demo/preview-web/README.md) und [Leitfaden zur Desktop-Vorschau](https://github.com/pengwow/KLineGP/blob/main/demo/preview-desktop/README.md) — die beiden Vorschauen im Repository und ihre Bedienelemente.
