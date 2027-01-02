---
title: Zeichnen & Overlays
description: Die 18 integrierten Overlays, Ankersemantik, Bearbeiten und Einrasten, Stiloptionen, Werkzeugleisten, Auswahl und Transaktionen, Textbearbeitung im Host-Modal, Workspace-Snapshots und versionierte overlay_store-JSON-Persistenz.
---

# Zeichnen & Overlays

KLineGP bringt 18 integrierte Overlay-Werkzeuge zum Zeichnen im Chart mit. Jedes Overlay wird als Anker in Datenkoordinaten gespeichert (Zeit in UTC-Millisekunden plus Preis in rohen Preiseinheiten), nie als Bildschirmpixel, sodass es beim Scrollen, Zoomen, Ändern der Größe und beim Voranstellen älterer Historie an den richtigen Balken haftet. Die Zeichenwerkzeugleiste und das Stilpanel für das ausgewählte Overlay sind über `ChartConfig` ausdrücklich zu aktivieren und standardmäßig aus. Ereignismarkierungen sind eine getrennte schreibgeschützte Ebene und keine Overlays; sie werden nie in `overlay_store` geschrieben.

## Integrierte Werkzeuge

`OverlayKind::ALL` listet die 18 Werkzeuge in Werkzeugleisten-Reihenfolge auf. Die Ankerzahlen entsprechen `OverlayKind::anchor_count()`; `Brush` ist variabel lang (`is_freehand()`), die übrigen sind fest.

| Art | Anker | Beschreibung |
|---|---|---|
| `TrendLine` | 2 | Trendsegment zwischen zwei Ankern. |
| `Ray` | 2 | Strahl, der am ersten Anker beginnt und durch den zweiten verläuft. |
| `HorizontalLine` | 1 | Horizontale Linie auf dem Preis des Ankers über die Hauptzeichnungsfläche. |
| `VerticalLine` | 1 | Vertikale Linie auf der Zeit des Ankers durch die Hauptzeichnungsfläche. |
| `Rect` | 2 | Achsenparalleles Rechteck; unterstützt `fill`. |
| `Fibonacci` | 2 | Fibonacci-Erweiterungsstufen (0, 0.618, 1, 1.272, 1.618, 2.618); unterstützt `fill` und Prozent-Labels. |
| `FibRetracement` | 2 | Fibonacci-Retracement-Stufen (0, 0.236, 0.382, 0.5, 0.618, 0.786, 1); unterstützt `fill` und Prozent-Labels. |
| `HorizontalRay` | 2 | Horizontaler Strahl: beginnt am ersten Anker, der zweite Anker wählt links oder rechts. |
| `HorizontalSegment` | 2 | Horizontales Segment: Preis vom ersten Anker, horizontale Ausdehnung über die Zeiten beider Anker. |
| `VerticalRay` | 2 | Vertikaler Strahl: beginnt am ersten Anker, der zweite Anker wählt aufwärts oder abwärts. |
| `VerticalSegment` | 2 | Vertikales Segment: Zeit vom ersten Anker, vertikale Ausdehnung über die Preise beider Anker. |
| `StraightLine` | 2 | In beide Richtungen unendliche Gerade, auf die Hauptzeichnungsfläche zugeschnitten. |
| `PriceLine` | 1 | Preislinie über die Hauptzeichnungsfläche mit einem formatierten Wert-Label auf der Preisachse. |
| `ParallelChannel` | 3 | Paralleler Kanal: die ersten beiden Anker legen die Basislinie fest, der dritte die parallele Linie; unterstützt `fill`. |
| `ParallelStraightLine` | 3 | Parallele Geraden: die ersten beiden Anker legen die erste unendliche Gerade fest, der dritte die parallele. |
| `Brush` | 1..=1024 | Freihandpinsel: eine kontinuierliche Folge von Zeit-/Preis-Ankern, keine Griffe pro Punkt; der ganze Strich kann gezogen, gesperrt, ausgeblendet oder gelöscht werden. |
| `SimpleAnnotation` | 1 | Textannotation: Ankerpunkt, Führungslinie und Klartext; einzeilig, bis zu 160 Zeichen. |
| `SimpleTag` | 1 | Tag: Ankerpunkt, Führungslinie und ein abgerundetes Tag mit designfarbenem Hintergrund; einzeilig, bis zu 160 Zeichen. |

Bei `HorizontalRay` und `VerticalRay` wählt der zweite Anker nur die Richtung (rechts oder deckungsgleich bedeutet rechts bei horizontalen Strahlen; darunter oder deckungsgleich bedeutet abwärts bei vertikalen Strahlen). `ParallelChannel` und `ParallelStraightLine` nehmen ihre drei Anker in Reihenfolge: Die ersten beiden legen die Richtung fest, der dritte platziert die parallele Linie.

## Erstellen und Bearbeiten

### Werkzeugleisten-Schalter

Die gesamte Werkzeugleisten- und Panel-UI wird über `ChartConfig` ausdrücklich aktiviert:

| Feld | Standard | Wirkung |
|---|---|---|
| `overlay_toolbar` | `false` | Zeichnet die umgebrochene Overlay-Werkzeugleiste über dem Chart (30 logische px pro Zeile). |
| `overlay_toolbar_groups` | `false` | Fasst zusammen mit `overlay_toolbar` die 18 Zeichenwerkzeuge in vier Dropdown-Gruppen zusammen. |
| `theme_toggle` | `false` | Hängt zusammen mit `overlay_toolbar` eine Theme-Umschalttaste am Ende der Werkzeugleiste an. |
| `overlay_style_editor` | `false` | Zeigt das Stil-Editor-Panel oben rechts im Chartbereich, während ein Overlay ausgewählt ist. |

### Programmgesteuerte API

| Methode | Verhalten |
|---|---|
| `create_overlay(kind, anchors, cx) -> Result<OverlayId, OverlayError>` | Erstellt ein fertiges Overlay mit Datenankern, vergibt eine neue ID, nutzt den Standardstil (entsperrt, sichtbar) und liefert die ID. Ein Validierungsfehler ändert nichts. |
| `overlays() -> &[Overlay]` | Alle Overlays in Zeichenreihenfolge. |
| `overlay(id) -> Option<&Overlay>` | Sucht ein Overlay per ID. |
| `selected_overlay() -> Option<OverlayId>` | ID des aktuell ausgewählten Overlays. |
| `select_overlay(id, cx) -> bool` | Wählt ein sichtbares Overlay aus. |
| `delete_selected_overlay(cx) -> bool` | Löscht das ausgewählte Overlay, sofern es nicht gesperrt ist. |
| `remove_overlay(id, cx) -> bool` | Löscht das Overlay mit der angegebenen ID, sofern es nicht gesperrt ist. Eine unbekannte ID oder ein gesperrtes Objekt liefert `false` ohne Nebenwirkungen. Das Löschen des ausgewählten Overlays hebt die Auswahl auf; das aktive Zeichenwerkzeug bleibt erhalten, ein laufender Zeichenentwurf wird verworfen, Zeiger-Transienten und das Fadenkreuz werden zurückgesetzt und ein offenes Gruppierungsmenü wird geschlossen. Die übrige Bereinigung entspricht `delete_selected_overlay`. |
| `set_overlay_locked(id, locked, cx) -> bool` | Sperrt oder entsperrt; gesperrte Objekte können nicht gezogen, umgestaltet oder gelöscht werden. |
| `set_overlay_visible(id, visible, cx) -> bool` | Zeigt oder blendet aus; ausgeblendete Objekte werden nicht gezeichnet und nicht auf Treffer geprüft. Das Ausblenden des ausgewählten Objekts hebt die Auswahl auf. |
| `clear_overlays(cx) -> bool` | Entfernt zwangsweise jedes Overlay (einschließlich gesperrter) und setzt Auswahl und aktives Werkzeug zurück. |
| `replace_overlays(overlays, cx) -> Result<(), OverlayError>` | Ersetzt die gesamte Liste atomar (der Importpfad); ein Validierungsfehler lässt den aktuellen Zustand unverändert. |
| `set_overlay_tool(Option<OverlayKind>, cx) -> bool` | Aktiviert ein einmaliges Zeichenwerkzeug oder `None`, um in den Auswahlmodus zurückzukehren. |
| `active_overlay_tool() -> Option<OverlayKind>` | Das aktive Zeichenwerkzeug, falls vorhanden. |

### Interaktion

- Ein Zeichenwerkzeug wird Anker für Anker platziert: Werkzeug wählen, jeden Anker der Reihe nach platzieren, und das Overlay wird erstellt, sobald die erforderliche Ankerzahl erreicht ist. Wechseln oder Abbrechen des Werkzeugs verwirft einen unfertigen Entwurf.
- Die Treffererkennung prüft zuerst die Ankergriffe des ausgewählten Overlays, dann die Objektkörper in umgekehrter Zeichenreihenfolge. Das Ziehen des ganzen Objekts verschiebt alle Anker zusammen, und Ankergriffe erlauben das Bearbeiten einzelner Anker (der Pinsel hat keine Griffe pro Punkt; der ganze Strich verschiebt sich zusammen).
- Gesperrte Objekte können weiterhin ausgewählt und an ihrem Körper getroffen werden, aber nicht gezogen, umgestaltet oder gelöscht werden.
- Ausgeblendete Objekte werden weder gezeichnet noch an der Treffererkennung beteiligt.
- `overlay_hit_at(position)` und `overlay_handle_rects()` legen Treffererkennung und Griffgeometrie für Hosts offen, die eigene Bedienelemente zeichnen oder automatisierte Eingaben steuern.

### Einrasten

Beim Platzieren oder Ziehen von Ankern rastet die Ansicht Bildschirmpositionen in Datenkoordinaten ein, und zwar mit `SnapOptions`:

