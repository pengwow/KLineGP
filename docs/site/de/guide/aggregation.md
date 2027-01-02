---
title: Tick-Aggregation
description: "Handels-Ticks mit klinegp-agg zu OHLCV-Balken über mehrere Perioden aggregieren: feste und Kalender-Buckets, Zeitzonen, Issues, Seed, Umsatz und Snapshots."
---

# Tick-Aggregation

`klinegp-agg` ist ein optionales, eigenständiges Crate, das einzelne `TradeTick`-Trades in OHLCV-`Bar`-Werte für eine oder mehrere konfigurierte `Period`-Werte umwandelt. Es ist von den Chart-Crates getrennt: Es rendert nichts, öffnet keine Netzwerkverbindung und schreibt nichts in `Series`; der Host entscheidet, wie er die Ausgabe verwendet.

## Überblick

`TickAggregator` wendet jeden gültigen Tick atomar auf jede konfigurierte Periode an und gibt einen `AggregationBatch` mit einem `PeriodUpdate` pro Periode in konfigurierter Reihenfolge zurück. Jedes Update enthält den neuen sich bildenden Balken, seinen angesammelten Umsatz und den vorherigen, durch einen Rollover abgeschlossenen Balken (`closed`). Ein ignorierter Tick meldet ein `TickIssue` und ändert keinen Zustand.

- Deterministisch: Dieselben Ticks, dieselbe Konfiguration und dieselbe Zeitzone erzeugen immer dieselben Balken und Issues.
- Mehrere Perioden: Ein Tick kann mehrere Perioden gleichzeitig aktualisieren oder rollen.
- Feste und Kalender-Buckets: Feste nominelle Dauern richten sich an der UTC-Epoche aus; Wochen, Monate und Jahre folgen lokalen Kalendergrenzen in einer `ChartTimeZone`.
- Explizite Issues: Ungültige, außerhalb der Handelszeit liegende, doppelte und nicht in Reihenfolge liegende Ticks haben null Nebenwirkungen.
- Seed und Snapshot: Laden Sie mit `seed` abgeschlossenen Verlauf vor dem ersten `push` und lesen Sie mit `snapshot` den sich bildenden oder zuletzt abgeschlossenen Balken.
- Der Umsatz wird getrennt von `Bar` erfasst; `Bar` erhält keine zusätzlichen Felder.

## Installation

```toml
[dependencies]
klinegp-agg = "0.10.0"
```

Die direkten Abhängigkeiten des Crates sind `klinegp-core` und `thiserror`. Der Standard-Build zieht kein GPUI, kein TUI, kein `jiff` und keine andere Zeitzonen-Abhängigkeit; die transitiven Abhängigkeiten von `klinegp-core` selbst (etwa `serde`) gelten jedoch weiterhin.

## Schnellstart

```rust
use std::sync::Arc;

use klinegp_agg::{AggregationConfig, TickAggregator, TradeTick, TradingSession};
use klinegp_core::Period;

struct RegularSession;

impl TradingSession for RegularSession {
    fn is_open(&self, utc_ms: i64) -> bool {
        const OPEN: i64 = 9 * 3_600_000 + 30 * 60_000;
        const CLOSE: i64 = 16 * 3_600_000;
        let time_of_day = utc_ms.rem_euclid(24 * 3_600_000);
        (OPEN..CLOSE).contains(&time_of_day)
    }
}

fn main() {
    let config = AggregationConfig::new([Period::Min1, Period::Min5, Period::Hour1])
        .with_session(Arc::new(RegularSession));
    let mut agg = TickAggregator::new(config).expect("valid periods");

    let batch = agg.push(TradeTick {
        ts_ms: 1_704_188_400_000, // 2024-01-02T09:40:00Z
        price: 102.0,
        volume: 10.0,
        turnover: None, // falls back to price * volume
    });
    assert_eq!(batch.updates.len(), 3);
    let min5 = batch
        .updates
        .iter()
        .find(|update| update.period == Period::Min5)
        .expect("Min5 is configured");
    println!("Min5 ts={} close={} turnover={}", min5.bar.ts, min5.bar.close, min5.turnover);
}
```

`AggregationConfig::new(periods)` verwendet standardmäßig `ChartTimeZone::fixed(TimeZoneOffset::UTC)` und keine Sitzung; mit `with_timezone` ändern Sie Kalender-Buckets und mit `with_session` filtern Sie Tick-Zeitstempel. Das Beispiel im Repository deckt mehrperiodige Rollover, geseedeten Verlauf, einen abgelehnten Tick außerhalb der Handelszeit und die IANA-DST-Woche ab:

```sh
cargo run -p klinegp-agg --example synthetic_ticks
cargo run -p klinegp-agg --features iana-timezone --example synthetic_ticks
```

## API

Alle öffentlichen Elemente werden aus der Crate-Wurzel (`klinegp_agg`) exportiert.

| Element | Art | Zweck |
| --- | --- | --- |
| `TradeTick { ts_ms, price, volume, turnover }` | struct | Ein Trade. `ts_ms` ist in UTC-Millisekunden; `price` und `volume` müssen endlich und nicht-negativ sein; `turnover: Some(_)` muss endlich und nicht-negativ sein, und `None` fällt auf `price * volume` zurück. |
| `TradingSession` | trait | `is_open(&self, utc_ms: i64) -> bool` filtert Tick-Zeitstempel; `None` bedeutet immer geöffnet. Es ändert keine Bucket-Grenzen. |
| `AggregationConfig` | struct | Öffentliche Felder `periods`, `timezone` und `session`; `new(periods)` verwendet standardmäßig UTC ohne Sitzung, mit den Buildern `with_timezone` und `with_session`. |
| `TickAggregator` | struct | `new(config)` validiert die Perioden; `config()`, `seed(period, bars)`, `push(tick)` und `snapshot(period)`. |
| `AggregationBatch` | struct | `updates: Vec<PeriodUpdate>` in konfigurierter Reihenfolge (leer, wenn ignoriert) und `issued: TickDisposition`. |
| `PeriodUpdate` | struct | `period`, der aktuelle sich bildende `bar`, sein `turnover` und `closed: Option<ClosedBar>`. |
| `ClosedBar` | struct | Der endgültige `bar` und `turnover` eines durch einen Rollover abgeschlossenen Balkens. |
| `TickDisposition` | enum | `Applied` oder `Ignored(TickIssue)`. |
| `TickIssue` | enum | `OutOfOrder`, `Duplicate`, `NotTradingTime` oder `InvalidTick(TickField)`. |
| `TickField` | enum | `Price`, `Volume` oder `Turnover`. |
| `AggregationConfigError` | enum | `EmptyPeriods`, `DuplicatePeriod(period)` oder `InvalidPeriod(period)` aus `TickAggregator::new`. |
| `SeedError` | enum | `UnknownPeriod`, `AlreadyStarted`, `AlreadySeeded`, `InvalidBar`, `NotAligned` oder `NotIncreasing`. |

`TickIssue`, `TickField`, `TickDisposition`, `AggregationConfigError` und `SeedError` sind `#[non_exhaustive]`, daher benötigen externe `match`-Ausdrücke einen Wildcard-Zweig.

## Bucket-Semantik

### Feste nominelle Dauern

Perioden mit positiver nomineller Dauer (`Second1`/`Second5`/`Second15`/`Second30`, `Min1`/`Min5`/`Min15`/`Min30`, `Hour1`/`Hour4`, `Day1` und `Custom`-Spannen in Sekunden/Minuten/Stunden/Tagen) richten sich an der UTC-Epoche aus: Der Bucket-Start ist `ts_ms.div_euclid(nominal_ms) * nominal_ms`. Die konfigurierte Zeitzone ändert diese Buckets nie. `Day1` ist ein fester 24-Stunden-UTC-Bucket, kein lokaler Tag und kein Handelstag.

### Kalenderperioden

`Week1`, `Month1`, `Year1` und `Custom`-Wochen-/Monats-/Jahresspannen von mindestens einer Einheit folgen lokalen Kalendergrenzen in der konfigurierten `ChartTimeZone` (standardmäßig festes UTC). Wochen beginnen am Montag um 00:00 lokaler Zeit, Monate am Tag 1 um 00:00 lokaler Zeit und Jahre am 1. Januar um 00:00 lokaler Zeit.

### DST und frühester Zeitpunkt

Der `bar.ts` eines Kalender-Buckets ist der früheste UTC-Zeitpunkt, dessen lokale Wanduhrzeit in den Bucket fällt. Existiert ein Bucket-Start lokal nicht, weil eine Lücke durch Vorstellen der Uhr entsteht, beginnt der Bucket beim ersten Zeitpunkt nach dem Sprung; wiederholt sich eine lokale Zeit beim Zurückstellen der Uhr, wird das frühere Vorkommen verwendet. Ein `Week1`-Bucket kann über einen Übergang hinweg daher 167 oder 169 Stunden lang sein.

