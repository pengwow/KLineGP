---
title: Indikatoren
description: Die 27 integrierten Indikatoren mit ihren Standardparametern und Ausgaben, Legenden-Schalter, Parameterdialoge und Y-Achsenbindung.
---

# Indikatoren

KLineGP bringt 27 integrierte Indikatoren und einen Erweiterungspfad in Rust zur Kompilierzeit für benutzerdefinierte Indikatoren mit. Jeder Indikator ist eine Instanz, die an einen bestimmten `PaneId` gebunden ist: Er liest die aktuelle Chart-Serie, zeichnet seine Ausgaben innerhalb dieses Bereichs und besitzt einen eigenen Legendeneintrag, eigene Sichtbarkeitsflags pro Ausgabe und einen eigenen Parameterdialog. Diese Seite listet den integrierten Katalog mit Standardwerten und Ausgaben auf und behandelt danach das Erstellen, Verwalten, Parametrisieren und Binden an Y-Achsen.

## Einordnung

- `ChartConfig::default()` verwendet das Analyse-Layout mit vier Bereichen und bindet fünf Indikatorinstanzen: MA(20) und MA(60) im Haupt-Preisbereich (`PaneId(0)`), VOL im Volumenbereich, MACD(12, 26, 9) im MACD-Bereich und RSI(6, 12, 24) im RSI-Bereich.
- `ChartConfig::single_pane()` startet mit einem Bereich und ohne Indikatoren.
- Indikatoren werden nur aus der aktuellen Chart-Serie berechnet. Sie spannen nicht über andere Symbole oder Perioden; beim Wechsel der Serie wird jede Instanz gegen die neuen Daten neu aufgebaut.
- Indikatorinstanzen gelten pro Chart-Ansicht. Das integrierte Set ist fest; benutzerdefinierte Indikatoren werden pro `KLineChartView` in Rust registriert und über dieselben Ansichts-APIs erstellt.

## Kernkonzepte

| Typ | Rolle |
|---|---|
| `IndicatorKind` | Enum der 27 integrierten Arten. `IndicatorKind::ALL` listet alle in Tabellenreihenfolge; `default_params()` liefert das Standardparameter-Array; `name()` liefert den kurzen Anzeigenamen (`MA`, `BOLL`, `MACD`, ...); `param_count()` und `param_labels_for(locale)` beschreiben die Parameter. |
| `IndicatorParams` | Geordnetes `f64`-Parameter-Array. |
| `IndicatorKey` | `{ kind: IndicatorKind, params: IndicatorParams }`. Aufbau mit `IndicatorKey::new(kind, params)` (nicht validiert), `IndicatorKey::default_for(kind)` oder den Kurzkonstruktoren wie `IndicatorKey::ma(20)`, `IndicatorKey::macd(12, 26, 9)`, `IndicatorKey::rsi(&[6, 12, 24])`. `validate()` prüft Anzahl, Endlichkeit, Ganzzahlbedingungen, Bereiche und Beziehungen; `display_name()` formatiert ein Label wie `MACD(12,26,9)`. |
| `IndicatorId` | `u32`-Kennung (`pub struct IndicatorId(pub u32)`), die von der Ansicht/`IndicatorSet` vergeben wird. |
| `IndicatorBinding` | Anfänglicher Bindungseintrag: `{ id, pane, key, y_axis_id }`, verbraucht beim Aufbau der Ansicht. |
| `IndicatorSpec` | Identität einer Instanz: `Builtin(IndicatorKey)` oder `Custom(CustomIndicatorKey)`. |
| `IndicatorSet` | Das von der Ansicht gehaltene Set: Einträge, Ausgabesichtbarkeit und Parameterschlüssel. Lesen über `view.indicators()` (`len`, `entries`, `entry(id)`, `spec(id)`, `builtin_key(id)`, `is_visible(id, output)`). |
| `Indicator` | Berechnungsdefinition: `outputs()` (Liste von `OutputSpec`), `warmup()`, `create_state()` und ein standardmäßiges `recompute_all()`. |
| `IndicatorState` | Inkrementelle Zustandsmaschine: `step(&Bar, &mut [f64])`, optionales `step_with_turnover` und ein `snapshot()` fester Größe. |
| `OutputSpec` | Eine Ausgabe: `id: OutputId`, `name`, `draw: OutputDraw`, `color: OutputColor`. |

`create_indicator(&IndicatorKey) -> Option<Box<dyn Indicator>>` baut aus einem gültigen Schlüssel einen eigenständigen integrierten Indikator (ungültige Schlüssel liefern `None`). Die Ansichts-APIs nutzen intern dieselbe Validierung, sodass ein ungültiger Schlüssel nie eine Instanz erstellt oder ersetzt.