| Feld | Standard | Bedeutung |
|---|---|---|
| `snap_ohlc` | `true` | Rastet vertikal auf open/high/low/close des nächstgelegenen Balkens innerhalb `tolerance_px` ein. |
| `price_step` | `Some(1.0)` | Rastet den Preis auf das nächstgelegene Vielfache der Schrittweite ein; `Some(1.0)` bedeutet ganze Preise, `None` deaktiviert es. |
| `bar_center` | Je Werkzeugart | Rastet die Zeit auf die Startzeit `ts` des nächstgelegenen Balkens ein; die Familie der horizontalen/vertikalen Linien ist standardmäßig `true`, andere Werkzeuge `false` (kontinuierliche Zeitabbildung). |
| `crosshair` | `None` | Optionales Fadenkreuz-Ziel; höchste Priorität innerhalb der Toleranz und übernimmt sowohl Zeit als auch Preis. |
| `tolerance_px` | `8.0` | Gemeinsame Bildschirmabstands-Toleranz für OHLC-, Preis-Schritt- und Fadenkreuz-Einrasten, in logischen px. |

`SnapOptions::for_kind(kind)` erzeugt die Standardwerte pro Werkzeug: Werkzeuge mit festen Ankern erhalten OHLC-Einrasten plus Ganzpreis-Schritte (mit `bar_center = true` für die Familie der horizontalen und vertikalen Linien), während `Brush` sowohl OHLC- als auch Preis-Schritt-Einrasten ausschaltet, damit der gezogene Strich seinen rohen Pfad behält. Die Einrast-Priorität ist Fadenkreuz (innerhalb der Toleranz) → nächstgelegener OHLC-Wert → nächstgelegene Preisschrittweite → roher Preis.

### Strukturierte Daten

`Overlay` ist das serialisierbare Modell, das im Chartzustand gespeichert wird:

| Feld | Typ | Bedeutung |
|---|---|---|
| `id` | `OverlayId` | Stabile Kennung; neue Overlays erhalten aufsteigende IDs ab 1. |
| `kind` | `OverlayKind` | Werkzeugart, die Ankerzahl und Geometrie bestimmt. |
| `anchors` | `SmallVec<[DataPoint; 2]>` | Anker in Datenkoordinaten (`DataPoint { time_ms: f64, price: f64 }`, beide endlich); feste Werkzeuge erfordern genau `anchor_count()` Anker, `Brush` akzeptiert 1 bis 1024. |
| `text` | `Option<String>` | Erforderlich für `SimpleAnnotation` und `SimpleTag` (nicht-leere Einzelzeile, höchstens 160 Zeichen); muss bei allen anderen Werkzeugen fehlen. |
| `style` | `OverlayStyle` | Aussehen (siehe unten). |
| `locked` | `bool` | Sperrzustand. |
| `visible` | `bool` | Sichtbarkeit. |

### Erstellungsbeispiel

```rust
let id = view
    .create_overlay(
        OverlayKind::TrendLine,
        [
            DataPoint { time_ms: 1_704_067_200_000.0, price: 100.0 },
            DataPoint { time_ms: 1_704_153_600_000.0, price: 112.5 },
        ],
        cx,
    )
    .expect("valid anchors");
```

`create_overlay` validiert Ankerzahl, Endlichkeit der Anker und Stil, bevor etwas eingefügt wird; bei einem Fehler bleiben Zustand, Auswahl und aktives Werkzeug unverändert. Textwerkzeuge (`SimpleAnnotation`, `SimpleTag`) starten mit dem Platzhaltertext `"Text"` und werden dann mit `set_overlay_text` aktualisiert.

## Stil

`OverlayStyle` steuert das Aussehen jedes Overlays:

| Feld | Typ | Regel und Standard |
|---|---|---|
| `color` | `OverlayColor` | `Palette(u8)` (`0..8` in der 8-farbigen `series_palette`, Standard `Palette(0)`) oder `Custom(Color)` (beliebiges sRGB-RGBA). JSON: `{"palette":0}` oder `{"custom":{"r":1,"g":2,"b":3,"a":128}}`. |
| `line_width` | `f64` | Linienbreite in logischen px, `0.5..=8.0`; Standard `1.5`. |
| `line_style` | `OverlayLineStyle` | `#[non_exhaustive]` `{ Solid, Dashed, Dotted }` (`Solid` Standard, JSON `"solid"` / `"dashed"` / `"dotted"`, beim Lesen auch `"Solid"` / `"Dashed"` / `"Dotted"`). `Dotted` nutzt `Dash { on: 1.5, off: 3.0 }` (SVG `stroke-dasharray="1.5 3"`). Externes `match` auf diesem `#[non_exhaustive]`-Enum braucht einen `_`-Zweig. |
| `fill` | `bool` | Standard `true`; nur `Rect`, `Fibonacci`, `FibRetracement` und `ParallelChannel` nutzen es. |
| `show_labels` | `bool` | Standard `true`; nur `Fibonacci` und `FibRetracement` nutzen es. |

`set_overlay_style(id, style, cx) -> bool` validiert und übernimmt einen neuen Stil; ein ungültiger Stil, eine unbekannte ID oder ein gesperrtes Objekt liefert `false` ohne Zustandsänderung. `set_overlay_text(id, text, cx) -> bool` aktualisiert den Text eines entsperrten Text-Overlays; der Text muss nicht leer, einzeilig und höchstens 160 Zeichen lang sein.

