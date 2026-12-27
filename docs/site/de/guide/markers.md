---
title: Ereignismarkierungen
description: Vom Host verwaltete schreibgeschützte Ereignismarkierungen — ChartMarker-Datenmodell, Validierung, Layout, Interaktion und Grenzen.
---

# Ereignismarkierungen

Die Ebene der Ereignismarkierungen zeichnet optionale schreibgeschützte Anmerkungen, die der Host besitzt und liefert. Marker sind Anzeigedaten, die im Haupt-Preisbereich gezeichnet werden. Sie sind vollständig getrennt von `Overlay`, der Zeichenwerkzeugleiste und `overlay_store` und tragen keine eingebaute Kauf-, Verkaufs-, Order- oder Strategie-Semantik.

## Einordnung

- Der Host besitzt die Markerdaten und übergibt eine vollständige Liste an die Ansicht. Nichts wird angezeigt, bis der Host `replace_markers` aufruft.
- Marker sind reine Anzeigedaten und gelangen nie in die `Overlay`-Liste, die Zeichenwerkzeuge oder `overlay_store`.
- Marker werden nur im Haupt-Preisbereich gezeichnet. Indikatorbereiche, Volumenbereiche und andere Bereiche rendern keine Marker.
- Die Ansicht weist niemals Marker-IDs zu, schreibt die Liste nicht um, sortiert sie nicht und persistiert sie nicht; der Host vergibt IDs und behält seine eigene Reihenfolge.

## Datenmodell

`ChartMarker` ist die Dateneinheit. Seine Felder sind:

| Feld | Typ | Bedeutung |
|---|---|---|
| `id` | `MarkerId` | Vom Host vergebene stabile Kennung (`MarkerId(pub u64)`); muss innerhalb der Liste eindeutig sein. |
| `anchor` | `MarkerAnchor` | Wo die Blase haftet: am Hoch-/Tiefpunkt eines Balkens oder an einem exakten Zeit- und Preispunkt. |
| `label` | `String` | Kurzer Text innerhalb der Blase. |
| `style` | `MarkerStyle` | Farbauswahl aus der Theme-Palette. |
| `detail` | `Option<MarkerDetail>` | Optionaler strukturierter Text für Hover-Zusammenfassung und angeheftetes Detail; Marker ohne Detail sind nicht interaktiv. |

`MarkerAnchor` wählt einen von zwei Anhänge-Modi:

| Variante | Felder | Bedeutung |
|---|---|---|
| `MarkerAnchor::Bar` | `{ time_ms: f64, side: MarkerSide }` | Haftet am Hoch oder Tief des Balkens, dessen Zeitstempel exakt `time_ms` entspricht. Existiert in der aktuellen `Series` kein Balken mit genau diesem Zeitstempel, wird der Marker nur für diesen Frame übersprungen. |
| `MarkerAnchor::Point` | `{ time_ms: f64, price: f64, side: MarkerSide }` | Haftet an einem exakten kontinuierlichen Zeit- und Preispunkt unter Verwendung der Hauptpreisskala. |

Unterstützende Typen:

- `MarkerSide::{Above, Below}` platziert die Blase über oder unter dem Anker; ein `Bar`-Anker verwendet das Hoch des Balkens für `Above` und sein Tief für `Below`.
- `MarkerStyle { color_index: u8 }` indiziert die 8-farbige `series_palette` des Themes und muss in `0..8` liegen; der Standard ist 0.
- `MarkerDetail { title: Option<String>, summary: Option<String>, lines: Vec<String> }` enthält den Kartentext. Ein fehlender `title` fällt auf das `label` des Markers zurück; eine fehlende `summary` verwendet den ersten Eintrag von `lines`; mindestens ein Textelement muss vorhanden sein.

`ChartMarker::new(id, anchor, label)` erstellt und validiert einen Marker mit Standardstil und ohne Detail. `with_style` und `with_detail` hängen Stil und Detail an; `validate()` prüft jedes Feld.

## Validierungsgrenzen

| Regel | Grenze |
|---|---|
| Marker-ID | Innerhalb der Liste eindeutig; doppelte IDs schlagen mit `MarkerError::DuplicateId` fehl. |
| Blasenbeschriftung | Nicht leerer einzeiliger Text ohne Steuerzeichen, höchstens 32 Zeichen. |
| Detailtitel | Höchstens 64 Zeichen. |
| Detailzusammenfassung | Höchstens 120 Zeichen. |
| Detailzeilen | Höchstens 8 Einträge, jeder höchstens 160 Zeichen. |
| Farbindex | `color_index < 8`; sonst `MarkerError::InvalidColorIndex`. |
| Ankernummern | `time_ms` und `price` müssen endlich sein; sonst `MarkerError::NonFiniteAnchor`. |

