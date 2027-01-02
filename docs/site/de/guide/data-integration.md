---
title: Datenanbindung
description: Datenmodell, Perioden, asynchrones Paging mit DataLoader, push_tick, Echtzeit-Abonnements, Symbol- und Periodenwechsel sowie häufige Fallstricke.
---

# Datenanbindung

Alle Marktdaten liefert der Host. KLineGP speichert, validiert, aggregiert und rendert Balken und Ticks, bringt aber keinen Marktdaten-Feed und keinen Netzwerk-Client mit. `DataLoader` kann optional `subscribe` für Echtzeit-Aktualisierungen implementieren; die Ansicht verwaltet dann die Abonnement-Sitzung und wendet eingehende Ticks und vollständige Balken an. Diese Seite behandelt das Datenmodell (`Bar`, `Tick`, `Series`, `Period`), das asynchrone Laden des Verlaufs über `DataLoader`, Echtzeit-`push_tick` und Abonnements, den Wechsel von Symbol und Periode sowie die Fallstricke, über die Host-Integrationen am häufigsten stolpern. Für das Einbinden der Ansicht selbst beginnen Sie mit [Einbettung](embedding.md).

## Datenmodell

### Bar

Ein `Bar` ist eine OHLCV-Kerze in rohen numerischen Einheiten; sein Speicherlayout ist auf 48 Bytes festgelegt.

| Feld | Typ | Einheit und Regel |
|---|---|---|
| `ts` | `i64` | Startzeit des Balkens in UTC-Millisekunden. Die strikte Steigerung prüft `Series`, nicht `Bar` allein. |
| `open` | `f64` | Eröffnungskurs in rohen Preiseinheiten. |
| `high` | `f64` | Höchstkurs in rohen Preiseinheiten. |
| `low` | `f64` | Tiefstkurs in rohen Preiseinheiten. |
| `close` | `f64` | Schlusskurs in rohen Preiseinheiten. |
| `volume` | `f64` | Volumen in rohen Volumeneinheiten; muss nicht-negativ sein. |

`Bar::validate` (läuft auch, sobald ein Balken in `Series` eintritt) erzwingt:

- jedes Gleitkommafeld (`open`, `high`, `low`, `close`, `volume`) muss endlich sein;
- `volume >= 0`;
- `high >= max(open, close)` und `low <= min(open, close)`.

Preise müssen nicht positiv sein. `ts` muss innerhalb einer Serie streng steigend sein; diese Regel gehört zu `Series`, sodass ein einzelner Balken auch konstruiert werden kann, bevor seine Nachbarn bekannt sind.

### Tick

Ein `Tick` ist ein Marktschritt, den der vorgelagerte Feed bereits auf ein Balkenintervall ausgerichtet hat.

| Feld | Typ | Einheit und Regel |
|---|---|---|
| `ts` | `i64` | Startzeit des Balkenintervalls in UTC-Millisekunden, vorgelagert ausgerichtet. |
| `price` | `f64` | Ausführungspreis in rohen Preiseinheiten; muss endlich sein. |
| `volume_delta` | `f64` | Volumenzuwachs dieses Ticks; muss endlich und nicht-negativ sein. |

`Tick::validate` lehnt nicht-endliche Preise, nicht-endliche Volumenzuwächse und negative Zuwächse ab. Die Bibliothek rundet Tick-Zeitstempel niemals auf eine Periodengrenze; siehe die Fallstricke am Ende dieser Seite.

### Series

`Series` ist der Container, aus dem die Ansicht zeichnet: ein streng zeitlich steigendes Array abgeschlossener Balken plus höchstens ein sich bildender Balken (der neueste, noch offene Balken).

