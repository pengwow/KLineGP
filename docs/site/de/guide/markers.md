---
title: Ereignismarkierungen
description: Vom Host verwaltete schreibgeschützte Ereignismarkierungen — ChartMarker-Bereiche, Bubble/Dot/Flag-Formen, marker_store-JSON, Layoutstatistik, Validierung und Tastaturnavigation.
---

# Ereignismarkierungen

Die Ebene der Ereignismarkierungen zeichnet optionale schreibgeschützte Anmerkungen, die der Host besitzt und liefert. Marker sind Anzeigedaten: Jedes `ChartMarker` nennt über `pane` den Bereich, zu dem es gehört (Standard `PaneId(0)`, der Hauptpreisbereich), sodass ein Marker am Hauptbereich oder an einem beliebigen Indikator-/Volumenbereich im wirksamen Layout haften kann. Sie sind vollständig getrennt von `Overlay`, der Zeichenwerkzeugleiste und `overlay_store` und tragen keine eingebaute Kauf-, Verkaufs-, Order- oder Strategie-Semantik.

## Einordnung

- Der Host besitzt die Markerdaten und übergibt eine vollständige Liste an die Ansicht. Nichts wird angezeigt, bis der Host `replace_markers` aufruft.
- Marker sind reine Anzeigedaten und gelangen nie in die `Overlay`-Liste, die Zeichenwerkzeuge, `overlay_store` oder `workspace_store`.
- Ein Marker wird nur gezeichnet, wenn sein `pane` im wirksamen Layout existiert, eine gültige Zeichenfläche besitzt und eine primäre `PriceScale` hat. Unbekannte Bereiche, durch Maximieren eines anderen Bereichs verborgene Bereiche und Bereiche ohne primäre Preisskala werden für diesen Frame übersprungen (siehe [Layoutstatistik](#layoutstatistik)).
- Die Ansicht weist niemals Marker-IDs zu, schreibt die Liste nicht um, sortiert sie nicht und persistiert sie nicht; der Host vergibt IDs und behält seine eigene Reihenfolge.

## Datenmodell

`ChartMarker` ist die Dateneinheit. Seine Felder sind:

| Feld | Typ | Bedeutung |
|---|---|---|
| `id` | `MarkerId` | Vom Host vergebene stabile Kennung (`MarkerId(pub u64)`); muss innerhalb der Liste eindeutig sein. |
| `pane` | `PaneId` | Bereich, zu dem der Marker gehört; `PaneId(0)` ist der Hauptpreisbereich. `ChartMarker::new` setzt `PaneId(0)`; `with_pane(pane)` ändert es. |
| `anchor` | `MarkerAnchor` | Wo der Marker haftet: am Hoch-/Tiefpunkt eines Balkens oder an einem exakten Zeit- und Preispunkt. |
| `label` | `String` | Kurzer Text innerhalb von Bubble-/Flag-Formen; bei Dot wird er nicht gezeichnet, bleibt aber der Rückfall für den Detailkartentitel. |
| `style` | `MarkerStyle` | Farbe (`OverlayColor`) und Form (`MarkerShape`). |
| `detail` | `Option<MarkerDetail>` | Optionaler strukturierter Text für Hover-Zusammenfassung und angeheftetes Detail; Marker ohne Detail sind nicht interaktiv. |

`MarkerAnchor` wählt einen von zwei Anhänge-Modi:

| Variante | Felder | Bedeutung |
|---|---|---|
| `MarkerAnchor::Bar` | `{ time_ms: f64, side: MarkerSide }` | Haftet am Hoch oder Tief des Balkens, dessen Zeitstempel exakt `time_ms` entspricht. Existiert in der aktuellen `Series` kein Balken mit genau diesem Zeitstempel, wird der Marker nur für diesen Frame übersprungen. |
| `MarkerAnchor::Point` | `{ time_ms: f64, price: f64, side: MarkerSide }` | Haftet an einem exakten kontinuierlichen Zeit- und Preispunkt unter Verwendung der primären Preisskala des Bereichs. |

Unterstützende Typen:

- `MarkerSide::{Above, Below}` platziert den Marker über oder unter dem Anker; ein `Bar`-Anker verwendet das Hoch des Balkens für `Above` und sein Tief für `Below`.
- `MarkerStyle { color: OverlayColor, shape: MarkerShape }` wählt Farbe und Form. `MarkerStyle::default()` ist `OverlayColor::Palette(0)` mit `MarkerShape::Bubble`. `MarkerStyle::validate()` akzeptiert `OverlayColor::Palette(index)` mit `index < 8` und jedes `OverlayColor::Custom(Color)`-RGBA; ein Palettenindex außerhalb des Bereichs wird auf `MarkerError::InvalidColorIndex { color_index }` abgebildet. Das alte Feld `color_index: u8` wurde in 0.8.0 entfernt — verwenden Sie stattdessen `color: OverlayColor::Palette(n)`.
- `MarkerShape::{Bubble, Dot, Flag}`: `Bubble` (Standard) ist die abgerundete Kapselbeschriftung; `Dot` ist ein fester 8×8-Punkt am Anker; `Flag` ist eine kompakte gepolsterte rechteckige Beschriftung. Geometrie und Ausweichregeln stehen unter [Layout und Kollisionsvermeidung](#layout-und-kollisionsvermeidung).
- `MarkerDetail { title: Option<String>, summary: Option<String>, lines: Vec<String> }` enthält den Kartentext. Ein fehlender `title` fällt auf das `label` des Markers zurück; eine fehlende `summary` verwendet den ersten Eintrag von `lines`; mindestens ein Textelement muss vorhanden sein.

`ChartMarker::new(id, anchor, label)` erstellt und validiert einen Marker mit `pane: PaneId(0)`, Standardstil und ohne Detail. `with_pane`, `with_style` und `with_detail` hängen diese Werte an; `validate()` prüft jedes Feld.

## Validierungsgrenzen

| Regel | Grenze |
|---|---|
| Marker-ID | Innerhalb der Liste eindeutig; doppelte IDs schlagen mit `MarkerError::DuplicateId` fehl. |
| Blasenbeschriftung | Nicht leerer einzeiliger Text ohne Steuerzeichen, höchstens 32 Zeichen. |
| Detailtitel | Höchstens 64 Zeichen. |
| Detailzusammenfassung | Höchstens 120 Zeichen. |
| Detailzeilen | Höchstens 8 Einträge, jeder höchstens 160 Zeichen. |
| Farbe | `MarkerStyle::color` muss `OverlayColor::validate()` bestehen: `Palette(index)` erfordert `index < 8`, sonst `MarkerError::InvalidColorIndex { color_index }`; `Custom`-RGBA wird immer akzeptiert. |
| Ankernummern | `time_ms` und `price` müssen endlich sein; sonst `MarkerError::NonFiniteAnchor`. |

`validate_markers(&[ChartMarker]) -> Result<(), MarkerError>` validiert jeden Marker und lehnt doppelte IDs ab, wobei der erste Fehler zurückgegeben wird. Fehler können Felder über `MarkerTextField::{Label, Title, Summary, DetailLine}` und `MarkerAnchorField::{TimeMs, Price}` benennen. Das Feld `pane` wird nicht von `validate_markers` validiert: `MarkerError` erhält keine pane-Variante, und das Layout überspringt Bereiche, die im wirksamen Layout nicht verfügbar sind.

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
| `marker_layout_stats()` | Liefert `MarkerLayoutStats` aus der zuletzt gebauten Szene; Standardwerte, bevor eine Szene gebaut wurde (GPUI `KLineChartView`). |
| `hovered_marker()` | Marker-ID, die aktuell eine Hover-Zusammenfassung zeigt, oder `None`. |
| `active_marker()` | Marker-ID, deren Detailkarte angeheftet ist, oder `None`. |
| `dismiss_marker_detail(cx)` | Schließt nur die angeheftete Detailkarte; liefert `false`, wenn kein Marker angeheftet ist. Sie ändert die Markerliste nicht und setzt keinen gehoverten Marker. |

- Die Validierung ist transaktional: Die Ansicht berechnet und validiert die gesamte Liste, bevor sie einen Zustand berührt, sodass ein einzelner ungültiger Marker die gesamte Übergabe ablehnt.
- Die Ansicht behält die Host-Reihenfolge und weist IDs weder neu zu noch ordnet sie um.
- Eine erfolgreiche Übergabe macht den Szenen-Cache ungültig, fordert ein Neuzeichnen an und löst die passenden Marker-Ereignisse aus.

```rust
use klinegp::{ChartMarker, MarkerAnchor, MarkerDetail, MarkerId, MarkerShape, MarkerSide, MarkerStyle, OverlayColor, PaneId};

let marker = ChartMarker::new(
    MarkerId(1),
    MarkerAnchor::Bar {
        time_ms: 1_704_067_200_000.0,
        side: MarkerSide::Above,
    },
    "Earnings",
)
.expect("valid marker")
.with_pane(PaneId(1))
.with_style(MarkerStyle {
    color: OverlayColor::Palette(3),
    shape: MarkerShape::Flag,
})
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

`layout_marker_frame_panes(series, viewport, solved, axis_scales, markers, hovered, active)` ordnet jeden wirksamen Bereich an; `layout_marker_frame` und `layout_marker_bubbles` bleiben Ein-Bereich-Wrapper für `PaneId(0)`. Alle Koordinaten sind szenenlokale logische Pixel.

- **Bubble** (Standard): 12px Text, 22px Höhe, 8px linkes/rechtes Innenpolster, 11px Eckenradius, ein 8px-Abstand zum Anker und eine 1px-Hinweislinie. Die Beschriftung ist an der Anker-x zentriert und horizontal auf 4px innerhalb der Zeichenfläche geklemmt; Above-Oberkante ist `anchor.y - 8 - 22`, Below-Oberkante ist `anchor.y + 8`. Bubble ist eine Label-Form und nimmt am Ausweichen teil.
- **Dot**: ein fester `8 × 8`-Punkt (Radius 4), zentriert auf der Ankerprojektion. Er zeichnet keinen Text und keine Hinweislinie, weicht anderen Formen nicht aus und verschiebt sie nicht, und sein Trefferrechteck ist der Begrenzungsrahmen des Punkts. Sein `label` ist weiterhin erforderlich und wird als Rückfall für den Detailkartentitel verwendet.
- **Flag**: eine kompakte rechteckige Beschriftung, 18px hoch, 6px links/rechts Innenpolster, 2px Eckenradius, an der Anker-x zentriert und horizontal auf 4px innerhalb der Zeichenfläche geklemmt; sie verwendet denselben 8px-Abstand und dieselbe 1px-Hinweislinie vom Anker zur Beschriftung wie Bubble. Flag ist eine Label-Form und nimmt am Ausweichen teil.
- Von `klinegp-core` exportierte Geometriekonstanten: `MARKER_DOT_DIAMETER` (8.0), `MARKER_FLAG_HEIGHT` (18.0), `MARKER_FLAG_PAD_X` (6.0), `MARKER_FLAG_RADIUS` (2.0), `MARKER_BUBBLE_HEIGHT` (22.0), `MARKER_BUBBLE_PAD_X` (8.0), `MARKER_BUBBLE_RADIUS` (11.0), `MARKER_ANCHOR_GAP` (8.0), `MARKER_STACK_GAP` (4.0), `MARKER_EDGE_MARGIN` (4.0) und `MARKER_LEADER_WIDTH` (1.0).
- Das Ausweichen ist nach `(pane, side)` gruppiert: Marker in verschiedenen Bereichen kollidieren nie, und jeder Bereich teilt sich in `Above`- und `Below`-Gruppen. Label-Formen (Bubble und Flag) werden einzeln in **Host-Listenreihenfolge** platziert; wenn ein Rechteck ein bereits platziertes schneidet, wird es vom Anker weggeschoben, bis es frei ist oder den 4px-Einzug der Zeichenfläche überschreitet. Bei gleichen Höhen entspricht jeder Schritt der eigenen Höhe der Form plus `MARKER_STACK_GAP` (26px für Bubble, 22px für Flag); bei gemischten Höhen ist die Außenkante des Blockierers die Basis: Above-Oberkante = `blocker.top - MARKER_STACK_GAP - own height`, Below-Oberkante = `blocker.bottom + MARKER_STACK_GAP`, mit mindestens 4px zwischen Nachbarn. Ein Marker ohne Platz wird für diesen Frame übersprungen (`no_slot`); er wechselt nie die Seite und verschiebt nie eine bereits platzierte Form. Dot weicht anderen Formen weder aus noch blockiert es sie, sodass sich Punkte und Labels überlappen dürfen.
- Eine Beschriftung, die breiter als `plot.width - 2 × 4px` ist, wird übersprungen und als `too_wide` gezählt.
- `MarkerFrameLayout.bubbles` behält seinen Namen und enthält jede platzierte Markerform: geordnet nach wirksamer Bereichsreihenfolge und dann nach Host-Listenreihenfolge innerhalb jedes Bereichs (die Form ordnet Marker nicht um). `hit_marker_bubble` durchsucht diese Liste in umgekehrter Reihenfolge, sodass die visuell oberste Form gewinnt. Die Trefferprüfung nutzt das endgültige Layout, sodass Zeichen- und Trefferrechtecke nie auseinanderdriften.
- Pro Frame wird höchstens eine Detailkarte angeordnet; aktiv hat Vorrang vor Hover. Die Karte wird innerhalb der Zeichenfläche des eigenen Bereichs mit den bestehenden Regeln platziert (14px rechts neben der Form, links, wenn sie nicht passt, dann auf 6px Rand geklemmt), und ihre Akzent-/Rahmenfarbe verwendet das aufgelöste `OverlayColor` des Markers; Textbemessung und Kürzung sind unverändert.
- Überspringgründe gelten pro Frame und verändern nie die Host-Liste. Priorität pro Marker: `unknown_pane` (Bereich nicht im wirksamen Layout oder ohne primäre `PriceScale`) → `missing_bar` (Bar-Anker ohne exakten Zeitstempel / fehlende Daten) → `non_finite_anchor` (Projektion nicht endlich) → `outside_plot` (Anker außerhalb der Bereichszeichenfläche) → nur Label-Formen: `too_wide` → `no_slot`.

## Layoutstatistik

`MarkerLayoutStats` wird mit jedem Frame erzeugt und als `MarkerFrameLayout.stats` bereitgestellt; `KLineChartView::marker_layout_stats()` liefert die Statistik der zuletzt gebauten Szene (Standardwerte vor jeder Szene).

| Feld | Bedeutung |
|---|---|
| `total` | Marker in der Host-Liste. |
| `placed` | In diesem Frame platzierte Formen. |
| `skipped` | In diesem Frame übersprungene Marker. |
| `bubbles` / `dots` / `flags` | Platzierte Formen nach Form. |
| `skipped_unknown_pane` | Bereich fehlt im wirksamen Layout oder hat keine primäre Skala. |
| `skipped_missing_bar` | Bar-Anker ohne exakten Zeitstempel oder mit fehlenden Daten. |
| `skipped_non_finite_anchor` | Nicht endliche Projektion/Umrechnung (einschließlich eines nicht endlichen Viewports). |
| `skipped_outside_plot` | Anker außerhalb seiner Bereichszeichenfläche; eine endliche nicht positive `bar_width` wird ebenfalls hier eingeordnet. |
| `skipped_too_wide` | Label-Form breiter als der Zeichenflächen-Einzug erlaubt. |
| `skipped_no_slot` | Keine Ausweichposition innerhalb der Zeichenfläche. |
| `max_stack_depth` | Größte Anzahl erfolgreich platzierter Label-Formen an einem `(pane, side)`, einschließlich der ersten; 0 ohne Label-Formen. Dies ist eine Platzierungszählung, keine Aussage über die Tiefe der Kollisionskette. |

- Invarianten für jeden Frame: `total == placed + skipped`, `skipped == sum of skipped_* fields` und `placed == bubbles + dots + flags`.
- Lebenszyklus: `layout_marker_frame*` hängt die Statistik an `MarkerFrameLayout.stats` an; `BuiltScene.marker_layout` cached sie mit der Szene. `replace_markers`/`clear_markers` und Viewport-Änderungen setzen die Statistik nicht zurück; sie aktualisieren sich nach dem nächsten erfolgreichen Prepaint. Eine Layoutänderung, die den Szenen-Cache leert, liefert Standardwerte, bis diese Szene neu gebaut wird.

## Interaktion

- Nur Marker mit einem `MarkerDetail` sind interaktiv. Marker ohne Detail zeichnen weiterhin, ignorieren aber Hover und Klick.
- Das Überfahren eines interaktiven platzierten Markers zeigt eine Zusammenfassungskarte; das Trefferrechteck ist das endgültige Formrechteck (bei Dot der Begrenzungsrahmen des Punkts). Ein linker Klick heftet den Marker an und öffnet die vollständige Karte mit Titel, Zusammenfassung und jeder Detailzeile.
- Das Klicken auf einen anderen interaktiven Marker wechselt den angehefteten Marker. Das Klicken auf den aktuell angehefteten Marker hebt die Anheftung auf und kehrt zum Hover zurück.
- Ein Klick innerhalb der Karte wird verbraucht und hält die Karte offen. Ein Klick außerhalb oder `Escape` schließt die angeheftete Karte.
- Solange eine Markerkarte sichtbar ist, wird der OHLC-Tooltip unterdrückt; nach dem Schließen der Karte kehrt der ursprüngliche `TooltipFormatter` zurück.
- Das Verlassen des Zeigers oder der Fokusverlust löscht nur den Hover und behält einen angehefteten Marker.
- Wird ein Marker entfernt, verliert er sein Detail oder kann er nicht gezeichnet werden (übersprungen, außerhalb des Sichtbereichs oder kein Platz), wird ungültiger Hover- oder angehefteter Zustand bereinigt, ohne die Host-Liste zu schreiben.
- **Tastaturnavigation** (GPUI): `HotkeyAction::PreviousMarker` und `HotkeyAction::NextMarker` sind standardmäßig unter den nicht modifizierten Tasten an `[` und `]` gebunden. Die navigierbare Menge sind die im aktuellen Layout platzierten Marker (jede Form, jeder Bereich), die ein `MarkerDetail` tragen; sie sind nach Ankerzeit aufsteigend geordnet, bei Gleichstand nach Host-Listenreihenfolge, mit Umlauf an beiden Enden. Ist ein aktiver Marker in der Menge, wechselt Previous/Next zu seinem Nachbarn; ohne einen (oder wenn der aktive Marker veraltet oder nicht in der Menge ist) wählt Next den ersten und Previous den letzten. Die Auswahl setzt `active_marker`, löscht `hovered_marker` und sendet das bestehende `MarkerInteractionChanged`-Ereignis einmal; sie schreibt keine Historie und ändert weder Viewport noch Overlays. Ohne Ziel wird die Taste nicht verbraucht. Angeheftete Karten folgen den bestehenden Karten-/Eingabe-Rückzugsregeln (`marker_cards_allowed`); siehe [Interaktion & Tastenkürzel](interaction.md).

## Persistenz: `marker_store`

`klinegp::marker_store` (auch an der Wurzel des `klinegp`-Crates re-exportiert) wandelt eine vollständige Markerliste in versioniertes JSON und zurück. Es ist ein reiner Codec: Er führt keine Datei-I/O durch, lädt nicht automatisch und ruft nie `replace_markers` an einer Ansicht auf.

- `MARKER_FORMAT_VERSION = 1`; das Dokument ist `{"version":1,"markers":[...]}` mit einem Objekt pro `ChartMarker` mit den Feldern `id`, `pane`, `anchor`, `label`, `style` und `detail`. JSON-Formen: Anker `{"bar":{"time_ms":...,"side":"above"}}` oder `{"point":{"time_ms":...,"price":...,"side":"below"}}`; Stil `{"color":{"palette":2},"shape":"bubble"}` oder `{"color":{"custom":{"r":...,"g":...,"b":...,"a":...}},"shape":"dot"}`; Seiten und Formen verwenden snake_case (`above`/`below`, `bubble`/`dot`/`flag`).
- Öffentliche API: `MarkerEnvelope { version: u32, markers: Vec<ChartMarker> }` mit `new` und `validate`, `serialize_markers(&[ChartMarker]) -> Result<String, MarkerEnvelopeError>` und `deserialize_markers(&str) -> Result<Vec<ChartMarker>, MarkerEnvelopeError>`.
- `MarkerEnvelopeError::{Json(serde_json::Error), UnsupportedVersion { found, expected }, InvalidMarker { index, source }, DuplicateId { index, id }}`; `index` ist die 0-basierte Position in `markers`.
- Strenge: Nur `version == 1` wird akzeptiert (`0` und `2+` liefern `UnsupportedVersion`); unbekannte Felder werden auf jeder Ebene abgelehnt (Envelope, Marker, Stil, Detail und innerhalb von `MarkerAnchor`-Nutzlasten), ebenso unbekannte Enum-Labels und fehlende Felder. Die Validierung entspricht `overlay_store`: zuerst Version, dann ein einzelner Durchlauf über `markers`, der den Marker an seinem 0-basierten Index validiert und seine ID gegen frühere Einträge prüft; der erste Fehler gewinnt (`InvalidMarker { index, source }` oder `DuplicateId { index, id }` für den späteren Eintrag). `serialize_markers` validiert zuerst; jeder Fehler liefert `Err` und weder Teilliste noch JSON.
- `marker_store` v1 ist ein neues Format ohne ältere Versionen zum Migrieren. `overlay_store` v1/v2 sind unverändert, `workspace_store` schreibt v2 und liest weiterhin v1, und Marker sind nicht Teil von Workspace-Snapshots.

## Rückzugsregeln

Die Marker-Interaktion weicht Interaktionen mit höherer Priorität:

- Ein aktives Zeichenwerkzeug, Overlay-Objekte oder -Handles sowie eine aktive Zeichen- oder Ziehsitzung.
- Ziehen von Trennlinien zwischen Bereichen, ein offener Parameterdialog und das Overlay-Stilpanel.
- Ein aufgeklapptes gruppiertes Werkzeugleistenmenü.

Solange eine dieser Interaktionen aktiv ist, wird der Hover gelöscht und Klicks gehen an den normalen Trefferprüfungspfad weiter. Der Parameterdialog und die Hex-Eingabe des Stilpanels verbrauchen Tastatureingaben vor Hotkeys, sodass `[`/`]` nicht navigieren, solange sie aktiv sind; bei aufgeklapptem gruppiertem Werkzeugleistenmenü wählt die Markernavigation weiterhin einen aktiven Marker aus, wenn ein Ziel existiert, die angeheftete Karte bleibt jedoch verborgen, solange `marker_cards_allowed` falsch ist (Parameterdialog, gruppiertes Menü oder Stilpanel offen), passend zu den bestehenden Karten-Rückzugsregeln.

## Ereignisse

Markeränderungen werden über zwei `ChartEvent`-Varianten gemeldet:

- `MarkersChanged { markers: Vec<ChartMarker> }` wird ausgelöst, wenn `replace_markers` oder `clear_markers` die Liste tatsächlich ändert; die Nutzlast trägt die neuen Felder (`pane`, `style.color`, `style.shape`).
- `MarkerInteractionChanged { hovered_marker: Option<MarkerId>, active_marker: Option<MarkerId> }` wird ausgelöst, wenn sich Hover- oder angehefteter Zustand ändert, einschließlich Tastaturnavigation.

Nutzlasten, Dispatch-Reihenfolge und Abonnement-APIs finden Sie unter [Ereignisse](events.md). Hosts, die `replace_markers` nie aufrufen, erhalten keine Marker-Ereignisse. Verknüpfungsgruppen tauschen nie Marker, aktive Marker oder Karten aus.

## Grenzen

- Marker sind schreibgeschützt: Es gibt kein Erstellen, Bearbeiten, Ziehen oder Löschen von Markern im Chart.
- Marker können auf jeden Bereich im wirksamen Layout zielen, aber die Verankerung nutzt nur die primäre Preisachse dieses Bereichs; sekundäre Y-Achsen verankern keine Marker. Durch Maximieren eines anderen Bereichs verborgene Bereiche werden für den Frame übersprungen.
- Nur die drei integrierten Formen sind verfügbar (`Bubble`, `Dot`, `Flag`); es gibt keine eigenen Formen, Symbole, Bilder, Rich-Text oder Animationen, und Dot zeichnet absichtlich keinen Beschriftungstext.
- Farben sind `OverlayColor::Palette(index)` für die 8-farbige `series_palette` oder `OverlayColor::Custom(Color)`-RGBA.
- Tastaturnavigation (`[`/`]`), Hover-Zusammenfassungskarten und angeheftete Detailkarten gibt es nur in GPUI; die TUI verfolgt den Marker-Hover-Zustand, zeichnet aber keine Hover-Zusammenfassungskarte und hat keine feste Detailkarte, keine Tastatur-Markernavigation und keine `ChartLinkGroup`-Verknüpfung (siehe [Terminal-TUI](terminal.md)). Es gibt keinen Tab-Fokus, keine Barrierefreiheitssemantik pro Marker und keine programmatische Öffnungs-/Auswahl-API.
- Marker werden nicht in `overlay_store` oder `workspace_store` geschrieben. Nach Änderungen an `Series` muss der Host Marker nach Zeitsemantik erneut übergeben; veraltete Anker werden für den Frame übersprungen. Verwenden Sie `marker_store` (hostseitig), wenn Persistenz benötigt wird.
- Kartentext verwendet geschätzte Breiten und Kürzung ohne Scrollen; dichte Marker können an den Zeichenflächenrändern übersprungen werden.

## Verwandte Themen

- [Ereignisse](events.md) — die 16 Chart-Ereignisse und wie Marker-Ereignisse zugestellt werden.
- [Zeichnen & Overlays](overlays.md) — Benutzergezeichnete Objekte, getrennt von schreibgeschützten Markern.
- [Funktionen](capabilities.md) — die vollständige Funktionsfläche und globale Grenzen.
- [View-API-Referenz](api-view.md) — die gruppierten Marker-Methoden und `marker_layout_stats()` an `KLineChartView`.
- [Interaktion & Tastenkürzel](interaction.md) — standardmäßige `[`/`]`-Bindungen und `ChartLinkGroup`-Verknüpfung.