`validate_markers(&[ChartMarker]) -> Result<(), MarkerError>` validiert jeden Marker und lehnt doppelte IDs ab, wobei der erste Fehler zurückgegeben wird. Fehler können Felder über `MarkerTextField::{Label, Title, Summary, DetailLine}` und `MarkerAnchorField::{TimeMs, Price}` benennen.

| `MarkerError`-Variante | Bedeutung |
|---|---|
| `DuplicateId { id }` | Dieselbe `MarkerId` erscheint mehr als einmal in der Liste. |
| `InvalidLabel` | Die Beschriftung ist leer, nur Leerraum, mehrzeilig oder enthält Steuerzeichen. |
| `InvalidDetail` | Das Detail enthält keinen Text, eine leere oder Steuerzeichen enthaltende Zeile oder zu viele Zeilen. |
| `TextTooLong { field, max_chars }` | Ein Textfeld überschreitet seine Zeichengrenze. |
| `InvalidColorIndex { color_index }` | Der Palettenindex ist 8 oder größer. |
| `NonFiniteAnchor { field }` | Eine Ankerkoordinate ist nicht endlich. |

## Übergeben und validieren

| Ansichtsmethode | Verhalten |
|---|---|
| `replace_markers(markers, cx)` | Validiert zuerst die vollständige Liste mit `validate_markers` und liefert `Result<(), MarkerError>`. Bei einem Fehler bleiben alte Marker, Interaktionszustand, Cache und Ereignisse unverändert. Eine identische Liste ist wirkungslos. Bei Erfolg erhöht sich die Marker-Revision; gehoverte oder angeheftete IDs überleben nur, wenn die ID noch existiert und noch ein `MarkerDetail` besitzt, und ein vorhandener angehefteter Marker löscht den gehoverten Marker. |
| `clear_markers(cx)` | Löscht alle Marker sowie Hover- und angehefteten Zustand; liefert `false`, wenn die Liste bereits leer ist. |
| `markers()` | Liefert die aktuellen Marker in Host-Reihenfolge; leer, bis `replace_markers` aufgerufen wird. |
| `hovered_marker()` | Marker-ID, die aktuell eine Hover-Zusammenfassung zeigt, oder `None`. |
| `active_marker()` | Marker-ID, deren Detailkarte angeheftet ist, oder `None`. |
| `dismiss_marker_detail(cx)` | Schließt nur die angeheftete Detailkarte; liefert `false`, wenn kein Marker angeheftet ist. Sie ändert die Markerliste nicht und setzt keinen gehoverten Marker. |

- Die Validierung ist transaktional: Die Ansicht berechnet und validiert die gesamte Liste, bevor sie einen Zustand berührt, sodass ein einzelner ungültiger Marker die gesamte Übergabe ablehnt.
- Die Ansicht behält die Host-Reihenfolge und weist IDs weder neu zu noch ordnet sie um.
- Eine erfolgreiche Übergabe macht den Szenen-Cache ungültig, fordert ein Neuzeichnen an und löst die passenden Marker-Ereignisse aus.

```rust
use klinegp::{ChartMarker, MarkerAnchor, MarkerDetail, MarkerId, MarkerSide, MarkerStyle};

let marker = ChartMarker::new(
    MarkerId(1),
    MarkerAnchor::Bar {
        time_ms: 1_704_067_200_000.0,
        side: MarkerSide::Above,
    },
    "Earnings",
)
.expect("valid marker")
.with_style(MarkerStyle { color_index: 3 })
.with_detail(MarkerDetail {
    title: Some("Q4 earnings".to_owned()),
    summary: Some("Revenue beat guidance".to_owned()),
    lines: vec![
        "Revenue +12% year over year".to_owned(),
        "Guidance raised".to_owned(),
    ],
});

view.replace_markers(vec![marker], cx).expect("valid markers");
```

## Layout und Kollisionsvermeidung

- Die Blasenmaße sind fest: 12px Schrift, 22px Höhe, 8px linkes und rechtes Innenpolster, 11px Eckenradius, 8px Abstand zum Anker, 4px Stapelabstand auf derselben Seite, 4px Einzug von den Zeichenflächenrändern und eine 1px Hinweislinie.
- Blasen auf derselben Seite werden deterministisch in Host-Reihenfolge angeordnet; droht eine Blase zu kollidieren, rücken spätere Blasen der Liste weiter nach außen.
- Ein Marker wird für den aktuellen Frame übersprungen, wenn keine gültige Position existiert, der exakte Balken fehlt, der Anker außerhalb der Zeichenfläche liegt oder die Blase breiter als die Zeichenfläche ist. Überspringen verändert die Host-Liste nie.
- Blasen weichen nur anderen Blasen aus. Sie können Kerzen, Indikatorlinien, Achsen-Ticks oder die Legende überdecken.
- Die Detailkarte verwendet geschätzte Textbreiten mit Umbruch und Kürzung; sie scrollt nicht. Ihre maximale Breite ist `MARKER_CARD_MAX_WIDTH` (320 logische px), zusätzlich begrenzt durch die Zeichenflächenbreite.

