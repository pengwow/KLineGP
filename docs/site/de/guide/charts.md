---
title: Charts & Bereiche
description: Chart-Stile, Mehrbereichs-Layout, Letztpreis-Linie, Fadenkreuz-Tooltips und LOD-Rendering-Schwellenwerte.
---

# Charts & Bereiche

Diese Seite beschreibt, was der Hauptpreisbereich zeichnet und wie der Chart in Bereiche zerlegt wird: die sechs `ChartStyle`-Formen, die `ChartLayout`- und `Pane`-Konfiguration, die optionale Letztpreis-Linie, das Fadenkreuz mit seinem OHLC-Tooltip und die Detailstufen-Schwellenwerte, die große Serien responsiv halten. Daten, Indikatoren und Achsenskalen haben eigene Anleitungen; sehen Sie sich die verwandten Links am Ende an.

## Chart-Stile

`ChartStyle` wählt, wie die Hauptserie gezeichnet wird. Es betrifft nur die Kerzenserie des Hauptcharts: Indikatorausgaben, Achsen, der Volumenbereich und die zugrunde liegenden Daten bleiben unverändert. `ChartStyle::CandleSolid` ist der Standard und entspricht der bisherigen Darstellung.

| Stil | Zeichnung |
|---|---|
| `ChartStyle::CandleSolid` | Gefüllte Kerzen mit vollständigen Dochten; der Standard. |
| `ChartStyle::CandleStroke` | Alle Kerzen sind hohle Umrisse, wobei obere und untere Dochte getrennt um den Körper gezeichnet werden. |
| `ChartStyle::CandleUpStroke` | Steigende Kerzen (`close > open`) sind hohl, der Rest ist gefüllt. |
| `ChartStyle::CandleDownStroke` | Fallende Kerzen (`close < open`) sind hohl, der Rest ist gefüllt. |
| `ChartStyle::Ohlc` | Vertikaler Hoch-Tief-Balken mit einem Eröffnungs-Strich links und einem Schluss-Strich rechts, ohne Körperfüllung. |
| `ChartStyle::Area` | Schlusskurs-Polylinie mit halbtransparenter Füllung bis zur Unterkante der Zeichenfläche; isolierte Einzelpunkte zeichnen einen kleinen Punkt. |

- Die Farben kommen aus dem Theme: `close >= open` verwendet `Theme::up` (flache Balken gelten als steigend), sonst `Theme::down`; `Area` verwendet `Theme::series_palette[0]` für seine Linie. Es gibt keine separaten Einstellungen für Rahmen, Docht, flache Balken oder Verlauf.
- `ChartStyle::ALL` listet die sechs Stile in fester Reihenfolge auf: gefüllt, vollständig hohl, steigend hohl, fallend hohl, OHLC, Fläche.
- `ChartStyle::as_str()` liefert den stabilen snake_case-Namen (`candle_solid`, `candle_stroke`, `candle_up_stroke`, `candle_down_stroke`, `ohlc`, `area`), identisch mit der serialisierten Form, für die Anzeige oder Persistenz auf der Host-Seite.
- Zur Laufzeit liest `chart_style()` den aktuellen Stil und `set_chart_style(style, cx) -> bool` schaltet ihn um. Eine echte Änderung macht nur den Szenen-Cache ungültig und fordert ein Neuzeichnen an; sie berührt weder Daten noch den Viewport. `ChartConfig.chart_style` legt den Anfangsstil fest.

## Bereiche und Layout

`ChartLayout { panes, x_axis_height, y_axis_width, gap }` beschreibt die von oben nach unten gestapelten Bereiche, die gemeinsame untere Zeitachse, die Breite der externen Preisachse und den Abstand zwischen Bereichen. Die Layout-Auflösung ist eine reine Funktion; sie panikt nie und klemmt entarteten Platz auf null.

| Konstante | Standard | Bedeutung |
|---|---|---|
| `DEFAULT_TIME_AXIS_HEIGHT` | 28.0 | Höhe der gemeinsamen unteren Zeitachse, logische px. |
| `DEFAULT_PRICE_AXIS_WIDTH` | 76.0 | Breite jeder externen Preisachse, logische px. |
| `DEFAULT_PANE_GAP` | 0.0 | Abstand zwischen benachbarten Bereichen, logische px. |
| `MIN_PANE_HEIGHT` | 60.0 | Minimale Höhe jedes Bereichs, logische px. |
| `DIVIDER_HIT_TOLERANCE` | 4.0 | Halbe Höhe des Trefferbands des Trennbalkens, logische px. |