### Benutzerdefinierte Anker

`Custom`-Kalenderspannen gruppieren aufeinanderfolgende Einheiten ab festen Ankern: Wochen zählen ab dem 1969-12-29 (dem Montag der Woche, die den 1970-01-01 enthält), Monate ab 1970-01 und Jahre ab 1970. Eine Spanne von `0`, eine überlaufende feste Spanne oder eine Periode ohne feste oder Kalendersemantik wird mit `AggregationConfigError::InvalidPeriod` abgelehnt.

Die Bucket-Arithmetik verwendet `i128`-Zwischenwerte und klemmt auf den `i64`-Bereich, sodass beliebige `i64`-Zeitstempel weder in Panik geraten noch überlaufen. Leere Buckets erzeugen keine Balken: Ein Balken entsteht erst, wenn ein Tick zum ersten Mal in diesem Bucket landet.

## Issues

`push` prüft in einer festen Reihenfolge: Feldvalidierung, Sitzung, Duplikat, außer Reihenfolge oder geschlossener Bucket und schließlich die Anwendung. Jeder Fehlschlag liefert `TickDisposition::Ignored(issue)` mit leerem `updates` und lässt jede Zustandskomponente unberührt, einschließlich des zuletzt angewendeten Zeitstempels und Ticks, der sich bildenden Balken und des Umsatzes. Spätere gültige Ticks funktionieren normal weiter.

| Issue | Wann |
| --- | --- |
| `InvalidTick(TickField)` | Ein Feld ist nicht endlich oder negativ. Das erste ungültige Feld in der Reihenfolge `Price`, dann `Volume`, dann `Turnover` wird gemeldet. |
| `NotTradingTime` | Das konfigurierte `TradingSession::is_open` lieferte für den Tick-Zeitstempel `false`. |
| `Duplicate` | Der Tick wiederholt exakt den zuvor angewendeten Tick in `ts_ms`, `price`, `volume` und `turnover`. Ticks in derselben Millisekunde mit abweichenden Feldern sind verschiedene Trades. |
| `OutOfOrder` | `ts_ms` liegt früher als der zuletzt angewendete Zeitstempel, oder der Bucket einer konfigurierten Periode liegt früher als der letzte Bucket dieser Periode, oder er entspricht ihrem geschlossenen oder geseedeten Bucket, während kein sich bildender Balken existiert. |

Jeder `push` startet den Aggregator, auch ein ignorierter: Ein späteres `seed` liefert `SeedError::AlreadyStarted`.

## Seed

`seed(period, bars)` lädt abgeschlossene historische Balken vor dem ersten `push`, höchstens einmal pro konfigurierter Periode. Jeder Balken wird der Reihenfolge nach validiert: `Bar::validate`, dann streng steigendes `ts`, dann `ts == bucket_start` für die Periode und die konfigurierte Zeitzone. Der erste Fehlschlag liefert einen `SeedError` und schreibt nichts.

```rust
use klinegp_agg::{AggregationConfig, TickAggregator};
use klinegp_core::{Bar, Period};

let mut agg = TickAggregator::new(AggregationConfig::new([Period::Min5]))
    .expect("valid aggregation config");
agg.seed(
    Period::Min5,
    &[Bar {
        ts: 1_704_188_100_000, // 2024-01-02T09:35:00Z, aligned to a 5-minute bucket
        open: 100.5,
        high: 102.0,
        low: 100.0,
        close: 101.5,
        volume: 120.0,
    }],
)
.expect("aligned seed bars");
```

Nach einem erfolgreichen Seed gilt der letzte Balken als der jüngste abgeschlossene Balken. `snapshot(period)` liefert ihn, bis sich ein neuer sich bildender Balken öffnet, und Ticks in diesem geseedeten Bucket sind `OutOfOrder`; ein Tick in einem neueren Bucket öffnet einen sich bildenden Balken mit `closed = None`. Ein leerer Slice markiert die Periode als geseedet, ohne ihren Zustand zu ändern.

`snapshot(period)` liefert den aktuellen sich bildenden Balken, andernfalls den jüngsten abgeschlossenen oder geseedeten Balken. Eine unbekannte oder nicht geseedete Periode liefert `None`.

## Umsatz & Series-Anbindung