`OverlayColor::resolve(theme)` bildet `Palette(index)` auf `theme.series_palette[index % 8]` ab und gibt `Custom(color)` unverändert zurück. `OverlayColor::validate()` lehnt `Palette(index)` mit `index >= 8` als `OverlayError::InvalidColorIndex` ab; `Custom`-RGBA ist frei wählbar, die Füllung behält ihre feste Alpha-Regel. Das alte `color_index: 0` entspricht `OverlayColor::Palette(0)`. `parse_hex_color(&str) -> Result<Color, HexColorError>` kürzt Leerraum und akzeptiert nur ASCII-Hex `#RRGGBB` (Alpha 255) oder `#RRGGBBAA`; anderes liefert `HexColorError::InvalidFormat` (sicher bei mehrbytigem UTF-8). `format_hex_color(Color) -> String` liefert großgeschriebenes `#RRGGBB` ohne Alpha.

```rust
use klinegp_core::{OverlayColor, OverlayLineStyle, OverlayStyle, format_hex_color, parse_hex_color};

let custom = parse_hex_color("#3366cc80")?;
assert_eq!(format_hex_color(custom), "#3366CC"); // ignores alpha
let style = OverlayStyle {
    color: OverlayColor::Custom(custom), // or OverlayColor::Palette(3)
    line_style: OverlayLineStyle::Dotted,
    ..OverlayStyle::default()
};
assert!(style.validate().is_ok());
```

Mit `ChartConfig::overlay_style_editor` zeigt ein ausgewähltes Overlay oben rechts das Stilpanel. Es ist `316 × 166` logische px groß (`OVERLAY_STYLE_EDITOR_WIDTH` / `OVERLAY_STYLE_EDITOR_HEIGHT`, Höhe `166` statt `132`) mit Rand `8` und ist bei einem verfügbaren Chartbereich unter `332 × 182` oder einem offenen Parameterdialog ausgeblendet.

- Das Panel hat 18 Aktionssteuerelemente (`controls.len() == 18`, `Close` zuletzt): 8 Farbfelder, 3 gleich breite Linienstil-Tasten (`Solid` / `Dashed` / `Dotted`), 3 Linienbreiten-Vorgaben (`1.5`, `3.0`, `6.0`), Füllung, Prozentbeschriftungen und Zurücksetzen. `OverlayStyleEditorAction::SetCustomColor(Color)` setzt eine eigene Farbe; `SetLineWidth(width)` akzeptiert jeden endlichen Wert in `0.5..=8.0` und gibt für NaN oder Werte außerhalb `false` zurück. Nicht passende Steuerelemente und solche gesperrter Objekte sind deaktiviert.
- Das Hex-Eingabefeld unten (`OverlayStyleEditorLayout::hex_input_rect`) fokussiert bei Klick das Chart und beginnt mit leerem Puffer. Es akzeptiert `#RRGGBB` oder `#RRGGBBAA` (Enter ergänzt fehlendes `#`). Gültiges Enter übernimmt und beendet den Eingabemodus; ungültige Eingaben färben den Rahmen rot, bleiben im Eingabemodus und ändern das Overlay nicht. Backspace löscht und entfernt den Fehler, Escape bricht ab. Während der Eingabe werden Delete und Pfeiltasten verbraucht. Klick auf eine andere Taste, Schließen des Panels, Auswahlwechsel, Öffnen des Parameterdialogs oder Verkleinern des Fensters bis zum Ausblenden beendet den Eingabemodus. Auf gesperrten Objekten ist das Feld halbtransparent und nicht klickbar.
- `set_selected_overlay_hex_color(hex, cx) -> Result<bool, HexColorError>` gibt bei ungültigem Format `Err` (keine Zustandsänderung), bei fehlender Auswahl, gesperrtem Objekt oder unverändertem Wert `Ok(false)` und nach dem Setzen einer neuen Farbe `Ok(true)` zurück. Die Nur-Lese-Helfer `overlay_style_hex_input_rect()` und `overlay_style_hex_input_state() -> Option<(&str, bool)>` (`(buffer, has_error)`) liefern bei ausgeblendetem Panel `None` (keine veralteten Puffer).

## Mengenabfragen und -löschung

