---
title: Eigene Indikatoren
description: Kompilierzeit-Rust-Indikatoren in einer KLineChartView implementieren, registrieren, erstellen und neu konfigurieren.
---

# Eigene Indikatoren

Eigene Indikatoren erweitern die feste Menge der integrierten Indikatoren mit gewöhnlichem Rust-Code, der in das Host-Crate kompiliert wird. Eine Definition implementiert `IndicatorDefinition`, liefert Metadaten für numerische Parameter und baut einen inkrementellen `Indicator`. Der Host registriert die Definition an einer bestimmten `KLineChartView`, erstellt daraus Instanzen und kann später die Parameter einer Instanz ersetzen, ohne die Ansicht neu zu bauen.

Diese Seite beschreibt den Erweiterungsvertrag, führt durch das Beispiel `HighLowChannelDef` und listet die Ansichts-APIs und Grenzen auf. Das Verhalten integrierter Indikatoren wird unter [Indikatoren](indicators.md) behandelt.

## Einordnung

- Eigene Indikatoren werden zur Kompilierzeit in das Rust-Crate des Hosts selbst kompiliert. Es gibt keine Skripte, dynamischen Bibliotheken, kein Hot Reload und kein Protokoll für die Registrierung zur Laufzeit.
- Die Registry gehört zu einer einzelnen `KLineChartView`-Instanz und nicht zu einer globalen Tabelle. Eine an einem Chart registrierte Definition ist für eine andere Ansicht nicht sichtbar.
- Die erste Version unterstützt nur numerische Parameter und verwendet die vorhandenen Ausgabeprimitiven (Linie, Histogramm und Kreis) zusammen mit der bestehenden Theme-Farbsemantik wieder.
- Registrierte Instanzen verhalten sich wie integrierte Instanzen: Sie erscheinen in der Legende des Bereichs, nehmen an der automatischen Achsenbereichsberechnung teil, öffnen den gemeinsamen Parameterdialog und binden sich über dieselben Ansichtsmethoden an Y-Achsen.

## Schnittstellen

### IndicatorDefinition

`IndicatorDefinition` ist die Kompilierzeitbeschreibung eines eigenen Indikators. `id` ist die stabile Identität, die in `IndicatorSpec` gespeichert wird; `name` ist der grundlegende Anzeigename in Legende und Parameterdialog, ohne das automatisch angehängte Parameter-Suffix.

| Methode | Vertrag |
|---|---|
| `id(&self) -> &str` | Stabile Definitions-ID. Muss ein nicht leerer ASCII-Bezeichner mit höchstens 128 Bytes sein; `.`, `_`, `-` und `:` sind erlaubt, zum Beispiel `example.high-low-channel`. |
| `name(&self) -> &str` | Nicht leerer grundlegender Anzeigename. Parameterwerte hängt die Registry an (`NAME(p1,p2)`), daher darf der Name sie nicht enthalten. |
| `parameters(&self) -> &'static [IndicatorParamSpec]` | Metadaten numerischer Parameter in Instanzreihenfolge. Die Standardimplementierung liefert ein leeres Slice. |
| `build(&self, params: &IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError>` | Baut eine Berechnungsinstanz aus bereits validierten Parametern. Gibt `IndicatorBuildError::Invalid` zurück, wenn die Fabrik die Werte ablehnt. |

### Indicator

`Indicator` beschreibt die Ausgaben und erzeugt die inkrementelle Zustandsmaschine, die sie berechnet. Das Trait ist `Send + Sync` und wird von integrierten und eigenen Indikatoren gemeinsam genutzt.

| Methode | Vertrag |
|---|---|
| `outputs(&self) -> &[OutputSpec]` | Mindestens eine Ausgabe. `OutputId`-Werte müssen bei 0 beginnen und fortlaufend sein; Ausgabenamen müssen nicht leer und eindeutig sein. |
| `warmup(&self) -> usize` | Die ersten `warmup` Balken (`0..warmup`) melden für jede Ausgabe fehlende Werte. |
| `create_state(&self) -> Box<dyn IndicatorState>` | Erzeugt einen inkrementellen Zustand, der leer beginnt und jeweils einen Balken weitergeht. |
| `recompute_all(&self, series: &Series) -> Vec<Vec<f64>>` | Vollständiges Referenzergebnis in ausgangsorientierter Reihenfolge. Die Standardimplementierung spielt denselben inkrementellen `step_with_turnover` und das `snapshot` für den entstehenden Balken aus einem frischen Zustand erneut ab; überschreiben Sie sie nur, wenn Sie eine unabhängige mathematische Referenz zur Gegenprobe benötigen. |