## Integrierte Indikatoren

Die Tabelle listet alle 27 Arten in der Reihenfolge von `IndicatorKind::ALL`. Standardparameter stehen in der Reihenfolge von `IndicatorKind::default_params()` mit den `param_labels_for`-Labels für diese Position; Ausgaben stehen in Ausgabeindex-Reihenfolge.

| Kind | Name | Standardparameter | Ausgaben (Grundform) |
|---|---|---|---|
| `Ma` | MA | `[20]` (Periode) | `MA` (Linie) |
| `Ema` | EMA | `[20]` (Periode) | `EMA` (Linie) |
| `Vol` | VOL | `[]` | `VOL` (Histogramm, Volume-Farbe) |
| `Macd` | MACD | `[12, 26, 9]` (Schnell, Langsam, Signal) | `DIF` (Linie), `DEA` (Linie), `MACD` (Histogramm, Sign-Farbe) |
| `Boll` | BOLL | `[20, 2]` (Periode, Multiplikator) | `MID`, `UPPER`, `LOWER` (Linie) |
| `Kdj` | KDJ | `[9, 3, 3]` (Periode, K-Glättung, D-Glättung) | `K`, `D`, `J` (Linie) |
| `Rsi` | RSI | `[6, 12, 24]` (Periode 1, Periode 2, Periode 3) | `RSI6`, `RSI12`, `RSI24` (Linie, Namen folgen den Parametern) |
| `Sma` | SMA | `[12, 2]` (Periode, Gewichtung) | `SMA` (Linie) |
| `Bbi` | BBI | `[3, 6, 12, 24]` (Periode 1, Periode 2, Periode 3, Periode 4) | `BBI` (Linie) |
| `Bias` | BIAS | `[6, 12, 24]` (Periode 1, Periode 2, Periode 3) | `BIAS6`, `BIAS12`, `BIAS24` (Linie, Namen folgen den Parametern) |
| `Brar` | BRAR | `[26]` (Periode) | `BR`, `AR` (Linie) |
| `Cci` | CCI | `[20]` (Periode) | `CCI` (Linie) |
| `Dmi` | DMI | `[14, 6]` (Periode, ADX-Periode) | `PDI`, `MDI`, `ADX`, `ADXR` (Linie) |
| `Cr` | CR | `[26, 10, 20, 40, 60]` (Periode, MA1-Periode, MA2-Periode, MA3-Periode, MA4-Periode) | `CR`, `MA1`, `MA2`, `MA3`, `MA4` (Linie) |
| `Psy` | PSY | `[12, 6]` (Periode, MA-Periode) | `PSY`, `MAPSY` (Linie) |
| `Dma` | DMA | `[10, 50, 10]` (Periode 1, Periode 2, MA-Periode) | `DMA`, `AMA` (Linie) |
| `Trix` | TRIX | `[12, 9]` (Periode, MA-Periode) | `TRIX`, `MATRIX` (Linie) |
| `Obv` | OBV | `[30]` (MA-Periode) | `OBV`, `MAOBV` (Linie) |
| `Vr` | VR | `[26, 6]` (Periode, MA-Periode) | `VR`, `MAVR` (Linie) |
| `Wr` | WR | `[6, 10, 14]` (Periode 1, Periode 2, Periode 3) | `WR1`, `WR2`, `WR3` (Linie) |
| `Mtm` | MTM | `[12, 6]` (Periode, MA-Periode) | `MTM`, `MAMTM` (Linie) |
| `Sar` | SAR | `[2, 2, 20]` (Startfaktor, Beschleunigungsschritt, Maximalfaktor) | `SAR` (Kreis, Midpoint-Farbe) |
| `Ao` | AO | `[5, 34]` (Kurze Periode, Lange Periode) | `AO` (Histogramm, Rising-Farbe) |
| `Roc` | ROC | `[12, 6]` (Periode, MA-Periode) | `ROC`, `MAROC` (Linie) |
| `Pvt` | PVT | `[]` | `PVT` (Linie) |
| `Emv` | EMV | `[14, 9]` (Periode, MA-Periode) | `EMV`, `MAEMV` (Linie) |
| `Avp` | AVP | `[]` | `AVP` (Linie) |

Parameterregeln, die `IndicatorKey::validate` erzwingt:

- `Ma`, `Ema`: Periode ist eine ganze Zahl in `1..=1000`. `Vol`: keine Parameter. `Pvt`, `Avp`: keine Parameter.
- `Macd`: alle drei Parameter sind ganze Zahlen in `1..=1000` und `fast < slow`.
- `Boll`: Periode ist eine ganze Zahl in `2..=1000`, Multiplikator eine endliche Dezimalzahl in `0.1..=10.0`.
- `Kdj`, `Rsi`: drei ganze Zahlen, jeweils in `1..=1000`.
- `Sma`: Periode und Gewichtung sind ganze Zahlen in `1..=1000`, und die Gewichtung darf die Periode nicht überschreiten.
- `Ao`: kurze und lange Periode sind ganze Zahlen in `1..=1000`, und die kurze muss kleiner als die lange sein.
- `Sar`: drei endliche Dezimalzahlen in `0.01..=100.0`, und der Startfaktor darf den Maximalfaktor nicht überschreiten.
- Alle übrigen periodenartigen Parameter (`Bbi`, `Bias`, `Brar`, `Cci`, `Dmi`, `Cr`, `Psy`, `Dma`, `Trix`, `Obv`, `Vr`, `Wr`, `Mtm`, `Roc`, `Emv`) sind ganze Zahlen in `1..=1000`.

Die Ausgabe-Grundformen sind `OutputDraw::Line` (Polylinie), `OutputDraw::Histogram` (Balken ab einer Nulllinie) und `OutputDraw::Circle` (ein Punkt pro endlichem Wert an der Balkenposition). Farben löst die Anzeigeschicht gegen das aktive Design auf:

- `OutputColor::Palette(i)` verwendet `theme.series_palette[i % 8]`.
- `OutputColor::Volume` verwendet `theme.volume_up`, wenn der Balken bei oder über seinem Eröffnungskurs schließt, sonst `theme.volume_down`.
- `OutputColor::Sign` verwendet `theme.up`, wenn der Wert `>= 0` ist, sonst `theme.down`.
- `OutputColor::Midpoint` verwendet `theme.up`, wenn der Wert unter dem `(high + low) / 2` des Balkens liegt, sonst `theme.down`; der Punkt wird übersprungen, wenn der Balken fehlt.
- `OutputColor::Rising` verwendet `theme.up`, wenn der Wert größer als die Rohausgabe des vorherigen Balkens ist (ein fehlender oder nicht-endlicher vorheriger Wert zählt als negative Unendlichkeit), sonst `theme.down`; der erste Balken wird daher als steigend gefärbt.

## Instanzen in der Ansicht hinzufügen und verwalten

| Methode | Verhalten |
|---|---|
| `create_indicator(pane, key, cx) -> Option<IndicatorId>` | Erstellt eine Instanz auf der primären Achse des Bereichs. Schlägt fehl (`None`) für einen ungültigen Schlüssel oder unbekannten Bereich, ohne den Zustand zu ändern. |
| `create_indicator_on_axis(pane, key, y_axis_id: Option<YAxisId>, cx) -> Option<IndicatorId>` | Dasselbe, gebunden an eine bestimmte Y-Achse; eine unbekannte Achsen-ID wird auf die primäre Achse normalisiert. |
| `remove_indicator(id, cx) -> bool` | Entfernt die Instanz und ihre Legenden-/Auto-Range-Bindung. Hat ein nicht-primärer Bereich keine Indikatoren mehr, wird auch dieser Bereich entfernt (der Hauptbereich bleibt immer erhalten). |
| `create_indicator_pane(key, insert: PaneInsert, cx) -> Option<(PaneId, IndicatorId)>` | Validiert den integrierten Schlüssel wie `create_indicator` und erstellt dann atomar einen neuen Indikatorbereich samt seiner Instanz. `PaneInsert::After(pane)` fügt nach einem vorhandenen Bereich ein (ein unbekanntes Ziel schlägt fehl), `PaneInsert::End` hängt ans Ende des Layouts an. Der neue Bereich erhält standardmäßig das Höhenverhältnis 0.16 und eine rechte lineare Achse; der Indikator synchronisiert sich sofort mit der aktuellen Serie und gehört zu diesem neuen Bereich; Fehler ändern nichts. |
| `remove_pane(pane, cx) -> bool` | Entfernt einen Nicht-Hauptbereich samt seiner Indikatoren; `false` für den Hauptbereich oder eine unbekannte ID. Verbleibende Bereichs-IDs werden nicht neu nummeriert, und die automatische Entfernungsregel von `remove_indicator` (ein Nicht-Hauptbereich ohne verbleibende Indikatoren wird ebenfalls entfernt) bleibt erhalten. |
| `indicators() -> &IndicatorSet` | Liest die aktuellen Einträge, Parameterschlüssel, Ausgaben und die Sichtbarkeit pro Ausgabe. |
| `toggle_indicator_output(id, output_index, cx) -> bool` | Kehrt die Sichtbarkeit einer Ausgabe um; identisch mit einem Klick auf diese Ausgabe in der Legende. |