- `OverlayFilter { kind: Option<OverlayKind>, locked: Option<bool>, visible: Option<bool> }` ist standardmäßig überall `None`; `matches(&Overlay)` verknüpft alle `Some`-Felder mit UND. `view.overlay_ids(&filter) -> Vec<OverlayId>` liefert passende IDs in Zeichenreihenfolge ohne Seiteneffekte.
- `view.remove_overlays(ids: &[OverlayId], cx) -> OverlayRemoval` entfernt Duplikate nach dem ersten Auftreten und gibt `OverlayRemoval { removed, skipped_locked, skipped_unknown }` zurück, jede Liste in Reihenfolge des ersten Auftretens und ohne Duplikate. Gesperrte Objekte landen in `skipped_locked` und werden nie erzwungen gelöscht, unbekannte IDs in `skipped_unknown`. Nur wenn `removed` nicht leer ist, folgt eine gemeinsame Nachbearbeitung mit genau einem `OverlaysChanged` und höchstens einem `SelectionChanged` (Auswahl nur geleert, wenn das ausgewählte Overlay gelöscht wurde), `OverlaysChanged` vor `SelectionChanged`. Leere Eingabe oder vollständig übersprungene Aufrufe haben keine Seiteneffekte (keine Revision, kein `notify`, keine Ereignisse, Kreuzlinie und Entwurf bleiben).
- `view.remove_overlays_matching(&filter, cx) -> OverlayRemoval` ermittelt `overlay_ids(&filter)` und ruft `remove_overlays`. Bei `locked: None` erscheinen passende gesperrte Objekte in `skipped_locked`; zum Löschen nur entsperrter Objekte übergeben Sie `OverlayFilter { locked: Some(false), ..Default::default() }`. Im Unterschied dazu entfernt `clear_overlays` weiterhin alle Overlays einschließlich gesperrter.

## Werkzeugleiste

- Mit `overlay_toolbar = true` und `overlay_toolbar_groups = false` (Standard) ist die Werkzeugleiste eine flache Reihe aus 21 Schaltflächen (22, wenn `theme_toggle` aktiv ist): Auswahl, die 18 Werkzeuge, Löschen und Sperren sowie der optionale Theme-Schalter. Schaltflächen brechen auf die verfügbare Breite um.
- Mit `overlay_toolbar_groups = true` werden die 18 Werkzeuge in vier Dropdown-Gruppen (Linien, Ebenen, Formen, Text) gefaltet, und die oberste Ebene behält nur Auswahl, die vier Gruppen, Löschen, Sperren und die optionale Theme-Schaltfläche.
- In einem aufgeklappten Gruppenmenü bewegen ArrowDown / Tab vorwärts, ArrowUp / Shift+Tab rückwärts, Home / End springen an die Enden, Enter oder Space übernimmt das hervorgehobene Werkzeug und Escape schließt das Menü.
- Sowohl die flache als auch die gruppierte Werkzeugleiste sind optional; Hosts mit eigener UI können dieselben Aktionen programmgesteuert über `apply_overlay_toolbar_action` auslösen.

## Mit overlay_store persistieren

`klinegp::overlay_store` speichert und stellt Overlays als versioniertes JSON wieder her, das nur Datenkoordinaten und Stil enthält, nie Bildschirmpixel oder Balkenindizes.

- `OVERLAY_FORMAT_VERSION` ist `2`; `serialize_overlays` schreibt `"version": 2`, `"color": {"palette": ...}` (kein `color_index` mehr in der v2-Ausgabe) und snake_case-Linienstile `"solid"` / `"dashed"` / `"dotted"`. Das Versionsfeld gehört zum Umschlag, nicht zum einzelnen Overlay.
- `serialize_overlays(&[Overlay]) -> Result<String, OverlayEnvelopeError>` validiert zuerst jedes Overlay und erzeugt den JSON-Envelope; ein Fehler erzeugt keine Teilausgabe.
- `deserialize_overlays(&str) -> Result<Vec<Overlay>, OverlayEnvelopeError>` akzeptiert Versionen `1..=2` (`1` und `2`). Version `0` oder `> 2` liefert `UnsupportedVersion { found, expected: 2 }`. Beim Lesen von v1 wird `color_index` auf `OverlayColor::Palette(...)` abgebildet und `"Solid"` / `"Dashed"` akzeptiert; sind `color` und `color_index` beide vorhanden, gewinnt `color`. Das nächste `serialize_overlays` speichert automatisch im v2-Format.
- Fehler sind `OverlayEnvelopeError::Json`, `UnsupportedVersion { found, expected }`, `InvalidOverlay { index, source }` und `DuplicateId { index, id }`, sodass unbekannte Versionen, ungültige Overlays und doppelte IDs abgelehnt statt stillschweigend repariert werden.

Im v2-JSON ist `OverlayId` eine Zahl, `kind` behält Variantennamen wie `"TrendLine"`, während `line_style` snake_case und `color` ein Objekt ist; `text` erscheint nur bei Textwerkzeugen:

```json
{
  "version": 2,
  "overlays": [
    {
      "id": 1,
      "kind": "TrendLine",
      "anchors": [
        { "time_ms": 1704067200000.0, "price": 100.0 },
        { "time_ms": 1704153600000.0, "price": 110.0 }
      ],
      "style": {
        "color": { "palette": 0 },
        "line_width": 1.5,
        "line_style": "solid",
        "fill": true,
        "show_labels": true
      },
      "locked": false,
      "visible": true
    }
  ]
}
```

Ein Speichern/Wiederherstellen-Roundtrip besteht aus drei Aufrufen:

```rust
let json = serialize_overlays(view.overlays()).expect("valid overlays");
let restored = deserialize_overlays(&json).expect("v2 envelope");
view.replace_overlays(restored, cx).expect("valid overlays");
```

Das Persistieren des JSON-Texts (Datei, Datenbankspalte, Host-Einstellungen) ist Sache des Hosts; `overlay_store` führt keine E/A aus.