- `Pane { id: PaneId, kind: PaneKind, height_ratio, y_axes, indicators }` enthält die Bereichs-ID, ihre semantische Art, ihre Höhengewichtung vor der Normalisierung, ihre Preisachsen und die angezeigten Indikatorinstanz-IDs (in Legendereihenfolge).
- `PaneKind` hat drei Varianten: `Main` (Kerzen und Indikatoren des Hauptcharts), `Volume` (Volumen-Unterbereich) und `Indicator(IndicatorId)` (ein an diese Instanz gebundener Indikator-Unterbereich). `PaneId` ist eine undurchsichtige nullbasierte Kennung. Anfangslayouts vergeben sie in Reihenfolge, ein zur Laufzeit erstellter Bereich nimmt die aktuelle maximale ID plus eins (mit Überlaufprüfung), und das Löschen eines Bereichs nummeriert die übrigen nicht neu.
- `ChartLayout::analysis_default()` baut das Analyse-Layout mit vier Bereichen und Verhältnissen `[0.52, 0.16, 0.16, 0.16]`: `PaneId(0)` ist `Main`, gebunden an MA20/MA60, `PaneId(1)` ist `Volume`, gebunden an VOL, `PaneId(2)` ist der MACD-Bereich und `PaneId(3)` der RSI-Bereich. Jeder Bereich nutzt eine einzelne Achse `YAxis::right_linear()`.
- `ChartLayout::single_main()` baut einen einzelnen `Main`-Bereich mit Verhältnis 1.0 und ohne Indikatoren; `ChartConfig::single_pane()` nutzt ihn zusammen mit einer leeren Indikatorliste.
- Trennbalken ziehen: Ein Druck innerhalb von `DIVIDER_HIT_TOLERANCE` (4.0 logische px) um die Grenze zwischen zwei Bereichen startet ein Ziehen, das nur die Höhenverhältnisse dieser beiden benachbarten Bereiche anpasst. Jeder Bereich behält mindestens `MIN_PANE_HEIGHT` (60 logische px); ein Paar, dessen Gesamthöhe zu klein ist, wird gleichmäßig geteilt.
- Die Ansicht stellt `layout()`, `solved_layout()` (das Layout aus dem jüngsten Frame, `None` vor dem ersten Zeichnen) und `resizing_divider()` (den Index des gerade gezogenen Trennbalkens) bereit.
- Laufzeit-Bereiche: `create_indicator_pane(key, PaneInsert, cx)` und `create_registered_indicator_pane(key, PaneInsert, cx)` fügen atomar einen Indikatorbereich samt seiner Instanz hinzu. `PaneInsert::After(PaneId)` fügt nach einem vorhandenen Bereich ein und schlägt ohne Änderungen fehl, wenn das Ziel unbekannt ist; `PaneInsert::End` hängt ans Ende des vollständigen Layouts an. Ein neuer Bereich erhält standardmäßig das Höhenverhältnis 0.16 und eine einzelne rechte lineare Achse, bestehende Verhältnisse bleiben unverändert, und jeder Validierungsfehler hinterlässt weder einen leeren Bereich noch eine Änderung an Indikatorsatz, Layout oder Cache.
- Bereichs-IDs sind stabil: Anfangslayouts vergeben sie in Reihenfolge, ein zur Laufzeit erstellter Bereich nimmt die aktuelle maximale ID plus eins (mit Überlaufprüfung), und das Löschen eines Bereichs nummeriert die übrigen nie neu. `remove_pane(pane, cx)` entfernt einen Nicht-Hauptbereich samt seiner Indikatoren (der Hauptbereich wird abgelehnt); `remove_indicator` entfernt einen Nicht-Hauptbereich weiterhin, sobald sein letzter Indikator fehlt. Wird der maximierte Bereich gelöscht, auch durch diese automatische Entfernung, wird zuerst das vollständige Layout wiederhergestellt.
- `set_pane_height_ratio(pane, ratio, cx)` ändert nur das konfigurierte Gewicht (finites Verhältnis `> 0`); es löst keine Geometrie neu auf und setzt keine Interaktion zurück. `set_pane_maximized(pane, cx)` / `maximized_pane()` maximieren einen Bereich oder stellen mit `None` das vollständige Layout wieder her: Nur ein temporäres Ein-Bereich-Layout wird aufgelöst, während `layout()` die vollständige Konfiguration behält. Verborgene Bereiche liefern `None` für `visible_range`, Pixelumwandlung, `y_axis_layouts`, `axis_scales` und `price_scale`, und `x_axis` folgt dem unteren Rand des maximierten Bereichs.
- Wird der Hauptbereich durch das Maximieren eines anderen Bereichs verborgen, werden Overlays des Hauptbereichs, Ereignismarkierungen des Hauptbereichs, Markerdetailkarten und die Letztpreis-Linie/-Blase weder gezeichnet noch auf Treffer geprüft (`overlay_hit_at` und `overlay_handle_rects` liefern leer, und ein aktives Overlay-Werkzeug kann auf einem Indikatorbereich nicht starten); Marker, deren `pane` der maximierte Bereich ist, werden in dessen Zeichenfläche angeordnet und auf Treffer geprüft, und das Wiederherstellen des Hauptbereichs oder das Aufheben der Maximierung baut diese Ebenen neu auf.
- `PanesChanged` wird ausgelöst, wenn sich das konfigurierte Layout tatsächlich ändert: Pane-Anzahl oder -Reihenfolge, `id`, `kind` oder `height_ratio` eines Panes oder das maximierte Pane; die Nutzlast trägt das vollständige konfigurierte Layout auch im maximierten Zustand und meldet `maximized` separat, während reine Änderungen an `y_axes` oder `indicators` ignoriert werden. `set_pane_height_ratio` löst es bei Erfolg aus, ebenso das Erstellen/Entfernen von Panes, `set_pane_maximized`, `remove_indicator`, wenn es ein Pane entfernt, und das Ende eines Teiler-Drags, wenn sich ein Verhältnis geändert hat.
- Ein Teiler-Drag löst während des Ziehens kein `PanesChanged` aus; bei Loslassen, Maus-Austritt, der den Drag beendet, oder Fokusverlust wird zuerst `PanesChanged` nur dann ausgelöst, wenn sich ein Verhältnis tatsächlich geändert hat, und dann genau ein `PaneDividerDragged` (`divider_index` entspricht `resizing_divider()`, links/rechts sind die benachbarten Pane-IDs zu Drag-Beginn). Ein Loslassen ohne Bewegung löst nur `PaneDividerDragged` aus; ein programmatisches Beenden oder Abbrechen löst kein `PaneDividerDragged` aus (eine Verhältnisänderung während des Ziehens kann dennoch in einem späteren oder unmittelbaren `PanesChanged` erscheinen).