```rust
let id = view
    .create_indicator(
        PaneId(1),
        IndicatorKey::default_for(IndicatorKind::Macd),
        cx,
    )
    .expect("valid key and existing pane");

// Toggle the visibility of output index 1 (DEA), then change the parameters.
view.toggle_indicator_output(id, 1, cx);
view.set_indicator_key(id, IndicatorKey::macd(8, 21, 5), cx);

// Removing the last indicator of a non-main pane also removes that pane.
view.remove_indicator(id, cx);
```

Neue Instanzen synchronisieren sofort gegen die aktuelle Serie, und alle Ausgaben starten sichtbar. `create_indicator` / `create_indicator_on_axis` lassen Auswahl, aktives Zeichenwerkzeug und Viewport unverändert.

## Legende, Ausgaben und Parameter

- **Legende:** Jeder Bereich zeigt den Kurznamen des Indikators (`MA(20)`, `MACD(12,26,9)`, `VOL`, ...) zusammen mit seinen Ausgaben. Ein Klick auf einen Ausgabeeintrag schaltet diese Ausgabe um, was `toggle_indicator_output` entspricht; ausgeblendete Ausgaben werden beim Zeichnen und beim Autoskalieren der Bereichsachse übersprungen. Befindet sich das Fadenkreuz über dem Chart, hängt jede sichtbare Ausgabe ihren Wert am überfahrenen Balken an (z. B. `MA(20): 1203.45`, `DIF: 0.153`); die Werte folgen dem Balken und die Legende zeigt beim Verlassen des Zeigers wieder nur die Bezeichnungen. Aufwärm-, fehlende oder außerhalb des Bereichs liegende Balken zeigen keinen Wert.
- **Parameterdialog:** `open_param_dialog(id, cx)` öffnet den Dialog für eine integrierte oder registrierte benutzerdefinierte Instanz (liefert `false` für eine unbekannte ID oder einen parameterlosen Indikator wie `Vol`). `confirm_param_dialog(cx)` validiert und übernimmt die bearbeiteten Werte (ungültige Werte lassen den Dialog offen und zeigen den Fehler); `cancel_param_dialog(cx)` schließt ihn ohne Änderungen; `param_dialog()` liefert den aktuellen Dialogzustand oder `None`.
- **Parameteraktualisierung außerhalb des Dialogs:** `set_indicator_key(id, key, cx)` ersetzt den Parameterschlüssel außerhalb des Dialogs. Es validiert den neuen Schlüssel, baut die Laufzeit neu auf, synchronisiert gegen die aktuelle Serie, bewahrt die bestehende Ausgabesichtbarkeit (neue Ausgaben sind standardmäßig sichtbar) und schließt den Dialog dieser Instanz, falls er offen ist. Ein ungültiger Schlüssel oder eine unbekannte ID liefert `false` und lässt die alte Instanz unberührt.

## Y-Achsenbindung

`set_indicator_axis(id, y_axis_id: Option<YAxisId>, cx)` bindet eine Instanz an eine Y-Achse ihres Bereichs. `None` bedeutet die primäre Achse des Bereichs (die erste konfigurierte Achse, standardmäßig linear rechts); eine unbekannte Achsen-ID wird zu `None` normalisiert. Die Bindung invalidiert nur den Szenen-Cache und fordert ein Neuzeichnen an — sie berechnet keine Indikatordaten neu. Mehrfachachsen-Layout und benutzerdefinierte Achsenkonfiguration werden mit den Achsen-APIs in der [View-API-Referenz](api-view.md) beschrieben.

## Benutzerdefinierte Indikatoren

Benutzerdefinierte Indikatoren sind reiner Rust-Code, der in das Host-Crate kompiliert und pro Ansicht registriert wird. Skripte, dynamische Bibliotheken oder Hot Reload sind nicht beteiligt.