## Auswahl, Auswahlrechteck und gruppiertes Ziehen

- Die Auswahl ist nach Zeichenreihenfolge geordnet. `selected_overlays()` liefert jede ausgewählte ID, während `selected_overlay()` die Primär-ID ist (die zuletzt ausgewählte oder das Objekt, das Griffe zeigt). Ausgeblendete Objekte werden nie ausgewählt; Kandidaten-IDs werden dedupliziert und auf sichtbare Objekte gefiltert.
- `select_overlays(ids, primary, cx)` ersetzt die Auswahl atomar; `toggle_overlay_selection(id, cx)` schaltet ein sichtbares Objekt um; `clear_overlay_selection(cx)` und `select_all_overlays(cx)` bieten Mengenauswahl. Jede Methode liefert, ob sich der Zustand geändert hat.
- Halten Sie den primären Plattform-Modifikator (Command auf macOS, Control anderswo) gedrückt und klicken Sie auf ein Overlay, um es umzuschalten, ohne ein Ziehen zu starten. Shift+Ziehen auf leerer Zeichenfläche zieht ein Auswahlrechteck auf und wählt beim Loslassen die sichtbaren Overlays aus, die das Rechteck schneiden; ein leeres Auswahlrechteck hebt die Auswahl auf. Ein einfacher Klick auf leere Zeichenfläche hebt die Auswahl weiterhin auf.
- Das Ziehen eines beliebigen ausgewählten entsperrten Objekts bewegt die gesamte ausgewählte Gruppe um dasselbe eingerastete Zeit-/Preis-Delta; gesperrte Mitglieder bleiben fixiert. Ankergriffe bleiben für die Bearbeitung einzelner Objekte verfügbar.
- Mengenbearbeitungen: `set_selected_overlays_locked`, `set_selected_overlays_visible`, `apply_overlay_style_patch_to_selected` und `delete_selected_overlays`. Stil-Patches ändern nur die angegebenen Felder; gesperrte Objekte werden je nach Fall übersprungen. Sperren, Ausblenden oder Löschen ausgewählter Objekte aktualisiert die Primärauswahl (mit Rückfall auf die zuletzt ausgewählte ID oder `None`).

## Rückgängig, Wiederholen und Transaktionen

- Jede Overlay-Mutation, die den Zustand ändert, zeichnet außerhalb einer Transaktion Verlauf auf: Erstellen, Löschen, Ankerziehen, Zeichnen, Stil, Text, Sperre, Sichtbarkeit, durch diese Operationen verursachte Auswahländerungen, Mengenbearbeitungen, Ausschneiden/Einfügen/Vervielfältigen und Workspace-Wiederherstellung (die den Verlauf leert).
- `history_depth()` liefert `(undo, redo)`; `can_undo()` / `can_redo()` fragen die Verfügbarkeit ab; `undo(cx)` / `redo(cx)` stellen Overlays und Auswahl wieder her; `clear_edit_history(cx)` verwirft beide Stapel. `ChartConfig::history_capacity` ist standardmäßig `DEFAULT_HISTORY_CAPACITY` (100); `0` deaktiviert die Aufzeichnung, erlaubt aber weiterhin direkte Bearbeitungen.
- Mehrstufige Host-Bearbeitungen rufen `begin_edit_transaction()` und danach `commit_edit_transaction(cx)` auf, um alle Änderungen zu einem Undo-Eintrag zusammenzufassen, oder `cancel_edit_transaction(cx)`, um den Snapshot vor der Transaktion wiederherzustellen. Zeiger-Züge, Zeichnen und Auswahlrechteck-Gesten nutzen denselben Transaktionsmechanismus.
- `undo` und `redo` liefern false und ändern nichts, solange ein Parameterdialog offen ist, eine Textbearbeitung auf den Host wartet, eine aktive Zeigersitzung oder Gestentransaktion existiert oder ein Bereichsteiler gezogen wird. Neue Bearbeitungen leeren den Redo-Stapel. Tatsächliche Änderungen senden `OverlaysChanged` und/oder `SelectionChanged` sowie `HistoryChanged`, wenn sich die Stapeltiefe ändert.

## Zwischenablage, Versätze und Vervielfältigung