`ChartConfig.responsive_price_axis` (Standard `false`) schaltet die Preisachse unter einer Viewport-Breite von 1280 logischen px auf einen kompakten Stil um, einschließlich 56 px Achsbreite sowie kleinerer Tick- und Blasentexte; die konfigurierte `layout.y_axis_width` bleibt die Breitbild-Basis. Die genauen Schwellen und Größen finden Sie in [Konfiguration & Layout](api-config.md).

## Letztpreis-Linie

`ChartConfig.show_last_price_line` ist standardmäßig `false`. Wenn aktiviert, zeichnet der Hauptbereich eine horizontale gestrichelte Linie am letzten Schlusskurs und zeigt ein gleichfarbiges Label an der rechten Preisachse.

- Die Linie folgt dem Schlusskurs des letzten Balkens und wird durch `push_tick` und `set_data` aktualisiert; wenn der Preis den sichtbaren Bereich verlässt, werden Linie und Label ausgeblendet, statt an den Rand geklemmt zu werden.
- Sie ist ein Anzeige-Primitiv, das über die Zeichenfläche gezeichnet wird, und kein editierbares Overlay: Sie steht nicht in der Overlay-Liste und kann weder ausgewählt, gezogen, umgestaltet noch gelöscht werden.
- Die rechte Kante der Label-Blase sitzt an der rechten Kante der Preisachse, und ihre Breite ist nie kleiner als die Achsbreite. Ist die Achse zu schmal, dehnt sich die Blase nach links in die Hauptzeichnungsfläche aus; ihre Breite wird aus dem reservierten Text vor dem Falten nachgestellter Nullen geschätzt, sodass sie innerhalb desselben Wertebereichs nicht zwischen Ticks flattert.
- Preisachsen-Tick-Beschriftungen, die die Blase vertikal schneiden, werden nicht gezeichnet, sodass die Blase nie teilweise oder doppelte Werte zeigt.

## Fadenkreuz und Tooltips

Das Bewegen des Zeigers aktualisiert das Fadenkreuz, das am nächsten Balken einrastet und `CrosshairChanged` auslöst. Beim Überfahren eines Balkens erscheint der OHLC-Tooltip, standardmäßig mit sieben Zeilen.

- `TooltipFormatter` ersetzt nur Text und Zeilenzahl des Tooltips; er ändert weder Fadenkreuz, Achsenblasen, getroffenen Bereich, Daten noch Viewport.
- Ein Formatierer darf höchstens `MAX_TOOLTIP_LINES = 32` Zeilen liefern; überzählige Zeilen werden auf die ersten 32 gekürzt. Eine leere Liste blendet den Tooltip aus. Wenn eine behaltene Zeile leer ist oder Steuerzeichen (einschließlich Zeilenumbrüchen oder Tabs) enthält, fällt das gesamte Ergebnis auf die integrierten sieben Zeilen zurück.
- Solange die angeheftete Detailkarte einer Ereignismarkierung sichtbar ist, wird der OHLC-Tooltip unterdrückt; nach dem Schließen der Karte kehrt das ursprüngliche Verhalten des `TooltipFormatter` zurück.