- `IndicatorDefinition` liefert eine stabile `id()` (nicht-leeres ASCII bis 128 Bytes; `.`, `_`, `-`, `:` erlaubt), einen Anzeigenamen `name()`, `parameters() -> &'static [IndicatorParamSpec]` und `build(&IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError>`.
- `IndicatorParamSpec::integer(label, default, min, max)` und `IndicatorParamSpec::decimal(label, default, min, max)` beschreiben numerische Parameter (inklusive Bereich, endliche Metadaten, Standardwert innerhalb des Bereichs).
- `Indicator` stellt `outputs()` (`OutputSpec` mit `OutputDraw::Line` / `Step` / `Histogram` / `Circle` / `Band` und `OutputColor`-Semantik), `warmup()` und `create_state()` bereit (`IndicatorState` mit `next(&IndicatorInput)` für inkrementelle Updates und optionalem `compute_batch` für Parallelität).
- `IndicatorRegistry` hält die auf einer `KLineChartView` registrierten Definitionen. `register_indicator(Arc<dyn IndicatorDefinition>)` validiert Metadaten, baut den Prototyp mit den Standardparametern und validiert seine Ausgaben, bevor etwas gespeichert wird; Duplikate und ungültige Definitionen werden abgelehnt.
- Nach der Registrierung erstellen Sie Instanzen mit `create_registered_indicator(pane, CustomIndicatorKey::new(id, params), cx)` oder `create_registered_indicator_on_axis(pane, key, y_axis_id, cx)`; beide liefern `Result<IndicatorId, IndicatorBuildError>` und hinterlassen bei Fehlern keine Teilinstanz. Registrierte Instanzen nutzen Legenden-Ausgabeschalter, Parameterdialoge und Y-Achsenbindung genau wie integrierte. `set_registered_indicator_params(id, key, cx)` aktualisiert die Parameter einer bestehenden benutzerdefinierten Instanz (nur gleiche Definition; andere Definitionen, ungültige Parameter oder unbekannte IDs liefern einen Fehler und behalten die alte Instanz).
- `indicator_registry()` liefert die Registry der aktuellen Ansicht. Die Registrierung wirkt nur auf diese Ansicht und ändert bestehende Indikatoren, Layout oder Szene nicht.
- Zusätzlich zur lokalen `IndicatorRegistry` je View lässt sich ein schreibgeschützter `IndicatorCatalog` aus dem `IndicatorCatalogBuilder` über `view.set_indicator_catalog(Some(Arc<IndicatorCatalog>))` zwischen Views teilen (lokale Registry hat Vorrang). `Step` ergänzt Treppenlinien und `Band { other }` Füllbänder zwischen zwei Grenzen; `set_indicator_output_style` überschreibt Farbe/Breite je Ausgabe, und `view.indicator_snapshots()` erfasst serialisierbare Spezifikationen, Achsenbindungen, Sichtbarkeit und Stile (nur Erfassung, noch keine Wiederherstellungs-API). Siehe [Benutzerdefinierte Indikatoren](custom-indicators.md).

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

Das vollständige kompilierbare Beispiel (Definition, Zustand, Registrierung und Fenster-Setup) liegt in [`crates/klinegp-gpui/examples/custom_indicator.rs`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs).

## Grenzen

- Nur numerische Parameter; es gibt keine Zeichenketten-, Boolean- oder Enum-Parameter.
- Ausgaben nutzen die `OutputSpec`-Primitive (Line, Step, Histogram, Circle, Band); `Band` füllt zwischen zwei `Line`/`Step`-Grenzen, beliebige Zeichen-Callbacks gibt es nicht.
- Indikatoren lesen nur die aktuelle Chart-Serie — keine Berechnung über Symbole oder Perioden hinweg und keine zusätzlichen Datenquellen außer dem optionalen Umsatz-Sidecar.
- Benutzerdefinierte Indikatoren gibt es nur als Rust zur Kompilierzeit: keine Skripte, DSL oder Python, keine dynamischen Bibliotheken, kein Hot Reload, keine benutzerdefinierten Grundformen und kein Serialisierungsprotokoll von Drittanbietern.
- Das integrierte Set ist auf 27 Arten festgelegt; benutzerdefinierte Arten werden über `CustomIndicatorKey` adressiert und nicht zu `IndicatorKind` hinzugefügt.
- Indikator- und Ausgabesichtbarkeit liegen im Speicher. `view.indicator_snapshots()` erfasst sie zur Speicherung durch den Host (in dieser Version nur Erfassung; Arbeitsbereichs-Persistenz folgt später).

## Verwandte Themen

- [Erste Schritte](getting-started.md) — das Crate installieren und das erste Fenster öffnen.
- [Funktionen](capabilities.md) — die vollständige öffentliche Oberfläche und bekannte Grenzen.
- [Zeichnen & Overlays](overlays.md) — die Zeichenebene, die Bereiche und Stilmodell teilt.
- [View-API-Referenz](api-view.md) — gruppierte Methodentabellen für Indikatorverwaltung und Y-Achsen.