- `copy_selected_overlays()` liefert `Option<OverlayClipboard>` für die aktuelle Auswahl (einschließlich gesperrter oder ausgeblendeter Objekte), ohne den Verlauf zu ändern; ohne Auswahl liefert es `None`. Die Kopie in der Ansicht ist zugleich die Quelle für das Einfügen per Hotkey.
- `cut_selected_overlays(cx)` kopiert und löscht die Auswahl atomar nur, wenn jedes ausgewählte Objekt entsperrt und die Auswahl nicht leer ist; eine gemischt gesperrte Auswahl liefert `None` ohne Nebenwirkungen. `paste_overlays(&clipboard, offset, cx)` validiert zuerst die gesamte Nutzlast, vergibt frische IDs nach der aktuellen maximalen ID, bewahrt relative Anker, Stil, Text und Sichtbarkeit, entsperrt die Kopien, wählt sie aus (Primär-ID ist die letzte neue ID) und zeichnet einen Verlaufseintrag auf. `duplicate_selected_overlays(cx)` kopiert und fügt mit einem festen Zeitversatz unabhängig vom Fadenkreuz ein.
- `PasteOffset`-Optionen: `None` behält Anker unverändert; `Data { time_ms, price }` verschiebt jeden Anker um dasselbe endliche Delta (nicht endliche Ergebnisse oder Überläufe werden abgelehnt); `Auto` nutzt das Haupt-Fadenkreuz, wenn vorhanden, und bildet den Mittelpunkt des Anker-Begrenzungsrahmens der Zwischenablage auf Zeit und Preis des Fadenkreuzes ab; ohne Fadenkreuz verschiebt es um das 10-Fache des mittleren Abstands benachbarter geschlossener Balken, fällt bei weniger als zwei Balken auf `Period::nominal_ms() × 10` zurück und liefert für Wochen-/Monats-/Jahresperioden ohne nominale Spanne `OverlayClipboardError::InsufficientBarSpacing`. Jeder Fehler lässt Zustand, Auswahl und Verlauf unverändert.
- `OverlayClipboard { version, overlays }` nutzt `OVERLAY_CLIPBOARD_FORMAT_VERSION = 1`; `OverlayClipboard::new` lehnt leere Listen, ungültige Overlays und doppelte IDs ab und bewahrt die ursprünglichen IDs in der Nutzlast auf. Über die Fassade erzeugen und parsen `serialize_overlay_clipboard` / `deserialize_overlay_clipboard` den JSON-Umschlag und liefern `ClipboardEnvelopeError` bei JSON-, Versions-, Leere-, ungültigen Overlay- oder Doppel-ID-Fehlern; ältere v1-Overlay-Felder wie `color_index` bleiben lesbar.
- Zwischenablage-JSON wird vom Host verwaltet: Der Host kann es über die Systemzwischenablage oder Speicherung weiterreichen und in diese oder eine andere Ansicht einfügen. Beim Einfügen in eine Ansicht mit anderer maximaler ID werden weiterhin frische IDs vergeben. Der interne Kopier-Slot wird nicht persistiert und ist nicht Teil von Workspace-Snapshots.

## Textbearbeitung und das IME-Gate

Der IME-Spike in 0.7.0 konnte auf unterstützten Plattformen keine echte CJK-IME-Verifikation abschließen, daher scheiterte das IME-Gate, und das Release liefert den Host-Modal-Fallback statt eines reinen ASCII-Inline-Editors.

- `begin_overlay_text_edit(id, cx)` akzeptiert nur eine vorhandene, sichtbare, entsperrte `SimpleAnnotation` oder `SimpleTag`; andernfalls liefert es ohne Nebenwirkungen false. Bei Erfolg setzt es einen Bearbeitungszustand, der auf den Host wartet, blockiert Rückgängig/Wiederholen und Canvas-Gesten und sendet `OverlayTextEditRequested { overlay, current_text }`. Ein Doppelklick auf ein Text-Overlay nutzt denselben Einstieg.
- Der Host bearbeitet mit einem beliebigen modalen Eingabesteuerelement (einschließlich eigener IME-Behandlung) und ruft `commit_overlay_text_edit(id, text, cx)` oder `cancel_overlay_text_edit(cx)` auf. Commit validiert mit `validate_overlay_text` und `Overlay::validate` (nicht leer, einzeilig ohne Steuerzeichen, höchstens 160 Unicode-Skalare; Zeilenumbrüche werden abgelehnt) und schreibt über `ChartState::set_overlay_text`, wobei ein Verlaufseintrag aufgezeichnet wird. Bei Erfolg wird der Bearbeitungszustand geleert und `OverlaysChanged` vor `OverlayTextEditClosed { overlay, committed: true }` gesendet; ungültiger Text, ein ausgeblendetes/gesperrtes Objekt oder eine nicht passende ID liefern false und behalten den Bearbeitungszustand. Das Übernehmen des aktuellen Texts schließt mit `committed: false` und ohne Verlauf. Abbrechen schreibt nie und sendet `OverlayTextEditClosed { overlay, committed: false }`.
- Escape, ein Klick außerhalb (jedes Mouse-Down auf der Zeichenfläche), Löschen/Ausblenden/Sperren des Objekts und eine erfolgreiche Workspace-Wiederherstellung brechen die Bearbeitung automatisch ab und senden genau ein `OverlayTextEditClosed { committed: false }`. Ein Fokusverlust bricht die Bearbeitung nicht ab, da das Host-Modal normalerweise in einem eigenen Fenster geöffnet wird und den Fokus übernimmt; der Host beendet die Sitzung mit Commit oder Abbruch. Eine fehlgeschlagene Workspace-Wiederherstellung behält den Bearbeitungszustand. Solange gewartet wird, sind andere Tastatur-, Rad- und Zeigergesten blockiert; `editing_overlay_text()` liefert die Ziel-ID.
- Text bleibt einzeiliger Klartext mit festen 12 px; es gibt keinen formatierten Text, keine Mehrzeiligkeit und keine Schrift-/Größensteuerung. Die Regeln von `Overlay::validate` sind unverändert.