- Konstruktion: `Series::new(symbol, period)` erstellt eine leere Serie (`revision = 0`, `epoch = 0`); `Series::from_closed(symbol, period, bars)` baut aus abgeschlossenen Balken auf; `Series::from_closed_with_turnover(symbol, period, bars, turnover)` hängt zusätzlich die ausgerichtete Umsatzspalte an. Beide Konstruktoren sind atomar: Jeder ungültige Balken oder Umsatzwert lässt den gesamten Aufruf fehlschlagen, und es wird keine Teilserie zurückgegeben.
- Lesen: `len()` zählt abgeschlossene plus sich bildende Balken, `len_closed()` nur abgeschlossene Balken, `is_empty()` ist wahr, wenn keiner von beiden existiert; `get(index)` indexiert zuerst abgeschlossene Balken und dann den sich bildenden Balken, `last()` bevorzugt den sich bildenden Balken, `closed()` gibt den Schnitt der abgeschlossenen Balken zurück und `forming()` den optionalen sich bildenden Balken.
- Umsatz-Sidecar: eine optionale Umsatzspalte pro Balken, ausgerichtet auf jeden Balken (abgeschlossen + sich bildend). Unbekannte Positionen werden als `NaN` gespeichert; bekannte Werte liest man mit `turnover_at(index)`, das `None` für Indizes außerhalb des Bereichs, eine fehlende Spalte oder eine unbekannte Position liefert. `set_turnover(Option<Vec<f64>>)` setzt oder entfernt die Spalte; übergebene Werte müssen endlich und nicht-negativ sein, und die Länge muss der Balkenanzahl entsprechen.
- Versionierung: `revision()` erhöht sich bei jeder wirksamen Änderung (Anhängen, Tick-Aktualisierung, Voranstellen, Umsatzänderung). `epoch()` ist der historische Ursprung: Er erhöht sich, wenn älterer Verlauf vorangestellt wird oder sich die Umsatzspalte ändert (einschließlich des ersten `append_closed_with_turnover`-Aufrufs, der den Sidecar einrichtet), was Indikatoren signalisiert, komplett neu aufzubauen. Das reine Anhängen neuerer Balken ändert `epoch()` nie, es sei denn, dieses Anhängen ist der erste `append_closed_with_turnover`-Aufruf, der den Umsatz-Sidecar einrichtet.
- Die Periode ist Metadatum: `Series` speichert `Period` nur für Anzeige- und Anfragesemantik; Ticks werden nicht zu Intervallen aggregiert.

## Perioden

`Period` ist ein `#[non_exhaustive]`-Enum. Neben den ursprünglichen `Min1`, `Min5`, `Min15`, `Min30`, `Hour1`, `Hour4`, `Day1`, `Week1` und `Month1` definiert es `Second1`, `Second5`, `Second15`, `Second30`, `Year1` und `Custom(PeriodSpec)`. Alle Zeitstempel in der Bibliothek sind UTC-Millisekunden. `Period` ist nur Metadatum für Anfrage- und Anzeigesemantik: `Series` richtet Ticks weder an Periodengrenzen aus noch aggregiert es Ticks zu Balken; der Host liefert bereits für die angefragte Periode gebündelte Balken.

`PeriodSpec { unit: PeriodUnit, span: u32 }` kombiniert eine Spanne mit `PeriodUnit::{Second, Minute, Hour, Day, Week, Month, Year}`. Beispielsweise liefert `Period::Custom(PeriodSpec { unit: PeriodUnit::Minute, span: 2 }).label()` den Wert `2m`, während `Period::Custom(PeriodSpec { unit: PeriodUnit::Second, span: 5 })` UTC-Zeitlabels als `HH:mm:ss` formatiert.

| Varianten | Beispiele für `label()` | `nominal_ms()` |
|---|---|---|
| `Min1`..`Day1` | `1m`, `5m`, `15m`, `30m`, `1h`, `4h`, `1d` | `Some(...)` mit festen Millisekundenlängen |
| `Week1`, `Month1`, `Year1` | `1w`, `1M`, `1Y` | `None`; kalenderabhängig |
| `Second1`, `Second5`, `Second15`, `Second30` | `1s`, `5s`, `15s`, `30s` | `Some(1000)`..`Some(30000)` |
| `Custom(PeriodSpec)` | `{span}` plus Einheitensuffix (`s`, `m`, `h`, `d`, `w`, `M`, `Y`) | `Some(...)` nur für Second/Minute/Hour/Day mit Span ungleich 0 und ohne Überlauf; `None` für Week/Month/Year, Span 0 oder Überlauf |

`nominal_ms()` liefert `None` für `Week1` / `Month1` / `Year1` sowie für benutzerdefinierte Einheiten `Week` / `Month` / `Year`, Span 0 und Überlauf. `is_intraday()` ist für alle Sekunden-, Minuten- und Stundenvarianten wahr und für benutzerdefinierte Spannen, deren Einheit Second, Minute oder Hour ist und deren `span >= 1` gilt. `label()` liefert das kurze Label aus der Tabelle, etwa `15s`, `1Y` oder `2m`. Benutzerdefinierte Perioden werden im standardmäßigen extern getaggten Format `{"Custom":{"unit":"Minute","span":2}}` serialisiert; bestehende JSON-Werte wie `"Min1"` bleiben lesbar.