### IndicatorState

`IndicatorState` ist die inkrementelle Berechnungseinheit. Die Ansicht treibt sie einmal pro Balken voran und verwendet einen Snapshot, um den entstehenden Balken neu zu berechnen, ohne den festgeschriebenen Zustand zu verändern.

| Methode | Vertrag |
|---|---|
| `step(&mut self, bar: &Bar, out: &mut [f64])` | Treibt einen Balken voran. `out.len()` entspricht der Anzahl der Ausgaben; schreiben Sie `f64::NAN` für einen fehlenden Wert. |
| `step_with_turnover(&mut self, bar: &Bar, turnover: Option<f64>, out: &mut [f64])` | Treibt einen Balken mit dem optionalen bekannten Umsatz-Seitenwert für diesen Balken voran. Die Standardimplementierung delegiert an `step`, daher müssen Indikatoren ohne Umsatzbezug sie nicht überschreiben. |
| `snapshot(&self) -> Box<dyn IndicatorState>` | Konstante Kopie des Zustands, die zur Neuberechnung eines entstehenden Balkens dient. Sie darf keine historischen Ausgabearrays kopieren. |

### Ausgaben und Farben

`OutputSpec` ist eine Ausgabedeklaration: `{ id: OutputId, name, draw: OutputDraw, color: OutputColor }`. `OutputId` ist der nullbasierte Index in `outputs()`.

- `OutputDraw::Line` zeichnet eine Polylinie durch endliche Werte.
- `OutputDraw::Histogram` zeichnet Balken, gemessen von einer Nulllinie.
- `OutputDraw::Circle` zeichnet für jeden endlichen Wert einen Punkt an der Balkenposition.

`OutputColor` wird von der Anzeigeschicht gegen das aktive Theme aufgelöst:

| Wert | Aufgelöste Farbsemantik |
|---|---|
| `OutputColor::Palette(u8)` | Verwendet `theme.series_palette[index % 8]`. |
| `OutputColor::Volume` | Verwendet `theme.volume_up`, wenn der Balken bei oder über seinem Eröffnungskurs schließt, sonst `theme.volume_down`. |
| `OutputColor::Sign` | Verwendet `theme.up`, wenn der Wert `>= 0` ist, sonst `theme.down`. |
| `OutputColor::Midpoint` | Verwendet `theme.up`, wenn der Wert unter dem `(high + low) / 2` des Balkens liegt, sonst `theme.down`; der Punkt wird übersprungen, wenn der Balken fehlt. |
| `OutputColor::Rising` | Verwendet `theme.up`, wenn der Wert größer als die Rohausgabe des vorherigen Balkens ist (fehlend oder nicht endlich zählt als negative Unendlichkeit), sonst `theme.down`. |

### Parameter

`IndicatorParamSpec` beschreibt einen numerischen Parameter. Seine Feldtabelle wird vom Parameterdialog und von der Validierung gemeinsam verwendet:

| Feld | Typ | Bedeutung |
|---|---|---|
| `label` | `&'static str` | Feldbeschriftung im Parameterdialog. Darf nicht leer sein. |
| `default` | `f64` | Wert für neue Instanzen und beim Registrieren des Definitionsprototyps. |
| `min` | `f64` | Einschließende untere Grenze. |
| `max` | `f64` | Einschließende obere Grenze. |
| `integer` | `bool` | Ob Werte und Metadaten ganzzahlig sein müssen. |

Erstellen Sie eine Spezifikation mit `IndicatorParamSpec::new(label, default, min, max, integer)`, `IndicatorParamSpec::integer(label, default, min, max)` oder `IndicatorParamSpec::decimal(label, default, min, max)`.

- Die Registrierung validiert die Metadaten: Die Beschriftung ist nicht leer, alle Grenzen und der Standardwert sind endlich, `min <= max`, der Standardwert liegt im einschließenden Bereich und ganzzahlige Parameter tragen ganzzahlige Metadaten.
- Erstellen oder Aktualisieren einer Instanz validiert jeden Wert: Er muss endlich sein, bei Bedarf ganzzahlig sein und im einschließenden Bereich liegen.