## Workspace-Snapshots

`klinegp::workspace_store` erfasst und stellt den bearbeitbaren Workspace als versioniertes JSON wieder her (`WORKSPACE_FORMAT_VERSION = 2`, verschachtelte Overlay-Dokumentversion `WORKSPACE_OVERLAY_FORMAT_VERSION = 2`). Version 2 speichert die Chart-Zeitzone als `WorkspaceTimeZone` (`fixed` oder `iana`); v1-Dokumente werden weiterhin gelesen (`display.timezone_minutes` wird auf eine feste Zone abgebildet) und als v2 zurückgeschrieben. Lesen oder Anwenden einer IANA-Zone erfordert das Feature `iana-timezone`.

- `capture_workspace(&view) -> Result<WorkspaceEnvelope, WorkspaceError>` umfasst Overlays, Indikatorinstanzen und -konfigurationen, Bereichslayout (Höhenverhältnisse und Y-Achsen), `chart_style`, `display`-Optionen, `time_zone` und `theme_overrides`. Benutzerdefinierte Resolver liefern `WorkspaceError::UnsupportedTimeZone`. Ausgeschlossen sind Marktdaten, Viewport, Auto-Follow, Auswahl, aktives Werkzeug, Marker-Hover/Pin, Locale, Hotkeys, `SymbolMeta` und Fensterstruktur.
- `serialize_workspace(&envelope) -> Result<String, WorkspaceError>` und `deserialize_workspace(&str) -> Result<WorkspaceEnvelope, WorkspaceError>` validieren den vollständigen Umschlag streng; unbekannte Felder, nicht unterstützte Versionen, ungültige Overlays, doppelte IDs und ungültige Werte werden ohne Teilergebnis abgelehnt.
- `apply_workspace(view, cx, &envelope, &RestoreOptions { strategy }) -> Result<RestoreReport, WorkspaceError>` stellt atomar wieder her. `RestoreStrategy::Strict` (Standard) lehnt jede Inkonsistenz ab; `RestoreStrategy::SkipUnknown` überspringt nur nicht registrierte benutzerdefinierte Indikatordefinitionen und meldet sie in `RestoreReport.skipped_indicators`; ein übersprungener Indikator, auf den ein Bereich oder Layout noch verweist, ist ein Fehler. Jeder Validierungs-/Buildfehler lässt die Ansicht unverändert. Bei Erfolg werden die Workspace-Felder ersetzt, Auswahl, aktives Werkzeug, Parameterdialog, Stileingabe, Marker-Hover/Pin, Fadenkreuz, Interaktions-Transienten und Bearbeitungshistorie geleert, eine ausstehende Textbearbeitung abgebrochen und Seriendaten, Viewport, Auto-Follow, Basis-Theme, Locale, Hotkeys und Host-Marker bleiben erhalten.

## Grenzen

- Keine Registrierung benutzerdefinierter Overlays: Die 18 integrierten Werkzeuge sind fest; Ereignismarkierungen sind eine getrennte Ebene und werden nicht in `overlay_store` gespeichert.
- Die Textbearbeitung ist in 0.7.0 der Host-Modal-Fallback, weil das IME-Gate nicht bestanden wurde; es gibt keinen Inline-Editor in der Zeichenfläche und keine IME-Komposition. Text ist einzeiliger Klartext, fest auf 12 px, bis zu 160 Zeichen, ohne Schrift- oder Größensteuerung.
- `Brush` hält höchstens 1024 Anker und hat keine Griffe pro Punkt, keine Druckempfindlichkeit und keinen Radierer.
- Linienbreiten müssen endlich in `0.5..=8.0` liegen (Panel-Vorgaben 1.5 / 3 / 6 oder beliebige Werte im Bereich per `SetLineWidth` bzw. Code); `OverlayColor::Custom` setzt beliebiges RGBA, die Fülldeckkraft bleibt fest und eine separate globale Deckkraftsteuerung gibt es nicht.
- Die Undo-Historie liegt nur im Speicher (Standardkapazität 100, nicht in Workspace-Snapshots persistiert); es gibt keine Standard-Tastenkürzel für Rückgängig/Wiederholen, Hosts rufen `undo`/`redo` direkt auf.
- Die gruppierte Werkzeugleiste fügt keine eigene Gruppierung, Neuanordnung oder Suche hinzu.
- Stiländerungen, Textänderungen und Sperrstatus werden nicht automatisch persistiert; rufen Sie `serialize_overlays` oder `capture_workspace` auf, wenn der Host sie speichern möchte.

## Verwandte Themen

- [Funktionen](capabilities.md) — die vollständige öffentliche Oberfläche, einschließlich der getrennten Ebene für Ereignismarkierungen.
- [Indikatoren](indicators.md) — Indikatorinstanzen, die Bereiche und Stilpanels teilen.
- [View-API-Referenz](api-view.md) — gruppierte Methodentabellen für Overlay- und Werkzeugleisten-APIs.
- [Web-Demo](web-demo.md) — die Browser-Vorschau, die die Zeichenwerkzeuge interaktiv ausprobiert.