## Verlauf laden

### Das DataLoader-Trait

```rust
pub trait DataLoader: Send + Sync {
    fn load(&self, req: LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>>;

    // Optional: the default returns None, meaning real-time subscription is unsupported.
    fn subscribe(
        &self,
        req: SubscribeRequest,
        sink: RealtimeSink,
    ) -> Option<RealtimeSubscribeFuture> {
        None
    }
}
```

`BoxFuture<T>` ist `Pin<Box<dyn Future<Output = T> + Send + 'static>>`. Die Bibliothek hängt von keiner Async-Runtime ab: Der Host kann `load` mit einem Thread-Pool, einem Executor-Timer oder einem synchronen Fake implementieren, der ein bereits fertiges Future zurückgibt.

`LoadRequest` beschreibt eine Seite:

| Feld | Typ | Bedeutung |
|---|---|---|
| `symbol` | `SymbolId` | Zu ladendes Symbol. |
| `period` | `Period` | Zu ladende Balkenperiode. |
| `before_ts` | `Option<i64>` | Nur Balken streng vor diesem UTC-Millisekunden-Zeitstempel anfragen; `None` fragt die neueste Seite an. |
| `limit` | `usize` | Maximale Anzahl Balken auf dieser Seite. |

`LoadResponse` bringt die Seite zurück:

| Feld | Typ | Bedeutung |
|---|---|---|
| `bars` | `Vec<Bar>` | Eine Seite abgeschlossener Balken, streng nach Zeit steigend. |
| `turnover` | `Option<Vec<f64>>` | Optionale Umsatzspalte, gleiche Länge wie `bars`, jeder Wert endlich und nicht-negativ; `None` bedeutet, diese Seite trägt keine Spalte. |
| `has_more_older` | `bool` | Ob älterer Verlauf für weiteres Paging vorhanden ist. |

`LoadError { message, retryable }` unterscheidet wiederholbare Transportfehler von dauerhaften (zum Beispiel einem unbekannten Symbol). `LoadResponse::new(bars, has_more_older)` ist eine Kurzform für eine Antwort ohne Umsatz.

### Generation, Tickets, Status und Anwendungsergebnisse

- `LoadKind` ist `Latest` (die neueste Seite ersetzt die gesamte Serie) oder `Older` (eine ältere Seite wird an den Anfang der Serie gestellt).
- Für jede Anfrage wird ein `RequestTicket { generation, kind, request }` ausgegeben. Die Antwort muss mit demselben Ticket zurückgegeben werden.
- `LoadStatus` ist `Idle` (noch keine Anfrage gestellt), `Loading`, `Loaded` oder `Error { message, retryable }`; `is_loading()` und `error()` sind Komfortzugriffe.
- `LoadApply` ist das Ergebnis der Anwendung einer Antwort: `Stale` (Generation stimmt nicht überein: die gesamte Antwort wird verworfen und nichts geändert), `Ignored` (passende Generation, aber keine passende laufende Anfrage, zum Beispiel eine doppelte oder gefälschte Antwort: keine Nebenwirkungen), `Replaced { has_more_older }`, `Prepended { count, has_more_older }` oder `Failed { retryable }`.
- Generation-Semantik: `load_latest`, `switch_symbol`, `switch_period` und eine Latest-Wiederholung erhöhen jeweils die Generation. Eine Older-Wiederholung behält die Generation, wenn sie dieselbe ältere Seite erneut versuchen kann. Jede Antwort, deren Ticket-Generation nicht mehr übereinstimmt, wird als `Stale` verworfen, sodass eine verspätete Seite eines früheren Symbols oder einer früheren Periode nie wieder im Chart aufblitzen kann. Eine Antwort mit passender Generation, aber ohne laufende Anfrage wird ohne Nebenwirkungen ignoriert.