## LOD und große Daten

`LodLevel` wählt eine Zeichenstrategie anhand von `bar_width` (logische px pro Balken). `decide_lod(bar_width)` ordnet den Wert einer Stufe zu; NaN, negative Werte und 0 werden zu `Column`.

| Stufe | `bar_width` (logische px pro Balken) | Zeichnung |
|---|---|---|
| `LodLevel::Full` | `>= 3.0` | Körper-Quad plus Docht-Linie pro Balken. |
| `LodLevel::Thin` | `[1.5, 3.0)` | Ein-Pixel-Körper plus Docht-Linie. |
| `LodLevel::Line` | `[0.6, 1.5)` | Nur vertikale Hoch-Tief-Linie. |
| `LodLevel::Column` | `< 0.6` (auch NaN, negativ oder 0) | Aggregation pro Pixelspalte; eine vertikale Linie pro Spalte. |

- `ChartStyle`-Rückfall: Jeder Stil außer `Area` fällt in `Thin` auf den dünnen Körper zurück; alle Stile fallen in `Line` und `Column` auf vertikale Hoch-Tief-Linien oder Aggregation pro Spalte zurück.
- `Area` zeichnet in `Full` und `Thin` die Schlusskurs-Polylinie und Füllung und nutzt in `Line` und `Column` denselben dichten Rückfall, sodass hohe Dichte nie Kosten für Umriss oder Füllung pro Balken verursacht.
- `Series` hält für geschlossene Balken `64-bar`-Blockzusammenfassungen vor (globale Extreme sowie Minimum/Maximum/Eröffnung/Schluss pro Block). Zusammen mit inkrementeller Indikatorsynchronisation und exakter Aggregation pro Spalte halten sie große Serien schnell; siehe [Leistung](performance.md) für die festen Workloads und Gates.

## Beispiel: Anfangsstil, Umschalten zur Laufzeit und Abfragen

Legen Sie die Ausgangsform in `ChartConfig` fest und schalten Sie sie zur Laufzeit nach dem Erstellen der Ansicht um:

```rust
let config = ChartConfig {
    chart_style: ChartStyle::CandleStroke,
    show_last_price_line: true,
    ..ChartConfig::default()
};
// Switch styles at runtime: only the scene cache is invalidated and a repaint requested.
view.set_chart_style(ChartStyle::Ohlc, cx);
```

`chart_style()` liefert den aktuellen Wert, `set_chart_style` liefert `false`, wenn der Stil unverändert ist, und keiner der Aufrufe ändert Daten, Indikatoren, Overlays oder den Viewport. Die Bereichsgeometrie lässt sich über `layout()` und `solved_layout()` abfragen, Trennbalken-Züge über `resizing_divider()`.

## Grenzen

- Kerzenfarben sind auf `Theme::up` und `Theme::down` festgelegt, `Area` auf `Theme::series_palette[0]`; es gibt keine separaten Einstellungen für Rahmen, Docht, flache Balken oder Verlauf.
- Die Letztpreis-Linie dient nur der Anzeige: Sie ist kein Overlay, kann nicht bearbeitet werden und verschwindet, wenn der letzte Preis außerhalb des sichtbaren Achsenbereichs liegt.
- Die minimale Bereichshöhe beträgt 60 logische px; ist der verfügbare Platz zu klein, entarten Bereiche zu einer gleichmäßigen Teilung statt zu paniken.
- Solange eine Markierungs-Detailkarte angeheftet ist, wird der OHLC-Tooltip unterdrückt.

## Verwandte Themen

- [Konfiguration & Layout](api-config.md) — `ChartConfig`-Felder einschließlich `chart_style`, `show_last_price_line`, `layout` und `single_pane`.
- [Achsen & Formatierung](axes-and-formatting.md) — `YAxis`, Preisskalenmodi und Label-Formatierer.
- [Design & Darstellung](theming.md) — die Theme-Tokens, die Kerzen, Flächenfüllung und Letztpreis-Linie färben.
- [Leistung](performance.md) — die LOD-Stufen, `64-bar`-Blockzusammenfassungen und Regressions-Gates.
- [Zeichnen & Overlays](overlays.md) — wie sich die Letztpreis-Linie von editierbaren Overlays unterscheidet.
- [View-API-Referenz](api-view.md) — die vollständige Methodenliste für Layout-, Stil- und Exportabfragen.