### Identität, Registry und Fehler

| Typ | Rolle |
|---|---|
| `CustomIndicatorKey` | Instanzschlüssel `{ definition: IndicatorDefId, params: IndicatorParams }`, gebaut mit `CustomIndicatorKey::new(def_id, params)`. |
| `IndicatorSpec` | Instanzidentität: `Builtin(IndicatorKey)` oder `Custom(CustomIndicatorKey)`. |
| `IndicatorDefId` | Validierte Definitions-ID; `is_valid()` prüft die ASCII-Bezeichnerregeln. |
| `IndicatorRegistry` | Definitions-Tabelle pro Ansicht mit `new`, `len`, `is_empty`, `definition`, `register` und `build`. Integrierte Indikatoren werden nicht aufgeführt. |
| `IndicatorDefinitionError` | Registrierungsfehler: `Invalid` Metadaten oder `Duplicate` Definitions-ID. Bei einer fehlgeschlagenen Registrierung wird nichts gespeichert. |
| `IndicatorBuildError` | Fehler beim Erstellen oder Neukonfigurieren einer Instanz: `UnknownDefinition` oder `Invalid` Parameter. |

## Eine Definition implementieren

Das kompilierbare Beispiel in [`crates/klinegp-gpui/examples/custom_indicator.rs`](https://github.com/pengwow/KLineGP/blob/main/crates/klinegp-gpui/examples/custom_indicator.rs) baut einen rollierenden Hoch-/Tiefkanal. Seine Form ist die empfohlene Vorlage für jeden eigenen Indikator:

- Die Definitionsstruktur `HighLowChannelDef` liefert die ID `example.high-low-channel` und den Anzeigenamen `CHANNEL`.
- Sie deklariert einen ganzzahligen Parameter `Window` mit Standardwert `20` und einschließendem Bereich `2..=240`.
- Das Repository-Beispiel verwendet die lokalisierte Beschriftung `"窗口"`; der Codeblock unten verwendet `"Window"`, damit der Code sprachübergreifend identisch bleibt. Die Beschriftung ist ein `&'static str` zur Kompilierzeit und wird wortgetreu angezeigt.
- Die Berechnung `HighLowChannel` deklariert drei Ausgaben: `UPPER` (`Line`, `Palette(0)`), `LOWER` (`Line`, `Palette(1)`) und `MID` (`Circle`, `Palette(2)`).
- `warmup()` liefert `period - 1`, sodass die ersten `period - 1` Balken fehlende Werte melden, während sich das Fenster füllt.
- Der Zustand hält eine `VecDeque` aus `(high, low)`-Paaren, begrenzt auf die Fensterlänge, und schreibt `UPPER`, `LOWER` und deren Mittelpunkt, sobald das Fenster voll ist.
- `snapshot()` klont den Zustand fester Größe (das Fenster samt Länge), und `recompute_all` bleibt bei der Standardimplementierung.

```rust
use std::collections::VecDeque;

use klinegp_core::{
    Bar, Indicator, IndicatorBuildError, IndicatorDefinition, IndicatorParamSpec,
    IndicatorParams, IndicatorState, OutputColor, OutputDraw, OutputId,
    OutputSpec,
};

const DEF_ID: &str = "example.high-low-channel";
const PARAMS: [IndicatorParamSpec; 1] =
    [IndicatorParamSpec::integer("Window", 20.0, 2.0, 240.0)];

struct HighLowChannel {
    period: usize,
    outputs: Vec<OutputSpec>,
}

impl HighLowChannel {
    fn new(period: usize) -> Self {
        let outputs = vec![
            OutputSpec {
                id: OutputId(0),
                name: "UPPER".into(),
                draw: OutputDraw::Line,
                color: OutputColor::Palette(0),
            },
            OutputSpec {
                id: OutputId(1),
                name: "LOWER".into(),
                draw: OutputDraw::Line,
                color: OutputColor::Palette(1),
            },
            OutputSpec {
                id: OutputId(2),
                name: "MID".into(),
                draw: OutputDraw::Circle,
                color: OutputColor::Palette(2),
            },
        ];
        Self { period, outputs }
    }
}

struct HighLowState {
    period: usize,
    window: VecDeque<(f64, f64)>,
}

impl Indicator for HighLowChannel {
    fn outputs(&self) -> &[OutputSpec] {
        &self.outputs
    }

    fn warmup(&self) -> usize {
        self.period - 1
    }

    fn create_state(&self) -> Box<dyn IndicatorState> {
        Box::new(HighLowState {
            period: self.period,
            window: VecDeque::with_capacity(self.period),
        })
    }
}

impl IndicatorState for HighLowState {
    fn step(&mut self, bar: &Bar, out: &mut [f64]) {
        self.window.push_back((bar.high, bar.low));
        if self.window.len() > self.period {
            self.window.pop_front();
        }
        if self.window.len() < self.period {
            out.fill(f64::NAN);
            return;
        }
        let upper = self
            .window
            .iter()
            .map(|(high, _)| *high)
            .fold(f64::NEG_INFINITY, f64::max);
        let lower = self
            .window
            .iter()
            .map(|(_, low)| *low)
            .fold(f64::INFINITY, f64::min);
        out[0] = upper;
        out[1] = lower;
        out[2] = (upper + lower) / 2.0;
    }

    fn snapshot(&self) -> Box<dyn IndicatorState> {
        Box::new(Self {
            period: self.period,
            window: self.window.clone(),
        })
    }
}

struct HighLowChannelDef;

impl IndicatorDefinition for HighLowChannelDef {
    fn id(&self) -> &str {
        DEF_ID
    }

    fn name(&self) -> &str {
        "CHANNEL"
    }

    fn parameters(&self) -> &'static [IndicatorParamSpec] {
        &PARAMS
    }

    fn build(&self, params: &IndicatorParams) -> Result<Box<dyn Indicator>, IndicatorBuildError> {
        let period = match params.as_slice() {
            [period] => *period,
            _ => return Err(IndicatorBuildError::invalid("expected one period")),
        };
        if !period.is_finite() || period.fract() != 0.0 || !(2.0..=240.0).contains(&period) {
            return Err(IndicatorBuildError::invalid(
                "period must be an integer between 2 and 240",
            ));
        }
        Ok(Box::new(HighLowChannel::new(period as usize)))
    }
}
```

## Registrieren, erstellen und aktualisieren

| Ansichtsmethode | Verhalten |
|---|---|
| `register_indicator(Arc<dyn IndicatorDefinition>)` | Registriert die Definition in der Registry dieser Ansicht. Doppelte IDs, ungültige Metadaten, abgelehnte Standardparameter oder ein fehlschlagender Standard-Build liefern `IndicatorDefinitionError` und schreiben nichts. Die Registrierung macht die Definition nur für spätere Erstellung verfügbar; vorhandene Indikatoren, Layout oder Szene bleiben unberührt. |
| `create_registered_indicator(pane, key, cx)` | Erstellt eine Instanz an der Hauptachse des Bereichs und liefert `Result<IndicatorId, IndicatorBuildError>`. Unbekannte Definitionen, ungültige Parameter, unbekannte Bereiche und erschöpfte IDs liefern einen Fehler, ohne eine Teilinstanz zu hinterlassen. |
| `create_registered_indicator_on_axis(pane, key, y_axis_id: Option<YAxisId>, cx)` | Wie oben, aber an eine bestimmte Y-Achse gebunden (`Some`-ID bindet an diese Achse; `None` oder eine unbekannte Achsen-ID wird wie bei der Erstellung integrierter Indikatoren auf die Hauptachse normalisiert). |
| `create_registered_indicator_pane(key, insert: PaneInsert, cx)` | Erstellt atomar einen neuen Indikatorbereich samt seiner registrierten Instanz und liefert `Result<(PaneId, IndicatorId), IndicatorBuildError>`. Eine unbekannte Definition oder ungültige Parameter behalten ihren ursprünglichen `IndicatorBuildError` (`UnknownDefinition` oder `Invalid`); ein unbekanntes `PaneInsert::After`-Ziel oder erschöpfte Bereichs-/Indikator-IDs liefern `Invalid`. Fehler hinterlassen weder einen Teilbereich noch eine Teilinstanz, und bei Erfolg synchronisiert sich der Indikator sofort mit der aktuellen Serie. |
| `set_registered_indicator_params(id, key, cx)` | Ersetzt die Parameter einer vorhandenen eigenen Instanz und liefert `Result<bool, IndicatorBuildError>`. Nur dieselbe Definition wird akzeptiert; identische Parameter liefern `Ok(false)`. |
| `indicator_registry()` | Liefert eine Referenz auf die `IndicatorRegistry` der Ansicht, damit der Host `len`, `is_empty` und registrierte Definitionen prüfen kann. |

- Bei Erfolg baut `set_registered_indicator_params` die Laufzeit aus der aktuellen Serie neu auf, setzt den inkrementellen Zustand zurück, bewahrt Bereich, Achsenbindung und Sichtbarkeit der Ausgaben, schließt den Parameterdialog dieser Instanz und fordert ein Neuzeichnen an. Ungültige Parameter, eine andere Definitions-ID oder ein unbekannter Indikator liefern einen Fehler und lassen die alte Instanz unverändert.
- Registrierte Instanzen verwenden die Legende, die Ausgabenschalter, den Einstieg in den Parameterdialog und die Y-Achsenbindung der integrierten Instanzen wieder. Beim Bestätigen des Dialogs werden die bearbeiteten Werte an die Registry übergeben, die sie gegen die `IndicatorParamSpec`-Metadaten validiert (Endlichkeit, Ganzzahlbedingung und Bereich); bei einem Fehler bleibt der Dialog offen und zeigt den Fehler an, während die alte Instanz unverändert bleibt.
- Die Registry wirkt nur auf die aktuelle Ansicht; andere Ansichten behalten ihre eigenen Definitionen und Instanzen.

```rust
use std::sync::Arc;

use klinegp_core::{CustomIndicatorKey, PaneId};

let indicator_id = chart.update(cx, |view, cx| {
    // The registry belongs to this view; registering the same id twice is an error.
    view.register_indicator(Arc::new(HighLowChannelDef))
        .expect("valid custom indicator definition");

    let id = view
        .create_registered_indicator(
            PaneId(0),
            CustomIndicatorKey::new("example.high-low-channel", [20.0]),
            cx,
        )
        .expect("registered definition and valid parameters");

    // Update the parameters outside the dialog; only the same definition is accepted.
    let changed = view
        .set_registered_indicator_params(
            id,
            CustomIndicatorKey::new("example.high-low-channel", [40.0]),
            cx,
        )
        .expect("same definition with valid parameters");
    assert!(changed);

    assert_eq!(view.indicator_registry().len(), 1);
    id
});
```

## Grenzen

- Nur numerische Parameter; es gibt keine Zeichenfolgen-, Booleschen oder Aufzählungsparameter.
- Ausgaben sind auf `OutputDraw::Line`, `OutputDraw::Histogram` und `OutputDraw::Circle` mit der bestehenden `OutputColor`-Semantik beschränkt. Eigene Zeichenprimitive werden nicht unterstützt.
- Indikatoren lesen nur die aktuelle Chart-Serie. Berechnungen über Symbole oder Perioden hinweg sind nicht verfügbar, und der optionale Umsatz-Seitenwert ist die einzige zusätzliche Eingabe.
- Eigene Indikatoren sind ausschließlich Rust zur Kompilierzeit: keine Skriptsprache, kein DSL, kein Python, keine dynamischen Bibliotheken, kein Hot Reload, keine eigenen Grafikprimitive und kein Serialisierungsprotokoll von Drittanbietern.
- Die Registry ist pro `KLineChartView` isoliert. Es gibt keine gemeinsame globale Registry, und Ansichten werden nicht miteinander synchronisiert.
- Eigene Indikatoren werden nicht persistiert. Indikator-Layouts, Parameter und Sichtbarkeit bleiben im Speicher und müssen vom Host gespeichert werden.

## Verwandte Themen

- [Indikatoren](indicators.md) — die 27 integrierten Indikatoren, Legenden, Ausgabenschalter und Parameterdialoge.
- [View-API-Referenz](api-view.md) — gruppierte Methodentabellen für Indikatorverwaltung und Y-Achsenbindung.
- [Erste Schritte](getting-started.md) — die Crates installieren und das Beispiel `custom_indicator` ausführen.