Hosts sollten `DataLoader::load` niemals selbst aufrufen und die Balken in `Series` pushen. Lassen Sie die Ansicht die Anfrage steuern und leiten Sie das Ergebnis über `apply_load_result` zurück, die einzige Stelle, die Tickets respektiert und Serie, Indikatoren, Status und Viewport gemeinsam aktualisiert. Bei einer Latest-Antwort wird `Series` aus der Seite neu aufgebaut (mit `turnover`, falls geliefert); ungültige Balken lassen das Laden als wiederholbaren `Error` fehlschlagen und die bestehende Serie unberührt. Bei einer Older-Antwort werden nur Balken streng älter als der derzeit älteste Balken behalten und vorangestellt; das Voranstellen von `count` Balken verschiebt den Viewport um `count` nach rechts, damit der sichtbare Inhalt an Ort und Stelle bleibt.

### Paging, Wiederholung und Ansichtsmethoden

- `DEFAULT_LOAD_LIMIT = 500` Balken pro Seite. `ChartConfig::load_page_size` überschreibt dies; `0` fällt auf den Standard zurück.
- `AUTO_LOAD_OLDER_EDGE_BARS = 1.0`: Wenn sich die rechte Kante des Viewports bis auf einen Balken an die Linke der zulässigen Scrollposition nähert, fordert die Ansicht automatisch eine ältere Seite an, sofern der Status `Loaded` ist, `has_more_older` wahr ist, keine Older-Anfrage läuft und Auto-Follow aus ist. Die automatische Anfrage wird erneut scharfgeschaltet, sobald der Viewport die linke Kante wieder verlässt.
- Ansichtsmethoden: `set_loader(Arc<dyn DataLoader>)` installiert den Loader; `load_latest(cx)` fordert die neueste Seite an; `load_older(cx)` fordert eine ältere Seite an; `retry_load(cx)` wiederholt den letzten wiederholbaren Fehler; `switch_symbol(symbol, cx)` und `switch_period(period, cx)` wechseln die Sitzung; `has_more_older()`, `load_status()`, `loader_generation()`, `is_loading_latest()` und `is_loading_older()` melden den Controller-Zustand.
- `load_latest` liefert `false`, wenn kein Loader installiert ist. `load_older` liefert nur dann `true`, wenn der Status `Loaded` ist, `has_more_older` wahr ist, die Serie nicht leer ist und keine Older-Anfrage läuft. `retry_load` liefert `false`, wenn kein Loader installiert ist oder der aktuelle Fehler nicht wiederholbar ist.
- Während eine Latest-Anfrage läuft, zeichnet das Chart ein Ladebanner. Ein wiederholbarer Fehler zeichnet ein Wiederholungsbanner; `load_retry_rect()` und `load_banner_layout()` legen dessen Geometrie offen (die Wiederholungs-Trefferfläche ist nicht `None`). Ein Klick auf das Banner ruft `retry_load` auf.

### Minimales Loader-Beispiel

```rust
use std::sync::Arc;
use klinegp_core::Bar;
use klinegp_core::loader::{BoxFuture, DataLoader, LoadError, LoadRequest, LoadResponse};

struct StaticLoader {
    bars: Vec<Bar>,
}

impl DataLoader for StaticLoader {
    fn load(&self, req: LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>> {
        // Move the request parameters and data into the `'static` future first;
        // a real implementation queries the feed by symbol/period/before_ts.
        let mut bars = self.bars.clone();
        let limit = req.limit;
        let has_more_older = req.before_ts.is_some();
        Box::pin(async move {
            bars.truncate(limit);
            Ok(LoadResponse::new(bars, has_more_older))
        })
    }
}