## Interaktion

- Nur Marker mit einem `MarkerDetail` sind interaktiv. Marker ohne Detail zeichnen zwar ihre Blasen, ignorieren aber Hover und Klick.
- Das Überfahren einer interaktiven Blase zeigt eine Zusammenfassungskarte. Ein linker Klick heftet den Marker an und öffnet die vollständige Karte mit Titel, Zusammenfassung und jeder Detailzeile.
- Das Klicken auf eine andere interaktive Blase wechselt den angehefteten Marker. Das Klicken auf die aktuell angeheftete Blase hebt die Anheftung auf und kehrt zum Hover zurück.
- Ein Klick innerhalb der Karte wird verbraucht und hält die Karte offen. Ein Klick außerhalb oder `Escape` schließt die angeheftete Karte.
- Solange eine Markerkarte sichtbar ist, wird der OHLC-Tooltip unterdrückt; nach dem Schließen der Karte kehrt der ursprüngliche `TooltipFormatter` zurück.
- Das Verlassen des Zeigers oder der Fokusverlust löscht nur den Hover und behält einen angehefteten Marker.
- Wird ein Marker entfernt, verliert er sein Detail oder kann er nicht gezeichnet werden, wird ungültiger Hover- oder angehefteter Zustand bereinigt, ohne die Host-Liste zu schreiben.

## Rückzugsregeln

Die Marker-Interaktion weicht Interaktionen mit höherer Priorität:

- Ein aktives Zeichenwerkzeug, Overlay-Objekte oder -Handles sowie eine aktive Zeichen- oder Ziehsitzung.
- Ziehen von Trennlinien zwischen Bereichen, ein offener Parameterdialog und das Overlay-Stilpanel.
- Ein aufgeklapptes gruppiertes Werkzeugleistenmenü.

Solange eine dieser Interaktionen aktiv ist, wird der Hover gelöscht und Klicks gehen an den normalen Trefferprüfungspfad weiter.

## Ereignisse

Markeränderungen werden über zwei `ChartEvent`-Varianten gemeldet:

- `MarkersChanged { markers: Vec<ChartMarker> }` wird ausgelöst, wenn `replace_markers` oder `clear_markers` die Liste tatsächlich ändert.
- `MarkerInteractionChanged { hovered_marker: Option<MarkerId>, active_marker: Option<MarkerId> }` wird ausgelöst, wenn sich Hover- oder angehefteter Zustand ändert.

Nutzlasten, Dispatch-Reihenfolge und Abonnement-APIs finden Sie unter [Ereignisse](events.md). Hosts, die `replace_markers` nie aufrufen, erhalten keine Marker-Ereignisse.

## Grenzen

- Marker sind schreibgeschützt: Es gibt kein Erstellen, Bearbeiten, Ziehen oder Löschen von Markern im Chart.
- Marker werden nur im Haupt-Preisbereich gezeichnet; Indikatorbereiche und andere Bereiche werden nicht unterstützt.
- Keine Symbol- oder Bildgrafiken, keine eigenen Formen, keine beliebigen RGB-Farben, kein Rich-Text und keine Animationen; nur der 8-Farben-Palettenindex ist verfügbar.
- Es gibt keine Tastaturnavigation pro Marker, keinen Tab-Fokus und keine Barrierefreiheitssemantik; Marker können nicht programmatisch geöffnet oder ausgewählt werden.
- Marker werden nicht in `overlay_store` geschrieben. Nach Änderungen an `Series` muss der Host Marker nach Zeitsemantik erneut übergeben; veraltete Anker werden für den Frame übersprungen.
- Kartentext verwendet geschätzte Breiten und Kürzung ohne Scrollen; dichte Marker können an den Zeichenflächenrändern übersprungen werden.

## Verwandte Themen

- [Ereignisse](events.md) — die sieben Chart-Ereignisse und wie Marker-Ereignisse zugestellt werden.
- [Zeichnen & Overlays](overlays.md) — Benutzergezeichnete Objekte, getrennt von schreibgeschützten Markern.
- [Funktionen](capabilities.md) — die vollständige Funktionsfläche und globale Grenzen.
- [View-API-Referenz](api-view.md) — die gruppierten Marker-Methoden an `KLineChartView`.