Jeder Tick trägt `turnover = tick.turnover.unwrap_or(tick.price * tick.volume)` zum sich bildenden Balken jeder konfigurierten Periode bei. `PeriodUpdate.turnover` ist der aktuelle Gesamtwert des sich bildenden Balkens und `ClosedBar.turnover` der endgültige Gesamtwert des abgeschlossenen Balkens; ein neuer sich bildender Balken beginnt mit dem Tick, der ihn geöffnet hat.

Umsatzwerte sind nicht-negativ und niemals NaN. Für normale Größenordnungen sind sie endlich, aber extreme endliche Eingaben, deren Produkt oder aufsummierte Summe `f64` überläuft, ergeben `+infinity` ohne Panik; Endlichkeit ist keine harte Garantie.

`Bar` behält seine bestehenden Felder. Das Crate ruft niemals GPUI-, TUI- oder `Series`-APIs auf: Der Host entscheidet, ob er `PeriodUpdate.bar` in seine `Series` schreibt und `turnover` im Umsatz-Sidecar der `Series` ablegt (zum Beispiel mit `Series::set_turnover`). Balken und Umsatz gehören ansonsten dem Host.

## Feature `iana-timezone`

Das Feature `iana-timezone` ist standardmäßig deaktiviert und reicht `klinegp-core/iana-timezone` weiter; das Crate selbst hängt nicht von `jiff` ab. Aktivieren Sie es, wenn Kalender-Buckets IANA-Zonen und DST-Regeln folgen sollen:

```sh
cargo add klinegp-agg --features iana-timezone
```

```rust
use klinegp_agg::{AggregationConfig, TickAggregator, TradeTick};
use klinegp_core::{ChartTimeZone, Period};

let zone = ChartTimeZone::iana("America/New_York").expect("bundled IANA zone");
let mut agg = TickAggregator::new(
    AggregationConfig::new([Period::Week1]).with_timezone(zone),
)
.expect("valid aggregation config");
let batch = agg.push(TradeTick {
    ts_ms: 1_710_054_000_000, // 2024-03-10T07:00:00Z, Sunday 03:00 EDT
    price: 100.0,
    volume: 1.0,
    turnover: None,
});
assert_eq!(batch.updates[0].bar.ts, 1_709_528_400_000);
```

In der DST-Woche ab 2024-03-10 landet der erste Tick oben in einem `Week1`-Bucket, der am lokalen Montag 2024-03-04 00:00 EST beginnt, also 2024-03-04T05:00:00Z (`1_709_528_400_000`). Die folgende Woche beginnt am lokalen Montag 2024-03-11 00:00 EDT, 2024-03-11T04:00:00Z (`1_710_129_600_000`), sodass die Woche 167 Stunden lang ist. Vergangene und zukünftige Übergänge folgen derselben Regel des frühesten Zeitpunkts.

Ohne das Feature steuern feste Versätze und benutzerdefinierte `TimeZoneResolver`-Implementierungen weiterhin Kalender-Buckets, aber `ChartTimeZone::iana` ist nicht verfügbar, und Standard-Builds fügen keine `jiff`-Abhängigkeit hinzu.

## Grenzen und Nichtziele

- Kein eingebauter Handelskalender, keine Feiertagstabelle, keine Handelstagszuordnung und kein Bucketing für Overnight-Sitzungen. `TradingSession` filtert nur einzelne Tick-Zeitstempel und definiert niemals Bucket-Grenzen neu.
- Kein Marktdaten-Feed, kein Netzwerk-Client, kein Börsenprotokoll und keine Aktualisierung der Online-Zeitzonendatenbank.
- Keine Persistenz, Serialisierung oder Checkpoints des Aggregatorzustands und kein Routing für mehrere Symbole oder Feeds.
- Keine GPUI-/TUI-Integration, kein Rendering und keine UI; der Aggregator ist headless.
- Keine Schreibzugriffe auf `Series`: Der Host besitzt die Speicherung von Balken und Umsatz.
- Kein Order-Matching, keine Positionen und keine Risikokontrollen.
- Leere Buckets werden nicht mit synthetischen Balken gefüllt, und jede Periode bietet nur einen sich bildenden Balken; `snapshot` liefert einen Balken ohne Umsatz.

Verwandt: [Funktionen](capabilities.md), [Erste Schritte](getting-started.md), [Datenanbindung](data-integration.md), [Achsen & Formatierung](axes-and-formatting.md), [Versionen & Kompatibilität](migration.md).