// Inside a host update closure once the view exists:
view.set_loader(Arc::new(StaticLoader { bars }));
view.load_latest(cx);
```

Die Ansicht startet die Anfrage, behält das Ticket und wendet die Antwort an, sobald das Future aufgelöst ist. Wechselt der Host später Symbol oder Periode, während diese Anfrage noch läuft, kommt die Antwort mit einer veralteten Generation an und wird als `Stale` verworfen.

## Echtzeit-Ticks

`push_tick(&mut self, tick: Tick) -> Result<TickOutcome, SeriesError>` leitet an `Series::apply_tick` weiter:

| `TickOutcome` | Bedeutung |
|---|---|
| `UpdatedForming` | Gleiches Intervall wie der aktuelle sich bildende Balken: `high = max`, `low = min`, `close = price`, `volume += volume_delta`; `open` und `ts` bleiben unverändert. |
| `RolledForming` | Der Tick ist später als der aktuelle sich bildende Balken: Der alte sich bildende Balken schließt und wandert in das Array der abgeschlossenen Balken, und der Tick beginnt einen neuen sich bildenden Balken mit `open = high = low = close = price`. |
| `StartedForming` | Es gab keinen sich bildenden Balken und der Tick ist später als der letzte abgeschlossene Balken (oder es gibt keine abgeschlossenen Balken): Der Tick erzeugt den ersten sich bildenden Balken. |
| `Dropped(DropReason)` | Der Tick wird verworfen und die Serie bleibt unverändert. |

`DropReason` erklärt ein Verwerfen:

- `StaleLowerTs { tick_ts, forming_ts }`: Der Tick-Zeitstempel liegt vor der Startzeit des aktuellen sich bildenden Intervalls.
- `AlreadyClosed { tick_ts, last_closed_ts }`: Es gibt keinen sich bildenden Balken und der Tick-Zeitstempel ist nicht später als die Startzeit des letzten abgeschlossenen Balkens.

Zwei Regeln sind für Hosts wichtig:

1. **`push_tick` zeichnet nicht neu.** Ein gültiger Tick markiert die Ansicht nur als schmutzig und erhöht den Zähler ausstehender Echtzeit-Aktualisierungen; er ruft `cx.notify()` nicht auf. Der Host löst das Neuzeichnen selbst aus, typischerweise durch `cx.notify()` auf seiner eigenen Entity direkt nach dem Pushen von Ticks im selben Update- oder Timer-Callback. Das nächste Prepaint konsumiert das Dirty-Flag, synchronisiert Indikatoren inkrementell und baut die Szene nur bei Bedarf neu auf. `is_realtime_dirty()` legt das Flag offen.
2. **Verworfene und ungültige Ticks ändern nichts.** Ein verworfener Tick lässt `revision` und alle Balkendaten unberührt. Ein Tick mit nicht-endlichem Preis, nicht-endlichem oder negativem `volume_delta` liefert `Err(SeriesError::InvalidTick)` und lässt die Serie ebenfalls unberührt.

```rust
use klinegp_core::{Tick, TickOutcome};

// `ts` must already be aligned to the start of the bar bucket by the feed adapter.
let tick = Tick {
    ts: 1_704_067_260_000,
    price: 101.25,
    volume_delta: 12.0,
};
match view.push_tick(tick) {
    Ok(TickOutcome::UpdatedForming) => { /* same bucket: forming bar merged */ }
    Ok(TickOutcome::RolledForming) => { /* previous forming bar closed, new one started */ }
    Ok(TickOutcome::StartedForming) => { /* first forming bar created */ }
    Ok(TickOutcome::Dropped(reason)) => { /* stale or already-closed tick; state unchanged */ }
    Err(error) => { /* invalid tick; series unchanged */ }
}

// push_tick never notifies the view. The host schedules the repaint itself:
cx.notify();
```

## Echtzeit-Abonnements

`DataLoader::subscribe` ist ein optionaler Echtzeit-Vertrag. Die Standardimplementierung liefert `None`, sodass bestehende Loader, die nur `load` implementieren, unverändert kompilieren und sich wie zuvor verhalten. Ein Loader, der Live-Aktualisierungen pushen möchte, implementiert `subscribe`; die Ansicht ruft es mit dem aktuellen Symbol und der aktuellen Periode auf, wenn sie ein Abonnement benötigt.

| Typ | Rolle |
|---|---|
| `SubscribeRequest` | Abonnementparameter `{ symbol, period }` für das aktuell angezeigte Symbol und die aktuelle Periode. |
| `RealtimeSink` | Thread-sicherer Sender, den die Ansicht erzeugt. Der Loader ruft `send(update)` aus seinem Feed-Thread auf; `send` blockiert die UI nicht und liefert `Err(RealtimeSinkClosed)`, sobald das Abonnement gestoppt oder ersetzt wurde. |
| `RealtimeUpdate` | Eine Aktualisierung: `Tick(Tick)` für einen intervallausgerichteten Tick oder `Bar(RealtimeBar)` für einen vollständigen Balken. |
| `RealtimeBar` | `{ bar: Bar, turnover: Option<f64> }`. Bei `Some` wird der Umsatz für den sich bildenden Balken geschrieben (die Spalte wird bei Bedarf angelegt); bei `None` bleibt die aktuelle Umsatzposition unverändert. |
| `RealtimeSubscription` | Handle, das beim Abschluss des Abonnement-Futures zurückgegeben wird. `unsubscribe(&self)` stoppt den Feed, ist idempotent, von jedem Thread aus aufrufbar und darf nicht auf Netzwerk-IO warten. |
| `RealtimeSubscribeFuture` | Boxed-Future aus `subscribe`; er löst zu `Result<Box<dyn RealtimeSubscription>, LoadError>` auf. |

`RealtimeStatus` ist ein `#[non_exhaustive]`-Enum mit fünf Zuständen: `Idle` (keine Abonnement-Sitzung), `Unsupported` (`subscribe` des Loaders lieferte `None`), `Subscribing` (Abonnement-Future ausstehend), `Subscribed` (Aktualisierungen fließen über den Sink) und `Error { message, retryable }` (Abonnement fehlgeschlagen oder Aktualisierungskanal geschlossen).

### Manuelle Steuerung und automatischer Lebenszyklus

`realtime_status()` liefert den aktuellen `RealtimeStatus`. `restart_realtime(cx)` verwirft eine bestehende Sitzung und startet ein neues Abonnement für das aktuelle Symbol und die aktuelle Periode; es liefert `true`, wenn der Loader die Anfrage angenommen hat. Ohne Loader oder bei leerer Serie endet der Status in `Idle` und die Methode liefert `false`; wenn der Loader `subscribe` nicht implementiert, wird `Unsupported` gesetzt und `false` geliefert. `stop_realtime(cx)` beendet die Sitzung, gibt ihre Ressourcen frei und liefert, ob tatsächlich etwas gestoppt wurde.

Die Ansicht verwaltet Abonnements außerdem automatisch:

- Ein erfolgreicher Latest-Load startet ein Abonnement für die neuen Daten, sobald die Serie nicht leer ist und der Loader `subscribe` implementiert. `load_latest`, `switch_symbol`, `switch_period`, `set_data`, `set_loader`, ein Latest-`retry_load` und das Verwerfen der Ansicht verwerfen zuerst die vorherige Sitzung. `load_older` und eine Older-Wiederholung lassen das aktuelle Abonnement unberührt.
- Ein fehlgeschlagenes oder nicht unterstütztes Abonnement ändert niemals `LoadStatus` oder die `Series`-Daten. Ein Abonnementfehler oder ein geschlossener Aktualisierungskanal wird zu `Error { message, retryable }`; rufen Sie `restart_realtime(cx)` auf, um sich neu zu abonnieren.
- Nach Verwerfen oder Ersetzen schlagen alte Sinks mit `RealtimeSinkClosed` fehl und können die neue Sitzung nicht verunreinigen. Ein Abonnement-Future, das nach dem Ersetzen seiner Sitzung abgeschlossen wird, wird sofort abbestellt und überschreibt den aktuellen Status nicht.
- `Unsupported` wird nicht automatisch wiederholt; rufen Sie `restart_realtime(cx)` auf, nachdem Sie einen Loader installiert haben, der `subscribe` unterstützt.

### Aktualisierungen anwenden und Balkensemantik

Die Ansicht entnimmt wartende Aktualisierungen stapelweise auf dem UI-Executor. Innerhalb eines Stapels werden sie in Ankunftsreihenfolge über `Series::apply_tick` oder `Series::apply_bar` angewendet; nur gültige, nicht verworfene Aktualisierungen markieren die Ansicht als schmutzig und erhöhen den Zähler ausstehender Echtzeit-Aktualisierungen. Ein Stapel endet mit einer einzigen Ereignisausgabe und höchstens einer Neuzeichnen-Benachrichtigung; ungültige, veraltete oder verworfene Aktualisierungen ändern nichts und führen nicht zu einem Panic. Der Sink blockiert die UI nie: Sendungen werden ohne Warten auf einen Frame eingereiht, die Senderate steuert der Host, und eine erfolgreiche Sendung wird nicht stillschweigend verworfen.

`push_bar(&mut self, bar: Bar, turnover: Option<f64>) -> Result<BarOutcome, SeriesError>` leitet an `Series::apply_bar` weiter und benachrichtigt die Ansicht wie `push_tick` nicht; der Host plant das nächste Neuzeichnen. Semantik von `Series::apply_bar`:

- Mit einem sich bildenden Balken: Ein Balken mit gleichem `ts` ersetzt den sich bildenden Balken vollständig (`UpdatedForming`, keine `max`/`min`-Zusammenführung); ein späteres `ts` schließt den alten sich bildenden Balken unverändert und beginnt einen neuen (`RolledForming`); ein früheres `ts` wird mit `StaleLowerTs { bar_ts, forming_ts }` verworfen.
- Ohne sich bildenden Balken: Ein Balken, dessen `ts` nicht später als der letzte abgeschlossene Balken ist, wird mit `AlreadyClosed { bar_ts, last_closed_ts }` verworfen; andernfalls beginnt er den ersten sich bildenden Balken (`StartedForming`).
- `BarOutcome` ist `UpdatedForming`, `RolledForming`, `StartedForming` oder `Dropped(BarDropReason)`. Balken und expliziter `turnover` werden vor der Änderung validiert; ein verworfener oder ungültiger Balken lässt Serie und `revision` unverändert.
- Die Umsatz-Sidecar folgt dem sich bildenden Balken: Der erste `Some`-Wert legt die Spalte für die historischen Balken an (unbekannte Positionen sind `NaN`) und erhöht `epoch`; spätere `Some`-Werte überschreiben die aktuelle sich bildende Position, `None` behält den vorhandenen Wert, und ein neuer sich bildender Balken hängt eine unbekannte Position an. Abgeschlossene Balken werden nie neu geschrieben.

Eine minimale `subscribe`-Implementierung ohne jede Async-Laufzeit:

```rust
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use klinegp_core::loader::{
    BoxFuture, DataLoader, LoadError, LoadRequest, LoadResponse, RealtimeSink,
    RealtimeSubscribeFuture, RealtimeSubscription, RealtimeUpdate, SubscribeRequest,
};
use klinegp_core::{Bar, RealtimeBar};

struct DemoLoader;

struct DemoSubscription {
    stop: Arc<AtomicBool>,
}

impl RealtimeSubscription for DemoSubscription {
    fn unsubscribe(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

impl DataLoader for DemoLoader {
    fn load(&self, _req: LoadRequest) -> BoxFuture<Result<LoadResponse, LoadError>> {
        // A non-empty Latest page lets the view start the subscription automatically.
        let bars = vec![Bar {
            ts: 1_704_067_200_000,
            open: 100.0,
            high: 101.0,
            low: 99.0,
            close: 100.5,
            volume: 10.0,
        }];
        Box::pin(async move { Ok(LoadResponse::new(bars, false)) })
    }

    fn subscribe(
        &self,
        _req: SubscribeRequest,
        sink: RealtimeSink,
    ) -> Option<RealtimeSubscribeFuture> {
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = stop.clone();
        std::thread::spawn(move || {
            let mut ts = 1_704_067_260_000_i64;
            while !thread_stop.load(Ordering::SeqCst) {
                let update = RealtimeUpdate::Bar(RealtimeBar {
                    bar: Bar {
                        ts,
                        open: 100.0,
                        high: 101.0,
                        low: 99.0,
                        close: 100.5,
                        volume: 10.0,
                    },
                    turnover: Some(1_000.0),
                });
                if sink.send(update).is_err() {
                    break; // Unsubscribed or replaced: the sink is closed.
                }
                ts += 60_000;
                std::thread::sleep(Duration::from_millis(100));
            }
        });
        let subscription: Box<dyn RealtimeSubscription> = Box::new(DemoSubscription { stop });
        Some(Box::pin(async move { Ok(subscription) }))
    }
}
```

Mit diesem installierten Loader lädt `view.set_loader(Arc::new(DemoLoader)); view.load_latest(cx);` die erste Seite und startet das Abonnement automatisch, sobald die Latest-Antwort mit einer nicht leeren Serie erfolgreich ist. Der Feed-Thread sendet Aktualisierungen über den Sink, bis `unsubscribe` das Stopp-Flag setzt oder `send` `RealtimeSinkClosed` liefert.

## Symbol und Periode wechseln

`switch_symbol(symbol, cx)` und `switch_period(period, cx)` erfordern einen mit `set_loader` installierten Loader; ohne ihn liefern sie `false` und lassen die Ansicht unverändert. Bei Erfolg:

- erhöht die Ansicht die Generation, sodass alle laufenden Antworten verworfen werden (kein Aufblitzen alter Daten);
- ersetzt die Serie sofort durch eine leere `Series::new(symbol, period)` — die alten Balken sind verschwunden, es gibt keinen Modus „alte Daten behalten, bis die neue Seite ankommt“;
- baut alle Indikatoren gegen die leere Serie neu auf;
- setzt den Viewport auf Auto-Follow an der rechten Kante zurück, löscht Fadenkreuz und transienten Interaktionszustand und schließt jeden offenen Parameterdialog;
- startet die Latest-Anfrage für das neue Symbol oder die neue Periode.

Für reichhaltige Symbolauswahlen wird keine zusätzliche API angeboten; der Host entscheidet, woher Symbole und Perioden kommen, und ruft diese beiden Methoden auf.

## Grenzen und häufige Fallstricke

- **Ticks sind nicht intervallausgerichtet.** `Series` rundet einen Tick-Zeitstempel nie auf eine Periodengrenze. Richten Sie `ts` vorgelagert auf den Beginn des Intervalls aus, sonst öffnet ein Tick wenige Sekunden nach Beginn eines Minutenbalkens ein zweites Intervall.
- **Veraltete oder ungeordnete Antworten.** Respektieren Sie `generation` und `RequestTicket`; umgehen Sie `apply_load_result` nicht und schreiben Sie Ergebnisse nicht direkt in `Series`. Verspätete Antworten nach einem Wechsel sind konstruktionsbedingt `Stale`. Doppelte oder gefälschte Antworten ohne laufende Anfrage sind `Ignored` ohne Nebenwirkungen.
- **Start aus einer leeren Serie.** Verwenden Sie `Series::new` plus `set_data(series, cx)` oder starten Sie leer und rufen `load_latest` auf. `set_data` setzt den Load-Controller auf `Idle` zurück und hält die Generation dabei monoton, sodass eine alte laufende Antwort nie auf die neuen Daten angewendet werden kann.
- **Nicht-endliche Zahlen und negatives Volumen werden abgelehnt.** NaN oder unendliche OHLCV-Werte, negatives Volumen, negative Tick-Zuwächse und nicht steigende Zeitstempel werden zurückgewiesen statt repariert. Validieren Sie Host-Daten, bevor Sie sie der Bibliothek geben; ungültige Latest-Seiten erscheinen als wiederholbarer `Error`.
- **Zeitzone.** `Bar.ts` und `Tick.ts` sind immer UTC-Millisekunden; Zeitzonen beeinflussen nur den Anzeigetext und `TimeLabelContext.timezone`. Setzen Sie eine chartweite `ChartTimeZone` (fester Versatz, Host-Resolver oder – mit dem Feature `iana-timezone` – IANA) und aktivieren Sie `show_timezone_suffix` in `DisplayOptions` für Tooltip-Suffixe. Beschriftungen und Tooltips werden pro Zeitstempel aufgelöst, daher werden DST-Wechsel und die wiederholte Stunde beim Zurückstellen pro Balken angezeigt; es gibt keine lokale Balkenausrichtung oder Handelssitzungsbehandlung.
- **Ältere Seiten werden nach Zeit gefiltert.** Eine Older-Antwort trägt nur Balken bei, die streng älter als der derzeit älteste Balken sind. Kommt nichts Älteres zurück, wird `has_more_older` falsch und keine Balken werden vorangestellt.
- **Kein Feed, kein Netzwerk-Client, keine Timer.** Die Bibliothek öffnet niemals selbst Sockets, pollt nicht und abonniert nicht neu. Der Host besitzt die Konnektivität, Transport-Wiederholungen (als `LoadError { retryable: true }` offenlegen, damit die eingebaute Banner-Wiederholung genutzt werden kann) und die tatsächliche `subscribe`-Implementierung; die Ansicht steuert die Abonnement-Sitzung nur, wenn `DataLoader::subscribe` implementiert ist.

## Verwandte Themen

- [Einbettung](embedding.md) — Einbinden der Ansicht und der Update-Lebenszyklus des Hosts.
- [Indikatoren](indicators.md) — wie Indikatorinstanzen neu aufgebaut werden, wenn sich die Seriendaten ändern.
- [View-API-Referenz](api-view.md) — gruppierte Signaturen für die Daten- und Lade-Methoden.
